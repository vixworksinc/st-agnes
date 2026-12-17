//! Pure layout data for the abandoned map: dimensions, window and door positions,
//! puddle shapes and the roof collapse. No ECS types.

use bevy::prelude::*;

pub(super) const X0: f32 = -12.0;
pub(super) const X1: f32 = 12.0;
pub(super) const Z0: f32 = -8.0;
pub(super) const Z1: f32 = 8.0;
pub(super) const T: f32 = 0.3; // wall thickness
pub(super) const H: f32 = 4.6; // underside of the roof slab
pub(super) const ROOF: f32 = 0.35;
pub(super) const DROP: f32 = 3.6; // drop ceiling height
pub(super) const WALL_BOTTOM: f32 = -0.45;
pub(super) const FLOOD_FLOOR: f32 = -0.35;

/// Ground-floor puddles: centre (x, z), radii, rotation about Y. The audio splashes in them.
pub const PUDDLES: [([f32; 2], [f32; 2], f32); 5] = [
	([-3.4, 0.9], [1.5, 0.9], 0.3),
	([-2.2, 0.2], [0.8, 0.6], -0.2),
	([7.8, 0.4], [1.1, 1.4], 0.1),
	([8.6, 1.6], [0.6, 0.9], 0.5),
	([-10.5, -3.0], [0.9, 0.6], 0.8)
];

/// Feet at `p` are in water: a puddle on the ground floor, or wading in the flooded back room.
pub fn in_water(p: Vec3) -> bool {
	if p.y < 0.0 && p.y > FLOOD_FLOOR - 0.3 && p.x > 5.15 && p.x < X1 && p.z > Z0 && p.z < -1.15 {
		return true;
	}
	if p.y.abs() > 0.3 {
		return false;
	}
	PUDDLES.iter().any(|&(c, r, rot)| {
		// Into the puddle's own frame (it's turned by `rot` about Y), then the ellipse test.
		let d = Vec2::new(p.x - c[0], p.z - c[1]);
		let (s, co) = rot.sin_cos();
		let local = Vec2::new(d.x * co - d.y * s, d.x * s + d.y * co);
		(local.x / r[0]).powi(2) + (local.y / r[1]).powi(2) <= 1.0
	})
}
pub(super) const FLOOD_WATER: f32 = -0.12;
pub(super) const COLLAPSE: Vec2 = Vec2::new(-1.2, 2.8); // (x, z) centre of the roof collapse
pub(super) const COLLAPSE_R: f32 = 3.0;
pub(super) const HOLE_MIN: Vec2 = Vec2::new(-3.5, 1.0);
pub(super) const HOLE_MAX: Vec2 = Vec2::new(1.0, 4.5);

/// Sun shadow softness (PCSS light size).
pub(super) const SUN_SOFTNESS: f32 = 2.0;

/// Window styles along the south wall.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum WindowStyle {
	Glazed,
	Boarded,
	Bent,
	Smashed,
	Shards
}

/// The south wall's five windows: x centre and style.
pub(super) const WINDOWS: [(f32, WindowStyle); 5] = [
	(-9.0, WindowStyle::Glazed),
	(-4.5, WindowStyle::Boarded),
	(0.0, WindowStyle::Bent),
	(4.5, WindowStyle::Smashed),
	(9.0, WindowStyle::Shards)
];
/// Half width, sill height and head height of a south window.
pub(super) const WIN_HALF: f32 = 1.15;
pub(super) const SILL: f32 = 0.95;
pub(super) const HEAD: f32 = 3.3;

/// Outside faces of the walls.
pub(super) const OX0: f32 = X0 - T;
pub(super) const OX1: f32 = X1 + T;
pub(super) const OZ0: f32 = Z0 - T;
pub(super) const OZ1: f32 = Z1 + T;

/// Half width of the roll-up door in the north wall.
pub(super) const DOOR_HALF: f32 = 1.6;
/// The west-wall breach: z range and top.
pub(super) const BREACH_Z0: f32 = -1.2;
pub(super) const BREACH_Z1: f32 = 1.2;
pub(super) const BREACH_TOP: f32 = 2.6;
/// The back room's doorway: x range.
pub(super) const BD0: f32 = 7.0;
pub(super) const BD1: f32 = 8.6;

/// Paint colours of the hall and the office.
pub(super) const PAINT_HALL: Vec3 = Vec3::new(0.68, 0.76, 0.74);
pub(super) const PAINT_OFFICE: Vec3 = Vec3::new(0.76, 0.7, 0.57);

/// Ceiling tile size, and the light fixtures' (x, z).
pub(super) const TW: f32 = 0.6;
pub(super) const TD: f32 = 1.2;
pub(super) const FIXTURES: [Vec2; 5] = [
	(Vec2::new(-3.3, -4.4)),
	(Vec2::new(3.3, -4.4)),
	(Vec2::new(5.7, 2.8)),
	(Vec2::new(-8.7, 3.4)),
	(Vec2::new(-9.3, -4.4))
];

/// Tile counts of the drop ceiling along x and z.
pub(super) fn grid_counts() -> (i32, i32) {
	let nx = ((X1 - X0) / TW).round() as i32;
	let nz = ((Z1 - Z0) / TD).ceil() as i32;
	(nx, nz)
}

/// Whether the point is under the roof collapse.
pub(super) fn in_collapse(
	x: f32,
	z: f32
) -> bool {
	Vec2::new(x, z).distance(COLLAPSE) < COLLAPSE_R
}
