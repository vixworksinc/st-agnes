//! The country the roads go through: hills, woods in their autumn colours, the tarmac, what's
//! beside it (rails, posts, wires, signs, lamps) and the bridges over it.
//!
//! The shapes are made once and kept; each time a level's built they're put down again round it.

use std::{f32::consts::{PI, TAU}, sync::Mutex};

use bevy::{camera::{primitives::MeshAabb, visibility::VisibilityRange}, light::NotShadowCaster, mesh::{Indices, PrimitiveTopology}, asset::RenderAssetUsages, prelude::*};

use super::{
	paint::{self, Lines, Words},
	roads::{self, net, Kind, Pt, Site, APRONS, SITES, STEP, STORE, STORE_LOT, TILE}
};
use crate::{
	maps::mall::kit::{rgb, Geo},
	textures::{fbm2, smoothstep, Pbr, Rng}
};

/// How much the tarmac stands up off the ground it's laid on.
pub const LIFT: f32 = 0.03;

/// A kept piece of the country: where its middle is on the map, and what it's made of.
#[derive(Clone)]
struct Piece {
	at:    Vec3,
	mesh:  Handle<Mesh>,
	/// (Worked out while its shape's still at hand.)
	bound: bevy::camera::primitives::Aabb,
	mat:   Handle<StandardMaterial>,
	/// Seen from, to (metres).
	range: Option<(f32, f32)>,
	turn:  f32,
	scale: f32,
	shade: bool,
	/// The far hills: always there.
	always: bool,
	/// Not on this level's own ground: it brings its own.
	only:  Option<Site>
}

#[derive(Clone, Default)]
struct Kept {
	pieces: Vec<Piece>,
	lamps:  Vec<Vec3>
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

/// Anything out in the country (it's not there for the level's own systems to find).
#[derive(Component)]
pub struct Country;

/// The heads of the motorway's lamps, in the world as it is now.
#[derive(Resource, Default)]
pub struct Lamps(pub Vec<Vec3>);

#[derive(Default)]
pub(super) struct Sheet {
	pub pos: Vec<[f32; 3]>,
	pub nor: Vec<[f32; 3]>,
	pub uv:  Vec<[f32; 2]>,
	pub col: Vec<[f32; 4]>,
	pub idx: Vec<u32>
}

impl Sheet {
	/// Add what's been made with the mall's tools.
	pub fn take(
		&mut self,
		g: Geo
	) {
		let base = self.pos.len() as u32;
		let (pos, nor, uv, col, idx) = g.parts();
		self.pos.extend(pos.iter().map(|p| p.to_array()));
		self.nor.extend(nor.iter().map(|p| p.to_array()));
		self.uv.extend(uv.iter().map(|p| p.to_array()));
		self.col.extend(col);
		self.idx.extend(idx.iter().map(|i| i + base));
	}
	pub fn v(
		&mut self,
		p: Vec3,
		n: Vec3,
		uv: Vec2,
		c: [f32; 4]
	) -> u32 {
		self.pos.push(p.to_array());
		self.nor.push(n.to_array());
		self.uv.push(uv.to_array());
		self.col.push(c);
		self.pos.len() as u32 - 1
	}
	fn quad(
		&mut self,
		a: u32,
		b: u32,
		c: u32,
		d: u32
	) {
		self.idx.extend([a, b, c, b, d, c]);
	}
	/// The same, kept at hand (for what's put down again and again).
	pub fn kept(
		self,
		tangents: bool
	) -> Mesh {
		let mut m = self.mesh(tangents);
		m.asset_usage = RenderAssetUsages::default();
		m
	}
	pub fn mesh(
		self,
		tangents: bool
	) -> Mesh {
		let bad = self.pos.iter().chain(&self.nor).filter(|p| p.iter().any(|c| !c.is_finite())).count() + self.uv.iter().filter(|p| p.iter().any(|c| !c.is_finite())).count() + self.col.iter().filter(|p| p.iter().any(|c| !c.is_finite())).count();
		if bad > 0 {
			warn!("a shape of {} corners has {bad} that aren't anywhere", self.pos.len());
		}
		let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
			.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
			.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
			.with_inserted_indices(Indices::U32(self.idx));
		if tangents {
			m.generate_tangents().ok();
		}
		m
	}
}

// ---- the lie of the land -------------------------------------------------------------------

/// How the ground is somewhere: its height, how far the nearest road is, and the nearest track.
#[derive(Clone, Copy, Default)]
struct Spot {
	y: f32,
	d: f32,
	trail: f32
}

/// The roads' points, thinned, with how far each is built up over the land.
struct Near {
	pts: Vec<(Vec2, f32, f32, Kind)>
}

impl Near {
	fn new() -> Self {
		let mut pts = Vec::new();
		for r in &net().roads {
			for q in r.pts.iter().step_by(3) {
				if !q.deck {
					pts.push((q.flat(), r.kind.half(), q.p.y - roads::base(q.flat()), r.kind));
				}
			}
		}
		Near { pts }
	}
	fn spot(
		&self,
		p: Vec2
	) -> Spot {
		let (mut d, mut bank, mut fast, mut trail) = (f32::MAX, 0.0f32, f32::MAX, f32::MAX);
		for (q, half, up, kind) in &self.pts {
			let e = (q.distance_squared(p) - 1.0).max(0.0).sqrt() - half;
			if *kind == Kind::Trail {
				trail = trail.min(e);
				continue;
			}
			d = d.min(e);
			if *kind == Kind::Motorway {
				fast = fast.min(e);
			}
			if *up > 0.05 && e < 30.0 {
				bank = bank.max(up * smoothstep(27.0, 8.0, e));
			}
		}
		bank *= smoothstep(5.0, 15.0, fast);
		let store = p.distance(Vec2::new(STORE.x, STORE.y));
		let calm = SITES.iter().map(|s| smoothstep(0.0, 90.0, roads::off_tile(p, *s))).fold(1.0, f32::min) * smoothstep(60.0, 150.0, store);
		let mut y = roads::base(p) + bank - 0.03;
		let all = d.min(trail);
		if d < 7.0 {
			y -= 0.95;
		} else if trail < 2.6 {
			y -= 0.5;
		} else {
			y += roads::hills(p, d.min(trail + 5.0)) * calm;
		}
		if SITES.iter().any(|s| roads::off_tile(p, *s) == 0.0) {
			y -= 0.10;
		}
		let l = STORE_LOT;
		if p.x > l.0 - 1.0 && p.x < l.1 + 1.0 && p.y > l.2 - 4.0 && p.y < l.3 + 24.0 {
			y = -0.9;
		}
		let _ = all;
		Spot { y, d, trail }
	}
}

/// Open fields, where the woods stop.
fn open(p: Vec2) -> bool {
	// (And none round the track to the mall: it's the thickest of it.)
	if p.x > 1950.0 && p.x < 2620.0 && p.y > 95.0 && p.y < 900.0 {
		return false;
	}
	// (None on the last road: it's woods all the way.)
	let k = if p.x > 5000.0 { 0.75 } else { 0.56 };
	fbm2(p.x / 2600.0 + 3.0, p.y / 2600.0 + 3.0, 16, 3, 501) > k
}

/// A grid of cells done on every core.
pub(super) fn par<T: Send>(
	n: usize,
	f: impl Fn(usize) -> T + Sync
) -> Vec<T> {
	let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(n.max(1));
	let next = std::sync::atomic::AtomicUsize::new(0);
	let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
		let jobs: Vec<_> = (0..threads)
			.map(|_| {
				s.spawn(|| {
					let mut mine = Vec::new();
					loop {
						let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
						if i >= n {
							return mine;
						}
						mine.push((i, f(i)));
					}
				})
			})
			.collect();
		jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
	});
	all.sort_by_key(|a| a.0);
	all.into_iter().map(|a| a.1).collect()
}

const X0: f32 = -1100.0;
const X1: f32 = 7700.0;
const Z0: f32 = -900.0;
const Z1: f32 = 1500.0;

/// One square of ground: (grass, woodland floor, treetops), each where there's any of it.
fn square(
	near: &Near,
	at: Vec2,
	size: f32
) -> [Sheet; 3] {
	let mut out = [Sheet::default(), Sheet::default(), Sheet::default()];
	let mid = near.spot(at + size * 0.5);
	let mid = mid.d.min(mid.trail);
	if mid > 900.0 {
		return out;
	}
	let tops = mid > 150.0 + size;
	let step = if mid < 40.0 + size * 0.75 { 4.0 } else if tops { 16.0 } else { 8.0 };
	let n = (size / step) as usize;
	// (A skirt round each square hides where a fine one meets a coarse one.)
	let at_of = |i: isize, j: isize| at + Vec2::new(i.clamp(0, n as isize) as f32, j.clamp(0, n as isize) as f32) * step;
	let w = n + 3;
	let spots: Vec<(Vec2, Spot, bool)> = (0..w * w)
		.map(|k| {
			let (i, j) = ((k % w) as isize - 1, (k / w) as isize - 1);
			let p = at_of(i, j);
			let mut s = near.spot(p);
			let skirt = i < 0 || j < 0 || i > n as isize || j > n as isize;
			// Treetops stand up over the ground beyond the trees that are really there.
			if s.d.min(s.trail) > 130.0 && tops {
				s.y += 10.0 * smoothstep(130.0, 185.0, s.d.min(s.trail)) + 2.5 * fbm2(p.x / 240.0, p.y / 240.0, 16, 3, 40);
			}
			if skirt {
				s.y -= step * 0.6;
			}
			(p, s, open(p))
		})
		.collect();
	let h = |i: usize, j: usize| spots[(j.min(w - 1)) * w + i.min(w - 1)].1.y;
	let mut made = [vec![u32::MAX; w * w], vec![u32::MAX; w * w], vec![u32::MAX; w * w]];
	let c = at + size * 0.5;
	for j in 0..w - 1 {
		for i in 0..w - 1 {
			let k = [j * w + i, j * w + i + 1, (j + 1) * w + i, (j + 1) * w + i + 1];
			let (p, s, o) = spots[k[0]];
			// Under the tarmac, or a level's own ground.
			let lot = STORE_LOT;
			if k.iter().all(|k| spots[*k].1.d < 1.0)
				|| (p.x > lot.0 && p.x + step < lot.1 && p.y > lot.2 - 4.0 && p.y + step < lot.3 + 22.0)
			{
				continue;
			}
			let what = if tops && s.d.min(s.trail) > 130.0 { 2 } else if o || s.d < 13.0 { 0 } else { 1 };
			let tile = [3.0, 6.0, 70.0][what];
			let ids = k.map(|k| {
				if made[what][k] == u32::MAX {
					let (p, s, _) = spots[k];
					let (a, b) = (k % w, k / w);
					let dx = h(a + 1, b) - h(a.saturating_sub(1), b);
					let dz = h(a, b + 1) - h(a, b.saturating_sub(1));
					let nor = Vec3::new(-dx, 2.0 * step, -dz).normalize();
					let drift = 0.72 + 0.56 * fbm2(p.x / 700.0 + 2.0, p.y / 700.0 + 2.0, 16, 4, 61);
					let warm = fbm2(p.x / 1500.0, p.y / 1500.0, 16, 2, 62) - 0.5;
					let col = [drift * (1.0 + warm * 0.5), drift, drift * (1.0 - warm * 0.4), 1.0];
					made[what][k] = out[what].v(Vec3::new(p.x - c.x, s.y, p.y - c.y), nor, p / tile, col);
				}
				made[what][k]
			});
			out[what].idx.extend([ids[0], ids[2], ids[1], ids[1], ids[2], ids[3]]);
		}
	}
	out
}

/// The far hills, all the way round.
fn horizon(near: &Near) -> Vec<(Vec3, Mesh)> {
	const S: f32 = 100.0;
	const BLOCK: usize = 22;
	let (ox, oz) = (-3600.0f32, -3400.0f32);
	let (bx, bz) = (7usize, 4usize);
	let jobs = par(bx * bz, |b| {
		let o = Vec2::new(ox + (b % bx) as f32 * S * BLOCK as f32, oz + (b / bx) as f32 * S * BLOCK as f32);
		let c = o + S * BLOCK as f32 * 0.5;
		let w = BLOCK + 1;
		let f = |p: Vec2| {
			let s = near.spot(p);
			// (Down out of the way where the near land is.)
			s.y + 12.0 - 60.0 * smoothstep(760.0, 560.0, s.d)
		};
		let mut m = Sheet::default();
		for k in 0..w * w {
			let p = o + Vec2::new((k % w) as f32, (k / w) as f32) * S;
			let n = Vec3::new(f(p - Vec2::X * S) - f(p + Vec2::X * S), 2.0 * S, f(p - Vec2::Y * S) - f(p + Vec2::Y * S)).normalize();
			let d = 0.6 + 0.7 * fbm2(p.x / 1800.0 + 5.0, p.y / 1800.0 + 5.0, 16, 4, 63);
			m.v(Vec3::new(p.x - c.x, f(p), p.y - c.y), n, p / 110.0, [d, d, d, 1.0]);
		}
		for j in 0..BLOCK {
			for i in 0..BLOCK {
				let a = (j * w + i) as u32;
				m.idx.extend([a, a + w as u32, a + 1, a + 1, a + w as u32, a + w as u32 + 1]);
			}
		}
		(Vec3::new(c.x, -1.0, c.y), m.mesh(true))
	});
	jobs
}

// ---- trees ---------------------------------------------------------------------------------

const AUTUMN: [[f32; 3]; 7] = [
	[0.80, 0.34, 0.05],
	[0.62, 0.11, 0.04],
	[0.86, 0.55, 0.10],
	[0.74, 0.26, 0.05],
	[0.40, 0.42, 0.09],
	[0.24, 0.32, 0.07],
	[0.55, 0.22, 0.07]
];

/// A card of leaves at `p`, facing any old way but lit as part of the crown round `heart`.
fn card(
	m: &mut Sheet,
	rng: &mut Rng,
	p: Vec3,
	size: f32,
	heart: Vec3,
	c: [f32; 3]
) {
	let q = rng.rot();
	let (u, v) = (q * Vec3::X * size * 0.5, q * Vec3::Y * size * 0.5);
	let n = ((p - heart).normalize_or(Vec3::Y) + Vec3::Y * 0.35).normalize();
	let k = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(a, b): (f32, f32)| {
		m.v(p + u * a + v * b, n, Vec2::new(a * 0.5 + 0.5, b * 0.5 + 0.5), [c[0], c[1], c[2], 1.0])
	});
	m.quad(k[0], k[1], k[2], k[3]);
}

/// A tapering limb.
fn limb(
	m: &mut Sheet,
	a: Vec3,
	b: Vec3,
	r: (f32, f32),
	n: usize
) {
	let d = (b - a).normalize();
	let (u, v) = d.any_orthonormal_pair();
	let ring = |m: &mut Sheet, c: Vec3, r: f32, y: f32| {
		let first = m.pos.len() as u32;
		for k in 0..=n {
			let t = k as f32 / n as f32 * TAU;
			let o = u * t.cos() + v * t.sin();
			m.v(c + o * r, o, Vec2::new(k as f32 / n as f32 * 1.5, y), [1.0; 4]);
		}
		first
	};
	let len = a.distance(b);
	let (p, q) = (ring(m, a, r.0, 0.0), ring(m, b, r.1, len / 1.8));
	for k in 0..n as u32 {
		m.quad(p + k, p + k + 1, q + k, q + k + 1);
	}
}

/// A broadleaf tree standing at `foot`: into the wood and the leaves.
fn broadleaf(
	wood: &mut Sheet,
	leaf: &mut Sheet,
	rng: &mut Rng,
	foot: Vec3,
	cards: usize,
	fine: bool
) {
	let high = rng.range(11.0, 18.0);
	let c = AUTUMN[rng.below(AUTUMN.len())];
	let lean = Vec3::new(rng.range(-0.6, 0.6), 0.0, rng.range(-0.6, 0.6));
	let fork = foot + Vec3::Y * high * rng.range(0.28, 0.4) + lean * 0.5;
	let heart = foot + Vec3::Y * high * 0.64 + lean;
	let wide = high * rng.range(0.24, 0.33);
	let blobs: Vec<(Vec3, f32)> = (0..7)
		.map(|i| {
			let a = i as f32 / 6.0 * TAU + rng.range(-0.4, 0.4);
			let (r, y) = if i == 6 { (0.0, 0.27 * high) } else { (wide * rng.range(0.5, 0.75), rng.range(-0.16, 0.15) * high) };
			(heart + Vec3::new(a.cos() * r, y, a.sin() * r), wide * rng.range(0.52, 0.7))
		})
		.collect();
	if fine {
		let r = high * 0.017;
		limb(wood, foot - Vec3::Y * 2.2, fork, (r * 1.45, r), 8);
		limb(wood, fork, blobs[6].0, (r * 0.95, 0.03), 6);
		for (b, _) in &blobs[..6] {
			let from = foot.lerp(blobs[6].0, rng.range(0.34, 0.62));
			limb(wood, from, *b, (r * 0.5, 0.025), 5);
		}
	}
	let size = if fine { (1.5, 2.5) } else { (3.2, 4.8) };
	for i in 0..cards {
		let (b, r) = blobs[i % 7];
		let d = rng.rot() * Vec3::X;
		// Mostly at the skin of it.
		let p = b + d * r * rng.f().powf(0.3) * Vec3::new(1.0, 0.85, 1.0);
		let low = smoothstep(heart.y - high * 0.3, heart.y + high * 0.3, p.y);
		let k = rng.range(0.7, 1.15) * (0.55 + 0.5 * low);
		let (big, hue) = (rng.range(size.0, size.1), rng.range(0.85, 1.12));
		card(leaf, rng, p, big, heart, [c[0] * k, c[1] * k * hue, c[2] * k]);
	}
}

/// A spruce: branches as cards, drooping.
fn spruce(
	wood: &mut Sheet,
	leaf: &mut Sheet,
	rng: &mut Rng,
	foot: Vec3,
	whorls: usize,
	fine: bool
) {
	let high = rng.range(13.0, 21.0);
	if fine {
		limb(wood, foot - Vec3::Y * 2.2, foot + Vec3::Y * high, (high * 0.02, 0.03), 7);
	}
	let (around, size) = if fine { (6, 0.55) } else { (4, 1.05) };
	for w in 0..whorls {
		let t = 0.1 + 0.9 * w as f32 / whorls as f32;
		let reach = (1.0 - t).powf(0.85) * high * 0.23 * rng.range(0.85, 1.12) + 0.3;
		let spin = rng.range(0.0, TAU);
		for i in 0..around {
			let yaw = spin + i as f32 * TAU / around as f32 + rng.range(-0.3, 0.3);
			let out = Vec3::new(yaw.cos(), 0.0, yaw.sin());
			let a = foot + Vec3::Y * high * t;
			let b = a + out * reach - Vec3::Y * reach * rng.range(0.2, 0.5);
			let side = Vec3::new(-yaw.sin(), rng.range(-0.25, 0.25), yaw.cos()) * reach * size;
			let n = (out + Vec3::Y * 0.7).normalize();
			let g = rng.range(0.75, 1.1) * (0.6 + 0.4 * t);
			let k = [(a, -1.0, 1.0), (a, 1.0, 1.0), (b, -1.0, 0.0), (b, 1.0, 0.0)]
				.map(|(p, s, v): (Vec3, f32, f32)| leaf.v(p + side * s, n, Vec2::new(s * 0.5 + 0.5, v), [g, g, g, 1.0]));
			leaf.quad(k[0], k[1], k[2], k[3]);
		}
	}
}

/// How much ground one clump of trees covers.
const CLUMP: f32 = 24.0;

// ---- along the road ------------------------------------------------------------------------

/// Where a line of things can stand beside a road: not on another road, nor where one joins.
fn clear(
	r: usize,
	p: Vec2,
	y: f32,
	room: f32
) -> bool {
	net().near(p).iter().all(|n| n.road == r || (n.y - y).abs() > 3.0 || n.side.abs() > net().roads[n.road].kind.half() + room)
		&& APRONS.iter().all(|(at, rad)| at.distance(p) > rad + room)
		&& !(p.x > STORE_LOT.0 - 2.0 && p.x < STORE_LOT.1 + 2.0 && p.y > STORE_LOT.2 - 8.0 && p.y < STORE_LOT.3 + 30.0)
		&& SITES.iter().all(|s| {
			let q = p - s.at();
			!((q.x + 6.0).abs() < 8.0 && q.y > -50.0 && q.y < -30.0)
		})
}

fn up(
	q: &Pt,
	side: f32,
	y: f32
) -> Vec3 {
	let w = q.flat() + q.right() * side;
	Vec3::new(w.x, q.p.y + y, w.y)
}

/// Steel rail beside a road, one way or the other, over part of it.
fn rail(
	g: &mut Geo,
	o: Vec3,
	q: &Pt,
	n: &Pt,
	side: f32
) {
	let s = side.signum();
	// The W of it, rolled from one strip.
	let w = [(0.0, 0.44), (0.07, 0.49), (0.07, 0.55), (0.0, 0.60), (0.0, 0.64), (0.07, 0.69), (0.07, 0.75), (0.0, 0.80)];
	let c = [0.75, 0.76, 0.78, 1.0];
	for k in w.windows(2) {
		let p = |q: &Pt, (d, y): (f32, f32)| up(q, side - s * d, y) - o;
		let a = [p(q, k[0]), p(n, k[0]), p(n, k[1]), p(q, k[1])];
		let nor = (a[1] - a[0]).cross(a[3] - a[0]).normalize();
		let toward = Vec3::new(-q.right().x * s, 0.0, -q.right().y * s);
		let nor = if nor.dot(toward) < 0.0 { -nor } else { nor };
		g.flat(a, nor, c);
		let back = a.map(|p| p - toward * 0.006);
		g.flat(back, -nor, [0.5, 0.5, 0.52, 1.0]);
	}
	let turn = Quat::from_rotation_y(-q.t.y.atan2(q.t.x));
	g.turned(up(q, side + s * 0.11, 0.36) - o, Vec3::new(0.05, 0.5, 0.075), turn, [0.45, 0.46, 0.48, 1.0]);
	g.turned(up(q, side + s * 0.04, 0.62) - o, Vec3::new(0.045, 0.16, 0.05), turn, [0.5, 0.5, 0.52, 1.0]);
}

fn add(
	images: &mut Assets<Image>,
	set: Pbr
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
	(images.add(set.albedo), images.add(set.normal), images.add(set.mr))
}

struct Stuff<'a> {
	meshes: &'a mut Assets<Mesh>,
	out:    Kept
}

impl Stuff<'_> {
	fn put(
		&mut self,
		at: Vec3,
		mesh: Mesh,
		mat: &Handle<StandardMaterial>,
		range: Option<(f32, f32)>,
		shade: bool
	) -> usize {
		let mesh = self.meshes.add(mesh);
		self.again(at, mesh, mat, range, shade, 0.0)
	}
	fn again(
		&mut self,
		at: Vec3,
		mesh: Handle<Mesh>,
		mat: &Handle<StandardMaterial>,
		range: Option<(f32, f32)>,
		shade: bool,
		turn: f32
	) -> usize {
		let bound = self.meshes.get(&mesh).and_then(|m| m.get_aabb()).unwrap_or_default();
		self.out.pieces.push(Piece { at, mesh, bound, mat: mat.clone(), range, turn, scale: 1.0, shade, always: false, only: None });
		self.out.pieces.len() - 1
	}
}

/// A board on two posts by the road, its face to whoever's driving that way.
#[allow(clippy::too_many_arguments)]
fn sign(
	st: &mut Stuff,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	steel: &Handle<StandardMaterial>,
	road: usize,
	near: Vec2,
	(side, high): (f32, f32),
	(w, h): (f32, f32),
	colors: ([u8; 3], [u8; 3]),
	lines: &[Words],
	back: bool
) {
	let pts = &net().roads[road].pts;
	let q = pts.iter().min_by(|a, b| a.flat().distance(near).total_cmp(&b.flat().distance(near))).unwrap();
	let font = "BebasNeue-Regular.ttf";
	let pic = paint::board(images, w, h, colors.0, colors.1, font, lines);
	let face = mats.add(StandardMaterial {
		base_color_texture: Some(pic.clone()),
		// (It throws headlights back.)
		emissive: LinearRgba::rgb(0.035, 0.035, 0.035),
		emissive_texture: Some(pic),
		perceptual_roughness: 0.5,
		reflectance: 0.5,
		..default()
	});
	let fwd = if back { -q.t } else { q.t };
	let right = Vec2::new(-fwd.y, fwd.x);
	let foot = q.flat() + right * (net().roads[road].kind.half() + side + w * 0.5);
	let y = q.p.y - 0.1;
	let o = Vec3::new(foot.x, y, foot.y);
	let turn = fwd.x.atan2(fwd.y) + PI;
	let eight = lines.len() == 1 && lines[0].0 == "STOP";
	let plate = if eight {
		let mut m = Sheet::default();
		let mid = m.v(Vec3::ZERO, Vec3::Z, Vec2::splat(0.5), [1.0; 4]);
		for i in 0..=8u32 {
			let a = (i as f32 + 0.5) / 8.0 * TAU;
			let p = Vec2::new(a.cos(), a.sin()) * w * 0.541;
			m.v(p.extend(0.0), Vec3::Z, Vec2::new(0.5 + p.x / w, 0.5 - p.y / h), [1.0; 4]);
			if i > 0 {
				m.idx.extend([mid, mid + i, mid + i + 1]);
			}
		}
		m.mesh(false)
	} else {
		Mesh::from(Rectangle::new(w, h))
	};
	st.put(o + Vec3::Y * (high + h * 0.5), plate, &face, Some((0.0, 420.0)), false);
	st.out.pieces.last_mut().unwrap().turn = turn;
	let mut g = Geo::default();
	let c = [0.5, 0.51, 0.52, 1.0];
	let trim = if eight { 0.16 } else { 0.0 };
	g.bx(Vec3::new(-w * 0.5 + trim, high + trim, -0.04), Vec3::new(w * 0.5 - trim, high + h - trim, -0.012), c);
	let posts: &[f32] = if w > 1.4 { &[-0.32, 0.32] } else { &[0.0] };
	for x in posts {
		g.rod(Vec3::new(x * w, -0.6, -0.09), Vec3::new(x * w, high + h * 0.92, -0.09), if w > 3.0 { 0.09 } else { 0.035 }, 8, c);
	}
	st.put(o, g.mesh(1.0), steel, Some((0.0, 420.0)), true);
	st.out.pieces.last_mut().unwrap().turn = turn;
}

/// Three metres of roadside: out from the edge is +x. Blades, seed heads, dead leaves blown in.
fn strip(
	seed: u64,
	wild: bool
) -> Sheet {
	let mut m = Sheet::default();
	let mut rng = Rng::new(seed);
	let shape: [(f32, f32); 5] = [(0.0, -0.02), (0.3, -0.03), (1.6, -0.07), (3.2, -0.26), (5.0, -0.2)];
	let narrow = if wild { 0.42 } else { 1.0 };
	let ground = |x: f32| {
		let x = x / narrow;
		shape.windows(2).find(|w| x <= w[1].0).map_or(-0.2, |w| w[0].1 + (w[1].1 - w[0].1) * ((x - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0))
	};
	let wide = 5.0 * narrow;
	for _ in 0..if wild { 520 } else { 900 } {
		// Tufts, thicker away from the edge.
		let x = wide * rng.f().powf(0.75);
		let z = rng.range(-1.55, 1.55);
		let k = smoothstep(0.02, 0.9, x);
		if rng.f() > 0.25 + 0.75 * k {
			continue;
		}
		let straw = smoothstep(0.35, 0.75, rng.f() * 0.7 + 0.3 * fbm2(x * 0.2 + 3.0, z * 0.2 + 3.0, 8, 2, seed as u32));
		let c = Vec3::new(0.060, 0.092, 0.022).lerp(Vec3::new(0.255, 0.195, 0.085), straw) * rng.range(0.6, 1.25);
		let tall = (0.07 + 0.30 * k * rng.f().powf(1.4)) * if rng.chance(0.06) { 1.7 } else { 1.0 };
		let foot = Vec3::new(x, ground(x) - 0.02, z);
		for _ in 0..3 {
			let a = rng.range(0.0, TAU);
			let lean = Vec3::new(a.cos(), 0.0, a.sin()) * tall * rng.range(0.12, 0.62);
			let across = Vec3::new(-a.sin(), 0.0, a.cos()) * rng.range(0.0024, 0.0048);
			let base = foot + Vec3::new(rng.range(-0.035, 0.035), 0.0, rng.range(-0.035, 0.035));
			let n = (Vec3::Y + lean.normalize_or(Vec3::X) * 0.45).normalize();
			let at = |t: f32| base + Vec3::Y * tall * (t - 0.18 * t * t) + lean * t * t;
			let shade = |t: f32| {
				let k = 0.35 + 0.75 * t;
				[c.x * k, c.y * k, c.z * k, 1.0]
			};
			let first = m.pos.len() as u32;
			for (t, w) in [(0.0f32, 1.0f32), (0.5, 0.8)] {
				m.v(at(t) - across * w, n, Vec2::ZERO, shade(t));
				m.v(at(t) + across * w, n, Vec2::ZERO, shade(t));
			}
			m.v(at(1.0), n, Vec2::ZERO, shade(1.0));
			m.idx.extend([0, 1, 2, 1, 3, 2, 2, 3, 4].map(|i| first + i));
		}
	}
	for _ in 0..if wild { 70 } else { 34 } {
		let x = rng.range(-0.5, wide);
		let p = Vec3::new(x, if x < 0.0 { 0.008 } else { ground(x) + 0.025 }, rng.range(-1.5, 1.5));
		let c = AUTUMN[rng.below(5)].map(|c| c * c * 0.55);
		let a = rng.range(0.0, TAU);
		let (u, v) = (Vec3::new(a.cos(), rng.range(-0.3, 0.3), a.sin()) * rng.range(0.022, 0.045), Vec3::new(-a.sin(), rng.range(-0.3, 0.3), a.cos()) * 0.024);
		let first = m.pos.len() as u32;
		for q in [p - u, p + v, p - v, p + u] {
			m.v(q + Vec3::Y * 0.006, Vec3::Y, Vec2::ZERO, [c[0], c[1], c[2], 1.0]);
		}
		m.idx.extend([0, 1, 2, 1, 3, 2].map(|i| first + i));
	}
	m
}

fn make(
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Kept {
	let began = std::time::Instant::now();
	let n = net();
	// ---- pictures, made side by side.
	let (sets, earth, grass, canopy, leaf, needle, photos) = std::thread::scope(|s| {
		let t = [(5.9, Lines::Motorway, 31), (3.3, Lines::Ramp, 47), (3.8, Lines::County, 59), (6.0, Lines::Bare, 71)]
			.map(|(h, l, seed)| s.spawn(move || paint::tarmac(h, l, seed)));
		let e = s.spawn(|| paint::track(Kind::Trail.half()));
		let g = s.spawn(paint::grass);
		let c = s.spawn(paint::canopy);
		let l = s.spawn(paint::leaves);
		let d = s.spawn(crate::outside::needle_card);
		let p = s.spawn(|| crate::photo::load_sets(&["forest_leaves_02", "pine_bark", "concrete_wall_006"]));
		(
			t.map(|j| j.join().unwrap()),
			e.join().unwrap(),
			g.join().unwrap(),
			c.join().unwrap(),
			l.join().unwrap(),
			d.join().unwrap(),
			p.join().unwrap()
		)
	});
	let mut surface = |set: (Handle<Image>, Handle<Image>, Handle<Image>), tint: Color| {
		mats.add(StandardMaterial {
			base_color: tint,
			base_color_texture: Some(set.0),
			normal_map_texture: Some(set.1),
			metallic_roughness_texture: Some(set.2),
			perceptual_roughness: 1.0,
			metallic: 0.0,
			reflectance: 0.35,
			..default()
		})
	};
	let tar = sets.map(|t| surface(add(images, t), Color::WHITE));
	let earth = surface(add(images, earth), Color::WHITE);
	let grass = surface(add(images, grass), Color::WHITE);
	let canopy = surface(add(images, canopy), Color::WHITE);
	let mut photos = photos.into_iter().map(|p| {
		p.map(|p| surface((images.add(p.albedo), images.add(p.normal), images.add(p.arm)), Color::WHITE))
	});
	let floor = photos.next().flatten().unwrap_or_else(|| grass.clone());
	let bark = photos.next().flatten().unwrap_or_else(|| grass.clone());
	let concrete = photos.next().flatten().unwrap_or_else(|| grass.clone());
	let cut = |t: Handle<Image>, rough: f32| StandardMaterial {
		base_color_texture: Some(t),
		alpha_mode: AlphaMode::Mask(0.42),
		perceptual_roughness: rough,
		reflectance: 0.25,
		double_sided: false,
		cull_mode: None,
		..default()
	};
	let leaf = mats.add(cut(images.add(leaf), 0.8));
	let needle = mats.add(cut(images.add(needle), 0.75));
	let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.72, 0.73, 0.74), metallic: 0.85, perceptual_roughness: 0.48, ..default() });
	let dull = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, ..default() });
	let amber = mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.5, 0.08), emissive: LinearRgba::rgb(0.9, 0.36, 0.04), ..default() });
	let sodium = mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(26.0, 16.0, 7.0), ..default() });

	let mut st = Stuff { meshes, out: Kept::default() };
	// ---- the ground
	let near = Near::new();
	const SQ: f32 = 128.0;
	let (cx, cz) = (((X1 - X0) / SQ) as usize, ((Z1 - Z0) / SQ) as usize);
	let squares = par(cx * cz, |k| {
		let at = Vec2::new(X0 + (k % cx) as f32 * SQ, Z0 + (k / cx) as f32 * SQ);
		let inside = SITES.iter().find(|s| roads::off_tile(at + SQ * 0.5, **s) == 0.0 && roads::off_tile(at, **s) == 0.0 && roads::off_tile(at + SQ, **s) == 0.0);
		(at, inside.copied(), square(&near, at, SQ).map(|s| (!s.idx.is_empty()).then(|| s.mesh(true))))
	});
	for (at, _, sheets) in squares {
		for (m, mat) in sheets.into_iter().zip([&grass, &floor, &canopy]) {
			if let Some(m) = m {
				st.put(Vec3::new(at.x + SQ * 0.5, 0.0, at.y + SQ * 0.5), m, mat, None, false);
			}
		}
	}
	for (at, m) in horizon(&near) {
		let i = st.put(at, m, &canopy, None, false);
		st.out.pieces[i].always = true;
	}

	// ---- the woods: a few clumps, put down again and again
	let clump = |seed: u64, fir: bool, fine: bool, meshes: &mut Assets<Mesh>| {
		let (mut wood, mut leaf) = (Sheet::default(), Sheet::default());
		// (The same trees near and far: where they stand is drawn from its own luck.)
		let mut place = Rng::new(seed);
		for i in 0..8 {
			let cell = Vec2::new((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0) * CLUMP / 3.0;
			let at = cell + Vec2::new(place.range(-2.6, 2.6), place.range(-2.6, 2.6));
			let mut one = Rng::new(seed * 100 + i as u64);
			let foot = Vec3::new(at.x, 0.0, at.y);
			if fir {
				spruce(&mut wood, &mut leaf, &mut one, foot, if fine { 30 } else { 11 }, fine);
			} else {
				broadleaf(&mut wood, &mut leaf, &mut one, foot, if fine { 300 } else { 62 }, fine);
			}
		}
		(fine.then(|| meshes.add(wood.mesh(true))), meshes.add(leaf.mesh(false)))
	};
	let kinds: Vec<_> = (0..9u64).map(|i| (clump(700 + i, i >= 6, true, st.meshes), clump(700 + i, i >= 6, false, st.meshes), i >= 6)).collect();
	let (gx, gz) = (((X1 - X0) / CLUMP) as usize, ((Z1 - Z0) / CLUMP) as usize);
	let stands = par(gx * gz, |k| {
		let at = Vec2::new(X0 + (k % gx) as f32 * CLUMP, Z0 + (k / gx) as f32 * CLUMP);
		let s = near.spot(at);
		(s.d > 21.0 && s.trail > 19.0 && s.d.min(s.trail) < 165.0 && !open(at) && !roads::built_on(at, 16.0)).then_some((at, s.y))
	});
	let mut rng = Rng::new(909);
	for (at, y) in stands.into_iter().flatten() {
		// More of the dark ones the nearer you get to the hospital.
		let dark = smoothstep(4300.0, 6300.0, at.x) * 0.75 + 0.14;
		let k = if rng.chance(dark) { 6 + rng.below(3) } else { rng.below(6) };
		let (fine, far, fir) = &kinds[k];
		let turn = rng.below(4) as f32 * PI * 0.5 + rng.range(-0.2, 0.2);
		let p = Vec3::new(at.x, y, at.y);
		let leafy = if *fir { &needle } else { &leaf };
		let on = SITES.iter().find(|s| roads::off_tile(at, **s) < 10.0).copied();
		for (m, mat, range, shade) in [
			(fine.0.clone().unwrap(), &bark, (0.0, 105.0), true),
			(fine.1.clone(), leafy, (0.0, 105.0), true),
			(far.1.clone(), leafy, (95.0, 760.0), false)
		] {
			let i = st.again(p, m, mat, Some(range), shade, turn);
			st.out.pieces[i].only = on;
		}
	}

	// ---- by the track: trees one at a time, right up to it, and their saplings
	let ones: Vec<_> = (0..10u64)
		.map(|i| {
			let fir = i >= 7;
			let grown = |fine: bool, meshes: &mut Assets<Mesh>| {
				let (mut wood, mut leaf) = (Sheet::default(), Sheet::default());
				let mut one = Rng::new(5200 + i);
				if fir {
					spruce(&mut wood, &mut leaf, &mut one, Vec3::ZERO, if fine { 30 } else { 11 }, fine);
				} else {
					broadleaf(&mut wood, &mut leaf, &mut one, Vec3::ZERO, if fine { 330 } else { 70 }, fine);
				}
				(fine.then(|| meshes.add(wood.mesh(true))), meshes.add(leaf.mesh(false)))
			};
			(grown(true, st.meshes), grown(false, st.meshes), fir)
		})
		.collect();
	let mut stood: Vec<Vec2> = Vec::new();
	for r in [roads::TRAIL, roads::OUT] {
		let road = &n.roads[r];
		for q in &road.pts {
			for _ in 0..5 {
				let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
				let off = side * (road.kind.half() + road.kind.verge() + 0.5 + 15.5 * rng.f().powf(1.4));
				let p = q.flat() + q.right() * off + q.t * rng.range(-1.5, 1.5);
				let s = near.spot(p);
				if s.d < 15.0 || s.trail < road.kind.verge() + 0.35 || roads::off_tile(p, Site::Mall) < 1.0 || stood.iter().any(|o| o.distance_squared(p) < 5.8) {
					continue;
				}
				stood.push(p);
				let k = if rng.chance(0.24) { 7 + rng.below(3) } else { rng.below(7) };
				let (fine, far, fir) = &ones[k];
				let young = rng.chance(0.38);
				let scale = if young { rng.range(0.16, 0.42) } else { rng.range(0.75, 1.15) };
				let leafy = if *fir { &needle } else { &leaf };
				let at = Vec3::new(p.x, s.y, p.y);
				let turn = rng.range(0.0, TAU);
				for (m, mat, range, shade) in [(fine.0.clone().unwrap(), &bark, (0.0, 70.0), true), (fine.1.clone(), leafy, (0.0, 70.0), true), (far.1.clone(), leafy, (60.0, 420.0), false)] {
					let i = st.again(at, m, mat, Some(range), shade, turn);
					st.out.pieces[i].scale = scale;
				}
			}
		}
	}

	// ---- grass along the edges, in strips as long as the roads' points are apart
	let blades = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, reflectance: 0.22, cull_mode: None, ..default() });
	let strips: Vec<_> = (0..6u64).map(|i| st.meshes.add(strip(8800 + i, i >= 4).mesh(false))).collect();
	for (r, road) in n.roads.iter().enumerate() {
		let wild = road.kind == Kind::Trail;
		for q in &road.pts {
			if q.deck {
				continue;
			}
			for side in [-1.0f32, 1.0] {
				let edge = road.kind.half() - if wild { 0.25 } else { 0.0 };
				let p = q.flat() + q.right() * side * (edge + 2.0);
				let taken = [0.4f32, 2.2, 4.2].iter().any(|d| {
					let p = q.flat() + q.right() * side * (edge + d);
					n.near(p).iter().any(|m| m.road != r && (m.y - q.p.y).abs() < 2.0 && m.side.abs() < n.roads[m.road].kind.half() + 0.25)
				});
				if taken || APRONS.iter().any(|(a, rad)| a.distance(p) < rad + 2.4) || SITES.iter().any(|s| roads::off_tile(p, *s) < 2.0) || (p.x > STORE_LOT.0 - 3.0 && p.x < STORE_LOT.1 + 3.0 && p.y > STORE_LOT.2 - 10.0 && p.y < STORE_LOT.3 + 24.0) {
					continue;
				}
				let k = if wild { 4 + rng.below(2) } else { rng.below(4) };
				let at = q.flat() + q.right() * side * edge;
				let out = q.right() * side;
				st.again(Vec3::new(at.x, q.p.y + LIFT, at.y), strips[k].clone(), &blades, Some((0.0, 75.0)), false, (-out.y).atan2(out.x));
			}
		}
	}

	let paint_white = mats.add(StandardMaterial { base_color: Color::srgb(0.80, 0.80, 0.78), perceptual_roughness: 0.6, reflectance: 0.4, ..default() });

	// ---- the roads
	for (r, road) in n.roads.iter().enumerate() {
		let half = road.kind.half();
		let (mat, dip) = match road.kind {
			Kind::Motorway => (&tar[0], 0.0),
			Kind::Ramp => (&tar[1], -0.012),
			Kind::County => (&tar[2], 0.004),
			Kind::Trail => (&earth, -0.016)
		};
		const CHUNK: usize = 34;
		// (A level brings its own stretch: the pieces break where it begins and ends.)
		let owned = |p: &Pt| SITES.iter().find(|s| (p.flat() - s.at()).abs().cmplt(Vec2::splat(149.0)).all()).copied();
		let mut cuts = vec![0usize];
		// (How far a ramp is from the middle of the motorway it's leaving, while it still is.)
		let beside = |q: &Pt| {
			(road.kind == Kind::Ramp).then(|| n.near(q.flat()).into_iter().find(|m| m.road == roads::EAST).map(|m| m.side)).flatten().filter(|o| *o > 0.0 && *o < 9.4)
		};
		for i in 1..road.pts.len() {
			let last = cuts[cuts.len() - 1];
			if i - last >= CHUNK || owned(&road.pts[i]) != owned(&road.pts[i - 1]) || i + 1 == road.pts.len() || beside(&road.pts[i]).is_some() != beside(&road.pts[i - 1]).is_some() {
				cuts.push(i);
			}
		}
		for w in cuts.windows(2) {
			let first = w[0];
			let pts = &road.pts[w[0]..=w[1]];
			let mine = owned(&pts[pts.len() / 2]);
			let before = st.out.pieces.len();
			let wild = road.kind == Kind::Trail && mine.is_none();
			let o = pts[pts.len() / 2].p;
			let mut m = Sheet::default();
			let mut v = Sheet::default();
			let mut geo = Geo::default();
			let mut stone = Geo::default();
			let mut posts = Geo::default();
			let mut eyes = Geo::default();
			let joined = beside(&pts[pts.len() / 2]).is_some();
			if joined {
				// The lines of an exit: dots between it and the road, then the two parting, barred between.
				let mut p = Sheet::default();
				let leaving = r != roads::UP;
				let bar = |p: &mut Sheet, a: Vec3, b: Vec3, half: f32| {
					let d = (b - a).normalize_or(Vec3::X);
					let s = Vec3::new(-d.z, 0.0, d.x) * half;
					let first = p.pos.len() as u32;
					for q in [a - s, a + s, b - s, b + s] {
						p.v(q - o, Vec3::Y, Vec2::ZERO, [1.0; 4]);
					}
					p.idx.extend([0, 2, 1, 1, 2, 3].map(|i| first + i));
				};
				const Y: f32 = LIFT + 0.016;
				for (i, w) in pts.windows(2).enumerate() {
					let (Some(a), Some(b)) = (beside(&w[0]).or(beside(&w[1])), beside(&w[1]).or(beside(&w[0]))) else { continue };
					let at = |q: &Pt, x: f32| up(q, x, Y);
					if a > 1.7 {
						bar(&mut p, at(&w[0], 2.35), at(&w[1], 2.35), 0.07);
					}
					let (la, lb) = (at(&w[0], 3.8 - a), at(&w[1], 3.8 - b));
					if a < 6.55 {
						if a > 4.4 {
							bar(&mut p, la, la.lerp(lb, 0.34), 0.1);
						} else {
							bar(&mut p, la, lb, 0.075);
						}
						continue;
					}
					bar(&mut p, la, lb, 0.1);
					bar(&mut p, at(&w[0], -2.35), at(&w[1], -2.35), 0.1);
					if i % 2 == 0 && a > 7.0 {
						let mid = at(&w[0], (3.8 - a - 2.35) * 0.5);
						let t = Vec3::new(w[0].t.x, 0.0, w[0].t.y) * (a - 6.15) * 0.5 * if leaving { 1.0 } else { -1.0 };
						bar(&mut p, mid, at(&w[0], 3.8 - a) + t, 0.15);
						bar(&mut p, mid, at(&w[0], -2.35) + t, 0.15);
					}
				}
				if !p.idx.is_empty() {
					st.put(o, p.mesh(false), &paint_white, None, false);
				}
			}
			for (i, q) in pts.iter().enumerate() {
				let grade = {
					let (a, b) = (&pts[i.saturating_sub(1)], &pts[(i + 1).min(pts.len() - 1)]);
					(b.p.y - a.p.y) / (b.s - a.s).max(0.1)
				};
				let nor = Vec3::new(-q.t.x * grade, 1.0, -q.t.y * grade).normalize();
				let drift = 0.82 + 0.36 * fbm2(q.s / 900.0, 0.3 + r as f32 * 0.1, 16, 3, 81);
				for k in 0..=4 {
					let mut x = (k as f32 / 2.0 - 1.0) * half;
					let mut dip = dip;
					if joined {
						let from = (3.45 - beside(q).unwrap_or(9.4)).clamp(-half, half - 0.1);
						x = from + (half - from) * k as f32 / 4.0;
						dip = 0.007;
					}
					// (Earth goes under tarmac where they meet.)
					let under = road.kind == Kind::Trail && {
						let p = q.flat() + q.right() * x;
						n.near(p).iter().any(|m| m.road != r && n.roads[m.road].kind != Kind::Trail && (m.y - q.p.y).abs() < 1.5 && m.side.abs() < n.roads[m.road].kind.half() + 0.1)
					};
					let w = up(q, x, LIFT + dip - if under { 0.35 } else { 0.0 }) - o;
					m.v(w, nor, Vec2::new(q.s / paint::ALONG, k as f32 / 4.0), [drift, drift, drift * 0.99, 1.0]);
				}
				if i > 0 {
					for k in 0..4u32 {
						let a = (i as u32 - 1) * 5 + k;
						m.quad(a, a + 1, a + 5, a + 6);
					}
				}
				// The verges: off the edge, down into the ditch, and under the land beyond.
				let shape: [(f32, f32); 7] = [(-0.12, -0.015), (0.3, -0.03), (1.6, -0.07), (3.2, -0.26), (5.0, -0.2), (9.5, -0.06), (14.0, -0.75)];
				let narrow = if road.kind == Kind::Trail { 0.42 } else { 1.0 };
				for side in [-1.0f32, 1.0] {
					for (d, y) in shape {
						let d = if d > 0.0 { d * narrow } else { d };
						let at = up(q, side * (half + d), 0.0);
						let over = n.near(Vec2::new(at.x, at.z)).iter().any(|m| m.road != r && (m.y - q.p.y).abs() < 2.0 && m.side.abs() < n.roads[m.road].kind.half() + 0.9) || APRONS.iter().any(|(a, rad)| a.distance(Vec2::new(at.x, at.z)) < rad + 0.5) || (at.x > STORE_LOT.0 && at.x < STORE_LOT.1 && at.z > STORE_LOT.2 - 8.0 && at.z < STORE_LOT.3 + 20.0);
						let w = up(q, side * (half + d), y + LIFT - if over { 0.5 } else { 0.0 }) - o;
						let g = 0.75 + 0.5 * fbm2((q.p.x + d) / 300.0 + 2.0, q.p.z / 300.0 + 2.0, 16, 3, 82);
						// (Dust and grit by the tarmac.)
						let k = smoothstep(0.9, 0.0, d);
						v.v(w, Vec3::Y, Vec2::new(q.s / 3.0, d / 3.0), [g + 0.5 * k, g * (1.0 + 0.2 * k), g * (1.0 + 0.6 * k), 1.0]);
					}
				}
				if i > 0 && !q.deck && !pts[i - 1].deck {
					for k in (0..6u32).chain(7..13) {
						let a = (i as u32 - 1) * 14 + k;
						if k < 7 {
							v.idx.extend([a, a + 14, a + 1, a + 1, a + 14, a + 15]);
						} else {
							v.idx.extend([a, a + 1, a + 14, a + 1, a + 15, a + 14]);
						}
					}
				}
				if i + 1 == pts.len() {
					continue;
				}
				let next = &pts[i + 1];
				let turn = Quat::from_rotation_y(-q.t.y.atan2(q.t.x));
				// Rails.
				let banked = q.p.y - roads::base(q.flat()) > 0.9;
				let hilly = r == roads::ASYLUM && q.p.x > 5150.0 && q.p.x < 6650.0;
				for side in [-1.0f32, 1.0] {
					let want = !wild && road.kind == Kind::Motorway || (banked && !q.deck) || (hilly && ((q.s / 190.0).floor() as i32 + (side > 0.0) as i32) % 3 == 0);
					let at = side * (half + road.kind.verge() - 0.25);
					let (a, b) = (q.flat() + q.right() * at, next.flat() + next.right() * at);
					if want && clear(r, a, q.p.y, 2.2) && clear(r, b, q.p.y, 2.2) {
						rail(&mut geo, o, q, next, at);
						if (first + i) % 4 == 0 {
							let e = up(q, at - side * 0.02, 0.86) - o;
							eyes.turned(e, Vec3::new(0.012, 0.04, 0.04), turn, [1.0; 4]);
						}
					} else if !want && road.kind != Kind::Trail && (first + i) % 9 == 0 && clear(r, a, q.p.y, 1.0) && !q.deck {
						// A post with a reflector.
						posts.turned(up(q, side * (half + 1.3), 0.4) - o, Vec3::new(0.02, 0.55, 0.055), turn, [0.82, 0.82, 0.8, 1.0]);
						eyes.turned(up(q, side * (half + 1.3), 0.82) - o, Vec3::new(0.026, 0.05, 0.035), turn, [1.0; 4]);
					}
				}
				// Wires, on the one side.
				if road.kind == Kind::County && (first + i) % 14 == 3 && r != roads::MILLER {
					let at = -(half + 7.2);
					let foot = q.flat() + q.right() * at;
					let j = (first + i + 14).min(road.pts.len() - 1);
					let far = &road.pts[j];
					let ok = |q: &Pt| !q.deck && q.p.y - roads::base(q.flat()) < 1.0 && clear(r, q.flat() + q.right() * at, q.p.y, 2.0) && SITES.iter().all(|s| roads::off_tile(q.flat(), *s) > 4.0);
					if ok(q) {
						let c = [0.2, 0.15, 0.11, 1.0];
						posts.rod(up(q, at, -1.0) - o, up(q, at, 8.6) - o, 0.13, 8, c);
						posts.turned(up(q, at, 8.1) - o, Vec3::new(0.06, 0.06, 1.15), turn, c);
						if ok(far) {
							for w in [-1.0f32, -0.45, 0.45, 1.0] {
								let line: Vec<Vec3> = (0..=8)
									.map(|k| {
										let t = k as f32 / 8.0;
										up(q, at + w, 8.22).lerp(up(far, at + w, 8.22), t) - o - Vec3::Y * 4.0 * t * (1.0 - t) * 0.85
									})
									.collect();
								posts.tube(&line, 0.013, 3, [0.03, 0.03, 0.03, 1.0]);
							}
						}
					}
					let _ = foot;
				}
				// The bridge: its slab, the walls along it, what holds it up.
				if q.deck || next.deck {
					let mid = (q.p + next.p) * 0.5 - o;
					let long = q.p.distance(next.p) * 0.5 + 0.02;
					let tilt = Quat::from_rotation_arc(Vec3::X, (next.p - q.p).normalize());
					let c = [0.85, 0.84, 0.82, 1.0];
					stone.turned(mid + tilt * Vec3::new(0.0, -0.62, 0.0), Vec3::new(long, 0.6, half + 0.75), tilt, c);
					for side in [-1.0f32, 1.0] {
						stone.turned(mid + tilt * Vec3::new(0.0, 0.42, side * (half + 0.55)), Vec3::new(long, 0.48, 0.16), tilt, c);
						let z = side * (half + 0.55);
						geo.rod(up(q, z, 1.16) - o, up(next, z, 1.16) - o, 0.04, 6, [0.6, 0.6, 0.62, 1.0]);
						if i % 2 == 0 {
							geo.rod(up(q, z, 0.85) - o, up(q, z, 1.16) - o, 0.03, 6, [0.6, 0.6, 0.62, 1.0]);
						}
					}
				}
			}
			st.put(o, m.mesh(true), if joined || road.kind == Kind::Trail && !wild { &tar[3] } else { mat }, None, false);
			if !v.idx.is_empty() {
				st.put(o, v.mesh(true), if wild { &floor } else { &grass }, None, false);
			}
			for (g, mat, far) in [(geo, &steel, 340.0), (stone, &concrete, 3000.0), (posts, &dull, 340.0), (eyes, &amber, 260.0)] {
				if g.any() {
					st.put(o, g.mesh(2.0), mat, Some((0.0, far)), true);
				}
			}
			for p in &mut st.out.pieces[before..] {
				p.only = mine;
			}
		}
	}
	// The bridges' legs, between the two ways and at the sides.
	for r in [roads::MILLER] {
		let pts = &n.roads[r].pts;
		for (a, up_to) in [(roads::EAST, 10.5f32), (roads::WEST, 10.5)] {
			let Some(q) = pts.iter().filter(|q| q.deck).min_by(|x, y| {
				let d = |q: &&Pt| n.near(q.flat()).iter().find(|m| m.road == a).map_or(99.0, |m| m.side.abs());
				d(x).total_cmp(&d(y))
			}) else {
				continue;
			};
			let mut g = Geo::default();
			let o = Vec3::new(q.p.x, roads::base(q.flat()), q.p.z);
			for s in [-up_to, up_to] {
				let at = q.flat() + q.t * s;
				for x in [-2.6f32, 2.6] {
					let p = at + q.right() * x;
					let foot = Vec3::new(p.x, o.y - 1.5, p.y) - o;
					g.rod(foot, foot + Vec3::Y * (q.p.y - o.y + 0.4), 0.48, 14, [0.82, 0.81, 0.79, 1.0]);
				}
				let cap = Vec3::new(at.x, q.p.y - 1.55, at.y) - o;
				g.turned(cap, Vec3::new(0.65, 0.42, 4.2), Quat::from_rotation_y(-q.t.y.atan2(q.t.x)), [0.82, 0.81, 0.79, 1.0]);
			}
			st.put(o, g.mesh(2.0), &concrete, None, true);
		}
	}
	// Where roads meet.
	for (at, r) in APRONS {
		let o = Vec3::new(at.x, 0.0, at.y);
		let mut m = Sheet::default();
		// (Grass behind the corners; the corners themselves after.)
		let r = r + 1.2;
		let y = |p: Vec2| roads::base(p) + LIFT - 0.055;
		let mid = m.v(Vec3::Y * y(at), Vec3::Y, Vec2::ZERO, [0.95; 4]);
		for k in 0..=40 {
			let d = Vec2::from_angle(k as f32 / 40.0 * TAU) * r;
			m.v(Vec3::new(d.x, y(at + d), d.y), Vec3::Y, d / 3.0, [0.95, 0.95, 0.95, 1.0]);
			if k > 0 {
				m.idx.extend([mid, k + 1, k]);
			}
		}
		st.put(o, m.mesh(true), &grass, None, false);
	}
	for (side, main, stops) in [(roads::EXIT_ONE, roads::NINE, true), (roads::UP, roads::NINE, false), (roads::EXIT_TWO, roads::ASYLUM, true)] {
		let s = &n.roads[side].pts;
		let (end, off) = if stops { (s[s.len() - 1], s[s.len() - 6]) } else { (s[0], s[5]) };
		let Some(c) = n.roads[main].pts.iter().min_by(|a, b| a.flat().distance(end.flat()).total_cmp(&b.flat().distance(end.flat()))).copied() else { continue };
		let t = c.t;
		let d = (off.flat() - end.flat()).normalize();
		let across = if d.dot(c.right()) > 0.0 { c.right() } else { -c.right() };
		// Where the side road's middle crosses the main road's.
		let x = end.flat() - d * ((end.flat() - c.flat()).dot(across) / d.dot(across));
		let o = Vec3::new(x.x, 0.0, x.y);
		let put = |m: &mut Sheet, p: Vec2, y: f32| m.v(Vec3::new(p.x, roads::base(p) + LIFT + y, p.y) - o, Vec3::Y, p / 12.0, [0.97, 0.97, 0.97, 1.0]);
		let (mut m, mut p) = (Sheet::default(), Sheet::default());
		for e in [-1.0f32, 1.0] {
			const R: f32 = 10.0;
			let k = x + across * 3.8 / d.dot(across) * 1.0 + t * e * 3.3;
			let heart = put(&mut m, k - across * 0.9 - t * e * 0.9, 0.003);
			for i in 0..=12 {
				let a = i as f32 / 12.0;
				let q = (k + t * e * R) * (1.0 - a) * (1.0 - a) + k * 2.0 * a * (1.0 - a) + (k + d * R) * a * a;
				let v = put(&mut m, q, 0.003);
				if i > 0 {
					// (Whichever way round faces up.)
					let (u, w) = (Vec3::from(m.pos[v as usize - 1]) - Vec3::from(m.pos[heart as usize]), Vec3::from(m.pos[v as usize]) - Vec3::from(m.pos[heart as usize]));
					m.idx.extend(if u.cross(w).y > 0.0 { [heart, v - 1, v] } else { [heart, v, v - 1] });
				}
			}
		}
		// The main road's edge line stops for it.
		let mut slab = |m: &mut Sheet, a: Vec2, b: Vec2, half: f32, y: f32| {
			let dir = (b - a).normalize();
			let s = Vec2::new(-dir.y, dir.x) * half;
			let v = [a - s, a + s, b - s, b + s].map(|q| put(m, q, y));
			m.idx.extend([v[0], v[2], v[1], v[1], v[2], v[3]]);
		};
		slab(&mut m, x + across * 3.45 - t * 9.5, x + across * 3.45 + t * 9.5, 0.2, 0.010);
		if stops {
			// Drawn across the end of it, where you stop.
			let l = x + d * 6.2;
			slab(&mut p, l - t * 2.25, l + t * 2.25, 0.26, 0.016);
			st.put(o, p.mesh(false), &paint_white, None, false);
		}
		st.put(o, m.mesh(true), &tar[3], None, false);
	}
	// ---- lamps down the middle of the motorway
	let mut heads = Vec::new();
	let mut k = 8;
	while k < n.roads[roads::EAST].pts.len() {
		let q = n.roads[roads::EAST].pts[k];
		k += 18;
		let at = -(12.5);
		let spot = q.flat() + q.right() * at;
		if n.near(spot).iter().any(|m| m.road > roads::WEST && m.side.abs() < 7.0) {
			continue;
		}
		let o = Vec3::new(spot.x, q.p.y, spot.y);
		let (mut g, mut lit) = (Geo::default(), Geo::default());
		let c = [0.6, 0.61, 0.62, 1.0];
		g.rod(Vec3::Y * -1.0, Vec3::Y * 11.2, 0.1, 8, c);
		let turn = Quat::from_rotation_y(-q.t.y.atan2(q.t.x));
		for s in [-1.0f32, 1.0] {
			let out = Vec3::new(q.right().x, 0.0, q.right().y) * s;
			g.tube(&[Vec3::Y * 11.0, Vec3::Y * 11.9 + out * 1.0, Vec3::Y * 12.1 + out * 4.4], 0.06, 6, c);
			let head = Vec3::Y * 12.05 + out * 4.8;
			g.turned(head + Vec3::Y * 0.04, Vec3::new(0.17, 0.07, 0.42), turn, [0.3, 0.3, 0.31, 1.0]);
			lit.turned(head - Vec3::Y * 0.05, Vec3::new(0.13, 0.025, 0.33), turn, [1.0; 4]);
			heads.push(o + head);
		}
		st.put(o, g.mesh(1.0), &steel, Some((0.0, 900.0)), false);
		st.put(o, lit.mesh(1.0), &sodium, None, false);
	}
	st.out.lamps = heads;

	// ---- signs
	let green = ([6, 86, 52], [240, 242, 238]);
	let blue = ([18, 62, 140], [240, 242, 240]);
	let white = ([236, 236, 230], [18, 18, 18]);
	let yellow = ([240, 178, 20], [20, 18, 12]);
	let brown = ([92, 54, 26], [240, 236, 226]);
	let mut s = |road: usize, at: (f32, f32), place: (f32, f32), size: (f32, f32), col, lines: &[Words], back: bool| {
		sign(&mut st, mats, images, &steel, road, Vec2::new(at.0, at.1), place, size, col, lines, back)
	};
	use roads::{ASYLUM, EAST, EXIT_ONE, EXIT_TWO, NINE, TRAIL};
	s(EAST, (60.0, 0.0), (3.0, 2.2), (5.2, 3.0), green, &[Words("EXIT 41", 0.2, 0.1), Words("Wintergrove", 0.25, 0.38), Words("1/2 MILE", 0.18, 0.72)], false);
	s(EAST, (260.0, -30.0), (3.0, 1.9), (2.8, 2.2), blue, &[Words("HARDWARE", 0.22, 0.12), Words("GAS  FOOD", 0.22, 0.42), Words("NEXT RIGHT", 0.17, 0.74)], false);
	s(EAST, (690.0, -20.0), (3.0, 2.2), (5.2, 3.0), green, &[Words("EXIT 41", 0.2, 0.1), Words("County Road 9", 0.25, 0.38), Words("EXIT ONLY", 0.18, 0.72)], false);
	s(EAST, (-40.0, 0.0), (2.9, 1.6), (0.95, 1.25), white, &[Words("SPEED", 0.17, 0.09), Words("LIMIT", 0.17, 0.29), Words("65", 0.4, 0.51)], false);
	s(EAST, (1082.0, 45.0), (2.4, 1.4), (2.0, 1.6), green, &[Words("EXIT", 0.32, 0.12), Words("41", 0.4, 0.5)], false);
	s(EXIT_ONE, (1195.0, 190.0), (1.9, 1.5), (0.9, 1.1), yellow, &[Words("25", 0.5, 0.12), Words("MPH", 0.2, 0.7)], false);
	s(EXIT_ONE, (1247.0, 396.0), (1.9, 1.9), (0.85, 0.85), ([176, 18, 22], [245, 245, 245]), &[Words("STOP", 0.4, 0.3)], false);
	s(NINE, (1290.0, 432.0), (2.2, 1.7), (2.9, 1.9), green, &[Words("Hollis Hardware", 0.2, 0.16), Words("I-84 East  1/4", 0.2, 0.56)], false);
	s(NINE, (1610.0, 440.0), (2.2, 1.6), (0.75, 0.98), white, &[Words("SPEED", 0.17, 0.09), Words("LIMIT", 0.17, 0.29), Words("45", 0.4, 0.51)], false);
	s(NINE, (1690.0, 452.0), (5.5, 2.6), (9.0, 4.2), ([22, 40, 92], [246, 244, 238]), &[Words("RE-ELECT SENATOR", 0.16, 0.12), Words("CORRINE ASHBY", 0.36, 0.32), Words("SAFER STREETS.  BRIGHTER DAYS.", 0.1, 0.77)], false);
	s(TRAIL, (2300.0, 118.0), (0.6, 1.0), (1.9, 1.1), brown, &[Words("WINTERGROVE MALL", 0.24, 0.16), Words("CLOSED  -  NO ENTRY", 0.18, 0.6)], false);
	s(NINE, (1625.0, 436.0), (2.2, 1.7), (2.6, 1.8), green, &[Words("I-84 EAST", 0.3, 0.14), Words("NEXT LEFT", 0.22, 0.6)], false);
	s(EAST, (3130.0, 35.0), (2.9, 1.6), (0.95, 1.25), white, &[Words("SPEED", 0.17, 0.09), Words("LIMIT", 0.17, 0.29), Words("65", 0.4, 0.51)], false);
	s(EAST, (3230.0, 20.0), (4.5, 2.8), (9.0, 4.2), ([150, 24, 28], [246, 244, 238]), &[Words("MAYOR DALE WHITLOCK", 0.26, 0.14), Words("HE KEPT HIS WORD.", 0.22, 0.48), Words("VOTE NOV 5", 0.12, 0.78)], false);
	s(EAST, (3480.0, 5.0), (3.0, 2.2), (5.2, 3.0), green, &[Words("EXIT 44", 0.2, 0.1), Words("Asylum Road", 0.25, 0.38), Words("EXIT ONLY", 0.18, 0.72)], false);
	s(EAST, (3902.0, 45.0), (2.4, 1.4), (2.0, 1.6), green, &[Words("EXIT", 0.32, 0.12), Words("44", 0.4, 0.5)], false);
	s(EXIT_TWO, (4078.0, 376.0), (1.9, 1.9), (0.85, 0.85), ([176, 18, 22], [245, 245, 245]), &[Words("STOP", 0.4, 0.3)], false);
	s(ASYLUM, (4330.0, 452.0), (2.2, 1.7), (3.2, 1.8), green, &[Words("Holloway High", 0.26, 0.16), Words("St. Agnes  2", 0.22, 0.58)], false);
	s(ASYLUM, (5120.0, 425.0), (2.2, 1.8), (1.1, 1.1), yellow, &[Words("STEEP", 0.24, 0.16), Words("GRADE", 0.24, 0.52)], false);
	s(ASYLUM, (5700.0, 440.0), (2.2, 1.6), (0.9, 1.1), yellow, &[Words("DEER", 0.3, 0.16), Words("NEXT 1 MI", 0.17, 0.62)], false);
	s(ASYLUM, (6560.0, 590.0), (2.2, 1.6), (3.0, 1.7), ([200, 200, 192], [60, 40, 36]), &[Words("ST. AGNES GENERAL", 0.24, 0.16), Words("NO THROUGH ROAD", 0.18, 0.6)], false);

	// ---- what stands where the levels are when you're not at them: the dark bulk of them
	for (site, size, hue) in [(Site::Mall, (64.6, 15.0, 41.0), rgb(86, 80, 72)), (Site::School, (64.6, 12.0, 16.6), rgb(96, 50, 40)), (Site::Hospital, (64.6, 36.0, 16.6), rgb(98, 94, 86))] {
		let o = Vec3::new(site.at().x, 0.0, site.at().y);
		let mut g = Geo::default();
		let a = Vec3::new(-52.3, -0.5, -8.3);
		g.bx(a, a + Vec3::new(size.0, size.1, size.2), hue);
		g.bx(a + Vec3::new(-0.2, size.1 - 0.6, -0.2), a + Vec3::new(size.0 + 0.2, size.1 + 0.5, size.2 + 0.2), rgb(60, 58, 54));
		let dark = rgb(9, 10, 12);
		for f in 0..((size.1 - 2.0) / 4.0) as usize {
			for k in 0..16 {
				let x = -50.0 + k as f32 * 3.95;
				g.bx(Vec3::new(x, 1.2 + f as f32 * 4.0, -8.34), Vec3::new(x + 2.2, 3.0 + f as f32 * 4.0, -8.28), dark);
			}
		}
		let i = st.put(o, g.mesh(2.0), &dull, None, true);
		st.out.pieces[i].only = Some(site);
	}
	info!("country made in {:.1}s: {} pieces", began.elapsed().as_secs_f32(), st.out.pieces.len());
	st.out
}

/// The country, sorted by where it is: what's only seen close to is put down close to.
#[derive(Resource)]
pub struct Stock {
	o:     Vec3,
	pieces: Vec<Piece>,
	cells: [std::collections::HashMap<(i32, i32), Vec<usize>>; 3],
	live:  std::collections::HashMap<(usize, i32, i32), Vec<Entity>>
}

/// For each sort: how big its squares are, and how far off they're put down.
const SORTS: [(f32, f32); 3] = [(60.0, 150.0), (110.0, 430.0), (180.0, 900.0)];

/// Put down what's come near, take up what's gone by.
pub fn stream(
	mut commands: Commands,
	j: Res<super::Journey>,
	player: Res<crate::player::Player>,
	title: Res<crate::title::Title>,
	stock: Option<ResMut<Stock>>
) {
	let Some(mut st) = stock else { return };
	let st = &mut *st;
	let eye = if j.aboard && !title.on { j.van.at } else { Vec2::new(player.pos.x + st.o.x, player.pos.z + st.o.z) };
	// (Further ahead than behind.)
	let eye = eye + if j.aboard { super::drive::ahead(j.van.yaw) * 60.0 } else { Vec2::ZERO };
	let first = st.live.is_empty();
	let mut left = if first { usize::MAX } else { 2 };
	// On foot at a building you can't see past its own woods.
	let near = if j.aboard && !title.on { 1.0 } else { 0.5 };
	for (k, (size, far)) in SORTS.into_iter().enumerate() {
		let far = far * if k == 2 { near } else { 1.0 };
		let c = (eye / size).floor().as_ivec2();
		let n = (far / size).ceil() as i32;
		let mut want: Vec<(f32, (i32, i32))> = Vec::new();
		for x in -n..=n {
			for z in -n..=n {
				let cell = (c.x + x, c.y + z);
				let mid = (Vec2::new(cell.0 as f32, cell.1 as f32) + 0.5) * size;
				let d = mid.distance(eye);
				if d < far + size * 0.5 && st.cells[k].contains_key(&cell) && !st.live.contains_key(&(k, cell.0, cell.1)) {
					want.push((d, cell));
				}
			}
		}
		want.sort_by(|a, b| a.0.total_cmp(&b.0));
		for (_, cell) in want {
			if left == 0 {
				break;
			}
			left -= 1;
			let made = st.cells[k][&cell].iter().map(|i| put(&mut commands, &st.pieces[*i], st.o)).collect();
			st.live.insert((k, cell.0, cell.1), made);
		}
		let gone: Vec<_> = st
			.live
			.keys()
			.filter(|(s, x, z)| *s == k && ((Vec2::new(*x as f32, *z as f32) + 0.5) * size).distance(eye) > far + size * 1.8)
			.copied()
			.collect();
		for g in gone {
			for e in st.live.remove(&g).unwrap_or_default() {
				commands.entity(e).try_despawn();
			}
		}
	}
}

fn put(
	commands: &mut Commands,
	p: &Piece,
	o: Vec3
) -> Entity {
	let mut e = commands.spawn((
		Country,
		Mesh3d(p.mesh.clone()),
		p.bound,
		MeshMaterial3d(p.mat.clone()),
		Transform::from_translation(p.at - o).with_rotation(Quat::from_rotation_y(p.turn)).with_scale(Vec3::splat(p.scale))
	));
	if let Some((a, b)) = p.range {
		e.insert(VisibilityRange { start_margin: (a - 10.0f32).max(0.0)..a, end_margin: b - 10.0..b, use_aabb: false });
	}
	if !p.shade {
		e.insert(NotShadowCaster);
	}
	e.id()
}

/// Walk every way there and see that the road's on top, all of it, with nothing over it.
fn check(
	pieces: &[Piece],
	meshes: &Assets<Mesh>
) {
	use bevy::mesh::VertexAttributeValues::Float32x3;
	let mut grid: std::collections::HashMap<(i32, i32), Vec<[Vec3; 3]>> = default();
	for p in pieces.iter().filter(|p| !p.always && p.range.is_none()) {
		let Some(m) = meshes.get(&p.mesh) else { continue };
		let (Some(Float32x3(pos)), Some(idx)) = (m.attribute(Mesh::ATTRIBUTE_POSITION), m.indices()) else { continue };
		let idx: Vec<usize> = idx.iter().collect();
		for t in idx.chunks_exact(3) {
			let t = [0, 1, 2].map(|k| Vec3::from(pos[t[k]]) + p.at);
			let (lo, hi) = (t[0].min(t[1]).min(t[2]) / 8.0, t[0].max(t[1]).max(t[2]) / 8.0);
			for x in lo.x.floor() as i32..=hi.x.floor() as i32 {
				for z in lo.z.floor() as i32..=hi.z.floor() as i32 {
					grid.entry((x, z)).or_default().push(t);
				}
			}
		}
	}
	for (l, leg) in net().legs.iter().enumerate() {
		let (mut over, mut gone, mut all) = (0, 0, 0);
		for q in &leg.pts {
			for side in [-1.0f32, 0.0, 1.0] {
				let p = q.flat() + q.right() * side;
				all += 1;
				let (mut top, mut on) = (f32::MIN, false);
				for [a, b, c] in grid.get(&((p.x / 8.0).floor() as i32, (p.y / 8.0).floor() as i32)).into_iter().flatten() {
					let (u, v, w) = (Vec2::new(b.x - a.x, b.z - a.z), Vec2::new(c.x - a.x, c.z - a.z), p - Vec2::new(a.x, a.z));
					let d = u.perp_dot(v);
					if d.abs() < 1e-6 {
						continue;
					}
					let (s, t) = (w.perp_dot(v) / d, u.perp_dot(w) / d);
					if s < 0.0 || t < 0.0 || s + t > 1.0 {
						continue;
					}
					let y = a.y + (b.y - a.y) * s + (c.y - a.y) * t - q.p.y;
					if y < 2.5 {
						top = top.max(y);
						on |= y.abs() < 0.09;
					}
				}
				let bad = if !on { gone += 1; true } else if top > 0.09 { over += 1; true } else { false };
				if bad && (over + gone) % 25 == 1 {
					info!("road-check leg {l} at {:.0} m ({:.0}, {:.0}) side {side}: top {top:.2}, road there {on}", q.s, p.x, p.y);
				}
			}
		}
		info!("road-check leg {l}: {all} places, {over} with something over the road, {gone} with no road");
	}
}

/// Put the country down round the level that's up.
pub fn lay(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	here: Site
) {
	let kept = {
		let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
		k.get_or_insert_with(|| make(meshes, mats, images)).clone()
	};
	let o = Vec3::new(here.at().x, 0.0, here.at().y);
	let pieces: Vec<Piece> = kept.pieces.into_iter().filter(|p| p.only != Some(here)).collect();
	if std::env::var("STORY_CHECK").is_ok() {
		check(&pieces, meshes);
	}
	let mut cells: [std::collections::HashMap<(i32, i32), Vec<usize>>; 3] = default();
	for (i, p) in pieces.iter().enumerate() {
		if p.always {
			put(commands, p, o + Vec3::Y * p.at.y);
			continue;
		}
		let k = match p.range {
			Some((_, b)) if b < 130.0 => 0,
			Some((_, b)) if b < 450.0 => 1,
			_ => 2
		};
		let c = (Vec2::new(p.at.x, p.at.z) / SORTS[k].0).floor().as_ivec2();
		cells[k].entry((c.x, c.y)).or_default().push(i);
	}
	commands.insert_resource(Stock { o, pieces, cells, live: default() });
	commands.insert_resource(Lamps(kept.lamps.iter().map(|l| *l - o).collect()));
	let _ = (TILE, STEP);
}
