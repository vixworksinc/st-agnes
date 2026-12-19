//! One player for a whole song: the parts mixed together here, sample by sample, so they
//! can't start apart; the guitar part turned down while you're missing; and a count of
//! what has been played, which is what the notes go by (`Clock`).

use std::{
	sync::{
		atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
		Arc
	},
	time::{Duration, Instant}
};

use bevy::{
	audio::{Decodable, Source},
	prelude::*
};

#[derive(Default)]
pub struct Shared {
	/// Samples handed to the speakers (both ears counted), silence before it included.
	played:    AtomicU64,
	ended:     AtomicBool,
	pub muted: AtomicBool
}

#[derive(Asset, TypePath, Clone)]
pub struct Song {
	/// true: the guitar part.
	parts:      Vec<(AudioSource, bool)>,
	/// Seconds of silence first.
	wait:       f32,
	rate:       u32,
	ears:       u16,
	pub shared: Arc<Shared>
}

type Part = <AudioSource as Decodable>::Decoder;

impl Song {
	/// None if there's nothing in it. A part recorded differently from the first is left out.
	pub fn new(
		parts: Vec<(AudioSource, bool)>,
		wait: f32
	) -> Option<Song> {
		let shape = |s: &AudioSource| {
			let d = s.decoder();
			(d.sample_rate().get(), d.channels().get())
		};
		let first = shape(&parts.first()?.0);
		let parts = parts
			.into_iter()
			.filter(|(s, _)| {
				let same = shape(s) == first;
				if !same {
					warn!("guitar: a part doesn't match the others; left out");
				}
				same
			})
			.collect();
		Some(Song {
			parts,
			wait,
			rate: first.0,
			ears: first.1,
			shared: Arc::default()
		})
	}

	/// Seconds played, if it has begun and not ended.
	pub fn played(&self) -> Option<f32> {
		let n = self.shared.played.load(Relaxed);
		(n > 0 && !self.shared.ended.load(Relaxed)).then(|| (n as f64 / self.rate as f64 / self.ears as f64) as f32)
	}
}

pub struct Player {
	parts:  Vec<(Part, bool)>,
	wait:   u64,
	rate:   u32,
	ears:   u16,
	lead:   f32,
	shared: Arc<Shared>
}

impl Iterator for Player {
	type Item = f32;

	fn next(&mut self) -> Option<f32> {
		let out = if self.wait > 0 {
			self.wait -= 1;
			0.0
		} else {
			// (Over a few milliseconds, or it clicks.)
			let want = if self.shared.muted.load(Relaxed) { 0.0 } else { 1.0 };
			self.lead += (want - self.lead) * 0.004;
			let mut sum = None;
			for (p, lead) in &mut self.parts {
				if let Some(x) = p.next() {
					*sum.get_or_insert(0.0) += x * if *lead { self.lead } else { 1.0 };
				}
			}
			let Some(x) = sum else {
				self.shared.ended.store(true, Relaxed);
				return None;
			};
			x
		};
		self.shared.played.fetch_add(1, Relaxed);
		Some(out)
	}
}

impl Source for Player {
	fn current_span_len(&self) -> Option<usize> {
		None
	}
	fn channels(&self) -> std::num::NonZeroU16 {
		std::num::NonZeroU16::new(self.ears).unwrap_or(std::num::NonZeroU16::MIN)
	}
	fn sample_rate(&self) -> std::num::NonZeroU32 {
		std::num::NonZeroU32::new(self.rate).unwrap_or(std::num::NonZeroU32::MIN)
	}

	fn total_duration(&self) -> Option<Duration> {
		None
	}
}

impl Decodable for Song {
	type Decoder = Player;

	fn decoder(&self) -> Player {
		Player {
			parts:  self.parts.iter().map(|(s, l)| (s.decoder(), *l)).collect(),
			wait:   (self.wait as f64 * self.rate as f64).round() as u64 * self.ears as u64,
			rate:   self.rate,
			ears:   self.ears,
			lead:   1.0,
			shared: self.shared.clone()
		}
	}
}

/// What's been handed over is still this far from your ears (Windows' own buffer).
const BUFFER: f32 = 0.025;
/// No sound device: go on without it after this long.
const PATIENCE: f32 = 1.5;

/// The song's time: runs smoothly by the computer's clock, steered by what the speakers
/// have really been given (which goes up in jumps). A hitch at the start, or in the middle,
/// can't leave the notes behind the music.
pub struct Clock {
	t:      f32,
	waited: f32,
	last:   Instant
}

impl Clock {
	pub fn new() -> Self {
		Clock {
			t:      0.0,
			waited: 0.0,
			last:   Instant::now()
		}
	}

	pub fn tick(
		&mut self,
		played: Option<f32>
	) -> f32 {
		let dt = self.last.elapsed().as_secs_f32();
		self.last = Instant::now();
		self.step(dt, played)
	}

	fn step(
		&mut self,
		dt: f32,
		played: Option<f32>
	) -> f32 {
		if self.t == 0.0 && played.is_none() && self.waited < PATIENCE {
			self.waited += dt;
			return 0.0;
		}
		self.t += dt;
		if let Some(p) = played {
			let off = p - BUFFER - self.t;
			// Far out: there at once. Near: eased, so the notes don't shake.
			self.t += if off.abs() > 0.12 { off } else { off * (1.0 - (-dt * 4.0).exp()) };
			self.t = self.t.max(1e-4);
		}
		self.t
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_clock_waits_for_the_sound_then_keeps_to_it() {
		let mut c = Clock::new();
		let dt = 1.0 / 60.0;
		// The sound is half a second getting going.
		for _ in 0..30 {
			assert_eq!(c.step(dt, None), 0.0);
		}
		let (mut real, mut last) = (0.0f32, 0.0);
		for i in 0..3000 {
			// One long stall in the middle.
			let d = if i == 1500 { 0.4 } else { dt };
			real += d;
			// Handed over 10 ms at a time, a buffer ahead.
			let given = ((real + BUFFER) / 0.01).floor() * 0.01;
			let t = c.step(d, Some(given));
			assert!(t >= last, "never backwards");
			last = t;
			if i > 60 {
				assert!((t - real).abs() < 0.012, "{i}: {t} for {real}");
			}
		}
		// Over: it runs on by itself.
		let end = c.step(dt, None);
		assert!((end - last - dt).abs() < 1e-3);
	}

	#[test]
	fn with_no_speakers_it_goes_on_anyway() {
		let mut c = Clock::new();
		for _ in 0..240 {
			c.step(1.0 / 60.0, None);
		}
		assert!(c.t > 2.0);
	}
}
