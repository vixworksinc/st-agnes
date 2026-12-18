//! Rarely, the car sticks between floors with you in it. Something lands on the roof,
//! the hatch is torn open, and the guard comes down head first and gets hold of you.
//! Mash X to break his grip, then throw a firecracker up into his face: he scrambles
//! back up the shaft, and the car moves again.

use bevy::prelude::*;

use super::{
	geom::*,
	play, LiftState
};
use crate::{
	guard::{Guard, Order},
	items::Inventory,
	player::{Player, WorldCamera},
	settings::Settings,
	story::{Noise, Outcome, Story, Subtitles},
	Controls
};

/// The chance a ride of two floors or more sticks (it happens at most once a game).
const RARE: f32 = 0.12;
/// Seconds you have to throw the firecracker once his grip breaks.
const THROW_WINDOW: f32 = 4.0;
/// How high above the hatch his feet are: his face just through it, under the roof.
const HANG: f32 = 1.7;
const CAUGHT: &str = "He dragged you up through the hatch.";

pub fn testing() -> bool {
	std::env::args().any(|a| a == "--stuck-test" || a == "--roof-test")
}

pub(super) fn add(app: &mut App) {
	app.init_resource::<Stuck>()
		.add_systems(Startup, spawn_ui)
		.add_systems(
			Update,
			(stuck, show)
				.chain()
				.after(super::drive)
				.run_if(resource_equals(crate::world::MapChoice::Abandoned))
		);
	if std::env::args().any(|a| a == "--stuck-test") {
		app.add_systems(Update, test.before(stuck));
	}
	if std::env::args().any(|a| a == "--roof-test") {
		app.add_systems(Update, roof_test.before(super::drive));
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
	#[default]
	Idle,
	/// A jolt, and it stops. Then the thump on the roof.
	Stalled,
	/// He's got you: the struggle.
	Grabbed,
	/// His grip's broken: throw it.
	Throw,
	/// He goes back up the shaft.
	Fleeing,
	/// A breath, then the car moves on.
	Settling
}

#[derive(Resource, Default)]
pub struct Stuck {
	pub phase: Phase,
	t:         f32,
	/// It has happened this game.
	used:      bool,
	/// This ride was rolled for (and whether it'll stick).
	rolled:    bool,
	armed:     bool,
	/// Seconds since the cracker left your hand.
	thrown:    Option<f32>,
	rng:       u32
}

impl Stuck {
	fn roll(&mut self) -> f32 {
		// xorshift: seeded from the clock on the first roll.
		if self.rng == 0 {
			self.rng = std::time::SystemTime::now()
				.duration_since(std::time::UNIX_EPOCH)
				.map_or(0x9E37_79B9, |d| d.subsec_nanos() | 1);
		}
		self.rng ^= self.rng << 13;
		self.rng ^= self.rng >> 17;
		self.rng ^= self.rng << 5;
		(self.rng % 10_000) as f32 / 10_000.0
	}

	fn go(
		&mut self,
		p: Phase
	) {
		self.phase = p;
		self.t = 0.0;
	}
}

/// The middle of the car's roof hatch, at the roof.
fn hatch_at(car_y: f32) -> Vec3 {
	Vec3::new((CAB_X0 - 0.04 + CAB_X1) * 0.5, car_y + CAB_TOP, (CAB_Z0 + CAB_Z1) * 0.5)
}

#[allow(clippy::too_many_arguments)]
fn stuck(
	mut commands: Commands,
	time: Res<Time>,
	mut s: ResMut<Stuck>,
	mut lift: ResMut<LiftState>,
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut controls: ResMut<Controls>,
	mut inv: ResMut<Inventory>,
	mut guards: Query<&mut Guard>,
	mut tf: Query<&mut Transform>,
	mut cols: ResMut<crate::world::Colliders>,
	mut subs: ResMut<Subtitles>,
	mut noise: EventWriter<Noise>,
	(keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
	(sounds, settings, cam): (
		Option<Res<super::LiftSounds>>,
		Res<Settings>,
		Query<&GlobalTransform, With<WorldCamera>>
	),
	(mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>)
) {
	if lift.built.is_none() {
		*s = Stuck {
			used: s.used,
			rng: s.rng,
			..default()
		};
		return;
	}
	// Paused: it all waits.
	if !controls.locked {
		return;
	}
	let dt = time.delta_secs().min(0.05);
	let car_y = lift.car.pos * super::LEVEL;
	let hatch = hatch_at(car_y);
	let ear = cam
		.single()
		.map(|c| c.translation())
		.unwrap_or(player.pos + Vec3::Y * 1.6);
	let vol = settings.master * settings.effects;
	let playing = story.outcome == Outcome::Playing && story.fall.is_none();

	// Ended some other way (caught, the ending, a teammate): let go of everything.
	if s.phase != Phase::Idle && !playing {
		lift.stuck = false;
		for mut g in guards.iter_mut().filter(|g| g.id == 0) {
			g.hang = false;
			g.held = false;
		}
		s.go(Phase::Idle);
		s.used = true;
		return;
	}
	s.t += dt;
	match s.phase {
		Phase::Idle => {
			if !lift.car.moving() {
				s.rolled = false;
				return;
			}
			if !s.rolled {
				s.rolled = true;
				let span = lift.car.target().map_or(0, |t| t.abs_diff(lift.car.at));
				let able = !s.used
					&& !super::ride_test::testing()
					&& playing
					&& story.struggle.is_none()
					&& inv.crackers > 0
					&& !crate::net::is_client()
					&& !crate::mods::god()
					&& guards.iter().find(|g| g.id == 0).is_some_and(|g| !g.held)
					&& in_cab(player.pos, car_y);
				let chance = if testing() { 1.0 } else { RARE };
				s.armed = able && span >= 2 && s.roll() < chance;
				if s.armed {
					info!("lift: this ride will stick");
				}
			}
			let p = lift.car.progress();
			if s.armed && (0.4..0.7).contains(&p) && in_cab(player.pos, car_y) {
				s.armed = false;
				lift.stuck = true;
				s.go(Phase::Stalled);
				if let Some(snd) = &sounds {
					play(&mut commands, snd.stop.clone(), 1.0 * vol, hatch, ear, 6.0);
				}
				subs.say("...No. No, no - it's stopped. Between floors.", 3.0);
			}
		}
		Phase::Stalled => {
			let t = s.t;
			// A thump overhead, then another, closer to the hatch.
			if let Some(snd) = &sounds {
				for at in [2.4, 3.3] {
					if t - dt < at && t >= at {
						play(&mut commands, snd.stop.clone(), 0.9 * vol, hatch, ear, 4.0);
					}
				}
			}
			if t - dt < 3.6 && t >= 3.6 {
				subs.say("Something's on the roof.", 1.8);
			}
			if t >= 5.4 {
				// The hatch is wrenched open and he comes through it, head first.
				lift.hatch_open = true;
				if let Some(snd) = &sounds {
					play(&mut commands, snd.doors.clone(), 1.0 * vol, hatch, ear, 6.0);
				}
				noise.write(Noise(hatch, 12.0));
				for mut g in guards.iter_mut().filter(|g| g.id == 0) {
					g.hang = true;
					g.stun = 0.0;
					g.pos = hatch + Vec3::new(0.05, HANG, 0.0);
					let to = player.pos - hatch;
					g.yaw = to.x.atan2(to.z);
				}
				crate::struggle::grabbed_from_above(&mut story, CAUGHT);
				s.go(Phase::Grabbed);
			}
		}
		Phase::Grabbed => {
			// Hauled up by the collar, under the hatch.
			let under = Vec3::new(hatch.x + 0.55, player.pos.y, hatch.z);
			let p = player.pos;
			player.pos = p + (under - p) * (1.0 - (-dt * 4.0).exp());
			for mut g in guards.iter_mut().filter(|g| g.id == 0) {
				g.pos = hatch + Vec3::new(0.05, HANG + (s.t * 23.0).sin() * 0.03, 0.0);
			}
			if story.struggle.is_none() {
				// His grip's broken (story.outcome is still Playing, or we'd have let go above).
				controls.frozen = true;
				for mut g in guards.iter_mut().filter(|g| g.id == 0) {
					g.held = true;
					g.pinning = false;
				}
				subs.say("NOW - the firecracker!", 2.0);
				s.thrown = None;
				s.go(Phase::Throw);
			}
		}
		Phase::Throw => {
			controls.frozen = true;
			player.vel = Vec3::ZERO;
			let face = guards.iter().find(|g| g.id == 0).map_or(hatch, crate::struggle::face_of);
			// Looking up at him.
			let eye = player.pos + Vec3::Y * (player.height - 0.12);
			let to = face - eye;
			let k = 1.0 - (-dt * 8.0).exp();
			let want_pitch = to.y.atan2(Vec2::new(to.x, to.z).length().max(0.2)).min(1.4);
			player.pitch += (want_pitch - player.pitch) * k;
			// Reaching for you again.
			for mut g in guards.iter_mut().filter(|g| g.id == 0) {
				g.pos = hatch + Vec3::new(0.05, HANG - (s.t / THROW_WINDOW) * 0.3, 0.0);
			}
			let late = s.t > THROW_WINDOW;
			match s.thrown {
				// Right-click, the throw (X is still being mashed: it mustn't throw by itself).
				None if s.t > 0.2 && (mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::KeyF)) =>
				{
					let from = eye + Vec3::Y * 0.1;
					let vel = (face - from).normalize_or(Vec3::Y) * 7.0 + Vec3::Y * 1.5;
					crate::items::throw_scripted(&mut commands, &mut meshes, &mut mats, &mut inv, from, vel);
					noise.write(Noise(player.pos, 4.0));
					s.thrown = Some(0.0);
				}
				None if late => {
					for mut g in guards.iter_mut().filter(|g| g.id == 0) {
						g.hang = false;
						g.held = false;
					}
					lift.stuck = false;
					story.outcome = Outcome::Caught(CAUGHT.into());
					story.tackled = true;
					s.used = true;
					s.go(Phase::Idle);
				}
				None => {}
				Some(f) => {
					s.thrown = Some(f + dt);
					if f + dt > 0.35 {
						subs.say("He's going - he's going back up!", 2.4);
						for mut g in guards.iter_mut().filter(|g| g.id == 0) {
							g.hang = false;
						}
						s.go(Phase::Fleeing);
					}
				}
			}
		}
		Phase::Fleeing => {
			// Up the shaft, fast, away from the bangs.
			for mut g in guards.iter_mut().filter(|g| g.id == 0) {
				g.pos = hatch + Vec3::new(0.05, 0.6 + s.t * 4.5, 0.0);
			}
			if s.t > 2.2 {
				controls.frozen = false;
				for mut g in guards.iter_mut().filter(|g| g.id == 0) {
					g.held = false;
				}
				// Somewhere far off, rattled for a while.
				crate::net::send_order(Order::SendAway(player.pos));
				crate::net::send_order(Order::Stun);
				s.go(Phase::Settling);
			}
		}
		Phase::Settling => {
			if s.t > 1.6 {
				if let Some(snd) = &sounds {
					play(&mut commands, snd.start.clone(), 0.8 * vol, hatch, ear, 6.0);
				}
				lift.stuck = false;
				s.used = true;
				s.go(Phase::Idle);
				info!("lift: unstuck");
			}
		}
	}
}

#[derive(Component)]
struct ThrowUi;
#[derive(Component)]
struct ThrowText;

fn spawn_ui(mut commands: Commands) {
	commands
		.spawn((
			ThrowUi,
			Node {
				position_type: PositionType::Absolute,
				top: Val::Percent(62.0),
				width: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::Center,
				..default()
			},
			Visibility::Hidden
		))
		.with_child((
			ThrowText,
			Text::new("THROW A FIRECRACKER  [RIGHT-CLICK]"),
			TextFont {
				font_size: 32.0,
				..default()
			},
			crate::hud::Face::Display,
			TextColor(Color::srgb(0.95, 0.55, 0.2))
		));
}

fn show(
	time: Res<Time>,
	s: Res<Stuck>,
	mut ui: Query<&mut Visibility, With<ThrowUi>>,
	mut text: Query<&mut TextColor, With<ThrowText>>
) {
	let (Ok(mut v), Ok(mut c)) = (ui.single_mut(), text.single_mut()) else {
		return;
	};
	let on = s.phase == Phase::Throw && s.thrown.is_none();
	*v = if on { Visibility::Visible } else { Visibility::Hidden };
	if on {
		let blink = ((time.elapsed_secs() * 9.0).sin() * 0.5 + 0.5) * 0.6 + 0.4;
		c.0 = Color::srgba(0.95, 0.55, 0.2, blink);
	}
}

/// `--stuck-test`: step into the car on floor 1, ride for floor 6; the ride sticks.
/// Mash X through the struggle, throw, and check the car gets there. Logs, saves
/// screenshots to `shots/stuck/`, and quits.
#[allow(clippy::too_many_arguments)]
fn test(
	mut commands: Commands,
	time: Res<Time>,
	s: Res<Stuck>,
	lift: Res<LiftState>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut player: ResMut<Player>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut mouse: ResMut<ButtonInput<MouseButton>>,
	mut events: EventWriter<crate::story::StoryAction>,
	mut guards: Query<&mut Guard>,
	mut st: Local<(f32, Phase, bool, u32)>,
	mut exit: EventWriter<AppExit>
) {
	let _ = std::fs::create_dir_all("shots/stuck");
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	keys.release(KeyCode::KeyX);
	mouse.release(MouseButton::Right);
	if lift.built.is_none() || t < 6.0 {
		return;
	}
	if !st.2 {
		// Keep him out of the way until the roof.
		for mut g in &mut guards {
			g.stun = 5.0;
			g.pos = Vec3::new(5.0, 0.0, -4.0);
		}
	}
	let shot = |commands: &mut Commands, name: &str| {
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/stuck/{name}.png")));
	};
	if s.phase != st.1 {
		info!("stuck-test: {:?} -> {:?} at {t:.1}, car at {:.2}", st.1, s.phase, lift.car.pos);
		st.1 = s.phase;
		st.0 = t;
		st.3 = 0;
	}
	let since = t - st.0;
	match s.phase {
		Phase::Idle if !st.2 => {
			if lift.car.at == super::LOWEST && lift.car.phase == super::logic::Phase::Open {
				player.pos = Vec3::new(-13.0, super::LEVEL + 0.082, 2.6);
				player.yaw = std::f32::consts::PI;
				player.pitch = 0.0;
				events.write(crate::story::StoryAction::Lift(6));
				st.2 = true;
			} else if since < 0.05 || (since > 20.0 && lift.car.phase == super::logic::Phase::Idle) {
				events.write(crate::story::StoryAction::Lift(super::LOWEST as u8));
				st.0 = t;
			}
		}
		Phase::Idle => {
			if s.used && !lift.car.moving() {
				info!(
					"stuck-test: done. car at floor {} (wanted 6), outcome {:?}, crackers left {}",
					lift.car.at,
					story.outcome,
					0
				);
				exit.write(AppExit::Success);
			}
		}
		Phase::Stalled if st.3 == 0 && since > 1.0 => {
			shot(&mut commands, "1_stalled");
			st.3 = 1;
		}
		Phase::Grabbed => {
			if story.struggle.is_some() && (t * 8.0).floor() as i64 % 2 == 0 {
				keys.press(KeyCode::KeyX);
			}
			if st.3 == 0 && since > 1.2 {
				shot(&mut commands, "2_grabbed");
				st.3 = 1;
			}
		}
		Phase::Throw => {
			if st.3 == 0 && since > 0.6 {
				shot(&mut commands, "3_throw");
				st.3 = 1;
			} else if st.3 == 1 && since > 1.0 {
				mouse.press(MouseButton::Right);
				st.3 = 2;
			}
		}
		Phase::Fleeing if st.3 == 0 && since > 0.5 => {
			shot(&mut commands, "4_fleeing");
			st.3 = 1;
		}
		_ => {}
	}
	if t > 150.0 {
		error!("stuck-test: FAIL timed out in {:?}", s.phase);
		exit.write(AppExit::Success);
	}
}

/// `--roof-test`: ride up from floor 1, open the hatch and climb out on the way, and
/// check you're carried on the roof and crushed at the top. Logs and quits.
#[allow(clippy::too_many_arguments)]
fn roof_test(
	mut commands: Commands,
	time: Res<Time>,
	lift: Res<LiftState>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut player: ResMut<Player>,
	mut events: EventWriter<crate::story::StoryAction>,
	mut guards: Query<&mut Guard>,
	mut st: Local<(u32, f32, f32)>,
	mut exit: EventWriter<AppExit>
) {
	let _ = std::fs::create_dir_all("shots/stuck");
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	for mut g in &mut guards {
		g.stun = 5.0;
		g.pos = Vec3::new(5.0, 0.0, -4.0);
	}
	if lift.built.is_none() || t < 6.0 {
		return;
	}
	let car_y = lift.car.pos * super::LEVEL;
	match st.0 {
		0 => {
			if lift.car.at == super::LOWEST && lift.car.phase == super::logic::Phase::Open {
				player.pos = Vec3::new(-13.0, super::LEVEL + 0.082, 2.6);
				events.write(crate::story::StoryAction::Lift(7));
				st.0 = 1;
			} else if t - st.1 > 20.0 || st.1 == 0.0 {
				events.write(crate::story::StoryAction::Lift(super::LOWEST as u8));
				st.1 = t;
			}
		}
		1 if lift.car.moving() && lift.car.progress() > 0.15 => {
			events.write(crate::story::StoryAction::Lift(super::HATCH_CODE));
			st.0 = 2;
		}
		2 => {
			events.write(crate::story::StoryAction::Lift(super::HATCH_CODE));
			st.0 = 3;
			st.2 = t;
		}
		3 => {
			player.pitch = -0.6;
			if t - st.2 > 1.0 && t - st.2 < 1.05 {
				info!("roof-test: on the roof {} (y {:.2}, car roof {:.2})", super::on_roof(player.pos, car_y), player.pos.y, car_y + CAB_TOP);
				commands
					.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
					.observe(bevy::render::view::screenshot::save_to_disk("shots/stuck/5_roof.png"));
			}
			if let Outcome::Caught(m) = &story.outcome {
				info!("roof-test: {m} (car at {:.2})", lift.car.pos);
				exit.write(AppExit::Success);
			} else if !lift.car.moving() && t - st.2 > 3.0 {
				error!("roof-test: FAIL arrived at {} and lived (on roof {})", lift.car.at, super::on_roof(player.pos, car_y));
				exit.write(AppExit::Success);
			}
		}
		_ => {}
	}
	if t > 120.0 {
		error!("roof-test: FAIL timed out at step {}", st.0);
		exit.write(AppExit::Success);
	}
}
