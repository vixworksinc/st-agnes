//! The school on paper: its rooms, where the doors are, and the guards' way round it. It
//! stands on the hospital's plot (`story::BUILDING`), three storeys of `LEVEL` each, with a
//! corridor down the middle and a staircase near either end.

use bevy::prelude::*;

use crate::maps::extension::LEVEL;

pub const FLOORS: usize = 3;
/// Inside faces of the outer walls.
pub const X0: f32 = -52.0;
pub const X1: f32 = 12.0;
pub const Z: f32 = 8.0;
/// Half the corridor's width, and how thick its walls are.
pub const CORR: f32 = 1.8;
pub const T: f32 = 0.16;
/// The gym's end wall: west of it, two storeys of gym.
pub const GYM: f32 = -30.0;
/// The stairwells' west sides; each is 6 m wide.
pub const STAIRS: [f32; 2] = [-18.3, 6.0];
pub const STAIR_W: f32 = 6.0;
/// The stairs' hole in the floor, across z: the far wall to here.
pub const HOLE: f32 = -2.4;
/// Where a flight meets the half landing.
pub const TURN: f32 = -6.4;
/// The way in: across x, in the north wall.
pub const FRONT: (f32, f32) = (0.0, 3.0);
/// The gym's fire door: across z, in the west wall.
pub const FIRE: (f32, f32) = (3.8, 5.4);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
	Class,
	Lab,
	Library,
	Cafeteria,
	Kitchen,
	Music,
	Nurse,
	Office,
	Changing,
	Store,
	Computers,
	Art
}

#[derive(Clone, Copy, Debug)]
pub struct Room {
	pub name:  &'static str,
	pub floor: usize,
	pub x0:    f32,
	pub x1:    f32,
	/// -1 the front of the building, 1 the back.
	pub side:  f32,
	pub kind:  Kind
}

impl Room {
	/// The middle of its doorway.
	pub fn door(&self) -> f32 {
		self.x0 + 2.1
	}
	pub fn y(&self) -> f32 {
		self.floor as f32 * LEVEL
	}
}

#[rustfmt::skip]
pub fn rooms() -> Vec<Room> {
	use Kind::*;
	let r = |floor, side, x0, x1, name, kind| Room { name, floor, x0, x1, side, kind };
	vec![
		r(0, -1.0, -30.0, -24.2, "Changing room", Changing),
		r(0, -1.0, -24.2, -18.3, "Storeroom", Store),
		r(0, -1.0, -12.3, -3.0, "Main office", Office),
		r(0, 1.0, -30.0, -12.0, "Cafeteria", Cafeteria),
		r(0, 1.0, -12.0, -3.0, "Kitchen", Kitchen),
		r(0, 1.0, -3.0, 4.5, "Music room", Music),
		r(0, 1.0, 4.5, 12.0, "Nurse's office", Nurse),
		r(1, -1.0, -30.0, -18.3, "Room 101", Class),
		r(1, -1.0, -12.3, -3.0, "Staff room", Office),
		r(1, -1.0, -3.0, 6.0, "Principal's office", Office),
		r(1, 1.0, -30.0, -12.0, "Library", Library),
		r(1, 1.0, -12.0, -3.0, "Room 102", Class),
		r(1, 1.0, -3.0, 4.5, "Computer room", Computers),
		r(1, 1.0, 4.5, 12.0, "Room 103", Class),
		r(2, -1.0, -52.0, -41.0, "Art room", Art),
		r(2, -1.0, -41.0, -30.0, "Room 201", Class),
		r(2, -1.0, -30.0, -18.3, "Room 202", Class),
		r(2, -1.0, -12.3, -3.0, "Room 203", Class),
		r(2, -1.0, -3.0, 6.0, "Room 204", Class),
		r(2, 1.0, -52.0, -41.0, "Science lab", Lab),
		r(2, 1.0, -41.0, -30.0, "Room 205", Class),
		r(2, 1.0, -30.0, -21.0, "Room 206", Class),
		r(2, 1.0, -21.0, -12.0, "Biology lab", Lab),
		r(2, 1.0, -12.0, -3.0, "Room 207", Class),
		r(2, 1.0, -3.0, 4.5, "Exam room", Class),
		r(2, 1.0, 4.5, 12.0, "Detention", Class),
	]
}

/// The corridor's west end on a floor.
pub fn corridor_from(floor: usize) -> f32 {
	if floor == 2 {
		X0
	} else {
		GYM
	}
}

/// The guards' graph: points, and which lead to which.
pub fn graph() -> (Vec<Vec3>, Vec<(usize, usize)>) {
	let mut nodes: Vec<Vec3> = Vec::new();
	let mut edges = Vec::new();
	let mut corridors: Vec<Vec<usize>> = Vec::new();
	let rooms = rooms();
	for floor in 0..FLOORS {
		let y = floor as f32 * LEVEL;
		let mut xs: Vec<f32> = rooms.iter().filter(|r| r.floor == floor).map(Room::door).collect();
		for s in STAIRS {
			xs.extend([s + 1.5, s + 4.55]);
		}
		let from = corridor_from(floor) + 1.5;
		xs.extend((0..).map(|i| from + i as f32 * 4.0).take_while(|x| *x < X1 - 1.0));
		if floor == 0 {
			xs.push((FRONT.0 + FRONT.1) * 0.5);
		}
		xs.sort_by(f32::total_cmp);
		xs.dedup_by(|a, b| (*a - *b).abs() < 0.05);
		let line: Vec<usize> = xs
			.iter()
			.map(|x| {
				nodes.push(Vec3::new(*x, y, 0.0));
				nodes.len() - 1
			})
			.collect();
		edges.extend(line.windows(2).map(|w| (w[0], w[1])));
		corridors.push(line);
	}
	let by = |nodes: &[Vec3], floor: usize, x: f32| {
		*corridors[floor]
			.iter()
			.min_by(|a, b| (nodes[**a].x - x).abs().total_cmp(&(nodes[**b].x - x).abs()))
			.unwrap()
	};
	for r in &rooms {
		let (y, s, d) = (r.y(), r.side, r.door());
		let from = by(&nodes, r.floor, d);
		let inside = spur(&mut nodes, &mut edges, from, &[Vec3::new(d, y, s * 2.8)]);
		spur(&mut nodes, &mut edges, inside, &[Vec3::new(d, y, s * 5.2)]);
		spur(
			&mut nodes,
			&mut edges,
			inside,
			&[
				Vec3::new((r.x0 + r.x1) * 0.5 + 0.5, y, s * 2.8),
				Vec3::new(r.x1 - 1.2, y, s * 2.8)
			]
		);
	}
	// The gym, and the entrance hall.
	let end = by(&nodes, 0, GYM);
	spur(
		&mut nodes,
		&mut edges,
		end,
		&[
			Vec3::new(GYM - 2.0, 0.0, 0.0),
			Vec3::new(-41.0, 0.0, 0.0),
			Vec3::new(-49.0, 0.0, 0.0),
			Vec3::new(-49.0, 0.0, 4.6)
		]
	);
	let front = (FRONT.0 + FRONT.1) * 0.5;
	let hall = by(&nodes, 0, front);
	spur(&mut nodes, &mut edges, hall, &[Vec3::new(front, 0.0, -5.5)]);
	for x in STAIRS {
		for floor in 0..FLOORS - 1 {
			let (y, half) = (floor as f32 * LEVEL, LEVEL * 0.5);
			let (up, down) = (x + 1.5, x + 4.55);
			let from = by(&nodes, floor, up);
			let top = spur(
				&mut nodes,
				&mut edges,
				from,
				&[
					Vec3::new(up, y, HOLE + 0.1),
					Vec3::new(up, y + half, TURN),
					Vec3::new(up, y + half, TURN - 0.8),
					Vec3::new(down, y + half, TURN - 0.8),
					Vec3::new(down, y + half, TURN),
					Vec3::new(down, y + LEVEL, HOLE + 0.1)
				]
			);
			let to = by(&nodes, floor + 1, down);
			edges.push((top, to));
		}
	}
	(nodes, edges)
}

/// A line of points off one that's there already; returns the last.
fn spur(
	nodes: &mut Vec<Vec3>,
	edges: &mut Vec<(usize, usize)>,
	mut from: usize,
	points: &[Vec3]
) -> usize {
	for p in points {
		nodes.push(*p);
		edges.push((from, nodes.len() - 1));
		from = nodes.len() - 1;
	}
	from
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rooms_on_a_side_never_overlap_each_other_or_the_stairs() {
		let rooms = rooms();
		for (i, a) in rooms.iter().enumerate() {
			assert!(a.x1 - a.x0 > 5.0, "{}", a.name);
			for b in rooms[i + 1..].iter().filter(|b| b.floor == a.floor && b.side == a.side) {
				assert!(a.x1 <= b.x0 || b.x1 <= a.x0, "{} and {}", a.name, b.name);
			}
			if a.side < 0.0 {
				for s in STAIRS {
					assert!(a.x1 <= s + 0.001 || a.x0 >= s + STAIR_W - 0.001, "{} is in the stairs", a.name);
				}
			}
		}
	}

	#[test]
	fn every_point_can_be_walked_to() {
		let (nodes, edges) = graph();
		let nav = crate::guard::NavGraph::new(nodes.clone(), edges, 0, 0);
		for n in 1..nodes.len() {
			assert!(!nav.path(0, n).is_empty(), "{n} at {}", nodes[n]);
		}
	}

	#[test]
	fn there_are_rooms_enough_for_the_files_on_every_floor() {
		for f in 0..FLOORS {
			assert!(rooms().iter().filter(|r| r.floor == f).count() >= 6);
		}
	}
}
