//! Pure layout for the outside: the playable area, distances from the building, spots near its walls and the shed's dimensions. No ECS types.

use bevy::prelude::*;

use crate::{story::BUILDING, textures::Rng};

/// The playable area (invisible walls beyond).
pub(super) const EDGE: f32 = 140.0;

/// The shed, behind the building.
pub const SHED: Vec3 = Vec3::new(-22.0, 0.0, 26.0);

/// Distance from a point to the building's footprint (0 inside).
pub fn from_building(
	x: f32,
	z: f32
) -> f32 {
	let (a, b) = BUILDING;
	let dx = (a.x - x).max(x - b.x).max(0.0);
	let dz = (a.y - z).max(z - b.y).max(0.0);
	(dx * dx + dz * dz).sqrt()
}

/// A point near the building: along a random wall, pushed out by a distance
/// that's mostly small.
pub(super) fn near_wall(
	rng: &mut Rng,
	spread: f32
) -> Vec2 {
	let (a, c) = BUILDING;
	let side = rng.below(4);
	let d = 0.2 + spread * rng.f() * rng.f();
	match side {
		0 => Vec2::new(rng.range(a.x, c.x), a.y - d),
		1 => Vec2::new(rng.range(a.x, c.x), c.y + d),
		2 => Vec2::new(a.x - d, rng.range(a.y, c.y)),
		_ => Vec2::new(c.x + d, rng.range(a.y, c.y))
	}
}

/// The path to the door, which stays clear.
pub(super) fn door_path(p: Vec2) -> bool {
	let (a, _) = BUILDING;
	p.x.abs() < 2.2 && p.y < a.y && p.y > a.y - 16.0
}

/// Where the shed's walls, door and roof go.
pub(super) struct ShedDims {
	pub(super) x:     f32,
	pub(super) z:     f32,
	pub(super) hw:    f32,
	pub(super) hd:    f32,
	pub(super) t:     f32,
	pub(super) door:  (f32, f32, f32),
	pub(super) pitch: f32,
	pub(super) lo:    f32,
	pub(super) hi:    f32
}

/// The shed's dimensions: a lean-to, low at the front (facing the building, -Z),
/// high at the back, the side walls cut to the slope so the roof sits right on them.
pub(super) fn shed_dims() -> ShedDims {
	let (x, z) = (SHED.x, SHED.z);
	let (hw, hd, h) = (1.7, 1.4, 2.4);
	let t = 0.06;
	let door = (x - 0.55, x + 0.55, 2.0);
	// A lean-to: low at the front (facing the building, -Z), high at the back,
	// the side walls cut to the slope so the roof sits right on them.
	let pitch: f32 = 0.18;
	let lo = h - 0.1;
	let hi = lo + 2.0 * hd * pitch.tan();
	ShedDims {
		x,
		z,
		hw,
		hd,
		t,
		door,
		pitch,
		lo,
		hi
	}
}
