//! What he sounds like, synthesised (no asset files): a sub-bass drone that beats
//! against itself, a thin tinnitus ringing, a heartbeat and a hiss of static, all
//! loops (whole cycles, so they never click). `systems::feel` swells them with his
//! nearness and leaves silence when he is far; the page rustle is a one-shot.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::textures::Rng;

pub const RATE: u32 = 44_100;

pub fn secs(s: f32) -> usize {
	(s * RATE as f32) as usize
}

/// 16-bit mono WAV bytes as an audio source.
pub fn wav(samples: &[f32]) -> AudioSource {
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
	AudioSource { bytes: b.into() }
}

#[derive(Resource, Clone)]
pub struct SlenderSounds {
	pub drone: Handle<AudioSource>,
	pub ring:  Handle<AudioSource>,
	pub beat:  Handle<AudioSource>,
	pub hiss:  Handle<AudioSource>,
	pub page:  Handle<AudioSource>
}

impl SlenderSounds {
	pub fn new(sources: &mut Assets<AudioSource>) -> Self {
		SlenderSounds {
			drone: sources.add(wav(&drone_samples())),
			ring:  sources.add(wav(&ring_samples())),
			beat:  sources.add(wav(&beat_samples())),
			hiss:  sources.add(wav(&hiss_samples())),
			page:  sources.add(wav(&page_samples()))
		}
	}
}

/// 4 s loop: 36 Hz and 36.25 Hz beating once every 4 s, an octave and a fifth above
/// it, and a slow swell.
pub fn drone_samples() -> Vec<f32> {
	(0..secs(4.0))
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let swell = 0.8 + 0.2 * (t * TAU * 0.5).sin();
			let s = 0.5 * (t * TAU * 36.0).sin()
				+ 0.5 * (t * TAU * 36.25).sin()
				+ 0.22 * (t * TAU * 72.5).sin()
				+ 0.12 * (t * TAU * 108.0).sin()
				+ 0.05 * (t * TAU * 181.0).sin();
			(s * swell * 0.9).tanh() * 0.8
		})
		.collect()
}

/// 2 s loop: two close high sines (a ringing in the ears) with a tremble.
pub fn ring_samples() -> Vec<f32> {
	(0..secs(2.0))
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let tremble = 0.75 + 0.25 * (t * TAU * 3.0).sin();
			(0.5 * (t * TAU * 5200.0).sin() + 0.35 * (t * TAU * 5203.0).sin() + 0.1 * (t * TAU * 7801.0).sin())
				* tremble
				* 0.5
		})
		.collect()
}

/// 1 s loop: a heartbeat, lub then dub.
pub fn beat_samples() -> Vec<f32> {
	let mut out = vec![0.0f32; secs(1.0)];
	for (at, gain) in [(0.0f32, 1.0f32), (0.3, 0.7)] {
		for i in 0..secs(0.45) {
			let t = i as f32 / RATE as f32;
			let env = (-t * 17.0).exp() * (t / 0.006).min(1.0);
			let s = (t * TAU * 47.0).sin() * 0.8 + (t * TAU * 94.0).sin() * 0.3;
			if let Some(o) = out.get_mut(secs(at) + i) {
				*o += s * env * gain;
			}
		}
	}
	out.iter().map(|s| s.clamp(-1.0, 1.0)).collect()
}

/// 2 s loop of band-limited static.
pub fn hiss_samples() -> Vec<f32> {
	let mut rng = Rng::new(0x5EED_57A7);
	let mut lp = 0.0;
	(0..secs(2.0))
		.map(|_| {
			let n = rng.f() * 2.0 - 1.0;
			lp += (n - lp) * 0.6;
			(n - lp * 0.5) * 0.45
		})
		.collect()
}

/// A page picked up: paper crumpling, 0.6 s.
pub fn page_samples() -> Vec<f32> {
	let mut rng = Rng::new(0xCA9E);
	let mut out = vec![0.0f32; secs(0.6)];
	let mut lp = 0.0;
	let mut env = 0.0f32;
	for (i, o) in out.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		if rng.chance(0.0016) {
			env = rng.range(0.5, 1.0);
		}
		env *= 0.9992;
		let n = rng.f() * 2.0 - 1.0;
		lp += (n - lp) * 0.25;
		*o = (n - lp) * env * (1.0 - (t / 0.6).powi(3)) * 0.5;
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn rms(v: &[f32]) -> f32 {
		(v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt()
	}

	#[test]
	fn every_sound_is_finite_bounded_and_audible() {
		for (name, s) in [
			("drone", drone_samples()),
			("ring", ring_samples()),
			("beat", beat_samples()),
			("hiss", hiss_samples()),
			("page", page_samples())
		] {
			assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{name}");
			assert!(rms(&s) > 0.01, "{name} is silent: {}", rms(&s));
		}
	}

	#[test]
	fn the_loops_have_the_right_lengths() {
		assert_eq!(drone_samples().len(), secs(4.0));
		assert_eq!(ring_samples().len(), secs(2.0));
		assert_eq!(beat_samples().len(), secs(1.0));
		assert_eq!(hiss_samples().len(), secs(2.0));
	}

	#[test]
	fn the_tonal_loops_close_without_a_click() {
		for s in [drone_samples(), ring_samples()] {
			let jump = (s[0] - s[s.len() - 1]).abs();
			let typical = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
			assert!(jump <= typical * 1.5 + 1e-3, "seam {jump} vs step {typical}");
		}
	}

	#[test]
	fn the_heartbeat_is_two_thumps_and_a_gap() {
		let b = beat_samples();
		let win = |a: f32, z: f32| rms(&b[secs(a)..secs(z)]);
		assert!(win(0.0, 0.1) > 0.1 && win(0.3, 0.4) > 0.05);
		assert!(win(0.15, 0.28) < win(0.0, 0.1) * 0.5);
		assert!(win(0.8, 1.0) < 0.01);
	}

	#[test]
	fn the_wav_header_is_sound() {
		let src = wav(&[0.0, 0.5, -0.5]);
		assert_eq!(&src.bytes[..4], b"RIFF");
		assert_eq!(src.bytes.len(), 44 + 6);
	}

	#[test]
	fn it_is_synthesised_the_same_every_time() {
		assert_eq!(hiss_samples()[1000..1020], hiss_samples()[1000..1020]);
	}
}
