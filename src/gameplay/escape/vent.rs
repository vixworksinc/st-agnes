//! The vent cover: four screws, and each one backs out only to a ratchet in rhythm,
//! left, right, left, to a metronome that quickens with every screw. Press off the
//! beat, or let a beat go by, and the cover rattles (noise) and you start the screw
//! again. Pure logic.

use super::Step;

pub const SCREWS: usize = 4;
/// Ratchet presses a screw needs.
pub const PRESSES: u32 = 3;
/// Seconds between beats, per screw (hard, and getting harder).
pub const PERIODS: [f32; SCREWS] = [0.70, 0.60, 0.52, 0.45];
/// How far off a beat (s) a press may land.
pub const WINDOW: f32 = 0.14;

#[derive(Clone, Debug)]
pub struct Vent {
	pub screw:  usize,
	pub streak: u32,
	/// Seconds into the current screw's metronome.
	pub t:      f32,
	/// Which side the next press has to be (0 = left, 1 = right).
	pub side:   usize,
	/// Index of the last beat that was answered.
	answered:   i64,
	/// The player has landed at least one press on this screw (so missed beats count).
	armed:      bool
}

impl Vent {
	pub fn new() -> Self {
		Self {
			screw:    0,
			streak:   0,
			t:        0.0,
			side:     0,
			answered: -1,
			armed:    false
		}
	}

	pub fn period(&self) -> f32 {
		PERIODS[self.screw.min(SCREWS - 1)]
	}

	/// 0..1 through the current beat (1 = on the next beat).
	pub fn phase(&self) -> f32 {
		(self.t / self.period()).fract()
	}

	/// How close, in seconds, the nearest beat is, and which beat it is.
	fn nearest(&self) -> (f32, i64) {
		let b = (self.t / self.period()).round();
		((self.t - b * self.period()).abs(), b as i64)
	}

	fn reset_screw(&mut self) {
		self.streak = 0;
		self.armed = false;
		self.side = 0;
	}

	pub fn tick(
		&mut self,
		dt: f32
	) -> Step {
		self.t += dt;
		if !self.armed {
			return Step::Idle;
		}
		// A beat went by (its window is over) and nobody pressed.
		let beat = (self.t / self.period()).floor() as i64;
		let late = self.t - beat as f32 * self.period();
		if beat > self.answered && beat > 0 && late > WINDOW {
			self.answered = beat;
			self.reset_screw();
			return Step::Fail;
		}
		Step::Idle
	}

	/// The side a perfect player would press right now, if a beat is due (used by the test bot).
	pub fn autoplay(&self) -> Option<usize> {
		let (off, beat) = self.nearest();
		(off < 0.03 && beat > self.answered && beat > 0).then_some(self.side)
	}

	/// A press of the left (0) or right (1) key.
	pub fn press(
		&mut self,
		side: usize
	) -> Step {
		let (off, beat) = self.nearest();
		if off > WINDOW || beat <= self.answered || side != self.side {
			self.reset_screw();
			return Step::Fail;
		}
		self.answered = beat;
		self.armed = true;
		self.streak += 1;
		self.side = 1 - self.side;
		if self.streak >= PRESSES {
			self.screw += 1;
			self.t = 0.0;
			self.answered = -1;
			self.reset_screw();
			if self.screw >= SCREWS {
				return Step::Done;
			}
		}
		Step::Ok
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Step time to just past the next unanswered beat's centre and press there.
	fn play(
		v: &mut Vent,
		side: usize
	) -> Step {
		let p = v.period();
		let next = ((v.t / p).round() as i64
			+ if v.t / p % 1.0 > 0.5 || v.answered >= (v.t / p).round() as i64 {
				1
			} else {
				0
			})
		.max(1);
		let target = next as f32 * p;
		while v.t < target {
			let s = v.tick(0.005);
			if s == Step::Fail {
				return s;
			}
		}
		v.press(side)
	}

	#[test]
	fn pressing_on_every_beat_in_turn_wins() {
		let mut v = Vent::new();
		let mut last = Step::Idle;
		for _ in 0..SCREWS * PRESSES as usize {
			let side = v.side;
			last = play(&mut v, side);
			assert_ne!(last, Step::Fail);
		}
		assert_eq!(last, Step::Done);
	}

	#[test]
	fn the_wrong_side_resets_the_screw() {
		let mut v = Vent::new();
		assert_eq!(play(&mut v, 0), Step::Ok);
		let wrong = 0; // side should now be 1
		assert_eq!(play(&mut v, wrong), Step::Fail);
		assert_eq!(v.streak, 0);
	}

	#[test]
	fn an_off_beat_press_fails() {
		let mut v = Vent::new();
		v.t = v.period() * 0.5;
		assert_eq!(v.press(0), Step::Fail);
	}

	#[test]
	fn letting_a_beat_go_by_once_started_fails() {
		let mut v = Vent::new();
		assert_eq!(play(&mut v, 0), Step::Ok);
		let mut failed = false;
		for _ in 0..400 {
			failed |= v.tick(0.005) == Step::Fail;
		}
		assert!(failed);
		assert_eq!(v.streak, 0);
	}

	#[test]
	fn waiting_before_starting_costs_nothing() {
		let mut v = Vent::new();
		for _ in 0..2000 {
			assert_eq!(v.tick(0.005), Step::Idle);
		}
	}

	#[test]
	fn each_screw_is_faster_than_the_last() {
		assert!(PERIODS.windows(2).all(|w| w[1] < w[0]));
		assert!(PERIODS[SCREWS - 1] > WINDOW * 2.0, "still playable");
	}

	#[test]
	fn double_pressing_one_beat_fails() {
		let mut v = Vent::new();
		assert_eq!(play(&mut v, 0), Step::Ok);
		assert_eq!(v.press(1), Step::Fail);
	}
}
