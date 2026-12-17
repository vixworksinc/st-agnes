//! Hit detection: which note a key press lands on, and how well. Pure, no Bevy.
//!
//! A press is either a *tap* on a lane key (arcade style: the key you press is
//! the lane, a chord needs all its keys down together) or a *strum* (Space/Enter
//! with the lane keys held, the way a real guitar controller works).

use super::chart::Note;

/// Within this many seconds of a note is a perfect hit.
pub const PERFECT: f32 = 0.045;
/// Within this many seconds is a good hit; later than that, the note is gone.
pub const GOOD: f32 = 0.110;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grade {
	Perfect,
	Good
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NoteState {
	Pending,
	Hit(Grade),
	Missed
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
	/// Note `index` hit; `err` is press time minus note time (negative is early).
	Hit { index: usize, grade: Grade, err: f32 },
	/// The first key of a chord: nothing happens yet.
	Wait,
	/// Nothing there to hit (or the wrong keys): breaks the streak.
	Overstrum
}

pub fn grade(err: f32) -> Option<Grade> {
	let e = err.abs();
	if e <= PERFECT {
		Some(Grade::Perfect)
	} else if e <= GOOD {
		Some(Grade::Good)
	} else {
		None
	}
}

pub struct Judge {
	pub notes: Vec<Note>,
	pub state: Vec<NoteState>,
	first:     usize
}

impl Judge {
	pub fn new(notes: Vec<Note>) -> Self {
		let state = vec![NoteState::Pending; notes.len()];
		Judge {
			notes,
			state,
			first: 0
		}
	}

	pub fn done(&self) -> bool {
		self.state.iter().all(|s| *s != NoteState::Pending)
	}

	/// A press at time `t` with lane keys `held` down. `tapped` is the lane keys
	/// that went down this frame (0 for a strum).
	pub fn press(
		&mut self,
		t: f32,
		held: u8,
		tapped: u8
	) -> Press {
		while self.first < self.notes.len() && self.state[self.first] != NoteState::Pending {
			self.first += 1;
		}
		let mut partial = false;
		let mut i = self.first;
		while i < self.notes.len() && self.notes[i].t - t <= GOOD {
			let n = self.notes[i];
			if self.state[i] == NoteState::Pending && (t - n.t).abs() <= GOOD {
				if n.mask == held {
					let err = t - n.t;
					let g = grade(err).unwrap_or(Grade::Good);
					self.state[i] = NoteState::Hit(g);
					return Press::Hit {
						index: i,
						grade: g,
						err
					};
				}
				// The first key of a chord is not a mistake yet.
				if tapped != 0 && held & !n.mask == 0 {
					partial = true;
				}
			}
			i += 1;
		}
		if partial {
			Press::Wait
		} else {
			Press::Overstrum
		}
	}

	/// Marks every note that is now too late as missed; returns their indices.
	pub fn expire(
		&mut self,
		t: f32
	) -> Vec<usize> {
		let mut out = Vec::new();
		for i in self.first..self.notes.len() {
			if self.notes[i].t + GOOD >= t {
				break;
			}
			if self.state[i] == NoteState::Pending {
				self.state[i] = NoteState::Missed;
				out.push(i);
			}
		}
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn j() -> Judge {
		Judge::new(vec![
			Note { t: 1.0, mask: 0b001 },
			Note { t: 1.5, mask: 0b101 },
			Note { t: 2.0, mask: 0b010 },
		])
	}

	#[test]
	fn windows_grade_by_distance() {
		assert_eq!(grade(0.0), Some(Grade::Perfect));
		assert_eq!(grade(-0.044), Some(Grade::Perfect));
		assert_eq!(grade(0.05), Some(Grade::Good));
		assert_eq!(grade(-0.109), Some(Grade::Good));
		assert_eq!(grade(0.12), None);
	}

	#[test]
	fn right_lane_in_the_window_hits() {
		let mut j = j();
		assert!(matches!(
			j.press(1.02, 0b001, 0b001),
			Press::Hit { index: 0, grade: Grade::Perfect, .. }
		));
		assert_eq!(j.state[0], NoteState::Hit(Grade::Perfect));
	}

	#[test]
	fn wrong_lane_or_too_early_is_an_overstrum() {
		let mut j = j();
		assert_eq!(j.press(1.0, 0b010, 0b010), Press::Overstrum);
		assert_eq!(j.press(0.5, 0b001, 0b001), Press::Overstrum);
		assert_eq!(j.state[0], NoteState::Pending);
	}

	#[test]
	fn a_chord_needs_both_keys_and_the_first_alone_waits() {
		let mut j = j();
		j.press(1.0, 0b001, 0b001);
		assert_eq!(j.press(1.5, 0b001, 0b001), Press::Wait);
		assert!(matches!(j.press(1.5, 0b101, 0b100), Press::Hit { index: 1, .. }));
	}

	#[test]
	fn strum_needs_exactly_the_held_lanes() {
		let mut j = j();
		assert_eq!(j.press(1.0, 0b011, 0), Press::Overstrum);
		assert!(matches!(j.press(1.0, 0b001, 0), Press::Hit { .. }));
		// A strum with only part of a chord held is wrong (no Wait for strums).
		assert_eq!(j.press(1.5, 0b001, 0), Press::Overstrum);
	}

	#[test]
	fn a_note_is_hit_only_once() {
		let mut j = j();
		j.press(1.0, 0b001, 0b001);
		assert_eq!(j.press(1.01, 0b001, 0b001), Press::Overstrum);
	}

	#[test]
	fn late_notes_expire_once() {
		let mut j = j();
		assert!(j.expire(1.05).is_empty());
		assert_eq!(j.expire(1.2), vec![0]);
		assert!(j.expire(1.2).is_empty());
		assert_eq!(j.expire(10.0), vec![1, 2]);
		assert!(j.done());
	}

	#[test]
	fn a_press_cannot_hit_an_expired_note() {
		let mut j = j();
		j.expire(1.2);
		assert_eq!(j.press(1.2, 0b001, 0b001), Press::Overstrum);
	}

	#[test]
	fn dense_notes_pick_the_earliest_matching() {
		let mut j = Judge::new(vec![
			Note { t: 1.0, mask: 1 },
			Note { t: 1.09, mask: 1 },
		]);
		assert!(matches!(j.press(1.05, 1, 1), Press::Hit { index: 0, .. }));
		assert!(matches!(j.press(1.09, 1, 1), Press::Hit { index: 1, .. }));
	}
}
