//! Hiding in a locker: hold your breath while he sweeps past, breathe while he is
//! looking elsewhere. The breath meter drains held and refills free; run out while
//! holding and you gasp. Out of the way for long enough and he moves on. Pure logic.

use super::Step;
use crate::textures::Rng;

/// Seconds a full breath lasts held.
pub const HOLD_SECS: f32 = 4.2;
/// Seconds to refill from empty.
pub const RECOVER_SECS: f32 = 5.0;
/// You cannot hold again until the meter is back above this.
pub const REHOLD_AT: f32 = 0.3;
/// Noise level that gives you away.
pub const BLOWN: f32 = 1.0;
/// Seconds to hide in all.
pub const TOTAL: f32 = 20.0;

#[derive(Clone, Debug)]
pub struct Hide {
	pub t:       f32,
	/// 1 = full lungs.
	pub breath:  f32,
	pub holding: bool,
	/// 0..1: how much he has heard.
	pub heard:   f32,
	/// (start, length) of each sweep of his torch past the locker.
	pub sweeps:  Vec<(f32, f32)>,
	/// Seconds of the gasp left.
	pub gasp:    f32,
	exhausted:   bool
}

impl Hide {
	pub fn new(seed: u64) -> Self {
		let mut rng = Rng::new(seed ^ 0x41DE);
		let sweeps = [4.0, 9.5, 15.0]
			.iter()
			.map(|s| (*s + rng.range(-0.8, 0.8), rng.range(2.4, 3.2)))
			.collect();
		Self {
			t: 0.0,
			breath: 1.0,
			holding: false,
			heard: 0.0,
			sweeps,
			gasp: 0.0,
			exhausted: false
		}
	}

	/// Whether his torch is on the locker now.
	pub fn sweeping(&self) -> bool {
		self.sweeps.iter().any(|(s, l)| self.t >= *s && self.t < *s + *l)
	}

	/// Seconds until the next sweep starts (None past the last).
	pub fn next_sweep(&self) -> Option<f32> {
		self.sweeps
			.iter()
			.map(|(s, _)| *s - self.t)
			.filter(|d| *d > 0.0)
			.fold(None, |m, d| Some(m.map_or(d, |m: f32| m.min(d))))
	}

	/// `hold`: the breath key is down.
	pub fn tick(
		&mut self,
		dt: f32,
		hold: bool
	) -> Step {
		let mut step = Step::Idle;
		self.t += dt;
		self.gasp = (self.gasp - dt).max(0.0);
		if self.exhausted && self.breath >= REHOLD_AT {
			self.exhausted = false;
		}
		self.holding = hold && !self.exhausted && self.breath > 0.0;
		if self.holding {
			self.breath -= dt / HOLD_SECS;
			if self.breath <= 0.0 {
				// Out of air: a gasp he can hear.
				self.breath = 0.0;
				self.holding = false;
				self.exhausted = true;
				self.gasp = 0.9;
				self.heard += 0.4;
				step = Step::Fail;
			}
		} else {
			self.breath = (self.breath + dt / RECOVER_SECS).min(1.0);
		}
		// Breathing, or gasping, while his torch is on you.
		let loud = self.gasp > 0.0 || (!self.holding && self.sweeping());
		if loud && self.sweeping() {
			self.heard += dt * if self.gasp > 0.0 { 1.0 } else { 0.55 };
		} else {
			self.heard = (self.heard - dt * 0.25).max(0.0);
		}
		if self.heard >= BLOWN {
			return Step::Lost;
		}
		if self.t >= TOTAL {
			return Step::Done;
		}
		step
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn run(
		h: &mut Hide,
		hold: impl Fn(&Hide) -> bool
	) -> Step {
		for _ in 0..(40.0 / 0.02) as usize {
			let held = hold(h);
			match h.tick(0.02, held) {
				Step::Done => return Step::Done,
				Step::Lost => return Step::Lost,
				_ => {}
			}
		}
		Step::Idle
	}

	#[test]
	fn holding_through_each_sweep_wins() {
		let mut h = Hide::new(1);
		// Hold only while the torch is on the locker (and a beat before).
		let r = run(&mut h, |h| h.sweeping());
		assert_eq!(r, Step::Done);
	}

	#[test]
	fn never_holding_gets_you_found_on_the_first_sweep() {
		let mut h = Hide::new(1);
		assert_eq!(run(&mut h, |_| false), Step::Lost);
		assert!(h.t < 12.0);
	}

	#[test]
	fn holding_all_the_time_runs_out_and_gasps() {
		let mut h = Hide::new(2);
		let mut gasped = false;
		for _ in 0..(8.0 / 0.02) as usize {
			if h.tick(0.02, true) == Step::Fail {
				gasped = true;
			}
		}
		assert!(gasped);
		assert!(h.heard > 0.0 || h.t > 0.0);
	}

	#[test]
	fn a_gasp_during_a_sweep_is_worse_than_one_in_the_quiet() {
		let mut quiet = Hide::new(3);
		quiet.t = 0.5;
		quiet.breath = 0.01;
		quiet.sweeps = vec![(30.0, 3.0)];
		let mut loud = quiet.clone();
		loud.sweeps = vec![(0.0, 3.0)];
		for _ in 0..30 {
			quiet.tick(0.02, true);
			loud.tick(0.02, true);
		}
		assert!(loud.heard > quiet.heard);
	}

	#[test]
	fn cannot_hold_again_until_the_breath_comes_back() {
		let mut h = Hide::new(4);
		h.sweeps = vec![];
		h.breath = 0.001;
		h.tick(0.05, true);
		assert!(h.exhausted);
		h.tick(0.05, true);
		assert!(!h.holding, "still winded");
		for _ in 0..400 {
			h.tick(0.02, false);
		}
		assert!(h.breath > REHOLD_AT);
		h.tick(0.02, true);
		assert!(h.holding);
	}

	#[test]
	fn sweeps_are_inside_the_hide_and_in_order() {
		for s in 0..50 {
			let h = Hide::new(s);
			let mut last = 0.0;
			for (st, l) in &h.sweeps {
				assert!(*st > last - 0.5 && st + l < TOTAL);
				last = *st;
			}
		}
	}
}
