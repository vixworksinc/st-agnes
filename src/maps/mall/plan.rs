//! The mall on paper: three storeys round an oval atrium, every shop on the same eight metre
//! grid, staff corridors along the back. The front stands where the hospital's does.

use bevy::prelude::*;

use crate::maps::extension::LEVEL;

pub const FLOORS: usize = 3;
pub const X0: f32 = -52.0;
pub const X1: f32 = 12.0;
/// The front wall; the shop fronts either side of the concourse; the staff corridor; the back.
pub const Z0: f32 = -8.0;
pub const NORTH: f32 = 0.0;
pub const SOUTH: f32 = 20.0;
pub const STAFF: f32 = 28.0;
pub const Z1: f32 = 31.0;
pub const MID: f32 = (NORTH + SOUTH) * 0.5;
/// How deep a shop is, and the height of the ceilings out in the concourse.
pub const DEEP: f32 = 8.0;
pub const SOFFIT: f32 = 4.15;
/// The ways into the hallway to the staff corridor: across x, on the south side.
pub const PASSAGE: (f32, f32) = (-9.5, -6.5);
/// The staff stairs: bottom and top (x), and the side they're on (z).
pub const FLIGHT: (f32, f32) = (-41.1, -49.5);
pub const FLIGHT_Z: f32 = 29.5;
pub const LANE: f32 = 28.85;
/// The loading door, stuck part way: across x, in the back wall; and how high it's stuck.
pub const DOCK: (f32, f32) = (-2.4, 0.2);
pub const DOCK_GAP: f32 = 1.32;
/// Escalators: where each starts and gets to (x), and from which floor.
pub const RIDES: [(f32, f32, usize); 2] = [(-32.9, -41.5, 0), (-6.9, 1.6, 1)];
/// The middles of a pair's two stairs (z), and half the width of one.
pub const LANES: [f32; 2] = [MID - 1.0, MID + 1.0];
pub const STEP_W: f32 = 0.52;
pub const FOUNTAIN: (Vec2, f32) = (Vec2::new(-20.0, MID), 2.9);

/// A hole in a floor with round ends: its middle, and half its length and width.
#[derive(Clone, Copy)]
pub struct Oval {
	pub c: Vec2,
	pub a: f32,
	pub b: f32
}

const SQUARE: f32 = 2.5;

impl Oval {
	/// `n` points round it.
	pub fn ring(
		&self,
		n: usize
	) -> Vec<Vec2> {
		(0..n)
			.map(|i| {
				let t = i as f32 / n as f32 * std::f32::consts::TAU;
				let d = Vec2::new(self.a * t.cos(), self.b * t.sin()).normalize();
				let r = ((d.x / self.a).abs().powf(SQUARE) + (d.y / self.b).abs().powf(SQUARE)).powf(-1.0 / SQUARE);
				self.c + d * r
			})
			.collect()
	}

	/// How far either side of the middle it reaches at `x`.
	pub fn half(
		&self,
		x: f32
	) -> f32 {
		let k = 1.0 - ((x - self.c.x) / self.a).abs().min(1.0).powf(SQUARE);
		self.b * k.powf(1.0 / SQUARE)
	}

	pub fn grown(
		&self,
		by: f32
	) -> Oval {
		Oval {
			c: self.c,
			a: self.a + by,
			b: self.b + by
		}
	}
}

/// The atrium's hole in a floor (and in the roof, `FLOORS`).
pub fn void(floor: usize) -> Oval {
	let (w, e) = (-42.0, if floor == 1 { -10.6 } else { 2.0 });
	Oval {
		c: Vec2::new((w + e) * 0.5, MID),
		a: (e - w) * 0.5,
		b: 6.0
	}
}

/// The big round columns, on the edge of the widest hole.
pub fn columns() -> Vec<Vec2> {
	let v = void(2);
	[-36.0f32, -28.0, -20.0, -12.0, -4.0]
		.iter()
		.flat_map(|x| [-1.0f32, 1.0].map(|s| Vec2::new(*x, MID + s * (v.half(*x) + 0.25))))
		.collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
	/// Shut: a lit window and nothing behind it.
	Window,
	Records,
	Arcade,
	Security,
	Screens,
	Market,
	Video,
	Toys,
	Pharmacy,
	Cafe,
	Books,
	Shoes,
	Clothes,
	Furniture,
	Jewels
}

#[derive(Clone, Copy, Debug)]
pub struct Unit {
	pub name:  &'static str,
	pub floor: usize,
	/// -1 the front side, 1 the back.
	pub side:  f32,
	pub x0:    f32,
	pub x1:    f32,
	pub kind:  Kind
}

impl Unit {
	/// The middle of its doorway.
	pub fn door(&self) -> f32 {
		self.x0 + 4.0
	}
	pub fn y(&self) -> f32 {
		self.floor as f32 * LEVEL
	}
	pub fn open(&self) -> bool {
		self.kind != Kind::Window
	}
	/// `t` metres in from its front.
	pub fn z(
		&self,
		t: f32
	) -> f32 {
		if self.side < 0.0 {
			NORTH - t
		} else {
			SOUTH + t
		}
	}
}

#[rustfmt::skip]
pub fn units() -> Vec<Unit> {
	use Kind::*;
	let u = |floor, side, x0, x1, name, kind| Unit { name, floor, side, x0, x1, kind };
	vec![
		u(0, -1.0, -52.0, -44.0, "ORSINO", Window),
		u(0, -1.0, -44.0, -28.0, "SIDE B RECORDS", Records),
		u(0, -1.0, -28.0, -20.0, "PIXEL PIER", Arcade),
		u(0, -1.0, -20.0, -12.0, "AUTOPHOBIA", Clothes),
		u(0, -1.0, -12.0, -4.0, "SECURITY", Security),
		u(0, -1.0, 4.0, 12.0, "TELEVISTA", Screens),
		u(0, 1.0, -52.0, -36.0, "GREENFARE", Market),
		u(0, 1.0, -36.0, -28.0, "LING LEAN", Clothes),
		u(0, 1.0, -28.0, -20.0, "REWIND VIDEO", Video),
		u(0, 1.0, -20.0, -12.0, "TOYLOFT", Toys),
		u(0, 1.0, -4.0, 4.0, "NORDHALL", Window),
		u(0, 1.0, 4.0, 12.0, "WELLMORE PHARMACY", Pharmacy),
		u(1, -1.0, -52.0, -36.0, "CINNAMON ROW", Cafe),
		u(1, -1.0, -36.0, -28.0, "MIRABELLE", Window),
		u(1, -1.0, -28.0, -20.0, "FIRST CHAPTER", Books),
		u(1, -1.0, -20.0, -12.0, "KESTRELLE", Window),
		u(1, -1.0, -12.0, -4.0, "LONGSTRIDE", Shoes),
		u(1, -1.0, -4.0, 4.0, "OPTIQUE 20", Window),
		u(1, -1.0, 4.0, 12.0, "CIRCUITRY", Screens),
		u(1, 1.0, -52.0, -44.0, "SOLENNA", Window),
		u(1, 1.0, -44.0, -28.0, "HARLOWE", Clothes),
		u(1, 1.0, -28.0, -20.0, "PETALUNA", Window),
		u(1, 1.0, -20.0, -12.0, "LITTLE ACRES", Toys),
		u(1, 1.0, -4.0, 4.0, "HEARTHSTEAD", Furniture),
		u(1, 1.0, 4.0, 12.0, "VANTERRE", Window),
		u(2, -1.0, -52.0, -36.0, "THE FOOD HALL", Cafe),
		u(2, -1.0, -36.0, -28.0, "ELOWEN", Window),
		u(2, -1.0, -28.0, -12.0, "GRANDISON", Clothes),
		u(2, -1.0, -12.0, -4.0, "BRASSWAY", Window),
		u(2, -1.0, -4.0, 4.0, "HOURGLASS", Jewels),
		u(2, -1.0, 4.0, 12.0, "MARLOWE", Window),
		u(2, 1.0, -52.0, -44.0, "ISOLDE", Window),
		u(2, 1.0, -44.0, -28.0, "THE LONG SHELF", Books),
		u(2, 1.0, -28.0, -20.0, "TESSARO", Window),
		u(2, 1.0, -20.0, -12.0, "WALKABOUT", Shoes),
		u(2, 1.0, -4.0, 4.0, "SOFT FURNISHINGS", Furniture),
		u(2, 1.0, 4.0, 12.0, "CORVELLE", Window),
	]
}

struct Net {
	nodes: Vec<Vec3>,
	edges: Vec<(usize, usize)>
}

impl Net {
	fn add(
		&mut self,
		p: Vec3
	) -> usize {
		self.nodes.push(p);
		self.nodes.len() - 1
	}
	/// A line of points on from `from`; the last of them.
	fn on(
		&mut self,
		mut from: usize,
		points: &[Vec3]
	) -> usize {
		for p in points {
			let n = self.add(*p);
			self.edges.push((from, n));
			from = n;
		}
		from
	}
	/// Points along x, joined up.
	fn lane(
		&mut self,
		mut xs: Vec<f32>,
		y: f32,
		z: f32
	) -> Vec<usize> {
		xs.sort_by(f32::total_cmp);
		xs.dedup_by(|a, b| (*a - *b).abs() < 0.1);
		let line: Vec<usize> = xs.into_iter().map(|x| self.add(Vec3::new(x, y, z))).collect();
		self.edges.extend(line.windows(2).map(|w| (w[0], w[1])));
		line
	}
	fn by(
		&self,
		line: &[usize],
		x: f32
	) -> usize {
		*line
			.iter()
			.min_by(|a, b| (self.nodes[**a].x - x).abs().total_cmp(&(self.nodes[**b].x - x).abs()))
			.unwrap()
	}
}

/// Where the concourse can be crossed on each floor.
const CROSS: [&[f32]; 3] = [&[-48.5, -26.0, -14.0, 7.5], &[-48.5, 7.5], &[-48.5, 7.5]];

/// The guards' graph: points, and which lead to which.
pub fn graph() -> (Vec<Vec3>, Vec<(usize, usize)>) {
	let mut n = Net {
		nodes: Vec::new(),
		edges: Vec::new()
	};
	let units = units();
	let mut lanes: Vec<[Vec<usize>; 3]> = Vec::new();
	for (f, cross) in CROSS.iter().enumerate() {
		let y = f as f32 * LEVEL;
		let grid = || (0..16).map(|i| X0 + 2.0 + i as f32 * 4.0);
		let doors = |s: f32| units.iter().filter(move |u| u.floor == f && u.side == s && u.open()).map(Unit::door);
		let mut a: Vec<f32> = grid().chain(doors(-1.0)).chain(cross.iter().copied()).collect();
		if f == 0 {
			a.push(1.5);
		}
		let mid = (PASSAGE.0 + PASSAGE.1) * 0.5;
		let b: Vec<f32> = grid().chain(doors(1.0)).chain(cross.iter().copied()).chain([mid]).collect();
		let c: Vec<f32> = grid().chain(doors(1.0)).chain([mid, FLIGHT.0 + 0.6, FLIGHT.1 - 0.9]).collect();
		let (a, b, c) = (n.lane(a, y, NORTH + 1.7), n.lane(b, y, SOUTH - 1.7), n.lane(c, y, LANE));
		for x in *cross {
			let (p, q) = (n.by(&a, *x), n.by(&b, *x));
			let end = n.on(p, &[Vec3::new(*x, y, MID - 4.5), Vec3::new(*x, y, MID), Vec3::new(*x, y, MID + 4.5)]);
			n.edges.push((end, q));
		}
		let (p, q) = (n.by(&b, mid), n.by(&c, mid));
		let end = n.on(p, &[Vec3::new(mid, y, SOUTH + 2.0), Vec3::new(mid, y, SOUTH + 5.5)]);
		n.edges.push((end, q));
		for u in units.iter().filter(|u| u.floor == f && u.open()) {
			let d = u.door();
			let from = n.by(if u.side < 0.0 { &a } else { &b }, d);
			let at = |x: f32, t: f32| Vec3::new(x, y, u.z(t));
			let mid = n.on(from, &[at(d, 1.2), at(d, 4.0)]);
			let back = n.on(mid, &[at(d, 6.8)]);
			n.on(mid, &[at(u.x0 + 1.0, 4.0)]);
			if u.x1 - u.x0 > 12.0 {
				n.on(mid, &[at(d + 4.0, 4.0), at(d + 8.0, 4.0), at(u.x1 - 1.0, 4.0)]);
			} else {
				n.on(mid, &[at(u.x1 - 1.0, 4.0)]);
			}
			if u.side > 0.0 {
				let q = n.by(&c, d);
				n.edges.push((back, q));
			}
		}
		lanes.push([a, b, c]);
	}
	// The way in.
	let p = n.by(&lanes[0][0], 1.5);
	n.on(p, &[Vec3::new(1.5, 0.0, -2.0), Vec3::new(1.5, 0.0, -6.0)]);
	// The staff stairs.
	for f in 0..FLOORS - 1 {
		let (y, z) = (f as f32 * LEVEL, (FLIGHT_Z + Z1) * 0.5);
		let p = n.by(&lanes[f][2], FLIGHT.0 + 0.6);
		let q = n.by(&lanes[f + 1][2], FLIGHT.1 - 0.9);
		let end = n.on(
			p,
			&[
				Vec3::new(FLIGHT.0 + 0.6, y, z),
				Vec3::new(FLIGHT.0 + 0.1, y, z),
				Vec3::new(FLIGHT.1 - 0.1, y + LEVEL, z),
				Vec3::new(FLIGHT.1 - 0.9, y + LEVEL, z)
			]
		);
		n.edges.push((end, q));
	}
	// And the escalators, to the nearest crossing at either end.
	for (from, to, f) in RIDES {
		let y = f as f32 * LEVEL;
		let d = (to - from).signum();
		let near = |n: &Net, p: Vec3| {
			(0..n.nodes.len())
				.filter(|i| (n.nodes[*i].y - p.y).abs() < 0.1 && (n.nodes[*i].z - MID).abs() < 0.1)
				.min_by(|a, b| n.nodes[*a].distance(p).total_cmp(&n.nodes[*b].distance(p)))
				.unwrap()
		};
		let (a, b) = (Vec3::new(from - d * 1.4, y, MID), Vec3::new(to + d * 1.4, y + LEVEL, MID));
		let (p, q) = if f == 1 {
			// (The first floor's hole ends just there: round to it from the side.)
			let a1 = n.by(&lanes[1][0], from - d * 1.6);
			(a1, near(&n, b))
		} else {
			(near(&n, a), near(&n, b))
		};
		for z in LANES {
			let foot = if f == 1 {
				vec![Vec3::new(from - 1.6, y, MID - 3.4), Vec3::new(from - 1.6, y, z)]
			} else {
				vec![Vec3::new(from - d * 0.5, y, z)]
			};
			let end = n.on(
				p,
				&[foot, vec![
					Vec3::new(from, y, z),
					Vec3::new(to, y + LEVEL, z),
					Vec3::new(to + d * 0.9, y + LEVEL, z)
				]]
				.concat()
			);
			n.edges.push((end, q));
		}
	}
	(n.nodes, n.edges)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_shop_is_on_the_grid_and_none_overlap() {
		let all = units();
		for (i, a) in all.iter().enumerate() {
			assert!(((a.x0 - X0) / 8.0).fract() == 0.0 && ((a.x1 - X0) / 8.0).fract() == 0.0, "{}", a.name);
			for b in all[i + 1..].iter().filter(|b| b.floor == a.floor && b.side == a.side) {
				assert!(a.x1 <= b.x0 || b.x1 <= a.x0, "{} and {}", a.name, b.name);
			}
			if a.side > 0.0 {
				assert!(a.x1 <= PASSAGE.0 || a.x0 >= PASSAGE.1, "{}", a.name);
			}
		}
		for f in 0..FLOORS {
			assert!(all.iter().filter(|u| u.floor == f && u.open()).count() >= 5);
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
	fn the_balconies_are_wide_enough_to_walk() {
		for f in 1..FLOORS {
			for p in void(f).ring(96) {
				assert!(p.y > NORTH + 3.5 && p.y < SOUTH - 3.5 && p.x > X0 + 3.0 && p.x < X1 - 3.0);
			}
		}
	}
}
