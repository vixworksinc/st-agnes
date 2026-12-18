//! Where everything of the lift is, as constants and pure functions: the car's inside, its
//! doorway, the landing doors and the lobby in front of them. Every floor repeats the same
//! footprint (that is what keeps the shaft straight); `tests` checks it against the map's
//! data files.

use bevy::prelude::*;

use crate::maps::extension::{LEVEL, SH_DOOR, SH_X0, SH_X1, SH_Z0, SH_Z1, X0};

/// The car's inside walls (its shell is the shaft less a few centimetres).
pub const CAB_X0: f32 = SH_X0 + 0.05;
pub const CAB_X1: f32 = SH_X1 - 0.05;
pub const CAB_Z0: f32 = SH_Z0 + 0.06;
pub const CAB_Z1: f32 = SH_Z1 - 0.06;
/// Height of the car's ceiling above its floor.
pub const CAB_TOP: f32 = 2.5;
pub const DOOR_MID: f32 = (SH_DOOR.0 + SH_DOOR.1) * 0.5;
/// x of the landing door leaves (inside the wall's opening) and of the car's.
pub const LANDING_X: f32 = X0 - 0.06;
pub const CAR_LEAF_X: f32 = CAB_X1 - 0.08;
/// The player's radius.
pub const RADIUS: f32 = 0.3;

pub fn floor_y(floor: usize) -> f32 {
	floor as f32 * LEVEL
}

/// Closed centres (z) of the two door leaves.
pub fn leaf_centres() -> [f32; 2] {
	[(SH_DOOR.0 + DOOR_MID) * 0.5, (DOOR_MID + SH_DOOR.1) * 0.5]
}

/// How far a leaf slides when the door is open `k` (0 to 1); one leaf goes to -z, one to +z.
pub fn leaf_shift(k: f32) -> f32 {
	(SH_DOOR.1 - SH_DOOR.0) * 0.5 * k.clamp(0.0, 1.0)
}

/// Whether a position (feet) is inside the car, car floor at `car_y`.
pub fn in_cab(
	p: Vec3,
	car_y: f32
) -> bool {
	p.x > CAB_X0
		&& p.x < CAB_X1 + 0.1
		&& p.z > CAB_Z0
		&& p.z < CAB_Z1
		&& p.y > car_y - 0.3
		&& p.y < car_y + CAB_TOP - 0.5
}

/// Someone standing where the doors would shut on them: the doorway of the floor at `y0`,
/// from just inside the car to just outside the landing doors. (Inside, only where the
/// ride would have to pull them back from the doors: a full car must still leave.)
pub fn in_doorway(
	p: Vec3,
	y0: f32
) -> bool {
	p.x > CAB_X1 - 0.12 - RADIUS + 0.01
		&& p.x < X0 + 0.6
		&& p.z > SH_DOOR.0 - RADIUS
		&& p.z < SH_DOOR.1 + RADIUS
		&& (p.y - y0).abs() < 1.6
}

/// The lobby in front of the landing doors that must stay clear on every floor (x, z).
#[cfg(test)]
pub const LOBBY: (Vec2, Vec2) = (Vec2::new(X0, 1.2), Vec2::new(X0 + 2.0, 4.2));

/// The hall around the doors, for the music: standing here you are "in the lobby".
pub fn in_lobby(
	p: Vec3,
	y0: f32
) -> bool {
	p.x > X0 && p.x < X0 + 6.5 && p.z > 0.0 && p.z < 6.0 && (p.y - y0).abs() < 2.0
}

/// A player's feet kept inside the car (xz), with room for the doors.
pub fn keep_in_cab(p: Vec3) -> Vec3 {
	Vec3::new(
		p.x.clamp(CAB_X0 + RADIUS + 0.05, CAB_X1 - 0.12 - RADIUS),
		p.y,
		p.z.clamp(CAB_Z0 + RADIUS + 0.05, CAB_Z1 - RADIUS - 0.05)
	)
}
