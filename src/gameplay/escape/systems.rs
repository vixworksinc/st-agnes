//! Using a spot, playing it, and what the world does about it; plus the
//! `--escape-test` bot that plays all six and shoots each.

use bevy::{app::AppExit, prelude::*};

use super::{Active, EscapeLamp, EscapeState, Input, Kind, Machine, Mini, Phase, Step, CALM_GAP, KINDS};
use crate::{
	backrooms::guards::{StalkMode, Stalker},
	bhop::Bhopper,
	guard::{Guard, Mode},
	player::{Player, WorldCamera},
	story::{Noise, Outcome, Story, Subtitles},
	world::Colliders,
	Controls
};

/// How far (m) you can drift from a spot before you let go of it.
const LET_GO: f32 = 3.6;
/// Reach of the crosshair (m), as for any interaction.
const REACH: f32 = 3.0;
/// A jammed spot stays shut this long (s).
pub const JAM_SECS: f32 = 25.0;
/// How long a win dazes the guards near you (s), by kind.
const DAZE: f32 = 7.0;
/// Guards this close (m) are dazed or told where you are.
const NEAR: f32 = 45.0;
/// How loud a mistake is (noise radius, m) and being found out.
const MISTAKE_NOISE: f32 = 20.0;
const FOUND_NOISE: f32 = 34.0;
/// Chase speeds used to turn a distance into seconds.
const GUARD_RUN: f32 = 5.4;
const WARDEN_RUN: f32 = 5.2;
const HOPPER_RUN: f32 = 7.0;

/// Everyone in a game gets the same puzzles: the shared seed, else a fixed one in tests, else the clock.
pub(super) fn world_seed() -> u64 {
	if std::env::args().any(|a| a == "--escape-test" || a == "--shots") {
		return 11;
	}
	let shared = crate::net::SEED.load(std::sync::atomic::Ordering::Relaxed);
	if shared != 0 {
		return shared;
	}
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map(|d| d.as_nanos() as u64)
		.unwrap_or(11)
}

pub(super) fn spot_seed(
	world: u64,
	i: usize
) -> u64 {
	world.wrapping_add(i as u64 * 7919)
}

/// Seconds until the nearest chasing guard reaches the player, `CALM_GAP` if none is chasing.
pub fn guard_gap<'a>(
	player: Vec3,
	guards: impl Iterator<Item = &'a Guard>,
	stalkers: impl Iterator<Item = (&'a Stalker, bool)>
) -> f32 {
	let mut gap = CALM_GAP;
	for g in guards {
		if matches!(g.mode, Mode::Chase | Mode::Tackle(_)) {
			let floors = ((g.pos.y - player.y).abs() / crate::maps::extension::LEVEL).round();
			gap = gap.min((g.pos.distance(player) + floors * 12.0) / GUARD_RUN);
		}
	}
	for (s, hops) in stalkers {
		if s.mode == StalkMode::Chase && (s.pos.y - player.y).abs() < 3.0 {
			gap = gap.min(s.pos.distance(player) / if hops { HOPPER_RUN } else { WARDEN_RUN });
		}
	}
	gap
}

/// E on a prop: open its minigame.
#[allow(clippy::too_many_arguments)]
pub(super) fn use_spot(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	cols: Res<Colliders>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	story: Res<Story>,
	player: Res<Player>,
	mut state: ResMut<EscapeState>,
	mut subs: ResMut<Subtitles>
) {
	let asked = state.request.take();
	let pressed = controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyE);
	if (!pressed && asked.is_none()) || state.active.is_some() {
		return;
	}
	if story.outcome != Outcome::Playing || story.struggle.is_some() || story.fall.is_some() || player.hide.is_some() {
		return;
	}
	let target = asked.or_else(|| {
		let cam = cam.single().ok()?;
		let (origin, dir) = (cam.translation(), cam.forward().as_vec3());
		let (i, dist) = state
			.spots
			.iter()
			.enumerate()
			.filter_map(|(i, s)| s.bounds().ray(origin, dir).map(|d| (i, d)))
			.filter(|(_, d)| *d <= REACH)
			.min_by(|a, b| a.1.total_cmp(&b.1))?;
		let blocked = cols
			.0
			.iter()
			.filter_map(|c| c.ray(origin, dir))
			.any(|d| d + 0.05 < dist);
		(!blocked).then_some(i)
	});
	let Some(i) = target else { return };
	if state.done[i] {
		subs.say("Already dealt with.", 1.6);
		return;
	}
	if state.jammed[i] > time.elapsed_secs() {
		subs.say("It's jammed. Give it a moment.", 1.8);
		return;
	}
	state.attempts += 1;
	let kind = state.spots[i].kind;
	let base = super::systems::spot_seed(state.seed, i);
	// The padlock's code is the one on the note; the rest play differently every time.
	let seed = if kind == Kind::Lock {
		base
	} else {
		base.wrapping_add(state.attempts * 104_729)
	};
	subs.say(kind.line(), 3.2);
	state.active = Some(Active {
		spot: i,
		m:    Machine::new(kind, seed)
	});
}

fn read_keys(keys: &ButtonInput<KeyCode>) -> Input {
	const NUMS: [KeyCode; 5] = [
		KeyCode::Digit1,
		KeyCode::Digit2,
		KeyCode::Digit3,
		KeyCode::Digit4,
		KeyCode::Digit5
	];
	Input {
		left:       keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft),
		right:      keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight),
		up:         keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp),
		down:       keys.just_pressed(KeyCode::KeyS) || keys.just_pressed(KeyCode::ArrowDown),
		confirm:    keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::Enter),
		num:        NUMS.iter().position(|k| keys.just_pressed(*k)),
		hold_left:  keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft),
		hold_right: keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight),
		hold_space: keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::ShiftLeft)
	}
}

/// Runs the open minigame: input in, machine ticked, mistakes into noise, and the verdict.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	mut controls: ResMut<Controls>,
	mut state: ResMut<EscapeState>,
	story: Res<Story>,
	player: Res<Player>,
	mut stun_guards: Query<&mut Guard, Without<Stalker>>,
	mut stun_stalkers: Query<(&mut Stalker, Has<Bhopper>)>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<Subtitles>,
	mut held: Local<bool>
) {
	let Some(mut a) = state.active.take() else {
		// Let go of the controls we were holding (not if a struggle took them over).
		if *held && story.struggle.is_none() {
			controls.frozen = false;
		}
		*held = false;
		return;
	};
	let spot = state.spots[a.spot].clone();
	let off = (player.pos.xz() - spot.stand().xz()).length() > LET_GO || (player.pos.y - spot.stand().y).abs() > 2.0;
	let quit = !controls.locked
		|| keys.just_pressed(KeyCode::Escape)
		|| (off && state.bot.is_none())
		|| story.outcome != Outcome::Playing
		|| story.struggle.is_some()
		|| story.fall.is_some();
	if quit {
		if story.outcome == Outcome::Playing && story.struggle.is_none() {
			subs.say("Let go of it. It'll keep.", 1.6);
		}
		if *held && story.struggle.is_none() {
			controls.frozen = false;
		}
		*held = false;
		return;
	}
	// Hands on the puzzle: no walking while it is open (Esc lets go).
	controls.frozen = true;
	*held = true;
	let dt = time.delta_secs().min(0.05);
	let input = state.bot.unwrap_or_else(|| read_keys(&keys));
	let gap = state
		.gap_override
		.unwrap_or_else(|| guard_gap(player.pos, stun_guards.iter(), stun_stalkers.iter()));
	let steps = a.m.tick(dt, &input, gap);
	for s in &steps {
		if *s == Step::Fail {
			noise.write(Noise(spot.at, MISTAKE_NOISE));
		}
	}
	match a.m.phase {
		Phase::Playing => state.active = Some(a),
		Phase::Won => {
			state.done[a.spot] = true;
			state.last = Some((a.spot, true));
			let daze = if a.m.kind() == Kind::Hide { DAZE * 1.5 } else { DAZE };
			for mut g in &mut stun_guards {
				if g.pos.distance(player.pos) < NEAR {
					g.stun = g.stun.max(daze);
				}
			}
			for (mut s, _) in &mut stun_stalkers {
				if s.pos.distance(player.pos) < NEAR {
					s.stun = s.stun.max(daze);
				}
			}
			subs.say(
				match a.m.kind() {
					Kind::Lock => "Click. It's open. He's stopped to stare at the door.",
					Kind::Wires => "The box dies, and so does the light he was following.",
					Kind::Barricade => "It holds. He hammers at it, going nowhere.",
					Kind::Hide => "Footsteps. Fading. He's gone on.",
					Kind::Vent => "The cover's off. The duct is quiet and dark. Go.",
					Kind::Radio => "A voice. The way out is open. He's lost your trail."
				},
				3.0
			);
			if *held && story.struggle.is_none() {
				controls.frozen = false;
			}
			*held = false;
		}
		Phase::Lost => {
			state.jammed[a.spot] = time.elapsed_secs() + JAM_SECS;
			state.last = Some((a.spot, false));
			noise.write(Noise(spot.at, FOUND_NOISE));
			subs.say(&format!("{} It's jammed.", a.m.why), 2.6);
			if *held && story.struggle.is_none() {
				controls.frozen = false;
			}
			*held = false;
		}
	}
}

/// The status lamp: green when solved, red while jammed, amber otherwise.
pub(super) fn lamps(
	time: Res<Time>,
	state: Res<EscapeState>,
	lamps: Query<(&EscapeLamp, &MeshMaterial3d<StandardMaterial>)>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	for (l, m) in &lamps {
		let (base, emissive) = if state.done.get(l.0).copied().unwrap_or(false) {
			(Color::srgb(0.1, 0.9, 0.2), LinearRgba::rgb(0.5, 9.0, 1.0))
		} else if state.jammed.get(l.0).copied().unwrap_or(0.0) > time.elapsed_secs() {
			(Color::srgb(0.9, 0.05, 0.04), LinearRgba::rgb(9.0, 0.2, 0.1))
		} else {
			(Color::srgb(0.9, 0.55, 0.05), LinearRgba::rgb(5.0, 2.4, 0.1))
		};
		if mats.get(&m.0).is_some_and(|x| x.emissive != emissive) {
			if let Some(mut x) = mats.get_mut(&m.0) {
				x.base_color = base;
				x.emissive = emissive;
			}
		}
	}
}

// ---- `--escape-test`: a bot plays each minigame, shoots it, and logs the verdict -----------------------

#[derive(Default)]
pub(super) struct Bot {
	i:       usize,
	phase:   u8,
	t:       f32,
	broke:   bool,
	shot:    bool,
	started: f32
}

/// One frame of a perfect player's input.
fn solve(m: &Machine) -> Input {
	let mut i = Input::default();
	match &m.mini {
		Mini::Lock(l) => {
			if let Some(w) = (0..super::lock::WHEELS).find(|w| l.dial[*w] != l.code[*w]) {
				if l.sel != w {
					i.right = true;
				} else {
					i.up = true;
				}
			} else {
				i.confirm = true;
			}
		}
		Mini::Wires(w) => {
			if let Some(p) = w.picked {
				i.num = Some(w.slot_of(w.left[p]));
			} else if let Some(n) = (0..super::wires::N).find(|n| !w.linked[*n]) {
				i.num = Some(n);
			}
		}
		Mini::Barricade(b) => {
			if let Some(p) = b.pieces.get(b.cur) {
				let err = p.target - p.x;
				if (p.x - p.target).abs() <= super::barricade::TOL * 0.7 && p.v.abs() < 0.3 {
					i.confirm = true;
				} else if err * p.v < 0.0 || p.v.abs() > err.abs() * 2.5 {
					i.hold_left = p.v > 0.0;
					i.hold_right = p.v < 0.0;
				} else {
					i.hold_right = err > 0.0;
					i.hold_left = err < 0.0;
				}
			}
		}
		Mini::Hide(h) => i.hold_space = h.sweeping(),
		Mini::Vent(v) => match v.autoplay() {
			Some(0) => i.left = true,
			Some(_) => i.right = true,
			None => {}
		},
		Mini::Radio(r) => {
			let err = r.safe - r.dial;
			if err.abs() > 0.06 {
				i.hold_right = err > 0.0;
				i.hold_left = err < 0.0;
			} else {
				i.hold_space = true;
				i.hold_right = err > 0.002;
				i.hold_left = err < -0.002;
			}
		}
	}
	i
}

#[allow(clippy::too_many_arguments)]
pub(super) fn escape_test(
	mut commands: Commands,
	time: Res<Time>,
	mut state: ResMut<EscapeState>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut guards: Query<&mut Guard>,
	mut bot: Local<Bot>,
	mut exit: MessageWriter<AppExit>
) {
	let dt = time.delta_secs();
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	for mut g in &mut guards {
		g.stun = 5.0;
	}
	if t < 5.0 || state.spots.is_empty() {
		return;
	}
	let shot = |commands: &mut Commands, name: String| {
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(name));
	};
	// Cases 0..6 are the six games; case 6 is a lost attempt under chase pressure.
	if bot.i > KINDS.len() {
		bot.t += dt;
		if bot.t > 1.5 {
			info!(
				"escape-test: all done: solved {:?}",
				state.done.iter().take(KINDS.len()).collect::<Vec<_>>()
			);
			exit.write(AppExit::Success);
		}
		return;
	}
	let lost_case = bot.i == KINDS.len();
	let spot_i = if lost_case { 0 } else { bot.i };
	let spot = state.spots[spot_i].clone();
	match bot.phase {
		0 => {
			player.pos = spot.stand();
			player.vel = Vec3::ZERO;
			player.yaw = spot.yaw();
			player.pitch = -0.05;
			bot.phase = 1;
			bot.t = 0.0;
			bot.broke = false;
			bot.shot = false;
			state.bot = None;
			state.gap_override = None;
			if lost_case {
				state.done[0] = false;
			}
		}
		1 => {
			player.pos = spot.stand();
			bot.t += dt;
			if bot.t > 1.2 {
				state.request = Some(spot_i);
				if lost_case {
					state.gap_override = Some(6.0);
				}
				bot.phase = 2;
				bot.t = 0.0;
				bot.started = t;
			}
		}
		_ => {
			bot.t += dt;
			player.pos = spot.stand();
			let Some(a) = &state.active else {
				if bot.t > 0.6 {
					let verdict = state.last;
					info!(
						"escape-test: {:?} ({}) -> {:?} in {:.1}s, jammed {}",
						spot.kind,
						if lost_case { "chased, fumbling" } else { "perfect play" },
						verdict,
						t - bot.started,
						state.jammed[spot_i] > t
					);
					bot.i += 1;
					bot.phase = 0;
				}
				return;
			};
			if bot.t > 2.0 && !bot.shot {
				bot.shot = true;
				shot(
					&mut commands,
					format!(
						"shots/escape_{}{}.png",
						spot.kind.title().to_lowercase().replace(' ', "_"),
						if lost_case { "_lost" } else { "" }
					)
				);
			}
			if lost_case {
				// Pound wrong codes until the gap runs out.
				state.bot = Some(Input {
					confirm: bot.t > 0.3,
					..default()
				});
			} else {
				// One deliberate mistake first (where one is cheap to make).
				let mut inp = solve(&a.m);
				if !bot.broke && bot.t > 0.4 {
					bot.broke = true;
					match &a.m.mini {
						Mini::Lock(_) => {
							inp = Input {
								confirm: true,
								..default()
							}
						}
						Mini::Vent(_) => {
							inp = Input {
								right: true,
								..default()
							}
						}
						_ => {}
					}
				}
				state.bot = Some(inp);
			}
			if t - bot.started > 70.0 {
				warn!("escape-test: {:?} timed out", spot.kind);
				exit.write(AppExit::Success);
			}
		}
	}
}
