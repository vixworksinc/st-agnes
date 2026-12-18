//! The shaft's footprint, checked against the map's data: every floor repeats it, the
//! doors line up with the opening in the hall wall, and nothing is put in the lobby.

use bevy::prelude::*;

use super::{geom::*, logic::Car};
use crate::maps::extension::{FLOORS, LEVEL, SH_DOOR, SH_X0, SH_X1, SH_Z0, SH_Z1, X0};

const FLOOR_FILES: [&str; 8] = [
	include_str!("../../../assets/maps/extension/floor_0.ron"),
	include_str!("../../../assets/maps/extension/floor_1.ron"),
	include_str!("../../../assets/maps/extension/floor_2.ron"),
	include_str!("../../../assets/maps/extension/floor_3.ron"),
	include_str!("../../../assets/maps/extension/floor_4.ron"),
	include_str!("../../../assets/maps/extension/floor_5.ron"),
	include_str!("../../../assets/maps/extension/floor_6.ron"),
	include_str!("../../../assets/maps/extension/floor_7.ron")
];
const HALL: &str = include_str!("../../../assets/maps/extension/hall_block.ron");
const CORE: &str = include_str!("../../../assets/maps/extension/wing_core.ron");

#[test]
fn every_floor_above_the_ground_has_the_hole_in_its_slab_over_the_shaft() {
	assert_eq!(FLOOR_FILES.len(), FLOORS);
	for (k, f) in FLOOR_FILES.iter().enumerate().skip(1) {
		assert!(
			f.contains("hole: ($SH_X0, $SH_Z0, $SH_X1, $SH_Z1)"),
			"floor {k}: the slab has no hole exactly over the shaft"
		);
		assert!(f.contains("Use(prefab: \"wing_core\")"), "floor {k}: no shaft walls");
	}
	// The ground floor is the car's own floor: no hole to fall through.
	assert!(!FLOOR_FILES[0].contains("hole: ($SH_X0"));
	// The shaft's walls (west and south) are in the core every floor uses.
	assert!(CORE.contains("$SH_X0") && CORE.contains("$SH_Z1"));
}

#[test]
fn the_landing_opening_is_where_the_doors_are_on_every_floor() {
	// One wall prefab serves every floor, with the opening at the doors' z range.
	assert!(HALL.contains("(u: (2, 3.2)"), "the hall wall's lift opening moved");
	assert_eq!((SH_DOOR.0, SH_DOOR.1), (2.0, 3.2));
	// The ground floor's hall wall (the abandoned hall's data) has the same opening, 2.2 m high.
	let dims = include_str!("../../../assets/maps/abandoned/dims.ron");
	assert!(dims.contains("LIFT_Z0 = 2.0") && dims.contains("LIFT_Z1 = 3.2") && dims.contains("LIFT_TOP = 2.2"));
	for f in 0..FLOORS {
		assert!((floor_y(f) - f as f32 * LEVEL).abs() < 1e-4);
	}
}

#[test]
fn the_car_fits_the_shaft_and_the_doorway_sits_in_its_front() {
	assert!(CAB_X0 > SH_X0 && CAB_X1 < SH_X1 && CAB_Z0 > SH_Z0 && CAB_Z1 < SH_Z1);
	assert!(
		CAB_Z0 < SH_DOOR.0 && CAB_Z1 > SH_DOOR.1,
		"the doorway is inside the car's front"
	);
	assert!(CAB_X1 - CAB_X0 > 2.0 && CAB_Z1 - CAB_Z0 > 2.0, "room to stand and turn");
	// The car stays clear of the slabs: its roof is under the next floor's slab.
	assert!(CAB_TOP + 0.5 < LEVEL);
	// The leaves of the landing doors are inside the wall's thickness.
	assert!(LANDING_X < X0 && LANDING_X > X0 - crate::maps::extension::T);
	// Door leaves cover the opening and slide clear of it.
	let c = leaf_centres();
	assert!((c[0] - c[1]).abs() > 0.5);
	assert!((leaf_shift(1.0) - 0.6).abs() < 1e-4);
}

#[test]
fn the_player_stepping_off_the_car_is_never_inside_a_wall() {
	// From the car's inside across the doorway into the hall: the cells in between are the
	// car's own front (with the gap), the landing wall (with the opening) and the hall.
	let w = SH_DOOR.1 - SH_DOOR.0;
	assert!(
		w >= 2.0 * RADIUS + 0.4,
		"the doorway ({w} m) is wide enough to walk through"
	);
	let kept = keep_in_cab(bevy::prelude::Vec3::new(-50.0, 0.0, 50.0));
	assert!(in_cab(kept, 0.0) || kept.y == 0.0);
	assert!(kept.x > CAB_X0 && kept.z < CAB_Z1);
}

#[test]
fn nothing_is_put_in_the_lobby_and_the_guards_route_keeps_out_of_it() {
	let (lo, hi) = LOBBY;
	assert!(lo.x <= X0 + 1e-3 && hi.x - lo.x >= 2.0);
	assert!(
		lo.y <= SH_DOOR.0 - 0.5 && hi.y >= SH_DOOR.1 + 0.5,
		"the lobby covers the doorway with a margin"
	);
	// The hall's dressing reserves it (rooms::hall::reserve_hall).
	let hall = include_str!("../../maps/extension/rooms/hall.rs");
	assert!(hall.contains("plan.keep(Vec2::new(X0, 1.2), Vec2::new(X0 + 2.0, 4.2));"));
	// The guard's ring through the hall passes well clear of the doors.
	for pair in crate::maps::extension::HALL_RING.windows(2).chain(std::iter::once(
		&[
			crate::maps::extension::HALL_RING[crate::maps::extension::HALL_RING.len() - 1],
			crate::maps::extension::HALL_RING[0]
		][..]
	)) {
		let (a, b) = (
			bevy::prelude::Vec2::new(pair[0].0, pair[0].1),
			bevy::prelude::Vec2::new(pair[1].0, pair[1].1)
		);
		let door = bevy::prelude::Vec2::new(X0, DOOR_MID);
		let ab = b - a;
		let t = ((door - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
		let d = (a + ab * t - door).length();
		assert!(d > 2.0, "the patrol passes {d:.2} m from the lift doors");
	}
}

#[test]
fn a_new_car_stands_at_the_ground_floor_with_shut_doors_and_never_traps() {
	let car = Car::new(FLOORS, 0);
	assert_eq!((car.at, car.door), (0, 0.0));
	assert!(!car.passable() && !car.moving());
}

/// Four people standing anywhere a ride would leave them don't hold the doors.
#[test]
fn a_full_car_can_leave_but_not_with_someone_on_the_sill() {
	let y = floor_y(3);
	for n in 0..=40 {
		for m in 0..=40 {
			let p = Vec3::new(
				CAB_X0 + (CAB_X1 - CAB_X0) * n as f32 / 40.0,
				y + 0.08,
				CAB_Z0 + (CAB_Z1 - CAB_Z0) * m as f32 / 40.0
			);
			assert!(!in_doorway(keep_in_cab(p), y), "{p} holds the doors");
		}
	}
	assert!(in_doorway(Vec3::new(CAB_X1, y, 2.6), y));
	assert!(in_doorway(Vec3::new(X0, y, 2.6), y));
}
