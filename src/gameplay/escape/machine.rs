//! The shared state machine behind every escape minigame: one `Machine` owns the
//! puzzle in play, the clock, the mistakes, and the time pressure of the chase.
//!
//! The pressure is the guard's real distance, in seconds of running, as the world
//! reports it (`guard_gap`); every mistake you make is noise, so it also takes a few
//! seconds off the gap. Run the gap out, or the puzzle's own clock, and you lose the
//! attempt: the spot jams for a while and the guard is told where you are. You are
//! never killed by a minigame and it never locks you in: every attempt ends.

use super::{barricade::Barricade, hide::Hide, lock::Lock, radio::Radio, vent::Vent, wires::Wires};

/// A tiny clonable generator for puzzles that keep rolling dice as they play.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
	pub fn new(seed: u64) -> Self {
		Self(seed | 1)
	}

	pub fn f(&mut self) -> f32 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		(self.0 >> 40) as f32 / (1u64 << 24) as f32
	}

	pub fn range(&mut self, a: f32, b: f32) -> f32 {
		a + (b - a) * self.f()
	}

	pub fn below(&mut self, n: usize) -> usize {
		((self.f() * n as f32) as usize).min(n.saturating_sub(1))
	}
}

/// What an input or a tick did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
	Idle,
	Ok,
	/// A mistake: noise, and some of the work undone.
	Fail,
	/// The puzzle is solved.
	Done,
	/// Beyond a mistake: this attempt is over (found in the locker).
	Lost
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	Lock,
	Wires,
	Barricade,
	Hide,
	Vent,
	Radio
}

pub const KINDS: [Kind; 6] = [
	Kind::Lock,
	Kind::Wires,
	Kind::Barricade,
	Kind::Hide,
	Kind::Vent,
	Kind::Radio
];

impl Kind {
	pub fn title(self) -> &'static str {
		match self {
			Kind::Lock => "PADLOCK",
			Kind::Wires => "FUSE BOX",
			Kind::Barricade => "BARRICADE",
			Kind::Hide => "LOCKER",
			Kind::Vent => "VENT COVER",
			Kind::Radio => "RADIO"
		}
	}

	/// What the world prompt says.
	pub fn prompt(self) -> &'static str {
		match self {
			Kind::Lock => "Padlocked door",
			Kind::Wires => "Fuse box",
			Kind::Barricade => "Barricade the door",
			Kind::Hide => "Hide in the locker",
			Kind::Vent => "Screwed-down vent",
			Kind::Radio => "Crackling radio"
		}
	}

	/// What you think when you open it.
	pub fn line(self) -> &'static str {
		match self {
			Kind::Lock => "A padlock. Somebody wrote the combination down nearby.",
			Kind::Wires => "A fuse box. Colour to colour, and the terminals won't hold still.",
			Kind::Barricade => "Drag it across. Gaps to fill, and he is pounding on the door.",
			Kind::Hide => "In the locker. Breathe when the torch is gone. Hold it when it is not.",
			Kind::Vent => "Four screws. Left, right, left, to the beat.",
			Kind::Radio => "Find the channel that pulses three times. Not the others."
		}
	}
}

/// What the player is pressing this frame (taps are this frame's presses, holds are
/// held keys), already translated from the keyboard.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
	pub left:       bool,
	pub right:      bool,
	pub up:         bool,
	pub down:       bool,
	pub confirm:    bool,
	/// A number key 1..5 as an index 0..4.
	pub num:        Option<usize>,
	pub hold_left:  bool,
	pub hold_right: bool,
	pub hold_space: bool
}

#[derive(Clone, Debug)]
pub enum Mini {
	Lock(Lock),
	Wires(Wires),
	Barricade(Barricade),
	Hide(Hide),
	Vent(Vent),
	Radio(Radio)
}

impl Mini {
	pub fn new(
		kind: Kind,
		seed: u64
	) -> Self {
		match kind {
			Kind::Lock => Mini::Lock(Lock::new(seed)),
			Kind::Wires => Mini::Wires(Wires::new(seed)),
			Kind::Barricade => Mini::Barricade(Barricade::new(seed)),
			Kind::Hide => Mini::Hide(Hide::new(seed)),
			Kind::Vent => Mini::Vent(Vent::new()),
			Kind::Radio => Mini::Radio(Radio::new(seed))
		}
	}

	pub fn kind(&self) -> Kind {
		match self {
			Mini::Lock(_) => Kind::Lock,
			Mini::Wires(_) => Kind::Wires,
			Mini::Barricade(_) => Kind::Barricade,
			Mini::Hide(_) => Kind::Hide,
			Mini::Vent(_) => Kind::Vent,
			Mini::Radio(_) => Kind::Radio
		}
	}

	/// Time-limit for the puzzle by itself (s): a backstop so none can run forever.
	pub fn limit(&self) -> f32 {
		match self {
			Mini::Hide(_) => super::hide::TOTAL + 8.0,
			Mini::Barricade(_) => 75.0,
			_ => 60.0
		}
	}

	fn feed(
		&mut self,
		dt: f32,
		i: &Input
	) -> Vec<Step> {
		let mut out = Vec::new();
		match self {
			Mini::Lock(l) => {
				out.push(l.tick(dt));
				if i.left {
					l.select(-1);
				}
				if i.right {
					l.select(1);
				}
				if i.up {
					out.push(l.turn(1));
				}
				if i.down {
					out.push(l.turn(-1));
				}
				if i.confirm {
					out.push(l.try_open());
				}
			}
			Mini::Wires(w) => {
				out.push(w.tick(dt));
				if let Some(n) = i.num {
					out.push(if w.picked.is_none() { w.pick(n) } else { w.connect(n) });
				}
			}
			Mini::Barricade(b) => {
				let pull = i.hold_right as i32 as f32 - i.hold_left as i32 as f32;
				out.push(b.tick(dt, pull));
				if i.confirm {
					out.push(b.set_down());
				}
			}
			Mini::Hide(h) => out.push(h.tick(dt, i.hold_space)),
			Mini::Vent(v) => {
				out.push(v.tick(dt));
				if i.left {
					out.push(v.press(0));
				}
				if i.right {
					out.push(v.press(1));
				}
			}
			Mini::Radio(r) => {
				let turn = i.hold_right as i32 as f32 - i.hold_left as i32 as f32;
				out.push(r.tick(dt, turn, i.hold_space));
			}
		}
		out
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
	Playing,
	Won,
	/// Over without a win (out of time, the guard arrived, found in the locker).
	Lost
}

/// Seconds each mistake takes off the gap: it is noise, and he is coming.
pub const PENALTY_SECS: f32 = 2.5;
/// Nobody is chasing: the gap reads this.
pub const CALM_GAP: f32 = 99.0;
/// Seconds an attempt stays on the red flash after a mistake.
pub const FLASH_SECS: f32 = 0.45;

#[derive(Clone, Debug)]
pub struct Machine {
	pub mini:    Mini,
	pub t:       f32,
	pub fails:   u32,
	pub phase:   Phase,
	/// Seconds until he is on you, after the mistakes: may read `CALM_GAP`.
	pub gap:     f32,
	pub flash:   f32,
	/// Why a lost attempt was lost.
	pub why:     &'static str,
	penalty:     f32
}

impl Machine {
	pub fn new(
		kind: Kind,
		seed: u64
	) -> Self {
		Self {
			mini:    Mini::new(kind, seed),
			t:       0.0,
			fails:   0,
			phase:   Phase::Playing,
			gap:     CALM_GAP,
			flash:   0.0,
			why:     "",
			penalty: 0.0
		}
	}

	pub fn kind(&self) -> Kind {
		self.mini.kind()
	}

	/// Advance one frame. `guard_gap` is the real seconds until the nearest chasing guard
	/// reaches you (`CALM_GAP` when none is). Returns the steps that happened (for sound).
	pub fn tick(
		&mut self,
		dt: f32,
		input: &Input,
		guard_gap: f32
	) -> Vec<Step> {
		if self.phase != Phase::Playing {
			return Vec::new();
		}
		self.t += dt;
		self.flash = (self.flash - dt).max(0.0);
		let steps = self.mini.feed(dt, input);
		for s in &steps {
			match s {
				Step::Fail => {
					self.fails += 1;
					self.flash = FLASH_SECS;
					self.penalty += PENALTY_SECS;
				}
				Step::Done => self.phase = Phase::Won,
				Step::Lost => {
					self.phase = Phase::Lost;
					self.why = "He heard you.";
				}
				_ => {}
			}
		}
		self.gap = (guard_gap - self.penalty).min(CALM_GAP);
		if self.phase == Phase::Won {
			return steps;
		}
		let hiding = matches!(self.mini, Mini::Hide(_));
		if self.phase == Phase::Playing && !hiding && self.gap <= 0.0 {
			self.phase = Phase::Lost;
			self.why = "He's on you.";
		}
		if self.phase == Phase::Playing && self.t > self.mini.limit() {
			self.phase = Phase::Lost;
			self.why = "Too slow.";
		}
		steps
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn press(f: impl Fn(&mut Input)) -> Input {
		let mut i = Input::default();
		f(&mut i);
		i
	}

	#[test]
	fn every_kind_builds_and_reports_itself() {
		for k in KINDS {
			let m = Machine::new(k, 3);
			assert_eq!(m.kind(), k);
			assert_eq!(m.phase, Phase::Playing);
			assert!(!k.title().is_empty() && !k.line().is_empty() && !k.prompt().is_empty());
		}
	}

	#[test]
	fn every_attempt_ends_even_if_you_do_nothing() {
		for k in KINDS {
			let mut m = Machine::new(k, 7);
			for _ in 0..(200.0 / 0.05) as usize {
				m.tick(0.05, &Input::default(), CALM_GAP);
				if m.phase != Phase::Playing {
					break;
				}
			}
			assert_ne!(m.phase, Phase::Playing, "{k:?} never ended");
		}
	}

	#[test]
	fn mistakes_cost_time_off_the_gap_only_while_chased() {
		let mut m = Machine::new(Kind::Lock, 1);
		let wrong = press(|i| i.confirm = true);
		m.tick(0.02, &wrong, 12.0);
		assert_eq!(m.fails, 1);
		assert!((m.gap - (12.0 - PENALTY_SECS)).abs() < 1e-3);
		assert!(m.flash > 0.0);
		// Nobody chasing: still calm after mistakes.
		let mut calm = Machine::new(Kind::Lock, 1);
		calm.tick(0.02, &wrong, CALM_GAP);
		assert!(calm.gap > 90.0);
	}

	#[test]
	fn running_the_gap_out_loses_the_attempt() {
		let mut m = Machine::new(Kind::Lock, 1);
		m.tick(0.02, &Input::default(), 0.0);
		assert_eq!(m.phase, Phase::Lost);
		assert_eq!(m.why, "He's on you.");
	}

	#[test]
	fn enough_mistakes_under_chase_lose_it() {
		let mut m = Machine::new(Kind::Lock, 1);
		let wrong = press(|i| i.confirm = true);
		for _ in 0..4 {
			m.tick(0.02, &wrong, 8.0);
			m.tick(4.5, &Input::default(), 8.0);
			if m.phase != Phase::Playing {
				break;
			}
		}
		assert_eq!(m.phase, Phase::Lost);
	}

	#[test]
	fn hiding_ignores_the_gap_and_a_found_hider_loses() {
		let mut m = Machine::new(Kind::Hide, 1);
		m.tick(0.02, &Input::default(), 0.0);
		assert_eq!(m.phase, Phase::Playing, "the locker is its own pressure");
		for _ in 0..2000 {
			m.tick(0.02, &Input::default(), 0.0);
		}
		assert_eq!(m.phase, Phase::Lost);
		assert_eq!(m.why, "He heard you.");
	}

	#[test]
	fn a_won_machine_stays_won_and_stops_ticking() {
		let mut m = Machine::new(Kind::Lock, 2);
		if let Mini::Lock(l) = &mut m.mini {
			l.dial = l.code;
		}
		let open = press(|i| i.confirm = true);
		m.tick(0.02, &open, 20.0);
		assert_eq!(m.phase, Phase::Won);
		let t = m.t;
		m.tick(1.0, &open, 0.0);
		assert_eq!(m.phase, Phase::Won);
		assert_eq!(m.t, t);
	}

	#[test]
	fn input_reaches_each_puzzle() {
		let mut m = Machine::new(Kind::Lock, 2);
		m.tick(0.02, &press(|i| i.right = true), CALM_GAP);
		if let Mini::Lock(l) = &m.mini {
			assert_eq!(l.sel, 1);
		}
		let mut m = Machine::new(Kind::Wires, 2);
		m.tick(0.02, &press(|i| i.num = Some(0)), CALM_GAP);
		if let Mini::Wires(w) = &m.mini {
			assert_eq!(w.picked, Some(0));
		}
		let mut m = Machine::new(Kind::Barricade, 2);
		for _ in 0..20 {
			m.tick(0.02, &press(|i| i.hold_right = true), CALM_GAP);
		}
		if let Mini::Barricade(b) = &m.mini {
			assert!(b.pieces[0].x > 0.3);
		}
		let mut m = Machine::new(Kind::Hide, 2);
		for _ in 0..20 {
			m.tick(0.02, &press(|i| i.hold_space = true), CALM_GAP);
		}
		if let Mini::Hide(h) = &m.mini {
			assert!(h.breath < 1.0);
		}
		let mut m = Machine::new(Kind::Radio, 2);
		let d = if let Mini::Radio(r) = &m.mini { r.dial } else { 0.0 };
		for _ in 0..10 {
			m.tick(0.02, &press(|i| i.hold_right = true), CALM_GAP);
		}
		if let Mini::Radio(r) = &m.mini {
			assert!(r.dial > d || r.dial >= 1.0);
		}
		let mut m = Machine::new(Kind::Vent, 2);
		m.tick(0.02, &press(|i| i.right = true), CALM_GAP);
		assert_eq!(m.fails, 1, "off the beat");
	}
}
