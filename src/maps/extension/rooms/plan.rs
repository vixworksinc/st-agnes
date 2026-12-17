//! Pure layout bookkeeping for a room: which spots are taken, and the room's wall-relative frame.

use std::f32::consts::PI;

use bevy::prelude::*;

pub(super) struct Plan {
	pub(super) lo:    Vec2,
	pub(super) hi:    Vec2,
	pub(super) taken: Vec<(Vec2, Vec2)>
}

impl Plan {
	pub(super) fn free(
		&self,
		c: Vec2,
		half: Vec2
	) -> bool {
		let (lo, hi) = (c - half, c + half);
		lo.x >= self.lo.x
			&& lo.y >= self.lo.y
			&& hi.x <= self.hi.x
			&& hi.y <= self.hi.y
			&& !self
				.taken
				.iter()
				.any(|(a, b)| lo.x < b.x && hi.x > a.x && lo.y < b.y && hi.y > a.y)
	}
	pub(super) fn keep(
		&mut self,
		a: Vec2,
		b: Vec2
	) {
		self.taken.push((a.min(b), a.max(b)));
	}
}

#[derive(Clone, Copy)]
pub(super) struct Side {
	pub(super) outer:  f32,
	pub(super) inward: f32,
	pub(super) depth:  f32,
	pub(super) x0:     f32,
	pub(super) x1:     f32,
	pub(super) y:      f32,
	pub(super) ceil:   f32
}

impl Side {
	pub(super) fn at(
		&self,
		x: f32,
		r: f32
	) -> Vec3 {
		Vec3::new(x, self.y, self.outer + self.inward * r)
	}
	/// The yaw that turns a model's +Z away from the outer wall, into the room.
	pub(super) fn face_in(&self) -> f32 {
		if self.inward > 0.0 {
			0.0
		} else {
			PI
		}
	}
}

pub(super) fn extent(
	yaw: f32,
	half: Vec2
) -> Vec2 {
	let (s, c) = yaw.sin_cos();
	Vec2::new(c.abs() * half.x + s.abs() * half.y, s.abs() * half.x + c.abs() * half.y)
}
