//! The trip as plain numbers: how it comes on, holds, and clears. Pure, tested.
//!
//! One curve serves the mushrooms and the party ending, so they look identical.
//! It comes on over `ONSET` seconds (eased), then holds at the peak. A mushroom
//! trip holds for `HOLD` seconds and then wears off over `WEAR_OFF` seconds (another
//! patch tops the hold back up); the party holds until it is told to end. Dying, being
//! caught, respawning, the menu or a new run end it early, easing out over `CLEAR`.

/// Seconds the trip takes to come on.
pub const ONSET: f32 = 4.0;
/// Seconds it takes to clear once it is ended.
pub const CLEAR: f32 = 2.0;
/// Seconds a mushroom trip holds at full strength before it starts to wear off.
pub const HOLD: f32 = 20.0;
/// Seconds a mushroom trip takes to wear off on its own.
pub const WEAR_OFF: f32 = 5.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
	Off,
	Onset,
	/// Holds at full strength: for `HOLD` seconds from mushrooms, indefinitely at the party.
	Peak,
	Clearing
}

#[derive(Clone, Copy, Debug)]
pub struct Trip {
	pub phase: Phase,
	/// Seconds into the current phase.
	t:         f32,
	/// Strength when the current phase started (so a restart or an early clear is smooth).
	from:      f32,
	level:     f32,
	/// Seconds of full strength left (`None`: holds until told to end).
	hold:      Option<f32>,
	/// Seconds the current clear takes.
	clear:     f32
}

impl Default for Trip {
	fn default() -> Self {
		Self {
			phase: Phase::Off,
			t:     0.0,
			from:  0.0,
			level: 0.0,
			hold:  None,
			clear: CLEAR
		}
	}
}

/// 0..1 smoothstep.
pub fn smooth(x: f32) -> f32 {
	let x = x.clamp(0.0, 1.0);
	x * x * (3.0 - 2.0 * x)
}

impl Trip {
	/// Strength now, 0..1.
	pub fn level(&self) -> f32 {
		self.level
	}

	pub fn active(&self) -> bool {
		self.phase != Phase::Off
	}

	/// Eat a mushroom: comes on, holds for `HOLD` seconds, then wears off. Another
	/// patch does not stack past the peak but tops the hold back up (unless the party
	/// is holding it). Starting again while clearing eases back up.
	pub fn begin(&mut self) {
		let party = self.active() && self.phase != Phase::Clearing && self.hold.is_none();
		if !party {
			self.hold = Some(HOLD);
		}
		self.start();
	}

	/// The party: comes on and holds until it is told to end.
	pub fn begin_held(&mut self) {
		self.hold = None;
		self.start();
	}

	fn start(&mut self) {
		match self.phase {
			Phase::Off | Phase::Clearing => {
				self.from = self.level;
				self.t = 0.0;
				self.phase = Phase::Onset;
			}
			Phase::Onset | Phase::Peak => {}
		}
	}

	/// The end (death, caught, respawn, the menu, a new run): ease out.
	pub fn end(&mut self) {
		if matches!(self.phase, Phase::Off | Phase::Clearing) {
			return;
		}
		self.clear_over(CLEAR);
	}

	fn clear_over(
		&mut self,
		secs: f32
	) {
		self.from = self.level;
		self.t = 0.0;
		self.clear = secs;
		self.phase = Phase::Clearing;
	}

	/// Drop it at once (the party ending's own fade has already hidden the cut).
	pub fn reset(&mut self) {
		*self = Self::default();
	}

	pub fn tick(
		&mut self,
		dt: f32
	) {
		self.t += dt.max(0.0);
		match self.phase {
			Phase::Off => self.level = 0.0,
			Phase::Onset => {
				self.level = self.from + (1.0 - self.from) * smooth(self.t / ONSET);
				if self.t >= ONSET {
					self.phase = Phase::Peak;
					self.level = 1.0;
				}
			}
			Phase::Peak => {
				self.level = 1.0;
				if let Some(h) = self.hold.as_mut() {
					*h -= dt.max(0.0);
					if *h <= 0.0 {
						self.clear_over(WEAR_OFF);
					}
				}
			}
			Phase::Clearing => {
				self.level = self.from * (1.0 - smooth(self.t / self.clear));
				if self.t >= self.clear {
					*self = Self::default();
				}
			}
		}
	}
}

/// The slowest a full-screen pulse may go, and the fastest allowed with and without
/// "Reduce flashing" (Hz). Reduced stays well under 3 Hz.
pub const PULSE_HZ_REDUCED: f32 = 1.0;
pub const PULSE_HZ_FULL: f32 = 2.5;

/// The pulse rate a full-screen effect may use.
pub fn pulse_hz(
	want: f32,
	reduce: bool
) -> f32 {
	want.clamp(0.2, if reduce { PULSE_HZ_REDUCED } else { PULSE_HZ_FULL })
}

/// How much of a flash's amplitude is kept (0..1).
pub fn flash_scale(reduce: bool) -> f32 {
	if reduce {
		0.0
	} else {
		1.0
	}
}

/// A smooth pulse 0..1 at `hz` (clamped by the setting) at time `t`.
pub fn pulse(
	t: f32,
	want_hz: f32,
	reduce: bool
) -> f32 {
	0.5 + 0.5 * (t * std::f32::consts::TAU * pulse_hz(want_hz, reduce)).sin()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn run(
		t: &mut Trip,
		secs: f32
	) {
		let mut s = 0.0;
		while s < secs {
			t.tick(0.05);
			s += 0.05;
		}
	}

	#[test]
	fn the_party_holds_until_ended() {
		let mut t = Trip::default();
		t.begin_held();
		run(&mut t, ONSET * 0.5);
		assert!(t.level() > 0.3 && t.level() < 0.7);
		run(&mut t, ONSET);
		assert_eq!(t.phase, Phase::Peak);
		assert_eq!(t.level(), 1.0);
		run(&mut t, 3600.0);
		assert_eq!(t.level(), 1.0, "no timed decay");
	}

	#[test]
	fn mushrooms_wear_off_on_their_own() {
		let mut t = Trip::default();
		t.begin();
		run(&mut t, ONSET + HOLD - 1.0);
		assert_eq!(t.level(), 1.0);
		run(&mut t, 2.0 + WEAR_OFF * 0.5);
		assert!(t.level() > 0.0 && t.level() < 1.0, "wearing off");
		run(&mut t, WEAR_OFF);
		assert_eq!(t.level(), 0.0);
		assert!(!t.active());
	}

	#[test]
	fn another_patch_tops_the_hold_up() {
		let mut t = Trip::default();
		t.begin();
		run(&mut t, ONSET + HOLD - 5.0);
		t.begin();
		run(&mut t, HOLD - 1.0);
		assert_eq!(t.level(), 1.0);
	}

	#[test]
	fn a_mushroom_at_the_party_does_not_time_it() {
		let mut t = Trip::default();
		t.begin_held();
		run(&mut t, ONSET + 1.0);
		t.begin();
		run(&mut t, HOLD + WEAR_OFF + 5.0);
		assert_eq!(t.level(), 1.0);
	}

	#[test]
	fn never_stacks_past_the_peak() {
		let mut t = Trip::default();
		t.begin();
		run(&mut t, 3.0);
		let a = t.level();
		t.begin();
		assert_eq!(t.level(), a);
		run(&mut t, ONSET + 1.0);
		t.begin();
		run(&mut t, 1.0);
		assert_eq!(t.level(), 1.0);
	}

	#[test]
	fn ending_clears_in_two_seconds() {
		let mut t = Trip::default();
		t.begin();
		run(&mut t, ONSET + 1.0);
		t.end();
		run(&mut t, 1.0);
		assert!(t.level() > 0.0 && t.level() < 1.0);
		run(&mut t, CLEAR);
		assert_eq!(t.level(), 0.0);
		assert!(!t.active());
	}

	#[test]
	fn level_is_monotonic_and_bounded() {
		let mut t = Trip::default();
		t.begin();
		let mut last = 0.0;
		for _ in 0..400 {
			t.tick(0.05);
			assert!(t.level() >= last - 1e-6 && t.level() <= 1.0);
			last = t.level();
		}
	}

	#[test]
	fn ending_when_off_does_nothing_and_restart_eases_up() {
		let mut t = Trip::default();
		t.end();
		assert!(!t.active());
		t.begin();
		run(&mut t, ONSET + 1.0);
		t.end();
		run(&mut t, 0.8);
		let mid = t.level();
		t.begin();
		t.tick(0.05);
		assert!((t.level() - mid).abs() < 0.1, "no jump when it starts again");
	}

	#[test]
	fn reduced_flashing_stays_slow() {
		assert!(pulse_hz(10.0, true) <= 1.0);
		assert!(pulse_hz(10.0, false) <= 3.0);
		assert!(pulse_hz(10.0, true) < pulse_hz(10.0, false));
		assert_eq!(flash_scale(true), 0.0);
		let p = pulse(0.3, 5.0, true);
		assert!((0.0..=1.0).contains(&p));
	}
}
