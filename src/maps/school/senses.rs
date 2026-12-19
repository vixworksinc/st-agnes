//! What the tall man knows, which is only what he has seen and heard. Until then he's on his
//! rounds: down behind him, crouched, you can follow him about. In front of him he has you.

use super::*;
use crate::slender::logic;

/// How far he sees you crouched, on your feet, and with your torch lit (or once he's after you).
const LOW: f32 = 10.0;
const TALL: f32 = 19.0;
const LIT: f32 = 25.0;
/// And how far to either side of where he's facing, in radians.
const LOW_ANGLE: f32 = 0.5;
const TALL_ANGLE: f32 = 0.9;
const AFTER_ANGLE: f32 = 1.25;
/// How far off he hears you run, and walk. Creeping, not at all.
const RUN_HEARD: f32 = 9.0;
const WALK_HEARD: f32 = 3.2;
/// Out of his sight for this long he still guesses which way you went.
const GUESS: f32 = 0.9;
/// He gives up on a place he can't get to.
const GIVE_UP: f32 = 14.0;

/// You, as far as he's concerned.
#[derive(Clone, Copy)]
pub struct You {
	pub pos:       Vec3,
	pub height:    f32,
	pub crouching: bool,
	pub torch:     bool,
	pub sprinting: bool,
	pub speed:     f32
}

/// Through the walls: what he's doing about it, and for how long he has been.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Through {
	#[default]
	No,
	/// On his way to this bit of wall (the floor at its foot, and which way it faces).
	Going(Vec3, Vec3),
	In(f32, Vec3, Vec3),
	Away(f32),
	Out(f32, Vec3, Vec3)
}

#[derive(Component, Default)]
pub struct Senses {
	/// After you: where he last knew you were.
	pub known:   Option<Vec3>,
	/// Something he heard, over there.
	pub check:   Option<Vec3>,
	/// How sure he is it's you he sees, up to 1.
	pub meter:   f32,
	/// He has you in view.
	pub sees:    bool,
	/// Seconds since he last saw you, or has been on his way to a noise.
	pub lost:    f32,
	/// Seconds left of looking round the place he got to.
	pub looking: f32,
	/// Where he's looking round, and how many more spots by there he'll try.
	pub near:    Option<(Vec3, u32)>,
	/// Which way he faces (as `Guard::yaw`).
	pub face:    f32,
	/// The waypoint on his rounds.
	pub roam:    Option<usize>,
	pub through: Through,
	/// Seconds until he next goes through a wall.
	pub next:    f32
}

impl Senses {
	/// He's after you, and you're there.
	pub fn hunt(
		&mut self,
		at: Vec3
	) {
		self.known = Some(at);
		self.check = None;
		self.meter = 1.0;
		self.lost = 0.0;
		self.looking = 0.0;
	}

	/// He knows nothing about you.
	pub fn forget(&mut self) {
		self.known = None;
		self.check = None;
		self.meter = 0.0;
		self.sees = false;
	}

	/// What he sees and hears this frame. `you` is None if you can't be seen or heard at all.
	pub fn update(
		&mut self,
		at: Vec3,
		you: Option<You>,
		noises: &[Vec3],
		cols: &[Aabb],
		rng: &mut Rng,
		dt: f32
	) {
		let Some(you) = you else {
			self.forget();
			return;
		};
		let near = sight(at, self.face, &you, self.known.is_some(), cols);
		self.sees = near.is_some();
		if let Some(near) = near {
			self.meter = (self.meter + dt * (0.8 + 3.0 * near * near) * if you.sprinting { 1.5 } else { 1.0 }).min(1.0);
			if self.known.is_some() || self.meter >= 1.0 {
				self.hunt(you.pos);
			}
			return;
		}
		self.lost += dt;
		if self.known.is_some() {
			if self.lost < GUESS {
				self.known = Some(you.pos);
			}
		} else {
			self.meter = (self.meter - dt * 0.4).max(0.0);
		}
		let steps = hears(at, &you) && rng.chance(dt * 3.0);
		if let Some(p) = noises.last().copied().or(steps.then_some(you.pos)) {
			// (Off what he saw only once he's lost it.)
			if self.known.is_none() || self.lost > 2.0 {
				self.known = None;
				self.check = Some(p);
				self.lost = 0.0;
				self.looking = 0.0;
			}
		}
	}

	/// Something loud, too far off to place: he comes to that floor, and looks about round there.
	pub fn rumour(
		&mut self,
		p: Vec3,
		rng: &mut Rng
	) {
		if self.known.is_some() || self.check.is_some() || self.near.is_some() {
			return;
		}
		let a = rng.range(0.0, std::f32::consts::TAU);
		self.near = Some((p + Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(3.0, 9.0), 4));
		self.roam = None;
		self.looking = 0.0;
	}

	/// He's got to where he was going, or never will: he looks about.
	pub fn arrive(
		&mut self,
		at: Vec3,
		there: bool
	) {
		let Some(p) = self.known.or(self.check) else { return };
		if self.sees || !there && self.lost < GIVE_UP {
			return;
		}
		self.forget();
		self.looking = 4.0;
		self.near = Some((if there { at } else { p }, 3));
	}
}

/// How near you are (1 right up to him, 0 as far as he sees), if he sees you.
pub fn sight(
	at: Vec3,
	face: f32,
	you: &You,
	after: bool,
	cols: &[Aabb]
) -> Option<f32> {
	let range = if after || you.torch {
		LIT
	} else if you.crouching {
		LOW
	} else {
		TALL
	};
	let angle = if after {
		AFTER_ANGLE
	} else if you.crouching {
		LOW_ANGLE
	} else {
		TALL_ANGLE
	};
	let to = you.pos - at;
	let flat = Vec3::new(to.x, 0.0, to.z);
	let dist = flat.length();
	let facing = Quat::from_rotation_y(face) * Vec3::NEG_Z;
	if dist > range || to.y.abs() > 2.5 || flat.normalize_or(facing).dot(facing).clamp(-1.0, 1.0).acos() > angle {
		return None;
	}
	let eye = at + Vec3::Y * 1.9;
	[you.height - 0.12, you.height * 0.55]
		.iter()
		.any(|h| !logic::blocked(cols, eye, you.pos + Vec3::Y * *h))
		.then_some(1.0 - dist / range)
}

/// Your footsteps.
fn hears(
	at: Vec3,
	you: &You
) -> bool {
	let reach = if you.crouching || you.speed < 1.0 {
		0.0
	} else if you.sprinting && you.speed > 3.0 {
		RUN_HEARD
	} else {
		WALK_HEARD
	};
	(you.pos.y - at.y).abs() < 1.5 && Vec2::new(you.pos.x - at.x, you.pos.z - at.z).length() < reach
}

#[cfg(test)]
mod tests {
	use super::*;

	fn you(
		x: f32,
		z: f32,
		crouching: bool
	) -> You {
		You {
			pos: Vec3::new(x, 0.0, z),
			height: if crouching { 1.1 } else { 1.75 },
			crouching,
			torch: false,
			sprinting: false,
			speed: 2.0
		}
	}

	/// Seconds until he's after you, if it's within ten. (He stands at 0, facing -Z.)
	fn spotted(
		y: You,
		cols: &[Aabb]
	) -> Option<f32> {
		let (mut s, mut rng) = (Senses::default(), Rng::new(3));
		(0..600).find_map(|i| {
			s.update(Vec3::ZERO, Some(y), &[], cols, &mut rng, 1.0 / 60.0);
			s.known.is_some().then_some(i as f32 / 60.0)
		})
	}

	#[test]
	fn creeping_behind_him_he_never_knows() {
		for z in [0.8, 1.5, 3.0, 8.0] {
			let (mut s, mut rng) = (Senses::default(), Rng::new(3));
			for _ in 0..3000 {
				s.update(Vec3::ZERO, Some(you(0.3, z, true)), &[], &[], &mut rng, 1.0 / 60.0);
			}
			assert!(s.known.is_none() && s.check.is_none() && s.meter == 0.0);
		}
		// Nor beside him, if you keep low.
		assert!(spotted(you(3.0, -1.0, true), &[]).is_none());
	}

	#[test]
	fn in_front_of_him_he_has_you_but_not_through_a_wall() {
		let close = spotted(you(0.0, -3.0, true), &[]).unwrap();
		let far = spotted(you(0.0, -9.0, true), &[]).unwrap();
		assert!(close < 0.8 && far > close && far < 1.6, "{close} {far}");
		assert!(spotted(you(0.0, -14.0, true), &[]).is_none() && spotted(you(0.0, -14.0, false), &[]).is_some());
		let wall = [Aabb::new(Vec3::new(-9.0, 0.0, -2.2), Vec3::new(9.0, 4.0, -2.0))];
		assert!(spotted(you(0.0, -5.0, false), &wall).is_none());
	}

	#[test]
	fn running_behind_him_brings_him_to_look_but_he_does_not_know_yet() {
		let (mut s, mut rng) = (Senses::default(), Rng::new(3));
		let run = You {
			sprinting: true,
			speed: 7.0,
			..you(0.0, 6.0, false)
		};
		for _ in 0..200 {
			s.update(Vec3::ZERO, Some(run), &[], &[], &mut rng, 1.0 / 60.0);
		}
		assert!(s.known.is_none() && s.check == Some(run.pos));
	}

	#[test]
	fn out_of_sight_he_goes_to_where_you_were_and_gives_up() {
		let (mut s, mut rng) = (Senses::default(), Rng::new(3));
		s.hunt(Vec3::new(0.0, 0.0, -5.0));
		let wall = [Aabb::new(Vec3::new(-99.0, 0.0, -2.2), Vec3::new(99.0, 4.0, -2.0))];
		for i in 0..300 {
			s.update(Vec3::ZERO, Some(you(i as f32 * 0.1, -8.0, true)), &[], &wall, &mut rng, 1.0 / 60.0);
		}
		// A second of guessing, and no more.
		assert!(s.known.unwrap().x < 6.0);
		s.arrive(Vec3::ZERO, true);
		assert!(s.known.is_none() && s.looking > 0.0 && s.near.is_some());
		s.hunt(Vec3::ZERO);
		s.update(Vec3::ZERO, None, &[], &[], &mut rng, 0.1);
		assert!(s.known.is_none(), "in a locker you're gone");
	}

	#[test]
	fn a_far_off_bang_gives_him_the_floor_and_not_the_spot() {
		let (mut s, mut rng) = (Senses::default(), Rng::new(3));
		let bang = Vec3::new(-20.0, 7.0, 3.0);
		s.rumour(bang, &mut rng);
		let (c, _) = s.near.unwrap();
		assert!(c.y == bang.y && (3.0..=9.0).contains(&c.distance(bang)));
		assert!(s.known.is_none() && s.check.is_none());
	}
}
