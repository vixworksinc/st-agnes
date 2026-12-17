//! Source-style acceleration, shared by the player's movement (player/movement.rs)
//! and the bunny-hopping wardens of the backrooms (backrooms/guards.rs).
//!
//! Everything here is pure maths (no Bevy ECS, no world), so the rules unit-test on
//! their own: the two accelerate functions, and `Hopper`, the leap-and-strafe state
//! machine a warden uses while he has eyes on you.
//!
//! The wardens that hop are a minority, chosen deterministically per guard
//! (`is_bhopper`). A hopper leaps the moment he lands, air-strafes to gain speed and
//! to turn, and tops out at `MAX_SPEED`: faster than your sprint but not by much, and
//! every wall, tight turn or broken line of sight bleeds the speed off again.

use bevy::prelude::*;

/// Ground acceleration toward `wish_speed` along `wish_dir` (Source's `PM_Accelerate`).
pub fn ground_accel(
	vel: Vec3,
	wish_dir: Vec3,
	wish_speed: f32,
	accel: f32,
	dt: f32
) -> Vec3 {
	let add = wish_speed - vel.dot(wish_dir);
	if add > 0.0 {
		let a = (accel * dt * wish_speed).min(add);
		vel + wish_dir * a
	} else {
		vel
	}
}

/// Air acceleration: the wished speed is capped at `air_max`, so you can strafe and
/// turn but gain nothing flying straight (`PM_AirAccelerate`).
pub fn air_accel(
	vel: Vec3,
	wish_dir: Vec3,
	wish_speed: f32,
	accel: f32,
	air_max: f32,
	dt: f32
) -> Vec3 {
	let add = wish_speed.min(air_max) - vel.dot(wish_dir);
	if add > 0.0 {
		let a = (accel * dt * wish_speed).min(add);
		vel + wish_dir * a
	} else {
		vel
	}
}

// ---- the hopping warden ------------------------------------------------------------------

/// Where on the backrooms' guards the hop gene lands: about 28 in 100.
pub const BHOPPER_PERCENT: u64 = 28;
/// A flat-out run on the ground (m/s): where a chase starts from.
pub const BASE_SPEED: f32 = 5.2;
/// The most a hopper ever manages (m/s). Your sprint is about 7.8.
pub const MAX_SPEED: f32 = 8.5;
pub const JUMP_SPEED: f32 = 5.6;
pub const GRAVITY: f32 = 20.32;
/// Air acceleration, softer than the player's so a hopper takes several hops to get going.
pub const HOP_AIR_ACCEL: f32 = 6.0;
pub const HOP_AIR_MAX: f32 = 0.762;
pub const HOP_GROUND_ACCEL: f32 = 10.0;
/// Ground friction while braking (corners, lost sight, dead ends).
pub const BRAKE_FRICTION: f32 = 5.0;
/// Friction during the stutter between pairs of hops.
pub const REST_FRICTION: f32 = 0.3;
/// A hopper rests a moment after every this-many hops: thud-thud, pause.
pub const HOPS_PER_BEAT: u32 = 2;
pub const REST_SECS: f32 = 0.14;
/// He will not leap with less than this much room (m) plus half a second's run ahead.
pub const OPEN_MIN: f32 = 2.5;
/// More than this turn (radians) between where he is going and where he wants to
/// go, and he plants his feet instead of hopping.
pub const MAX_TURN: f32 = 1.0;
/// How much room (m/s) he leaves under the air cap each tick: the wish is aimed so that
/// exactly this much is gained along it. Bigger is faster and weaves harder.
const STRAFE_ADD: f32 = 0.28;
/// How fast speed bleeds away while he cannot see you (1/s).
pub const SHED_RATE: f32 = 3.0;
/// A wall costs the speed into it, and this fraction of the rest.
pub const WALL_KEEP: f32 = 0.92;

/// Whether guard number `id` of a level seeded `seed` is a hopper (stable across runs).
pub fn is_bhopper(
	seed: u64,
	id: usize
) -> bool {
	let mut h = seed ^ (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
	h ^= h >> 33;
	h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
	h ^= h >> 33;
	h % 100 < BHOPPER_PERCENT
}

/// Marks a warden that bunny-hops.
#[derive(Component)]
pub struct Bhopper;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hopper {
	/// Flat velocity (m/s).
	pub vel:      Vec2,
	/// Height above the floor, and its rate.
	pub y:        f32,
	pub vy:       f32,
	pub grounded: bool,
	/// Hops since the chase began.
	pub hops:     u32,
	/// Which way he is strafing this hop (+1 or -1).
	pub side:     f32,
	/// Seconds of the stutter left between pairs.
	pub rest:     f32
}

/// What the world tells a hopper each step.
#[derive(Clone, Copy, Debug)]
pub struct Sense {
	/// Unit vector to where he wants to be (you).
	pub wish:       Vec2,
	/// Metres of floor free along his heading.
	pub open_ahead: f32,
	/// He has eyes on you.
	pub sees:       bool
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moved {
	/// How far he moves this step (flat).
	pub disp:   Vec2,
	pub jumped: bool,
	pub landed: bool
}

impl Hopper {
	pub fn new() -> Self {
		Self {
			grounded: true,
			side: 1.0,
			..default()
		}
	}

	pub fn speed(&self) -> f32 {
		self.vel.length()
	}

	/// Angle (radians, 0..PI) between where he is going and `wish`.
	fn turn(
		&self,
		wish: Vec2
	) -> f32 {
		if self.speed() < 0.5 {
			return 0.0;
		}
		self.vel.normalize().dot(wish).clamp(-1.0, 1.0).acos()
	}

	/// He hit a wall whose normal is `n` (a unit axis): the speed into it goes, and a little more.
	pub fn hit_wall(
		&mut self,
		n: Vec2
	) {
		self.vel -= n * self.vel.dot(n);
		self.vel *= WALL_KEEP;
	}

	/// One step. Cannot see you: the speed bleeds off and he does not hop.
	pub fn step(
		&mut self,
		dt: f32,
		s: Sense
	) -> Moved {
		let mut out = Moved::default();
		if !s.sees {
			self.vel *= (-SHED_RATE * dt).exp();
			self.rest = 0.0;
			self.hops = 0;
			if self.grounded {
				return out;
			}
		}
		let wish = s.wish.normalize_or_zero();
		if self.grounded {
			let room = s.open_ahead > OPEN_MIN + self.speed() * 0.5;
			let lined_up = self.turn(wish) < MAX_TURN;
			if self.rest > 0.0 {
				self.rest -= dt;
				self.vel = brake(self.vel, REST_FRICTION, dt);
			} else if s.sees && room && lined_up {
				// Run up to a jog first, then leap on every landing: no friction in between.
				let w3 = Vec3::new(wish.x, 0.0, wish.y);
				let v3 = ground_accel(
					Vec3::new(self.vel.x, 0.0, self.vel.y),
					w3,
					BASE_SPEED,
					HOP_GROUND_ACCEL,
					dt
				);
				self.vel = Vec2::new(v3.x, v3.z);
				self.grounded = false;
				self.vy = JUMP_SPEED;
				self.hops += 1;
				self.side = -self.side;
				out.jumped = true;
			} else {
				// Corner, dead end, or not enough room: plant and brake, running at base pace.
				if s.sees {
					let v3 = ground_accel(
						Vec3::new(self.vel.x, 0.0, self.vel.y),
						Vec3::new(wish.x, 0.0, wish.y),
						BASE_SPEED,
						HOP_GROUND_ACCEL,
						dt
					);
					self.vel = Vec2::new(v3.x, v3.z);
				}
				if self.speed() > BASE_SPEED || !room || !lined_up {
					self.vel = brake(self.vel, BRAKE_FRICTION, dt);
				}
			}
		}
		if !self.grounded {
			let vdir = if self.speed() > 0.1 { self.vel.normalize() } else { wish };
			// Weave: strafe toward where he wants to go; lined up, alternate each hop.
			let cross = vdir.x * wish.y - vdir.y * wish.x;
			let side = if self.turn(wish) > 0.12 && cross.abs() > 0.02 {
				cross.signum()
			} else {
				self.side
			};
			// Aim the wish so the air cap leaves exactly STRAFE_ADD to gain along it.
			let c = ((HOP_AIR_MAX - STRAFE_ADD) / self.speed().max(0.1)).clamp(-1.0, 1.0);
			let (sn, cs) = (side * c.acos()).sin_cos();
			let want = Vec2::new(vdir.x * cs - vdir.y * sn, vdir.x * sn + vdir.y * cs);
			let v3 = air_accel(
				Vec3::new(self.vel.x, 0.0, self.vel.y),
				Vec3::new(want.x, 0.0, want.y),
				BASE_SPEED,
				HOP_AIR_ACCEL,
				HOP_AIR_MAX,
				dt
			);
			self.vel = Vec2::new(v3.x, v3.z);
			self.vy -= GRAVITY * dt;
			self.y += self.vy * dt;
			if self.y <= 0.0 && self.vy < 0.0 {
				self.y = 0.0;
				self.vy = 0.0;
				self.grounded = true;
				out.landed = true;
				if self.hops % HOPS_PER_BEAT == 0 {
					self.rest = REST_SECS;
				}
			}
		}
		let cap = self.speed().min(MAX_SPEED);
		if self.speed() > cap {
			self.vel = self.vel.normalize() * cap;
		}
		out.disp = self.vel * dt;
		out
	}
}

fn brake(
	v: Vec2,
	friction: f32,
	dt: f32
) -> Vec2 {
	v * (1.0 - friction * dt).max(0.0)
}

/// Metres of open floor from `pos` along `dir`, up to `max`, by `is_open` (sampled every half metre).
pub fn open_ahead(
	pos: Vec2,
	dir: Vec2,
	max: f32,
	is_open: impl Fn(Vec2) -> bool
) -> f32 {
	let d = dir.normalize_or_zero();
	if d == Vec2::ZERO {
		return max;
	}
	let mut m = 0.5;
	while m <= max {
		if !is_open(pos + d * m) {
			return m - 0.5;
		}
		m += 0.5;
	}
	max
}

/// Move by `disp`, sliding along walls: where he ends up, and the normal of the wall he
/// hit (a unit axis) if he did.
pub fn slide(
	pos: Vec2,
	disp: Vec2,
	is_open: impl Fn(Vec2) -> bool
) -> (Vec2, Option<Vec2>) {
	let full = pos + disp;
	if is_open(full) {
		return (full, None);
	}
	let x = pos + Vec2::new(disp.x, 0.0);
	let z = pos + Vec2::new(0.0, disp.y);
	match (is_open(x), is_open(z)) {
		(true, false) => (x, Some(Vec2::Y)),
		(false, true) => (z, Some(Vec2::X)),
		(true, true) if disp.x.abs() > disp.y.abs() => (x, Some(Vec2::Y)),
		(true, true) => (z, Some(Vec2::X)),
		(false, false) => (pos, Some(disp.normalize_or_zero()))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const DT: f32 = 1.0 / 60.0;

	fn chase(
		secs: f32,
		wish: Vec2,
		room: f32,
		sees: bool,
		h: &mut Hopper
	) -> f32 {
		let mut dist = 0.0;
		for _ in 0..(secs / DT) as usize {
			let m = h.step(
				DT,
				Sense {
					wish,
					open_ahead: room,
					sees
				}
			);
			dist += m.disp.length();
		}
		dist
	}

	#[test]
	fn the_accelerate_functions_match_the_players_rules() {
		let v = Vec3::new(3.0, 0.0, 0.0);
		let w = Vec3::X;
		// Ground: tops out at the wished speed.
		let mut g = v;
		for _ in 0..600 {
			g = ground_accel(g, w, 5.4, 10.0, DT);
		}
		assert!((g.x - 5.4).abs() < 1e-3);
		// Air: flying straight gains nothing past the air cap.
		let a = air_accel(v, w, 5.4, 10.0, 0.762, DT);
		assert_eq!(a, v);
		// Air: a sideways wish does gain.
		let a = air_accel(v, Vec3::Z, 5.4, 10.0, 0.762, DT);
		assert!(a.z > 0.0);
	}

	#[test]
	fn hop_gene_is_stable_and_a_minority() {
		let picks: Vec<bool> = (0..200).map(|i| is_bhopper(77, i)).collect();
		let again: Vec<bool> = (0..200).map(|i| is_bhopper(77, i)).collect();
		assert_eq!(picks, again);
		let n = picks.iter().filter(|b| **b).count();
		assert!((30..90).contains(&n), "{n} of 200");
		assert!((0..200).any(|i| is_bhopper(77, i) != is_bhopper(78, i)));
	}

	#[test]
	fn he_leaps_on_landing_and_speeds_up_in_the_open() {
		let mut h = Hopper::new();
		let (mut jumps, mut landings) = (0, 0);
		let mut last = 0.0;
		for _ in 0..(8.0 / DT) as usize {
			let m = h.step(
				DT,
				Sense {
					wish:       Vec2::X,
					open_ahead: 30.0,
					sees:       true
				}
			);
			jumps += m.jumped as u32;
			landings += m.landed as u32;
			last = h.speed();
		}
		assert!(jumps >= 6 && landings >= 5, "{jumps} jumps {landings} landings");
		assert!(last > BASE_SPEED + 0.5, "speed {last}");
	}

	#[test]
	fn speed_never_passes_the_cap_and_is_beatable() {
		let mut h = Hopper::new();
		for _ in 0..(60.0 / DT) as usize {
			chase(DT, Vec2::X, 50.0, true, &mut h);
			assert!(h.speed() <= MAX_SPEED + 1e-3);
		}
		assert!(h.speed() > 7.0);
		// The cap is faster than a walk but still within a sprinting player's reach (7.8).
		assert!(MAX_SPEED < 9.0);
	}

	#[test]
	fn a_hop_keeps_him_in_the_air_then_down() {
		let mut h = Hopper::new();
		h.step(
			DT,
			Sense {
				wish:       Vec2::X,
				open_ahead: 30.0,
				sees:       true
			}
		);
		assert!(!h.grounded && h.vy > 0.0);
		let mut peak: f32 = 0.0;
		for _ in 0..200 {
			h.step(
				DT,
				Sense {
					wish:       Vec2::X,
					open_ahead: 30.0,
					sees:       true
				}
			);
			peak = peak.max(h.y);
			assert!(h.y >= 0.0);
		}
		assert!(peak > 0.2 && peak < 1.3);
	}

	#[test]
	fn losing_sight_sheds_speed_and_stops_the_hopping() {
		let mut h = Hopper::new();
		chase(10.0, Vec2::X, 50.0, true, &mut h);
		let fast = h.speed();
		assert!(fast > 6.0);
		let mut jumped = false;
		for _ in 0..(2.0 / DT) as usize {
			jumped |= h
				.step(
					DT,
					Sense {
						wish:       Vec2::X,
						open_ahead: 50.0,
						sees:       false
					}
				)
				.jumped;
		}
		assert!(!jumped);
		assert!(h.speed() < fast * 0.4, "{} from {fast}", h.speed());
	}

	#[test]
	fn a_wall_ahead_bleeds_speed_and_stops_the_leaps() {
		let mut h = Hopper::new();
		chase(10.0, Vec2::X, 50.0, true, &mut h);
		let fast = h.speed();
		// A dead end two metres off: he plants and brakes.
		let mut hopped = 0;
		for _ in 0..(1.5 / DT) as usize {
			hopped += h
				.step(
					DT,
					Sense {
						wish:       Vec2::X,
						open_ahead: 1.0,
						sees:       true
					}
				)
				.jumped as u32;
		}
		assert!(hopped <= 1, "{hopped}");
		assert!(h.speed() < fast * 0.7);
	}

	#[test]
	fn a_sharp_corner_is_taken_on_foot() {
		let mut h = Hopper::new();
		chase(10.0, Vec2::X, 50.0, true, &mut h);
		let fast = h.speed();
		// Suddenly the way to you is straight back.
		chase(0.6, -Vec2::X, 50.0, true, &mut h);
		assert!(h.speed() < fast, "{} vs {fast}", h.speed());
	}

	#[test]
	fn open_ahead_and_sliding_respect_walls() {
		// A corridor along x, one metre wide, closed at x = 10.
		let open = |p: Vec2| p.x < 10.0 && p.y.abs() < 0.5;
		assert_eq!(open_ahead(Vec2::ZERO, Vec2::X, 20.0, open), 9.5);
		assert_eq!(open_ahead(Vec2::ZERO, Vec2::Y, 20.0, open), 0.0);
		let (p, hit) = slide(Vec2::new(9.9, 0.0), Vec2::new(0.3, 0.1), open);
		assert!(hit == Some(Vec2::X) && open(p));
		let (p, hit) = slide(Vec2::ZERO, Vec2::new(0.1, 0.0), open);
		assert!(hit.is_none() && p.x > 0.0);
	}

	#[test]
	fn he_never_ends_up_in_a_wall_chasing_through_a_bend() {
		// An L: along x to 10, then up y.
		let open = |p: Vec2| {
			(p.y.abs() < 1.0 && p.x < 11.0 && p.x > -1.0) || (p.x > 9.0 && p.x < 11.0 && p.y > -1.0 && p.y < 30.0)
		};
		let mut h = Hopper::new();
		let mut pos = Vec2::ZERO;
		for _ in 0..(20.0 / DT) as usize {
			let wish = (Vec2::new(10.0, 25.0) - pos).normalize_or_zero();
			let dir = if h.speed() > 0.5 { h.vel } else { wish };
			let room = open_ahead(pos, dir, 10.0, open);
			let m = h.step(
				DT,
				Sense {
					wish,
					open_ahead: room,
					sees: true
				}
			);
			let (np, hit) = slide(pos, m.disp, open);
			if let Some(n) = hit {
				h.hit_wall(n);
			}
			pos = np;
			assert!(open(pos), "{pos}");
		}
		assert!(pos.y > 5.0, "made it round the bend: {pos}");
	}
}
