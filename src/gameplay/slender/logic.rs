//! The Slender Man's rules, free of the game world so they can be tested: who he is
//! allowed to move in front of, how close he comes, how loud the static is.
//!
//! The one law (as in the game he is a homage to): he never moves while you are
//! looking at him. "Looking" is the camera frustum plus a clear line of sight past
//! the colliders. Each time you look away he is closer.

use bevy::prelude::*;

use crate::{textures::Rng, world::Aabb};

/// Pages to find.
pub const PAGES: usize = 8;
/// He never shows himself in the first three minutes of a run.
pub const MIN_RUN_SECS: f32 = 180.0;
/// Closer than this (unobserved) and he has you.
pub const CATCH_DIST: f32 = 1.9;
/// How long the last chase lasts.
pub const FINAL_SECS: f32 = 20.0;
/// How far he stands from the player when he shows himself the first time (m), by pages.
pub fn start_dist(pages: usize) -> f32 {
	(34.0 - 2.5 * pages as f32).max(14.0)
}

/// How much closer he is each time he moves (m).
pub fn step(pages: usize) -> f32 {
	2.4 + 0.75 * pages as f32
}

/// Seconds you must look away before he moves again: shorter with more pages.
pub fn interval(pages: usize) -> f32 {
	(9.0 - 0.9 * pages as f32).max(2.2)
}

/// 0 when far (silence), 1 at your shoulder.
pub fn proximity(dist: f32) -> f32 {
	(1.0 - (dist - 2.0) / 46.0).clamp(0.0, 1.0)
}

/// Screen static, 0..1: grows as he nears, more when you are looking at him and
/// with more pages. Nothing at all when he is far off.
pub fn static_level(
	dist: f32,
	observed: bool,
	pages: usize
) -> f32 {
	let p = proximity(dist).powf(1.6);
	let look = if observed { 1.0 } else { 0.55 };
	let pages = 0.5 + 0.07 * pages as f32;
	(p * look * pages * 1.5).clamp(0.0, 0.92)
}

/// What the camera sees: its frame and field of view.
#[derive(Clone, Copy, Debug)]
pub struct View {
	pub eye:     Vec3,
	pub forward: Vec3,
	pub right:   Vec3,
	pub up:      Vec3,
	/// Tangents of the half field of view.
	pub tan_h:   f32,
	pub tan_v:   f32
}

impl View {
	/// A view from yaw and pitch (yaw 0 faces -Z), for tests and the shots script.
	pub fn from_angles(
		eye: Vec3,
		yaw: f32,
		pitch: f32,
		vfov: f32,
		aspect: f32
	) -> Self {
		let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
		let tan_v = (vfov * 0.5).tan();
		View {
			eye,
			forward: rot * Vec3::NEG_Z,
			right: rot * Vec3::X,
			up: rot * Vec3::Y,
			tan_h: tan_v * aspect,
			tan_v
		}
	}
}

/// Whether `p` is inside the view frustum (`margin` widens it: 1.0 exact).
pub fn in_frustum(
	v: &View,
	p: Vec3,
	margin: f32
) -> bool {
	let d = p - v.eye;
	let z = d.dot(v.forward);
	if z <= 0.05 {
		return false;
	}
	d.dot(v.right).abs() <= z * v.tan_h * margin && d.dot(v.up).abs() <= z * v.tan_v * margin
}

/// Whether something solid is between `from` and `to`.
pub fn blocked(
	cols: &[Aabb],
	from: Vec3,
	to: Vec3
) -> bool {
	let d = to - from;
	let len = d.length();
	if len < 0.01 {
		return false;
	}
	let dir = d / len;
	cols.iter().any(|c| c.ray(from, dir).is_some_and(|t| t + 0.25 < len))
}

/// The points on his body that count as "seen": head, chest, knees.
pub fn body_points(feet: Vec3) -> [Vec3; 3] {
	[feet + Vec3::Y * 2.45, feet + Vec3::Y * 1.6, feet + Vec3::Y * 0.6]
}

/// Whether the player is looking at him: any of his body in the (widened) frustum
/// with a clear line of sight.
pub fn observed(
	v: &View,
	cols: &[Aabb],
	feet: Vec3,
	margin: f32
) -> bool {
	body_points(feet)
		.iter()
		.any(|p| in_frustum(v, *p, margin) && !blocked(cols, v.eye, *p))
}

/// Whether a standing figure fits at `feet` (not inside anything solid).
pub fn fits(
	cols: &[Aabb],
	feet: Vec3
) -> bool {
	let body = Aabb::new(feet + Vec3::new(-0.4, 0.12, -0.4), feet + Vec3::new(0.4, 2.55, 0.4));
	!cols.iter().any(|c| c.intersects(&body))
}

/// The point `dist` metres from `from` on a compass bearing (yaw convention: 0 is -Z).
pub fn ring_point(
	from: Vec3,
	bearing: f32,
	dist: f32
) -> Vec3 {
	Vec3::new(from.x - bearing.sin() * dist, from.y, from.z - bearing.cos() * dist)
}

/// The yaw that faces `to` from `from` (so -Z points at it).
pub fn yaw_to(
	from: Vec3,
	to: Vec3
) -> f32 {
	(-(to.x - from.x)).atan2(-(to.z - from.z))
}

pub fn flat(
	a: Vec3,
	b: Vec3
) -> f32 {
	Vec2::new(a.x - b.x, a.z - b.z).length()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
	/// Not yet shown himself (no page, or not allowed).
	Dormant,
	/// Standing in the dark, closer each time you look away.
	Stalk,
	/// All eight pages: he blinks around you for the time left.
	Final(f32),
	/// It is over.
	Done
}

/// What the brain wants the world to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out {
	None,
	/// Stand `dist` metres from the player; `hidden`: only where the player cannot see.
	Place {
		dist:   f32,
		hidden: bool
	},
	/// Take him away.
	Hide,
	/// He has you.
	Caught,
	/// The last chase ended.
	Vanish
}

/// What the brain is told each frame.
#[derive(Clone, Copy, Debug)]
pub struct Senses {
	/// Allowed to be out at all (run time, not in a fight, not in the backrooms...).
	pub active:   bool,
	pub pages:    usize,
	/// The player is looking at him right now.
	pub observed: bool,
	/// Horizontal distance from the player to where he stands.
	pub dist:     f32,
	/// He is currently standing somewhere.
	pub present:  bool
}

pub struct Brain {
	pub phase: Phase,
	timer:     f32,
	/// Seconds the player has stared at him.
	pub gaze:  f32,
	rng:       Rng
}

impl Brain {
	pub fn new(seed: u64) -> Self {
		Brain {
			phase: Phase::Dormant,
			timer: 0.0,
			gaze:  0.0,
			rng:   Rng::new(seed)
		}
	}

	pub fn reset(&mut self) {
		self.phase = Phase::Dormant;
		self.timer = 0.0;
		self.gaze = 0.0;
	}

	pub fn tick(
		&mut self,
		s: &Senses,
		dt: f32
	) -> Out {
		match self.phase {
			Phase::Done => Out::None,
			Phase::Dormant => {
				if s.active && s.pages >= 1 {
					self.phase = if s.pages >= PAGES {
						Phase::Final(FINAL_SECS)
					} else {
						Phase::Stalk
					};
					self.timer = interval(s.pages);
					Out::Place {
						dist:   start_dist(s.pages),
						hidden: true
					}
				} else {
					Out::None
				}
			}
			Phase::Stalk => {
				if !s.active {
					self.phase = Phase::Dormant;
					return Out::Hide;
				}
				if s.pages >= PAGES {
					self.phase = Phase::Final(FINAL_SECS);
					self.timer = 0.5;
					return Out::None;
				}
				if s.observed {
					// Frozen: he does not move while you look.
					self.gaze += dt;
					return Out::None;
				}
				self.gaze = (self.gaze - dt * 2.0).max(0.0);
				if !s.present || s.dist > start_dist(s.pages) * 1.5 + 12.0 {
					// Lost, or you walked far off: stand somewhere fresh.
					return Out::Place {
						dist:   start_dist(s.pages),
						hidden: true
					};
				}
				if s.dist <= CATCH_DIST + 0.6 {
					return Out::Caught;
				}
				self.timer -= dt;
				if self.timer > 0.0 {
					return Out::None;
				}
				self.timer = interval(s.pages);
				let next = (s.dist - step(s.pages)).max(0.0);
				if next <= CATCH_DIST {
					Out::Caught
				} else {
					Out::Place {
						dist:   next,
						hidden: true
					}
				}
			}
			Phase::Final(left) => {
				if !s.active {
					return Out::Hide;
				}
				let left = left - dt;
				if left <= 0.0 {
					self.phase = Phase::Done;
					return Out::Vanish;
				}
				self.phase = Phase::Final(left);
				self.timer -= dt;
				if self.timer > 0.0 {
					return Out::None;
				}
				self.timer = self.rng.range(0.45, 1.1);
				// Never closer than the catch distance: the last chase frightens, it
				// does not kill.
				Out::Place {
					dist:   self.rng.range(4.0, 9.0),
					hidden: false
				}
			}
		}
	}

	/// A bearing to try when placing him, behind the player's heading first.
	pub fn bearing(
		&mut self,
		yaw: f32,
		hidden: bool
	) -> f32 {
		if hidden {
			yaw + std::f32::consts::PI + self.rng.range(-1.9, 1.9)
		} else {
			self.rng.range(0.0, std::f32::consts::TAU)
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn view() -> View {
		View::from_angles(Vec3::new(0.0, 1.6, 0.0), 0.0, 0.0, 1.2, 16.0 / 9.0)
	}

	fn senses(
		observed: bool,
		dist: f32,
		pages: usize
	) -> Senses {
		Senses {
			active: true,
			pages,
			observed,
			dist,
			present: true
		}
	}

	#[test]
	fn the_frustum_is_in_front_only() {
		let v = view();
		assert!(in_frustum(&v, Vec3::new(0.0, 1.6, -10.0), 1.0));
		assert!(!in_frustum(&v, Vec3::new(0.0, 1.6, 10.0), 1.0));
		// Well off to the side (60 degrees): out of a 1.2 rad vertical, 16:9 view.
		assert!(!in_frustum(&v, Vec3::new(-17.0, 1.6, -10.0), 1.0));
		assert!(in_frustum(&v, Vec3::new(-6.0, 1.6, -10.0), 1.0));
		// A wider margin catches what the plain view misses.
		let edge = Vec3::new(-8.2, 1.6, -10.0);
		assert!(!in_frustum(&v, edge, 1.0) && in_frustum(&v, edge, 1.4));
	}

	#[test]
	fn a_wall_hides_him_even_in_front_of_you() {
		let v = view();
		let feet = Vec3::new(0.0, 0.0, -12.0);
		assert!(observed(&v, &[], feet, 1.0));
		let wall = Aabb::new(Vec3::new(-5.0, 0.0, -6.0), Vec3::new(5.0, 4.0, -5.8));
		assert!(!observed(&v, &[wall], feet, 1.0));
		// A low wall leaves his head showing.
		let low = Aabb::new(Vec3::new(-5.0, 0.0, -6.0), Vec3::new(5.0, 0.9, -5.8));
		assert!(observed(&v, &[low], feet, 1.0));
	}

	#[test]
	fn behind_you_is_not_observed() {
		assert!(!observed(&view(), &[], Vec3::new(0.0, 0.0, 9.0), 1.0));
	}

	#[test]
	fn he_never_moves_while_observed() {
		let mut b = Brain::new(1);
		assert!(matches!(b.tick(&senses(false, 30.0, 3), 0.1), Out::Place { .. }));
		for _ in 0..4000 {
			assert_eq!(b.tick(&senses(true, 20.0, 7), 0.1), Out::None, "moved while watched");
		}
		assert!(b.gaze > 100.0);
	}

	#[test]
	fn each_look_away_brings_him_closer_until_he_has_you() {
		let mut b = Brain::new(2);
		let pages = 4;
		let mut dist = start_dist(pages);
		b.tick(&senses(false, dist, pages), 0.1);
		let mut moves = 0;
		let mut caught = false;
		for _ in 0..4000 {
			match b.tick(&senses(false, dist, pages), 0.1) {
				Out::Place { dist: d, hidden } => {
					assert!(hidden && d < dist, "{d} not closer than {dist}");
					dist = d;
					moves += 1;
				}
				Out::Caught => {
					caught = true;
					break;
				}
				_ => {}
			}
		}
		assert!(caught && moves >= 2);
	}

	#[test]
	fn more_pages_means_faster_and_longer_hops() {
		for p in 1..PAGES {
			assert!(interval(p + 1) <= interval(p) && step(p + 1) > step(p));
			assert!(start_dist(p + 1) <= start_dist(p));
		}
		assert!(interval(PAGES) >= 2.0);
	}

	#[test]
	fn static_grows_as_he_nears_and_is_nothing_far_off() {
		assert_eq!(static_level(60.0, true, 8), 0.0);
		let mut last = 0.0;
		for d in [45.0, 30.0, 20.0, 12.0, 6.0, 3.0] {
			let s = static_level(d, true, 4);
			assert!(s >= last, "{d}: {s} < {last}");
			last = s;
		}
		assert!(last > 0.4);
		assert!(static_level(8.0, true, 4) > static_level(8.0, false, 4));
		assert!(static_level(8.0, true, 8) > static_level(8.0, true, 1));
		assert!((0..60).all(|d| static_level(d as f32, true, 8) <= 0.92));
	}

	#[test]
	fn he_stays_away_when_not_allowed() {
		let mut b = Brain::new(3);
		let mut s = senses(false, 30.0, 5);
		s.active = false;
		for _ in 0..100 {
			assert_eq!(b.tick(&s, 0.1), Out::None);
		}
		// No page yet: nothing, however long you wait.
		let mut s = senses(false, 30.0, 0);
		s.active = true;
		assert_eq!(b.tick(&s, 100.0), Out::None);
	}

	#[test]
	fn being_forbidden_mid_stalk_takes_him_away() {
		let mut b = Brain::new(4);
		b.tick(&senses(false, 30.0, 2), 0.1);
		let mut s = senses(false, 30.0, 2);
		s.active = false;
		assert_eq!(b.tick(&s, 0.1), Out::Hide);
		assert_eq!(b.phase, Phase::Dormant);
	}

	#[test]
	fn the_last_chase_blinks_for_twenty_seconds_then_vanishes_and_never_kills() {
		let mut b = Brain::new(5);
		let s = senses(true, 6.0, PAGES);
		assert!(matches!(b.tick(&s, 0.1), Out::Place { .. }));
		assert!(matches!(b.phase, Phase::Final(_)));
		let (mut t, mut blinks) = (0.0, 0);
		loop {
			match b.tick(&s, 0.05) {
				Out::Place { dist, hidden } => {
					// Even watched, in the last chase he moves; never within reach.
					assert!(!hidden && dist > CATCH_DIST + 1.0);
					blinks += 1;
				}
				Out::Vanish => break,
				Out::Caught => panic!("the last chase must not kill"),
				_ => {}
			}
			t += 0.05;
			assert!(t < FINAL_SECS + 1.0);
		}
		assert!((FINAL_SECS - 0.2..=FINAL_SECS + 0.2).contains(&t), "{t}");
		assert!(blinks > 12, "{blinks}");
		assert_eq!(b.phase, Phase::Done);
		assert_eq!(b.tick(&s, 1.0), Out::None);
	}

	#[test]
	fn walking_far_away_makes_him_start_again_nearer_the_start_distance() {
		let mut b = Brain::new(6);
		b.tick(&senses(false, 30.0, 1), 0.1);
		let far = start_dist(1) * 2.0 + 20.0;
		assert!(matches!(
			b.tick(&senses(false, far, 1), 0.1),
			Out::Place { dist, .. } if dist == start_dist(1)
		));
	}

	#[test]
	fn the_ring_and_yaw_agree() {
		let o = Vec3::new(3.0, 0.0, -2.0);
		for i in 0..16 {
			let a = i as f32 * 0.4;
			let p = ring_point(o, a, 9.0);
			assert!((flat(o, p) - 9.0).abs() < 1e-3);
			let back = yaw_to(o, p);
			assert!((Quat::from_rotation_y(back) * Vec3::NEG_Z).dot(Quat::from_rotation_y(a) * Vec3::NEG_Z) > 0.999);
		}
	}

	#[test]
	fn a_figure_does_not_fit_inside_a_wall() {
		let wall = Aabb::new(Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 3.0, 1.0));
		assert!(!fits(&[wall], Vec3::ZERO));
		assert!(fits(&[wall], Vec3::new(3.0, 0.0, 0.0)));
		// Standing on a floor slab is fine.
		let floor = Aabb::new(Vec3::new(-9.0, -0.5, -9.0), Vec3::new(9.0, 0.0, 9.0));
		assert!(fits(&[floor], Vec3::new(2.0, 0.0, 2.0)));
	}
}
