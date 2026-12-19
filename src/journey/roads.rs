//! The map the whole story happens on: one stretch of country, seven kilometres of it, with the
//! hardware store, the mall, the school and the hospital standing along the roads that join them.
//!
//! Everything here is in the map's own coordinates (metres, x east, z south). The levels were
//! each built round their own origin, so the one you're at is the origin of the world while
//! you're there, and the rest of the country is laid out round it (`Site::at`).

use std::{collections::HashMap, sync::OnceLock};

use bevy::prelude::*;

use crate::textures::{fbm2, smoothstep};

/// The three places with something in them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Site {
	Mall,
	School,
	Hospital
}

pub const SITES: [Site; 3] = [Site::Mall, Site::School, Site::Hospital];

impl Site {
	/// Where its own origin is on the map.
	pub fn at(self) -> Vec2 {
		match self {
			Site::Mall => Vec2::new(2150.0, 620.0),
			Site::School => Vec2::new(4750.0, 600.0),
			Site::Hospital => Vec2::new(6900.0, 900.0)
		}
	}
}

/// Where the hardware store stands: the middle of its front wall, which faces the road (-z).
pub const STORE: Vec2 = Vec2::new(1506.0, 470.0);
/// Its car park: x from, to; z from, to.
pub const STORE_LOT: (f32, f32, f32, f32) = (1482.0, 1534.0, 439.0, 466.0);
/// Where roads meet: the tarmac widens out to take the corner (where, how far round).
pub const APRONS: [(Vec2, f32); 3] = [
	(Vec2::new(1250.0, 426.0), 13.0),
	(Vec2::new(1668.0, 436.0), 12.0),
	(Vec2::new(4080.0, 406.0), 13.0)
];
/// Half the ground a level brings with it.
pub const TILE: f32 = 160.0;
/// Where the spur off the road into a level's car park is, from the level's origin.
const SPUR_X: f32 = -6.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
	/// Two lanes one way.
	Motorway,
	Ramp,
	/// One lane each way.
	County,
	/// Two ruts through the woods.
	Trail
}

impl Kind {
	/// Half the tarmac's width.
	pub fn half(self) -> f32 {
		match self {
			Kind::Motorway => 5.9,
			Kind::Ramp => 3.3,
			Kind::County => 3.8,
			Kind::Trail => 2.5
		}
	}
	/// How far past the tarmac there's grass before there's something to hit.
	pub fn verge(self) -> f32 {
		match self {
			Kind::Motorway => 2.3,
			Kind::Ramp => 2.6,
			Kind::County => 3.4,
			Kind::Trail => 1.5
		}
	}
}

#[derive(Clone, Copy, Debug)]
pub struct Pt {
	pub p:    Vec3,
	/// Which way it goes there, on the flat.
	pub t:    Vec2,
	/// How far along it is.
	pub s:    f32,
	/// Up on a bridge.
	pub deck: bool
}

impl Pt {
	pub fn flat(&self) -> Vec2 {
		Vec2::new(self.p.x, self.p.z)
	}
	/// To the right of the way it goes.
	pub fn right(&self) -> Vec2 {
		Vec2::new(-self.t.y, self.t.x)
	}
}

pub struct Road {
	pub kind: Kind,
	pub name: &'static str,
	pub pts:  Vec<Pt>
}

/// The lane you leave or join by: how far its middle is from the motorway's.
pub const AUX: f32 = 6.15;
/// Metres between a road's points.
pub const STEP: f32 = 3.0;

impl Road {
	pub fn len(&self) -> f32 {
		self.pts.last().map_or(0.0, |p| p.s)
	}
	/// The road `s` metres along.
	pub fn at(
		&self,
		s: f32
	) -> Pt {
		at(&self.pts, s)
	}
}

/// A line of points `s` metres along (they're evenly spaced but for the last).
pub fn at(
	pts: &[Pt],
	s: f32
) -> Pt {
	let s = s.clamp(0.0, pts[pts.len() - 1].s);
	let mut i = ((s / STEP) as usize).min(pts.len() - 2);
	while i > 0 && pts[i].s > s {
		i -= 1;
	}
	while i + 2 < pts.len() && pts[i + 1].s < s {
		i += 1;
	}
	let (a, b) = (pts[i], pts[i + 1]);
	let k = ((s - a.s) / (b.s - a.s).max(1e-4)).clamp(0.0, 1.0);
	Pt {
		p: a.p.lerp(b.p, k),
		t: a.t.lerp(b.t, k).normalize_or(a.t),
		s,
		deck: a.deck
	}
}

/// What to do at a point of the way there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turn {
	Left,
	Right,
	KeepRight,
	Merge,
	Arrive
}

/// The way from one stop to the next, down the middle of your lane.
pub struct Leg {
	pub pts:   Vec<Pt>,
	/// (how far along, what, onto where)
	pub turns: Vec<(f32, Turn, &'static str)>,
	/// The limit (m/s) from so far along.
	pub limit: Vec<(f32, f32)>
}

impl Leg {
	pub fn len(&self) -> f32 {
		self.pts.last().map_or(0.0, |p| p.s)
	}
	/// The nearest point to `p`, looking only near `from` metres along (or everywhere).
	pub fn nearest(
		&self,
		p: Vec2,
		from: Option<f32>
	) -> (f32, f32) {
		let mut best = (0.0, f32::MAX);
		for q in &self.pts {
			if from.is_some_and(|f| q.s < f - 60.0 || q.s > f + 140.0) {
				continue;
			}
			let d = q.flat().distance(p);
			if d < best.1 {
				best = (q.s, d);
			}
		}
		best
	}
	pub fn limit_at(
		&self,
		s: f32
	) -> f32 {
		self.limit.iter().rev().find(|l| l.0 <= s).map_or(25.0, |l| l.1)
	}
}

/// A lane the traffic keeps to: an endless stream from one end to the other.
pub struct Lane {
	pub pts:   Vec<Pt>,
	pub speed: f32,
	/// Metres between one car and the next, about.
	pub gap:   f32,
	/// Lorries use it.
	pub heavy: bool
}

pub struct Net {
	pub roads: Vec<Road>,
	pub legs:  [Leg; 4],
	pub lanes: Vec<Lane>,
	/// Which road's points are in each cell of the map.
	cells:     HashMap<(i32, i32), Vec<(u8, u16)>>
}

pub const EAST: usize = 0;
pub const WEST: usize = 1;
pub const NINE: usize = 2;
pub const EXIT_ONE: usize = 3;
pub const UP: usize = 4;
pub const EXIT_TWO: usize = 5;
pub const ASYLUM: usize = 6;
pub const MILLER: usize = 7;
/// Off through the fence and down through the woods to the mall; and the way back up from it.
pub const TRAIL: usize = 8;
pub const OUT: usize = 9;

const CELL: f32 = 40.0;
/// How far the other carriageway is.
const MEDIAN: f32 = 25.0;
/// How high a bridge is over what it crosses.
pub const BRIDGE: f32 = 7.0;

pub fn net() -> &'static Net {
	static NET: OnceLock<Net> = OnceLock::new();
	NET.get_or_init(build)
}

fn v(
	x: f32,
	z: f32
) -> Vec2 {
	Vec2::new(x, z)
}

/// How far a point is outside a level's own ground (0 in it).
pub fn off_tile(
	p: Vec2,
	site: Site
) -> f32 {
	let d = (p - site.at()).abs() - Vec2::splat(TILE);
	d.max(Vec2::ZERO).length()
}

/// On the mall's own old road, which was surfaced once.
pub fn in_mall(p: Vec2) -> bool {
	(p - Site::Mall.at()).abs().cmplt(Vec2::splat(150.0)).all()
}

/// The lie of the land under the roads: easy hills, dead flat wherever there's a building.
pub fn base(p: Vec2) -> f32 {
	let mut k = smoothstep(10.0, 190.0, p.distance(Vec2::new(STORE.x, STORE.y - 10.0)) - 45.0);
	for s in SITES {
		k *= smoothstep(0.0, 170.0, off_tile(p, s));
	}
	let easy = 4.5 * (p.x / 330.0 + 0.6).sin() * (p.y / 420.0 + 1.1).cos() + 2.4 * (p.x / 170.0 + p.y / 240.0).sin();
	// The long climb over the ridge to the hospital.
	let ridge = 19.0 * smoothstep(5080.0, 5640.0, p.x) * (1.0 - smoothstep(5980.0, 6600.0, p.x));
	k * (easy + ridge)
}

/// A smooth line through points, `STEP` apart. `lift` is how much higher than the land it is.
fn line(
	pts: &[Vec2],
	lift: impl Fn(Vec2) -> f32
) -> Vec<Pt> {
	// Fine first, then measured off evenly.
	let mut fine: Vec<Vec2> = Vec::new();
	let n = pts.len();
	for i in 0..n - 1 {
		let p1 = pts[i];
		let p2 = pts[i + 1];
		let p0 = if i == 0 { p1 * 2.0 - p2 } else { pts[i - 1] };
		let p3 = if i + 2 < n { pts[i + 2] } else { p2 * 2.0 - p1 };
		// (Centripetal: no loops where a long gap meets a short one.)
		let t01 = p0.distance(p1).sqrt().max(1e-3);
		let t12 = p1.distance(p2).sqrt().max(1e-3);
		let t23 = p2.distance(p3).sqrt().max(1e-3);
		let m1 = ((p2 - p1) / t12 + t12 * ((p1 - p0) / t01 - (p2 - p0) / (t01 + t12))) * t12;
		let m1 = (p2 - p1) + t12 * ((p1 - p0) / t01 - (p2 - p0) / (t01 + t12)) + m1 * 0.0;
		let m2 = (p2 - p1) + t12 * ((p3 - p2) / t23 - (p3 - p1) / (t12 + t23));
		let k = ((p1.distance(p2) / 0.5).ceil() as usize).max(2);
		for j in 0..k {
			let t = j as f32 / k as f32;
			let (t2, t3) = (t * t, t * t * t);
			fine.push(
				p1 * (2.0 * t3 - 3.0 * t2 + 1.0) + m1 * (t3 - 2.0 * t2 + t) + p2 * (-2.0 * t3 + 3.0 * t2) + m2 * (t3 - t2)
			);
		}
	}
	fine.push(pts[n - 1]);
	let mut even: Vec<Vec2> = vec![fine[0]];
	let mut left = STEP;
	for w in fine.windows(2) {
		let (mut a, b) = (w[0], w[1]);
		let mut d = a.distance(b);
		while d >= left {
			a = a.lerp(b, left / d);
			even.push(a);
			d = a.distance(b);
			left = STEP;
		}
		left -= d;
	}
	finish(even.into_iter().map(|p| Vec3::new(p.x, base(p) + lift(p), p.y)).collect())
}

/// Which way each point goes and how far along it is.
fn finish(p: Vec<Vec3>) -> Vec<Pt> {
	let n = p.len();
	let mut s = 0.0;
	(0..n)
		.map(|i| {
			if i > 0 {
				s += Vec2::new(p[i].x - p[i - 1].x, p[i].z - p[i - 1].z).length();
			}
			let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(n - 1)]);
			Pt {
				p: p[i],
				t: Vec2::new(b.x - a.x, b.z - a.z).normalize_or(Vec2::X),
				s,
				deck: false
			}
		})
		.collect()
}

/// The line `by` metres to the right of one.
fn beside(
	pts: &[Pt],
	by: impl Fn(f32) -> f32
) -> Vec<Pt> {
	let mut out: Vec<Vec3> = Vec::new();
	for q in pts {
		let w = q.flat() + q.right() * by(q.s);
		let w = Vec3::new(w.x, q.p.y, w.y);
		if out.last().is_none_or(|l| l.distance(w) > 0.6) {
			out.push(w);
		}
	}
	even(&finish(out))
}

fn even(pts: &[Pt]) -> Vec<Pt> {
	let len = pts[pts.len() - 1].s;
	let n = (len / STEP) as usize;
	let walk = |s: f32| {
		let i = pts.partition_point(|p| p.s <= s).clamp(1, pts.len() - 1);
		let (a, b) = (pts[i - 1], pts[i]);
		a.p.lerp(b.p, ((s - a.s) / (b.s - a.s).max(1e-4)).clamp(0.0, 1.0))
	};
	finish((0..=n).map(|i| walk(i as f32 * STEP)).collect())
}

fn turned(pts: &[Pt]) -> Vec<Pt> {
	finish(pts.iter().rev().map(|p| p.p).collect())
}

/// Part of a line.
fn cut(
	pts: &[Pt],
	from: f32,
	to: f32
) -> Vec<Vec3> {
	pts.iter().filter(|p| p.s >= from && p.s <= to).map(|p| p.p).collect()
}

/// Joined up with a bend between each piece and the next, as a car takes a corner.
fn join(pieces: &[Vec<Vec3>]) -> Vec<Pt> {
	let mut out: Vec<Vec3> = pieces[0].clone();
	for p in &pieces[1..] {
		let (a, b) = (out[out.len() - 1], p[0]);
		let da = (a - out[out.len() - 2]).normalize();
		let db = (p[1] - p[0]).normalize();
		// Where the two lines would meet, if they do.
		let cross = da.x * db.z - da.z * db.x;
		let k = if cross.abs() > 0.2 {
			(((b.x - a.x) * db.z - (b.z - a.z) * db.x) / cross).clamp(0.0, 60.0)
		} else {
			a.distance(b) * 0.5
		};
		let m = a + da * k;
		let n = ((a.distance(b) / 1.5) as usize).max(3);
		for i in 1..n {
			let t = i as f32 / n as f32;
			out.push(a * (1.0 - t) * (1.0 - t) + m * 2.0 * t * (1.0 - t) + b * t * t);
		}
		out.extend(p);
	}
	even(&finish(out))
}

fn nearest_s(
	pts: &[Pt],
	p: Vec2
) -> f32 {
	pts.iter().min_by(|a, b| a.flat().distance(p).total_cmp(&b.flat().distance(p))).map_or(0.0, |q| q.s)
}

/// The level's own bit of road, on the map.
fn through(site: Site) -> Vec<Vec2> {
	crate::outside::road_line().iter().step_by(8).map(|p| *p + site.at()).collect()
}

fn build() -> Net {
	let flat = |_: Vec2| 0.0;
	let east = line(
		&[
			v(-900.0, 40.0),
			v(-400.0, 20.0),
			v(0.0, 0.0),
			v(400.0, -40.0),
			v(800.0, -10.0),
			v(1000.0, 30.0),
			v(1300.0, 70.0),
			v(1700.0, 60.0),
			v(2100.0, 80.0),
			v(2620.0, 75.0),
			v(3000.0, 50.0),
			v(3400.0, 0.0),
			v(3800.0, 30.0),
			v(4100.0, 60.0),
			v(4500.0, -40.0),
			v(4900.0, -220.0),
			v(5300.0, -460.0)
		],
		flat
	);
	let west = turned(&beside(&east, |_| -MEDIAN));
	// Over the motorway: the middle of the pair of them, `h` up, coming down either side.
	let over = |at: Vec2| move |p: Vec2| BRIDGE * smoothstep(175.0, 34.0, p.distance(at));
	let nine = line(
		&[
			v(800.0, 395.0),
			v(960.0, 416.0),
			v(1100.0, 428.0),
			v(1250.0, 432.0),
			v(1500.0, 432.0),
			v(1680.0, 440.0),
			v(1790.0, 490.0),
			v(1850.0, 600.0),
			v(1870.0, 760.0),
			v(1900.0, 900.0)
		],
		flat
	);
	let mut miller = line(&[v(500.0, -420.0), v(540.0, -220.0), v(556.0, -45.0), v(566.0, 120.0), v(600.0, 330.0)], over(v(556.0, -45.0)));
	let mut asylum: Vec<Vec2> = vec![v(3800.0, 372.0), v(3930.0, 396.0), v(4080.0, 412.0), v(4250.0, 436.0), v(4430.0, 480.0)];
	asylum.extend(through(Site::School));
	asylum.extend([
		v(5040.0, 482.0),
		v(5190.0, 372.0),
		v(5400.0, 300.0),
		v(5620.0, 360.0),
		v(5750.0, 520.0),
		v(5900.0, 640.0),
		v(6090.0, 640.0),
		v(6260.0, 520.0),
		v(6440.0, 500.0),
		v(6580.0, 610.0),
		v(6660.0, 745.0)
	]);
	let hospital = through(Site::Hospital);
	asylum.extend(hospital);
	asylum.extend([v(7180.0, 780.0), v(7330.0, 690.0)]);
	let asylum = line(&asylum, flat);
	for road in [&mut miller] {
		for p in road.iter_mut() {
			let d = east.iter().chain(&west).map(|q| q.flat().distance(p.flat())).fold(f32::MAX, f32::min);
			p.deck = d < 13.0 || p.p.y - base(p.flat()) > BRIDGE - 0.12;
		}
	}
	// Off the motorway, down to the road.
	let off = |from: f32, down: &[Vec2]| {
		let a = |s: f32, r: f32| {
			let q = at(&east, s);
			q.flat() + q.right() * r
		};
		let mut p = vec![a(from - 180.0, 1.5), a(from - 120.0, 5.4), a(from - 80.0, AUX), a(from - 40.0, AUX), a(from, AUX), a(from + 50.0, 8.3), a(from + 100.0, 12.6), a(from + 150.0, 19.0)];
		p.extend(down);
		p
	};
	let one = line(&off(nearest_s(&east, v(930.0, 10.0)), &[v(1155.0, 130.0), v(1218.0, 230.0), v(1244.0, 330.0), v(1250.0, 428.0)]), flat);
	let two = line(&off(nearest_s(&east, v(3750.0, 25.0)), &[v(3985.0, 130.0), v(4048.0, 220.0), v(4075.0, 320.0), v(4080.0, 408.0)]), flat);
	// And back up onto it, from the store.
	let on = |to: Vec2, by: &[(f32, f32)], mut p: Vec<Vec2>| {
		let to = nearest_s(&east, to);
		p.extend(by.iter().map(|(s, r)| {
			let q = at(&east, to + s);
			q.flat() + q.right() * *r
		}));
		line(&p, flat)
	};
	let up = on(
		v(1960.0, 72.0),
		&[(-100.0, 18.5), (-50.0, 12.0), (0.0, 8.0), (40.0, AUX), (70.0, AUX), (100.0, AUX), (130.0, 5.4), (180.0, 1.5)],
		vec![v(1668.0, 438.0), v(1682.0, 385.0), v(1712.0, 290.0), v(1762.0, 195.0), v(1812.0, 128.0)]
	);
	// The cutaway: through the gap in the rail, and down through the trees.
	let trail = {
		let s = nearest_s(&east, v(2215.0, 80.0));
		let a = |d: f32, r: f32| {
			let q = at(&east, s + d);
			q.flat() + q.right() * r
		};
		let mut p = vec![a(0.0, 4.4), a(22.0, 6.2), a(44.0, 12.5), v(2296.0, 114.0), v(2322.0, 152.0), v(2316.0, 206.0), v(2358.0, 262.0), v(2340.0, 330.0), v(2388.0, 392.0), v(2382.0, 456.0), v(2350.0, 512.0)];
		let mut mall = through(Site::Mall);
		mall.reverse();
		p.extend(mall);
		p.push(v(1962.0, 530.0));
		line(&p, flat)
	};
	let out = on(v(2500.0, 76.0), &[(-60.0, 14.5), (-10.0, 9.5), (50.0, 5.6), (110.0, 4.2)], vec![v(2317.0, 190.0), v(2336.0, 156.0), v(2370.0, 128.0), v(2408.0, 108.0)]);

	let roads = vec![
		Road { kind: Kind::Motorway, name: "I-84 East", pts: east },
		Road { kind: Kind::Motorway, name: "I-84 West", pts: west },
		Road { kind: Kind::County, name: "County Road 9", pts: nine },
		Road { kind: Kind::Ramp, name: "Exit 41", pts: one },
		Road { kind: Kind::Ramp, name: "I-84 East", pts: up },
		Road { kind: Kind::Ramp, name: "Exit 44", pts: two },
		Road { kind: Kind::County, name: "Asylum Road", pts: asylum },
		Road { kind: Kind::County, name: "Miller Road", pts: miller },
		Road { kind: Kind::Trail, name: "the old mall road", pts: trail },
		Road { kind: Kind::Trail, name: "I-84 East", pts: out },
	];

	// The way there. Right-hand traffic.
	let lane = |r: usize, by: f32| beside(&roads[r].pts, move |_| by);
	let s_of = |r: usize, p: Vec2| nearest_s(&roads[r].pts, p);
	let fast = lane(EAST, 1.85);
	let nine_e = lane(NINE, 1.75);
	let asylum_e = lane(ASYLUM, 1.75);
	let trail_w = roads[TRAIL].pts.clone();
	let s_in = |pts: &[Pt], p: Vec2| nearest_s(pts, p);
	let spur = |site: Site| {
		let o = site.at();
		[-38.0f32, -37.0, -36.5].map(|z| Vec3::new(o.x + SPUR_X, 0.0, o.y + z)).to_vec()
	};
	let spur_out = |site: Site| {
		let o = site.at();
		[-38.0f32, -39.0, -40.0].map(|z| Vec3::new(o.x + SPUR_X, 0.0, o.y + z)).to_vec()
	};
	let turn_in = |site: Site| site.at() + v(SPUR_X, -48.0);
	let whole = |r: usize| {
		let p = &roads[r].pts;
		cut(p, 0.0, p[p.len() - 1].s)
	};
	let ramp = |r: usize, skip: f32, short: f32| {
		let p = &roads[r].pts;
		cut(p, skip, p[p.len() - 1].s - short)
	};
	let leg = |pieces: Vec<Vec<Vec3>>, turns: &[(Vec2, Turn, &'static str)], limit: &[(Vec2, f32)]| {
		let pts = join(&pieces);
		let n = |p: Vec2| nearest_s(&pts, p);
		let mut turns: Vec<_> = turns.iter().map(|(p, t, w)| (n(*p), *t, *w)).collect();
		let limit = limit.iter().map(|(p, l)| (n(*p), *l)).collect();
		turns.push((pts[pts.len() - 1].s, Turn::Arrive, ""));
		Leg { pts, turns, limit }
	};
	let st = v(STORE_LOT.0 + 8.0, 432.0);
	let park = Vec3::new(STORE.x - 14.0, 0.0, 452.0);
	let first = leg(
		vec![
			cut(&fast, s_in(&fast, v(-150.0, 6.0)), s_of(EAST, v(930.0, 10.0)) - 150.0),
			ramp(EXIT_ONE, 95.0, 14.0),
			cut(&nine_e, s_in(&nine_e, v(1250.0, 432.0)) + 12.0, s_in(&nine_e, st) - 9.0),
			vec![park + Vec3::new(0.0, 0.0, -5.0), park + Vec3::new(0.0, 0.0, -2.0), park]
		],
		&[(v(985.0, 35.0), Turn::KeepRight, "Exit 41"), (v(1250.0, 432.0), Turn::Left, "County Road 9"), (st, Turn::Right, "Hollis Hardware")],
		&[(v(-150.0, 6.0), 29.0), (v(1000.0, 45.0), 18.0), (v(1250.0, 420.0), 20.0), (v(1440.0, 432.0), 12.0)]
	);
	let out = Vec3::new(STORE_LOT.1 - 8.0, 0.0, 452.0);
	let second = leg(
		vec![
			vec![park, park + Vec3::new(1.0, 0.0, 1.5)],
			vec![out + Vec3::new(-14.0, 0.0, 3.0), out + Vec3::new(-10.0, 0.0, 2.4)],
			vec![out + Vec3::new(0.0, 0.0, -7.0), out + Vec3::new(0.0, 0.0, -9.0)],
			cut(&nine_e, s_in(&nine_e, v(out.x, 432.0)) + 9.0, s_in(&nine_e, v(1668.0, 440.0)) - 12.0),
			ramp(UP, 16.0, 88.0),
			cut(&fast, s_in(&fast, v(2110.0, 80.0)), s_in(&fast, v(2215.0, 80.0)) - 8.0),
			cut(&trail_w, 34.0, s_in(&trail_w, turn_in(Site::Mall)) - 9.0),
			spur(Site::Mall)
		],
		&[
			(v(out.x, 434.0), Turn::Right, "County Road 9"),
			(v(1668.0, 432.0), Turn::Left, "I-84 East"),
			(v(2000.0, 76.0), Turn::Merge, "I-84 East"),
			(v(2238.0, 84.0), Turn::Right, "the dirt track"),
			(turn_in(Site::Mall), Turn::Left, "Wintergrove Mall")
		],
		&[(v(out.x, 450.0), 10.0), (v(1560.0, 434.0), 18.0), (v(1690.0, 370.0), 21.0), (v(1960.0, 80.0), 27.0), (v(2205.0, 80.0), 8.0), (v(2300.0, 120.0), 8.5), (v(2300.0, 548.0), 10.0)]
	);
	let trail_e = turned(&trail_w);
	let third = leg(
		vec![
			spur_out(Site::Mall),
			cut(&trail_e, s_in(&trail_e, turn_in(Site::Mall)) + 10.0, s_in(&trail_e, v(2317.0, 196.0))),
			ramp(OUT, 18.0, 50.0),
			cut(&fast, s_in(&fast, v(2640.0, 74.0)), s_in(&fast, v(3750.0, 25.0)) - 150.0),
			ramp(EXIT_TWO, 95.0, 14.0),
			cut(&asylum_e, s_in(&asylum_e, v(4080.0, 412.0)) + 12.0, s_in(&asylum_e, turn_in(Site::School)) - 9.0),
			spur(Site::School)
		],
		&[
			(turn_in(Site::Mall), Turn::Right, "the dirt track"),
			(v(2317.0, 190.0), Turn::KeepRight, "I-84 East"),
			(v(2500.0, 82.0), Turn::Merge, "I-84 East"),
			(v(3800.0, 35.0), Turn::KeepRight, "Exit 44"),
			(v(4080.0, 412.0), Turn::Left, "Asylum Road"),
			(turn_in(Site::School), Turn::Right, "Holloway High")
		],
		&[(v(2144.0, 580.0), 9.0), (v(2420.0, 100.0), 14.0), (v(2560.0, 80.0), 29.0), (v(3820.0, 45.0), 18.0), (v(4080.0, 400.0), 21.0), (v(4680.0, 552.0), 12.0)]
	);
	let fourth = leg(
		vec![
			spur_out(Site::School),
			cut(&asylum_e, s_in(&asylum_e, turn_in(Site::School)) + 10.0, s_in(&asylum_e, turn_in(Site::Hospital)) - 9.0),
			spur(Site::Hospital)
		],
		&[(turn_in(Site::School), Turn::Right, "Asylum Road"), (turn_in(Site::Hospital), Turn::Right, "St. Agnes General")],
		&[(v(4744.0, 560.0), 12.0), (v(4900.0, 527.0), 21.0), (v(5700.0, 440.0), 19.0), (v(6830.0, 852.0), 12.0)]
	);
	let _ = whole;

	// Everyone else.
	let back = |r: usize, by: f32| turned(&lane(r, -by));
	let lanes = vec![
		Lane { pts: lane(EAST, 1.85), speed: 26.5, gap: 105.0, heavy: true },
		Lane { pts: lane(EAST, -1.85), speed: 28.8, gap: 150.0, heavy: false },
		Lane { pts: lane(WEST, 1.85), speed: 26.5, gap: 95.0, heavy: true },
		Lane { pts: lane(WEST, -1.85), speed: 28.8, gap: 130.0, heavy: false },
		Lane { pts: lane(NINE, 1.75), speed: 19.0, gap: 260.0, heavy: false },
		Lane { pts: back(NINE, 1.75), speed: 19.0, gap: 200.0, heavy: true },
		Lane { pts: lane(ASYLUM, 1.75), speed: 18.0, gap: 520.0, heavy: false },
		Lane { pts: back(ASYLUM, 1.75), speed: 18.0, gap: 380.0, heavy: true },
		Lane { pts: lane(MILLER, 1.75), speed: 18.0, gap: 170.0, heavy: false },
		Lane { pts: back(MILLER, 1.75), speed: 18.0, gap: 150.0, heavy: true },
	];

	let mut cells: HashMap<(i32, i32), Vec<(u8, u16)>> = HashMap::new();
	for (r, road) in roads.iter().enumerate() {
		for (i, p) in road.pts.iter().enumerate() {
			cells.entry(cell(p.flat())).or_default().push((r as u8, i as u16));
		}
	}
	Net { roads, legs: [first, second, third, fourth], lanes, cells }
}

fn cell(p: Vec2) -> (i32, i32) {
	((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

/// How a point lies to a road: which, how far along, how far to its right, and its height there.
#[derive(Clone, Copy, Debug)]
pub struct Near {
	pub road:  usize,
	pub s:     f32,
	pub side:  f32,
	pub y:     f32,
	pub deck:  bool
}

impl Net {
	/// Every road within about 40 m, its nearest point.
	pub fn near(
		&self,
		p: Vec2
	) -> Vec<Near> {
		let c = cell(p);
		let mut best: [(f32, u16); 12] = [(f32::MAX, 0); 12];
		for dx in -1..=1 {
			for dz in -1..=1 {
				let Some(list) = self.cells.get(&(c.0 + dx, c.1 + dz)) else { continue };
				for (r, i) in list {
					let d = self.roads[*r as usize].pts[*i as usize].flat().distance_squared(p);
					if d < best[*r as usize].0 {
						best[*r as usize] = (d, *i);
					}
				}
			}
		}
		let mut out = Vec::new();
		for (r, (d, i)) in best.iter().enumerate() {
			if *d == f32::MAX {
				continue;
			}
			let pts = &self.roads[r].pts;
			let i = *i as usize;
			let q = pts[i];
			// Between the points.
			let along = (p - q.flat()).dot(q.t);
			let side = (p - q.flat()).dot(q.right());
			// (Past its end there's no road.)
			if (i == 0 && along < -0.5) || (i + 1 == pts.len() && along > 0.5) {
				continue;
			}
			let o = if along >= 0.0 { pts[(i + 1).min(pts.len() - 1)] } else { pts[i.saturating_sub(1)] };
			let k = (along.abs() / STEP).clamp(0.0, 1.0);
			out.push(Near {
				road: r,
				s: q.s + along,
				side,
				y: q.p.y + (o.p.y - q.p.y) * k,
				deck: q.deck
			});
		}
		out
	}

	/// How far a car at `p` is from anything solid (less than nothing: it's in it), how high the
	/// ground is and whether it's tarmac. `y` is where the car is: a bridge overhead isn't
	/// the road you're on.
	pub fn ground(
		&self,
		p: Vec2,
		y: f32
	) -> Ground {
		let mut g = Ground { free: -9.0, y, tarmac: false, dirt: false, road: None };
		let mut hard = false;
		let mut best = f32::MAX;
		for n in self.near(p) {
			if (n.y - y).abs() > 3.2 {
				continue;
			}
			let kind = self.roads[n.road].kind;
			let out = n.side.abs() - kind.half();
			g.free = g.free.max(kind.verge() - out);
			g.tarmac |= out < 0.1;
			hard |= out < 0.1 && kind != Kind::Trail;
			g.dirt |= out < 0.1 && kind == Kind::Trail && !in_mall(p);
			if out.max(0.0) < best - 0.01 {
				best = out.max(0.0);
				g.y = n.y - 0.05 * (out.max(0.0)).min(2.0);
				g.road = Some(n.road);
			}
		}
		for (at, r) in APRONS {
			let d = r - p.distance(at);
			if d > 0.0 {
				g.free = g.free.max(d + 2.0);
				g.tarmac = true;
			}
		}
		// The car parks and the spurs into them.
		let mut lot = |x0: f32, x1: f32, z0: f32, z1: f32| {
			let d = (p.x - x0).min(x1 - p.x).min(p.y - z0).min(z1 - p.y);
			if d > -1.0 && y.abs() < 3.0 {
				g.free = g.free.max(d);
				if d > 0.0 {
					g.tarmac = true;
					if g.road.is_none() {
						g.y = 0.0;
					}
				}
			}
		};
		g.dirt &= !hard;
		lot(STORE_LOT.0, STORE_LOT.1, STORE_LOT.2 - 6.0, STORE_LOT.3 - 5.0);
		for s in SITES {
			let o = s.at();
			lot(o.x + SPUR_X - 5.0, o.x + SPUR_X + 4.6, o.y - 52.0, o.y - 31.5);
		}
		// All the ground a building stands on: pull off the road wherever you like. (What's in
		// the way there's the building, and whatever's really standing about.)
		if let (Some(d), true) = (yard(p), y.abs() < 3.0) {
			g.free = g.free.max(d.min(4.0));
			// Up out of the ditch, onto the flat.
			g.y *= 1.0 - smoothstep(0.6, 3.0, if g.road.is_some() { best } else { f32::MAX });
		}
		g
	}

	/// How far a point is from the edge of the nearest tarmac, quickly and roughly, out to a
	/// long way, and how high that road is there.
	pub fn far(
		&self,
		p: Vec2
	) -> (f32, f32) {
		let mut best = (f32::MAX, 0.0);
		for r in &self.roads {
			for q in r.pts.iter().step_by(7) {
				if q.deck {
					continue;
				}
				let d = q.flat().distance(p) - r.kind.half();
				if d < best.0 {
					best = (d, q.p.y);
				}
			}
		}
		best
	}
}

#[derive(Clone, Copy, Debug)]
pub struct Ground {
	pub free:   f32,
	pub y:      f32,
	pub tarmac: bool,
	/// Beaten earth.
	pub dirt:   bool,
	pub road:   Option<usize>
}

/// How far in from the edge of the ground round one of the three buildings a point is.
pub fn yard(p: Vec2) -> Option<f32> {
	SITES.iter().map(|s| (p - s.at()).abs()).map(|q| TILE - 22.0 - q.x.max(q.y)).find(|d| *d > 0.0)
}

/// The building on a site: from, to (a little over its walls).
pub fn walls(s: Site) -> (Vec2, Vec2) {
	let o = s.at();
	(o + v(-52.6, -8.6), o + v(12.6, if s == Site::Mall { 31.6 } else { 8.6 }))
}

/// Are you off the road and in by the place you're going to (its map, or the store if none)?
pub fn parked_at(
	p: Vec2,
	s: Option<Site>
) -> bool {
	match s {
		Some(s) => {
			let q = p - s.at();
			q.x > -85.0 && q.x < 45.0 && q.y > -43.5 && q.y < 60.0
		}
		None => p.x > STORE_LOT.0 - 1.0 && p.x < STORE_LOT.1 + 1.0 && p.y > STORE_LOT.2 && p.y < STORE_LOT.3
	}
}

/// Is a point in one of the car parks or on the ground a building stands on (`out` metres more)?
pub fn built_on(
	p: Vec2,
	out: f32
) -> bool {
	let l = STORE_LOT;
	if p.x > l.0 - out && p.x < l.1 + out && p.y > l.2 - 8.0 && p.y < l.3 + 34.0 + out {
		return true;
	}
	SITES.iter().any(|s| {
		let q = p - s.at();
		(q.x > -58.0 - out && q.x < 30.0 + out && q.y > -34.0 - out && q.y < 34.0 + out)
			|| ((q.x - SPUR_X).abs() < 4.0 + out && q.y > -54.0 && q.y < -30.0)
	})
}

/// The hills either side of the roads (`d`: how far from the tarmac).
pub fn hills(
	p: Vec2,
	d: f32
) -> f32 {
	let n = |scale: f32, seed: u32| fbm2(p.x / scale / 16.0 + 4.0, p.y / scale / 16.0 + 4.0, 16, 3, seed);
	let near = (n(120.0, 11) - 0.42) * 12.0 * smoothstep(8.0, 70.0, d);
	let mid = n(330.0, 12).powi(2) * 95.0 * smoothstep(70.0, 420.0, d);
	let far = n(900.0, 13).powi(2) * 620.0 * smoothstep(420.0, 1500.0, d);
	near + mid + far
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_leg_can_be_driven_from_end_to_end() {
		let n = net();
		for (i, leg) in n.legs.iter().enumerate() {
			assert!(leg.len() > 400.0, "leg {i} is {} m", leg.len());
			for w in leg.pts.windows(2) {
				let (a, b) = (w[0], w[1]);
				assert!(a.p.distance(b.p) < STEP * 1.6, "leg {i} jumps at {:.0} m: {} to {}", a.s, a.p, b.p);
				// No kink a car couldn't take, and no hill it couldn't climb.
				let turn = a.t.angle_to(b.t).abs();
				assert!(turn < 0.62, "leg {i} turns {turn:.2} at {:.0} m, {}", a.s, a.p);
				assert!((b.p.y - a.p.y).abs() / STEP < 0.13, "leg {i}: {:.2} steep at {:.0}", (b.p.y - a.p.y) / STEP, a.s);
			}
			for p in &leg.pts {
				let g = n.ground(p.flat(), p.p.y);
				assert!(g.free > 0.9, "leg {i}: {:.1} m to spare at {:.0} m, {}", g.free, p.s, p.p);
				assert!(g.tarmac, "leg {i}: off the tarmac at {:.0} m, {}", p.s, p.p);
			}
		}
	}

	#[test]
	fn each_leg_starts_where_the_last_one_stopped() {
		let n = net();
		for i in 0..3 {
			let (a, b) = (n.legs[i].pts.last().unwrap().p, n.legs[i + 1].pts[0].p);
			assert!(a.distance(b) < 4.0, "leg {i} ends at {a}, the next starts at {b}");
		}
	}

	#[test]
	fn the_levels_stand_on_flat_ground_by_the_road() {
		for s in SITES {
			for d in [v(-150.0, -72.0), v(0.0, 0.0), v(150.0, 150.0)] {
				assert_eq!(base(s.at() + d), 0.0);
			}
			let g = net().ground(s.at() + v(-6.0, -48.0), 0.0);
			assert!(g.tarmac && g.y.abs() < 0.1, "{s:?}: {g:?}");
		}
	}

	#[test]
	fn you_can_pull_off_anywhere_by_a_building() {
		let n = net();
		for s in SITES {
			for x in -80..=40 {
				for z in -60..=-12 {
					let g = n.ground(s.at() + v(x as f32, z as f32), 0.0);
					assert!(g.free > 1.0, "{s:?} {x} {z}: shut off, {}", g.free);
					assert!(g.y.abs() < 0.2, "{s:?} {x} {z}: {} up", g.y);
				}
			}
		}
		// And all along the front of the store.
		for x in STORE_LOT.0 as i32 + 2..STORE_LOT.1 as i32 - 1 {
			for z in 430..460 {
				assert!(n.ground(v(x as f32, z as f32), 0.0).free > 0.0, "store {x} {z}");
			}
		}
	}

	#[test]
	fn the_bridges_clear_the_lorries() {
		let n = net();
		for r in [MILLER] {
			let high = n.roads[r].pts.iter().filter(|p| p.deck).count();
			assert!(high > 8, "road {r} has no bridge");
			for p in n.roads[r].pts.iter().filter(|p| p.deck) {
				for q in n.near(p.flat()).iter().filter(|q| q.road <= WEST && q.side.abs() < 6.0) {
					assert!(p.p.y - q.y > 5.2, "only {:.1} m under road {r}", p.p.y - q.y);
				}
			}
		}
	}
}
