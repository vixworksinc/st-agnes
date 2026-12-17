//! The barricade: haul furniture along the floor into the gaps in front of the door
//! while he pounds on it. Each piece has mass: heavy ones are slow to start and slow
//! to stop. Set a piece down inside its gap, at rest, and it holds; every pound on
//! the door can shove the set pieces out of place again. Pure logic.

use super::Step;
use super::machine::Dice;

/// Length of the floor track (m).
pub const TRACK: f32 = 6.0;
/// How near the gap a piece has to rest to count (m).
pub const TOL: f32 = 0.3;
/// The most speed a piece can still have when it is set down (m/s).
pub const REST_SPEED: f32 = 0.5;
pub const PULL_FORCE: f32 = 9.0;
/// Seconds between pounds on the door.
pub const KNOCK_SECS: f32 = 5.0;

#[derive(Clone, Debug)]
pub struct Piece {
	pub name:   &'static str,
	pub mass:   f32,
	pub x:      f32,
	pub v:      f32,
	pub target: f32,
	pub placed: bool
}

#[derive(Clone, Debug)]
pub struct Barricade {
	pub pieces:  Vec<Piece>,
	/// The piece being hauled.
	pub cur:     usize,
	pub knock:   f32,
	/// How battered the door is, 0..1. At 1 it splinters (a Fail) and recovers to a little less.
	pub door:    f32,
	rng:         Dice
}

impl Barricade {
	pub fn new(seed: u64) -> Self {
		let mut rng = Dice::new(seed ^ 0xBA22);
		let mut targets = [1.0, 2.6, 4.2, 5.4];
		for i in (1..targets.len()).rev() {
			targets.swap(i, rng.below(i + 1));
		}
		let kit = [("filing cabinet", 3.0), ("wardrobe", 5.0), ("desk", 4.0)];
		let pieces = kit
			.iter()
			.enumerate()
			.map(|(i, (name, mass))| Piece {
				name,
				mass: *mass,
				x: 0.3,
				v: 0.0,
				target: targets[i],
				placed: false
			})
			.collect();
		Self {
			pieces,
			cur: 0,
			knock: KNOCK_SECS,
			door: 0.0,
			rng
		}
	}

	pub fn placed(&self) -> usize {
		self.pieces.iter().filter(|p| p.placed).count()
	}

	/// Haul along the floor: `pull` is -1, 0 or 1.
	pub fn tick(
		&mut self,
		dt: f32,
		pull: f32
	) -> Step {
		let mut step = Step::Idle;
		if let Some(p) = self.pieces.get_mut(self.cur) {
			p.v += pull.clamp(-1.0, 1.0) * PULL_FORCE / p.mass * dt;
			// Friction: heavier things keep sliding a little longer.
			p.v *= (-(2.2 + 3.0 / p.mass) * dt).exp();
			p.x += p.v * dt;
			if p.x < 0.0 || p.x > TRACK {
				p.x = p.x.clamp(0.0, TRACK);
				p.v = -p.v * 0.2;
			}
		}
		self.knock -= dt;
		if self.knock <= 0.0 {
			self.knock = KNOCK_SECS;
			self.door += 0.25;
			// Each pound shoves the set pieces (the nearer the door, the harder).
			for p in self.pieces.iter_mut().filter(|p| p.placed) {
				let shove = self.rng.range(-0.28, 0.28);
				p.x = (p.x + shove).clamp(0.0, TRACK);
				if (p.x - p.target).abs() > TOL {
					p.placed = false;
				}
			}
			// The first loose piece to be shoved out is the one to haul again.
			if let Some(i) = self.pieces.iter().position(|p| !p.placed) {
				self.cur = self.cur.min(i);
			}
		}
		if self.door >= 1.0 {
			self.door = 0.6;
			step = Step::Fail;
		}
		step
	}

	/// Let go of the piece: it holds if it is in its gap and nearly at rest.
	pub fn set_down(&mut self) -> Step {
		let Some(p) = self.pieces.get_mut(self.cur) else {
			return Step::Idle;
		};
		if (p.x - p.target).abs() <= TOL && p.v.abs() <= REST_SPEED {
			p.placed = true;
			p.v = 0.0;
			p.x = p.x * 0.5 + p.target * 0.5;
			if self.pieces.iter().all(|p| p.placed) {
				return Step::Done;
			}
			if let Some(i) = self.pieces.iter().position(|p| !p.placed) {
				self.cur = i;
			}
			Step::Ok
		} else {
			// Dropped in the wrong place: a crash.
			Step::Fail
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Haul the current piece into its gap with a simple controller, then set it down.
	fn place_current(b: &mut Barricade) -> Step {
		for _ in 0..4000 {
			let p = &b.pieces[b.cur];
			let err = p.target - p.x;
			// Brake early: aim to arrive slowly.
			let pull = if err.abs() < TOL * 0.6 && p.v.abs() < 0.3 {
				0.0
			} else if err * p.v < 0.0 || p.v.abs() > err.abs() * 2.5 {
				-p.v.signum()
			} else {
				err.signum()
			};
			b.tick(0.01, pull);
			let p = &b.pieces[b.cur];
			if (p.x - p.target).abs() <= TOL && p.v.abs() <= REST_SPEED {
				return b.set_down();
			}
		}
		Step::Idle
	}

	#[test]
	fn heavier_pieces_accelerate_slower() {
		let mut b = Barricade::new(1);
		b.cur = 0;
		let (mut light, mut heavy) = (b.clone(), b.clone());
		light.pieces[0].mass = 2.0;
		heavy.pieces[0].mass = 6.0;
		for _ in 0..50 {
			light.tick(0.01, 1.0);
			heavy.tick(0.01, 1.0);
		}
		assert!(light.pieces[0].v > heavy.pieces[0].v * 2.0);
	}

	#[test]
	fn friction_brings_a_loose_piece_to_rest() {
		let mut b = Barricade::new(2);
		b.knock = 1e9;
		for _ in 0..50 {
			b.tick(0.01, 1.0);
		}
		for _ in 0..800 {
			b.tick(0.01, 0.0);
		}
		assert!(b.pieces[0].v.abs() < 0.05);
	}

	#[test]
	fn placing_every_piece_wins() {
		let mut b = Barricade::new(7);
		b.knock = 1e9;
		let mut last = Step::Idle;
		for _ in 0..3 {
			last = place_current(&mut b);
		}
		assert_eq!(last, Step::Done);
		assert_eq!(b.placed(), 3);
	}

	#[test]
	fn setting_down_outside_the_gap_is_a_crash_and_does_not_place() {
		let mut b = Barricade::new(3);
		b.pieces[0].x = (b.pieces[0].target + 2.0).min(TRACK);
		if (b.pieces[0].x - b.pieces[0].target).abs() <= TOL {
			b.pieces[0].x = 0.0;
		}
		b.pieces[0].v = 0.0;
		assert_eq!(b.set_down(), Step::Fail);
		assert_eq!(b.placed(), 0);
	}

	#[test]
	fn a_piece_still_sliding_does_not_hold() {
		let mut b = Barricade::new(3);
		b.pieces[0].x = b.pieces[0].target;
		b.pieces[0].v = 3.0;
		assert_eq!(b.set_down(), Step::Fail);
	}

	#[test]
	fn pounding_shoves_set_pieces_and_eventually_splinters_the_door() {
		let mut b = Barricade::new(9);
		b.pieces[0].placed = true;
		b.pieces[0].x = b.pieces[0].target;
		let mut fails = 0;
		let mut unplaced = false;
		for _ in 0..(60.0 / 0.05) as usize {
			if b.tick(0.05, 0.0) == Step::Fail {
				fails += 1;
			}
			unplaced |= !b.pieces[0].placed;
		}
		assert!(fails >= 2, "{fails}");
		assert!(unplaced, "a shove knocks a piece out of its gap sometimes");
		assert!(b.door < 1.0, "the door recovers instead of staying broken");
	}
}
