//! Dread: how frightening a guard is to the player standing near him, and when the
//! building should do something unsettling. Pure logic (no Bevy ECS), so the
//! curves and the scheduler unit-test without a window; `dread_fx.rs` plays them.
//!
//! * `proximity`   0..1 from how far the nearest guard is and whether he sees you
//! * `Smoother`    rises quickly, falls slowly: relief takes a while
//! * `Look`        what the screen, the sound and the torch do at a level of dread
//! * `Scheduler`   long quiet stretches, a stalking mode with a hidden tell, then a
//!                 sudden burst: decides which cue happens when
//!
//! Co-op: dread is per local player (each machine runs its own scheduler on its own
//! player), so a teammate's guard does not frighten you.

use crate::textures::Rng;

// ---- tunables --------------------------------------------------------------------------

/// Dread starts this far from a guard (m)...
pub const RANGE_M: f32 = 12.0;
/// ...and is at its fullest this close (m).
pub const CLOSE_M: f32 = 2.5;
/// Out of his sight (a wall between) dread is this share of what it would be.
pub const UNSEEN_SHARE: f32 = 0.55;
/// Added when he has eyes on you.
pub const SEEN_BONUS: f32 = 0.25;
/// Per second: how fast dread rises, and how slowly it ebbs.
pub const RISE_RATE: f32 = 1.6;
pub const FALL_RATE: f32 = 0.30;
/// Heart rate (beats a minute) at none and at full dread.
pub const BPM: (f32, f32) = (62.0, 150.0);
/// Phase lengths (s): (min, max).
pub const QUIET_SECS: (f32, f32) = (40.0, 90.0);
pub const STALK_SECS: (f32, f32) = (25.0, 45.0);
pub const BURST_SECS: (f32, f32) = (6.0, 12.0);
/// Mean seconds between cues in each phase.
pub const QUIET_EVERY: f32 = 35.0;
pub const STALK_EVERY: f32 = 9.0;
pub const BURST_EVERY: f32 = 2.5;
/// A burst follows a stalk this often.
pub const BURST_CHANCE: f32 = 0.6;
/// The tell (a torch flicker) comes this long (s) before a stalking scare: (min, max).
pub const TELL_LEAD: (f32, f32) = (1.6, 2.6);
/// A guard must be nearer than this (m) for the cues that need one close by.
pub const CUE_RANGE_M: f32 = 40.0;
/// A growl needs at least this much dread.
pub const GROWL_DREAD: f32 = 0.7;

pub fn smoothstep(
	a: f32,
	b: f32,
	x: f32
) -> f32 {
	let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

/// Dread (0..1) from the nearest guard: `dist` in metres, `seen` he has eyes on you,
/// `los` there is open air between you (so you could be seen).
pub fn proximity(
	dist: f32,
	seen: bool,
	los: bool
) -> f32 {
	let near = smoothstep(RANGE_M, CLOSE_M, dist);
	let d = if seen {
		near + SEEN_BONUS * smoothstep(RANGE_M * 2.0, CLOSE_M, dist)
	} else if los {
		near
	} else {
		near * UNSEEN_SHARE
	};
	d.clamp(0.0, 1.0)
}

/// Dread eases up quickly and down slowly.
#[derive(Clone, Copy, Debug, Default)]
pub struct Smoother(pub f32);

impl Smoother {
	pub fn step(
		&mut self,
		target: f32,
		dt: f32
	) -> f32 {
		let rate = if target > self.0 { RISE_RATE } else { FALL_RATE };
		let d = target - self.0;
		self.0 += d.signum() * (rate * dt).min(d.abs());
		self.0
	}
}

/// What dread does to the senses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
	/// Heartbeat loudness, beats a minute.
	pub heart:    f32,
	pub bpm:      f32,
	pub breath:   f32,
	pub tinnitus: f32,
	pub growl:    f32,
	/// Screen-edge darkening (alpha of the tunnel) and the grey wash.
	pub tunnel:   f32,
	pub desat:    f32
}

pub fn look(d: f32) -> Look {
	let d = d.clamp(0.0, 1.0);
	Look {
		heart:    smoothstep(0.08, 0.7, d) * 0.9,
		bpm:      BPM.0 + (BPM.1 - BPM.0) * d,
		breath:   smoothstep(0.25, 0.85, d) * 0.7,
		tinnitus: smoothstep(0.5, 1.0, d) * 0.35,
		growl:    smoothstep(GROWL_DREAD, 1.0, d) * 0.8,
		tunnel:   0.6 * d.powf(1.3),
		desat:    0.30 * d
	}
}

/// Multiplier on the torch's brightness: it dims as the guard nears, and stutters
/// (more when he sees you). `t` is the clock, `tell` a seconds-left of a hidden-tell flicker.
pub fn torch(
	d: f32,
	seen: bool,
	t: f32,
	tell: f32
) -> f32 {
	let dim = 1.0 - 0.4 * smoothstep(0.1, 1.0, d);
	// Cheap deterministic stutter: a hash of a fast clock.
	let slot = (t * 14.0).floor();
	let h = ((slot * 12.9898).sin() * 43758.547).fract().abs();
	let chance = smoothstep(0.3, 1.0, d) * if seen { 0.5 } else { 0.25 };
	let out = if h < chance { 0.12 } else { 1.0 };
	// The tell: a deliberate double flicker.
	let tell_dim = if tell > 0.0 {
		let k = (t * 22.0).sin();
		if k > 0.2 {
			0.1
		} else {
			0.8
		}
	} else {
		1.0
	};
	(dim * out * tell_dim).clamp(0.0, 1.0)
}

// ---- the scheduler ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
	Quiet,
	/// Something is following, at a distance, in the dark.
	Stalking,
	/// Sudden: everything at once.
	Burst
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
	/// Keys rattling on a belt.
	Keys,
	/// A door slamming, far off.
	DoorSlam,
	/// Your name, whispered.
	Whisper,
	/// Something dragged along the floor.
	Drag,
	/// Wet breath, close.
	WetBreath,
	/// A low growl.
	Growl,
	/// His voice on the walkie, wrong.
	WalkieMimic,
	/// A figure standing at the end of the corridor, in the beam, then gone.
	Doorway,
	/// Your footsteps, a moment late, that stop when you stop.
	Follow,
	/// The hidden tell: the torch flickers. A scare follows.
	Tell,
	/// He stops and tilts his head.
	Tilt
}

/// What the scheduler knows about the player's surroundings.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
	pub dread:   f32,
	/// Distance (m) to the nearest guard; `f32::INFINITY` when there is none.
	pub nearest: f32,
	pub seen:    bool,
	pub chasing: bool
}

pub struct Scheduler {
	pub phase: Phase,
	left:      f32,
	next:      f32,
	rng:       Rng,
	/// A scare waiting on its tell: (seconds left, which).
	pending:   Option<(f32, Cue)>
}

impl Scheduler {
	pub fn new(seed: u64) -> Self {
		let mut rng = Rng::new(seed ^ 0xD4EA_D000);
		let left = rng.range(QUIET_SECS.0, QUIET_SECS.1) * 0.5;
		let next = QUIET_EVERY * rng.range(0.5, 1.5);
		Self {
			phase: Phase::Quiet,
			left,
			next,
			rng,
			pending: None
		}
	}

	fn every(&self) -> f32 {
		match self.phase {
			Phase::Quiet => QUIET_EVERY,
			Phase::Stalking => STALK_EVERY,
			Phase::Burst => BURST_EVERY
		}
	}

	fn enter(
		&mut self,
		p: Phase
	) {
		self.phase = p;
		let (a, b) = match p {
			Phase::Quiet => QUIET_SECS,
			Phase::Stalking => STALK_SECS,
			Phase::Burst => BURST_SECS
		};
		self.left = self.rng.range(a, b);
		self.next = self.every() * self.rng.range(0.4, 1.3);
	}

	/// Cues the situation allows in this phase.
	fn menu(
		&self,
		c: &Ctx
	) -> Vec<Cue> {
		let near = c.nearest < CUE_RANGE_M;
		let mut v = Vec::new();
		match self.phase {
			Phase::Quiet => {
				v.push(Cue::DoorSlam);
				v.push(Cue::Drag);
				if near {
					v.push(Cue::Keys);
				}
			}
			Phase::Stalking => {
				if near {
					v.extend([
						Cue::Whisper,
						Cue::Doorway,
						Cue::Follow,
						Cue::WalkieMimic,
						Cue::Keys,
						Cue::Tilt
					]);
				}
				v.push(Cue::Drag);
			}
			Phase::Burst => {
				if near {
					v.extend([Cue::Keys, Cue::WetBreath, Cue::Whisper, Cue::Drag, Cue::DoorSlam]);
					if c.dread >= GROWL_DREAD {
						v.push(Cue::Growl);
					}
				}
			}
		}
		v
	}

	/// Whether a cue is one of the scares the tell announces.
	fn is_scare(cue: Cue) -> bool {
		matches!(cue, Cue::Whisper | Cue::Doorway | Cue::WalkieMimic | Cue::Follow)
	}

	/// Seconds left on the tell flicker, if one is on (for the torch).
	pub fn tell_left(&self) -> f32 {
		self.pending.map(|(t, _)| t).unwrap_or(0.0)
	}

	/// Advance by `dt`: the cues that happen now. While being chased the scheduler holds
	/// (the chase is scary enough); with no guard about nothing happens at all.
	pub fn tick(
		&mut self,
		dt: f32,
		c: &Ctx
	) -> Vec<Cue> {
		let mut out = Vec::new();
		if !c.nearest.is_finite() || c.chasing {
			self.pending = None;
			return out;
		}
		if let Some((left, cue)) = &mut self.pending {
			*left -= dt;
			if *left <= 0.0 {
				out.push(*cue);
				self.pending = None;
			}
		}
		self.left -= dt;
		if self.left <= 0.0 {
			let next = match self.phase {
				Phase::Quiet => Phase::Stalking,
				Phase::Stalking if self.rng.chance(BURST_CHANCE) => Phase::Burst,
				_ => Phase::Quiet
			};
			self.enter(next);
		}
		self.next -= dt;
		if self.next <= 0.0 {
			self.next = self.every() * self.rng.range(0.6, 1.4);
			let menu = self.menu(c);
			if !menu.is_empty() && self.pending.is_none() {
				let cue = menu[self.rng.below(menu.len())];
				if self.phase == Phase::Stalking && Self::is_scare(cue) {
					// Tell first, scare after.
					out.push(Cue::Tell);
					self.pending = Some((self.rng.range(TELL_LEAD.0, TELL_LEAD.1), cue));
				} else {
					out.push(cue);
				}
			}
		}
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn ctx(
		dread: f32,
		nearest: f32
	) -> Ctx {
		Ctx {
			dread,
			nearest,
			seen: false,
			chasing: false
		}
	}

	fn run(
		seed: u64,
		secs: f32,
		c: Ctx
	) -> Vec<(f32, Cue, Phase)> {
		let mut s = Scheduler::new(seed);
		let mut out = Vec::new();
		let mut t = 0.0;
		while t < secs {
			let phase = s.phase;
			for cue in s.tick(0.1, &c) {
				out.push((t, cue, phase));
			}
			t += 0.1;
		}
		out
	}

	#[test]
	fn proximity_rises_as_he_nears_and_is_bounded() {
		let mut last = -1.0;
		for i in 0..=100 {
			let d = 30.0 - i as f32 * 0.3;
			let p = proximity(d.max(0.1), false, true);
			assert!((0.0..=1.0).contains(&p));
			assert!(p >= last - 1e-6, "monotone at {d}");
			last = p;
		}
		assert_eq!(proximity(RANGE_M + 1.0, false, true), 0.0);
		assert!(proximity(CLOSE_M, false, true) > 0.99);
	}

	#[test]
	fn being_seen_is_worse_and_a_wall_is_better() {
		for d in [3.0, 6.0, 10.0] {
			assert!(proximity(d, true, true) > proximity(d, false, true));
			assert!(proximity(d, false, true) > proximity(d, false, false));
		}
		// Seen from further than the range still unsettles a little.
		assert!(proximity(RANGE_M + 5.0, true, true) > 0.0);
		assert!(proximity(5.0, true, true) <= 1.0);
	}

	#[test]
	fn dread_rises_fast_and_falls_slow() {
		let mut up = Smoother::default();
		for _ in 0..10 {
			up.step(1.0, 0.1);
		}
		let risen = up.0;
		let mut down = Smoother(1.0);
		for _ in 0..10 {
			down.step(0.0, 0.1);
		}
		assert!(risen > 0.9);
		assert!(1.0 - down.0 < risen, "falls slower than it rises");
		assert!(down.0 > 0.6);
	}

	#[test]
	fn the_senses_scale_with_dread() {
		let (a, b) = (look(0.1), look(0.9));
		assert!(b.heart > a.heart && b.bpm > a.bpm && b.breath > a.breath);
		assert!(b.tunnel > a.tunnel && b.desat > a.desat);
		assert_eq!(look(0.0).tinnitus, 0.0);
		assert_eq!(look(0.5).growl, 0.0, "no growl before it gets close");
		assert!(look(1.0).growl > 0.5);
		assert!((look(0.0).bpm - BPM.0).abs() < 1e-3 && (look(1.0).bpm - BPM.1).abs() < 1e-3);
	}

	#[test]
	fn the_torch_dims_stutters_more_when_seen_and_stays_in_range() {
		assert_eq!(torch(0.0, false, 1.0, 0.0), 1.0);
		let mut dips_seen = 0;
		let mut dips_unseen = 0;
		for i in 0..2000 {
			let t = i as f32 * 0.037;
			let (a, b) = (torch(0.9, true, t, 0.0), torch(0.9, false, t, 0.0));
			assert!((0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b));
			dips_seen += (a < 0.2) as u32;
			dips_unseen += (b < 0.2) as u32;
		}
		assert!(dips_seen > dips_unseen && dips_unseen > 0);
		assert!(torch(1.0, false, 0.05, 0.0) <= 0.7);
		// The tell dips it hard at calm.
		let tell: f32 = (0..100)
			.map(|i| torch(0.0, false, i as f32 * 0.01, 1.0))
			.fold(1.0, f32::min);
		assert!(tell < 0.2);
	}

	#[test]
	fn the_scheduler_is_deterministic() {
		let c = ctx(0.2, 20.0);
		assert_eq!(run(5, 400.0, c), run(5, 400.0, c));
		assert_ne!(run(5, 400.0, c), run(6, 400.0, c));
	}

	#[test]
	fn nothing_happens_with_no_guard_or_while_being_chased() {
		assert!(run(1, 600.0, ctx(0.0, f32::INFINITY)).is_empty());
		let chasing = Ctx {
			chasing: true,
			..ctx(0.9, 5.0)
		};
		assert!(run(1, 600.0, chasing).is_empty());
	}

	#[test]
	fn quiet_stretches_are_long_and_sparse() {
		let ev = run(3, 900.0, ctx(0.1, 20.0));
		let mut quiet_cues = 0;
		let mut quiet_secs = 0.0;
		for (_, _, p) in &ev {
			if *p == Phase::Quiet {
				quiet_cues += 1;
			}
		}
		// Time spent in quiet: re-run and measure.
		let mut s = Scheduler::new(3);
		for _ in 0..9000 {
			if s.phase == Phase::Quiet {
				quiet_secs += 0.1;
			}
			s.tick(0.1, &ctx(0.1, 20.0));
		}
		assert!(quiet_secs > 300.0, "{quiet_secs}");
		assert!(
			(quiet_cues as f32) < quiet_secs / 15.0 + 2.0,
			"{quiet_cues} cues in {quiet_secs}s of quiet"
		);
	}

	#[test]
	fn the_whole_cycle_happens_and_bursts_are_dense() {
		let c = ctx(0.5, 15.0);
		let mut s = Scheduler::new(8);
		let mut seen_phase = [false; 3];
		let mut burst_cues = 0;
		let mut burst_secs = 0.0;
		for _ in 0..20000 {
			seen_phase[match s.phase {
				Phase::Quiet => 0,
				Phase::Stalking => 1,
				Phase::Burst => 2
			}] = true;
			let in_burst = s.phase == Phase::Burst;
			let n = s.tick(0.1, &c).len();
			if in_burst {
				burst_cues += n;
				burst_secs += 0.1;
			}
		}
		assert!(seen_phase.iter().all(|p| *p));
		assert!(burst_secs > 30.0);
		assert!(
			burst_cues as f32 / burst_secs > 1.0 / (BURST_EVERY * 2.5),
			"{burst_cues} in {burst_secs}"
		);
	}

	#[test]
	fn stalking_scares_are_announced_by_a_tell() {
		let c = ctx(0.3, 15.0);
		let ev = run(11, 3000.0, c);
		let mut scares = 0;
		for (i, (t, cue, phase)) in ev.iter().enumerate() {
			if Scheduler::is_scare(*cue) && *phase == Phase::Stalking {
				scares += 1;
				let tell = ev[..i].iter().rev().find(|(_, c, _)| *c == Cue::Tell);
				let (tt, _, _) = tell.expect("a tell before every stalking scare");
				let lead = t - tt;
				assert!(lead > TELL_LEAD.0 - 0.2 && lead < TELL_LEAD.1 + 0.3, "lead {lead}");
			}
		}
		assert!(scares > 5, "{scares}");
	}

	#[test]
	fn growls_need_dread_and_a_guard_in_range() {
		let low = run(2, 4000.0, ctx(0.3, 10.0));
		assert!(!low.iter().any(|(_, c, _)| *c == Cue::Growl));
		let high = run(2, 4000.0, ctx(0.95, 10.0));
		assert!(high.iter().any(|(_, c, _)| *c == Cue::Growl));
		let far = run(2, 4000.0, ctx(0.95, 200.0));
		assert!(!far
			.iter()
			.any(|(_, c, _)| matches!(*c, Cue::Growl | Cue::Whisper | Cue::Doorway | Cue::Keys)));
	}
}
