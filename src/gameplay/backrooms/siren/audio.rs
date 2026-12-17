//! Siren Head's voice, synthesised (no asset files): an air-raid wail swelling up and
//! down through a rusted horn (a bright sawtooth stack, driven into distortion), with
//! fragments of a broadcast voice cut into it: a glottal buzz through vowel formants,
//! bit-crushed and band-limited like a bad PA, between bursts of static.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::super::audio::{secs, wav, RATE};
use crate::textures::Rng;

#[derive(Clone)]
pub struct SirenSounds {
	/// The scream (about 7 s).
	pub scream: Handle<AudioSource>,
	/// A faint, far-off tell (about 6 s).
	pub tell:   Handle<AudioSource>
}

impl SirenSounds {
	pub fn new(sources: &mut Assets<AudioSource>) -> Self {
		SirenSounds {
			scream: sources.add(wav(&scream_samples())),
			tell:   sources.add(wav(&tell_samples()))
		}
	}
}

/// The wail's pitch (Hz) at time `t`: up and down on a 3.2 s cycle with a little waver.
pub fn wail_freq(t: f32) -> f32 {
	let cycle = 0.5 - 0.5 * (t * TAU / 3.2).cos();
	420.0 + 380.0 * cycle + 6.0 * (t * TAU * 5.5).sin()
}

/// A two-pole resonator (a vocal-tract formant).
struct Formant {
	a1: f32,
	a2: f32,
	g:  f32,
	y1: f32,
	y2: f32
}

impl Formant {
	fn new(
		freq: f32,
		bw: f32
	) -> Self {
		let r = (-PI * bw / RATE as f32).exp();
		let w = TAU * freq / RATE as f32;
		Formant {
			a1: 2.0 * r * w.cos(),
			a2: -r * r,
			g:  1.0 - r,
			y1: 0.0,
			y2: 0.0
		}
	}

	fn run(
		&mut self,
		x: f32
	) -> f32 {
		let y = self.g * x + self.a1 * self.y1 + self.a2 * self.y2;
		self.y2 = self.y1;
		self.y1 = y;
		y
	}
}

/// Vowel formants (F1, F2) of /a/ /o/ /e/ /i/ /u/.
const VOWELS: [(f32, f32); 5] = [
	(730.0, 1090.0),
	(570.0, 840.0),
	(530.0, 1840.0),
	(270.0, 2290.0),
	(300.0, 870.0)
];

/// One voiced fragment of `len` seconds starting at `at`, mixed into `out`: a few
/// vowels glided between, a falling pitch, bit-crushed and chopped like a failing PA.
fn voice_fragment(
	out: &mut [f32],
	at: f32,
	len: f32,
	seed: u64,
	gain: f32
) {
	let mut rng = Rng::new(seed);
	let n = secs(len);
	let (v0, v1, v2) = (rng.below(5), rng.below(5), rng.below(5));
	let mut f1 = Formant::new(VOWELS[v0].0, 90.0);
	let mut f2 = Formant::new(VOWELS[v0].1, 120.0);
	let mut phase = 0.0f32;
	let (mut hold, mut held) = (0usize, 0.0f32);
	let f0_start = rng.range(105.0, 150.0);
	for i in 0..n {
		let Some(o) = out.get_mut(secs(at) + i) else { break };
		let k = i as f32 / n as f32;
		let target = match k {
			k if k < 0.4 => VOWELS[v0],
			k if k < 0.75 => VOWELS[v1],
			_ => VOWELS[v2]
		};
		if i % 64 == 0 {
			f1 = Formant {
				a1: Formant::new(target.0, 90.0).a1,
				..f1
			};
			f2 = Formant {
				a1: Formant::new(target.1, 120.0).a1,
				..f2
			};
		}
		let f0 = f0_start * (1.0 - 0.25 * k) * (1.0 + 0.02 * (k * 40.0).sin());
		phase = (phase + f0 / RATE as f32).fract();
		// A glottal buzz: a sharp pulse once a cycle.
		let pulse = (1.0 - phase).powi(3) * 2.0 - 0.5;
		let voiced = f1.run(pulse) * 6.0 + f2.run(pulse) * 4.0;
		// Chopped, as if the signal keeps dropping out.
		let chop = if ((k * 9.0 + rng.f() * 0.02).fract()) < 0.85 {
			1.0
		} else {
			0.2
		};
		let env = (k * PI).sin().powf(0.6) * chop;
		// Bit-crush and sample-and-hold.
		if hold == 0 {
			held = (voiced * 6.0).round() / 6.0;
			hold = 3;
		}
		hold -= 1;
		*o += held.clamp(-1.0, 1.0) * env * gain;
	}
}

/// Static between the fragments.
fn static_burst(
	out: &mut [f32],
	at: f32,
	len: f32,
	seed: u64,
	gain: f32
) {
	let mut rng = Rng::new(seed);
	let mut lp = 0.0;
	for i in 0..secs(len) {
		let Some(o) = out.get_mut(secs(at) + i) else { break };
		let k = i as f32 / secs(len) as f32;
		lp += (rng.f() * 2.0 - 1.0 - lp) * 0.5;
		*o += lp * (k * PI).sin() * gain;
	}
}

/// The scream: wail plus broadcast fragments plus static, 7 s.
pub fn scream_samples() -> Vec<f32> {
	let n = secs(7.0);
	let mut out = vec![0.0f32; n];
	let mut phase = 0.0f32;
	for (i, o) in out.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let f = wail_freq(t);
		phase = (phase + f / RATE as f32).fract();
		// A stack of harmonics weighted toward the horn's resonances (~900 and ~2100 Hz).
		let mut s = 0.0;
		for k in 1..=9 {
			let hz = f * k as f32;
			let horn =
				1.0 + 1.6 * (-((hz - 900.0) / 350.0).powi(2)).exp() + 1.0 * (-((hz - 2100.0) / 500.0).powi(2)).exp();
			s += (phase * TAU * k as f32).sin() / (k as f32).powf(0.8) * horn;
		}
		let env = (t / 0.35).min(1.0) * (1.0 - ((t - 5.8) / 1.2).clamp(0.0, 1.0));
		*o = (s * 0.32 * env * (1.0 + 0.1 * (t * TAU * 11.0).sin())).tanh() * 0.75;
	}
	for (k, at) in [0.9f32, 2.55, 4.1, 5.35].into_iter().enumerate() {
		static_burst(&mut out, at - 0.1, 0.7, 10 + k as u64, 0.12);
		voice_fragment(&mut out, at, 0.5 + 0.1 * (k % 2) as f32, 700 + k as u64 * 31, 0.34);
	}
	let peak = out.iter().fold(0.001f32, |m, s| m.max(s.abs()));
	out.iter()
		.map(|s| (s / peak.max(1.0) * 0.95).clamp(-1.0, 1.0))
		.collect()
}

/// A faint, distant version: a slow low tone and one broken fragment under static.
pub fn tell_samples() -> Vec<f32> {
	let n = secs(6.0);
	let mut out = vec![0.0f32; n];
	let mut phase = 0.0f32;
	let mut lp = 0.0f32;
	for (i, o) in out.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let f = 230.0 + 90.0 * (0.5 - 0.5 * (t * TAU / 6.0).cos());
		phase = (phase + f / RATE as f32).fract();
		let s: f32 = (1..=4).map(|k| (phase * TAU * k as f32).sin() / (k * k) as f32).sum();
		let env = (t / 1.2).min(1.0) * (1.0 - ((t - 4.5) / 1.5).clamp(0.0, 1.0));
		lp += (s - lp) * 0.3;
		*o = lp * env * 0.17;
	}
	static_burst(&mut out, 2.0, 1.6, 5, 0.05);
	voice_fragment(&mut out, 3.0, 0.7, 4242, 0.16);
	out.iter().map(|s| s.clamp(-1.0, 1.0)).collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn rms(v: &[f32]) -> f32 {
		(v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt()
	}

	#[test]
	fn the_wail_sweeps_a_siren_range() {
		let (lo, hi) = (0..640)
			.map(|i| wail_freq(i as f32 * 0.01))
			.fold((f32::MAX, 0.0f32), |(l, h), f| (l.min(f), h.max(f)));
		assert!(lo > 380.0 && lo < 450.0 && hi > 760.0 && hi < 860.0, "{lo}..{hi}");
	}

	#[test]
	fn the_scream_is_loud_bounded_and_seven_seconds_long() {
		let s = scream_samples();
		assert_eq!(s.len(), secs(7.0));
		assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
		assert!(rms(&s) > 0.15, "too quiet: {}", rms(&s));
		// It swells in and dies away.
		let q = secs(1.0);
		assert!(rms(&s[q..2 * q]) > rms(&s[..q / 20]) && rms(&s[q..2 * q]) > rms(&s[s.len() - q / 20..]));
	}

	#[test]
	fn the_voice_fragments_add_energy_where_they_sit() {
		let mut plain = vec![0.0; secs(2.0)];
		voice_fragment(&mut plain, 0.5, 0.6, 7, 0.5);
		assert!(rms(&plain[secs(0.5)..secs(1.1)]) > 0.02);
		assert!(plain[..secs(0.45)].iter().all(|s| *s == 0.0));
		assert!(plain.iter().all(|s| s.is_finite()));
	}

	#[test]
	fn the_tell_is_much_quieter_than_the_scream() {
		let (t, s) = (tell_samples(), scream_samples());
		assert!(t.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
		assert!(rms(&t) < rms(&s) * 0.7, "tell {} scream {}", rms(&t), rms(&s));
		assert!(rms(&t) > 0.01);
	}

	#[test]
	fn it_is_synthesised_the_same_every_time() {
		assert_eq!(scream_samples()[10_000..10_050], scream_samples()[10_000..10_050]);
	}
}
