//! The songs, played from the chart: distorted guitar (two detuned saws through a
//! waveshaper and a low-pass), bass, and drums (kick, snare, hat), rendered into
//! sample buffers like the rest of the game's audio. The guitar is its own track so
//! a missed note can drop it out. A note at chart step `n` starts at exactly sample
//! `(LEAD + n * step) * RATE`, which is the same time the highway draws it.

use std::f32::consts::TAU;

use super::chart::{SongDef, STEPS};

pub const RATE: u32 = 44_100;

pub struct Rendered {
	pub guitar: Vec<f32>,
	pub band:   Vec<f32>
}

/// Sample index of an audio-clock time.
pub fn sample_at(t: f32) -> usize {
	(t * RATE as f32).round() as usize
}

fn mtof(m: f32) -> f32 {
	440.0 * ((m - 69.0) / 12.0).exp2()
}

struct Noise(u32);
impl Noise {
	fn next(&mut self) -> f32 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 17;
		self.0 ^= self.0 << 5;
		(self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
	}
}

fn lp_coef(fc: f32) -> f32 {
	1.0 - (-TAU * fc / RATE as f32).exp()
}

/// One distorted plucked note: saw + detuned saw, hard-clipped by tanh, darkened.
fn guitar_note(
	out: &mut [f32],
	at: usize,
	freq: f32,
	len: f32,
	amp: f32
) {
	let n = (len * RATE as f32) as usize;
	let (mut p1, mut p2) = (0.0f32, 0.31f32);
	let (f1, f2) = (freq / RATE as f32, freq * 1.006 / RATE as f32);
	let a = lp_coef(2600.0);
	let mut y = 0.0;
	for i in 0..n {
		let Some(o) = out.get_mut(at + i) else { break };
		let t = i as f32 / RATE as f32;
		p1 = (p1 + f1).fract();
		p2 = (p2 + f2).fract();
		let saw = (p1 * 2.0 - 1.0) + (p2 * 2.0 - 1.0);
		let pick = 1.0 + 2.0 * (-t * 60.0).exp();
		let shaped = (saw * 1.6 * pick).tanh();
		y += a * (shaped - y);
		let env = (i as f32 / 90.0).min(1.0) * (-t * 4.0).exp() * ((n - i) as f32 / 900.0).min(1.0);
		*o += y * env * amp;
	}
}

fn bass_note(
	out: &mut [f32],
	at: usize,
	freq: f32,
	len: f32,
	amp: f32
) {
	let n = (len * RATE as f32) as usize;
	let (mut p, mut q) = (0.0f32, 0.0f32);
	let a = lp_coef(420.0);
	let mut y = 0.0;
	for i in 0..n {
		let Some(o) = out.get_mut(at + i) else { break };
		let t = i as f32 / RATE as f32;
		p = (p + freq / RATE as f32).fract();
		q = (q + freq * 0.5 / RATE as f32).fract();
		let x = (p * 2.0 - 1.0) * 0.6 + (q * TAU).sin() * 0.7;
		y += a * (x - y);
		let env = (i as f32 / 120.0).min(1.0) * (-t * 7.0).exp() * ((n - i) as f32 / 600.0).min(1.0);
		*o += y * env * amp;
	}
}

fn kick(
	out: &mut [f32],
	at: usize,
	amp: f32
) {
	let n = (0.28 * RATE as f32) as usize;
	let mut ph = 0.0f32;
	for i in 0..n {
		let Some(o) = out.get_mut(at + i) else { break };
		let t = i as f32 / RATE as f32;
		ph += TAU * (46.0 + 130.0 * (-t * 32.0).exp()) / RATE as f32;
		*o += ph.sin() * (-t * 11.0).exp() * amp;
	}
}

fn snare(
	out: &mut [f32],
	at: usize,
	noise: &mut Noise,
	amp: f32
) {
	let n = (0.22 * RATE as f32) as usize;
	let mut lo = 0.0;
	for i in 0..n {
		let Some(o) = out.get_mut(at + i) else { break };
		let t = i as f32 / RATE as f32;
		let w = noise.next();
		lo += lp_coef(1500.0) * (w - lo);
		let body = (TAU * 190.0 * t).sin() * (-t * 30.0).exp();
		*o += ((w - lo) * (-t * 17.0).exp() * 0.9 + body * 0.6) * amp;
	}
}

fn hat(
	out: &mut [f32],
	at: usize,
	noise: &mut Noise,
	amp: f32
) {
	let n = (0.07 * RATE as f32) as usize;
	let mut lo = 0.0;
	for i in 0..n {
		let Some(o) = out.get_mut(at + i) else { break };
		let t = i as f32 / RATE as f32;
		let w = noise.next();
		lo += lp_coef(6000.0) * (w - lo);
		*o += (w - lo) * (-t * 70.0).exp() * amp;
	}
}

/// Renders both tracks for the whole song.
pub fn render(def: &SongDef) -> Rendered {
	let total = sample_at(def.length());
	let (mut guitar, mut band) = (vec![0.0f32; total], vec![0.0f32; total]);
	let mut noise = Noise(0x9E37_79B9);
	let step = def.step_secs();
	for (b, bar) in def.bars.iter().enumerate() {
		let cells = SongDef::cells(bar);
		let drums = bar.drums.as_bytes();
		for s in 0..STEPS {
			let n = b * STEPS + s;
			let at = sample_at(def.step_time(n));
			let root = (def.root_midi + bar.root) as f32;
			// Guitar: every lane in the cell, ringing for about three steps.
			if cells[s] != 0 {
				for lane in 0..5 {
					if cells[s] & (1 << lane) != 0 {
						let f = mtof(root + def.lanes[lane] as f32);
						guitar_note(&mut guitar, at, f, step * 3.2, 0.32);
					}
				}
			}
			// Bass: the bar's root, an octave and a half down.
			if s % def.bass_every == 0 && bar.notes.contains(|c: char| c.is_ascii_digit()) {
				bass_note(
					&mut band,
					at,
					mtof(root - 12.0),
					step * def.bass_every as f32 * 0.9,
					0.5
				);
			}
			match drums[s] {
				b'k' | b'x' => kick(&mut band, at, 0.7),
				_ => {}
			}
			match drums[s] {
				b's' | b'y' => snare(&mut band, at, &mut noise, 0.55),
				_ => {}
			}
			if matches!(drums[s], b'h' | b'x' | b'y') {
				hat(&mut band, at, &mut noise, 0.22);
			}
		}
	}
	// Soft-limit so loud passages do not clip.
	for v in guitar.iter_mut().chain(band.iter_mut()) {
		*v = (*v * 0.9).tanh();
	}
	Rendered { guitar, band }
}

/// Mono 16-bit WAV bytes.
pub fn wav(samples: &[f32]) -> Vec<u8> {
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
	b
}

/// The crowd going wild: a wash of band-passed noise with clapping on top.
pub fn cheer() -> Vec<f32> {
	let n = (1.8 * RATE as f32) as usize;
	let mut noise = Noise(0xC0FF_EE11);
	let (mut lo, mut hi) = (0.0, 0.0);
	let mut out = vec![0.0; n];
	for (i, o) in out.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let w = noise.next();
		lo += lp_coef(3200.0) * (w - lo);
		hi += lp_coef(700.0) * (lo - hi);
		let swell = (t / 0.25).min(1.0) * (1.0 - t / 1.8).max(0.0);
		let roar = (lo - hi) * (0.7 + 0.3 * (t * 23.0).sin());
		// Claps: short bursts about nine times a second.
		let clap = if (t * 9.0).fract() < 0.05 { w * 0.6 } else { 0.0 };
		*o = (roar * 1.4 + clap) * swell * 0.5;
	}
	out
}

/// The crowd booing you off: a low, sliding drone of many voices.
pub fn boo() -> Vec<f32> {
	let n = (2.0 * RATE as f32) as usize;
	let mut noise = Noise(0xB00B_5EED);
	let mut ph = [0.0f32; 6];
	let mut lp = 0.0;
	let mut out = vec![0.0; n];
	for (i, o) in out.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let mut x = 0.0;
		for (v, p) in ph.iter_mut().enumerate() {
			let base = 150.0 + v as f32 * 9.0 - 55.0 * (t / 2.0);
			*p += TAU * (base + 3.0 * (t * 5.0 + v as f32).sin()) / RATE as f32;
			x += (p.sin() + 0.5 * (2.0 * *p).sin()) * 0.2;
		}
		x += noise.next() * 0.08;
		lp += lp_coef(900.0) * (x - lp);
		*o = lp * (t / 0.2).min(1.0) * (1.0 - t / 2.0).max(0.0) * 1.2;
	}
	out
}

#[cfg(test)]
mod tests {
	use super::{
		super::chart::{HAUNTED, SONGS},
		*
	};

	fn rms(s: &[f32]) -> f32 {
		(s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt()
	}

	#[test]
	fn every_song_renders_to_its_length_and_is_audible() {
		for s in SONGS {
			let r = render(s);
			assert_eq!(r.guitar.len(), sample_at(s.length()));
			assert_eq!(r.band.len(), r.guitar.len());
			assert!(rms(&r.guitar) > 0.01 && rms(&r.band) > 0.01, "{}", s.title);
			assert!(r.guitar.iter().chain(&r.band).all(|v| v.is_finite() && v.abs() <= 1.0));
		}
	}

	/// The sync check: the guitar is silent until the exact sample of the first
	/// note, and speaks right there (the same time the highway uses).
	#[test]
	fn the_first_note_starts_on_its_exact_sample() {
		let r = render(&HAUNTED);
		let at = sample_at(HAUNTED.notes()[0].t);
		assert!(r.guitar[..at].iter().all(|v| *v == 0.0), "sound before the first note");
		assert!(rms(&r.guitar[at..at + 441]) > 0.02, "silent at the first note");
	}

	/// Every chart note has guitar energy within a few samples of its time.
	#[test]
	fn every_note_is_audible_on_its_sample() {
		for s in SONGS {
			let r = render(s);
			for n in s.notes() {
				let at = sample_at(n.t);
				let e = rms(&r.guitar[at..(at + 220).min(r.guitar.len())]);
				assert!(e > 0.003, "{}: no sound at {:.3}s", s.title, n.t);
			}
		}
	}

	#[test]
	fn drum_hits_land_on_the_grid() {
		let r = render(&HAUNTED);
		// Bar 0 beat 1 is a kick at LEAD.
		let at = sample_at(HAUNTED.step_time(0));
		assert!(rms(&r.band[at..at + 441]) > 0.05);
		assert!(r.band[..at].iter().all(|v| *v == 0.0));
	}

	#[test]
	fn crowd_sounds_exist() {
		assert!(rms(&cheer()) > 0.01);
		assert!(rms(&boo()) > 0.01);
	}

	#[test]
	fn wav_header_is_valid() {
		let w = wav(&[0.0, 0.5, -0.5]);
		assert_eq!(&w[..4], b"RIFF");
		assert_eq!(w.len(), 44 + 6);
	}
}
