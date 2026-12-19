//! The party and trip, in the ECS: the trip's lifecycle, eating mushrooms, the mirror ball
//! that starts the party, the party's flow (fade, stage, dancing, credits, wake up), the
//! dancers, the lights, the particles and the camera.

use bevy::{light::NotShadowCaster, prelude::*};

use super::{
	audio::{self, Sounds},
	dance::{self, Dance, Style},
	logic,
	spawn::{self, Kit, Patch, Spot, STAGE},
	Flow, Party, Saved, StageRoot
};
use crate::{
	characters::{frame, pose as siren_pose, Joint, JointKind, PartKind, SirenJoint, SirenPart},
	film::TripLook,
	guard::Guard,
	interact::InteractState,
	player::{Player, WorldCamera},
	settings::Settings,
	story::{Outcome, Story, Subtitles},
	textures::Rng,
	world::{Colliders, MapChoice},
	Controls
};

/// How long the party lasts before the fade: the credits take this long.
pub const PARTY_SECS: f32 = 78.0;
/// Seconds between one dancer's line and the next.
const SNORT_EVERY: f32 = 7.5;
/// Particles at most.
const MAX_PARTICLES: usize = 320;

pub struct PartySystems;

impl Plugin for PartySystems {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(
			Update,
			(
				sync_settings,
				spawn_world_bits,
				trip_lifecycle,
				eat_patches.after(crate::interact::interact),
				trinket.after(crate::interact::interact),
				flow,
				table_hold.after(crate::interact::interact),
				overlay,
				credits,
				audio::drive,
				(
					trip_world,
					stage_lights,
					orbiters,
					strobe,
					particles_emit,
					particles_update
				)
			)
				.run_if(resource_equals(MapChoice::Abandoned))
		)
		.add_systems(
			Update,
			ambient
				.after(crate::render::darkness::follow_ambient)
				.run_if(resource_equals(MapChoice::Abandoned))
		)
		.add_systems(
			PostUpdate,
			(attach_hats, dancers_move, dancers_joints, dancer_extras, camera_dance)
				.chain()
				.before(TransformSystems::Propagate)
				.run_if(resource_equals(MapChoice::Abandoned))
		);
	}
}

fn sync_settings(
	settings: Res<Settings>,
	mut party: ResMut<Party>
) {
	if party.reduce != settings.reduce_flashing {
		party.reduce = settings.reduce_flashing;
	}
}

/// The patches and the mirror ball, once the map is up (and again after a restart).
fn spawn_world_bits(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	kit: Option<Res<Kit>>,
	nav: Option<Res<crate::guard::NavGraph>>,
	existing: Query<(), With<Patch>>
) {
	let (Some(kit), Some(_)) = (kit, nav) else { return };
	if !existing.is_empty() {
		return;
	}
	for (i, (at, blue)) in spawn::PATCHES.iter().enumerate() {
		spawn::spawn_patch(&mut commands, &kit, *at, *blue, 90 + i as u64);
	}
	spawn::spawn_trinket(&mut commands, &mut meshes, &kit, spawn::BALL_SPOT);
}

/// The trip's own clock, and when it ends: caught or dead (the outcome is no longer
/// Playing), back at the title menu, or a new run starting.
fn trip_lifecycle(
	time: Res<Time>,
	mut party: ResMut<Party>,
	story: Res<Story>,
	title: Res<crate::title::Title>,
	menu: Res<crate::settings::Menu>,
	mut look: ResMut<TripLook>
) {
	let dt = time.delta_secs().min(0.1);
	party.clock += dt;
	let over = story.outcome != Outcome::Playing || title.on || menu.restart;
	if over && party.flow == Flow::Idle {
		party.trip.end();
	}
	party.trip.tick(dt);
	party.player_hyper = (party.player_hyper - dt / 30.0).max(0.0);
	let (s, f) = (party.trip.level(), logic::flash_scale(party.reduce));
	if look.strength != s || look.flash != f {
		look.strength = s;
		look.flash = f;
	}
}

/// What the crosshair is on, roughly: within `reach` and in front.
fn looking_at(
	cam: &GlobalTransform,
	target: Vec3,
	reach: f32,
	cone: f32
) -> bool {
	let to = target - cam.translation();
	let d = to.length();
	d < reach && (d < 0.8 || cam.forward().as_vec3().dot(to / d) > cone)
}

fn can_act(
	controls: &Controls,
	story: &Story,
	party: &Party
) -> bool {
	controls.locked
		&& !controls.frozen
		&& story.outcome == Outcome::Playing
		&& story.struggle.is_none()
		&& party.flow == Flow::Idle
}

#[allow(clippy::too_many_arguments)]
fn eat_patches(
	mut commands: Commands,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	story: Res<Story>,
	settings: Res<Settings>,
	sounds: Option<Res<Sounds>>,
	mut party: ResMut<Party>,
	mut subs: ResMut<Subtitles>,
	mut state: ResMut<InteractState>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut patches: Query<(Entity, &mut Patch, &GlobalTransform)>
) {
	let Ok(cam) = cam.single() else { return };
	if !can_act(&controls, &story, &party) {
		return;
	}
	for (e, mut p, at) in &mut patches {
		if p.eaten || !looking_at(cam, at.translation() + Vec3::Y * 0.2, 2.4, 0.8) {
			continue;
		}
		state.prompt = Some("Eat the mushrooms".into());
		if keys.just_pressed(KeyCode::KeyE) {
			p.eaten = true;
			commands.entity(e).despawn_related::<Children>();
			if let Some(s) = &sounds {
				audio::play_once(&mut commands, &settings, &s.munch, 1.0);
			}
			if party.trip.active() {
				subs.say("More? Sure. Why not.", 3.0);
			} else {
				subs.say("Oh. That was not a normal mushroom.", 3.5);
				subs.say("...the walls are breathing. They have good rhythm.", 4.5);
			}
			// A second helping while already tripping does not stack past the peak.
			party.trip.begin();
		}
		return;
	}
}

#[allow(clippy::too_many_arguments)]
fn trinket(
	mut commands: Commands,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	story: Res<Story>,
	settings: Res<Settings>,
	sounds: Option<Res<Sounds>>,
	mut party: ResMut<Party>,
	mut state: ResMut<InteractState>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	balls: Query<(Entity, &GlobalTransform), With<spawn::Trinket>>
) {
	let Ok(cam) = cam.single() else { return };
	if !can_act(&controls, &story, &party) {
		return;
	}
	for (e, at) in &balls {
		if !looking_at(cam, at.translation() + Vec3::Y * 0.35, 2.6, 0.85) {
			continue;
		}
		state.prompt = Some("Press E: the tiny mirror ball".into());
		if keys.just_pressed(KeyCode::KeyE) {
			party.flow = Flow::GoingOut(0.0);
			party.t = 0.0;
			commands.entity(e).despawn_related::<Children>();
			commands.entity(e).despawn();
			if let Some(s) = &sounds {
				audio::play_once(&mut commands, &settings, &s.sparkle, 1.0);
			}
		}
		return;
	}
}

// ---- the party's flow ---------------------------------------------------------

#[derive(Component)]
pub struct Dancer {
	pub kind:   Style,
	pub slot:   usize,
	pub offset: f32,
	pub hyper:  f32,
	pub snort:  Option<f32>,
	pub stage:  bool,
	pub pose:   Dance,
	pub appear: f32,
	pub wailed: i64
}

fn new_dancer(
	kind: Style,
	slot: usize,
	stage: bool
) -> Dancer {
	Dancer {
		kind,
		slot,
		offset: slot as f32 * 0.37,
		hyper: if stage { 0.0 } else { 0.55 },
		snort: None,
		stage,
		pose: Dance::default(),
		appear: if stage { 1.0 } else { 0.0 },
		wailed: -1
	}
}

#[allow(clippy::too_many_arguments)]
fn flow(
	mut commands: Commands,
	time: Res<Time>,
	mut party: ResMut<Party>,
	mut player: ResMut<Player>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	kit: Option<Res<Kit>>,
	mut colliders: ResMut<Colliders>,
	mut guards: Query<&mut Guard>,
	mut stage: Query<&mut Visibility, With<StageRoot>>,
	mut subs: ResMut<Subtitles>,
	mut duck: ResMut<crate::audio::MusicDuck>,
	particles: Query<Entity, With<Particle>>,
	dancers: Query<Entity, (With<Dancer>, Without<Hallu>)>
) {
	let dt = time.delta_secs().min(0.1);
	let Some(kit) = kit else { return };
	match party.flow {
		Flow::Idle => {}
		Flow::GoingOut(t) => {
			let t = t + dt;
			party.fade = logic::smooth(t / 1.4);
			party.flow = Flow::GoingOut(t);
			if t >= 1.6 {
				if !party.stage_built {
					let root = commands
						.spawn((StageRoot, Transform::IDENTITY, Visibility::default()))
						.id();
					spawn::build_stage(&mut commands, &mut meshes, &mut mats, &kit, &mut colliders, root);
					for (slot, (kind, hat)) in [
						(Style::Guard, 0usize),
						(Style::Siren, 3),
						(Style::Guard, 1),
						(Style::Guard, 6)
					]
					.into_iter()
					.enumerate()
					{
						let at = STAGE + Vec3::new(3.0, 0.0, 0.0);
						let e = match kind {
							Style::Guard => spawn::spawn_guard_dancer(
								&mut commands,
								&mut meshes,
								&mut mats,
								&mut images,
								&kit,
								at,
								hat
							),
							Style::Siren => spawn::spawn_siren_dancer(&mut commands, &mut meshes, &mut mats, &kit, at)
						};
						commands.entity(e).insert(new_dancer(kind, slot, true));
						commands.entity(root).add_child(e);
					}
					party.stage_built = true;
				}
				for mut v in &mut stage {
					*v = Visibility::Inherited;
				}
				party.saved = Some(Saved {
					pos:   player.pos,
					yaw:   player.yaw,
					pitch: player.pitch
				});
				// The guard stays where he is, doing nothing, while you are away.
				for mut g in &mut guards {
					party.guard_held = Some(g.held);
					g.held = true;
				}
				player.pos = STAGE + Vec3::new(0.0, 0.0, 6.5);
				player.vel = Vec3::ZERO;
				player.yaw = 0.0;
				player.pitch = 0.12;
				party.trip.begin_held();
				party.next_snort = 5.0;
				party.turn = 0;
				party.t = 0.0;
				party.flow = Flow::Dancing;
				subs.say("DANCE.", 2.5);
			}
		}
		Flow::Dancing => {
			party.t += dt;
			let t = party.t;
			party.fade = if t < 1.6 { 1.0 - logic::smooth(t / 1.6) } else { 0.0 };
			// The director: every so often the next dancer goes to the table.
			if party.t >= party.next_snort {
				party.next_snort = party.t + SNORT_EVERY;
				let order: Vec<Entity> = dancers.iter().collect();
				if !order.is_empty() {
					let turn = party.turn;
					party.turn += 1;
					let pick = order[turn % order.len()];
					commands.queue(move |world: &mut World| {
						let mut busy = false;
						let mut q = world.query::<&Dancer>();
						for d in q.iter(world) {
							busy |= d.snort.is_some();
						}
						if !busy {
							if let Some(mut d) = world.get_mut::<Dancer>(pick) {
								d.snort = Some(0.0);
							}
						}
					});
				}
			}
			if party.t >= party.duration {
				party.flow = Flow::GoingHome(0.0);
			}
		}
		Flow::GoingHome(t) => {
			party.t += dt;
			let t = t + dt;
			party.fade = logic::smooth(t / 2.2);
			party.flow = Flow::GoingHome(t);
			if t >= 2.4 {
				if let Some(s) = party.saved.take() {
					player.pos = s.pos;
					player.yaw = s.yaw;
					player.pitch = s.pitch;
					player.vel = Vec3::ZERO;
				}
				if let Some(held) = party.guard_held.take() {
					for mut g in &mut guards {
						g.held = held;
					}
				}
				for mut v in &mut stage {
					*v = Visibility::Hidden;
				}
				for e in &particles {
					commands.entity(e).despawn();
				}
				party.trip.reset();
				duck.0 = 1.0;
				party.player_hyper = 0.0;
				party.flow = Flow::Waking(0.0);
				subs.say("...You were never there. Probably.", 4.0);
			}
		}
		Flow::Waking(t) => {
			let t = t + dt;
			party.fade = 1.0 - logic::smooth(t / 1.6);
			party.flow = if t > 1.8 { Flow::Idle } else { Flow::Waking(t) };
			if t > 1.8 {
				party.fade = 0.0;
			}
		}
	}
}

/// Hold E at the table.
#[allow(clippy::too_many_arguments)]
fn table_hold(
	mut commands: Commands,
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	settings: Res<Settings>,
	sounds: Option<Res<Sounds>>,
	player: Res<Player>,
	mut party: ResMut<Party>,
	mut state: ResMut<InteractState>,
	mut subs: ResMut<Subtitles>
) {
	if party.flow != Flow::Dancing || party.t < 2.0 {
		party.hold = 0.0;
		return;
	}
	let near = Vec2::new(player.pos.x - STAGE.x, player.pos.z - STAGE.z);
	if near.x.abs() > 2.9 || near.y.abs() > 2.3 {
		party.hold = 0.0;
		return;
	}
	state.prompt = Some("Hold E: snort a line of disco dust".into());
	if keys.pressed(KeyCode::KeyE) {
		party.hold += time.delta_secs();
		if party.hold >= 1.3 && party.player_hyper < 0.5 {
			party.player_hyper = 1.0;
			party.hold = 0.0;
			if let Some(s) = &sounds {
				audio::play_once(&mut commands, &settings, &s.sparkle, 1.0);
			}
			subs.say("WOOOO! Your pupils are applauding.", 3.0);
		}
	} else {
		party.hold = 0.0;
	}
}

// ---- the overlay and the credits ---------------------------------------------

#[derive(Component)]
struct FadeOverlay;
#[derive(Component)]
struct CreditText;

fn overlay(
	mut commands: Commands,
	party: Res<Party>,
	mut q: Query<&mut BackgroundColor, With<FadeOverlay>>,
	have: Query<(), With<FadeOverlay>>
) {
	if have.is_empty() {
		commands
			.spawn((
				FadeOverlay,
				Node {
					position_type: PositionType::Absolute,
					width: Val::Percent(100.0),
					height: Val::Percent(100.0),
					justify_content: JustifyContent::Center,
					align_items: AlignItems::FlexEnd,
					padding: UiRect::bottom(Val::Percent(9.0)),
					..default()
				},
				BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
				GlobalZIndex(900)
			))
			.with_children(|c| {
				c.spawn((
					CreditText,
					Text::new(""),
					TextFont {
						font_size: FontSize::Px(38.0),
						..default()
					},
					TextColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
					TextLayout::justify(Justify::Center)
				));
			});
		return;
	}
	for mut bg in &mut q {
		let a = party.fade.clamp(0.0, 1.0);
		if bg.0.alpha() != a {
			bg.0 = Color::srgba(0.0, 0.0, 0.0, a);
		}
	}
}

/// (seconds in, line). Each shows for about six seconds.
pub const CREDITS: &[(f32, &str)] = &[
	(3.0, "ST. AGNES: THE AFTER PARTY"),
	(
		11.0,
		"Starring: a guard with moves, two guards with worse moves,\nand a very tall man with a loudspeaker for a head"
	),
	(21.0, "Choreography by the bass line"),
	(31.0, "Music: made of maths, no instruments were harmed"),
	(
		41.0,
		"No lines were taken seriously.\nThe dust is cartoon dust. Do not try this at home."
	),
	(52.0, "The mushrooms are not endorsed by the management"),
	(63.0, "The player wishes to thank their legs"),
	(71.0, "THANKS FOR DANCING")
];

/// The line showing at `t` seconds, and how opaque (0..1): fades in and out over a second.
pub fn credit_at(t: f32) -> Option<(&'static str, f32)> {
	for (i, (at, line)) in CREDITS.iter().enumerate() {
		let len = if i + 1 == CREDITS.len() { 7.0 } else { 7.5 };
		let u = t - at;
		if (0.0..len).contains(&u) {
			return Some((line, (u.min(len - u) / 1.0).clamp(0.0, 1.0)));
		}
	}
	None
}

fn credits(
	party: Res<Party>,
	mut q: Query<(&mut Text, &mut TextColor), With<CreditText>>
) {
	for (mut text, mut col) in &mut q {
		let (line, a) = if party.flow == Flow::Dancing || matches!(party.flow, Flow::GoingHome(_)) {
			credit_at(party.t).unwrap_or(("", 0.0))
		} else {
			("", 0.0)
		};
		if text.0 != line {
			text.0 = line.to_string();
		}
		col.0 = Color::srgba(1.0, 0.95, 0.5, a);
	}
}

// ---- lights ---------------------------------------------------------------------

fn stage_lights(
	party: Res<Party>,
	kit: Option<Res<Kit>>,
	mut balls: Query<(&mut spawn::DiscoBall, &mut Transform, Option<&TripBall>)>,
	mut spots: Query<(&Spot, &mut SpotLight)>,
	mut tiles: Query<(&spawn::FloorTile, &mut MeshMaterial3d<StandardMaterial>)>,
	mut lasers: Query<(&spawn::Laser, &mut Transform), Without<spawn::DiscoBall>>,
	mut speakers: Query<&mut Transform, (With<spawn::Speaker>, Without<spawn::Laser>, Without<spawn::DiscoBall>)>
) {
	let Some(kit) = kit else { return };
	let t = party.clock;
	let beats = dance::beats(t, dance::BPM);
	for (mut b, mut tr, trip) in &mut balls {
		b.spin = t * 0.7;
		tr.rotation = Quat::from_rotation_y(b.spin) * Quat::from_rotation_z(0.18 * (t * 0.4).sin());
		if trip.is_some() {
			// Scale is the trip's job.
		}
	}
	// The spots keep their colours but step through the palette every four beats.
	let step = (beats / 4.0).floor() as usize;
	for (s, mut l) in &mut spots {
		let c = spawn::palette_color(s.0 + step);
		if l.color != c {
			l.color = c;
		}
	}
	if party.partying() {
		let every = if party.reduce { 4.0 } else { 2.0 };
		let k = (beats / every).floor() as usize;
		for (tile, mut m) in &mut tiles {
			let hot = (tile.x + tile.z) % 2 == 0;
			let i = if hot { (k * 2) % 8 } else { (k * 2 + 3) % 8 };
			let h = &kit.tile_mats[i];
			if m.0 != *h {
				m.0 = h.clone();
			}
		}
		let c = Vec3::new(STAGE.x, spawn::BALL_Y - 0.6, STAGE.z);
		for (l, mut tr) in &mut lasers {
			let i = l.index as f32;
			let dir = if l.index % 2 == 0 { 1.0 } else { -1.0 };
			let rot = Quat::from_rotation_y(t * 0.7 * dir + i * 0.8)
				* Quat::from_rotation_x(-0.32 - 0.28 * (t * 0.9 + i).sin());
			tr.rotation = rot;
			tr.translation = c + rot * Vec3::new(0.0, 0.0, -12.0);
		}
		let thump = dance::pulse(dance::beat_phase(t, dance::BPM));
		for mut tr in &mut speakers {
			tr.scale = Vec3::new(1.0 + 0.02 * thump, 1.0 + 0.02 * thump, 1.0 + 0.03 * thump);
		}
	}
}

fn orbiters(
	party: Res<Party>,
	mut q: Query<(&spawn::Orbiter, &mut PointLight, &mut Transform)>
) {
	let t = party.clock;
	for (o, mut l, mut tr) in &mut q {
		let a = t * 0.5 + o.0 as f32 * std::f32::consts::FRAC_PI_2;
		tr.translation = STAGE + Vec3::new(a.cos() * 5.2, 3.4 + (t * 0.8 + o.0 as f32).sin() * 0.8, a.sin() * 5.2);
		l.color = Color::hsl((t * 40.0 + o.0 as f32 * 90.0).rem_euclid(360.0), 1.0, 0.55);
	}
}

/// The strobe: a gentle swell with Reduce flashing on, a quick (but under 3 Hz) pulse off,
/// and only in the "drop" of every eighth bar.
fn strobe(
	party: Res<Party>,
	mut q: Query<&mut PointLight, With<spawn::Strobe>>
) {
	let beats = dance::beats(party.clock, dance::BPM);
	let drop = party.partying() && (beats / 4.0) % 16.0 > 13.0;
	for mut l in &mut q {
		let want = if drop {
			logic::pulse(party.clock, 2.0, party.reduce) * if party.reduce { 400_000.0 } else { 2_500_000.0 }
		} else {
			0.0
		};
		if (l.intensity - want).abs() > 1.0 {
			l.intensity = want;
		}
	}
}

// ---- the trip in the world --------------------------------------------------------

#[derive(Component)]
pub struct TripBall;
#[derive(Component)]
pub struct TripLight(usize);
#[derive(Component)]
pub struct Hallu;

#[allow(clippy::too_many_arguments)]
fn trip_world(
	mut commands: Commands,
	party: Res<Party>,
	player: Res<Player>,
	time: Res<Time>,
	kit: Option<Res<Kit>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut balls: Query<(&mut Transform, &mut Visibility), (With<TripBall>, Without<TripLight>, Without<Hallu>)>,
	mut lights: Query<(&TripLight, &mut PointLight, &mut Transform), (Without<TripBall>, Without<Hallu>)>,
	mut hallu: Query<(Entity, &mut Dancer), With<Hallu>>,
	have_ball: Query<(), With<TripBall>>
) {
	let Some(kit) = kit else { return };
	let level = party.trip.level();
	let live = party.flow == Flow::Idle && level > 0.01;
	let t = party.clock;
	if !live {
		for (e, _) in &hallu {
			commands.entity(e).despawn();
		}
		for (_, mut v) in &mut balls {
			*v = Visibility::Hidden;
		}
		for (_, mut l, _) in &mut lights {
			l.intensity = 0.0;
		}
		return;
	}
	if have_ball.is_empty() {
		let b = spawn::spawn_disco_ball(
			&mut commands,
			&mut meshes,
			&mut mats,
			player.pos + Vec3::Y * 3.0,
			0.5,
			8,
			1_500_000.0
		);
		commands.entity(b).insert(TripBall);
		for i in 0..3 {
			commands.spawn((
				TripLight(i),
				PointLight {
					color: Color::WHITE,
					intensity: 0.0,
					range: 14.0,
					..default()
				},
				Transform::default()
			));
		}
	}
	let dt = time.delta_secs().min(0.1);
	// The ball hangs where you are looking, drifting after your gaze.
	let look = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
	let want = player.pos + look * 4.8 + Vec3::Y * (2.7 + 0.25 * (t * 0.7).sin());
	for (mut tr, mut v) in &mut balls {
		*v = Visibility::Inherited;
		tr.translation = tr.translation.lerp(want, (dt * 2.0).min(1.0));
		tr.scale = Vec3::splat(logic::smooth(level * 1.4));
	}
	for (l, mut pl, mut tr) in &mut lights {
		let a = t * 0.6 + l.0 as f32 * 2.1;
		tr.translation = player.pos + Vec3::new(a.cos() * 2.6, 1.6 + (t * 0.9 + l.0 as f32).sin() * 0.6, a.sin() * 2.6);
		pl.color = Color::hsl((t * 55.0 + l.0 as f32 * 120.0).rem_euclid(360.0), 1.0, 0.55);
		pl.intensity = 260_000.0 * level;
	}
	// Hallucinated dancers round you (guards and Siren Head), once it is properly on.
	if level > 0.3 && hallu.is_empty() {
		for (slot, kind) in [Style::Guard, Style::Siren, Style::Guard].into_iter().enumerate() {
			let e = match kind {
				Style::Guard => spawn::spawn_guard_dancer(
					&mut commands,
					&mut meshes,
					&mut mats,
					&mut images,
					&kit,
					player.pos,
					slot + 2
				),
				Style::Siren => spawn::spawn_siren_dancer(&mut commands, &mut meshes, &mut mats, &kit, player.pos)
			};
			commands.entity(e).insert((new_dancer(kind, slot, false), Hallu));
		}
	}
	for (_, mut d) in &mut hallu {
		d.appear = (d.appear + dt * 0.5).min(logic::smooth((level - 0.3) / 0.5));
	}
}

fn ambient(
	party: Res<Party>,
	player: Res<Player>,
	mut ambient: ResMut<GlobalAmbientLight>,
	mut dirty: Local<bool>
) {
	let level = party.trip.level();
	let t = party.clock;
	if party.flow == Flow::Dancing || matches!(party.flow, Flow::GoingHome(_)) {
		ambient.brightness = 22.0;
		ambient.color = Color::hsl((t * 30.0).rem_euclid(360.0), 0.9, 0.6);
		*dirty = true;
	} else if level > 0.01 {
		ambient.brightness = crate::render::darkness::ambient_at(player.pos) + 30.0 * level;
		ambient.color = Color::hsl((t * 45.0).rem_euclid(360.0), 0.9, 0.6);
		*dirty = true;
	} else if *dirty {
		*dirty = false;
		ambient.color = crate::render::darkness::AMBIENT_COLOR;
	}
}

// ---- particles ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum PKind {
	Confetti,
	Balloon,
	Smoke,
	Spark
}

#[derive(Component)]
pub struct Particle {
	kind: PKind,
	vel:  Vec3,
	age:  f32,
	life: f32,
	size: f32,
	spin: Vec3
}

#[allow(clippy::too_many_arguments)]
fn particles_emit(
	mut commands: Commands,
	time: Res<Time>,
	party: Res<Party>,
	player: Res<Player>,
	kit: Option<Res<Kit>>,
	roots: Query<Entity, With<StageRoot>>,
	existing: Query<&Particle>,
	dancers: Query<(&Dancer, &Transform)>
) {
	let Some(kit) = kit else { return };
	let dt = time.delta_secs().min(0.1);
	let mut rng = Rng::new((party.clock * 1000.0) as u64 ^ 0xC0FFEE);
	let count = existing.iter().count();
	let (mut balloons, mut smoke) = (0, 0);
	for p in &existing {
		match p.kind {
			PKind::Balloon => balloons += 1,
			PKind::Smoke => smoke += 1,
			_ => {}
		}
	}
	let c = STAGE;
	let mut budget = MAX_PARTICLES.saturating_sub(count);
	if party.partying() {
		let Ok(root) = roots.single() else { return };
		let n = |rate: f32, rng: &mut Rng| {
			let x = rate * dt;
			(x.floor() as usize) + usize::from(rng.f() < x.fract())
		};
		for _ in 0..n(46.0, &mut rng) {
			if budget == 0 {
				break;
			}
			budget -= 1;
			let p = c + Vec3::new(rng.range(-6.0, 6.0), spawn::CEIL - 0.4, rng.range(-6.0, 6.0));
			let e = commands
				.spawn((
					Particle {
						kind: PKind::Confetti,
						vel:  Vec3::new(rng.range(-0.4, 0.4), rng.range(-1.1, -0.6), rng.range(-0.4, 0.4)),
						age:  0.0,
						life: 9.0,
						size: 1.0,
						spin: Vec3::new(rng.range(-6.0, 6.0), rng.range(-6.0, 6.0), rng.range(-6.0, 6.0))
					},
					Mesh3d(kit.confetti.clone()),
					MeshMaterial3d(kit.glow_mats[rng.below(8)].clone()),
					NotShadowCaster,
					Transform::from_translation(p)
				))
				.id();
			commands.entity(root).add_child(e);
		}
		if balloons < 14 && rng.f() < 1.6 * dt {
			let p = c + Vec3::new(rng.range(-6.5, 6.5), 0.4, rng.range(-6.5, 6.5));
			let e = commands
				.spawn((
					Particle {
						kind: PKind::Balloon,
						vel:  Vec3::new(rng.range(-0.1, 0.1), rng.range(0.5, 0.9), rng.range(-0.1, 0.1)),
						age:  0.0,
						life: 14.0,
						size: rng.range(1.0, 1.6),
						spin: Vec3::new(0.0, rng.range(-1.0, 1.0), 0.0)
					},
					Mesh3d(kit.balloon.clone()),
					MeshMaterial3d(kit.glow_mats[rng.below(8)].clone()),
					NotShadowCaster,
					Transform::from_translation(p).with_scale(Vec3::new(1.0, 1.25, 1.0))
				))
				.id();
			commands.entity(root).add_child(e);
		}
		if smoke < 36 && rng.f() < 4.0 * dt {
			let p = c + Vec3::new(rng.range(-7.0, 7.0), rng.range(0.2, 1.4), rng.range(-7.0, 7.0));
			let e = commands
				.spawn((
					Particle {
						kind: PKind::Smoke,
						vel:  Vec3::new(rng.range(-0.3, 0.3), rng.range(0.1, 0.3), rng.range(-0.3, 0.3)),
						age:  0.0,
						life: 9.0,
						size: rng.range(1.6, 3.0),
						spin: Vec3::ZERO
					},
					Mesh3d(kit.puff.clone()),
					MeshMaterial3d(kit.smoke_mats[rng.below(8)].clone()),
					NotShadowCaster,
					Transform::from_translation(p).with_scale(Vec3::ZERO)
				))
				.id();
			commands.entity(root).add_child(e);
		}
	}
	// Sparkles round hyper dancers, and round you after the table.
	let spark = |at: Vec3, rng: &mut Rng, commands: &mut Commands, budget: &mut usize| {
		if *budget == 0 {
			return;
		}
		*budget -= 1;
		commands.spawn((
			Particle {
				kind: PKind::Spark,
				vel:  Vec3::new(rng.range(-1.0, 1.0), rng.range(0.2, 1.4), rng.range(-1.0, 1.0)),
				age:  0.0,
				life: 0.9,
				size: rng.range(0.8, 2.0),
				spin: Vec3::new(rng.range(-8.0, 8.0), rng.range(-8.0, 8.0), 0.0)
			},
			Mesh3d(kit.spark.clone()),
			MeshMaterial3d(kit.glow_mats[rng.below(8)].clone()),
			NotShadowCaster,
			Transform::from_translation(at)
		));
	};
	for (d, tr) in &dancers {
		if d.hyper > 0.2 && rng.f() < 30.0 * dt * d.hyper {
			let h = if d.kind == Style::Siren { 5.5 } else { 2.0 };
			let a = rng.range(0.0, std::f32::consts::TAU);
			spark(
				tr.translation + Vec3::new(a.cos() * 0.5, h + rng.range(-0.3, 0.3), a.sin() * 0.5),
				&mut rng,
				&mut commands,
				&mut budget
			);
		}
	}
	if party.player_hyper > 0.2 && rng.f() < 25.0 * dt * party.player_hyper {
		let a = rng.range(0.0, std::f32::consts::TAU);
		spark(
			player.pos + Vec3::new(a.cos() * 0.9, 1.3 + rng.range(-0.5, 0.5), a.sin() * 0.9),
			&mut rng,
			&mut commands,
			&mut budget
		);
	}
}

fn particles_update(
	mut commands: Commands,
	time: Res<Time>,
	mut q: Query<(Entity, &mut Particle, &mut Transform)>
) {
	let dt = time.delta_secs().min(0.1);
	for (e, mut p, mut tr) in &mut q {
		p.age += dt;
		let u = p.age / p.life;
		let ground = tr.translation.y < 0.03 && p.kind == PKind::Confetti;
		if u >= 1.0 || ground {
			commands.entity(e).despawn();
			continue;
		}
		let a = p.age;
		match p.kind {
			PKind::Confetti => {
				p.vel.x += (a * 3.0 + p.spin.x).sin() * dt * 0.8;
				tr.rotate(Quat::from_euler(
					EulerRot::XYZ,
					p.spin.x * dt,
					p.spin.y * dt,
					p.spin.z * dt
				));
				tr.scale = Vec3::splat(p.size);
			}
			PKind::Balloon => {
				p.vel.x = (a * 0.8 + p.size * 7.0).sin() * 0.25;
				tr.rotate_y(p.spin.y * dt);
				tr.scale =
					Vec3::new(1.0, 1.25, 1.0) * p.size * logic::smooth(a * 1.5).min(logic::smooth((1.0 - u) * 6.0));
			}
			PKind::Smoke => {
				tr.scale = Vec3::splat(p.size * logic::smooth(u * 3.0) * (1.0 + 0.4 * u));
			}
			PKind::Spark => {
				tr.rotate(Quat::from_euler(EulerRot::XYZ, p.spin.x * dt, p.spin.y * dt, 0.0));
				tr.scale = Vec3::splat(p.size * (1.0 - u));
			}
		}
		let v = p.vel;
		tr.translation += v * dt;
	}
}

// ---- dancers --------------------------------------------------------------------------

fn smoothstep_between(
	x: f32,
	a: f32,
	b: f32
) -> f32 {
	logic::smooth((x - a) / (b - a))
}

/// A hat on Siren Head's bell, once its joints exist.
fn attach_hats(
	mut commands: Commands,
	kit: Option<Res<Kit>>,
	new: Query<(Entity, &SirenPart, &SirenJoint), Added<SirenPart>>,
	dancers: Query<(), With<Dancer>>
) {
	let Some(kit) = kit else { return };
	for (e, part, owner) in &new {
		if part.kind == PartKind::Head && dancers.get(owner.0).is_ok() {
			spawn::party_hat(&mut commands, &kit, e, Vec3::new(0.0, 0.9, 0.0), 4);
		}
	}
}

#[allow(clippy::too_many_arguments)]
fn dancers_move(
	time: Res<Time>,
	mut party: ResMut<Party>,
	player: Res<Player>,
	mut commands: Commands,
	settings: Res<Settings>,
	sounds: Option<Res<Sounds>>,
	mut q: Query<(Entity, &mut Dancer, &mut Transform)>
) {
	let dt = time.delta_secs().min(0.1);
	let t = party.clock;
	let reduce = party.reduce;
	let _ = reduce;
	let mut chime = false;
	for (e, mut d, mut tr) in &mut q {
		d.hyper = (d.hyper - dt / 30.0).max(if d.stage { 0.0 } else { 0.55 });
		let (mut x, mut z, mut yaw);
		let base_y;
		if d.stage {
			if party.flow != Flow::Dancing && !matches!(party.flow, Flow::GoingHome(_)) {
				continue;
			}
			base_y = 0.0;
			let pt = party.t;
			let c = (STAGE.x, STAGE.z);
			let (r, gap) = if d.kind == Style::Siren { (5.2, 4.2) } else { (3.7, 2.2) };
			let (cx, cz, cyaw) = dance::circle(d.slot, 4, r, pt, 46.0, c);
			let (kx, kz, kyaw) = dance::conga(d.slot, pt, 1.7, gap, c, 5.2);
			let cyc = pt % 46.0;
			let w = if cyc < 30.0 {
				0.0
			} else if cyc < 32.0 {
				smoothstep_between(cyc, 30.0, 32.0)
			} else if cyc < 44.0 {
				1.0
			} else {
				1.0 - smoothstep_between(cyc, 44.0, 46.0)
			};
			x = cx + (kx - cx) * w;
			z = cz + (kz - cz) * w;
			yaw = cyaw + dance::angle_diff(cyaw, kyaw) * w;
		} else {
			base_y = player.pos.y;
			let a = d.slot as f32 * 2.1 + t * 0.12;
			let r = 5.0 + d.slot as f32 * 1.1;
			x = player.pos.x - a.sin() * r;
			z = player.pos.z - a.cos() * r;
			yaw = dance::face(x, z, (player.pos.x, player.pos.z));
		}
		// Taking a line.
		let mut lean = 0.0;
		if let Some(s) = d.snort {
			let s = s + dt;
			let side = if z >= STAGE.z { 1.0 } else { -1.0 };
			let reach = if d.kind == Style::Siren { 2.7 } else { 1.55 };
			let (ax, az) = (STAGE.x + (x - STAGE.x).clamp(-0.9, 0.9), STAGE.z + side * reach);
			let into = smoothstep_between(s, 0.0, 1.0) * (1.0 - smoothstep_between(s, 3.5, 4.5));
			x += (ax - x) * into;
			z += (az - z) * into;
			let to_table = dance::face(ax, az, (ax, STAGE.z));
			yaw = yaw + dance::angle_diff(yaw, to_table) * into;
			lean = smoothstep_between(s, 1.0, 1.5) * (1.0 - smoothstep_between(s, 3.0, 3.5));
			if s > 1.5 && s < 3.0 {
				lean += 0.06 * (s * 30.0).sin();
			}
			if s >= 3.0 && d.snort.is_some_and(|p| p < 3.0) {
				d.hyper = 1.0;
				chime = true;
				let _ = e;
			}
			d.snort = if s >= 4.5 { None } else { Some(s) };
		}
		let mut pose = dance::pose(d.kind, t, dance::BPM, d.offset, d.hyper);
		// Hyper dancers' heads and eyes shake.
		pose.turn += 0.25 * d.hyper * (t * 55.0 + d.slot as f32).sin();
		let lean_amt = if d.kind == Style::Siren { 1.3 } else { 1.15 };
		pose.lean = lean * lean_amt;
		// Arms down while bending over.
		for i in 0..2 {
			pose.arm_raise[i] *= 1.0 - 0.8 * lean;
		}
		d.pose = pose;
		let pivot_h = if d.kind == Style::Siren { 3.2 } else { 1.0 };
		let spin = if lean > 0.01 { 0.0 } else { pose.spin };
		let rot = Quat::from_rotation_y(yaw + spin)
			* Quat::from_rotation_z(pose.sway * 0.35)
			* Quat::from_rotation_x(-pose.lean);
		let rot_pivot = Quat::from_rotation_z(pose.sway * 0.35) * Quat::from_rotation_x(-pose.lean);
		let off = Vec3::Y * pivot_h - rot_pivot * (Vec3::Y * pivot_h);
		let off = Quat::from_rotation_y(yaw + spin) * off;
		tr.translation = Vec3::new(x, base_y + pose.bob, z) + off;
		tr.rotation = rot;
		let s = d.appear;
		if (tr.scale.x - s).abs() > 1e-3 {
			tr.scale = Vec3::splat(s.max(0.001));
		}
		if d.stage && party.flow == Flow::Dancing {
			// Siren Head wails on the beat, every eight beats.
			let b = dance::beats(t, dance::BPM).floor() as i64;
			if d.kind == Style::Siren && b % 8 == 0 && d.wailed != b {
				d.wailed = b;
				if let Some(s) = &sounds {
					commands.entity(e).with_children(|c| {
						c.spawn((
							AudioPlayer::new(s.wail.clone()),
							PlaybackSettings::DESPAWN
								.with_spatial(true)
								.with_volume(bevy::audio::Volume::Linear(0.5 * settings.master * settings.effects)),
							Transform::from_xyz(0.0, 5.0, 0.0)
						));
					});
				}
			}
		}
	}
	if chime {
		if let Some(s) = &sounds {
			audio::play_once(&mut commands, &settings, &s.sparkle, 0.7);
		}
	}
	let _ = &mut party;
}

fn owner_of(
	mut e: Entity,
	parents: &Query<&ChildOf>,
	dancers: &Query<&Dancer>
) -> Option<Entity> {
	for _ in 0..8 {
		if dancers.get(e).is_ok() {
			return Some(e);
		}
		e = parents.get(e).ok()?.parent();
	}
	None
}

fn dancers_joints(
	party: Res<Party>,
	dancers: Query<&Dancer>,
	parents: Query<&ChildOf>,
	mut guard_joints: Query<(Entity, &Joint, &mut Transform), Without<SirenPart>>,
	mut siren_joints: Query<(&SirenPart, &SirenJoint, &mut Transform), Without<Joint>>
) {
	let t = party.clock;
	for (e, j, mut tr) in &mut guard_joints {
		let Some(o) = owner_of(e, &parents, &dancers) else {
			continue;
		};
		let Ok(d) = dancers.get(o) else { continue };
		let p = &d.pose;
		let i = usize::from(j.phase > 1.0);
		let side = if i == 1 { 1.0 } else { -1.0 };
		tr.rotation = match j.kind {
			JointKind::Hip => Quat::from_rotation_x(p.hip[i] - p.lean * 0.9) * j.rest,
			JointKind::Knee => Quat::from_rotation_x(p.knee[i]) * j.rest,
			JointKind::Shoulder => {
				Quat::from_rotation_z(side * p.arm_raise[i]) * Quat::from_rotation_x(p.arm_swing[i]) * j.rest
			}
			JointKind::Elbow => Quat::from_rotation_x(p.elbow[i]) * j.rest,
			JointKind::Held | JointKind::Grip => Quat::from_rotation_z(side * p.arm_raise[1].abs()) * j.rest,
			JointKind::Pelvis | JointKind::Spine | JointKind::Neck | JointKind::Head | JointKind::Ankle => j.rest
		};
	}
	let base = siren_pose(&frame(0.0), 0.0, 0.0, 0.0, t);
	for (part, owner, mut tr) in &mut siren_joints {
		let Ok(d) = dancers.get(owner.0) else { continue };
		let p = &d.pose;
		let i = part.side.min(1);
		match part.kind {
			PartKind::Pelvis => tr.translation.y = base.pelvis_y + p.bob * 0.6 - 0.25 * p.lean,
			PartKind::Spine => tr.rotation = Quat::from_rotation_x(base.spine + p.lean * 0.5),
			PartKind::Hip => tr.rotation = Quat::from_rotation_x(base.hip[i] + p.hip[i] * 0.8),
			PartKind::Knee => tr.rotation = Quat::from_rotation_x(base.knee[i] + p.knee[i]),
			PartKind::Shoulder => {
				tr.rotation = Quat::from_rotation_x(base.shoulder[i] - p.arm_raise[i] * 0.9)
					* Quat::from_rotation_z((if i == 1 { 1.0 } else { -1.0 }) * p.arm_swing[i] * 0.5)
			}
			PartKind::Elbow => tr.rotation = Quat::from_rotation_x(base.elbow[i] - p.elbow[i] * 0.8),
			PartKind::Neck => tr.rotation = Quat::from_rotation_x(base.neck + p.nod * 0.4 + p.lean * 0.3),
			PartKind::Head => {
				tr.rotation = Quat::from_rotation_y(p.turn)
					* Quat::from_rotation_x(base.head + p.nod * 0.6)
					* Quat::from_rotation_z(p.sway * 0.8);
				// The horns pulse with the beat, harder when hyper.
				tr.scale = Vec3::splat(1.0 + (0.12 + 0.08 * d.hyper) * p.horn);
			}
		}
	}
}

/// Wide eyes pop out of hyper guards and shake.
fn dancer_extras(
	party: Res<Party>,
	dancers: Query<&Dancer>,
	mut eyes: Query<(&mut Transform, &ChildOf), With<spawn::HyperEye>>
) {
	let t = party.clock;
	for (mut tr, parent) in &mut eyes {
		let Ok(d) = dancers.get(parent.parent()) else { continue };
		let k = (d.hyper * 1.6 - 0.2).clamp(0.0, 1.0);
		let s = 0.045 * k * (1.0 + 0.18 * (t * 47.0 + d.slot as f32).sin());
		tr.scale = Vec3::splat(s);
	}
}

/// The view bobs and sways with the beat while you dance; the trip adds a slow roll.
fn camera_dance(
	party: Res<Party>,
	mut cam: Query<&mut Transform, With<WorldCamera>>
) {
	let level = party.trip.level();
	let partying = party.partying();
	if !partying && level < 0.01 && party.player_hyper < 0.01 {
		return;
	}
	let b = dance::beats(party.clock, dance::BPM);
	let hype = party.player_hyper;
	let (roll, bob) = if partying {
		(
			0.035 * (b * std::f32::consts::PI * 0.5).sin() * (1.0 + hype),
			0.035 * dance::pulse(dance::beat_phase(party.clock, dance::BPM)) * (1.0 + hype)
		)
	} else {
		(0.02 * level * (party.clock * 0.7).sin(), 0.0)
	};
	for mut t in &mut cam {
		t.rotation *= Quat::from_rotation_z(roll);
		t.translation.y += bob;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_credits_cover_the_party_and_end_on_the_thanks() {
		assert!(CREDITS.windows(2).all(|w| w[0].0 < w[1].0));
		assert_eq!(CREDITS.last().unwrap().1, "THANKS FOR DANCING");
		assert!(CREDITS.last().unwrap().0 + 7.0 <= PARTY_SECS + 1.0);
		assert!(credit_at(0.5).is_none());
		let (line, a) = credit_at(CREDITS[0].0 + 3.0).unwrap();
		assert_eq!(line, CREDITS[0].1);
		assert_eq!(a, 1.0);
		assert_eq!(credit_at(CREDITS[0].0).unwrap().1, 0.0);
	}
}
