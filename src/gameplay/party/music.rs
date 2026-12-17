//! The party's music, synthesised: four-on-the-floor kick, offbeat hats, claps on 2 and 4,
//! a pumping offbeat bassline and a sixteenth-note arpeggio over four chords (Am F C G),
//! eight bars looping. Plus the little one-shots (Siren Head's wail, the heartbeat, the
//! munch). Pure: it returns samples, `audio.rs` plays them. No asset files.

use std::f32::consts::TAU;

pub const RATE: u32 = 44_100;

/// Frequency of a MIDI note.
pub fn midi_hz(n: i32) -> f32 {
	440.0 * 2f32.powf((n as f32 - 69.0) / 12.0)
}

/// Root of each bar's chord (MIDI, bass octave): Am, F, C, G.
pub const ROOTS: [i32; 4] = [33, 29, 36, 31];
/// Chord tones above the root, per bar (semitones): minor, major, major, major.
pub const CHORDS: [[i32; 3]; 4] = [[0, 3, 7], [0, 4, 7], [0, 4, 7], [0, 4, 7]];
/// Steps (sixteenths) per bar.
pub const STEPS: usize = 16;

/// Kick on every beat.
pub fn kick_at(step: usize) -> bool {
	step % 4 == 0
}

/// Clap on beats 2 and 4.
pub fn clap_at(step: usize) -> bool {
	step % 8 == 4
}

/// Open hat on the offbeat eighths.
pub fn hat_open_at(step: usize) -> bool {
	step % 4 == 2
}

/// Bass on the offbeat eighths (between the kicks, so the kick leaves room).
pub fn bass_at(step: usize) -> bool {
	step % 4 == 2
}

/// The arpeggio note (MIDI) at a step of a bar: chord tones climbing and falling over two octaves.
pub fn arp_note(
	bar: usize,
	step: usize
) -> i32 {
	let chord = CHORDS[bar % 4];
	let root = ROOTS[bar % 4] + 24;
	const SHAPE: [usize; 8] = [0, 1, 2, 3, 4, 3, 2, 1];
	let k = SHAPE[step % 8];
	root + chord[k % 3] + 12 * (k / 3) as i32
}

/// Seconds in a bar.
pub fn bar_secs(bpm: f32) -> f32 {
	4.0 * 60.0 / bpm
}

/// Samples in `bars` bars.
pub fn bar_samples(
	bpm: f32,
	bars: usize
) -> usize {
	(bar_secs(bpm) * bars as f32 * RATE as f32).round() as usize
}

struct Noise(u32);
impl Noise {
	fn next(&mut self) -> f32 {
		self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
		(self.0 >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
	}
}

fn add(
	out: &mut [f32],
	start: usize,
	mut f: impl FnMut(f32) -> f32,
	len: f32
) {
	let n = (len * RATE as f32) as usize;
	for i in 0..n {
		if let Some(o) = out.get_mut(start + i) {
			*o += f(i as f32 / RATE as f32);
		}
	}
}

/// The loop: `bars` bars at `bpm`, mono, roughly -1..1.
pub fn render(
	bpm: f32,
	bars: usize
) -> Vec<f32> {
	let total = bar_samples(bpm, bars);
	let mut out = vec![0.0f32; total];
	let step_len = 60.0 / bpm / 4.0;
	for bar in 0..bars {
		for step in 0..STEPS {
			let start = ((bar * STEPS + step) as f32 * step_len * RATE as f32) as usize;
			if clap_at(step) {
				for burst in 0..3 {
					let off = start + (burst as f32 * 0.011 * RATE as f32) as usize;
					let seed = (bar * 31 + step * 7 + burst) as u32;
					let mut nz = Noise(seed.wrapping_add(11));
					add(&mut out, off, |t| nz.next() * (-t * 38.0).exp() * 0.32, 0.12);
				}
			}
			if hat_open_at(step) || step % 2 == 1 {
				let open = hat_open_at(step);
				let mut nz = Noise((bar * 17 + step) as u32 + 99);
				let (decay, amp) = if open { (22.0, 0.26) } else { (90.0, 0.12) };
				let mut last = 0.0f32;
				add(
					&mut out,
					start,
					|t| {
						let x = nz.next();
						let h = x - last; // crude high-pass
						last = x;
						h * (-t * decay).exp() * amp
					},
					if open { 0.18 } else { 0.05 }
				);
			}
			if bass_at(step) {
				let f = midi_hz(ROOTS[bar % 4] + if (bar * STEPS + step) % 16 >= 10 { 12 } else { 0 });
				add(
					&mut out,
					start,
					|t| {
						// Saw, rounded off, with a little pluck.
						let ph = (f * t).fract();
						let saw = ph * 2.0 - 1.0;
						let sub = (TAU * f * t).sin();
						(saw * 0.35 + sub * 0.65) * (1.0 - (-t * 220.0).exp()) * (-t * 7.5).exp() * 0.55
					},
					step_len * 2.0
				);
			}
			let n = arp_note(bar, step);
			let f = midi_hz(n);
			add(
				&mut out,
				start,
				|t| {
					let sq = if (TAU * f * t).sin() > 0.0 { 1.0 } else { -1.0 };
					let s = sq * 0.4 + (TAU * f * 2.0 * t).sin() * 0.2;
					s * (1.0 - (-t * 400.0).exp()) * (-t * 11.0).exp() * 0.13
				},
				step_len * 1.6
			);
		}
	}
	// Sidechain: everything but the kick ducks briefly on each beat, so it pumps.
	let beat = (60.0 / bpm * RATE as f32) as usize;
	let mut kick_only = vec![0.0f32; total];
	for bar in 0..bars {
		for step in (0..STEPS).filter(|s| kick_at(*s)) {
			add(
				&mut kick_only,
				((bar * STEPS + step) as f32 * step_len * RATE as f32) as usize,
				|t| {
					let f = 45.0 + 110.0 * (-t * 28.0).exp();
					(TAU * f * t).sin() * (-t * 7.0).exp() * 1.1
				},
				0.4
			);
		}
	}
	for (i, o) in out.iter_mut().enumerate() {
		let into = (i % beat.max(1)) as f32 / RATE as f32;
		let duck = 1.0 - 0.45 * (-into * 11.0).exp();
		*o = *o * duck + kick_only[i];
	}
	// Soft clip so it can't spike.
	for o in &mut out {
		*o = (*o * 1.1).tanh();
	}
	out
}

/// Siren Head's wail, rising then falling, with a wobble (about 2 s).
pub fn wail() -> Vec<f32> {
	let len = (2.2 * RATE as f32) as usize;
	let mut phase = 0.0f32;
	(0..len)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let u = t / 2.2;
			let f = 190.0 + 260.0 * (u * std::f32::consts::PI).sin() + 9.0 * (TAU * 6.0 * t).sin();
			phase += TAU * f / RATE as f32;
			let env = (u * 8.0).min(1.0) * (1.0 - u).powf(0.6);
			(phase.sin() * 0.6 + (phase * 2.0).sin() * 0.25 + (phase * 3.0).sin() * 0.12) * env
		})
		.collect()
}

/// One lub-dub heartbeat, a second long (it loops at 60 beats a minute).
pub fn heartbeat() -> Vec<f32> {
	let len = RATE as usize;
	(0..len)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let thump = |t0: f32, f: f32, amp: f32| {
				let u = t - t0;
				if u < 0.0 {
					0.0
				} else {
					(TAU * f * u).sin() * (-u * 22.0).exp() * amp
				}
			};
			thump(0.0, 52.0, 1.0) + thump(0.28, 44.0, 0.7)
		})
		.collect()
}

/// A cartoon chomp: three crunches and a squelch, about 0.7 s.
pub fn munch() -> Vec<f32> {
	let len = (0.7 * RATE as f32) as usize;
	let mut nz = Noise(5);
	(0..len)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let crunch = |t0: f32| {
				let u = t - t0;
				if u < 0.0 {
					0.0
				} else {
					(-u * 45.0).exp()
				}
			};
			let c = crunch(0.0) + crunch(0.17) * 0.8 + crunch(0.33) * 0.7;
			let squelch = if t > 0.45 {
				(TAU * (300.0 - 400.0 * (t - 0.45)) * t).sin() * (-(t - 0.45) * 9.0).exp() * 0.3
			} else {
				0.0
			};
			nz.next() * c * 0.7 + squelch
		})
		.collect()
}

/// Sparkle chime for a line taken: rising bells, 0.6 s.
pub fn sparkle() -> Vec<f32> {
	let len = (0.6 * RATE as f32) as usize;
	(0..len)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let mut s = 0.0;
			for (k, f) in [880.0, 1108.7, 1318.5, 1760.0].iter().enumerate() {
				let u = t - k as f32 * 0.07;
				if u > 0.0 {
					s += (TAU * f * u).sin() * (-u * 9.0).exp() * 0.3;
				}
			}
			s
		})
		.collect()
}

/// 16-bit mono WAV bytes, normalised to a 0.9 peak.
pub fn to_wav(samples: &[f32]) -> Vec<u8> {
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
	b
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a4_is_440_and_octaves_double() {
		assert!((midi_hz(69) - 440.0).abs() < 1e-3);
		assert!((midi_hz(81) / midi_hz(69) - 2.0).abs() < 1e-4);
	}

	#[test]
	fn the_kick_is_four_on_the_floor() {
		assert_eq!((0..STEPS).filter(|s| kick_at(*s)).count(), 4);
		assert!((0..STEPS).filter(|s| kick_at(*s)).all(|s| s % 4 == 0));
		// Bass and open hats never land on a kick.
		assert!((0..STEPS).all(|s| !(kick_at(s) && (bass_at(s) || hat_open_at(s)))));
		assert_eq!((0..STEPS).filter(|s| clap_at(*s)).collect::<Vec<_>>(), vec![4, 12]);
	}

	#[test]
	fn the_arpeggio_stays_in_the_chord() {
		for bar in 0..4 {
			for step in 0..STEPS {
				let n = arp_note(bar, step);
				let pc = (n - ROOTS[bar] - 24).rem_euclid(12);
				assert!(CHORDS[bar].contains(&pc), "bar {bar} step {step} pc {pc}");
				assert!((50..100).contains(&n));
			}
		}
	}

	#[test]
	fn the_loop_is_the_right_length_and_does_not_clip() {
		let bars = 2;
		let s = render(124.0, bars);
		assert_eq!(s.len(), bar_samples(124.0, bars));
		assert!((bar_secs(120.0) - 2.0).abs() < 1e-5);
		assert!(s.iter().all(|x| x.abs() <= 1.0 && x.is_finite()));
		assert!(s.iter().fold(0.0f32, |m, x| m.max(x.abs())) > 0.3, "not silent");
	}

	#[test]
	fn one_shots_are_finite_and_nonempty() {
		for s in [wail(), heartbeat(), munch(), sparkle()] {
			assert!(s.len() > 1000 && s.iter().all(|x| x.is_finite()));
		}
		let w = to_wav(&heartbeat());
		assert_eq!(&w[..4], b"RIFF");
		assert_eq!(w.len(), 44 + heartbeat().len() * 2);
	}
}
