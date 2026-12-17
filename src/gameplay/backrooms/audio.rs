//! The sound of every level, synthesised at startup (no asset files): a fluorescent
//! hum with its whine in the yellow rooms, sodium buzz and rumble in the garage, a
//! drone and wind in the tunnels, lapping water with a long echo in the flooded halls,
//! fans and a 60 Hz hum in the offices; and now and then something far away (a thump,
//! footsteps, a long low moan, a drip). Plus the rush of falling through the ground and
//! the radio in the safe room.

use std::{f32::consts::TAU, sync::Arc};

use bevy::{audio::Volume, prelude::*};

use super::{gen::Style, levels, siren::audio::SirenSounds};
use crate::{player::Player, textures::Rng};

pub(super) const RATE: u32 = 44_100;

#[derive(Resource)]
pub struct Sounds {
	ambient:          Vec<Handle<AudioSource>>,
	whoosh:           Handle<AudioSource>,
	pub(super) wind:  Handle<AudioSource>,
	pub(super) heart: Handle<AudioSource>,
	distant:          Vec<Handle<AudioSource>>,
	drip:             Handle<AudioSource>,
	radio:            Handle<AudioSource>,
	pub siren:        SirenSounds
}

/// The ambience loop playing, and for which level.
#[derive(Component)]
pub struct Hum(pub usize);

/// How far a hum has faded in (0 to 1): a new level's hum comes up over a second or two.
#[derive(Component, Default)]
pub struct HumGain(pub f32);

/// A hum on its way out: it fades away instead of cutting off.
#[derive(Component)]
pub struct Leaving(pub f32);

/// A transition's wind and heartbeat loops.
#[derive(Component)]
pub struct FxLoop(pub bool);

/// The radio of the safe room.
#[derive(Component)]
pub struct Radio;

pub(super) fn wav(samples: &[f32]) -> AudioSource {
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

pub(super) fn secs(s: f32) -> usize {
	(s * RATE as f32) as usize
}

/// 4 s loop of whole cycles (60, 120, 180 Hz and a 7.5 kHz whine), so it never clicks.
pub fn hum_samples() -> Vec<f32> {
	(0..secs(4.0))
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let swell = 1.0 + 0.15 * (t * TAU * 0.5).sin();
			(0.5 * (t * TAU * 60.0).sin() + 0.28 * (t * TAU * 120.0).sin() + 0.12 * (t * TAU * 180.0).sin())
				* swell
				* 0.6
				+ 0.012 * (t * TAU * 7500.0).sin()
		})
		.collect()
}

/// Blend the end of a noise loop into its start so it repeats without a click.
fn loopify(
	v: &mut Vec<f32>,
	fade: usize
) {
	let n = v.len();
	for i in 0..fade {
		let k = i as f32 / fade as f32;
		let tail = v[n - fade + i];
		v[i] = v[i] * k + tail * (1.0 - k);
	}
	v.truncate(n - fade);
}

/// Echo that wraps around the loop (so a loop stays a loop).
fn circular_echo(
	v: &mut [f32],
	delays: &[(f32, f32)]
) {
	let src = v.to_vec();
	let n = v.len();
	for (d, g) in delays {
		let off = secs(*d) % n;
		for i in 0..n {
			v[i] += src[(i + n - off) % n] * g;
		}
	}
}

/// The ambience loop of a style (about 4 s).
pub fn ambient_samples(style: Style) -> Vec<f32> {
	if style == Style::Yellow {
		return hum_samples();
	}
	let mut rng = Rng::new(900 + style as u64);
	let n = secs(4.0) + secs(0.25);
	let mut lp = 0.0;
	let mut lp2 = 0.0;
	let mut v: Vec<f32> = (0..n)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let white = rng.f() * 2.0 - 1.0;
			lp += (white - lp) * 0.04;
			lp2 += (white - lp2) * 0.004;
			let sine = |f: f32| (t * TAU * f).sin();
			match style {
				// Sodium lamps: a 100 Hz buzz on a rumble.
				Style::Garage => 0.3 * sine(100.0) + 0.14 * sine(200.0) + 0.3 * sine(25.0) + lp2 * 4.0,
				// A deep drone, a beating pair, wind in the pipes.
				Style::Tunnels => 0.35 * sine(40.0) + 0.3 * sine(41.0) + lp * 0.5 * (0.6 + 0.4 * sine(0.5)) + lp2 * 5.0,
				// Water lapping: slow swells of soft noise.
				Style::Pools => lp * (0.5 + 0.5 * sine(0.75)).powi(2) * 1.4 + lp2 * 3.0 * (0.5 + 0.5 * sine(1.25)),
				// Fans and mains hum.
				_ => 0.4 * sine(60.0) + 0.25 * sine(120.0) + 0.1 * sine(240.0) + lp * 0.25
			}
		})
		.collect();
	loopify(&mut v, secs(0.25));
	if style == Style::Pools {
		circular_echo(&mut v, &[(0.27, 0.35), (0.61, 0.25), (1.1, 0.15)]);
	}
	let peak = v.iter().fold(0.001f32, |m, s| m.max(s.abs()));
	v.iter().map(|s| s / peak * 0.7).collect()
}

/// A drop of water, then its echoes.
pub fn drip_samples() -> Vec<f32> {
	let mut out = vec![0.0; secs(2.4)];
	for (k, (at, gain)) in [(0.0, 1.0), (0.21, 0.45), (0.47, 0.25), (0.85, 0.12)]
		.into_iter()
		.enumerate()
	{
		let f = 780.0 + 90.0 * k as f32;
		for i in 0..secs(0.25) {
			let Some(o) = out.get_mut(secs(at) + i) else { break };
			let t = i as f32 / RATE as f32;
			// The pitch of a drop rises as it rings.
			*o += (t * TAU * (f + 600.0 * t)).sin() * (-t * 38.0).exp() * gain * 0.6;
		}
	}
	out
}

/// A music-box tune under static, 8 s: what a radio left on sounds like.
pub fn radio_samples() -> Vec<f32> {
	let notes = [0.0f32, 3.0, 7.0, 12.0, 10.0, 7.0, 3.0, 5.0];
	let mut rng = Rng::new(404);
	let mut out = vec![0.0; secs(8.0)];
	let mut lp = 0.0;
	for (i, o) in out.iter_mut().enumerate() {
		lp += (rng.f() * 2.0 - 1.0 - lp) * 0.3;
		*o = lp * 0.05;
		let t = i as f32 / RATE as f32;
		let (idx, local) = ((t / 1.0) as usize % notes.len(), t % 1.0);
		let f = 261.6 * 2f32.powf(notes[idx] / 12.0);
		*o += ((local * TAU * f).sin() * 0.5 + (local * TAU * f * 2.0).sin() * 0.15) * (-local * 3.5).exp() * 0.35;
	}
	out
}

/// Falling: filtered noise swelling and dropping away.
pub fn whoosh_samples() -> Vec<f32> {
	let mut rng = Rng::new(31);
	let n = secs(2.2);
	let mut lp = 0.0;
	(0..n)
		.map(|i| {
			let k = i as f32 / n as f32;
			let env = (k * std::f32::consts::PI).sin().powf(1.4);
			lp += (rng.f() * 2.0 - 1.0 - lp) * (0.02 + 0.2 * k);
			lp * env * 3.0
		})
		.collect()
}

/// Wind rushing past, a 3 s loop of low-passed noise with a slow swell.
pub fn wind_samples() -> Vec<f32> {
	let mut rng = Rng::new(57);
	let mut lp = 0.0;
	let mut out: Vec<f32> = (0..secs(3.4))
		.map(|i| {
			let t = i as f32 / RATE as f32;
			lp += (rng.f() * 2.0 - 1.0 - lp) * 0.06;
			lp * (0.8 + 0.2 * (t * TAU * 0.6).sin()) * 3.2
		})
		.collect();
	loopify(&mut out, secs(0.4));
	out
}

/// A heartbeat, a 1 s loop: the big beat and the small one.
pub fn heart_samples() -> Vec<f32> {
	let mut out = vec![0.0; secs(1.0)];
	thump(&mut out, 0.02, 0.9);
	thump(&mut out, 0.34, 0.6);
	out
}

fn thump(
	out: &mut [f32],
	at: f32,
	amp: f32
) {
	let mut rng = Rng::new((at * 1000.0) as u64 + 1);
	for i in 0..secs(0.5) {
		let Some(o) = out.get_mut(secs(at) + i) else { break };
		let t = i as f32 / RATE as f32;
		*o += ((t * TAU * 52.0).sin() * 0.8 + (rng.f() - 0.5) * 0.2) * (-t * 11.0).exp() * amp;
	}
}

pub fn distant_samples(kind: usize) -> Vec<f32> {
	let mut out = vec![0.0; secs(3.5)];
	match kind {
		0 => thump(&mut out, 0.1, 0.9),
		1 => (0..6).for_each(|i| thump(&mut out, 0.2 + i as f32 * 0.5, 0.35 + 0.05 * (i % 2) as f32)),
		_ => {
			let mut rng = Rng::new(77);
			let mut lp = 0.0;
			for (i, o) in out.iter_mut().enumerate() {
				let t = i as f32 / RATE as f32;
				let env = (t / 3.5 * std::f32::consts::PI).sin().powi(2);
				lp += (rng.f() - 0.5 - lp) * 0.05;
				*o = ((t * TAU * (78.0 + 9.0 * (t * 1.7).sin())).sin() * 0.5 + lp * 0.8) * env * 0.7;
			}
		}
	}
	out
}

/// Make the sounds at startup.
pub(super) fn setup(
	mut commands: Commands,
	mut sources: ResMut<Assets<AudioSource>>
) {
	commands.insert_resource(Sounds {
		ambient: Style::ALL
			.iter()
			.map(|s| sources.add(wav(&ambient_samples(*s))))
			.collect(),
		whoosh:  sources.add(wav(&whoosh_samples())),
		wind:    sources.add(wav(&wind_samples())),
		heart:   sources.add(wav(&heart_samples())),
		distant: (0..3).map(|k| sources.add(wav(&distant_samples(k)))).collect(),
		drip:    sources.add(wav(&drip_samples())),
		radio:   sources.add(wav(&radio_samples())),
		siren:   SirenSounds::new(&mut sources)
	});
}

/// The rush of a fall (down, or back up).
pub fn play_whoosh(
	commands: &mut Commands,
	sounds: &Sounds
) {
	commands.spawn((
		AudioPlayer::new(sounds.whoosh.clone()),
		PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.8))
	));
}

/// The radio, playing in the safe room (spatial, so you hear it round the corner).
pub fn spawn_radio(
	commands: &mut Commands,
	sounds: &Sounds,
	at: Vec3
) {
	commands.spawn((
		AudioPlayer::new(sounds.radio.clone()),
		PlaybackSettings::LOOP
			.with_spatial(true)
			.with_volume(Volume::Linear(0.8)),
		Transform::from_translation(at),
		Radio
	));
}

pub fn hum_volume(style: Style) -> f32 {
	match style {
		Style::Yellow => 0.35,
		Style::Garage => 0.4,
		Style::Tunnels => 0.45,
		Style::Pools => 0.5,
		Style::Offices => 0.3
	}
}

/// The ambience of the level you are in; something far off (or a drip) now and then.
pub(super) fn ambience(
	mut commands: Commands,
	time: Res<Time>,
	player: Res<Player>,
	sounds: Option<Res<Sounds>>,
	hum: Query<(Entity, &Hum), Without<Leaving>>,
	mut next: Local<f32>
) {
	let Some(sounds) = sounds else { return };
	let here = levels::level_at(player.pos);
	let playing = hum.single().ok();
	match (here, playing) {
		(Some(l), None) => {
			let style = levels::spec(l).style;
			commands.spawn((
				AudioPlayer::new(sounds.ambient[style as usize].clone()),
				PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
				Hum(l),
				HumGain::default()
			));
		}
		(Some(l), Some((e, h))) if h.0 != l => {
			commands.entity(e).insert(Leaving(0.0));
		}
		(None, Some((e, _))) => {
			commands.entity(e).insert(Leaving(0.0));
		}
		_ => {}
	}
	let Some(level) = here else { return };
	let style = levels::spec(level).style;
	*next -= time.delta_secs();
	if *next <= 0.0 {
		let mut rng = Rng::new((time.elapsed_secs() * 1000.0) as u64);
		let drips = matches!(style, Style::Tunnels | Style::Pools);
		*next = if drips {
			rng.range(3.0, 9.0)
		} else {
			rng.range(9.0, 24.0)
		};
		let a = rng.range(0.0, TAU);
		let (sound, far) = if drips && rng.chance(0.7) {
			(sounds.drip.clone(), rng.range(3.0, 14.0))
		} else {
			(
				sounds.distant[rng.below(sounds.distant.len())].clone(),
				rng.range(18.0, 40.0)
			)
		};
		let at = player.pos + Vec3::new(a.cos(), 0.0, a.sin()) * far + Vec3::Y * 1.2;
		commands.spawn((
			AudioPlayer::new(sound),
			PlaybackSettings::DESPAWN
				.with_spatial(true)
				.with_volume(Volume::Linear(0.7)),
			Transform::from_translation(at)
		));
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hum_loops_cleanly() {
		let h = hum_samples();
		assert_eq!(h.len(), secs(4.0));
		// First and last samples are neighbours on the wave: no click at the seam.
		assert!((h[0] - h[h.len() - 1]).abs() < 0.2);
		assert!(h.iter().all(|s| s.abs() < 1.0));
	}

	#[test]
	fn every_style_has_a_quiet_looping_ambience() {
		for style in Style::ALL {
			let a = ambient_samples(style);
			assert!(a.len() >= secs(3.5), "{style:?}");
			assert!(a.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{style:?}");
			let rms = (a.iter().map(|s| s * s).sum::<f32>() / a.len() as f32).sqrt();
			assert!(rms > 0.02, "{style:?} is silent");
		}
		// The styles differ from one another.
		assert_ne!(
			ambient_samples(Style::Garage)[100],
			ambient_samples(Style::Tunnels)[100]
		);
	}

	#[test]
	fn drips_and_radio_are_bounded() {
		assert!(drip_samples().iter().all(|s| s.abs() < 1.0));
		let r = radio_samples();
		assert!(r.iter().all(|s| s.abs() < 1.0) && r.len() == secs(8.0));
	}
}
