//! Sound. The ambient track loops for the whole game: pausing, the menu and
//! cutscenes never stop it. Only being caught does: the jumpscare hits, and the
//! track starts again from the top. Most sound effects are synthesised at start-up;
//! the recorded ones in assets/audio/sfx (footsteps, puddles, the guard's walkie,
//! the flickering lights, the police at the end) are built into the game. All are
//! triggered by watching the game's state, so gameplay code doesn't need to know
//! about audio. Every sound is its own player, so they all play over each other
//! and over the music: nothing here stops or ducks the ambience.

use std::f32::consts::TAU;
use std::sync::Arc;

use bevy::audio::{SpatialAudioSink, SpatialListener, Volume};
use bevy::prelude::*;

use crate::archives::{Archives, FileState};
use crate::guard::{Guard, Mode};
use crate::hazards::Flicker;
use crate::items::Inventory;
use crate::player::{Player, WorldCamera};
use crate::story::{Noise, Outcome, Story};
use crate::textures::Rng;
use crate::viewmodel::FlashlightState;
use crate::world::{Ladders, MapChoice};

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(MusicDuck(1.0))
            .add_systems(Startup, (setup, listener))
            .add_systems(Update, (music, chase_music.after(music), player_sounds, footsteps, flicker_buzz, world_sounds, guard_sounds, clips, inside_ambience, screamer).run_if(resource_equals(MapChoice::Abandoned)));
    }
}

const RATE: u32 = 44_100;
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
    indoor: bool,
}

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
const FLICKER: f32 = 2.6;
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
        $sources.add(AudioSource { bytes: Arc::from(&include_bytes!(concat!("../assets/audio/sfx/", $name))[..]) })
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Sfx {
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
    /// The axe through a window: thump, crash, a long fall of glass.
    Smash,
    /// A pipe letting go: a bang and a roar of steam.
    Burst,
    /// The steam still screaming out.
    Hiss,
    /// A dying strip light snapping on.
    Zap,
    /// The guard's radio chirping on his belt.
    Chirp,
    /// A body coming down through a lift car roof from seven floors up.
    Thud,
    /// A police siren, out past the windows.
    Siren,
}

#[derive(Resource)]
struct Bank {
    sounds: Vec<(Sfx, Vec<Handle<AudioSource>>)>,
    music: Handle<AudioSource>,
    jumpscare: Handle<AudioSource>,
    chase: Handle<AudioSource>,
    files: Files,
    rng: Rng,
    /// The effects volume from the settings.
    gain: f32,
}

/// The recorded effects.
struct Files {
    steps_indoor: Handle<AudioSource>,
    steps_grass: Handle<AudioSource>,
    puddle: Handle<AudioSource>,
    walkie_close: Handle<AudioSource>,
    walkie_far: Handle<AudioSource>,
    flicker: Handle<AudioSource>,
    police: Handle<AudioSource>,
    /// Hitting the bottom of the lift shaft at the end.
    crash: Handle<AudioSource>,
    lift_doors: Handle<AudioSource>,
    lift_hatch: Handle<AudioSource>,
    cameras_off: Handle<AudioSource>,
    window_smash: Handle<AudioSource>,
    ladder: Handle<AudioSource>,
    inside: Handle<AudioSource>,
    screamer: Handle<AudioSource>,
}

impl Bank {
    fn pick(&mut self, s: Sfx) -> Handle<AudioSource> {
        let v = &self.sounds.iter().find(|(k, _)| *k == s).expect("every sound is baked").1;
        v[self.rng.below(v.len())].clone()
    }
}

/// Plays sound `s`. With a position it's panned toward it and fades with distance
/// (`reach` = metres at which it's at half volume); sounds through a floor are muffled down.
fn play(commands: &mut Commands, bank: &mut Bank, s: Sfx, volume: f32, at: Option<(Vec3, Vec3, f32)>) {
    let handle = bank.pick(s);
    play_handle(commands, bank, handle, volume, at);
}

/// [`play`] for any sound, e.g. one of the recordings.
fn play_handle(commands: &mut Commands, bank: &mut Bank, handle: Handle<AudioSource>, volume: f32, at: Option<(Vec3, Vec3, f32)>) {
    let speed = 1.0 + (bank.rng.f() - 0.5) * 0.12;
    let mut settings = PlaybackSettings::DESPAWN.with_speed(speed);
    let mut v = volume * bank.gain;
    let mut transform = Transform::default();
    if let Some((src, ear, reach)) = at {
        let d = src - ear;
        let dist = d.length();
        v *= 1.0 / (1.0 + (dist / reach).powi(2));
        if d.y.abs() > 2.5 {
            v *= 0.3;
        }
        if v < 0.004 {
            return;
        }
        // Pan only: the emitter sits a metre from the listener in the sound's direction.
        transform.translation = ear + d.normalize_or_zero() * 1.0;
        settings = settings.with_spatial(true);
    }
    commands.spawn((AudioPlayer::new(handle), settings.with_volume(Volume::Linear(v)), transform));
}

fn setup(mut commands: Commands, playing: Query<(), With<Ambience>>, mut sources: ResMut<Assets<AudioSource>>, map: Res<MapChoice>) {
    let mut rng = Rng::new(9001);
    let mut sounds = Vec::new();
    use Sfx::*;
    for s in [StepConcrete, StepGrass, Land, BootStep, Glass, Bang, Shutter, Drawer, Paper, Creak, Clank, Chain, Click, Beep, Radio, Smash, Burst, Hiss, Zap, Chirp, Thud, Siren] {
        let variants = match s {
            StepConcrete | StepGrass | BootStep | Clank => 5,
            Zap | Chirp => 4,
            Glass | Bang | Drawer | Creak => 2,
            _ => 1,
        };
        let v = (0..variants).map(|_| sources.add(AudioSource { bytes: wav(&synth(s, &mut rng)) })).collect();
        sounds.push((s, v));
    }
    // Built into the game, so they're there however it's launched.
    let music = sources.add(AudioSource { bytes: Arc::from(&include_bytes!("../assets/audio/ambience.mp3")[..]) });
    let jumpscare = sources.add(AudioSource { bytes: Arc::from(&include_bytes!("../assets/audio/jumpscare.mp3")[..]) });
    let chase = sources.add(AudioSource { bytes: Arc::from(&include_bytes!("../assets/audio/chase.mp3")[..]) });
    let files = Files {
        steps_indoor: sfx_file!(sources, "footsteps_indoor.mp3"),
        steps_grass: sfx_file!(sources, "footsteps_grass.mp3"),
        puddle: sfx_file!(sources, "puddle_step.wav"),
        walkie_close: sfx_file!(sources, "walkie_close.wav"),
        walkie_far: sfx_file!(sources, "walkie_far.wav"),
        flicker: sfx_file!(sources, "flicker_light.wav"),
        police: sfx_file!(sources, "police_ending.wav"),
        crash: sfx_file!(sources, "crash_landing.wav"),
        lift_doors: sfx_file!(sources, "lift_doors_pried.wav"),
        lift_hatch: sfx_file!(sources, "lift_hatch.mp3"),
        cameras_off: sfx_file!(sources, "cameras_off.mp3"),
        window_smash: sfx_file!(sources, "window_smash.mp3"),
        ladder: sfx_file!(sources, "ladder.mp3"),
        inside: sfx_file!(sources, "inside_ambience.wav"),
        screamer: sfx_file!(sources, "screamer.mp3"),
    };
    commands.insert_resource(ChaseLevel::default());
    if *map == MapChoice::Abandoned && playing.is_empty() && !std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test") {
        commands.spawn((AudioPlayer::new(music.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(MUSIC_VOLUME)), Ambience));
    }
    commands.insert_resource(Bank { sounds, music, jumpscare, chase, files, rng, gain: 1.0 });
}

/// The camera's ears.
fn listener(mut commands: Commands, cam: Query<Entity, Added<WorldCamera>>) {
    for e in &cam {
        commands.entity(e).insert(SpatialListener::new(0.25));
    }
}

/// Keeps the ambient track going. Being caught by the guard: jumpscare, the track
/// cuts, then starts again from the beginning.
fn music(
    mut commands: Commands,
    time: Res<Time>,
    story: Res<Story>,
    settings: Res<crate::settings::Settings>,
    mut bank: ResMut<Bank>,
    tracks: Query<Entity, With<Ambience>>,
    mut state: Local<(bool, f32)>,
) {
    if std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test") {
        return;
    }
    let (ref mut dead, ref mut restart_in) = *state;
    bank.gain = settings.effects;
    // A new run after being caught: ready for the next one.
    if *dead && story.outcome == Outcome::Playing {
        *dead = false;
        *restart_in = 0.0;
    }
    if matches!(story.outcome, Outcome::Caught(_)) && !*dead {
        *dead = true;
        for e in &tracks {
            commands.entity(e).despawn();
        }
        if story.tackled {
            commands.spawn((AudioPlayer::new(bank.jumpscare.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.effects))));
        } else {
            let h = bank.files.walkie_close.clone();
            commands.spawn((AudioPlayer::new(h), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(WALKIE * settings.effects))));
        }
        *restart_in = 2.2;
    }
    if *dead && *restart_in > 0.0 {
        *restart_in -= time.delta_secs();
        if *restart_in <= 0.0 {
            commands.spawn((AudioPlayer::new(bank.music.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(MUSIC_VOLUME)), Ambience));
        }
    }
    // Belt and braces: if the track ever ended up missing while playing, bring it back.
    if !*dead && tracks.is_empty() {
        commands.spawn((AudioPlayer::new(bank.music.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(MUSIC_VOLUME)), Ambience));
    }
    bank.rng.f();
}

/// Your own footsteps, landings, the ladder.
#[allow(clippy::too_many_arguments)]
fn player_sounds(
    mut commands: Commands,
    mut bank: ResMut<Bank>,
    player: Res<Player>,
    story: Res<Story>,
    ladders: Option<Res<Ladders>>,
    torch: Option<Res<FlashlightState>>,
    map: Res<MapChoice>,
    mut last: Local<Option<(f32, bool, f32, f32, bool)>>,
) {
    let (prev_bob, was_ground, air, climbed, torch_on) = last.unwrap_or((player.bob_time, true, 0.0, player.pos.y, false));
    let inside = crate::story::inside_building(player.pos) || player.pos.y > 1.0;
    let _ = inside; // (Footsteps themselves are the looping recordings in `footsteps`.)
    let step = (player.bob_time / std::f32::consts::PI).floor() != (prev_bob / std::f32::consts::PI).floor();
    // Splashing through a puddle or the flooded back room: a splash every step.
    if step && player.on_ground && story.outcome == Outcome::Playing && wet(&player, &map) {
        let v = PUDDLE * if player.crouching { 0.4 } else if player.sprinting { 1.2 } else { 1.0 };
        let h = bank.files.puddle.clone();
        play_handle(&mut commands, &mut bank, h, v, None);
    }
    let air = if player.on_ground { 0.0 } else { air + 1.0 / 60.0 };
    if player.on_ground && !was_ground && air > 0.25 {
        play(&mut commands, &mut bank, Sfx::Land, (0.25 + air).min(0.8), None);
    }
    // Rungs: a clank every 30 cm climbed.
    let on_ladder = ladders.is_some_and(|l| l.0.iter().any(|z| z.contains(player.pos + Vec3::Y * 0.4)));
    let mut climbed = climbed;
    if on_ladder {
        // (Silent: no rung clanks.)
        if (player.pos.y - climbed).abs() > 0.3 {
            climbed = player.pos.y;
        }
    } else {
        climbed = player.pos.y;
    }
    let on = torch.as_ref().is_some_and(|t| t.on);
    if on != torch_on && last.is_some() {
        play(&mut commands, &mut bank, Sfx::Click, 0.35, None);
    }
    *last = Some((player.bob_time, player.on_ground, air, climbed, on));
}

/// Things you do to the world: glass, drawers, the phone, firecrackers, the lift.
#[allow(clippy::too_many_arguments)]
fn world_sounds(
    mut commands: Commands,
    mut bank: ResMut<Bank>,
    mut noise: EventReader<Noise>,
    player: Res<Player>,
    archives: Res<Archives>,
    inv: Option<Res<Inventory>>,
    story: Res<Story>,
    lift: Option<Res<crate::story::Elevator>>,
    sec: Option<Res<crate::security::Security>>,
    mut powered: Local<Option<bool>>,
    mut last: Local<(Vec<FileState>, usize, f32, u32, bool, f32)>,
) {
    // The cameras going dead: a relay clunk and a falling whine.
    let now_on = sec.as_ref().map(|s| s.powered);
    if *powered == Some(true) && now_on == Some(false) {
        let h = bank.files.cameras_off.clone();
        play_handle(&mut commands, &mut bank, h, CAMERAS_OFF, None);
    }
    *powered = now_on;
    let ear = player.pos + Vec3::Y * 1.6;
    // The one-off sounds below happen right beside whoever made them, so they play
    // full and unpanned. One from a teammate's machine (co-op) is somewhere else:
    // then it comes from there, fading with distance.
    let here = |at: Vec3| if at.distance(ear) < 6.0 { None } else { Some((at, ear, 8.0)) };
    for Noise(at, radius) in noise.read() {
        let r = *radius;
        if (r - 22.5).abs() < 0.01 {
            // A window going in: right in front of you, so full and unpanned.
            let h = bank.files.window_smash.clone();
            play_handle(&mut commands, &mut bank, h, WINDOW_SMASH, here(*at));
        } else if (r - 31.0).abs() < 0.01 {
            // A body hitting the floor: the tackle, or throwing him off.
            play(&mut commands, &mut bank, Sfx::Land, 1.0, here(*at));
        } else if (r - 31.5).abs() < 0.01 {
            // Scuffling on the floor.
            play(&mut commands, &mut bank, Sfx::Land, 0.4, here(*at));
        } else if r >= 200.0 {
            // A camera tripping: silent (the beeping was too much).
        } else if (r - 27.0).abs() < 0.01 {
            // A pipe bursting right beside you.
            play(&mut commands, &mut bank, Sfx::Burst, 1.0, here(*at));
        } else if (r - 27.5).abs() < 0.01 {
            play(&mut commands, &mut bank, Sfx::Hiss, 0.7, Some((*at, ear, 6.0)));
        } else if (r - 0.31).abs() < 0.001 {
            // A strip light stuttering: over the recorded buzz looping on it (`flicker_buzz`),
            // the crack of the tube striking.
            play(&mut commands, &mut bank, Sfx::Zap, 0.55, Some((*at, ear, 12.0)));
        } else if (r - LADDER_NOISE).abs() < 0.001 {
            // Up or down the shaft ladder: the start of the recording, as long as the climb.
            let v = LADDER * bank.gain;
            commands.spawn((AudioPlayer::new(bank.files.ladder.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v)), Clip { left: CLIMB_SECS, volume: v }));
        } else if (r - 0.32).abs() < 0.001 {
            play(&mut commands, &mut bank, Sfx::Creak, 0.8, Some((*at, ear, 4.0)));
            play(&mut commands, &mut bank, Sfx::Clank, 0.5, Some((*at, ear, 4.0)));
        } else if (r - crate::ending::THUD).abs() < 0.01 {
            // Hitting the bottom of the shaft: the recorded crash.
            let h = bank.files.crash.clone();
            play_handle(&mut commands, &mut bank, h, CRASH, None);
        } else if (r - crate::ending::SIREN).abs() < 0.01 {
            let h = bank.files.police.clone();
            play_handle(&mut commands, &mut bank, h, POLICE, None);
        } else if (r - 14.0).abs() < 0.01 {
            // Prying the lift doors apart (story.rs).
            let h = bank.files.lift_doors.clone();
            play_handle(&mut commands, &mut bank, h, LIFT_DOORS, here(*at));
        } else if (r - 10.0).abs() < 0.01 {
            // Forcing the rusted hatch in the lift car roof open, just overhead.
            let h = bank.files.lift_hatch.clone();
            play_handle(&mut commands, &mut bank, h, LIFT_HATCH, here(*at));
        } else if (r - 48.0).abs() < 0.3 {
            play(&mut commands, &mut bank, Sfx::Bang, 1.0, Some((*at, ear, 18.0)));
        }
    }
    let (ref mut files, ref mut placed, ref mut shutter, ref mut door, ref mut hatch, ref mut fade) = *last;
    // Drawers and files.
    let now: Vec<FileState> = archives.cabinets.iter().map(|c| c.state).collect();
    if files.len() == now.len() {
        for (i, c) in archives.cabinets.iter().enumerate() {
            match (files[i], c.state) {
                (FileState::Closed, FileState::Open) => play(&mut commands, &mut bank, Sfx::Drawer, 0.7, Some((c.file_pos, ear, 6.0))),
                (FileState::Open, FileState::Out) => play(&mut commands, &mut bank, Sfx::Paper, 0.6, Some((c.file_pos, ear, 4.0))),
                _ => {}
            }
        }
    }
    *files = now;
    // The phone and the firecrackers.
    if let Some(inv) = inv {
        if inv.shutter > *shutter + 0.05 {
            play(&mut commands, &mut bank, Sfx::Shutter, 0.5, None);
        }
        *shutter = inv.shutter;
        let n = inv.placed.len();
        if n > *placed {
            play(&mut commands, &mut bank, Sfx::Click, 0.5, None);
        } else if n == 0 && *placed > 0 {
            play(&mut commands, &mut bank, Sfx::Beep, 0.5, None);
        }
        *placed = n;
    }
    // Rattling the chained front door.
    *door = story.door_tries;
    // The lift hatch, and the thump of climbing through it.
    if let Some(lift) = lift {
        // (The hatch opening is the recording, on its noise above.)
        *hatch = lift.hatch_open;
    }
    *fade = story.fade;
}

/// The guard: his boots, his torch clicking, and his walkie every 30-50 seconds.
#[allow(clippy::too_many_arguments)]
fn guard_sounds(
    time: Res<Time>,
    mut commands: Commands,
    mut bank: ResMut<Bank>,
    player: Res<Player>,
    guards: Query<&Guard>,
    mut last: Local<Option<(Vec3, f32, bool, bool)>>,
    mut chirp_in: Local<Option<f32>>,
    mut close: Local<(bool, f32)>,
) {
    let Ok(g) = guards.single() else { return };
    let dt = time.delta_secs();
    let ear = player.pos + Vec3::Y * 1.6;
    let src = g.pos + Vec3::Y * 1.2;
    // Every 30-50 seconds his walkie goes: the close take when he's near you on your
    // floor (panned and fading with distance), else the far take, which already sounds
    // distant, so it's only panned toward him and always heard. And when he comes near,
    // it crackles within a few seconds (if it hasn't for 15), so you hear him close by.
    if chirp_in.is_none() {
        *chirp_in = Some(30.0 + bank.rng.f() * 20.0);
    }
    let (ref mut was_near, ref mut since) = *close;
    *since += dt;
    let is_near = near(src, ear);
    let left = chirp_in.as_mut().unwrap();
    if is_near && !*was_near && *since > 15.0 {
        *left = left.min(1.0 + bank.rng.f() * 2.5);
    }
    *was_near = is_near;
    *left -= dt;
    if *left <= 0.0 {
        *chirp_in = Some(30.0 + bank.rng.f() * 20.0);
        *since = 0.0;
        if is_near {
            let h = bank.files.walkie_close.clone();
            play_handle(&mut commands, &mut bank, h, WALKIE_CLOSE, Some((src, ear, 14.0)));
        } else {
            let h = bank.files.walkie_far.clone();
            let pan = ear + (src - ear).normalize_or_zero();
            commands.spawn((AudioPlayer::new(h), PlaybackSettings::DESPAWN.with_spatial(true).with_volume(Volume::Linear(WALKIE_FAR * bank.gain)), Transform::from_translation(pan)));
        }
    }
    let (prev, walked, light, investigating) = last.unwrap_or((g.pos, 0.0, g.light_on, false));
    let mut walked = walked + Vec2::new(g.pos.x - prev.x, g.pos.z - prev.z).length();
    if walked > 0.72 {
        walked = 0.0;
        // Loud enough to hear him coming down the corridor, louder when he runs.
        let running = matches!(g.mode, Mode::Chase);
        play(&mut commands, &mut bank, Sfx::BootStep, if running { 1.5 } else { 1.15 }, Some((g.pos, ear, 11.0)));
    }
    if g.light_on != light {
        play(&mut commands, &mut bank, Sfx::Click, 0.6, Some((g.pos + Vec3::Y * 1.2, ear, 4.0)));
    }
    let now = matches!(g.mode, Mode::Investigate);
    let _ = investigating; // (No extra walkie when he heads for a noise: it's on its 30-50 s timer.)
    *last = Some((g.pos, walked, g.light_on, now));
}

/// Is the guard near enough for the close walkie take: on your floor, within 12 m.
fn near(src: Vec3, ear: Vec3) -> bool {
    let d = src - ear;
    d.length() < 12.0 && d.y.abs() < 2.5
}

/// Feet in a puddle or wading in the flood (only the abandoned building has water).
fn wet(player: &Player, map: &MapChoice) -> bool {
    *map == MapChoice::Abandoned && crate::maps::abandoned::in_water(player.pos)
}

/// Your footsteps: the indoor or grass recording loops while you walk, faster when
/// you sprint, quieter crouched, and pauses the moment you stop. In water the
/// splashes take over (`player_sounds`).
#[allow(clippy::too_many_arguments)]
fn footsteps(
    mut commands: Commands,
    time: Res<Time>,
    bank: Res<Bank>,
    player: Res<Player>,
    story: Res<Story>,
    map: Res<MapChoice>,
    ladders: Option<Res<Ladders>>,
    mut loops: Query<(&StepLoop, &mut AudioSink)>,
    spawned: Query<&StepLoop>,
    mut level: Local<[f32; 2]>,
) {
    let indoor = crate::story::inside_building(player.pos) || player.pos.y > 1.0;
    let on_ladder = ladders.is_some_and(|l| l.0.iter().any(|z| z.contains(player.pos + Vec3::Y * 0.4)));
    let walking = story.outcome == Outcome::Playing
        && player.on_ground
        && player.speed > 0.6
        && player.hide.is_none()
        && !on_ladder
        && !wet(&player, &map);
    let (vol, speed) = if player.crouching {
        (STEPS_CROUCH, 0.8)
    } else if player.sprinting {
        (STEPS_SPRINT, 1.3)
    } else {
        (STEPS_WALK, 1.0)
    };
    let dt = time.delta_secs();
    for (i, which) in [true, false].into_iter().enumerate() {
        let target = if walking && indoor == which { 1.0 } else { 0.0 };
        // A quick fade either way, so starting and stopping don't click.
        level[i] = if target > level[i] { (level[i] + dt / 0.06).min(1.0) } else { (level[i] - dt / 0.1).max(0.0) };
        if target > 0.0 && !spawned.iter().any(|s| s.indoor == which) {
            let h = if which { bank.files.steps_indoor.clone() } else { bank.files.steps_grass.clone() };
            commands.spawn((AudioPlayer::new(h), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)), StepLoop { indoor: which }));
        }
    }
    for (s, mut sink) in &mut loops {
        let l = level[if s.indoor { 0 } else { 1 }];
        if l > 0.0 {
            sink.set_volume(Volume::Linear(vol * bank.gain * l));
            sink.set_speed(speed);
            if sink.is_paused() {
                sink.play();
            }
        } else if !sink.is_paused() {
            sink.set_volume(Volume::Linear(0.0));
            sink.pause();
        }
    }
}

/// The flickering strip lights: the recorded buzz and crackle loops, panned toward
/// the nearest one that still works and fading with distance (and through floors).
fn flicker_buzz(
    mut commands: Commands,
    bank: Res<Bank>,
    player: Res<Player>,
    story: Res<Story>,
    lights: Query<(&Flicker, &GlobalTransform)>,
    mut buzz: Query<(&mut SpatialAudioSink, &mut Transform), With<FlickerBuzz>>,
    spawned: Query<(), With<FlickerBuzz>>,
) {
    let ear = player.pos + Vec3::Y * 1.6;
    // The tubes hang just under their floor's ceiling, so a tube's storey is read
    // from a couple of metres below it; muffled only when it's on another floor.
    let storey = |y: f32| ((y + 0.6) / crate::maps::extension::LEVEL).floor();
    let loudness = |at: Vec3| {
        let mut v = FLICKER * bank.gain / (1.0 + ((at - ear).length() / 5.0).powi(2));
        if storey(at.y - 2.0) != storey(player.pos.y) {
            v *= 0.15;
        }
        v
    };
    // The loudest working tube (not just the nearest: one through the floor may be closer).
    let loudest = lights.iter().filter(|(f, _)| !f.dead).map(|(_, t)| t.translation()).map(|at| (at, loudness(at))).max_by(|a, b| a.1.total_cmp(&b.1));
    let (mut v, mut pos) = (0.0, ear);
    if let Some((at, l)) = loudest {
        if l >= 0.004 {
            v = l;
            pos = ear + (at - ear).normalize_or_zero();
        }
    }
    if story.outcome != Outcome::Playing {
        v = 0.0;
    }
    if spawned.is_empty() {
        if v > 0.0 {
            commands.spawn((AudioPlayer::new(bank.files.flicker.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)).with_spatial(true), Transform::from_translation(pos), FlickerBuzz));
        }
        return;
    }
    for (mut sink, mut t) in &mut buzz {
        t.translation = pos;
        sink.set_volume(Volume::Linear(v));
        if v > 0.0 && sink.is_paused() {
            sink.play();
        } else if v == 0.0 && !sink.is_paused() {
            sink.pause();
        }
    }
}

// ---- synthesis -------------------------------------------------------------------

fn wav(samples: &[f32]) -> Arc<[u8]> {
    let data = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
    let gain = 0.9 / peak;
    for s in samples {
        b.extend_from_slice(&(((s * gain).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b.into()
}

/// One-pole low-pass coefficient for a cutoff in Hz.
fn lp(fc: f32) -> f32 {
    1.0 - (-TAU * fc / RATE as f32).exp()
}

struct Filt {
    y: f32,
    a: f32,
}
impl Filt {
    fn new(fc: f32) -> Self {
        Filt { y: 0.0, a: lp(fc) }
    }
    fn low(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
    fn high(&mut self, x: f32) -> f32 {
        x - self.low(x)
    }
}

fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * RATE as f32) as usize]
}

/// A decaying noise hit at `t0`, shaped by low/high cutoffs.
fn hit(out: &mut [f32], seed: u64, t0: f32, len: f32, decay: f32, lo: f32, hi: f32, amp: f32) {
    let rng = &mut Rng::new(seed);
    let (mut l, mut h) = (Filt::new(hi), Filt::new(lo));
    let s0 = (t0 * RATE as f32) as usize;
    let n = (len * RATE as f32) as usize;
    for i in 0..n {
        if s0 + i >= out.len() {
            break;
        }
        let t = i as f32 / RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let x = rng.f() * 2.0 - 1.0;
        out[s0 + i] += h.high(l.low(x)) * amp * attack * (-t / decay).exp();
    }
}

/// A decaying sine (a thump or a ring) at `t0`, its pitch sliding by `slide`.
fn tone(out: &mut [f32], t0: f32, len: f32, decay: f32, freq: f32, slide: f32, amp: f32) {
    let s0 = (t0 * RATE as f32) as usize;
    let n = (len * RATE as f32) as usize;
    let mut ph = 0.0f32;
    for i in 0..n {
        if s0 + i >= out.len() {
            break;
        }
        let t = i as f32 / RATE as f32;
        let f = freq * (1.0 + slide * (-t / decay).exp() - slide);
        ph += TAU * f / RATE as f32;
        let attack = (t / 0.003).min(1.0);
        out[s0 + i] += ph.sin() * amp * attack * (-t / decay).exp();
    }
}

fn synth(s: Sfx, rng: &mut Rng) -> Vec<f32> {
    match s {
        Sfx::StepConcrete => {
            // A soft, muffled sole on concrete: mostly low thud, a faint scuff.
            let mut o = buf(0.25);
            tone(&mut o, 0.0, 0.15, 0.035, rng.range(70.0, 90.0), 0.0, 0.6);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.12, 0.025, 120.0, 900.0, 0.5);
            hit(&mut o, rng.below(1 << 30) as u64, rng.range(0.03, 0.06), 0.1, 0.03, 600.0, 2200.0, 0.06);
            o
        }
        Sfx::StepGrass => {
            // A gentle swish of grass and a soft press into the soil.
            let mut o = buf(0.3);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.25, 0.07, 500.0, 2500.0, 0.35);
            hit(&mut o, rng.below(1 << 30) as u64, 0.04, 0.2, 0.05, 1500.0, 4000.0, 0.08);
            tone(&mut o, 0.0, 0.12, 0.035, 65.0, 0.0, 0.5);
            o
        }
        Sfx::BootStep => {
            // A heavy man in work boots: a deep thump you feel, then the heel and sole.
            let mut o = buf(0.4);
            tone(&mut o, 0.0, 0.22, 0.05, rng.range(48.0, 60.0), 0.35, 1.0);
            tone(&mut o, 0.0, 0.15, 0.04, rng.range(85.0, 110.0), 0.25, 0.6);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.07, 0.012, 300.0, 3000.0, 1.1);
            // The heel, then the sole.
            hit(&mut o, rng.below(1 << 30) as u64, rng.range(0.05, 0.08), 0.06, 0.012, 600.0, 4500.0, 0.6);
            o
        }
        Sfx::Land => {
            let mut o = buf(0.5);
            tone(&mut o, 0.0, 0.35, 0.08, 55.0, 0.5, 1.0);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.3, 0.05, 150.0, 2500.0, 0.8);
            o
        }
        Sfx::Glass => {
            let mut o = buf(1.6);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.4, 0.08, 800.0, 12000.0, 1.0);
            tone(&mut o, 0.0, 0.2, 0.05, 90.0, 0.3, 0.6);
            // Shards: lots of little high pings, tumbling down.
            for _ in 0..70 {
                let t = rng.f().powi(2) * 1.2;
                tone(&mut o, t, 0.25, rng.range(0.02, 0.09), rng.range(2500.0, 7500.0), 0.0, rng.range(0.05, 0.25));
            }
            for _ in 0..25 {
                hit(&mut o, rng.below(1 << 30) as u64, rng.range(0.1, 1.3), 0.05, 0.01, 2000.0, 12000.0, 0.3);
            }
            o
        }
        Sfx::Bang => {
            // A string of cracks, each with a boomy tail, and an echo off the walls.
            let mut o = buf(2.6);
            let mut t = 0.0;
            for k in 0..rng.range(5.0, 8.0) as usize {
                let a = if k == 0 { 1.0 } else { rng.range(0.5, 0.9) };
                hit(&mut o, rng.below(1 << 30) as u64, t, 0.3, 0.025, 100.0, 9000.0, a);
                tone(&mut o, t, 0.3, 0.06, rng.range(60.0, 90.0), 0.6, a * 0.6);
                t += rng.range(0.06, 0.22);
            }
            let dry = o.clone();
            for (delay, g) in [(0.11, 0.35), (0.27, 0.22), (0.45, 0.12)] {
                let d = (delay * RATE as f32) as usize;
                let mut f = Filt::new(1800.0);
                for i in d..o.len() {
                    o[i] += f.low(dry[i - d]) * g;
                }
            }
            o
        }
        Sfx::Shutter => {
            let mut o = buf(0.2);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.03, 0.004, 1500.0, 12000.0, 1.0);
            hit(&mut o, rng.below(1 << 30) as u64, 0.07, 0.03, 0.005, 1200.0, 10000.0, 0.7);
            tone(&mut o, 0.0, 0.05, 0.01, 3200.0, 0.0, 0.15);
            o
        }
        Sfx::Drawer => {
            // Steel runners: a rough metallic slide, then the stop.
            let mut o = buf(0.9);
            let mut lo = Filt::new(2600.0);
            let mut hi = Filt::new(900.0);
            let n = (0.55 * RATE as f32) as usize;
            let mut wobble = 0.0f32;
            for (i, s) in o.iter_mut().enumerate().take(n) {
                let t = i as f32 / RATE as f32;
                wobble += (rng.f() - 0.5) * 0.02;
                wobble *= 0.999;
                let grind = 0.5 + 0.5 * (TAU * 38.0 * t + wobble * 40.0).sin().abs();
                let env = (t / 0.05).min(1.0) * (1.0 - t / 0.55);
                *s += hi.high(lo.low(rng.f() * 2.0 - 1.0)) * grind * env * 0.6;
            }
            hit(&mut o, rng.below(1 << 30) as u64, 0.55, 0.2, 0.03, 200.0, 3000.0, 0.9);
            for f in [420.0, 1130.0, 2270.0] {
                tone(&mut o, 0.55, 0.3, 0.08, f, 0.0, 0.18);
            }
            o
        }
        Sfx::Paper => {
            let mut o = buf(0.6);
            for _ in 0..14 {
                hit(&mut o, rng.below(1 << 30) as u64, rng.range(0.0, 0.45), 0.08, rng.range(0.01, 0.03), 2500.0, 11000.0, rng.range(0.3, 0.8));
            }
            o
        }
        Sfx::Creak => {
            // Rusty hinge: stick-slip pulses of a resonant tone, the pitch wandering.
            let mut o = buf(1.6);
            let n = (1.1 * RATE as f32) as usize;
            let mut ph = 0.0f32;
            let mut res = Filt::new(1400.0);
            for (i, s) in o.iter_mut().enumerate().take(n) {
                let t = i as f32 / RATE as f32;
                let f = 190.0 + 70.0 * (t * 3.1).sin() + 40.0 * (t * 7.7).sin();
                ph += f / RATE as f32;
                let pulse = if ph.fract() < 0.12 { 1.0 } else { -0.15 };
                let env = (t / 0.08).min(1.0) * (1.0 - t / 1.1).max(0.0);
                *s += res.low(pulse) * env;
            }
            hit(&mut o, rng.below(1 << 30) as u64, 1.12, 0.3, 0.05, 120.0, 2500.0, 0.9);
            tone(&mut o, 1.12, 0.4, 0.1, 70.0, 0.0, 0.5);
            o
        }
        Sfx::Clank => {
            let mut o = buf(0.5);
            let base = rng.range(380.0, 520.0);
            for (m, a) in [(1.0f32, 0.5), (2.76, 0.3), (5.4, 0.18), (8.9, 0.08)] {
                tone(&mut o, 0.0, 0.5, 0.12 / m.sqrt(), base * m, 0.0, a);
            }
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.03, 0.005, 800.0, 8000.0, 0.5);
            o
        }
        Sfx::Chain => {
            let mut o = buf(1.4);
            for _ in 0..16 {
                let t = rng.range(0.0, 0.8);
                let base = rng.range(1200.0, 2600.0);
                tone(&mut o, t, 0.15, 0.03, base, 0.0, 0.35);
                tone(&mut o, t, 0.15, 0.02, base * 2.3, 0.0, 0.15);
                hit(&mut o, rng.below(1 << 30) as u64, t, 0.02, 0.004, 1500.0, 9000.0, 0.3);
            }
            // The roll-up door shuddering in its frame.
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 1.0, 0.2, 60.0, 900.0, 0.7);
            tone(&mut o, 0.0, 0.8, 0.2, 48.0, 0.0, 0.5);
            o
        }
        Sfx::Click => {
            let mut o = buf(0.08);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.02, 0.003, 1000.0, 9000.0, 1.0);
            hit(&mut o, rng.below(1 << 30) as u64, 0.025, 0.02, 0.003, 1500.0, 9000.0, 0.5);
            o
        }
        Sfx::Beep => {
            let mut o = buf(0.4);
            for t in [0.0, 0.16] {
                let s0 = (t * RATE as f32) as usize;
                for i in 0..(0.09 * RATE as f32) as usize {
                    let x = i as f32 / RATE as f32;
                    o[s0 + i] += if (TAU * 1900.0 * x).sin() > 0.0 { 0.3 } else { -0.3 };
                }
            }
            o
        }
        Sfx::Thud => {
            // A huge, dull impact: sheet steel giving way, the car ringing, then settling.
            let mut o = buf(3.2);
            tone(&mut o, 0.0, 1.6, 0.35, 38.0, 0.8, 1.3);
            tone(&mut o, 0.0, 0.9, 0.18, 70.0, 0.5, 0.9);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.6, 0.09, 60.0, 1800.0, 1.6);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.25, 0.03, 900.0, 7000.0, 0.7);
            // The car ringing like a struck bin, and the cables slapping.
            for (f, a) in [(183.0, 0.18), (247.0, 0.12), (391.0, 0.08)] {
                tone(&mut o, 0.01, 2.4, 0.7, f, 0.02, a);
            }
            for k in 0..5 {
                let t = 0.35 + k as f32 * rng.range(0.12, 0.3);
                hit(&mut o, rng.below(1 << 30) as u64, t, 0.2, 0.04, 300.0, 4000.0, 0.25 / (1.0 + k as f32));
            }
            o
        }
        Sfx::Siren => {
            // A wailing siren a way off: a sweeping tone, a little muffled.
            let mut o = buf(9.0);
            let mut ph = 0.0f32;
            let mut lp = 0.0f32;
            for (i, v) in o.iter_mut().enumerate() {
                let t = i as f32 / RATE as f32;
                let f = 950.0 + 420.0 * (t * TAU / 4.5).sin();
                ph += TAU * f / RATE as f32;
                let x = ph.sin() + 0.35 * (ph * 2.0).sin() + 0.15 * (ph * 3.0).sin();
                lp += (x - lp) * 0.25;
                let env = (t / 1.5).min(1.0) * ((9.0 - t) / 1.5).clamp(0.0, 1.0);
                *v = lp * 0.28 * env;
            }
            o
        }
        Sfx::Chirp => {
            // Squelch, a two-note chirp, squelch tail.
            let mut o = buf(0.45);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.05, 0.03, 900.0, 5000.0, 0.35);
            let (a, b) = if rng.chance(0.5) { (1250.0, 1650.0) } else { (1650.0, 1250.0) };
            for (t, f) in [(0.05, a), (0.13, b)] {
                let s0 = (t * RATE as f32) as usize;
                let n = (0.07 * RATE as f32) as usize;
                for i in 0..n {
                    let x = i as f32 / RATE as f32;
                    let env = (i as f32 / 60.0).min(1.0) * (1.0 - i as f32 / n as f32).powf(0.3);
                    o[s0 + i] += (TAU * f * x).sin() * 0.22 * env;
                }
            }
            hit(&mut o, rng.below(1 << 30) as u64, 0.22, 0.12, 0.08, 900.0, 5000.0, 0.25);
            o
        }
        Sfx::Burst => {
            let mut o = buf(4.5);
            // The bang of the joint going.
            tone(&mut o, 0.0, 0.4, 0.08, 55.0, 0.5, 1.0);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.2, 0.05, 60.0, 3000.0, 1.0);
            // Then the steam: a loud broad roar that slowly eases.
            hit(&mut o, rng.below(1 << 30) as u64, 0.02, 4.4, 2.5, 1500.0, 12000.0, 0.9);
            hit(&mut o, rng.below(1 << 30) as u64, 0.02, 4.4, 2.0, 300.0, 2500.0, 0.5);
            o
        }
        Sfx::Hiss => {
            let mut o = buf(5.2);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 5.2, 6.0, 1500.0, 11000.0, 0.6);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 5.2, 6.0, 400.0, 2000.0, 0.3);
            o
        }
        Sfx::Zap => {
            let mut o = buf(0.25);
            // The tube striking: a crackle and a short mains buzz.
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.05, 0.012, 2000.0, 12000.0, 0.5);
            for h in 1..5 {
                tone(&mut o, 0.0, 0.22, 0.12, 100.0 * h as f32, 0.0, 0.2 / h as f32);
            }
            o
        }
        Sfx::Smash => {
            let mut o = buf(2.6);
            // The axe: a dull thump into the frame.
            tone(&mut o, 0.0, 0.3, 0.06, 62.0, 0.6, 1.0);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.12, 0.03, 80.0, 1400.0, 0.9);
            // The pane giving way: a bright, ragged crash.
            hit(&mut o, rng.below(1 << 30) as u64, 0.012, 0.6, 0.11, 1500.0, 14000.0, 1.0);
            hit(&mut o, rng.below(1 << 30) as u64, 0.03, 0.4, 0.06, 3000.0, 16000.0, 0.7);
            for _ in 0..14 {
                // Big pieces cracking off.
                let t = rng.range(0.0, 0.18);
                tone(&mut o, t, 0.35, rng.range(0.05, 0.14), rng.range(1800.0, 4200.0), 0.0, rng.range(0.15, 0.35));
            }
            // Shards raining down and tinkling as they land, thinning out.
            for _ in 0..140 {
                let t = 0.12 + rng.f().powf(1.8) * 1.9;
                tone(&mut o, t, 0.3, rng.range(0.015, 0.08), rng.range(2600.0, 9000.0), 0.0, rng.range(0.03, 0.18) * (1.0 - t / 2.2));
                if rng.chance(0.5) {
                    hit(&mut o, rng.below(1 << 30) as u64, t, 0.03, 0.006, 2500.0, 14000.0, rng.range(0.05, 0.2));
                }
            }
            // Bigger chunks hitting the floor.
            for _ in 0..6 {
                let t = rng.range(0.35, 0.9);
                hit(&mut o, rng.below(1 << 30) as u64, t, 0.08, 0.02, 600.0, 9000.0, rng.range(0.3, 0.5));
                tone(&mut o, t, 0.2, 0.05, rng.range(1200.0, 2500.0), 0.0, 0.2);
            }
            o
        }
        Sfx::Radio => {
            // Squelch, a burst of garbled voice-band static, squelch.
            let mut o = buf(1.1);
            hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.08, 0.04, 400.0, 6000.0, 0.8);
            let mut lo = Filt::new(2800.0);
            let mut hi = Filt::new(500.0);
            for i in (0.1 * RATE as f32) as usize..(0.85 * RATE as f32) as usize {
                let t = i as f32 / RATE as f32;
                let syllable = (0.5 + 0.5 * (t * 23.0).sin() * (t * 7.3).sin()).max(0.0);
                o[i] += hi.high(lo.low(rng.f() * 2.0 - 1.0)) * syllable * 0.7;
            }
            hit(&mut o, rng.below(1 << 30) as u64, 0.87, 0.12, 0.05, 400.0, 6000.0, 0.8);
            o
        }
    }
}

/// The chase track. Up fast when the guard has eyes on you and is coming for you
/// (or jumps you); down within a second once you're out of his sight. Picks up
/// where it left off if he finds you again soon, else starts again from the top.
/// The ambience ducks underneath it.
#[allow(clippy::too_many_arguments)]
fn chase_music(
    mut commands: Commands,
    time: Res<Time>,
    story: Res<Story>,
    settings: Res<crate::settings::Settings>,
    bank: Res<Bank>,
    mut level: ResMut<ChaseLevel>,
    duck: Res<MusicDuck>,
    guards: Query<&Guard>,
    mut chase: Query<(Entity, &mut AudioSink), (With<ChaseMusic>, Without<Ambience>)>,
    mut ambience: Query<&mut AudioSink, With<Ambience>>,
    mut silent: Local<f32>,
    mut sting: Local<bool>,
    mut was_playing: Local<bool>,
) {
    let dt = time.delta_secs();
    let hunted = guards.single().is_ok_and(|g| g.sees && matches!(g.mode, Mode::Chase | Mode::Tackle(_)));
    let playing = story.outcome == Outcome::Playing;
    // The ambush: a jumpscare as he steps out.
    let ambushed = story.ambush.is_some();
    if ambushed && !*sting && playing {
        commands.spawn((AudioPlayer::new(bank.jumpscare.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.effects * 0.9))));
    }
    *sting = ambushed;
    let caught = matches!(story.outcome, Outcome::Caught(_));
    // Back to the start (restart / respawn): the chase music stops dead.
    if playing && !*was_playing {
        level.0 = 0.0;
        for (e, _) in &chase {
            commands.entity(e).despawn();
        }
    }
    *was_playing = playing;
    let target = if (playing && hunted) || (caught && level.0 > 0.0) { 1.0 } else { 0.0 };
    if caught && level.0 > 0.0 {
        // Caught: the chase music keeps going under the jumpscare.
        level.0 = 1.0;
    } else if target > level.0 {
        level.0 = (level.0 + dt / 0.25).min(1.0);
    } else {
        level.0 = (level.0 - dt / 0.9).max(0.0);
    }
    let vol = MUSIC_VOLUME * settings.music * 2.0 * duck.0;
    for mut s in &mut ambience {
        s.set_volume(Volume::Linear(vol * (1.0 - 0.85 * level.0)));
    }
    if level.0 > 0.0 {
        *silent = 0.0;
        match chase.single_mut() {
            Ok((_, mut s)) => {
                s.set_volume(Volume::Linear(vol * 1.1 * level.0));
                if s.is_paused() {
                    s.play();
                }
            }
            Err(_) if target > 0.0 => {
                commands.spawn((AudioPlayer::new(bank.chase.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(vol * 1.1 * level.0)), ChaseMusic));
            }
            Err(_) => {}
        }
    } else {
        *silent += dt;
        for (e, mut s) in &mut chase {
            s.set_volume(Volume::Linear(0.0));
            if !s.is_paused() {
                s.pause();
            }
            if *silent > 8.0 {
                commands.entity(e).despawn();
            }
        }
    }
}

/// A recording cut short: plays for `left` seconds, fading out over the last half second.
#[derive(Component)]
struct Clip {
    left: f32,
    volume: f32,
}

fn clips(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Clip, Option<&mut AudioSink>)>) {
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

/// The inside-the-building ambience: one loop, faded up while you're in the
/// building (any floor, the basement, the shaft) and down when you're outside.
fn inside_ambience(
    mut commands: Commands,
    time: Res<Time>,
    bank: Res<Bank>,
    player: Res<Player>,
    settings: Res<crate::settings::Settings>,
    duck: Res<MusicDuck>,
    mut sinks: Query<&mut AudioSink, With<InsideAmbience>>,
    spawned: Query<(), With<InsideAmbience>>,
    mut level: Local<f32>,
) {
    if std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test") {
        return;
    }
    if spawned.is_empty() {
        commands.spawn((AudioPlayer::new(bank.files.inside.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)), InsideAmbience));
        *level = 0.0;
        return;
    }
    let inside = crate::story::inside_building(player.pos) || player.pos.y > 1.0 || player.pos.y < -0.5;
    let target = if inside { 1.0 } else { 0.0 };
    let step = time.delta_secs() / 1.5;
    *level = if target > *level { (*level + step).min(1.0) } else { (*level - step).max(0.0) };
    for mut s in &mut sinks {
        s.set_volume(Volume::Linear(INSIDE_AMB * settings.music * 2.0 * duck.0 * *level));
    }
}

/// The moment he grabs you (each time the struggle starts): the screamer.
fn screamer(mut commands: Commands, story: Res<Story>, bank: Res<Bank>, mut was: Local<bool>) {
    let grabbed = story.struggle.is_some();
    if grabbed && !*was {
        let v = SCREAMER * bank.gain;
        // The first couple of seconds of it, then it fades: the struggle has its own sounds.
        commands.spawn((AudioPlayer::new(bank.files.screamer.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v)), Clip { left: 2.5, volume: v }));
    }
    *was = grabbed;
}
