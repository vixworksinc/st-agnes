//! The power boxes' minigames as pure state machines: no Bevy, no clock, no
//! randomness beyond the seed you hand in, so they can be unit tested.
//!
//! Every knob that makes them harder or easier is a constant here. Each is an
//! array indexed by difficulty tier (0 easiest, 3 cruellest).

// ---- difficulty: breaker sequence --------------------------------------------------------
/// Switches on the panel (and keys Y U I O P).
pub const SLOTS: usize = 5;
pub const TIERS: usize = 4;
/// How many lights flash in the pattern.
pub const SEQ_LEN: [usize; TIERS] = [4, 5, 6, 8];
/// Seconds each light stays lit while the pattern plays.
pub const SEQ_SHOW: [f32; TIERS] = [0.60, 0.48, 0.40, 0.30];
/// Dark seconds between lights.
pub const SEQ_GAP: f32 = 0.16;
/// Seconds you get per flip before the breaker trips on its own.
pub const SEQ_INPUT_SECS: [f32; TIERS] = [6.0, 4.5, 3.5, 2.6];
/// A dim decoy light flashes in a gap this often (per gap): don't flip it.
pub const SEQ_GHOST: [f32; TIERS] = [0.0, 0.25, 0.45, 0.60];
/// After this many trips the pattern is replaced by a new one.
pub const SEQ_TRIPS_RESHUFFLE: u32 = 3;

// ---- difficulty: wire matching -----------------------------------------------------------
/// Wires to connect in a round.
pub const WIRE_COUNT: [usize; TIERS] = [3, 4, 5, 5];
/// Rounds (fresh colours each) to clear.
pub const WIRE_ROUNDS: [usize; TIERS] = [1, 2, 2, 3];
/// Seconds on the clock per round.
pub const WIRE_SECS: [f32; TIERS] = [30.0, 18.0, 15.0, 12.0];
/// Seconds lost on a wrong terminal (and the round's connections are pulled out).
pub const WIRE_PENALTY: f32 = 3.0;
/// Share of each flicker cycle the lights are out (colours can't be seen).
pub const WIRE_DARK: [f32; TIERS] = [0.0, 0.30, 0.45, 0.55];
/// Length of one flicker cycle in seconds.
pub const WIRE_FLICKER_PERIOD: f32 = 1.7;
pub const WIRE_PALETTE: usize = 8;

// ---- difficulty: frequency tuning --------------------------------------------------------
/// Seconds the needle has to sit in the band.
pub const TUNE_NEED: [f32; TIERS] = [3.0, 4.0, 5.0, 6.5];
/// Width of the band, as a share of the dial.
pub const TUNE_BAND: [f32; TIERS] = [0.20, 0.15, 0.11, 0.08];
/// Hand tremor on the needle (dial units), with the guard far away.
pub const TUNE_TREMOR: [f32; TIERS] = [0.010, 0.025, 0.040, 0.055];
/// Extra tremor with the guard right on you (scaled by his closeness 0..1).
pub const TUNE_TREMOR_GUARD: f32 = 0.060;
/// How far the band wanders either side of its middle.
pub const TUNE_DRIFT: [f32; TIERS] = [0.0, 0.06, 0.10, 0.14];
/// Dial acceleration while the mouse is held, and while it isn't.
pub const TUNE_PUSH: f32 = 1.6;
pub const TUNE_FALL: f32 = 1.1;
/// Drag on the dial's speed (per second).
pub const TUNE_DAMP: f32 = 2.2;
/// Progress lost per second out of the band, as a multiple of seconds-in-band.
pub const TUNE_LOSS: f32 = 0.8;

// ---- difficulty: crank -------------------------------------------------------------------
/// Progress (of 1.0) per good tap.
pub const CRANK_GAIN: [f32; TIERS] = [0.050, 0.038, 0.030, 0.028];
/// Progress lost per second just standing there.
pub const CRANK_DECAY: [f32; TIERS] = [0.030, 0.050, 0.070, 0.080];
/// More decay per second while the guard can see you.
pub const CRANK_SEEN_DECAY: f32 = 0.11;
/// Progress lost for tapping the same side twice (the crank slips).
pub const CRANK_SLIP: f32 = 0.06;
/// Stamina (of 1.0) a tap costs, and what comes back per second.
pub const CRANK_STAMINA_COST: f32 = 0.085;
pub const CRANK_STAMINA_REGEN: f32 = 0.42;
/// Below this stamina your taps count for a quarter.
pub const CRANK_TIRED: f32 = 0.12;

// ---- noise -------------------------------------------------------------------------------
/// A failure's noise radius for the guard. The audio module keys the clank-and-spark
/// sound off 19.0..19.5 (see `audio/sounds.rs`), so keep it inside that.
pub fn fail_noise(tier: usize) -> f32 {
	19.0 + tier.min(TIERS - 1) as f32 * 0.1
}
/// A breaker finally slamming home: quiet, but not silent.
pub const DONE_NOISE: f32 = 6.5;

// ---- plumbing ----------------------------------------------------------------------------

/// What an input or a tick did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
	/// Nothing worth reporting.
	Idle,
	/// Progress.
	Ok,
	/// A mistake: noise, and some of the work undone.
	Fail,
	/// The puzzle is solved.
	Done
}

/// A small deterministic generator (xorshift), so a seed always plays the same.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
	pub fn new(seed: u64) -> Self {
		Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
	}
	pub fn next(&mut self) -> u32 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		(self.0 >> 32) as u32
	}
	pub fn f(&mut self) -> f32 {
		(self.next() >> 8) as f32 / (1u32 << 24) as f32
	}
	pub fn below(
		&mut self,
		n: usize
	) -> usize {
		(self.next() as usize) % n.max(1)
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	Sequence,
	Wires,
	Tuning,
	Crank
}

impl Kind {
	pub fn name(self) -> &'static str {
		match self {
			Kind::Sequence => "BREAKER SEQUENCE",
			Kind::Wires => "WIRE MATCHING",
			Kind::Tuning => "FREQUENCY TUNING",
			Kind::Crank => "HAND CRANK"
		}
	}
}

/// How many boxes are on, in words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
	/// Nothing.
	#[default]
	Dark,
	/// Some floors lit.
	Partial,
	/// Half or more: the mains is live, the security panel answers.
	Mains,
	/// Every box: the whole building is on.
	Full
}

pub fn stage(
	on: usize,
	total: usize
) -> Stage {
	if total == 0 || on == 0 {
		Stage::Dark
	} else if on >= total {
		Stage::Full
	} else if on * 2 >= total {
		Stage::Mains
	} else {
		Stage::Partial
	}
}

// ---- 1. breaker sequence -----------------------------------------------------------------

/// What the indicator lights are doing right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Frame {
	/// The bright light that's part of the pattern.
	pub lit:   Option<usize>,
	/// A dim decoy: not part of the pattern.
	pub ghost: Option<usize>
}

#[derive(Clone, Debug)]
pub struct Sequence {
	tier:      usize,
	pattern:   Vec<usize>,
	/// The decoy to flash after each light (if any).
	ghosts:    Vec<Option<usize>>,
	rng:       Rng,
	/// Replay clock, seconds.
	t:         f32,
	idle:      f32,
	pub done:  usize,
	pub trips: u32
}

impl Sequence {
	pub fn new(
		seed: u64,
		tier: usize
	) -> Self {
		let tier = tier.min(TIERS - 1);
		let mut s = Self {
			tier,
			pattern: Vec::new(),
			ghosts: Vec::new(),
			rng: Rng::new(seed),
			t: 0.0,
			idle: 0.0,
			done: 0,
			trips: 0
		};
		s.regenerate();
		s
	}

	fn regenerate(&mut self) {
		self.pattern.clear();
		self.ghosts.clear();
		for i in 0..SEQ_LEN[self.tier] {
			let mut n = self.rng.below(SLOTS);
			// Never the same switch twice running: that'd read as one long light.
			while i > 0 && n == self.pattern[i - 1] {
				n = self.rng.below(SLOTS);
			}
			self.pattern.push(n);
		}
		for i in 0..self.pattern.len() {
			let g = if self.rng.f() < SEQ_GHOST[self.tier] {
				let mut d = self.rng.below(SLOTS);
				while d == self.pattern[i] {
					d = self.rng.below(SLOTS);
				}
				Some(d)
			} else {
				None
			};
			self.ghosts.push(g);
		}
	}

	pub fn pattern(&self) -> &[usize] {
		&self.pattern
	}

	fn beat(&self) -> f32 {
		SEQ_SHOW[self.tier] + SEQ_GAP
	}

	/// Seconds the pattern takes to play.
	pub fn play_len(&self) -> f32 {
		self.pattern.len() as f32 * self.beat() + 0.4
	}

	/// The lights are still showing the pattern (flips are ignored).
	pub fn playing(&self) -> bool {
		self.t < self.play_len()
	}

	pub fn frame(&self) -> Frame {
		if self.t < 0.4 || !self.playing() {
			return Frame::default();
		}
		let t = self.t - 0.4;
		let i = (t / self.beat()) as usize;
		let into = t - i as f32 * self.beat();
		if i >= self.pattern.len() {
			return Frame::default();
		}
		if into < SEQ_SHOW[self.tier] {
			Frame {
				lit:   Some(self.pattern[i]),
				ghost: None
			}
		} else if into > SEQ_SHOW[self.tier] + SEQ_GAP * 0.25 && into < SEQ_SHOW[self.tier] + SEQ_GAP * 0.8 {
			Frame {
				lit:   None,
				ghost: self.ghosts[i]
			}
		} else {
			Frame::default()
		}
	}

	/// Seconds left to make the next flip (when it's your turn).
	pub fn time_left(&self) -> f32 {
		(SEQ_INPUT_SECS[self.tier] - self.idle).max(0.0)
	}

	fn trip(&mut self) -> Step {
		self.done = 0;
		self.t = 0.0;
		self.idle = 0.0;
		self.trips += 1;
		if self.trips % SEQ_TRIPS_RESHUFFLE == 0 {
			self.regenerate();
		}
		Step::Fail
	}

	pub fn tick(
		&mut self,
		dt: f32
	) -> Step {
		self.t += dt;
		if self.playing() {
			return Step::Idle;
		}
		self.idle += dt;
		if self.idle > SEQ_INPUT_SECS[self.tier] {
			return self.trip();
		}
		Step::Idle
	}

	pub fn flip(
		&mut self,
		switch: usize
	) -> Step {
		if self.playing() || switch >= SLOTS {
			return Step::Idle;
		}
		if switch == self.pattern[self.done] {
			self.done += 1;
			self.idle = 0.0;
			if self.done == self.pattern.len() {
				Step::Done
			} else {
				Step::Ok
			}
		} else {
			self.trip()
		}
	}

	pub fn progress(&self) -> f32 {
		self.done as f32 / self.pattern.len() as f32
	}
}

// ---- 2. wire matching --------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Wires {
	tier:       usize,
	rng:        Rng,
	/// Colour (palette index) of each wire, in the order you must connect them.
	pub left:   Vec<usize>,
	/// Colour at each right-hand terminal.
	pub right:  Vec<usize>,
	/// Wires connected this round.
	pub done:   usize,
	pub round:  usize,
	pub left_s: f32,
	clock:      f32,
	phase:      f32
}

impl Wires {
	pub fn new(
		seed: u64,
		tier: usize
	) -> Self {
		let tier = tier.min(TIERS - 1);
		let mut w = Self {
			tier,
			rng: Rng::new(seed),
			left: Vec::new(),
			right: Vec::new(),
			done: 0,
			round: 0,
			left_s: WIRE_SECS[tier],
			clock: 0.0,
			phase: 0.0
		};
		w.phase = w.rng.f() * WIRE_FLICKER_PERIOD;
		w.deal();
		w
	}

	fn deal(&mut self) {
		let n = WIRE_COUNT[self.tier];
		let mut pal: Vec<usize> = (0..WIRE_PALETTE).collect();
		for i in (1..pal.len()).rev() {
			pal.swap(i, self.rng.below(i + 1));
		}
		self.left = pal[..n].to_vec();
		self.right = self.left.clone();
		for i in (1..n).rev() {
			self.right.swap(i, self.rng.below(i + 1));
		}
		// A right side identical to the left order would be a free pass.
		if self.right == self.left && n > 1 {
			self.right.swap(0, 1);
		}
		self.done = 0;
		self.left_s = WIRE_SECS[self.tier];
	}

	/// The colour you're connecting now.
	pub fn target(&self) -> usize {
		self.left[self.done]
	}

	/// The terminal that colour belongs to.
	pub fn answer(&self) -> usize {
		self.right.iter().position(|c| *c == self.target()).unwrap_or(0)
	}

	/// The lights are on, so colours can be read.
	pub fn lit(&self) -> bool {
		let c = (self.clock + self.phase) % WIRE_FLICKER_PERIOD / WIRE_FLICKER_PERIOD;
		// Mostly one long blackout per cycle, with a short stutter either side.
		!(c < WIRE_DARK[self.tier] || (WIRE_DARK[self.tier] > 0.0 && (c * 23.0).fract() < 0.1 && c > 0.9))
	}

	pub fn tick(
		&mut self,
		dt: f32
	) -> Step {
		self.clock += dt;
		self.left_s -= dt;
		if self.left_s <= 0.0 {
			// Out of time: the round starts again with new colours.
			self.deal();
			return Step::Fail;
		}
		Step::Idle
	}

	pub fn connect(
		&mut self,
		terminal: usize
	) -> Step {
		if terminal >= self.right.len() {
			return Step::Idle;
		}
		if self.right[terminal] == self.target() {
			self.done += 1;
			if self.done == self.left.len() {
				self.round += 1;
				if self.round >= WIRE_ROUNDS[self.tier] {
					return Step::Done;
				}
				self.deal();
			}
			Step::Ok
		} else {
			self.done = 0;
			self.left_s -= WIRE_PENALTY;
			Step::Fail
		}
	}

	pub fn progress(&self) -> f32 {
		let n = self.left.len() as f32;
		(self.round as f32 + self.done as f32 / n) / WIRE_ROUNDS[self.tier] as f32
	}
}

// ---- 3. frequency tuning -----------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Tuning {
	tier:         usize,
	clock:        f32,
	/// The dial, 0..1 (the needle is this plus the tremor).
	pub dial:     f32,
	vel:          f32,
	pub needle:   f32,
	/// Where the band is now.
	pub centre:   f32,
	base:         f32,
	phase:        [f32; 3],
	/// Seconds banked in the band.
	pub progress: f32
}

impl Tuning {
	pub fn new(
		seed: u64,
		tier: usize
	) -> Self {
		let tier = tier.min(TIERS - 1);
		let mut rng = Rng::new(seed);
		let base = 0.35 + rng.f() * 0.4;
		let phase = [rng.f() * 6.28, rng.f() * 6.28, rng.f() * 6.28];
		let mut t = Self {
			tier,
			clock: 0.0,
			dial: 0.1,
			vel: 0.0,
			needle: 0.1,
			centre: base,
			base,
			phase,
			progress: 0.0
		};
		t.place();
		t
	}

	fn place(&mut self) {
		let c = self.clock;
		self.centre = (self.base
			+ TUNE_DRIFT[self.tier] * ((c * 0.45 + self.phase[0]).sin() * 0.7 + (c * 0.9 + self.phase[1]).sin() * 0.3))
			.clamp(0.1, 0.9);
	}

	pub fn band(&self) -> f32 {
		TUNE_BAND[self.tier]
	}

	pub fn in_band(&self) -> bool {
		(self.needle - self.centre).abs() <= self.band() * 0.5
	}

	/// 0..1, how close the needle is: the walkie's pitch rises as you near the signal.
	pub fn closeness(&self) -> f32 {
		(1.0 - (self.needle - self.centre).abs() / (self.band() * 2.0)).clamp(0.0, 1.0)
	}

	/// `hold`: the mouse is down. `guard`: 0..1, how close he is (shakes your hand).
	pub fn tick(
		&mut self,
		dt: f32,
		hold: bool,
		guard: f32
	) -> Step {
		self.clock += dt;
		self.vel += (if hold { TUNE_PUSH } else { -TUNE_FALL }) * dt;
		self.vel -= self.vel * TUNE_DAMP * dt;
		self.dial += self.vel * dt;
		let mut step = Step::Idle;
		if self.dial < 0.0 {
			self.dial = 0.0;
			self.vel = self.vel.max(0.0);
		}
		if self.dial > 1.0 {
			// Wound it off the end: it screams.
			self.dial = 0.45;
			self.vel = 0.0;
			self.progress = (self.progress - 1.0).max(0.0);
			step = Step::Fail;
		}
		self.place();
		let amp = TUNE_TREMOR[self.tier] + TUNE_TREMOR_GUARD * guard.clamp(0.0, 1.0);
		let c = self.clock;
		let shake = (c * 17.0 + self.phase[0]).sin() * 0.5
			+ (c * 31.0 + self.phase[1]).sin() * 0.3
			+ (c * 7.3 + self.phase[2]).sin() * 0.2;
		self.needle = (self.dial + amp * shake).clamp(0.0, 1.0);
		if self.in_band() {
			self.progress += dt;
		} else {
			self.progress = (self.progress - dt * TUNE_LOSS).max(0.0);
		}
		if self.progress >= TUNE_NEED[self.tier] {
			return Step::Done;
		}
		step
	}

	pub fn fraction(&self) -> f32 {
		(self.progress / TUNE_NEED[self.tier]).clamp(0.0, 1.0)
	}
}

// ---- 4. crank ----------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Crank {
	tier:         usize,
	pub progress: f32,
	pub stamina:  f32,
	/// The side tapped last (0 or 1).
	pub last:     Option<usize>
}

impl Crank {
	pub fn new(tier: usize) -> Self {
		Self {
			tier:     tier.min(TIERS - 1),
			progress: 0.0,
			stamina:  1.0,
			last:     None
		}
	}

	/// `seen`: the guard has eyes on you (or is right there).
	pub fn tick(
		&mut self,
		dt: f32,
		seen: bool
	) -> Step {
		let decay = CRANK_DECAY[self.tier] + if seen { CRANK_SEEN_DECAY } else { 0.0 };
		self.progress = (self.progress - decay * dt).max(0.0);
		self.stamina = (self.stamina + CRANK_STAMINA_REGEN * dt).min(1.0);
		Step::Idle
	}

	/// One tap on side 0 or 1: alternate them.
	pub fn tap(
		&mut self,
		side: usize
	) -> Step {
		if self.last == Some(side) {
			self.progress = (self.progress - CRANK_SLIP).max(0.0);
			return Step::Fail;
		}
		self.last = Some(side);
		let k = if self.stamina < CRANK_TIRED { 0.25 } else { 1.0 };
		self.stamina = (self.stamina - CRANK_STAMINA_COST).max(0.0);
		self.progress += CRANK_GAIN[self.tier] * k;
		if self.progress >= 1.0 {
			self.progress = 1.0;
			Step::Done
		} else {
			Step::Ok
		}
	}
}

// ---- one of the four ---------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum Mini {
	Sequence(Sequence),
	Wires(Wires),
	Tuning(Tuning),
	Crank(Crank)
}

impl Mini {
	pub fn new(
		kind: Kind,
		tier: usize,
		seed: u64
	) -> Self {
		match kind {
			Kind::Sequence => Mini::Sequence(Sequence::new(seed, tier)),
			Kind::Wires => Mini::Wires(Wires::new(seed, tier)),
			Kind::Tuning => Mini::Tuning(Tuning::new(seed, tier)),
			Kind::Crank => Mini::Crank(Crank::new(tier))
		}
	}

	pub fn kind(&self) -> Kind {
		match self {
			Mini::Sequence(_) => Kind::Sequence,
			Mini::Wires(_) => Kind::Wires,
			Mini::Tuning(_) => Kind::Tuning,
			Mini::Crank(_) => Kind::Crank
		}
	}

	pub fn progress(&self) -> f32 {
		match self {
			Mini::Sequence(s) => s.progress(),
			Mini::Wires(w) => w.progress(),
			Mini::Tuning(t) => t.fraction(),
			Mini::Crank(c) => c.progress
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Plays a sequence perfectly; returns the steps taken to finish.
	fn solve_sequence(s: &mut Sequence) -> Step {
		while s.playing() {
			s.tick(0.05);
		}
		let mut last = Step::Idle;
		for n in s.pattern().to_vec() {
			last = s.flip(n);
		}
		last
	}

	#[test]
	fn sequence_is_deterministic_and_valid() {
		for tier in 0..TIERS {
			let a = Sequence::new(42, tier);
			let b = Sequence::new(42, tier);
			assert_eq!(a.pattern(), b.pattern());
			assert_eq!(a.pattern().len(), SEQ_LEN[tier]);
			assert!(a.pattern().iter().all(|n| *n < SLOTS));
			assert!(a.pattern().windows(2).all(|w| w[0] != w[1]));
		}
		assert_ne!(Sequence::new(1, 2).pattern(), Sequence::new(2, 2).pattern());
	}

	#[test]
	fn sequence_correct_order_finishes() {
		for tier in 0..TIERS {
			let mut s = Sequence::new(7, tier);
			assert_eq!(solve_sequence(&mut s), Step::Done);
		}
	}

	#[test]
	fn sequence_wrong_flip_trips_and_resets() {
		let mut s = Sequence::new(9, 1);
		while s.playing() {
			s.tick(0.05);
		}
		let p = s.pattern().to_vec();
		assert_eq!(s.flip(p[0]), Step::Ok);
		let wrong = (p[1] + 1) % SLOTS;
		assert_eq!(s.flip(wrong), Step::Fail);
		assert_eq!(s.done, 0);
		assert!(s.playing(), "the pattern replays after a trip");
		assert_eq!(s.trips, 1);
	}

	#[test]
	fn sequence_ignores_flips_while_playing_and_times_out() {
		let mut s = Sequence::new(3, 2);
		assert_eq!(s.flip(0), Step::Idle);
		while s.playing() {
			s.tick(0.05);
		}
		let mut fails = 0;
		for _ in 0..200 {
			if s.tick(0.1) == Step::Fail {
				fails += 1;
				break;
			}
		}
		assert_eq!(fails, 1, "dawdling trips the breaker");
	}

	#[test]
	fn sequence_reshuffles_after_enough_trips() {
		let mut s = Sequence::new(5, 0);
		let first = s.pattern().to_vec();
		for _ in 0..SEQ_TRIPS_RESHUFFLE {
			while s.playing() {
				s.tick(0.05);
			}
			let wrong = (s.pattern()[0] + 1) % SLOTS;
			s.flip(wrong);
		}
		assert_ne!(s.pattern(), first.as_slice());
	}

	#[test]
	fn sequence_frames_show_every_light() {
		let mut s = Sequence::new(11, 3);
		let mut seen = Vec::new();
		while s.playing() {
			if let Some(l) = s.frame().lit {
				if seen.last() != Some(&l) {
					seen.push(l);
				}
			}
			s.tick(0.01);
		}
		assert_eq!(seen, s.pattern());
	}

	#[test]
	fn wires_every_terminal_has_one_colour() {
		for tier in 0..TIERS {
			let w = Wires::new(21, tier);
			assert_eq!(w.left.len(), WIRE_COUNT[tier]);
			let mut l = w.left.clone();
			let mut r = w.right.clone();
			l.sort();
			r.sort();
			assert_eq!(l, r);
			assert_ne!(w.left, w.right);
		}
	}

	#[test]
	fn wires_solved_by_matching_colours() {
		for tier in 0..TIERS {
			let mut w = Wires::new(5, tier);
			let mut last = Step::Idle;
			let mut guard = 0;
			while last != Step::Done && guard < 100 {
				last = w.connect(w.answer());
				guard += 1;
			}
			assert_eq!(last, Step::Done, "tier {tier}");
		}
	}

	#[test]
	fn wires_wrong_terminal_costs_time_and_progress() {
		let mut w = Wires::new(8, 1);
		assert_eq!(w.connect(w.answer()), Step::Ok);
		assert_eq!(w.done, 1);
		let before = w.left_s;
		let wrong = (w.answer() + 1) % w.right.len();
		assert_eq!(w.connect(wrong), Step::Fail);
		assert_eq!(w.done, 0);
		assert!((before - w.left_s - WIRE_PENALTY).abs() < 1e-4);
	}

	#[test]
	fn wires_clock_runs_out() {
		let mut w = Wires::new(2, 3);
		let mut fail = false;
		for _ in 0..1000 {
			if w.tick(0.05) == Step::Fail {
				fail = true;
				break;
			}
		}
		assert!(fail);
		assert_eq!(w.done, 0);
	}

	#[test]
	fn wires_flicker_blacks_out_only_on_hard_tiers() {
		let dark = |tier: usize| {
			let mut w = Wires::new(3, tier);
			let mut n = 0;
			for _ in 0..1000 {
				w.tick(0.01);
				if !w.lit() {
					n += 1;
				}
			}
			n
		};
		assert_eq!(dark(0), 0);
		assert!(dark(3) > dark(1));
	}

	/// A player who pushes the dial toward the band like a thermostat.
	fn tune_bot(
		t: &mut Tuning,
		guard: f32,
		secs: f32
	) -> Step {
		let mut s = Step::Idle;
		let dt = 1.0 / 60.0;
		for _ in 0..(secs / dt) as usize {
			// Aim a little ahead of where the band is, allowing for the dial's speed.
			let hold = t.dial + t.vel * 0.25 < t.centre;
			s = t.tick(dt, hold, guard);
			if s == Step::Done {
				break;
			}
		}
		s
	}

	#[test]
	fn tuning_skilled_play_finishes_easy_tiers() {
		for tier in 0..2 {
			let mut t = Tuning::new(4, tier);
			assert_eq!(tune_bot(&mut t, 0.0, 60.0), Step::Done, "tier {tier}");
		}
	}

	#[test]
	fn tuning_idle_never_finishes_and_tolerance_is_the_band() {
		let mut t = Tuning::new(4, 0);
		for _ in 0..6000 {
			assert_ne!(t.tick(0.01, false, 0.0), Step::Done);
		}
		// Dead centre is in; a band width away is out.
		let mut t = Tuning::new(6, 1);
		t.needle = t.centre;
		assert!(t.in_band());
		t.needle = t.centre + t.band() * 0.6;
		assert!(!t.in_band());
		t.needle = t.centre + t.band() * 0.45;
		assert!(t.in_band());
	}

	#[test]
	fn tuning_guard_close_shakes_the_hand() {
		let spread = |guard: f32| {
			let mut t = Tuning::new(1, 1);
			let (mut lo, mut hi) = (1.0f32, 0.0f32);
			for _ in 0..600 {
				t.tick(0.01, false, guard);
				// Dial is pinned at 0 with no hold, so the needle swing is pure tremor.
				lo = lo.min(t.needle - t.dial);
				hi = hi.max(t.needle - t.dial);
			}
			hi - lo
		};
		assert!(spread(1.0) > spread(0.0) * 1.5);
	}

	#[test]
	fn tuning_overload_fails_and_resets_the_dial() {
		let mut t = Tuning::new(2, 0);
		let mut failed = false;
		for _ in 0..1000 {
			if t.tick(0.01, true, 0.0) == Step::Fail {
				failed = true;
				break;
			}
		}
		assert!(failed);
		assert!(t.dial < 1.0);
	}

	#[test]
	fn tuning_progress_decays_out_of_band() {
		let mut t = Tuning::new(4, 1);
		t.progress = 2.0;
		t.dial = 0.0;
		t.needle = 0.0;
		t.tick(0.5, false, 0.0);
		assert!(t.progress < 2.0);
	}

	/// Taps at `rate` per second, alternating, for up to `secs`; the guard sees you if `seen`.
	fn crank_bot(
		tier: usize,
		rate: f32,
		seen: bool,
		secs: f32
	) -> (bool, f32) {
		let mut c = Crank::new(tier);
		let dt = 1.0 / 120.0;
		let mut next = 0.0;
		let mut side = 0;
		let mut t = 0.0;
		while t < secs {
			c.tick(dt, seen);
			if t >= next {
				if c.tap(side) == Step::Done {
					return (true, t);
				}
				side = 1 - side;
				next += 1.0 / rate;
			}
			t += dt;
		}
		(false, c.progress)
	}

	#[test]
	fn crank_steady_rhythm_finishes_every_tier() {
		for tier in 0..TIERS {
			let (done, t) = crank_bot(tier, 4.0, false, 120.0);
			assert!(done, "tier {tier} at 4 taps/s");
			assert!(t < 80.0, "tier {tier} took {t}");
		}
	}

	#[test]
	fn crank_longest_on_the_hardest_tier() {
		let t0 = crank_bot(0, 4.0, false, 120.0).1;
		let t3 = crank_bot(3, 4.0, false, 120.0).1;
		assert!(t3 > t0 * 2.0, "{t3} vs {t0}");
	}

	#[test]
	fn crank_idle_decays_to_nothing_and_sight_makes_it_worse() {
		let mut c = Crank::new(2);
		c.progress = 0.5;
		for _ in 0..100 {
			c.tick(0.1, false);
		}
		assert_eq!(c.progress, 0.0);
		let mut a = Crank::new(2);
		let mut b = Crank::new(2);
		a.progress = 0.8;
		b.progress = 0.8;
		a.tick(1.0, false);
		b.tick(1.0, true);
		assert!(b.progress < a.progress - 0.05);
	}

	#[test]
	fn crank_seen_by_guard_stalls_a_steady_player() {
		let (done, _) = crank_bot(2, 4.0, true, 120.0);
		assert!(!done, "a steady pace can't beat the decay under his eyes");
	}

	#[test]
	fn crank_same_side_slips_and_mashing_tires() {
		let mut c = Crank::new(1);
		assert_eq!(c.tap(0), Step::Ok);
		let p = c.progress;
		assert_eq!(c.tap(0), Step::Fail);
		assert!(c.progress < p);
		// Alternating flat out burns the stamina.
		let mut m = Crank::new(1);
		for i in 0..30 {
			m.tap(i % 2);
		}
		assert!(m.stamina < CRANK_TIRED + 0.01);
		let gained = m.progress;
		let before = m.progress;
		m.tap(0);
		m.tap(1);
		assert!(
			m.progress - before < CRANK_GAIN[1] * 2.0 * 0.5,
			"tired taps are weak ({gained})"
		);
	}

	#[test]
	fn stages_follow_the_count() {
		assert_eq!(stage(0, 5), Stage::Dark);
		assert_eq!(stage(1, 5), Stage::Partial);
		assert_eq!(stage(2, 5), Stage::Partial);
		assert_eq!(stage(3, 5), Stage::Mains);
		assert_eq!(stage(5, 5), Stage::Full);
		assert_eq!(stage(0, 0), Stage::Dark);
	}

	#[test]
	fn fail_noise_stays_in_the_audio_band() {
		for t in 0..TIERS {
			let r = fail_noise(t);
			assert!((19.0..19.5).contains(&r));
		}
	}

	#[test]
	fn mini_dispatch() {
		for (k, tier) in [
			(Kind::Sequence, 0),
			(Kind::Wires, 1),
			(Kind::Tuning, 2),
			(Kind::Crank, 3)
		] {
			let m = Mini::new(k, tier, 1);
			assert_eq!(m.kind(), k);
			assert_eq!(m.progress(), 0.0);
		}
	}
}
