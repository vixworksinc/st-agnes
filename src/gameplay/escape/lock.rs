//! The padlock: four wheels, a code scrawled on a note somewhere near, and wheels
//! that jam for a few seconds after every second wrong try. Pure logic.

use super::Step;
use crate::textures::Rng;

pub const WHEELS: usize = 4;
/// Wrong tries between jams.
pub const JAM_EVERY: u32 = 2;
/// How long the wheels stay stuck (s).
pub const JAM_SECS: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct Lock {
	pub code:  [u8; WHEELS],
	pub dial:  [u8; WHEELS],
	pub sel:   usize,
	pub jam:   f32,
	pub wrong: u32
}

impl Lock {
	pub fn new(seed: u64) -> Self {
		let mut rng = Rng::new(seed ^ 0x10C4);
		let mut code = [0u8; WHEELS];
		let mut dial = [0u8; WHEELS];
		for i in 0..WHEELS {
			code[i] = rng.below(10) as u8;
			dial[i] = rng.below(10) as u8;
		}
		if dial == code {
			dial[0] = (dial[0] + 5) % 10;
		}
		Self {
			code,
			dial,
			sel: 0,
			jam: 0.0,
			wrong: 0
		}
	}

	/// The code as the note says it: "4 7 1 9".
	pub fn note(&self) -> String {
		self.code.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(" ")
	}

	pub fn jammed(&self) -> bool {
		self.jam > 0.0
	}

	pub fn tick(
		&mut self,
		dt: f32
	) -> Step {
		self.jam = (self.jam - dt).max(0.0);
		Step::Idle
	}

	pub fn select(
		&mut self,
		d: i32
	) {
		self.sel = (self.sel as i32 + d).rem_euclid(WHEELS as i32) as usize;
	}

	/// Turn the chosen wheel. Nothing moves while the lock is jammed.
	pub fn turn(
		&mut self,
		d: i32
	) -> Step {
		if self.jammed() {
			return Step::Idle;
		}
		self.dial[self.sel] = (self.dial[self.sel] as i32 + d).rem_euclid(10) as u8;
		Step::Idle
	}

	/// Pull on the shackle.
	pub fn try_open(&mut self) -> Step {
		if self.jammed() {
			return Step::Idle;
		}
		if self.dial == self.code {
			return Step::Done;
		}
		self.wrong += 1;
		if self.wrong % JAM_EVERY == 0 {
			self.jam = JAM_SECS;
		}
		Step::Fail
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_note_opens_it() {
		let mut l = Lock::new(5);
		let note: Vec<u8> = l.note().split(' ').map(|d| d.parse().unwrap()).collect();
		for (i, d) in note.iter().enumerate() {
			l.sel = i;
			while l.dial[i] != *d {
				l.turn(1);
			}
		}
		assert_eq!(l.try_open(), Step::Done);
	}

	#[test]
	fn same_seed_same_code_and_never_starts_open() {
		assert_eq!(Lock::new(9).code, Lock::new(9).code);
		for s in 0..200 {
			let l = Lock::new(s);
			assert_ne!(l.code, l.dial);
		}
		assert!((0..20).any(|s| Lock::new(s).code != Lock::new(s + 1).code));
	}

	#[test]
	fn wrong_tries_fail_and_every_second_one_jams() {
		let mut l = Lock::new(1);
		assert_eq!(l.try_open(), Step::Fail);
		assert!(!l.jammed());
		assert_eq!(l.try_open(), Step::Fail);
		assert!(l.jammed());
		let before = l.dial;
		l.turn(1);
		assert_eq!(l.dial, before, "wheels stuck while jammed");
		assert_eq!(l.try_open(), Step::Idle);
		l.tick(JAM_SECS + 0.1);
		assert!(!l.jammed());
		l.turn(1);
		assert_ne!(l.dial, before);
	}

	#[test]
	fn wheels_wrap_both_ways() {
		let mut l = Lock::new(2);
		l.dial[0] = 9;
		l.sel = 0;
		l.turn(1);
		assert_eq!(l.dial[0], 0);
		l.turn(-1);
		assert_eq!(l.dial[0], 9);
		l.select(-1);
		assert_eq!(l.sel, WHEELS - 1);
	}
}
