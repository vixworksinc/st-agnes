//! Pure helpers: footprint arithmetic, vent positions and naming.

use bevy::prelude::*;

use super::consts::*;

/// A rectangle with holes cut out of it, as a few rectangles.
pub(super) fn cut(
	min: Vec2,
	max: Vec2,
	holes: &[(Vec2, Vec2)]
) -> Vec<(Vec2, Vec2)> {
	let mut out = vec![(min, max)];
	for (hmin, hmax) in holes {
		let mut next = vec![];
		for (a, b) in out {
			if hmin.x >= b.x || hmax.x <= a.x || hmin.y >= b.y || hmax.y <= a.y {
				next.push((a, b));
				continue;
			}
			if hmin.x > a.x {
				next.push((a, Vec2::new(hmin.x, b.y)));
			}
			if hmax.x < b.x {
				next.push((Vec2::new(hmax.x, a.y), b));
			}
			let (x0, x1) = (a.x.max(hmin.x), b.x.min(hmax.x));
			if hmin.y > a.y {
				next.push((Vec2::new(x0, a.y), Vec2::new(x1, hmin.y)));
			}
			if hmax.y < b.y {
				next.push((Vec2::new(x0, hmax.y), Vec2::new(x1, b.y)));
			}
		}
		out = next;
	}
	out
}

/// Where the vents are on floor `k`: (x, side), side -1 = north corridor wall, +1 = south.
pub fn vent_spots(k: usize) -> &'static [(f32, f32)] {
	match k {
		1 => &[(-47.0, -1.0), (-36.5, -1.0), (-28.5, 1.0)],
		2 => &[(-46.0, 1.0), (-37.0, -1.0), (-28.0, 1.0)],
		3 => &[(-47.5, -1.0), (-36.0, 1.0), (-29.0, -1.0)],
		4 => &[(-46.5, 1.0), (-36.5, -1.0), (-28.5, -1.0)],
		5 => &[(-47.0, -1.0), (-37.0, 1.0), (-28.0, 1.0)],
		6 => &[(-46.0, 1.0), (-36.0, -1.0), (-29.0, 1.0)],
		7 => &[(-47.5, -1.0), (-36.5, 1.0), (-28.5, -1.0)],
		_ => &[]
	}
}

/// Room number: floor, then room (G for the ground floor, as the map counts them).
pub(super) fn room_no(
	k: usize,
	idx: usize
) -> String {
	if k == 0 {
		format!("G{idx:02}")
	} else {
		format!("{k}{idx:02}")
	}
}

/// The floor as the signs (and the map) name it.
pub(super) fn floor_name(k: usize) -> String {
	if k == 0 {
		"Ground floor".into()
	} else {
		format!("Floor {k}")
	}
}

/// Whether a spot on a corridor wall (side -1 north, 1 south) is solid wall: not a doorway or a vent.
pub(crate) fn wall_clear(
	y0: f32,
	x: f32,
	side: f32,
	half: f32
) -> bool {
	let k = (y0 / LEVEL).round() as usize;
	let doors: &[f32] = if side < 0.0 {
		&[-42.0, -25.0, SMID]
	} else {
		&[-42.0, -22.0]
	};
	doors.iter().all(|d| (x - d).abs() > 0.9 + half)
		&& vent_spots(k)
			.iter()
			.all(|(vx, s)| *s != side || (x - vx).abs() > VENT_W + 0.15 + half)
}
