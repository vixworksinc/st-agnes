//! The systems of the Slender egg.

use bevy::{
	audio::{AudioSinkPlayback, Volume},
	prelude::*
};

use super::{
	audio::SlenderSounds,
	logic::{self, Out, Phase, Senses, View, CATCH_DIST, MIN_RUN_SECS, PAGES},
	pages::{self, ReaderRoot},
	spawn::{self, Bit, Figure, Joint, Page},
	Slender, Take, Truce
};
use crate::{
	backrooms::{levels, Backrooms},
	guard::{Guard, Mode},
	hud::Face,
	interact::InteractState,
	player::{Player, WorldCamera},
	settings::Settings,
	story::{Outcome, RoomList, Story, Subtitles},
	world::Colliders,
	Controls
};

/// Which loop a looping sound entity is.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Loop {
	Drone,
	Ring,
	Beat,
	Hiss
}

/// The corner counter.
#[derive(Component)]
pub struct Counter;

const REACH: f32 = 2.7;

pub fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut sources: ResMut<Assets<AudioSource>>
) {
	let root = commands.spawn((Figure, Transform::default(), Visibility::Hidden)).id();
	spawn::figure(&mut commands, &mut meshes, &mut mats, root);
	let sounds = SlenderSounds::new(&mut sources);
	for (kind, h) in [
		(Loop::Drone, &sounds.drone),
		(Loop::Ring, &sounds.ring),
		(Loop::Beat, &sounds.beat),
		(Loop::Hiss, &sounds.hiss)
	] {
		commands.spawn((
			kind,
			AudioPlayer::new(h.clone()),
			PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))
		));
	}
	commands.insert_resource(sounds);
	// Small, low and easy to miss, like a note scratched on the tape.
	commands.spawn((
		Counter,
		Text::new(""),
		TextFont {
			font_size: FontSize::Px(15.0),
			..default()
		},
		Face::Osd,
		TextColor(Color::srgba(0.85, 0.82, 0.74, 0.0)),
		Node {
			position_type: PositionType::Absolute,
			right: Val::Percent(5.4),
			bottom: Val::Percent(8.6),
			..default()
		},
		GlobalZIndex(12),
		Pickable::IGNORE
	));
}

/// Put the pages in the world once the map and its rooms exist; the backrooms page
/// when the first backrooms level is built.
#[allow(clippy::too_many_arguments)]
pub fn place_pages(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	cols: Res<Colliders>,
	rooms: Res<RoomList>,
	title: Res<crate::title::Title>,
	world: Res<Backrooms>,
	there: Query<(), With<Page>>,
	mut state: Local<(u32, bool)>
) {
	// The world was built again: so are they.
	if state.0 == 10_000 && there.is_empty() {
		*state = (0, false);
	}
	if state.0 < 10_000 && !rooms.0.is_empty() && !title.on {
		state.0 += 1;
	}
	if state.0 == 30 {
		state.0 = 10_000;
		let c = &cols.0;
		for (i, from, dir) in spawn::CASTS {
			if let Some((at, n)) = spawn::snap_to_wall(c, from, dir, 8.0) {
				spawn::spawn_page(&mut commands, &mut meshes, &mut mats, &mut images, i, at, n);
			} else {
				warn!("slender: page {i} found no wall");
			}
		}
		if let Some(p) = spawn::woods_spot(&cols) {
			let toward = Vec3::new(-20.0, 0.0, 0.0);
			let (at, n) = spawn::dead_tree(&mut commands, &mut meshes, &mut mats, p, toward);
			spawn::spawn_page(&mut commands, &mut meshes, &mut mats, &mut images, 2, at, n);
		}
		for (i, name, h) in spawn::ROOMS {
			let Some((_, room)) = rooms.0.iter().find(|(n, _)| n == name) else {
				warn!("slender: no room {name}");
				continue;
			};
			match spawn::room_spot(c, room, spawn::floor_of(room), h, spawn::PAGE_SEED ^ (i as u64 * 7919)) {
				Some((at, n)) => {
					spawn::spawn_page(&mut commands, &mut meshes, &mut mats, &mut images, i, at, n);
					if i == 3 {
						spawn::vent_cover(&mut commands, &mut meshes, &mut mats, at, n);
					}
				}
				None => warn!("slender: page {i} found no wall in {name}")
			}
		}
	}
	if !state.1 {
		if let Some(lv) = world.level(0) {
			state.1 = true;
			if let Some((from, dir)) = spawn::backrooms_cast(lv) {
				if let Some((at, n)) = spawn::snap_to_wall(&cols.0, from, dir, 4.0) {
					spawn::spawn_page(&mut commands, &mut meshes, &mut mats, &mut images, 7, at, n);
				}
			}
		}
	}
}

/// The prompt and the E key for the page under the crosshair.
pub fn aim(
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	cols: Res<Colliders>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	pages: Query<&Page>,
	readers: Query<(), With<ReaderRoot>>,
	mut state: ResMut<InteractState>,
	mut take: MessageWriter<Take>
) {
	let Ok(cam) = cam.single() else { return };
	if !readers.is_empty() || controls.frozen {
		return;
	}
	let (o, d) = (cam.translation(), cam.forward().as_vec3());
	let Some((page, dist)) = pages
		.iter()
		.filter(|p| !p.taken)
		.filter_map(|p| p.bounds.ray(o, d).map(|t| (p, t)))
		.filter(|(_, t)| *t <= REACH)
		.min_by(|a, b| a.1.total_cmp(&b.1))
	else {
		return;
	};
	if cols.0.iter().filter_map(|c| c.ray(o, d)).any(|t| t + 0.05 < dist) {
		return;
	}
	state.prompt = Some(if crate::world::mall() { "Take the tape" } else { "Take the page" }.into());
	if controls.locked && keys.just_pressed(KeyCode::KeyE) {
		take.write(Take(page.index));
	}
}

/// A page is taken: hide it, show it, rustle, count it.
#[allow(clippy::too_many_arguments)]
pub fn take(
	mut commands: Commands,
	mut events: MessageReader<Take>,
	mut slender: ResMut<Slender>,
	mut images: ResMut<Assets<Image>>,
	reader: Res<pages::Reader>,
	sounds: Option<Res<SlenderSounds>>,
	settings: Res<Settings>,
	mut subs: ResMut<Subtitles>,
	mut pages_q: Query<(&mut Page, &mut Visibility)>
) {
	for Take(i) in events.read() {
		let i = *i % PAGES;
		if slender.got[i] {
			continue;
		}
		slender.got[i] = true;
		slender.counter = 8.0;
		for (mut p, mut v) in &mut pages_q {
			if p.index == i {
				p.taken = true;
				*v = Visibility::Hidden;
			}
		}
		let count = slender.count();
		// (There's nothing to read on a tape.)
		if !crate::world::mall() {
			reader
				.0
				.open(&mut commands, images.add(pages::image(i, spawn::PAGE_SEED)), i, count);
		}
		if let Some(s) = &sounds {
			commands.spawn((
				AudioPlayer::new(s.page.clone()),
				PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.8 * settings.effects))
			));
		}
		let line = match count {
			1 if crate::world::mall() => "A security tape. The label's been torn half off.",
			4 if crate::world::mall() => "Four. Same night on every one of them.",
			7 if crate::world::mall() => "One more.",
			8 if crate::world::mall() => "That's all eight. Now get out.",
			1 => "Someone scratched this in a hurry.",
			4 if crate::world::school() => "Four. These corridors weren't this long before.",
			8 if crate::world::school() => "That's all of them. Now get out.",
			4 => "Four. It feels like the trees are closer.",
			7 => "One more. I don't want to find it.",
			8 => "That's all of them. Something just stopped waiting.",
			_ => ""
		};
		if !line.is_empty() {
			subs.say(line, 3.4);
		}
	}
}

/// The page overlay: a few seconds, or E / Esc to put it away.
pub fn reader(
	mut commands: Commands,
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	mut roots: Query<(Entity, &mut ReaderRoot)>
) {
	for (e, mut r) in &mut roots {
		let first = r.left > 4.2;
		r.left -= time.delta_secs();
		let dismiss = !first && (keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::Escape));
		if r.left <= 0.0 || dismiss {
			commands.entity(e).despawn();
		}
	}
}

/// Whether the egg may run at all right now.
fn allowed(
	story: &Story,
	player: &Player,
	truce: &Truce,
	guards: &Query<&Guard>
) -> bool {
	let guard_busy = guards
		.iter()
		.any(|g| g.sees || matches!(g.mode, Mode::Chase | Mode::Tackle(_)) || logic::flat(g.pos, player.pos) < 12.0);
	story.outcome == Outcome::Playing
		&& story.intro_done
		&& story.run_time >= MIN_RUN_SECS
		&& story.struggle.is_none()
		&& story.ambush.is_none()
		&& story.fall.is_none()
		&& !story.all_files
		&& !story.fell
		&& !truce.0
		&& player.hide.is_none()
		&& !levels::inside(player.pos)
		&& !guard_busy
}

/// The tall man's mind: placing him, the jumpscare, the last chase.
#[allow(clippy::too_many_arguments)]
pub fn think(
	mut commands: Commands,
	time: Res<Time>,
	assets: Res<AssetServer>,
	settings: Res<Settings>,
	mut slender: ResMut<Slender>,
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut subs: ResMut<Subtitles>,
	truce: Res<Truce>,
	cols: Res<Colliders>,
	cam: Query<(&GlobalTransform, &Projection), With<WorldCamera>>,
	guards: Query<&Guard>,
	mut glitch: ResMut<crate::footage::Glitch>,
	mut pages_q: Query<(&mut Page, &mut Visibility)>
) {
	let dt = time.delta_secs().min(0.1);
	// A restart: a new run starts the pages and the tall man afresh.
	if story.run_time + 1.0 < slender.last_run {
		slender.reset();
		for (mut p, mut v) in &mut pages_q {
			p.taken = false;
			*v = Visibility::Inherited;
		}
	}
	slender.last_run = story.run_time;
	slender.cooldown = (slender.cooldown - dt).max(0.0);
	if slender.hold || story.outcome != Outcome::Playing {
		return;
	}
	let Ok((gt, proj)) = cam.single() else { return };
	let Projection::Perspective(p) = proj else { return };
	let view = View {
		eye:     gt.translation(),
		forward: gt.forward().as_vec3(),
		right:   gt.right().as_vec3(),
		up:      gt.up().as_vec3(),
		tan_v:   (p.fov * 0.5).tan(),
		tan_h:   (p.fov * 0.5).tan() * p.aspect_ratio
	};
	let pages = slender.count();
	let present = slender.pos.is_some();
	let observed = slender.pos.is_some_and(|at| logic::observed(&view, &cols.0, at, 1.0));
	slender.observed = observed;
	let active = allowed(&story, &player, &truce, &guards) && !slender.done;
	let senses = Senses {
		active,
		pages,
		observed,
		dist: slender.pos.map_or(f32::MAX, |p| logic::flat(p, player.pos)),
		present
	};
	if slender.cooldown > 0.0 {
		return;
	}
	match slender.brain.tick(&senses, dt) {
		Out::None => {}
		Out::Hide => slender.pos = None,
		Out::Place { dist, hidden } => {
			let final_chase = matches!(slender.brain.phase, Phase::Final(_));
			let wide = View {
				tan_h: view.tan_h * 1.45,
				tan_v: view.tan_v * 1.45,
				..view
			};
			let mut found = None;
			for k in 0..40 {
				// Closer on later tries: a spot with a clear line is worth a little extra.
				let d = dist * (1.0 - 0.012 * k as f32);
				let bearing = slender.brain.bearing(player.yaw, hidden);
				let at = logic::ring_point(player.pos, bearing, d);
				if !logic::fits(&cols.0, at) || !logic::fits(&cols.0, at + Vec3::Y * 0.01) {
					continue;
				}
				if guards.iter().any(|g| logic::flat(g.pos, at) < 14.0) {
					continue;
				}
				if hidden && logic::observed(&wide, &cols.0, at, 1.0) {
					continue;
				}
				// In the same room as you (or the same stretch of woods), not behind a wall.
				if logic::blocked(&cols.0, view.eye, at + Vec3::Y * 1.5) {
					continue;
				}
				found = Some(at);
				break;
			}
			match found {
				Some(at) => {
					slender.pos = Some(at);
					slender.yaw = logic::yaw_to(at, player.pos);
					if final_chase {
						glitch.0 = glitch.0.max(0.55);
					}
				}
				None => slender.cooldown = 0.5
			}
		}
		Out::Caught => {
			if crate::mods::god() {
				slender.pos = None;
				slender.brain.reset();
				return;
			}
			// He is in your face for the scream.
			let to = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
			let at = player.pos + to * 1.25;
			slender.pos = Some(at);
			slender.yaw = logic::yaw_to(at, player.pos);
			player.pitch = 0.32;
			story.outcome = Outcome::Caught("It was right behind you.".into());
			glitch.0 = 1.0;
			let v = Volume::Linear(settings.effects.max(0.2));
			for path in ["audio/sfx/screamer.mp3", "audio/sfx/jumpscare.mp3"] {
				commands.spawn((
					AudioPlayer::new(assets.load(path)),
					PlaybackSettings::DESPAWN.with_volume(v)
				));
			}
		}
		Out::Vanish => {
			slender.pos = None;
			slender.done = true;
			subs.say("true", 6.0);
			slender.counter = 6.0;
		}
	}
}

/// Put the figure where he stands, facing you; hidden when he is not out.
pub fn body(
	slender: Res<Slender>,
	mut fig: Query<(&mut Transform, &mut Visibility), With<Figure>>
) {
	let Ok((mut t, mut v)) = fig.single_mut() else { return };
	match slender.pos {
		Some(p) => {
			t.translation = p;
			t.rotation = Quat::from_rotation_y(slender.yaw);
			*v = Visibility::Inherited;
		}
		None => *v = Visibility::Hidden
	}
}

/// Idle: arms hanging and swaying, the head slowly cocked; a shudder when he is near.
pub fn pose(
	time: Res<Time>,
	slender: Res<Slender>,
	player: Res<Player>,
	mut joints: Query<(&Joint, &mut Transform)>
) {
	let t = time.elapsed_secs();
	let near = slender
		.pos
		.map_or(0.0, |p| logic::proximity(logic::flat(p, player.pos)));
	let shake = (t * 41.0).sin() * 0.012 * near * near;
	for (j, mut tr) in &mut joints {
		let s = if j.side == 0 { -1.0 } else { 1.0 };
		tr.rotation = match j.bit {
			Bit::Spine => Quat::from_rotation_z((t * 0.4).sin() * 0.012 + shake) * Quat::from_rotation_x(0.03),
			Bit::Shoulder => {
				Quat::from_rotation_z(s * (0.07 + 0.02 * (t * 0.5 + s).sin()))
					* Quat::from_rotation_x(0.04 * (t * 0.6 + s).sin())
			}
			Bit::Elbow => Quat::from_rotation_x(-0.08 + 0.03 * (t * 0.7 + s * 2.0).sin()),
			Bit::Neck => Quat::from_rotation_x(0.08),
			Bit::Head => {
				Quat::from_rotation_z(0.28 + 0.06 * (t * 0.23).sin()) * Quat::from_rotation_x(-0.1 + shake * 6.0)
			}
		};
	}
}

/// Static on the screen and the sounds, by how near he is and whether you are looking.
pub fn feel(
	time: Res<Time>,
	slender: Res<Slender>,
	story: Res<Story>,
	player: Res<Player>,
	settings: Res<Settings>,
	mut glitch: ResMut<crate::footage::Glitch>,
	mut loops: Query<(&Loop, &mut AudioSink)>,
	mut smooth: Local<[f32; 4]>
) {
	let dt = time.delta_secs().min(0.1);
	let pages = slender.count();
	let live = story.outcome == Outcome::Playing || matches!(story.outcome, Outcome::Caught(_));
	let (dist, out) = match slender.pos {
		Some(p) if live => (logic::flat(p, player.pos), true),
		_ => (f32::MAX, false)
	};
	let prox = if out { logic::proximity(dist) } else { 0.0 };
	let stat = if out {
		let final_chase = matches!(slender.brain.phase, Phase::Final(_));
		let s = logic::static_level(dist, slender.observed, pages);
		if final_chase {
			s.max(0.3 + 0.2 * (time.elapsed_secs() * 9.0).sin().abs())
		} else {
			s
		}
	} else {
		0.0
	};
	if stat > 0.0 {
		glitch.0 = glitch.0.max(stat);
	}
	let near_catch = if out && dist < CATCH_DIST + 6.0 { 1.0 } else { 0.0 };
	let targets = [
		prox.powf(1.3) * 0.9,
		prox.powf(2.2) * 0.3 + near_catch * 0.1,
		prox.powf(1.5) * 0.95,
		stat * 0.55
	];
	for (i, t) in targets.iter().enumerate() {
		// Swell in over a second or so, die away a little faster.
		let rate = if *t > smooth[i] { 0.9 } else { 1.6 };
		smooth[i] += (t - smooth[i]) * (1.0 - (-rate * dt * 3.0).exp());
	}
	for (kind, mut sink) in &mut loops {
		let (i, speed) = match kind {
			Loop::Drone => (0, 1.0),
			Loop::Ring => (1, 1.0),
			Loop::Beat => (2, 0.8 + 0.9 * prox),
			Loop::Hiss => (3, 1.0)
		};
		sink.set_volume(Volume::Linear(smooth[i] * settings.effects.clamp(0.0, 1.5)));
		sink.set_speed(speed);
	}
}

/// "Pages: n/8", tiny in the corner, and gone a few seconds after.
pub fn counter(
	time: Res<Time>,
	mut slender: ResMut<Slender>,
	mut text: Query<(&mut Text, &mut TextColor), With<Counter>>
) {
	slender.counter = (slender.counter - time.delta_secs()).max(0.0);
	let Ok((mut t, mut c)) = text.single_mut() else { return };
	let what = if crate::world::mall() { "Tapes" } else { "Pages" };
	let s = format!("{what}: {}/{}", slender.count(), PAGES);
	if t.0 != s {
		t.0 = s;
	}
	let a = (slender.counter / 2.0).min(1.0) * 0.55;
	c.0 = Color::srgba(0.85, 0.82, 0.74, a);
}
