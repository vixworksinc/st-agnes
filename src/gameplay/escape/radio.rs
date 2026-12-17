//! The radio: a dial that drifts, a safe frequency hidden among decoys, and one thing
//! to tell them apart: the safe one pulses three times and repeats. Hold the dial on
//! it to lock the channel; linger on a decoy and it screams out of the speaker (a
//! Fail, and he hears). Coarse and fine tuning. Pure logic.

use super::Step;
use crate::textures::Rng;

/// How near a peak (dial units) counts as on it.
pub const TOL: f32 = 0.012;
/// Seconds on the safe channel to lock it.
pub const LOCK_SECS: f32 = 1.8;
/// Seconds on a decoy before it screams.
pub const DECOY_SECS: f32 = 0.9;
pub const COARSE: f32 = 0.30;
pub const FINE: f32 = 0.05;
/// Width of a peak's skirt (dial units).
pub const SKIRT: f32 = 0.035;

#[derive(Clone, Debug)]
pub struct Radio {
	pub dial:   f32,
	pub safe:   f32,
	/// (position, pulses per repeat): the decoys pulse 1, 2 or 4 times.
	pub decoys: Vec<(f32, u8)>,
	pub lock:   f32,
	pub bad:    f32,
	t:          f32,
	phase:      f32
}

impl Radio {
	pub fn new(seed: u64) -> Self {
		let mut rng = Rng::new(seed ^ 0x4AD1);
		let mut peaks: Vec<f32> = Vec::new();
		while peaks.len() < 4 {
			let p = rng.range(0.08, 0.92);
			if peaks.iter().all(|q| (q - p).abs() > 0.14) {
				peaks.push(p);
			}
		}
		let safe = peaks[0];
		let decoys = peaks[1..].iter().zip([1u8, 2, 4]).map(|(p, n)| (*p, n)).collect();
		let mut dial = rng.range(0.0, 1.0);
		if (dial - safe).abs() < 0.2 {
			dial = (safe + 0.5).rem_euclid(1.0);
		}
		Self {
			dial,
			safe,
			decoys,
			lock: 0.0,
			bad: 0.0,
			t: 0.0,
			phase: rng.range(0.0, 6.0)
		}
	}

	/// Signal strength at the dial, 0..1: the loudest of the peaks' skirts.
	pub fn strength(&self) -> f32 {
		let peak = |p: f32| (-((self.dial - p) / SKIRT).powi(2)).exp();
		self.decoys
			.iter()
			.map(|(p, _)| peak(*p))
			.fold(peak(self.safe), f32::max)
	}

	/// How many pulses the thing on the dial repeats, if it is on a peak at all.
	pub fn pulses(&self) -> Option<u8> {
		if (self.dial - self.safe).abs() < SKIRT {
			return Some(3);
		}
		self.decoys
			.iter()
			.find(|(p, _)| (self.dial - p).abs() < SKIRT)
			.map(|(_, n)| *n)
	}

	/// On the safe channel now.
	pub fn on_safe(&self) -> bool {
		(self.dial - self.safe).abs() <= TOL
	}

	/// `turn`: -1..1 on the dial; `fine`: the fine-tune key is held.
	pub fn tick(
		&mut self,
		dt: f32,
		turn: f32,
		fine: bool
	) -> Step {
		self.t += dt;
		// The tuner drifts under your hand.
		let drift = (self.t * 1.7 + self.phase).sin() * 0.012 + (self.t * 0.6 + self.phase * 2.0).sin() * 0.008;
		let speed = if fine { FINE } else { COARSE };
		self.dial = (self.dial + turn.clamp(-1.0, 1.0) * speed * dt + drift * dt).clamp(0.0, 1.0);
		if self.on_safe() {
			self.lock += dt / LOCK_SECS;
		} else {
			self.lock = (self.lock - dt * 1.5).max(0.0);
		}
		if self.decoys.iter().any(|(p, _)| (self.dial - p).abs() <= TOL) {
			self.bad += dt / DECOY_SECS;
			if self.bad >= 1.0 {
				self.bad = 0.0;
				self.lock = 0.0;
				return Step::Fail;
			}
		} else {
			self.bad = (self.bad - dt).max(0.0);
		}
		if self.lock >= 1.0 {
			return Step::Done;
		}
		Step::Idle
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A steady hand: fine-tune toward a frequency.
	fn seek(
		r: &mut Radio,
		to: f32,
		max_secs: f32
	) -> Step {
		for _ in 0..(max_secs / 0.01) as usize {
			let err = to - r.dial;
			let (turn, fine) = if err.abs() > 0.06 {
				(err.signum(), false)
			} else {
				((err * 40.0).clamp(-1.0, 1.0), true)
			};
			let s = r.tick(0.01, turn, fine);
			if s != Step::Idle {
				return s;
			}
		}
		Step::Idle
	}

	#[test]
	fn holding_the_safe_channel_locks_it() {
		for seed in 0..10 {
			let mut r = Radio::new(seed);
			r.decoys.clear();
			let s = r.safe;
			assert_eq!(seek(&mut r, s, 30.0), Step::Done, "seed {seed}");
		}
	}

	#[test]
	fn the_safe_channel_is_the_only_three_pulse_one() {
		for seed in 0..50 {
			let mut r = Radio::new(seed);
			r.dial = r.safe;
			assert_eq!(r.pulses(), Some(3));
			for (p, n) in r.decoys.clone() {
				r.dial = p;
				assert_ne!(r.pulses(), Some(3));
				assert_eq!(r.pulses(), Some(n));
			}
		}
	}

	#[test]
	fn peaks_are_apart_and_the_dial_starts_off_the_safe_one() {
		for seed in 0..100 {
			let r = Radio::new(seed);
			assert!(!r.on_safe());
			for (p, _) in &r.decoys {
				assert!((p - r.safe).abs() > 0.1);
			}
		}
	}

	#[test]
	fn parking_on_a_decoy_screams() {
		let mut r = Radio::new(5);
		let (p, _) = r.decoys[0];
		r.dial = p;
		let mut fails = 0;
		for _ in 0..300 {
			// Counter the drift so it stays there.
			let err = p - r.dial;
			if r.tick(0.01, 0.0, true) == Step::Fail {
				fails += 1;
			}
			r.dial += err * 0.5;
		}
		assert!(fails >= 1, "{fails}");
		assert_eq!(r.lock, 0.0);
	}

	#[test]
	fn passing_over_a_decoy_quickly_is_harmless() {
		let mut r = Radio::new(6);
		let (p, _) = r.decoys[0];
		r.dial = (p - 0.1).max(0.0);
		let mut fails = 0;
		for _ in 0..200 {
			if r.tick(0.01, 1.0, false) == Step::Fail {
				fails += 1;
			}
		}
		assert_eq!(fails, 0);
	}

	#[test]
	fn strength_peaks_at_the_stations() {
		let mut r = Radio::new(7);
		r.dial = r.safe;
		assert!(r.strength() > 0.99);
		r.dial = (r.safe + 0.07).min(1.0);
		assert!(r.strength() < 0.9);
	}

	#[test]
	fn drifting_alone_leaves_the_lock() {
		let mut r = Radio::new(8);
		r.decoys.clear();
		r.dial = r.safe;
		r.lock = 0.6;
		for _ in 0..600 {
			r.tick(0.01, 0.0, false);
		}
		assert!(r.lock < 1.0 || r.on_safe());
	}
}
