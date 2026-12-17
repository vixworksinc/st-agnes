//! Dimensions, coordinates and name tables of the wing and its basement.

use bevy::prelude::*;

use crate::world::Aabb;

// Same frame as the hall (see abandoned.rs).
pub const X0: f32 = -12.0;

pub(super) const X1: f32 = 12.0;

pub(super) const Z0: f32 = -8.0;

pub(super) const Z1: f32 = 8.0;

pub const T: f32 = 0.3;

pub(super) const ROOF: f32 = 0.35;

/// Floor-to-floor height. Floor k's slab top is at k * LEVEL.
pub const LEVEL: f32 = 4.95;

pub const FLOORS: usize = 8;

/// West end of the wing.
pub const WX0: f32 = -52.0;

/// Stairwell, north side of the wing's east end.
pub(super) const SX0: f32 = -18.3;

pub(super) const SX1: f32 = X0 - T;

pub(super) const SMID: f32 = -15.3;

pub(super) const STRIP: f32 = -2.4; // stairwell landing strip runs z STRIP..-1.2

pub(super) const FLIGHT_END: f32 = -6.4;

pub const CORR: f32 = 1.2; // corridor half width

pub const PART: f32 = 0.1; // partition half thickness

// The lift shaft, in the south-east wing room: the only way from the ground floor
// to the first (the ground-floor stairs are buried). Interior bounds.
pub const SH_X0: f32 = -15.0;

pub const SH_X1: f32 = X0 - T;

pub const SH_Z0: f32 = CORR + PART;

pub const SH_Z1: f32 = 3.9;

/// The landing doors' opening, along z, in the wall onto the main hall (east side).
pub const SH_DOOR: (f32, f32) = (2.0, 3.2);

pub const SHAFT: Aabb = Aabb {
	min: Vec3::new(SH_X0 - 0.2, -1.0, SH_Z0),
	max: Vec3::new(SH_X1, 30.0, SH_Z1 + 0.2)
};

pub(super) const VENT_W: f32 = 0.45;

pub(super) const VENT_H: f32 = 0.72;

pub(super) const VENT_DEPTH: f32 = 1.5;

/// The security office: floor 2, the north-east wing room.
pub const CONTROL_ROOM: Aabb = Aabb {
	min: Vec3::new(-32.0, 2.0 * LEVEL - 0.5, Z0),
	max: Vec3::new(SX0, 3.0 * LEVEL - ROOF, -CORR)
};

// ---- the basement ------------------------------------------------------------------
/// Basement floor and ceiling (the underside of the ground slab).
pub(super) const BY: f32 = -4.2;

pub(super) const BC: f32 = -1.0;

/// The stairs down run west from the ground-floor corridor: their head and their
/// foot (the hole in the slab above them is data).
pub(super) const STAIR_TOP: f32 = -43.4;

pub(super) const STAIR_FOOT: f32 = -50.4;

/// The basement's east wall: it only runs under the west half of the wing.
pub(super) const BX1: f32 = -32.0;

/// Doors off the foot of the stairs into the two rooms.
pub(super) const BDOOR: f32 = -51.2;

/// Each floor's department, for its directory board.
pub(super) const DEPARTMENTS: [&str; FLOORS] = [
	"Admissions",
	"General medicine",
	"Surgery",
	"Administration",
	"Outpatients",
	"Maternity",
	"Psychiatry",
	"Archive & services"
];

/// What the corridor's east end leads to on each floor.
pub(super) const HALLS: [&str; FLOORS] = [
	"Main hall",
	"Nurses' station",
	"Surgery",
	"Administration",
	"Outpatients",
	"Maternity unit",
	"Psychiatric unit",
	"Stores"
];

/// The wing rooms' doors: (room index, x, side of the corridor: -1 north, +1 south).
pub(super) const DOORS: [(usize, f32, f32); 4] = [(1, -42.0, -1.0), (2, -25.0, -1.0), (3, -42.0, 1.0), (4, -22.0, 1.0)];

/// Where the MKULTRA room's door is, along the boiler room's corridor wall.
pub(super) const MK_DOOR: f32 = -32.95;

/// The room: the space under the ground floor's corridor, east of the stairs, walled off at MK_WEST.
pub(super) const MK_WEST: f32 = -38.0;

pub(super) const ROOM_NAMES: [[&str; 5]; FLOORS] = [
	// [hall block, wing NW, wing NE, wing SW, wing SE]; floor 1's hall block rooms are named in abandoned.rs.
	// One department to a floor, each hall with its nurses' station in the middle.
	// Ground: admissions and outpatients' diagnostics.
	["", "Reception", "Records room", "X-ray room", "Pharmacy"],
	// First: general medical wards.
	["Nurses' station", "Ward B", "Treatment room", "Day room", "Ward C"],
	// Second: surgery, with the blood bank beside the theatre.
	[
		"Surgery floor",
		"Operating theatre",
		"Security office",
		"Recovery ward",
		"Blood bank"
	],
	// Third: administration.
	[
		"Administration",
		"Director's office",
		"Board room",
		"Chapel",
		"Medical records"
	],
	// Fourth: outpatients and the isolation unit.
	[
		"Outpatients",
		"Consulting room",
		"Ward D",
		"Isolation ward",
		"Sluice room"
	],
	// Fifth: maternity.
	[
		"Maternity unit",
		"Maternity ward",
		"Nursery",
		"Delivery room",
		"Special care baby unit"
	],
	// Sixth: the psychiatric unit.
	[
		"Psychiatric unit",
		"Psychiatric ward",
		"Matron's office",
		"Padded cells",
		"Dormitory"
	],
	// Top: what nobody wanted to see - the archive, laundry, the porter's room, the plant.
	["Top floor", "Archive", "Laundry", "Staff quarters", "Plant room"]
];

/// The guard's patrol ring through each upper hall (x, z): it keeps well clear of the lift's
/// doors in the west wall (`lift` tests that).
pub const HALL_RING: [(f32, f32); 8] = [
	(-10.5, 0.0),
	(-8.0, -4.0),
	(-1.0, -5.5),
	(4.0, -4.0),
	(8.5, 0.0),
	(8.0, 6.2),
	(-1.0, 6.4),
	(-8.0, 5.5)
];
