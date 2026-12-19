//! The game's glue: picking the guitar up, the song list, the song itself and the
//! result. All of it runs from `drive`, which owns the `Guitar` resource.
//!
//! Timing: the song clock follows how much of the song the speakers have been given
//! (song.rs), minus the player's latency setting. The lead-in is silence in the sound
//! itself, so audio sample `n` is clock time `n / 44100`, and a note at clock time
//! `t` is also at sample `t * 44100` (synth.rs, tested). Bevy gives key presses no
//! timestamp, so a press is stamped with the clock at the frame that reads it:
//! up to one frame of jitter, which the perfect window (45 ms) is wide enough for.

use bevy::{
	audio::Volume,
	prelude::*,
	window::{CursorGrabMode, PrimaryWindow}
};

use super::{
	bounds,
	chart::{SongDef, SONGS},
	judge::{Grade, Judge, Press},
	score::Score,
	song::{Clock, Song},
	synth, ui, Guitar, Prop, Screen
};
use crate::{
	guard::{Guard, Mode},
	interact::InteractState,
	player::WorldCamera,
	settings::Settings,
	story::{Outcome, Story},
	world::Colliders,
	Controls
};

/// What the highway flashes in the middle after a note.
#[derive(Clone, Copy, PartialEq)]
pub enum Flash {
	Perfect,
	Good,
	Miss,
	Ouch,
	Star,
	Fail
}

pub struct Run {
	pub song:        usize,
	pub judge:       Judge,
	pub score:       Score,
	pub clock:       Clock,
	/// What's playing.
	pub audio:       Option<Song>,
	/// The song clock after latency, seconds.
	pub now:         f32,
	pub band:        Entity,
	pub muted_until: f32,
	pub strum_mode:  bool,
	pub held:        u8,
	/// What was last flashed and the clock time it was.
	pub flash:       Option<(Flash, f32)>,
	/// Per lane: clock time of the last hit, for the fret flare.
	pub fret_hit:    [f32; 5],
	pub passed:      bool,
	/// Crowd noises (cheer, boo).
	pub cheer:       Handle<AudioSource>,
	pub boo:         Handle<AudioSource>,
	pub star_t:      f32
}

const LATENCY_FILE: &str = "guitar_latency.txt";

fn latency_path() -> Option<std::path::PathBuf> {
	let dir = std::env::var_os("APPDATA")
		.map(std::path::PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")))?;
	Some(dir.join("StAgnes").join(LATENCY_FILE))
}

pub fn load_latency(mut g: ResMut<Guitar>) {
	if let Some(ms) = latency_path()
		.and_then(|p| std::fs::read_to_string(p).ok())
		.and_then(|t| t.trim().parse::<i32>().ok())
	{
		g.latency_ms = ms.clamp(-300, 300);
	}
}

fn save_latency(ms: i32) {
	if let Some(p) = latency_path() {
		if let Some(d) = p.parent() {
			let _ = std::fs::create_dir_all(d);
		}
		let _ = std::fs::write(p, ms.to_string());
	}
}

/// The lane each key plays: A S D F G, 1-5, arrows (four of them) and Right Ctrl.
const LANE_KEYS: [&[KeyCode]; 5] = [
	&[KeyCode::KeyA, KeyCode::Digit1, KeyCode::ArrowLeft],
	&[KeyCode::KeyS, KeyCode::Digit2, KeyCode::ArrowDown],
	&[KeyCode::KeyD, KeyCode::Digit3, KeyCode::ArrowUp],
	&[KeyCode::KeyF, KeyCode::Digit4, KeyCode::ArrowRight],
	&[KeyCode::KeyG, KeyCode::Digit5, KeyCode::ControlRight]
];

fn lanes(
	keys: &ButtonInput<KeyCode>,
	f: impl Fn(&ButtonInput<KeyCode>, KeyCode) -> bool
) -> u8 {
	LANE_KEYS
		.iter()
		.enumerate()
		.filter(|(_, ks)| ks.iter().any(|k| f(keys, *k)))
		.fold(0u8, |m, (i, _)| m | 1 << i)
}

fn strum_pressed(keys: &ButtonInput<KeyCode>) -> bool {
	keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter)
}

/// Is it safe to start? Not while the guard has noticed you.
fn danger(
	guards: &Query<&mut Guard>,
	story: &Story
) -> bool {
	story.struggle.is_some()
		|| story.outcome != Outcome::Playing
		|| guards
			.iter()
			.any(|g| g.sees || matches!(g.mode, Mode::Chase | Mode::Watching | Mode::Investigate))
}

/// Look at the guitar, press E.
#[allow(clippy::too_many_arguments)]
pub fn pickup(
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	story: Res<Story>,
	cols: Res<Colliders>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	guards: Query<&mut Guard>,
	mut state: ResMut<InteractState>,
	mut g: ResMut<Guitar>
) {
	if g.screen != Screen::Off || !controls.locked || controls.frozen || !story.intro_done {
		return;
	}
	let Ok(cam) = cam.single() else { return };
	let (origin, dir) = (cam.translation(), cam.forward().as_vec3());
	let Some(dist) = bounds().ray(origin, dir).filter(|d| *d <= 3.0) else {
		return;
	};
	if cols
		.0
		.iter()
		.filter_map(|c| c.ray(origin, dir))
		.any(|d| d + 0.05 < dist)
	{
		return;
	}
	state.prompt = Some("Pick up the toy guitar [E]".into());
	if keys.just_pressed(KeyCode::KeyE) {
		if crate::net::others() || crate::net::is_client() {
			state.message = Some(("Not with an audience. (It is a solo thing.)".into(), 4.0));
		} else if danger(&guards, &story) {
			state.message = Some(("Not now. He is right there.".into(), 4.0));
		} else {
			g.screen = Screen::Menu;
			g.dirty = true;
		}
	}
}

/// Puts everything back: the world's controls, the prop, the music.
fn close(
	commands: &mut Commands,
	g: &mut Guitar,
	controls: &mut Controls
) {
	if let Some(r) = g.run.take() {
		commands.entity(r.band).try_despawn();
	}
	if let Some(e) = g.root.take() {
		commands.entity(e).try_despawn();
	}
	g.screen = Screen::Off;
	controls.frozen = false;
}

fn volume(settings: &Settings) -> f32 {
	(settings.master * 0.9).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn start_song(
	commands: &mut Commands,
	g: &mut Guitar,
	sources: &mut Assets<AudioSource>,
	songs: &mut Assets<Song>,
	settings: &Settings
) {
	let def: &'static SongDef = SONGS[g.sel];
	// A recorded song is its stems, after enough silence to put its first beat on the chart's.
	let stems = def.recording.map(|dir| stems(sources, dir)).unwrap_or_default();
	let recorded = stems.iter().any(|(_, lead)| *lead);
	let (parts, wait, gain) = if recorded {
		let parts = stems
			.iter()
			.filter_map(|(h, lead)| Some((sources.get(h)?.clone(), *lead)))
			.collect();
		(parts, STEM_DELAY, STEM_GAIN)
	} else {
		if def.recording.is_some() {
			warn!("guitar: the stems of {:?} are missing; playing it synthesised", def.title);
		}
		let r = synth::render(def);
		let wav = |s: &[f32]| AudioSource {
			bytes: synth::wav(s).into()
		};
		(vec![(wav(&r.band), false), (wav(&r.guitar), true)], 0.0, 1.0)
	};
	let song = Song::new(parts, wait);
	let mut band = commands.spawn_empty();
	if let Some(s) = &song {
		band.insert((
			AudioPlayer(songs.add(s.clone())),
			PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume(settings) * gain))
		));
	}
	let band = band.id();
	let notes = def.notes();
	let score = Score::new(notes.len() as u32, def.harsh);
	g.run = Some(Run {
		song: g.sel,
		judge: Judge::new(notes),
		score,
		clock: Clock::new(),
		audio: song,
		now: 0.0,
		band,
		muted_until: 0.0,
		strum_mode: false,
		held: 0,
		flash: None,
		fret_hit: [-9.0; 5],
		passed: false,
		cheer: sources.add(AudioSource {
			bytes: synth::wav(&synth::cheer()).into()
		}),
		boo: sources.add(AudioSource {
			bytes: synth::wav(&synth::boo()).into()
		}),
		star_t: -9.0
	});
	g.screen = Screen::Play;
	g.dirty = true;
}

/// The seconds of lead-in before a recording's first sample (its first beat lands on
/// the chart's first beat).
const STEM_DELAY: f32 = 1.945;
/// Each stem's level (four of them at once would clip at full).
const STEM_GAIN: f32 = 0.6;

/// A recording's stems: every .ogg in its folder, the melody marked as the lead.
pub fn stems(
	sources: &mut Assets<AudioSource>,
	dir: &str
) -> Vec<(Handle<AudioSource>, bool)> {
	let dir = crate::photo::assets_dir().join(dir);
	let mut files: Vec<_> = std::fs::read_dir(&dir)
		.map(|d| d.flatten().map(|e| e.path()).collect())
		.unwrap_or_default();
	files.retain(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ogg")));
	files.sort();
	files
		.into_iter()
		.filter_map(|p| {
			let lead = p
				.file_name()
				.and_then(|n| n.to_str())
				.is_some_and(|n| n.to_ascii_lowercase().starts_with("melody"));
			let bytes = std::fs::read(&p).ok()?;
			Some((sources.add(AudioSource { bytes: bytes.into() }), lead))
		})
		.collect()
}

fn crowd(
	commands: &mut Commands,
	h: &Handle<AudioSource>,
	settings: &Settings
) {
	commands.spawn((
		AudioPlayer::new(h.clone()),
		PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume(settings) * 0.8))
	));
}

/// The state machine. Runs every frame; does nothing while the guitar is in its place.
#[allow(clippy::too_many_arguments)]
pub fn drive(
	mut commands: Commands,
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	settings: Res<Settings>,
	mut g: ResMut<Guitar>,
	mut controls: ResMut<Controls>,
	mut sources: ResMut<Assets<AudioSource>>,
	mut songs: ResMut<Assets<Song>>,
	mut guards: Query<&mut Guard>,
	mut props: Query<&mut Visibility, With<Prop>>,
	mut windows: Query<(&Window, &mut bevy::window::CursorOptions), With<PrimaryWindow>>
) {
	let open = g.screen != Screen::Off;
	if let Ok(mut v) = props.single_mut() {
		*v = if open {
			Visibility::Hidden
		} else {
			Visibility::Inherited
		};
	}
	if !open {
		return;
	}
	// He stands where he is and you can't move: nothing can happen to you.
	controls.frozen = true;
	for mut guard in &mut guards {
		guard.stun = guard.stun.max(1.0);
	}
	g.age += time.delta_secs();

	if keys.just_pressed(KeyCode::Escape) {
		// The same press released the mouse for the pause menu: take it back.
		controls.locked = true;
		if let Ok((_, mut w)) = windows.single_mut() {
			w.grab_mode = CursorGrabMode::Locked;
			w.visible = false;
		}
		close(&mut commands, &mut g, &mut controls);
		return;
	}

	if g.dirty {
		g.dirty = false;
		g.age = 0.0;
		let s = windows
			.single()
			.map(|(w, _)| (w.height() / 720.0).clamp(0.5, 2.5))
			.unwrap_or(1.0);
		g.scale = s;
		ui::rebuild(&mut commands, &mut g);
	}

	match g.screen {
		Screen::Menu => menu(&mut commands, &keys, &mut g, (&mut *sources, &mut *songs), &settings),
		Screen::Play => play(&mut commands, &time, &keys, &mut g, &settings),
		Screen::Result => {
			if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
				if let Some(r) = g.run.take() {
					commands.entity(r.band).try_despawn();
				}
				g.screen = Screen::Menu;
				g.dirty = true;
			}
		}
		Screen::Off => {}
	}
}

fn menu(
	commands: &mut Commands,
	keys: &ButtonInput<KeyCode>,
	g: &mut Guitar,
	(sources, songs): (&mut Assets<AudioSource>, &mut Assets<Song>),
	settings: &Settings
) {
	let n = SONGS.len();
	if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
		g.sel = (g.sel + 1) % n;
		g.dirty = true;
	}
	if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
		g.sel = (g.sel + n - 1) % n;
		g.dirty = true;
	}
	let step = if keys.pressed(KeyCode::ShiftLeft) { 1 } else { 5 };
	for (k, d) in [(KeyCode::Comma, -step), (KeyCode::Period, step)] {
		if keys.just_pressed(k) {
			g.latency_ms = (g.latency_ms + d).clamp(-300, 300);
			save_latency(g.latency_ms);
			g.dirty = true;
		}
	}
	if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
		start_song(commands, g, sources, songs, settings);
	}
}

fn set_flash(
	run: &mut Run,
	f: Flash
) {
	run.flash = Some((f, run.now));
}

fn play(
	commands: &mut Commands,
	time: &Time,
	keys: &ButtonInput<KeyCode>,
	g: &mut Guitar,
	settings: &Settings
) {
	let latency = g.latency_ms as f32 / 1000.0;
	let Some(run) = g.run.as_mut() else { return };
	let best_slot = run.song;
	let now = run.clock.tick(run.audio.as_ref().and_then(Song::played)) - latency;
	run.now = now;
	let first_note = run.judge.notes.first().map(|n| n.t).unwrap_or(0.0);

	// ---- input --------------------------------------------------------------------
	run.held = lanes(keys, |k, c| k.pressed(c));
	let tapped = lanes(keys, |k, c| k.just_pressed(c));
	let strum = strum_pressed(keys);
	if keys.just_pressed(KeyCode::Tab) || keys.just_pressed(KeyCode::Backspace) {
		if run.score.activate_star() {
			set_flash(run, Flash::Star);
			run.star_t = now;
			crowd(commands, &run.cheer, settings);
		}
	}
	if strum {
		run.strum_mode = true;
	}
	// Once you strum, lane keys only choose frets; before that they play the notes.
	let press = if strum {
		Some(0)
	} else if tapped != 0 && !run.strum_mode {
		Some(tapped)
	} else {
		None
	};
	if let Some(tp) = press {
		match run.judge.press(now, run.held, tp) {
			Press::Hit { grade, err, index } => {
				let before = run.score.mult();
				run.score.hit(grade, err);
				set_flash(
					run,
					if grade == Grade::Perfect {
						Flash::Perfect
					} else {
						Flash::Good
					}
				);
				for lane in 0..5 {
					if run.judge.notes[index].mask & (1 << lane) != 0 {
						run.fret_hit[lane] = now;
					}
				}
				run.muted_until = 0.0;
				if run.score.mult() == 4 && before < 4 {
					crowd(commands, &run.cheer, settings);
				}
			}
			Press::Overstrum => {
				// Before the first note the lane keys are just you warming up.
				if now > first_note - 0.3 {
					run.score.overstrum();
					set_flash(run, Flash::Ouch);
					run.muted_until = now + 0.25;
				}
			}
			Press::Wait => {}
		}
	}
	for _ in run.judge.expire(now) {
		run.score.missed();
		set_flash(run, Flash::Miss);
		run.muted_until = now + 0.35;
	}
	run.score.tick(time.delta_secs());

	// A missed note drops the guitar out of the mix until you are back on it.
	if let Some(s) = &run.audio {
		s.shared
			.muted
			.store(now < run.muted_until, std::sync::atomic::Ordering::Relaxed);
	}

	// ---- the end ------------------------------------------------------------------
	let last = run.judge.notes.last().map(|n| n.t).unwrap_or(0.0);
	let failed = run.score.failed() && now > first_note;
	if failed || (run.judge.done() && now > last + 0.8) {
		run.passed = !failed;
		if failed {
			set_flash(run, Flash::Fail);
			commands.spawn((
				AudioPlayer::new(run.boo.clone()),
				PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume(settings) * 0.9))
			));
		} else {
			crowd(commands, &run.cheer, settings);
		}
		commands.entity(run.band).try_despawn();
		let score = run.score.score;
		if !failed {
			g.best[best_slot] = g.best[best_slot].max(score);
		}
		g.screen = Screen::Result;
		g.dirty = true;
	}
}

#[cfg(test)]
mod stem_tests {
	use bevy::audio::{Decodable, Source};

	use super::*;

	#[test]
	fn bottleneck_stems_decode_and_line_up() {
		let mut sources = Assets::<AudioSource>::default();
		let stems = stems(&mut sources, "audio/music/guitar/bottleneck");
		assert_eq!(stems.len(), 4, "four stems");
		assert_eq!(stems.iter().filter(|(_, lead)| *lead).count(), 1, "one melody");
		let mut lens = Vec::new();
		for (h, _) in &stems {
			let d = sources.get(h).expect("added").decoder();
			let (rate, ch) = (d.sample_rate().get(), d.channels().get());
			let n = d.count();
			lens.push(n as f32 / (rate as f32 * ch as f32));
		}
		println!("stem lengths {lens:?}");
		let (lo, hi) = lens.iter().fold((f32::MAX, 0.0f32), |(a, b), x| (a.min(*x), b.max(*x)));
		assert!(lo > 60.0 && hi - lo < 0.1, "{lens:?}");
	}

	/// By how suddenly the drums get louder at each sixteenth of the grid.
	#[test]
	fn bottleneck_notes_are_on_the_beat() {
		let def = SONGS[3];
		let mut sources = Assets::<AudioSource>::default();
		let drums = crate::photo::assets_dir().join("audio/music/guitar/bottleneck/drums 2.ogg");
		let h = sources.add(AudioSource {
			bytes: std::fs::read(drums).unwrap().into()
		});
		let x: Vec<f32> = sources.get(&h).unwrap().decoder().step_by(2).map(f32::from).collect();
		let power = |from: f32, to: f32| {
			let at = |t: f32| ((t * 44_100.0).max(0.0) as usize).min(x.len());
			let s = &x[at(from)..at(to)];
			s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32
		};
		let step = def.step_secs();
		let rise: Vec<f32> = (0..def.bars.len() * super::super::chart::STEPS)
			.map(|n| {
				let s = def.step_time(n) - STEM_DELAY;
				power(s - 0.005, s + 0.04) - power(s - 0.05, s - 0.01)
			})
			.collect();
		// How often a note has a harder hit under it than a gap does (0.5: no better than
		// chance), with the chart moved over by some steps.
		let score = |moved: usize| {
			let notes: Vec<usize> = def
				.notes()
				.iter()
				.map(|n| ((n.t - def.step_time(0)) / step).round() as usize + moved)
				.collect();
			let (mut won, mut all) = (0, 0);
			for (_, gap) in rise.iter().enumerate().filter(|(i, _)| !notes.contains(i)) {
				for n in notes.iter().filter_map(|n| rise.get(*n)) {
					won += usize::from(n > gap);
					all += 1;
				}
			}
			won as f32 / all as f32
		};
		println!("on the beat {:.2}, a step late {:.2}", score(0), score(1));
		assert!(score(0) > 0.7 && score(1) < 0.5);
	}
}
