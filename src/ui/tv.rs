//! B03, the MKULTRA room: an old television in the basement playing a tape, and the
//! scene when you sit down in front of it.
//!
//! The tape is the frames of a video (JPEGs, 15 a second, packed one after another
//! in assets/video/mkultra.vid) and its sound (mkultra.wav). Frames are decoded on a
//! thread of their own into one image, which is both the set's screen and, once the
//! camera has pushed into it, the picture filling yours.
//!
//! Walk up to the chair and you sit: a shot of you from in front, lit by the set;
//! then from behind you, the camera pushes in until the screen is all there is; the
//! tape plays to the end (Space to look away), and you're stood beside the chair.
//! While it plays the guard doesn't see you.

use std::sync::{
	atomic::{AtomicBool, AtomicU32, Ordering},
	mpsc, Mutex
};

use bevy::{asset::RenderAssetUsages, audio::Volume, image::CompressedImageFormats, image::ImageSampler, image::ImageType, light::NotShadowCaster, prelude::*, render::render_resource::Extent3d, render::render_resource::TextureDimension, render::render_resource::TextureFormat, camera::visibility::RenderLayers, camera::visibility::VisibilitySystems, ui::widget::NodeImageMode};

use crate::{
	player::{Player, WorldCamera},
	story::{Outcome, Story},
	Controls
};

static VIDEO: &[u8] = include_bytes!("../../assets/video/mkultra.vid");
static TAPE_SOUND: &[u8] = include_bytes!("../../assets/video/mkultra.wav");

static WATCHING: AtomicBool = AtomicBool::new(false);
static FOCUS: AtomicU32 = AtomicU32::new(0);

/// Sat watching the tape: the guard doesn't see you.
pub fn watching() -> bool {
	WATCHING.load(Ordering::Relaxed)
}

/// Where the camera should focus during the scene (depth of field), if it says.
pub fn focus() -> Option<f32> {
	let b = FOCUS.load(Ordering::Relaxed);
	(b != 0).then(|| f32::from_bits(b))
}

/// Another scene's focus (the stand-off's); `None` gives it back to the crosshair.
pub fn set_focus(d: Option<f32>) {
	FOCUS.store(d.map_or(0, f32::to_bits), Ordering::Relaxed);
}

/// The set's screen (the world builder places it; this module lights it).
#[derive(Component)]
pub struct TvScreen {
	pub size: Vec2
}

/// The chair in front of it.
#[derive(Component)]
pub struct TvChair {
	/// Middle of the seat's top.
	pub seat: Vec3,
	/// The way it faces.
	pub yaw:  f32
}

// ---- the tape -----------------------------------------------------------------------------

fn word(at: usize) -> u32 {
	u32::from_le_bytes(VIDEO[at..at + 4].try_into().unwrap())
}

struct Tape {
	frames: usize,
	w:      u32,
	h:      u32,
	fps:    f32,
	secs:   f32
}

fn tape() -> Tape {
	assert_eq!(&VIDEO[0..4], b"STV1", "mkultra.vid isn't a packed tape");
	Tape {
		frames: word(4) as usize,
		w:      word(8),
		h:      word(12),
		fps:    f32::from_bits(word(16)),
		secs:   f32::from_bits(word(20))
	}
}

fn frame_bytes(i: usize) -> &'static [u8] {
	let (off, len) = (word(24 + i * 8) as usize, word(28 + i * 8) as usize);
	&VIDEO[off..off + len]
}

/// A decoded frame: its number, its pixels (RGBA), and its average colour.
type Decoded = (usize, Vec<u8>, Vec3);

#[derive(Resource)]
struct Feed {
	image:   Handle<Image>,
	mat:     Handle<StandardMaterial>,
	sound:   Handle<AudioSource>,
	ask:     mpsc::Sender<usize>,
	got:     Mutex<mpsc::Receiver<Decoded>>,
	tape:    Tape,
	/// Asked for a frame and waiting for it.
	pending: bool,
	shown:   Option<usize>,
	/// Where the tape is, seconds; and whether it's running (you're near enough).
	t:       f32,
	on:      bool,
	/// Start again from the top, once through, for the scene.
	restart: bool,
	/// The picture's average colour, for the light it throws.
	glow:    Vec3
}

#[derive(Component)]
struct TapeSound;

#[derive(Component)]
struct TvGlow;

pub struct TvPlugin;

impl Plugin for TvPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Scene>()
			.add_systems(Startup, setup)
			.add_systems(
				Update,
				(
					attach,
					test.run_if(|| std::env::args().any(|a| a == "--tv-test")),
					scene,
					play
				)
					.chain()
			)
			.add_systems(
				PostUpdate,
				(
					camera.before(bevy::transform::TransformSystems::Propagate),
					hide_ui.before(VisibilitySystems::VisibilityPropagate)
				)
			);
	}
}

fn setup(
	mut commands: Commands,
	mut images: ResMut<Assets<Image>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut sounds: ResMut<Assets<AudioSource>>
) {
	let tape = tape();
	let image = images.add(Image::new_fill(
		Extent3d {
			width:                 tape.w,
			height:                tape.h,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		&[0, 0, 0, 255],
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	));
	// Unlit and a little over white: it's a light source, a tube glowing in the dark.
	let mat = mats.add(StandardMaterial {
		base_color: Color::LinearRgba(LinearRgba::rgb(1.35, 1.35, 1.4)),
		base_color_texture: Some(image.clone()),
		unlit: true,
		..default()
	});
	let sound = sounds.add(AudioSource {
		bytes: std::sync::Arc::from(TAPE_SOUND)
	});

	// The decoder: takes frame numbers, always skipping ahead to the newest asked for.
	let (ask, asked) = mpsc::channel::<usize>();
	let (give, got) = mpsc::channel::<Decoded>();
	let (w, h) = (tape.w, tape.h);
	std::thread::spawn(move || {
		while let Ok(mut i) = asked.recv() {
			while let Ok(j) = asked.try_recv() {
				i = j;
			}
			let Ok(img) = Image::from_buffer(
				frame_bytes(i),
				ImageType::Extension("jpg"),
				CompressedImageFormats::NONE,
				true,
				ImageSampler::Default,
				RenderAssetUsages::default()
			) else {
				continue;
			};
			let Some(px) = img.data else { continue };
			if px.len() != (w * h * 4) as usize {
				continue;
			}
			let mut sum = Vec3::ZERO;
			let mut n = 0.0f32;
			for p in px.chunks_exact(4).step_by(37) {
				let c = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 255.0;
				sum += c * c;
				n += 1.0;
			}
			if give.send((i, px, sum / n.max(1.0))).is_err() {
				return;
			}
		}
	});
	commands.insert_resource(Feed {
		image: image.clone(),
		mat,
		sound,
		ask,
		got: Mutex::new(got),
		tape,
		pending: false,
		shown: None,
		t: 0.0,
		on: false,
		restart: false,
		glow: Vec3::ZERO
	});

	// The picture filling the screen, the scanlines over it, the fade, the hint.
	let scan = images.add(Image::new(
		Extent3d {
			width:                 1,
			height:                4,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		[[0u8, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 40], [0, 0, 0, 110]].concat(),
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	));
	let full = Node {
		position_type: PositionType::Absolute,
		width: Val::Percent(100.0),
		height: Val::Percent(100.0),
		justify_content: JustifyContent::Center,
		align_items: AlignItems::Center,
		..default()
	};
	commands
		.spawn((
			TvUi,
			TvFull,
			full.clone(),
			BackgroundColor(Color::BLACK.with_alpha(0.0)),
			GlobalZIndex(45),
			Visibility::Hidden
		))
		.with_children(|p| {
			p.spawn((
				TvPicture,
				Node {
					width: Val::Percent(100.0),
					max_height: Val::Percent(100.0),
					aspect_ratio: Some(w as f32 / h as f32),
					..default()
				},
				ImageNode::new(image)
			));
			p.spawn((
				Node {
					position_type: PositionType::Absolute,
					width: Val::Percent(100.0),
					height: Val::Percent(100.0),
					..default()
				},
				ImageNode {
					image: scan,
					image_mode: NodeImageMode::Tiled {
						tile_x:        true,
						tile_y:        true,
						stretch_value: 1.0
					},
					..default()
				}
			));
		});
	commands.spawn((
		TvUi,
		TvFade,
		full,
		BackgroundColor(Color::BLACK.with_alpha(0.0)),
		GlobalZIndex(46),
		Visibility::Hidden
	));
	commands.spawn((
		TvUi,
		TvHint,
		Node {
			position_type: PositionType::Absolute,
			right: Val::Px(48.0),
			bottom: Val::Px(40.0),
			..default()
		},
		Text::new("[Space]  look away"),
		TextFont {
			font_size: FontSize::Px(18.0),
			..default()
		},
		TextColor(Color::srgba(0.8, 0.8, 0.8, 0.0)),
		GlobalZIndex(47),
		Visibility::Hidden
	));
}

/// Light the screens the world builder put down.
fn attach(
	mut commands: Commands,
	feed: Res<Feed>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	screens: Query<(Entity, &TvScreen), Added<TvScreen>>,
	mut glass: Local<Option<Handle<StandardMaterial>>>
) {
	let glass = glass
		.get_or_insert_with(|| {
			mats.add(StandardMaterial {
				base_color: Color::srgb(0.012, 0.014, 0.016),
				perceptual_roughness: 0.35,
				reflectance: 0.3,
				..default()
			})
		})
		.clone();
	for (e, s) in &screens {
		// The tube's glass, 4:3, the picture letterboxed on it.
		commands.entity(e).with_child((
			Mesh3d(meshes.add(Rectangle::new(s.size.x + 0.06, 0.4))),
			MeshMaterial3d(glass.clone()),
			Transform::from_xyz(0.0, 0.0, -0.002)
		));
		commands
			.entity(e)
			.insert((
				Mesh3d(meshes.add(Rectangle::new(s.size.x, s.size.y))),
				MeshMaterial3d(feed.mat.clone()),
				NotShadowCaster,
				Visibility::default()
			))
			.with_child((
				TvGlow,
				PointLight {
					color: Color::srgb(0.75, 0.82, 1.0),
					intensity: 0.0,
					range: 7.0,
					radius: 0.15,
					shadow_maps_enabled: true,
					shadow_depth_bias: 0.35,
					shadow_normal_bias: 1.8,
					..default()
				},
				Transform::from_xyz(0.0, 0.3, 0.6)
			));
	}
}

/// Run the tape while you're near enough to see or hear it.
#[allow(clippy::too_many_arguments)]
fn play(
	mut commands: Commands,
	time: Res<Time>,
	player: Res<Player>,
	controls: Res<Controls>,
	settings: Res<crate::settings::Settings>,
	mut feed: ResMut<Feed>,
	mut images: ResMut<Assets<Image>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	screens: Query<&GlobalTransform, With<TvScreen>>,
	mut glows: Query<&mut PointLight, With<TvGlow>>,
	mut sinks: Query<(Entity, &mut AudioSink), With<TapeSound>>,
	mut was_sat: Local<bool>
) {
	let dt = time.delta_secs().min(0.1);
	let Some(screen) = screens.iter().next().map(|g| g.translation()) else {
		feed.on = false;
		for (e, _) in &sinks {
			commands.entity(e).despawn();
		}
		return;
	};
	let sat = watching();
	let near = sat || (player.pos.y < -0.6 && player.pos.distance(screen) < 16.0);
	// (Stood up again: the set goes back to playing it round and round.)
	let restart = std::mem::take(&mut feed.restart) || (*was_sat && !sat);
	*was_sat = sat;
	if restart || near != feed.on {
		for (e, _) in &sinks {
			commands.entity(e).despawn();
		}
		feed.on = near;
		feed.t = 0.0;
		if near {
			let settings = if sat {
				PlaybackSettings::DESPAWN
			} else {
				PlaybackSettings::LOOP
			};
			commands.spawn((
				TapeSound,
				AudioPlayer::new(feed.sound.clone()),
				settings.with_volume(Volume::Linear(0.0))
			));
		}
	}
	if !feed.on {
		for mut l in &mut glows {
			l.intensity = 0.0;
		}
		return;
	}
	// Paused: the tape waits too.
	let paused = !controls.locked;
	for (_, s) in &mut sinks {
		if paused {
			s.pause();
		} else {
			s.play();
		}
	}
	if paused {
		return;
	}
	feed.t += dt;
	if !sat {
		feed.t %= feed.tape.secs;
	}
	// How loud: full in your ears while you watch; otherwise from the set, muffled
	// by the walls if you're not in the room with it.
	let d = player.pos.distance(screen);
	let in_room = (player.pos.z).abs() < 1.15 && player.pos.x > screen.x - 0.2 && player.pos.x < -32.0;
	let v = if sat {
		0.95
	} else {
		0.45 * (1.0 - d / 16.0).max(0.0).powi(2) * if in_room { 1.0 } else { 0.3 }
	};
	for (_, mut s) in &mut sinks {
		s.set_volume(Volume::Linear(v * settings.master * settings.effects));
	}

	update_picture(&mut feed, &mut images, &mut mats);
	throw_glow(&feed, &mut glows);
}

/// The picture: the frame the decoder sent back goes onto the screen, and the next one is asked for.
fn update_picture(
	feed: &mut Feed,
	images: &mut Assets<Image>,
	mats: &mut Assets<StandardMaterial>
) {
	let want = ((feed.t * feed.tape.fps) as usize).min(feed.tape.frames - 1);
	let got: Vec<Decoded> = feed.got.lock().map(|r| r.try_iter().collect()).unwrap_or_default();
	for (i, px, glow) in got {
		feed.pending = false;
		if let Some(mut img) = images.get_mut(&feed.image) {
			img.data = Some(px);
		}
		feed.shown = Some(i);
		// (Touch the material too, or it keeps drawing the picture it first had.)
		let _ = mats.get_mut(&feed.mat);
		feed.glow = glow;
	}
	if feed.shown != Some(want) && !feed.pending {
		feed.pending = feed.ask.send(want).is_ok();
	}
}

/// The light the set throws: the picture's colour, cold, flickering with the tube.
fn throw_glow(
	feed: &Feed,
	glows: &mut Query<&mut PointLight, With<TvGlow>>
) {
	let g = feed.glow;
	let lum = g.dot(Vec3::new(0.2126, 0.7152, 0.0722));
	let flicker = 1.0 + (feed.t * 61.0).sin() * 0.04 + (feed.t * 13.7).sin() * 0.03;
	for mut l in glows.iter_mut() {
		let c = (g / lum.max(0.02)).min(Vec3::splat(1.5)) * 0.6 + Vec3::new(0.3, 0.36, 0.45);
		l.color = Color::linear_rgb(c.x, c.y, c.z);
		l.intensity = (6_000.0 + lum * 60_000.0) * flicker;
	}
}

// ---- the scene ----------------------------------------------------------------------------

/// Seconds into the scene: the cut to you in the chair; the cut to behind you and
/// the push in; the screen filling yours.
const CUT: f32 = 0.5;
const PUSH: f32 = 4.5;
const FULL: f32 = 8.0;
/// Fading out at the end, and back in.
const OUT: f32 = 0.7;

#[derive(Resource)]
struct Scene {
	/// Seconds since you sat down, while the scene runs.
	c:         Option<f32>,
	/// Off until you've walked away from the chair since.
	armed:     bool,
	seat:      Vec3,
	yaw:       f32,
	/// When it started to end (the tape over, or you looked away).
	ending:    Option<f32>,
	/// What to put back afterwards.
	fov:       f32,
	torch:     bool,
	vm_layers: Option<RenderLayers>,
	duck:      f32,
	hidden:    Vec<(Entity, Visibility)>,
	body:      Vec<Entity>,
	/// Set up for the cut (body, torch off and so on) and not put back yet.
	set:       bool,
	/// For the tube's flicker.
	rng:       u32
}

impl Default for Scene {
	fn default() -> Self {
		Self {
			c:         None,
			armed:     true,
			seat:      Vec3::ZERO,
			yaw:       0.0,
			ending:    None,
			fov:       75f32.to_radians(),
			torch:     false,
			vm_layers: None,
			duck:      1.0,
			hidden:    Vec::new(),
			body:      Vec::new(),
			set:       false,
			rng:       1
		}
	}
}

#[derive(Component)]
struct TvUi;
#[derive(Component)]
struct TvFull;
#[derive(Component)]
struct TvPicture;
#[derive(Component)]
struct TvFade;
#[derive(Component)]
struct TvHint;
#[derive(Component)]
struct SatBody;

/// Where the sitter's eyes are.
fn face(
	seat: Vec3,
	yaw: f32
) -> Vec3 {
	seat + Vec3::Y * 0.77 + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 0.04
}

fn ease(k: f32) -> f32 {
	let k = k.clamp(0.0, 1.0);
	k * k * (3.0 - 2.0 * k)
}

#[allow(clippy::too_many_arguments)]
fn scene(
	mut commands: Commands,
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	mut sc: ResMut<Scene>,
	mut player: ResMut<Player>,
	mut controls: ResMut<Controls>,
	story: Res<Story>,
	mut feed: ResMut<Feed>,
	chairs: Query<&TvChair>,
	guards: Query<&crate::guard::Guard>,
	mut flashlight: Option<ResMut<crate::viewmodel::FlashlightState>>,
	mut vm: Query<&mut RenderLayers, With<crate::viewmodel::VmCamera>>,
	mut duck: ResMut<crate::audio::MusicDuck>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut ui: ParamSet<(
		Query<(&mut BackgroundColor, &mut Visibility), With<TvFull>>,
		Query<&mut ImageNode, With<TvPicture>>,
		Query<(&mut BackgroundColor, &mut Visibility), With<TvFade>>,
		Query<(&mut TextColor, &mut Visibility), With<TvHint>>
	)>
) {
	if std::env::args().any(|a| a == "--shots") {
		return;
	}
	let dt = time.delta_secs().min(0.05);
	let Some(chair) = chairs.iter().next() else {
		// The world's gone (a restart): drop the scene.
		if sc.c.is_some() {
			finish(
				&mut commands,
				&mut sc,
				&mut controls,
				&mut flashlight,
				&mut vm,
				&mut duck
			);
			sc.c = None;
		}
		return;
	};
	let flat = Vec2::new(player.pos.x - chair.seat.x, player.pos.z - chair.seat.z).length();
	let floor_y = chair.seat.y - 0.46;

	let Some(mut c) = sc.c else {
		if flat > 1.8 {
			sc.armed = true;
		}
		let chased = guards.iter().any(|g| g.sees);
		let free = controls.locked
			&& !controls.frozen
			&& story.outcome == Outcome::Playing
			&& story.struggle.is_none()
			&& story.fall.is_none()
			&& player.hide.is_none();
		if sc.armed && free && !chased && flat < 0.95 && (player.pos.y - floor_y).abs() < 0.6 {
			*sc = Scene {
				c: Some(0.0),
				armed: false,
				seat: chair.seat,
				yaw: chair.yaw,
				fov: sc.fov,
				..default()
			};
			controls.frozen = true;
		}
		return;
	};

	// Paused: everything waits.
	if controls.locked {
		c += dt;
	}
	controls.frozen = true;
	player.vel = Vec3::ZERO;

	// The cut: you're in the chair, the tape starts from the top.
	if c >= CUT && !sc.set {
		sc.set = true;
		WATCHING.store(true, Ordering::Relaxed);
		feed.restart = true;
		if let Some(f) = flashlight.as_mut() {
			sc.torch = f.on;
			f.on = false;
		}
		if let Ok(mut l) = vm.single_mut() {
			sc.vm_layers = Some(l.clone());
			*l = RenderLayers::layer(31);
		}
		sc.duck = duck.0;
		spawn_sitter(&mut commands, &mut sc, &mut meshes, &mut mats);
	}
	if sc.set {
		duck.0 = sc.duck * 0.12;
	}

	// Looking away, or the tape's over.
	let over = sc.set && c > CUT + feed.tape.secs;
	if sc.ending.is_none() && (over || (c > CUT + 1.5 && controls.locked && keys.just_pressed(KeyCode::Space))) {
		sc.ending = Some(c);
	}

	// The fades: to black and back at the cut; at the end, out, (put back), and in.
	let mut black: f32 = if c < CUT {
		c / CUT
	} else {
		1.0 - ((c - CUT) / 0.5).min(1.0)
	};
	if let Some(e) = sc.ending {
		let k = (c - e) / OUT;
		if k >= 1.0 && sc.set {
			// Put back: you're stood beside the chair, looking at the set.
			finish(
				&mut commands,
				&mut sc,
				&mut controls,
				&mut flashlight,
				&mut vm,
				&mut duck
			);
			controls.frozen = true;
			let rot = Quat::from_rotation_y(sc.yaw);
			player.pos = Vec3::new(sc.seat.x, floor_y, sc.seat.z) - rot * Vec3::NEG_Z * 0.75 + rot * Vec3::X * 0.5;
			player.yaw = sc.yaw;
			player.pitch = -0.15;
		}
		black = if k < 1.0 {
			black.max(k)
		} else {
			1.0 - (k - 1.0).min(1.0)
		};
		if k >= 2.0 {
			controls.frozen = false;
			sc.c = None;
			sc.ending = None;
			hide_scene_ui(&mut ui);
			return;
		}
	}
	sc.c = Some(c);

	// The screen filling yours, with the tube's flicker on it.
	let full = if sc.set && sc.ending.is_none_or(|e| c - e < OUT) {
		ease((c - (FULL - 0.35)) / 0.45)
	} else {
		0.0
	};
	sc.rng = sc.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
	let flick = 0.9 + (sc.rng >> 8) as f32 / (1u32 << 24) as f32 * 0.1;
	let hint = if sc.set && sc.ending.is_none() {
		((c - PUSH) / 1.0).clamp(0.0, 1.0) * 0.55
	} else {
		0.0
	};
	draw_scene_ui(&mut ui, full, flick, black, hint);
}

/// The screen filling yours (with the tube's flicker on it), the fade to black, and the hint.
fn draw_scene_ui(
	ui: &mut ParamSet<(
		Query<(&mut BackgroundColor, &mut Visibility), With<TvFull>>,
		Query<&mut ImageNode, With<TvPicture>>,
		Query<(&mut BackgroundColor, &mut Visibility), With<TvFade>>,
		Query<(&mut TextColor, &mut Visibility), With<TvHint>>
	)>,
	full: f32,
	flick: f32,
	black: f32,
	hint: f32
) {
	for (mut bg, mut v) in &mut ui.p0() {
		bg.0 = Color::BLACK.with_alpha(full);
		*v = if full > 0.0 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	for mut img in &mut ui.p1() {
		img.color = Color::srgba(flick, flick, flick, full);
	}
	for (mut bg, mut v) in &mut ui.p2() {
		bg.0 = Color::BLACK.with_alpha(black.clamp(0.0, 1.0));
		*v = if black > 0.0 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	for (mut col, mut v) in &mut ui.p3() {
		col.0 = Color::srgba(0.8, 0.8, 0.8, hint);
		*v = if hint > 0.0 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
}

/// Everything the scene put on screen, out of sight.
fn hide_scene_ui(
	ui: &mut ParamSet<(
		Query<(&mut BackgroundColor, &mut Visibility), With<TvFull>>,
		Query<&mut ImageNode, With<TvPicture>>,
		Query<(&mut BackgroundColor, &mut Visibility), With<TvFade>>,
		Query<(&mut TextColor, &mut Visibility), With<TvHint>>
	)>
) {
	for (_, mut v) in &mut ui.p2() {
		*v = Visibility::Hidden;
	}
	for (_, mut v) in &mut ui.p0() {
		*v = Visibility::Hidden;
	}
	for (_, mut v) in &mut ui.p3() {
		*v = Visibility::Hidden;
	}
}

/// The sitter's body in the chair, with its eyes showing through the balaclava's slit.
fn spawn_sitter(
	commands: &mut Commands,
	sc: &mut Scene,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>
) {
	let cloth = mats.add(StandardMaterial {
		base_color: Color::srgb(0.06, 0.06, 0.065),
		perceptual_roughness: 0.9,
		..default()
	});
	let parts = crate::body::part_meshes(meshes);
	let pose = crate::body::sitting(sc.seat, sc.yaw, 0.22, 0.46);
	for (part, mesh) in parts {
		if let Some((_, t)) = pose.iter().find(|(p, _)| *p == part) {
			sc.body.push(
				commands
					.spawn((SatBody, Mesh3d(mesh), MeshMaterial3d(cloth.clone()), *t))
					.id()
			);
		}
	}
	// The eyes, through the balaclava's slit.
	if let Some((_, head)) = pose.iter().find(|(p, _)| *p == crate::body::Part::Head) {
		let skin = mats.add(StandardMaterial {
			base_color: Color::srgb(0.55, 0.4, 0.33),
			perceptual_roughness: 0.7,
			..default()
		});
		let white = mats.add(StandardMaterial {
			base_color: Color::srgb(0.85, 0.84, 0.8),
			perceptual_roughness: 0.25,
			..default()
		});
		let dark = mats.add(StandardMaterial {
			base_color: Color::srgb(0.02, 0.02, 0.02),
			perceptual_roughness: 0.2,
			..default()
		});
		let r = head.rotation;
		let at = |x: f32, y: f32, z: f32| head.translation + r * Vec3::new(x, y, z);
		sc.body.push(
			commands
				.spawn((
					SatBody,
					Mesh3d(meshes.add(Cuboid::new(0.105, 0.034, 0.02))),
					MeshMaterial3d(skin),
					Transform::from_translation(at(0.0, 0.022, -0.1)).with_rotation(r)
				))
				.id()
		);
		for s in [-1.0f32, 1.0] {
			sc.body.push(
				commands
					.spawn((
						SatBody,
						Mesh3d(meshes.add(Sphere::new(0.013))),
						MeshMaterial3d(white.clone()),
						Transform::from_translation(at(s * 0.027, 0.022, -0.106))
					))
					.id()
			);
			sc.body.push(
				commands
					.spawn((
						SatBody,
						Mesh3d(meshes.add(Sphere::new(0.0065))),
						MeshMaterial3d(dark.clone()),
						Transform::from_translation(at(s * 0.027, 0.02, -0.117))
					))
					.id()
			);
		}
	}
}

/// Put back everything the scene changed (but not where you stand).
fn finish(
	commands: &mut Commands,
	sc: &mut Scene,
	controls: &mut Controls,
	flashlight: &mut Option<ResMut<crate::viewmodel::FlashlightState>>,
	vm: &mut Query<&mut RenderLayers, With<crate::viewmodel::VmCamera>>,
	duck: &mut crate::audio::MusicDuck
) {
	if !sc.set {
		controls.frozen = false;
		return;
	}
	sc.set = false;
	WATCHING.store(false, Ordering::Relaxed);
	FOCUS.store(0, Ordering::Relaxed);
	if let Some(f) = flashlight.as_mut() {
		f.on = sc.torch;
	}
	if let (Ok(mut l), Some(was)) = (vm.single_mut(), sc.vm_layers.take()) {
		*l = was;
	}
	duck.0 = sc.duck;
	for e in sc.body.drain(..) {
		commands.entity(e).despawn();
	}
	for (e, v) in sc.hidden.drain(..) {
		if let Ok(mut ec) = commands.get_entity(e) {
			ec.insert(v);
		}
	}
	controls.frozen = false;
}

/// The camera, during the scene: the shot of you, then the push into the screen.
fn camera(
	sc: Res<Scene>,
	screens: Query<(&GlobalTransform, &TvScreen)>,
	mut cam: Query<(&mut Transform, &mut Projection), With<WorldCamera>>,
	mut saved_fov: Local<Option<f32>>
) {
	let Ok((mut t, mut proj)) = cam.single_mut() else {
		return;
	};
	let Projection::Perspective(p) = proj.as_mut() else {
		return;
	};
	let active = sc.set && sc.c.is_some();
	if !active {
		if let Some(f) = saved_fov.take() {
			p.fov = f;
		}
		return;
	}
	saved_fov.get_or_insert(p.fov);
	let c = sc.c.unwrap_or(0.0);
	let rot = Quat::from_rotation_y(sc.yaw);
	let (fwd, right, up) = (rot * Vec3::NEG_Z, rot * Vec3::X, Vec3::Y);
	let eye = face(sc.seat, sc.yaw);
	let Some((sg, size)) = screens.iter().next().map(|(g, s)| (g.compute_transform(), s.size)) else {
		return;
	};
	let screen = sg.translation;
	let normal = sg.rotation * Vec3::Z;
	if c < PUSH {
		// From in front, between you and the set: you, sat there, lit by it.
		let k = ease((c - CUT) / (PUSH - CUT));
		p.fov = 36f32.to_radians();
		let at = eye + fwd * (0.95 - 0.22 * k) + right * 0.1 - up * 0.1;
		*t = Transform::from_translation(at).looking_at(eye - up * 0.03, Vec3::Y);
		FOCUS.store(at.distance(eye).to_bits(), Ordering::Relaxed);
	} else {
		// From behind you, over your shoulder, in until the screen is all there is.
		let k = ease((c - PUSH) / (FULL - PUSH));
		let vfov = 40f32.to_radians();
		p.fov = (46.0 + (40.0 - 46.0) * k).to_radians();
		let tan = (vfov * 0.5).tan();
		let fill = ((size.x * 0.5) / (tan * p.aspect_ratio)).min((size.y * 0.5) / tan) * 0.94;
		let from = eye - fwd * 0.6 + up * 0.3 + right * 0.4;
		let to = screen + normal * fill;
		let at = from.lerp(to, k);
		let look = (eye + fwd * 1.0).lerp(screen, ease(k * 1.6));
		*t = Transform::from_translation(at).looking_at(look, Vec3::Y);
		FOCUS.store(at.distance(screen).max(0.1).to_bits(), Ordering::Relaxed);
	}
}

/// While you're sat there, nothing else on screen (the map, the objective, the hand).
fn hide_ui(
	mut sc: ResMut<Scene>,
	mut roots: Query<(Entity, &mut Visibility), (With<Node>, Without<ChildOf>, Without<TvUi>)>
) {
	if !sc.set {
		return;
	}
	for (e, mut v) in &mut roots {
		if *v != Visibility::Hidden {
			if !sc.hidden.iter().any(|(h, _)| *h == e) {
				let was = *v;
				sc.hidden.push((e, was));
			}
			*v = Visibility::Hidden;
		}
	}
}

/// `--tv-test`: walk up to the chair, sit through some of it, look away; screenshots
/// of each shot in shots/tv_*.png.
#[allow(clippy::too_many_arguments)]
fn test(
	time: Res<Time>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut player: ResMut<Player>,
	sc: Res<Scene>,
	chairs: Query<&TvChair>,
	mut st: Local<(bool, usize, f32)>,
	mut commands: Commands,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	keys.release(KeyCode::Space);
	if t < 6.0 {
		return;
	}
	let Some(chair) = chairs.iter().next() else { return };
	if !st.0 {
		st.0 = true;
		let rot = Quat::from_rotation_y(chair.yaw);
		player.pos = Vec3::new(chair.seat.x, chair.seat.y - 0.46, chair.seat.z) - rot * Vec3::NEG_Z * 0.8;
		player.yaw = chair.yaw;
		info!("tv-test: at the chair");
		return;
	}
	let shots = [
		(0.3f32, "tv_0"),
		(2.6, "tv_1"),
		(5.6, "tv_2"),
		(7.3, "tv_3"),
		(10.5, "tv_4")
	];
	match sc.c {
		Some(c) => {
			st.2 = t;
			if let Some((_, name)) = shots.get(st.1).filter(|(at, _)| c >= *at && sc.ending.is_none()) {
				info!("tv-test: {name} at {c:.1}");
				commands
					.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
					.observe(bevy::render::view::screenshot::save_to_disk(format!(
						"shots/{name}.png"
					)));
				st.1 += 1;
			}
			if st.1 >= shots.len() && c > 12.0 && sc.ending.is_none() {
				keys.press(KeyCode::Space);
			}
		}
		None if st.1 >= shots.len() => {
			if st.1 == shots.len() && t - st.2 > 1.5 {
				info!("tv-test: stood up at {:?}", player.pos);
				commands
					.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
					.observe(bevy::render::view::screenshot::save_to_disk("shots/tv_5.png"));
				st.1 += 1;
			} else if st.1 > shots.len() && t - st.2 > 3.0 {
				exit.write(AppExit::Success);
			}
		}
		None => {
			if t > 30.0 {
				warn!("tv-test: the scene never started (player at {:?})", player.pos);
				exit.write(AppExit::Success);
			}
		}
	}
}
