//! Playing the dread (dread.rs): the heartbeat, breathing and tinnitus that swell as a
//! guard nears, the screen's tunnel and grey wash, the torch that dims and stutters,
//! and the cues the scheduler hands out (keys, doors, whispers, a figure at the end of
//! the corridor, footsteps that follow you and stop when you stop).
//!
//! Everything is per local player: it reads the local `Player` and whatever guards
//! exist on this machine. Sounds are synthesised at start-up like the rest.

use std::{f32::consts::TAU, sync::Arc};

use bevy::{audio::Volume, prelude::*};

use super::{
	dread::{self, Ctx, Cue, Scheduler, Smoother},
	Guard, Mode
};
use crate::{
	backrooms::guards::{StalkMode, Stalker},
	bhop::Bhopper,
	player::Player,
	story::{Outcome, Story, Subtitles},
	textures::Rng,
	viewmodel::Flashlight,
	world::Colliders,
	Controls
};

const RATE: u32 = 44_100;
/// Loudness of the continuous layers and the one-shots (before dread scales them).
const LOOP_GAIN: f32 = 1.0;
const SHOT_GAIN: f32 = 0.8;
/// The figure in the doorway: how far down the beam (m), how long it stays, and how
/// long you can look at it before it is gone.
const FIGURE_RANGE: (f32, f32) = (9.0, 18.0);
const FIGURE_SECS: f32 = 3.2;
const FIGURE_GONE_AFTER_SEEN: f32 = 0.9;
/// Your footsteps come back this late (s) and for this long (s) a cue.
const FOLLOW_DELAY: f32 = 0.5;
const FOLLOW_SECS: f32 = 14.0;
/// How long a head-tilt lasts (s) and how far (radians).
const TILT_SECS: f32 = 3.0;
const TILT_ANGLE: f32 = 0.3;

#[derive(Resource)]
pub struct Dread {
	pub level:   Smoother,
	pub sched:   Scheduler,
	/// Seconds left of the hidden-tell flicker.
	pub tell:    f32,
	pub nearest: f32,
	pub seen:    bool,
	tilt:        f32,
	follow:      f32,
	steps:       Vec<f32>,
	step_acc:    f32,
	grab:        bool
}

impl Default for Dread {
	fn default() -> Self {
		Self {
			level:    Smoother(0.0),
			sched:    Scheduler::new(0x57A6),
			tell:     0.0,
			nearest:  f32::INFINITY,
			seen:     false,
			tilt:     0.0,
			follow:   0.0,
			steps:    Vec::new(),
			step_acc: 0.0,
			grab:     false
		}
	}
}

#[derive(Message, Clone, Copy)]
pub struct DreadCue(pub Cue);

#[derive(Resource)]
pub(super) struct Sounds {
	heart:   Handle<AudioSource>,
	breath:  Handle<AudioSource>,
	ringing: Handle<AudioSource>,
	keys:    Handle<AudioSource>,
	door:    Handle<AudioSource>,
	whisper: Handle<AudioSource>,
	drag:    Handle<AudioSource>,
	wet:     Handle<AudioSource>,
	growl:   Handle<AudioSource>,
	walkie:  Handle<AudioSource>,
	step:    Handle<AudioSource>,
	grab:    Handle<AudioSource>
}

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Layer {
	Heart,
	Breath,
	Ringing,
	Growl
}

#[derive(Component)]
pub(super) struct Tunnel;

#[derive(Component)]
pub(super) struct Wash;

/// The figure at the end of the corridor.
#[derive(Component)]
pub(super) struct Figure {
	age:  f32,
	seen: f32
}

// ---- synthesis -------------------------------------------------------------------------

fn wav(samples: &[f32]) -> AudioSource {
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
	for s in samples {
		b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
	}
	AudioSource { bytes: Arc::from(b) }
}

fn n(secs: f32) -> usize {
	(secs * RATE as f32) as usize
}

fn white(rng: &mut Rng) -> f32 {
	rng.f() * 2.0 - 1.0
}

/// One-pole low-pass over a slice.
fn lowpass(
	v: &mut [f32],
	a: f32
) {
	let mut y = 0.0;
	for s in v.iter_mut() {
		y += (*s - y) * a;
		*s = y;
	}
}

fn peak_normalise(
	v: &mut [f32],
	to: f32
) {
	let p = v.iter().fold(1e-4f32, |m, s| m.max(s.abs()));
	for s in v.iter_mut() {
		*s *= to / p;
	}
}

/// Two soft thumps a beat, 60 beats a minute (played faster for a faster pulse).
fn heart() -> Vec<f32> {
	let mut v = vec![0.0; n(1.0)];
	for (at, amp) in [(0.0, 1.0), (0.3, 0.7)] {
		for i in 0..n(0.25) {
			let t = i as f32 / RATE as f32;
			v[n(at) + i] += (t * TAU * (58.0 - 120.0 * t)).sin() * (-t * 17.0).exp() * amp;
		}
	}
	peak_normalise(&mut v, 0.9);
	v
}

/// Ragged breathing: noise through a filter, swelling and ebbing every two seconds.
fn breath() -> Vec<f32> {
	let mut rng = Rng::new(31);
	let mut v: Vec<f32> = (0..n(4.0)).map(|_| white(&mut rng)).collect();
	lowpass(&mut v, 0.18);
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let env = (std::f32::consts::PI * t / 2.0).sin().powi(2);
		*s *= env * (0.75 + 0.25 * (t * TAU * 9.0).sin());
	}
	peak_normalise(&mut v, 0.8);
	v
}

/// A thin ringing, whole cycles so the loop never clicks.
fn ringing() -> Vec<f32> {
	let v: Vec<f32> = (0..n(1.0))
		.map(|i| {
			let t = i as f32 / RATE as f32;
			0.5 * (t * TAU * 6100.0).sin() + 0.3 * (t * TAU * 4300.0).sin()
		})
		.collect();
	v
}

fn keys() -> Vec<f32> {
	let mut rng = Rng::new(32);
	let mut v = vec![0.0; n(1.4)];
	for _ in 0..14 {
		let at = n(rng.range(0.0, 1.1));
		let f = rng.range(2400.0, 5200.0);
		let amp = rng.range(0.3, 1.0);
		for i in 0..n(0.13) {
			let t = i as f32 / RATE as f32;
			v[at + i] += ((t * TAU * f).sin() + 0.4 * (t * TAU * f * 1.51).sin()) * (-t * 55.0).exp() * amp;
		}
	}
	peak_normalise(&mut v, 0.7);
	v
}

fn door() -> Vec<f32> {
	let mut rng = Rng::new(33);
	let mut v: Vec<f32> = (0..n(2.2)).map(|_| white(&mut rng)).collect();
	lowpass(&mut v, 0.06);
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		*s = (*s * 3.0 + (t * TAU * 48.0).sin() * 0.8) * (-t * 7.0).exp();
	}
	// A long hollow echo.
	let dry = v.clone();
	for (d, g) in [(0.31, 0.4), (0.62, 0.22), (1.0, 0.1)] {
		for i in n(d)..v.len() {
			v[i] += dry[i - n(d)] * g;
		}
	}
	peak_normalise(&mut v, 0.9);
	v
}

fn whisper() -> Vec<f32> {
	let mut rng = Rng::new(34);
	let mut v: Vec<f32> = (0..n(1.8)).map(|_| white(&mut rng)).collect();
	// Take the lows out: just breath and hiss.
	let mut lows = v.clone();
	lowpass(&mut lows, 0.25);
	for (s, l) in v.iter_mut().zip(&lows) {
		*s -= l;
	}
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		// Three syllables.
		let syl = ((t * 3.3 * TAU * 0.5).sin().max(0.0)).powf(1.5);
		*s *= syl * (1.0 - t / 2.2);
	}
	peak_normalise(&mut v, 0.8);
	v
}

fn drag() -> Vec<f32> {
	let mut rng = Rng::new(35);
	let mut v: Vec<f32> = (0..n(3.2)).map(|_| white(&mut rng)).collect();
	lowpass(&mut v, 0.12);
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let scrape = (t * 2.4).fract();
		*s *= scrape * (1.0 - scrape * 0.6) * (std::f32::consts::PI * t / 3.2).sin();
	}
	peak_normalise(&mut v, 0.7);
	v
}

fn wet() -> Vec<f32> {
	let mut rng = Rng::new(36);
	let mut v: Vec<f32> = (0..n(2.6)).map(|_| white(&mut rng)).collect();
	lowpass(&mut v, 0.1);
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let env = (t * TAU * 0.45).sin().max(0.0).powi(2);
		let crackle = if rng.chance(0.002) { rng.range(0.5, 1.5) } else { 0.0 };
		*s = *s * env * (0.8 + 0.2 * (t * TAU * 31.0).sin()) + crackle * 0.3 * env;
	}
	peak_normalise(&mut v, 0.8);
	v
}

fn growl() -> Vec<f32> {
	let mut rng = Rng::new(37);
	let mut v: Vec<f32> = (0..n(2.4))
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let f = 52.0 + 9.0 * (t * TAU * 0.7).sin();
			// Rough: sawtooth gated at a throat-flutter.
			let saw = (t * f).fract() * 2.0 - 1.0;
			saw * (0.55 + 0.45 * (t * TAU * 27.0).sin()) + 0.35 * white(&mut rng)
		})
		.collect();
	lowpass(&mut v, 0.09);
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		*s *= (std::f32::consts::PI * t / 2.4).sin().powf(0.7);
	}
	peak_normalise(&mut v, 0.9);
	v
}

/// A voice that is nearly a voice: a buzzing glottal source through sliding formants
/// under walkie static, ending in a squelch.
fn walkie() -> Vec<f32> {
	let mut rng = Rng::new(38);
	let len = n(2.0);
	let mut v = vec![0.0; len];
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let pitch = 105.0 + 12.0 * (t * 2.1).sin();
		let f1 = 500.0 + 250.0 * (t * 3.0).sin();
		let f2 = 1500.0 + 500.0 * (t * 1.7).cos();
		let mut sum = 0.0;
		for h in 1..22 {
			let f = pitch * h as f32;
			let w = (-((f - f1) / 180.0).powi(2)).exp() + 0.6 * (-((f - f2) / 260.0).powi(2)).exp();
			sum += w * (t * TAU * f).sin() / h as f32;
		}
		let gate = if (t * 3.0).fract() < 0.8 { 1.0 } else { 0.2 };
		*s = (sum * 0.9 * gate + white(&mut rng) * 0.18) * (std::f32::consts::PI * t / 2.0).sin();
	}
	peak_normalise(&mut v, 0.7);
	v
}

fn step() -> Vec<f32> {
	let mut rng = Rng::new(39);
	let mut v: Vec<f32> = (0..n(0.3)).map(|_| white(&mut rng)).collect();
	lowpass(&mut v, 0.1);
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		*s = (*s * 2.5 + (t * TAU * 70.0).sin()) * (-t * 22.0).exp();
	}
	peak_normalise(&mut v, 0.7);
	v
}

fn grab() -> Vec<f32> {
	let mut rng = Rng::new(40);
	let mut v: Vec<f32> = (0..n(1.2)).map(|_| white(&mut rng)).collect();
	lowpass(&mut v, 0.2);
	for (i, s) in v.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		*s = (*s * 2.0 + (t * TAU * 42.0).sin() * 1.2 + (t * TAU * 180.0).sin() * 0.3) * (-t * 6.0).exp();
	}
	peak_normalise(&mut v, 0.95);
	v
}

// ---- systems ---------------------------------------------------------------------------

pub(super) fn setup(
	mut commands: Commands,
	mut sources: ResMut<Assets<AudioSource>>,
	mut images: ResMut<Assets<Image>>
) {
	let mut add = |v: Vec<f32>| sources.add(wav(&v));
	let s = Sounds {
		heart:   add(heart()),
		breath:  add(breath()),
		ringing: add(ringing()),
		keys:    add(keys()),
		door:    add(door()),
		whisper: add(whisper()),
		drag:    add(drag()),
		wet:     add(wet()),
		growl:   add(growl()),
		walkie:  add(walkie()),
		step:    add(step()),
		grab:    add(grab())
	};
	for (layer, h) in [
		(Layer::Heart, s.heart.clone()),
		(Layer::Breath, s.breath.clone()),
		(Layer::Ringing, s.ringing.clone()),
		(Layer::Growl, s.growl.clone())
	] {
		commands.spawn((
			layer,
			AudioPlayer::new(h),
			PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))
		));
	}
	commands.insert_resource(s);

	// The tunnel: a radial ramp from clear in the middle to black at the edges.
	let size = 128u32;
	let mut data = Vec::with_capacity((size * size * 4) as usize);
	for y in 0..size {
		for x in 0..size {
			let (dx, dy) = (x as f32 / size as f32 - 0.5, y as f32 / size as f32 - 0.5);
			let r = (dx * dx + dy * dy).sqrt() * 2.0;
			let a = dread::smoothstep(0.45, 1.25, r);
			data.extend_from_slice(&[0, 0, 0, (a * 255.0) as u8]);
		}
	}
	let img = images.add(Image::new(
		bevy::render::render_resource::Extent3d {
			width:                 size,
			height:                size,
			depth_or_array_layers: 1
		},
		bevy::render::render_resource::TextureDimension::D2,
		data,
		bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
		bevy::asset::RenderAssetUsages::RENDER_WORLD
	));
	let full = Node {
		position_type: PositionType::Absolute,
		width: Val::Percent(100.0),
		height: Val::Percent(100.0),
		..default()
	};
	commands.spawn((
		Tunnel,
		full.clone(),
		ImageNode::new(img).with_color(Color::srgba(1.0, 1.0, 1.0, 0.0)),
		GlobalZIndex(-20),
		Pickable::IGNORE
	));
	commands.spawn((
		Wash,
		full,
		BackgroundColor(Color::srgba(0.45, 0.47, 0.5, 0.0)),
		GlobalZIndex(-21),
		Pickable::IGNORE
	));
}

/// Line of sight between two points through the building's colliders.
fn clear_between(
	cols: &Colliders,
	a: Vec3,
	b: Vec3
) -> bool {
	let d = b - a;
	let len = d.length();
	if len < 0.1 {
		return true;
	}
	let dir = d / len;
	!cols.0.iter().filter_map(|c| c.ray(a, dir)).any(|t| t + 0.1 < len)
}

/// The dread level and the cues, from where the guards are.
#[allow(clippy::too_many_arguments)]
pub(super) fn sense(
	time: Res<Time>,
	controls: Res<Controls>,
	story: Res<Story>,
	player: Res<Player>,
	cols: Res<Colliders>,
	guards: Query<&Guard>,
	stalkers: Query<&Stalker>,
	mut dread: ResMut<Dread>,
	mut cues: MessageWriter<DreadCue>,
	mut flash: Local<f32>
) {
	if !controls.locked && story.struggle.is_none() {
		return;
	}
	let dt = time.delta_secs().min(0.1);
	let eye = player.pos + Vec3::Y * 1.5;
	let (mut nearest, mut seen, mut chasing, mut at) = (f32::INFINITY, false, false, Vec3::ZERO);
	let mut consider = |pos: Vec3, sees: bool, chase: bool| {
		// A floor between you counts for a lot: it is a flight of stairs.
		let floors = ((pos.y - player.pos.y).abs() / crate::maps::extension::LEVEL).round();
		let d = pos.distance(player.pos) + floors * 10.0;
		if d < nearest {
			nearest = d;
			seen = sees;
			chasing = chase;
			at = pos + Vec3::Y * 1.4;
		}
	};
	for g in &guards {
		consider(g.pos, g.sees, matches!(g.mode, Mode::Chase | Mode::Tackle(_)));
	}
	for s in &stalkers {
		consider(s.pos, s.sees, s.mode == StalkMode::Chase);
	}
	let los = nearest < dread::RANGE_M * 2.0 && clear_between(&cols, eye, at);
	// Pinned: full. Dead (or out): it all lets go.
	let target = if story.struggle.is_some() {
		1.0
	} else if story.outcome != Outcome::Playing {
		0.0
	} else {
		dread::proximity(nearest, seen, los)
	};
	let d = dread.level.step(target, dt);
	dread.nearest = nearest;
	dread.seen = seen;
	dread.tell = (dread.tell - dt).max(0.0);
	dread.tilt = (dread.tilt - dt).max(0.0);
	dread.follow = (dread.follow - dt).max(0.0);
	// The grab: a hit the moment he has you.
	dread.grab = story.struggle.as_ref().is_some_and(|s| s.t < 0.3) && *flash <= 0.0;
	*flash = if story.struggle.is_some() { 1.0 } else { 0.0 };
	let ctx = Ctx {
		dread: d,
		nearest,
		seen,
		chasing
	};
	for cue in dread.sched.tick(dt, &ctx) {
		cues.write(DreadCue(cue));
	}
}

/// The continuous layers follow the dread; the screen's tunnel and wash too.
pub(super) fn layers(
	dread: Res<Dread>,
	story: Res<Story>,
	mut loops: Query<(&Layer, &mut AudioSink)>,
	mut tunnel: Query<&mut ImageNode, With<Tunnel>>,
	mut wash: Query<&mut BackgroundColor, With<Wash>>
) {
	let l = dread::look(dread.level.0);
	for (layer, mut sink) in &mut loops {
		match layer {
			Layer::Heart => {
				sink.set_volume(Volume::Linear(l.heart * LOOP_GAIN));
				sink.set_speed(l.bpm / 60.0);
			}
			// Silent: synthesised breathing (filtered noise, every two seconds) was a
			// constant "hsshhh" under everything.
			Layer::Breath => sink.set_volume(Volume::Linear(0.0)),
			// Faint, and never once you're dead.
			Layer::Ringing => sink.set_volume(Volume::Linear(if story.outcome == Outcome::Playing { l.tinnitus * LOOP_GAIN * 0.3 } else { 0.0 })),
			Layer::Growl => sink.set_volume(Volume::Linear(l.growl * LOOP_GAIN))
		}
	}
	for mut t in &mut tunnel {
		t.color = Color::srgba(1.0, 1.0, 1.0, l.tunnel);
	}
	for mut w in &mut wash {
		// No grey-white wash over the screen any more.
		w.0 = Color::NONE;
	}
}

fn shot(
	commands: &mut Commands,
	h: &Handle<AudioSource>,
	gain: f32
) {
	commands.spawn((
		AudioPlayer::new(h.clone()),
		PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain * SHOT_GAIN))
	));
}

/// What each cue does: a sound, a line, a figure, a tilt.
#[allow(clippy::too_many_arguments)]
pub(super) fn cues(
	mut commands: Commands,
	mut events: MessageReader<DreadCue>,
	sounds: Option<Res<Sounds>>,
	mut dread: ResMut<Dread>,
	mut subs: ResMut<Subtitles>,
	net: Res<crate::net::Net>,
	player: Res<Player>,
	cols: Res<Colliders>,
	figures: Query<(), With<Figure>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let Some(s) = sounds else { return };
	if dread.grab {
		shot(&mut commands, &s.grab, 1.2);
		dread.grab = false;
	}
	for DreadCue(cue) in events.read() {
		match cue {
			Cue::Keys => shot(&mut commands, &s.keys, 0.6),
			Cue::DoorSlam => shot(&mut commands, &s.door, 0.7),
			// The noise-made cues (a drag, a wet breath, a whisper) are left silent.
			Cue::Drag | Cue::WetBreath => {}
			Cue::Growl => shot(&mut commands, &s.growl, 0.9),
			Cue::Whisper => {
				let name = if net.name.is_empty() { "you" } else { net.name.as_str() };
				subs.say(&format!("...{name}..."), 1.8);
			}
			Cue::WalkieMimic => {
				shot(&mut commands, &s.walkie, 0.7);
				subs.say("[walkie] ...nothing here. Nothing here. Nothing here...", 2.6);
			}
			Cue::Follow => dread.follow = FOLLOW_SECS,
			Cue::Tell => dread.tell = 1.2,
			Cue::Tilt => dread.tilt = TILT_SECS,
			Cue::Doorway => {
				if !figures.is_empty() {
					continue;
				}
				// Down the beam: as far as the way is clear, never closer than the minimum.
				let origin = player.pos + Vec3::Y * 1.6;
				let dir = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
				let free = cols
					.0
					.iter()
					.filter_map(|c| c.ray(origin, dir))
					.fold(f32::INFINITY, f32::min);
				if free < FIGURE_RANGE.0 + 1.5 {
					continue;
				}
				let dist = free.min(FIGURE_RANGE.1) - 1.0;
				let at = player.pos + dir * dist;
				let black = mats.add(StandardMaterial {
					base_color: Color::BLACK,
					perceptual_roughness: 1.0,
					unlit: false,
					..default()
				});
				let body = meshes.add(Capsule3d::new(0.22, 1.1));
				let head = meshes.add(Sphere::new(0.14));
				let yaw = Quat::from_rotation_y(dir.x.atan2(dir.z) + std::f32::consts::PI);
				commands
					.spawn((
						Figure { age: 0.0, seen: 0.0 },
						Transform::from_translation(Vec3::new(at.x, player.pos.y + 0.95, at.z)).with_rotation(yaw),
						Visibility::default()
					))
					.with_children(|c| {
						c.spawn((Mesh3d(body), MeshMaterial3d(black.clone()), Transform::IDENTITY));
						c.spawn((Mesh3d(head), MeshMaterial3d(black), Transform::from_xyz(0.0, 0.82, 0.0)));
					});
			}
		}
	}
}

/// The figure watches, then is gone: when you have looked at it a moment, when it has
/// stood long enough, or when you walk toward it.
pub(super) fn figure(
	mut commands: Commands,
	time: Res<Time>,
	player: Res<Player>,
	mut figures: Query<(Entity, &mut Figure, &Transform)>
) {
	for (e, mut f, t) in &mut figures {
		f.age += time.delta_secs();
		let to = t.translation - player.pos;
		let dist = Vec2::new(to.x, to.z).length();
		let look = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
		let facing = look.dot(Vec3::new(to.x, 0.0, to.z).normalize_or_zero()) > 0.93;
		if facing {
			f.seen += time.delta_secs();
		}
		if f.age > FIGURE_SECS || f.seen > FIGURE_GONE_AFTER_SEEN || dist < 5.0 {
			commands.entity(e).despawn();
		}
	}
}

/// Footsteps that answer yours a beat late, and stop the moment you stop.
pub(super) fn follow_steps(
	mut commands: Commands,
	time: Res<Time>,
	player: Res<Player>,
	sounds: Option<Res<Sounds>>,
	mut dread: ResMut<Dread>
) {
	let Some(s) = sounds else { return };
	let dt = time.delta_secs().min(0.1);
	if dread.follow > 0.0 && player.speed > 1.2 && player.on_ground {
		dread.step_acc += dt * player.speed * 0.55;
		if dread.step_acc > 1.0 {
			dread.step_acc = 0.0;
			dread.steps.push(FOLLOW_DELAY);
		}
	} else if player.speed < 0.3 {
		// You stop: so do they, mid-stride.
		dread.steps.clear();
		dread.step_acc = 0.0;
	}
	let mut due = 0;
	for t in dread.steps.iter_mut() {
		*t -= dt;
		if *t <= 0.0 {
			due += 1;
		}
	}
	dread.steps.retain(|t| *t > 0.0);
	for _ in 0..due {
		shot(&mut commands, &s.step, 0.35);
	}
}

/// The torch dims and stutters with the dread, and flickers on the hidden tell.
pub(super) fn torch(
	time: Res<Time>,
	dread: Res<Dread>,
	mut beam: Query<&mut SpotLight, With<Flashlight>>
) {
	let k = dread::torch(dread.level.0, dread.seen, time.elapsed_secs(), dread.tell);
	if k >= 0.999 {
		return;
	}
	for mut s in beam.iter_mut() {
		s.intensity *= k;
	}
}

/// A head tilt (the whole body leans) when he stops to look, or on the cue.
pub(super) fn tilt(
	time: Res<Time>,
	dread: Res<Dread>,
	mut guards: Query<(&Guard, &mut Transform), (Without<Stalker>, Without<crate::backrooms::gentleman::Above>)>,
	mut stalkers: Query<(&Stalker, &mut Transform, Has<Bhopper>)>
) {
	let t = time.elapsed_secs();
	let lean =
		|k: f32| Quat::from_rotation_z(TILT_ANGLE * k * (t * 0.8).sin().signum() * (0.6 + 0.4 * (t * 2.0).sin().abs()));
	for (g, mut tr) in &mut guards {
		if g.hang || g.pinning {
			continue;
		}
		let busy = g.act != crate::characters::clips::Act::None || g.stun > 0.0 || g.killing.is_some();
		let watching = matches!(g.mode, Mode::Watching | Mode::Search(_));
		let k = if busy {
			0.0
		} else if dread.tilt > 0.0 {
			(dread.tilt / TILT_SECS).min(1.0)
		} else if watching {
			0.6
		} else {
			0.0
		};
		// From upright every time, never on top of the last frame's lean: nothing else turns
		// him while he's dazed (or on a guest, between messages), and it used to add up
		// until he rolled over and through the floor.
		let upright = Quat::from_rotation_y(g.yaw);
		tr.rotation = if k > 0.0 { upright * lean(k) } else { upright };
	}
	for (s, mut tr, hopper) in &mut stalkers {
		// (The far ones only move now and then: start from upright here too.)
		tr.rotation = Quat::from_rotation_y(s.yaw);
		if matches!(s.mode, StalkMode::Search(_) | StalkMode::Idle) && dread.nearest < 25.0 {
			tr.rotation *= lean(0.6);
		}
		// A hopper twitches while he waits: a tell for what he is.
		if hopper && !matches!(s.mode, StalkMode::Chase) {
			let tw = ((t * 9.0 + s.pos.x).sin() * (t * 4.3).sin()).powi(7);
			tr.rotation *= Quat::from_rotation_y(tw * 0.5) * Quat::from_rotation_z(tw * 0.12);
		}
	}
}
