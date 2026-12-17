//! The fuse box: five coloured wires in, five terminals out, and the terminals
//! swap about every few seconds (loose connections) until each wire is home. A
//! wrong match shorts the box and throws every connection out. Pure logic.

use super::Step;
use super::machine::Dice;

pub const N: usize = 5;
/// Colour names, by id.
pub const NAMES: [&str; N] = ["RED", "YELLOW", "GREEN", "BLUE", "WHITE"];
/// Seconds between shuffles of the terminals still waiting for a wire.
pub const SHUFFLE_SECS: f32 = 6.0;

#[derive(Clone, Debug)]
pub struct Wires {
	/// Colour of the wire at left terminal i.
	pub left:    [u8; N],
	/// Colour of the terminal at right slot j.
	pub right:   [u8; N],
	/// Left terminals already connected.
	pub linked:  [bool; N],
	/// The left wire in hand.
	pub picked:  Option<usize>,
	pub shuffle: f32,
	rng:         Dice
}

impl Wires {
	pub fn new(seed: u64) -> Self {
		let mut rng = Dice::new(seed ^ 0x77E5);
		let left: [u8; N] = [0, 1, 2, 3, 4];
		let mut right = left;
		loop {
			for i in (1..N).rev() {
				right.swap(i, rng.below(i + 1));
			}
			if right != left {
				break;
			}
		}
		Self {
			left,
			right,
			linked: [false; N],
			picked: None,
			shuffle: SHUFFLE_SECS,
			rng
		}
	}

	pub fn linked_count(&self) -> usize {
		self.linked.iter().filter(|l| **l).count()
	}

	/// Right slot of a colour.
	pub fn slot_of(
		&self,
		colour: u8
	) -> usize {
		self.right.iter().position(|c| *c == colour).unwrap_or(0)
	}

	/// Take the wire at left terminal `i` in hand.
	pub fn pick(
		&mut self,
		i: usize
	) -> Step {
		if i < N && !self.linked[i] {
			self.picked = Some(i);
		}
		Step::Idle
	}

	/// Push the wire in hand onto right terminal `j`.
	pub fn connect(
		&mut self,
		j: usize
	) -> Step {
		let Some(i) = self.picked.take() else {
			return Step::Idle;
		};
		if j >= N {
			return Step::Idle;
		}
		if self.left[i] == self.right[j] {
			self.linked[i] = true;
			if self.linked_count() == N {
				Step::Done
			} else {
				Step::Ok
			}
		} else {
			// A short: everything pops back out.
			self.linked = [false; N];
			Step::Fail
		}
	}

	/// The loose terminals not yet linked swap places now and then.
	pub fn tick(
		&mut self,
		dt: f32
	) -> Step {
		self.shuffle -= dt;
		if self.shuffle > 0.0 {
			return Step::Idle;
		}
		self.shuffle = SHUFFLE_SECS;
		let free: Vec<usize> = (0..N)
			.filter(|j| {
				let c = self.right[*j];
				!self.linked[self.left.iter().position(|x| *x == c).unwrap_or(0)]
			})
			.collect();
		for k in (1..free.len()).rev() {
			let r = self.rng.below(k + 1);
			self.right.swap(free[k], free[r]);
		}
		Step::Idle
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn solve(w: &mut Wires) -> Step {
		let mut last = Step::Idle;
		for i in 0..N {
			w.pick(i);
			last = w.connect(w.slot_of(w.left[i]));
		}
		last
	}

	#[test]
	fn matching_every_colour_wins() {
		let mut w = Wires::new(3);
		assert_eq!(solve(&mut w), Step::Done);
	}

	#[test]
	fn never_starts_solved() {
		for s in 0..100 {
			let w = Wires::new(s);
			assert_ne!(w.left, w.right);
		}
	}

	#[test]
	fn a_wrong_match_shorts_and_clears_progress() {
		let mut w = Wires::new(4);
		w.pick(0);
		let ok = w.slot_of(w.left[0]);
		assert_eq!(w.connect(ok), Step::Ok);
		assert_eq!(w.linked_count(), 1);
		w.pick(1);
		let wrong = (w.slot_of(w.left[1]) + 1) % N;
		assert_eq!(w.connect(wrong), Step::Fail);
		assert_eq!(w.linked_count(), 0);
	}

	#[test]
	fn connecting_with_nothing_in_hand_does_nothing() {
		let mut w = Wires::new(4);
		assert_eq!(w.connect(0), Step::Idle);
	}

	#[test]
	fn terminals_shuffle_but_linked_ones_stay_put() {
		let mut w = Wires::new(8);
		w.pick(0);
		let slot = w.slot_of(w.left[0]);
		w.connect(slot);
		let mut moved = false;
		for _ in 0..20 {
			let before = w.right;
			w.tick(SHUFFLE_SECS + 0.1);
			moved |= before != w.right;
			assert_eq!(w.slot_of(w.left[0]), slot, "a linked terminal never moves");
		}
		assert!(moved);
		// Still solvable afterwards.
		assert_eq!(solve(&mut w), Step::Done);
	}
}
