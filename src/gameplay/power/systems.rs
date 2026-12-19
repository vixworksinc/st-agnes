//! The power boxes in the world: opening one, the keys and mouse, the noise a
//! mistake makes, and what the building does once a box is on.

use bevy::{app::AppExit, prelude::*};

use super::{
	logic::{self, Kind, Mini, Stage, Step, DONE_NOISE},
	spawn::{tier_of, BOXES},
	PowerBox, PowerState, RedGlow, Session
};
use crate::{
	guard::Guard,
	interact::{Action, Interactable},
	maps::extension::LEVEL,
	player::Player,
	story::{Noise, Outcome, Story, StoryAction, Subtitles},
	Controls
};

/// The five keys across the panel: switches, terminals, crank pads.
pub const KEYS: [KeyCode; logic::SLOTS] = [
	KeyCode::KeyY,
	KeyCode::KeyU,
	KeyCode::KeyI,
	KeyCode::KeyO,
	KeyCode::KeyP
];
/// Walk further than this from the box (metres) and you let go of the panel.
const LET_GO: f32 = 2.7;
/// The text on the security panel while the mains is down.
const DEAD_PANEL: &str = "The panel is dead";

/// Everyone in a game gets the same puzzles: the shared seed, else the clock.
pub(super) fn world_seed() -> u64 {
	let args: Vec<String> = std::env::args().collect();
	if args.iter().any(|a| a == "--shots" || a == "--power-test") {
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

/// E on a box: start its minigame. A teammate's box (co-op) just comes on.
pub(super) fn use_box(
	mut events: MessageReader<StoryAction>,
	mut power: ResMut<PowerState>,
	story: Res<Story>,
	player: Res<Player>,
	mut subs: ResMut<Subtitles>
) {
	for ev in events.read() {
		let (ev, mate) = ev.split();
		let StoryAction::Power(i) = ev else { continue };
		if i >= power.on.len() {
			continue;
		}
		if mate {
			power.on[i] = true;
			continue;
		}
		if power.on[i] || power.session.is_some() || story.outcome != Outcome::Playing || story.struggle.is_some() {
			continue;
		}
		if player.hide.is_some() {
			continue;
		}
		power.attempts += 1;
		let seed = power
			.seed
			.wrapping_add(i as u64 * 7919)
			.wrapping_add(power.attempts * 104_729);
		let spec = &BOXES[i];
		power.session = Some(Session {
			box_i:   i,
			mini:    Mini::new(spec.kind, tier_of(i), seed),
			t:       0.0,
			fails:   0,
			guard:   0.0,
			seen:    false,
			flash:   0.0,
			pressed: None,
			hold:    false
		});
		subs.say(
			match spec.kind {
				Kind::Sequence => "A breaker panel. The indicators are cycling... I have to copy them.",
				Kind::Wires => "The wiring's torn out of its loom. Colour to colour.",
				Kind::Tuning => "A relay on a dial, and a walkie crackling off it. Find the signal.",
				Kind::Crank => "The generator. Dead cold... I have to crank it over."
			},
			3.0
		);
	}
}

/// How close the guard is to you (0 far .. 1 on top of you) and whether he sees you.
fn guard_state(
	guards: &Query<&Guard>,
	player: &Player
) -> (f32, bool) {
	let mut near: f32 = 0.0;
	let mut seen = false;
	for g in guards {
		// A floor between you counts for a lot: it's a flight of stairs away.
		let floors = ((g.pos.y - player.pos.y).abs() / LEVEL).round();
		let d = g.pos.distance(player.pos) + floors * 12.0;
		near = near.max((1.0 - (d - 3.0) / 27.0).clamp(0.0, 1.0));
		seen |= g.sees && floors < 0.5 && d < 45.0;
	}
	(near, seen)
}

/// Runs the open panel: input in, state machine ticked, failures into noise.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	mouse: Res<ButtonInput<MouseButton>>,
	controls: Res<Controls>,
	mut power: ResMut<PowerState>,
	story: Res<Story>,
	player: Res<Player>,
	guards: Query<&Guard>,
	boxes: Query<&PowerBox>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<Subtitles>
) {
	let Some(mut s) = power.session.take() else { return };
	let spec = &BOXES[s.box_i];
	let front = spec.at + spec.facing * 0.4;
	let off = (player.pos.xz() - front.xz()).length() > LET_GO || (player.pos.y - spec.stand().y).abs() > 1.5;
	let quit = !controls.locked
		|| keys.just_pressed(KeyCode::Escape)
		|| off
		|| player.hide.is_some()
		|| story.outcome != Outcome::Playing
		|| story.struggle.is_some()
		|| story.fall.is_some()
		|| !boxes.iter().any(|b| b.0 == s.box_i);
	if quit {
		if story.outcome == Outcome::Playing && story.struggle.is_none() && boxes.iter().any(|b| b.0 == s.box_i) {
			subs.say("Let go of it. It'll keep.", 1.8);
		}
		return;
	}
	let dt = time.delta_secs();
	s.t += dt;
	s.flash = (s.flash - dt).max(0.0);
	if let Some(p) = &mut s.pressed {
		p.1 -= dt;
		if p.1 <= 0.0 {
			s.pressed = None;
		}
	}
	let (near, seen) = guard_state(&guards, &player);
	s.guard = near;
	s.seen = seen;
	s.hold = mouse.pressed(MouseButton::Right);
	let mut steps: Vec<(Step, Option<usize>)> = Vec::new();
	match &mut s.mini {
		Mini::Sequence(q) => {
			steps.push((q.tick(dt), None));
			for (i, k) in KEYS.iter().enumerate() {
				if keys.just_pressed(*k) {
					steps.push((q.flip(i), Some(i)));
				}
			}
		}
		Mini::Wires(w) => {
			steps.push((w.tick(dt), None));
			for (i, k) in KEYS.iter().enumerate() {
				if keys.just_pressed(*k) {
					steps.push((w.connect(i), Some(i)));
				}
			}
		}
		Mini::Tuning(t) => steps.push((t.tick(dt, s.hold, near.max(if seen { 0.8 } else { 0.0 })), None)),
		Mini::Crank(c) => {
			steps.push((c.tick(dt, seen || near > 0.85), None));
			for (side, k) in KEYS.iter().take(2).enumerate() {
				if keys.just_pressed(*k) {
					steps.push((c.tap(side), Some(side)));
				}
			}
		}
	}
	let mut done = false;
	for (step, slot) in steps {
		match step {
			Step::Fail => {
				s.fails += 1;
				s.flash = 0.45;
				if let Some(i) = slot {
					s.pressed = Some((i, 0.3, false));
				}
				// Sparks and a clank: he hears it.
				noise.write(Noise(front, logic::fail_noise(tier_of(s.box_i))));
			}
			Step::Ok => {
				if let Some(i) = slot {
					s.pressed = Some((i, 0.2, true));
				}
			}
			Step::Done => done = true,
			Step::Idle => {}
		}
	}
	if done {
		power.on[s.box_i] = true;
		noise.write(Noise(front, DONE_NOISE));
		subs.say(
			"It catches. The generator's running.",
			2.6
		);
		return;
	}
	power.session = Some(s);
}

/// The building's reaction: the box's lamp, the lights of its floor, and the stages.
pub(super) fn effects(
	mut commands: Commands,
	mut power: ResMut<PowerState>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut subs: ResMut<Subtitles>,
	glows: Query<(Entity, &RedGlow)>,
	mut last: Local<Stage>
) {
	let n = power.on.len();
	for i in 0..n {
		if !power.on[i] || power.lit[i] {
			continue;
		}
		power.lit[i] = true;
		for (e, g) in &glows {
			if g.0 == i {
				commands.entity(e).despawn();
			}
		}
		if let Some(mut m) = power.lamps.get(i).and_then(|h| mats.get_mut(h)) {
			m.base_color = Color::srgb(0.1, 0.9, 0.2);
			m.emissive = LinearRgba::rgb(0.5, 9.0, 1.0);
		}
		let spec = &BOXES[i];
		// A steady green glow at the box, and its stretch of tube lights stuttering on
		// (the hazards module flickers them and buzzes the nearest one).
		commands.spawn((
			PointLight {
				color: Color::srgb(0.4, 1.0, 0.5),
				intensity: 6_000.0,
				range: 3.5,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_translation(spec.at + spec.facing * 0.5)
		));
		for (k, at) in spec.lights.iter().enumerate() {
			crate::hazards::flicker_light(&mut commands, *at, (i * 31 + k * 7 + 5) as u64);
		}
	}
	let stage = power.stage();
	if stage != *last {
		match stage {
			Stage::Mains if *last < Stage::Mains => {
				subs.say(
					"A relay thunks somewhere. The mains is live. The security panel might answer now.",
					3.6
				);
			}
			Stage::Full => subs.say(
				"Lights are coming on all through the building. The security panel should answer now.",
				3.6
			),
			_ => {}
		}
		*last = stage;
	}
}

/// The security office panel has no mains until the power's half back.
pub(super) fn gate_panel(
	power: Res<PowerState>,
	mut panels: Query<&mut Interactable>,
	mut stash: Local<Option<(String, Action)>>
) {
	if power.on.is_empty() {
		return;
	}
	let live = power.stage() >= Stage::Mains;
	for mut p in &mut panels {
		let is_panel = matches!(p.action, Action::Story(StoryAction::CamerasOff));
		let is_dead = matches!(&p.action, Action::Message(m) if m.starts_with(DEAD_PANEL));
		if is_panel && !live {
			*stash = Some((p.prompt.clone(), p.action.clone()));
			p.prompt = "Security panel (dead)".into();
			p.action = Action::Message(format!(
				"{DEAD_PANEL}. No mains. There was a generator down in the basement."
			));
		} else if is_dead && live {
			if let Some((prompt, action)) = stash.take() {
				p.prompt = prompt;
				p.action = action;
			}
		}
	}
}

// ---- `--power-test`: a bot plays every box and logs what happened ---------------------------

#[derive(Default)]
pub(super) struct Bot {
	box_i:   usize,
	phase:   u8,
	t:       f32,
	noises:  u32,
	tap:     f32,
	side:    usize,
	broke:   bool,
	started: f32,
	shot:    bool,
	aborted: bool
}

#[allow(clippy::too_many_arguments)]
pub(super) fn power_test(
	mut commands: Commands,
	time: Res<Time>,
	power: Res<PowerState>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut mouse: ResMut<ButtonInput<MouseButton>>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut events: MessageWriter<StoryAction>,
	mut noise: MessageReader<Noise>,
	mut guards: Query<&mut Guard>,
	panels: Query<&Interactable>,
	mut bot: Local<Bot>,
	mut exit: MessageWriter<AppExit>
) {
	let dt = time.delta_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	let t = time.elapsed_secs();
	// Keep him from interrupting a scripted run (the tackle flow has its own tests).
	for mut g in &mut guards {
		g.stun = 5.0;
	}
	// Keys are tapped, never held: let go of last frame's so a press registers again.
	for k in KEYS {
		keys.release(k);
	}
	bot.noises += noise.read().filter(|Noise(_, r)| (19.0..19.5).contains(r)).count() as u32;
	if t < 5.0 || power.on.is_empty() {
		return;
	}
	let n = BOXES.len();
	let shot = |commands: &mut Commands, name: String| {
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(name));
	};
	if bot.box_i >= n {
		if bot.phase == 0 {
			bot.phase = 1;
			bot.t = 0.0;
			let dead = panels
				.iter()
				.filter(|p| matches!(&p.action, Action::Message(m) if m.starts_with(DEAD_PANEL)))
				.count();
			let live = panels
				.iter()
				.filter(|p| matches!(p.action, Action::Story(StoryAction::CamerasOff)))
				.count();
			info!(
				"power-test: all done: {}/{} on, stage {:?}, panels dead {dead} live {live}",
				power.count(),
				power.total(),
				power.stage()
			);
			shot(&mut commands, "shots/power_end.png".into());
		}
		bot.t += dt;
		if bot.t > 1.5 {
			exit.write(AppExit::Success);
		}
		return;
	}
	let i = bot.box_i;
	let spec = &BOXES[i];
	// Phase 0: stand at the box; 1: look at it a moment; 2: playing.
	match bot.phase {
		0 => {
			player.pos = spec.stand();
			player.vel = Vec3::ZERO;
			player.yaw = spec.yaw();
			player.pitch = -0.05;
			bot.phase = 1;
			bot.t = 0.0;
			bot.shot = false;
			bot.broke = false;
			bot.tap = 0.0;
			bot.side = 0;
		}
		1 => {
			player.pos = spec.stand();
			bot.t += dt;
			if bot.t > 1.2 && !bot.shot {
				bot.shot = true;
				shot(&mut commands, format!("shots/power_{i}_box.png"));
			}
			if bot.t > 2.0 {
				events.write(StoryAction::Power(i));
				bot.phase = 2;
				bot.t = 0.0;
				bot.noises = 0;
				bot.started = t;
				bot.shot = false;
			}
		}
		_ => {
			bot.t += dt;
			// Last box: let go by walking off, to test aborting.
			if i == n - 1 && !bot.aborted && bot.phase == 2 && bot.t > 0.6 && power.session.is_some() {
				bot.phase = 3;
				bot.aborted = true;
				player.pos += spec.facing * 5.0;
				bot.t = 0.0;
				return;
			}
			if bot.phase == 3 {
				if bot.t > 0.3 {
					info!(
						"power-test: box {i} walk-away abort: session open = {}",
						power.session.is_some()
					);
					bot.phase = 4;
					bot.t = 0.0;
					player.pos = spec.stand();
					events.write(StoryAction::Power(i));
				}
				return;
			}
			if bot.phase == 4 {
				bot.phase = 2;
				bot.started = t;
				bot.t = 0.0;
				return;
			}
			let Some(s) = &power.session else {
				if power.on[i] {
					info!(
						"power-test: box {i} ({}, {:?} tier {}) ON in {:.1}s, failure noises heard {}",
						spec.name,
						spec.kind,
						spec.tier,
						t - bot.started,
						bot.noises
					);
					bot.box_i += 1;
					bot.phase = 0;
				} else if bot.t > 1.0 {
					// Quit by itself (a time-out?): open it again.
					info!(
						"power-test: box {i} not open: outcome {:?}, struggle {}, hide {}, player {:?}",
						story.outcome,
						story.struggle.is_some(),
						player.hide.is_some(),
						player.pos
					);
					events.write(StoryAction::Power(i));
					bot.t = 0.0;
				}
				return;
			};
			if bot.t > 3.0 && !bot.shot {
				bot.shot = true;
				shot(&mut commands, format!("shots/power_{i}_ui.png"));
			}
			if t - bot.started > 240.0 {
				warn!("power-test: box {i} timed out");
				exit.write(AppExit::Success);
				return;
			}
			// One deliberate mistake first, to see the noise it makes.
			let mistake = !bot.broke
				&& match &s.mini {
					Mini::Sequence(q) => !q.playing(),
					_ => bot.t > 1.0
				};
			if mistake {
				bot.broke = true;
				match &s.mini {
					Mini::Sequence(q) => {
						keys.press(KEYS[(q.pattern()[0] + 1) % logic::SLOTS]);
					}
					Mini::Wires(w) => {
						keys.press(KEYS[(w.answer() + 1) % w.right.len()]);
					}
					Mini::Tuning(_) => {}
					Mini::Crank(_) => {
						keys.press(KEYS[0]);
						keys.release(KEYS[0]);
						keys.press(KEYS[0]);
					}
				}
				return;
			}
			match &s.mini {
				Mini::Sequence(q) => {
					if !q.playing() && (bot.t - bot.tap > 0.12 || bot.tap == 0.0) {
						bot.tap = bot.t;
						keys.press(KEYS[q.pattern()[q.done]]);
					}
				}
				Mini::Wires(w) => {
					if bot.t - bot.tap > 0.25 {
						bot.tap = bot.t;
						keys.press(KEYS[w.answer()]);
					}
				}
				Mini::Tuning(tu) => {
					if tu.dial + 0.0 < tu.centre {
						mouse.press(MouseButton::Right);
					} else {
						mouse.release(MouseButton::Right);
					}
				}
				Mini::Crank(_) => {
					if bot.t - bot.tap > 0.25 {
						bot.tap = bot.t;
						keys.press(KEYS[bot.side]);
						bot.side = 1 - bot.side;
					}
				}
			}
		}
	}
}

/// The generator's own sounds: the engine labouring while you work on it, and it catching.
#[derive(Default)]
pub(super) struct GeneratorSfx {
	working: Option<Handle<AudioSource>>,
	on:      Option<Handle<AudioSource>>,
	/// The looping sound while the minigame is open.
	playing: Option<Entity>,
	/// How many were on last frame (a restart starts it over).
	was_on:  usize
}

pub(super) fn generator_sound(
	mut commands: Commands,
	power: Res<PowerState>,
	settings: Res<crate::settings::Settings>,
	mut sources: ResMut<Assets<AudioSource>>,
	mut st: Local<GeneratorSfx>
) {
	let file = |sources: &mut Assets<AudioSource>, bytes: &'static [u8]| {
		sources.add(AudioSource {
			bytes: std::sync::Arc::from(bytes)
		})
	};
	let working = st
		.working
		.get_or_insert_with(|| file(&mut sources, include_bytes!("../../../assets/audio/sfx/generator_working.mp3")))
		.clone();
	let on = st
		.on
		.get_or_insert_with(|| file(&mut sources, include_bytes!("../../../assets/audio/sfx/generator_on.mp3")))
		.clone();
	let vol = bevy::audio::Volume::Linear(settings.effects.clamp(0.0, 1.0));
	match (power.session.is_some(), st.playing) {
		(true, None) => {
			st.playing = Some(commands.spawn((AudioPlayer::new(working), PlaybackSettings::LOOP.with_volume(vol))).id());
		}
		(false, Some(e)) => {
			commands.entity(e).try_despawn();
			st.playing = None;
		}
		_ => {}
	}
	let n = power.count();
	if n > st.was_on {
		commands.spawn((AudioPlayer::new(on), PlaybackSettings::DESPAWN.with_volume(vol)));
	}
	st.was_on = n;
}
