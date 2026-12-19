//! Sound. The ambient track loops for the whole game: pausing, the menu and
//! cutscenes never stop it. Only being caught does: the jumpscare hits, and the
//! track starts again from the top. Most sound effects are synthesised at start-up;
//! the recorded ones in assets/audio/sfx (footsteps, puddles, the guard's walkie,
//! the flickering lights, the police at the end) are built into the game. All are
//! triggered by watching the game's state, so gameplay code doesn't need to know
//! about audio. Every sound is its own player, so they all play over each other
//! and over the music: nothing here stops or ducks the ambience.

use std::sync::Arc;

use bevy::{
	audio::{SpatialAudioSink, SpatialListener, Volume},
	prelude::*
};

use crate::{
	archives::{Archives, FileState},
	guard::{Guard, Mode},
	hazards::Flicker,
	items::Inventory,
	player::{Player, WorldCamera},
	story::{Noise, Outcome, Story},
	textures::Rng,
	viewmodel::FlashlightState,
	world::{Ladders, MapChoice}
};

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		if std::env::var_os("MUTE").is_some() {
			app.add_systems(Last, weather::mute);
		}
		app.add_plugins(acoustics::AcousticsPlugin)
			.insert_resource(MusicDuck(1.0))
			.init_resource::<MenuLevel>()
			.add_systems(Startup, (setup, listener, weather::setup_weather))
			.add_systems(
				Update,
				(
					music,
					menu_music.before(chase_music),
					chase_music.after(music),
					player_sounds,
					footsteps,
					flicker_buzz,
					world_sounds,
					guard_sounds,
					sounds::guard_steps,
					clips,
					inside_ambience,
					mall_speaker,
					screamer,
					(weather::rain_sound, weather::thunder_sound, weather::shot_sound)
				)
					.run_if(crate::world::haunted)
			);
	}
}

pub(crate) const RATE: u32 = 44_100;
pub(crate) use weather::stereo;
pub const MUSIC_VOLUME: f32 = 0.5;

#[derive(Component)]
pub struct Ambience;

/// How loud the game's own music may be, 0 to 1: the credits (credits.rs) fade it
/// out under "Interlude". Applied to the ambience and the chase track alike.
#[derive(Resource)]
pub struct MusicDuck(pub f32);

/// The chase track: up when the guard has eyes on you and is coming, gone fast when he loses you.
#[derive(Component)]
struct ChaseMusic;

/// How loud the chase track is (0..1); the ambience ducks under it.
#[derive(Resource, Default)]
pub struct ChaseLevel(pub f32);

/// A looping footsteps recording (indoor or grass), played while you walk.
#[derive(Component)]
struct StepLoop {
	indoor: bool
}

/// The guard's looping footsteps.
#[derive(Component)]
struct GuardSteps;
/// How loud his steps are right beside you.
const GUARD_STEPS: f32 = 0.5;

/// The looping buzz-and-crackle of the nearest flickering strip light.
#[derive(Component)]
struct FlickerBuzz;

// Loudness of the recorded effects (before the effects volume setting). Tweak to taste.
const STEPS_WALK: f32 = 0.35;
const STEPS_SPRINT: f32 = 0.55;
const STEPS_CROUCH: f32 = 0.12;
const PUDDLE: f32 = 0.6;
const WALKIE: f32 = 0.7;
/// His walkie on his timer: the close take is a short quiet burst and the far one
/// quieter still, so both are pushed up to sit over the music.
const WALKIE_CLOSE: f32 = 1.6;
const WALKIE_FAR: f32 = 1.4;
// The flicker recording is quiet (about -35 dB), so it needs a big lift.
const FLICKER: f32 = 0.6;
const POLICE: f32 = 0.9;
const CRASH: f32 = 0.9;
const LIFT_DOORS: f32 = 0.9;
const LADDER: f32 = 0.9;
/// The screamer recording is mastered flat out (clipping, about 25 dB over the rest):
/// this brings it to just over the music's loudest moments.
const SCREAMER: f32 = 0.25;
/// The building's own room tone, under the music while you're inside (scaled by the music setting).
const INSIDE_AMB: f32 = 0.15;
/// How long a climb up or down the shaft ladder takes (the screen is black for it,
/// and that much of the ladder recording plays). story.rs uses it for the fade.
pub const CLIMB_SECS: f32 = 2.6;
/// The noise "radius" story.rs sends for a ladder climb (too small for the guard to hear).
pub const LADDER_NOISE: f32 = 0.33;
const LIFT_HATCH: f32 = 0.8;
const CAMERAS_OFF: f32 = 0.8;
const WINDOW_SMASH: f32 = 1.0;

/// A recording from assets/audio/sfx, built into the executable.
macro_rules! sfx_file {
	($sources:expr, $name:literal) => {
		$sources.add(AudioSource {
			bytes: Arc::from(&include_bytes!(concat!("../../assets/audio/sfx/", $name))[..])
		})
	};
}

fn setup(
	mut commands: Commands,
	playing: Query<(), With<Ambience>>,
	mut sources: ResMut<Assets<AudioSource>>,
	map: Res<MapChoice>
) {
	let mut rng = Rng::new(9001);
	let mut sounds: Vec<(Sfx, Vec<Handle<AudioSource>>)> = Vec::new();
	use Sfx::*;
	for s in [
		StepConcrete,
		StepGrass,
		Land,
		BootStep,
		Glass,
		Bang,
		Shutter,
		Drawer,
		Paper,
		Creak,
		Clank,
		Chain,
		Click,
		Beep,
		Radio,
		Smash,
		Burst,
		Hiss,
		Zap,
		Chirp,
		Thud,
		Siren
	] {
		let variants = match s {
			StepConcrete | StepGrass | BootStep | Clank => 5,
			Zap | Chirp => 4,
			Glass | Bang | Drawer | Creak => 2,
			_ => 1
		};
		let v = (0..variants)
			.map(|_| {
				sources.add(AudioSource {
					bytes: wav(&synth(s, &mut rng))
				})
			})
			.collect();
		sounds.push((s, v));
	}
	// Built into the game, so they're there however it's launched.
	let music = sources.add(AudioSource {
		bytes: Arc::from(&include_bytes!("../../assets/audio/ambience.mp3")[..])
	});
	let jumpscare = sources.add(AudioSource {
		bytes: Arc::from(&include_bytes!("../../assets/audio/jumpscare.mp3")[..])
	});
	let chase = sources.add(AudioSource {
		bytes: Arc::from(&include_bytes!("../../assets/audio/chase.mp3")[..])
	});
	let menu = sources.add(AudioSource { bytes: from_disk("audio/menu.mp3") });
	let files = Files {
		steps_indoor: sfx_file!(sources, "footsteps_indoor.mp3"),
		steps_grass:  sfx_file!(sources, "footsteps_grass.mp3"),
		puddle:       sfx_file!(sources, "puddle_step.wav"),
		walkie_close: sfx_file!(sources, "walkie_close.wav"),
		walkie_far:   sfx_file!(sources, "walkie_far.wav"),
		flicker:      sfx_file!(sources, "flicker_light.wav"),
		police:       sfx_file!(sources, "police_ending.wav"),
		crash:        sfx_file!(sources, "crash_landing.wav"),
		lift_doors:   sfx_file!(sources, "lift_doors_pried.wav"),
		lift_hatch:   sfx_file!(sources, "lift_hatch.mp3"),
		cameras_off:  sfx_file!(sources, "cameras_off.mp3"),
		window_smash: sfx_file!(sources, "window_smash.mp3"),
		ladder:       sfx_file!(sources, "ladder.mp3"),
		inside:       sfx_file!(sources, "inside_ambience.wav"),
		screamer:     sfx_file!(sources, "screamer.mp3")
	};
	// The raw bytes of every positional effect, so a sound can be re-decoded through
	// the acoustic filter chain (see `acoustics::AcousticSource`).
	let mut raw = std::collections::HashMap::new();
	for h in sounds.iter().flat_map(|(_, v)| v.iter()).chain([
		&files.puddle,
		&files.walkie_close,
		&files.lift_doors,
		&files.lift_hatch,
		&files.window_smash,
		&files.crash
	]) {
		if let Some(a) = sources.get(h) {
			raw.insert(h.id(), a.clone());
		}
	}
	commands.insert_resource(ChaseLevel::default());
	if map.haunted()
		&& !crate::world::mall()
		&& playing.is_empty()
		&& !std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test")
	{
		commands.spawn((
			AudioPlayer::new(music.clone()),
			PlaybackSettings::LOOP.with_volume(Volume::Linear(MUSIC_VOLUME)),
			Ambience
		));
	}
	commands.insert_resource(Bank {
		sounds,
		music,
		jumpscare,
		chase,
		menu,
		files,
		rng,
		gain: 1.0,
		raw
	});
}

/// The camera's ears.
fn listener(
	mut commands: Commands,
	cam: Query<Entity, Added<WorldCamera>>
) {
	for e in &cam {
		commands.entity(e).insert(SpatialListener::new(0.25));
	}
}

pub mod acoustics;

/// A sound that isn't in the public source (see .gitignore), read from the assets folder
/// when the game runs. A build from a fresh clone has no copy: it gets a moment of silence
/// in its place rather than failing to compile.
pub(crate) fn from_disk(path: &str) -> Arc<[u8]> {
	match std::fs::read(crate::photo::assets_dir().join(path)) {
		Ok(b) if !b.is_empty() => Arc::from(b),
		_ => {
			warn!("{path} isn't here: silence instead");
			Arc::from(silent_wav())
		}
	}
}

/// A tenth of a second of silence, as a WAV (mono, 16-bit, 22 050 Hz).
fn silent_wav() -> Vec<u8> {
	let rate: u32 = 22_050;
	let data = (rate / 10) * 2;
	let mut w = Vec::with_capacity(44 + data as usize);
	w.extend_from_slice(b"RIFF");
	w.extend_from_slice(&(36 + data).to_le_bytes());
	w.extend_from_slice(b"WAVEfmt ");
	w.extend_from_slice(&16u32.to_le_bytes());
	w.extend_from_slice(&1u16.to_le_bytes());
	w.extend_from_slice(&1u16.to_le_bytes());
	w.extend_from_slice(&rate.to_le_bytes());
	w.extend_from_slice(&(rate * 2).to_le_bytes());
	w.extend_from_slice(&2u16.to_le_bytes());
	w.extend_from_slice(&16u16.to_le_bytes());
	w.extend_from_slice(b"data");
	w.extend_from_slice(&data.to_le_bytes());
	w.resize(44 + data as usize, 0);
	w
}

#[cfg(test)]
mod silence_tests {
	#[test]
	fn the_stand_in_is_a_wav_that_decodes() {
		let w = super::silent_wav();
		assert!(rodio::Decoder::new(std::io::Cursor::new(w)).is_ok());
	}
}
mod bank;
mod music;
mod sounds;
mod synth;
mod weather;
use bank::*;
use music::{chase_music, inside_ambience, mall_speaker, menu_music, music, screamer};
pub use music::{MenuLevel, MenuMusic};
use sounds::{flicker_buzz, footsteps, guard_sounds, player_sounds, world_sounds};
use synth::{synth, wav};

/// A recording cut short: plays for `left` seconds, fading out over the last half second.
#[derive(Component)]
struct Clip {
	left:   f32,
	volume: f32
}

fn clips(
	mut commands: Commands,
	time: Res<Time>,
	mut q: Query<(Entity, &mut Clip, Option<&mut AudioSink>)>
) {
	for (e, mut c, sink) in &mut q {
		c.left -= time.delta_secs();
		if c.left <= 0.0 {
			commands.entity(e).despawn();
		} else if let Some(mut s) = sink {
			s.set_volume(Volume::Linear(c.volume * (c.left / 0.5).min(1.0)));
		}
	}
}

#[derive(Component)]
struct InsideAmbience;
