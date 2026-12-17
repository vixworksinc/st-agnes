//! The acoustic ray tracer. Pure code: no Bevy types, only `glam` maths, so every
//! part of it is unit-tested headless.
//!
//! * [`AcousticWorld`]: axis-aligned boxes with materials behind a uniform grid
//!   (the vaudio design uses a BVH; for a few thousand boxes in a long, flat
//!   building a hashed 4 m grid with a DDA walk is as quick and far simpler).
//! * Occlusion and permeation: five jittered line-of-sight rays from listener to
//!   source; each pays the two-band transmission of every wall it crosses.
//! * Portal routing: when walls are in the way, a grid search at ear height finds the
//!   way round through doorways; the sound seems to come from the last corner
//!   before the listener, later, softer and duller.
//! * [`RayPaths`]: persistent bounce paths from one origin, with seeded scatter
//!   directions so a cached path is a valid hypothesis. Each frame they are
//!   revalidated (a cheap line-of-sight check from the new origin, a full re-cast
//!   for a rotating window of rays) and only the missing bounces are extended. They
//!   write an echogram that `reverb::derive` turns into a room.

use std::{
	cmp::Reverse,
	collections::{BinaryHeap, HashMap}
};

use bevy::math::Vec3;

use super::{
	materials::{air_default, Material, BANDS, HF, LF},
	reverb::{cutoff_for_ratio, Echogram, BINS, BIN_MS}
};

pub const SPEED_OF_SOUND: f32 = 343.0;
const CELL: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct Box3 {
	pub min: Vec3,
	pub max: Vec3,
	pub mat: Material
}

impl Box3 {
	pub fn new(
		min: Vec3,
		max: Vec3,
		mat: Material
	) -> Self {
		Box3 {
			min: min.min(max),
			max: min.max(max),
			mat
		}
	}
	fn extent(&self) -> f32 {
		(self.max - self.min).max_element()
	}
	fn inside(
		&self,
		p: Vec3
	) -> bool {
		p.x > self.min.x + 1e-3
			&& p.x < self.max.x - 1e-3
			&& p.y > self.min.y + 1e-3
			&& p.y < self.max.y - 1e-3
			&& p.z > self.min.z + 1e-3
			&& p.z < self.max.z - 1e-3
	}
}

/// A ray against a box: `(t_enter, t_exit, axis of entry)`, `t` in units of `dir`.
fn slab(
	b: &Box3,
	o: Vec3,
	dir: Vec3
) -> Option<(f32, f32, usize)> {
	let safe = |v: f32| {
		if v.abs() < 1e-9 {
			1e-9f32.copysign(if v.is_sign_negative() { -1.0 } else { 1.0 })
		} else {
			v
		}
	};
	let inv = Vec3::new(1.0 / safe(dir.x), 1.0 / safe(dir.y), 1.0 / safe(dir.z));
	let t1 = (b.min - o) * inv;
	let t2 = (b.max - o) * inv;
	let (lo, hi) = (t1.min(t2), t1.max(t2));
	let tn = lo.max_element();
	let tf = hi.min_element();
	if tf < tn || tn.is_nan() || tf.is_nan() {
		return None;
	}
	let axis = if lo.x >= lo.y && lo.x >= lo.z {
		0
	} else if lo.y >= lo.z {
		1
	} else {
		2
	};
	Some((tn, tf, axis))
}

pub struct Hit {
	pub t:      f32,
	pub normal: Vec3,
	pub mat:    Material,
	pub index:  u32
}

/// The scene: boxes, a hashed grid over their footprints, and a generation number
/// that changes whenever the scene does (cached paths compare it).
pub struct AcousticWorld {
	boxes:          Vec<Box3>,
	cells:          HashMap<(i32, i32), Vec<u32>>,
	/// Boxes too big for the grid (ground planes), tested on every query.
	always:         Vec<u32>,
	pub generation: u64
}

fn cell_of(v: f32) -> i32 {
	(v / CELL).floor() as i32
}

impl AcousticWorld {
	pub fn new(
		boxes: Vec<Box3>,
		generation: u64
	) -> Self {
		let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
		let mut always = Vec::new();
		for (i, b) in boxes.iter().enumerate() {
			let (x0, x1) = (cell_of(b.min.x), cell_of(b.max.x));
			let (z0, z1) = (cell_of(b.min.z), cell_of(b.max.z));
			if (x1 - x0 + 1) as i64 * (z1 - z0 + 1) as i64 > 144 {
				always.push(i as u32);
				continue;
			}
			for x in x0..=x1 {
				for z in z0..=z1 {
					cells.entry((x, z)).or_default().push(i as u32);
				}
			}
		}
		AcousticWorld {
			boxes,
			cells,
			always,
			generation
		}
	}

	pub fn len(&self) -> usize {
		self.boxes.len()
	}
	pub fn is_empty(&self) -> bool {
		self.boxes.is_empty()
	}
	pub fn boxes(&self) -> &[Box3] {
		&self.boxes
	}

	/// Boxes whose grid cells the segment passes through.
	fn gather(
		&self,
		a: Vec3,
		b: Vec3,
		out: &mut Vec<u32>
	) {
		out.clear();
		out.extend_from_slice(&self.always);
		let (mut ix, mut iz) = (cell_of(a.x), cell_of(a.z));
		let (ex, ez) = (cell_of(b.x), cell_of(b.z));
		let (dx, dz) = (b.x - a.x, b.z - a.z);
		let (sx, sz) = (if dx > 0.0 { 1 } else { -1 }, if dz > 0.0 { 1 } else { -1 });
		let inf = f32::INFINITY;
		let (tdx, tdz) = (
			if dx.abs() > 1e-9 { CELL / dx.abs() } else { inf },
			if dz.abs() > 1e-9 { CELL / dz.abs() } else { inf }
		);
		let mut tx = if dx > 0.0 {
			((ix + 1) as f32 * CELL - a.x) / dx
		} else if dx < 0.0 {
			(ix as f32 * CELL - a.x) / dx
		} else {
			inf
		};
		let mut tz = if dz > 0.0 {
			((iz + 1) as f32 * CELL - a.z) / dz
		} else if dz < 0.0 {
			(iz as f32 * CELL - a.z) / dz
		} else {
			inf
		};
		for _ in 0..1024 {
			if let Some(v) = self.cells.get(&(ix, iz)) {
				out.extend_from_slice(v);
			}
			if (ix == ex && iz == ez) || (tx > 1.0 && tz > 1.0) {
				break;
			}
			if tx < tz {
				ix += sx;
				tx += tdx;
			} else {
				iz += sz;
				tz += tdz;
			}
		}
		out.sort_unstable();
		out.dedup();
	}

	/// The nearest box along a ray, if any within `max`.
	pub fn cast(
		&self,
		o: Vec3,
		dir: Vec3,
		max: f32
	) -> Option<Hit> {
		let mut ids = Vec::with_capacity(32);
		self.gather(o, o + dir * max, &mut ids);
		let mut best: Option<Hit> = None;
		for i in ids {
			let b = &self.boxes[i as usize];
			if b.inside(o) {
				continue;
			}
			let Some((tn, tf, axis)) = slab(b, o, dir) else {
				continue;
			};
			if tf < 0.0 || tn < 1e-4 || tn > max {
				continue;
			}
			if best.as_ref().is_none_or(|h| tn < h.t) {
				let mut n = Vec3::ZERO;
				n[axis] = -dir[axis].signum();
				best = Some(Hit {
					t:      tn,
					normal: n,
					mat:    b.mat,
					index:  i
				});
			}
		}
		best
	}

	/// Nothing at least `min_size` big between the points (boxes holding either
	/// point are ignored: a source standing in its own wall isn't walled in).
	pub fn clear(
		&self,
		a: Vec3,
		b: Vec3,
		min_size: f32
	) -> bool {
		let d = b - a;
		let len = d.length();
		if len < 1e-4 {
			return true;
		}
		let dir = d / len;
		let mut ids = Vec::with_capacity(32);
		self.gather(a, b, &mut ids);
		for i in ids {
			let bx = &self.boxes[i as usize];
			if bx.extent() < min_size || bx.inside(a) || bx.inside(b) {
				continue;
			}
			if let Some((tn, tf, _)) = slab(bx, a, dir) {
				if tn.max(0.0) < tf.min(len) - 0.02 {
					return false;
				}
			}
		}
		true
	}

	/// Energy left per band after a straight line between the points, and how many
	/// walls it crossed. Boxes smaller than 0.9 m (furniture) don't count.
	pub fn permeate(
		&self,
		a: Vec3,
		b: Vec3
	) -> ([f32; BANDS], u32) {
		let mut e = [1.0; BANDS];
		let d = b - a;
		let len = d.length();
		if len < 1e-4 {
			return (e, 0);
		}
		let dir = d / len;
		let mut ids = Vec::with_capacity(32);
		self.gather(a, b, &mut ids);
		let mut crossed = 0;
		for i in ids {
			let bx = &self.boxes[i as usize];
			if bx.extent() < 0.9 || bx.inside(a) || bx.inside(b) {
				continue;
			}
			if let Some((tn, tf, _)) = slab(bx, a, dir) {
				let t = tf.min(len) - tn.max(0.0);
				if t > 0.02 {
					let k = bx.mat.transmit(t);
					for j in 0..BANDS {
						e[j] *= k[j];
					}
					crossed += 1;
				}
			}
		}
		(e, crossed)
	}

	/// Distinct boxes whose footprint touches the rectangle.
	fn in_rect(
		&self,
		min: (f32, f32),
		max: (f32, f32)
	) -> Vec<u32> {
		let mut v = self.always.clone();
		for x in cell_of(min.0)..=cell_of(max.0) {
			for z in cell_of(min.1)..=cell_of(max.1) {
				if let Some(c) = self.cells.get(&(x, z)) {
					v.extend_from_slice(c);
				}
			}
		}
		v.sort_unstable();
		v.dedup();
		v
	}
}

// ---------------------------------------------------------------------------
// Portal routing
// ---------------------------------------------------------------------------

/// A way round the walls: where it bends, and how far it goes.
#[derive(Clone, Debug)]
pub struct Route {
	pub len:   f32,
	/// Listener end first, source end last; the corners in between.
	pub pts:   Vec<Vec3>,
	/// Sum of the angles the path turns through, radians.
	pub turn:  f32,
	pub bends: u32
}

const RCELL: f32 = 0.5;

struct Raster {
	ox:      f32,
	oz:      f32,
	nx:      usize,
	nz:      usize,
	blocked: Vec<bool>
}

impl Raster {
	fn at(
		&self,
		x: i64,
		z: i64
	) -> bool {
		x < 0 || z < 0 || x >= self.nx as i64 || z >= self.nz as i64 || self.blocked[z as usize * self.nx + x as usize]
	}
	fn cell(
		&self,
		x: f32,
		z: f32
	) -> (i64, i64) {
		(
			((x - self.ox) / RCELL).floor() as i64,
			((z - self.oz) / RCELL).floor() as i64
		)
	}
	fn centre(
		&self,
		c: (i64, i64)
	) -> (f32, f32) {
		(
			self.ox + (c.0 as f32 + 0.5) * RCELL,
			self.oz + (c.1 as f32 + 0.5) * RCELL
		)
	}
	/// Is the straight line between two cells free?
	fn los(
		&self,
		a: (i64, i64),
		b: (i64, i64)
	) -> bool {
		let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * 2).max(1);
		for k in 0..=n {
			let t = k as f32 / n as f32;
			let x = (a.0 as f32 + (b.0 - a.0) as f32 * t).round() as i64;
			let z = (a.1 as f32 + (b.1 - a.1) as f32 * t).round() as i64;
			if self.at(x, z) && (x, z) != a && (x, z) != b {
				return false;
			}
		}
		true
	}
}

/// Search for a way from `from` to `to` at their height, round whatever blocks it.
pub fn find_route(
	w: &AcousticWorld,
	from: Vec3,
	to: Vec3
) -> Option<Route> {
	let direct = from.distance(to);
	let pad = 10.0;
	let (lo, hi) = (
		(from.x.min(to.x) - pad, from.z.min(to.z) - pad),
		(from.x.max(to.x) + pad, from.z.max(to.z) + pad)
	);
	let (nx, nz) = (
		((hi.0 - lo.0) / RCELL).ceil() as usize,
		((hi.1 - lo.1) / RCELL).ceil() as usize
	);
	if nx * nz > 90_000 || direct > 45.0 {
		return None;
	}
	let y = (from.y + to.y) * 0.5;
	let mut r = Raster {
		ox: lo.0,
		oz: lo.1,
		nx,
		nz,
		blocked: vec![false; nx * nz]
	};
	for i in w.in_rect(lo, hi) {
		let b = &w.boxes[i as usize];
		if b.extent() < 0.5 || b.min.y > y + 0.25 || b.max.y < y - 0.25 {
			continue;
		}
		// Inflated a little so corners sit in open air.
		// Cells whose centres fall inside the inflated box.
		let first = |v: f32, o: f32| ((v - o) / RCELL - 0.5).ceil() as i64;
		let last = |v: f32, o: f32| ((v - o) / RCELL - 0.5).floor() as i64;
		let (x0, z0) = (first(b.min.x - 0.15, r.ox), first(b.min.z - 0.15, r.oz));
		let (x1, z1) = (last(b.max.x + 0.15, r.ox), last(b.max.z + 0.15, r.oz));
		for z in z0.max(0)..=z1.min(nz as i64 - 1) {
			for x in x0.max(0)..=x1.min(nx as i64 - 1) {
				r.blocked[z as usize * nx + x as usize] = true;
			}
		}
	}
	let s = r.cell(from.x, from.z);
	let g = r.cell(to.x, to.z);
	// The ends may sit inside a thick wall's inflation: open a hole around them.
	for c in [s, g] {
		for dz in -1..=1 {
			for dx in -1..=1 {
				let (x, z) = (c.0 + dx, c.1 + dz);
				if x >= 0 && z >= 0 && (x as usize) < nx && (z as usize) < nz {
					r.blocked[z as usize * nx + x as usize] = false;
				}
			}
		}
	}
	if s.0 < 0
		|| s.1 < 0
		|| g.0 < 0
		|| g.1 < 0
		|| s.0 >= nx as i64
		|| g.0 >= nx as i64
		|| s.1 >= nz as i64
		|| g.1 >= nz as i64
	{
		return None;
	}
	// A* over 8 neighbours, no corner cutting. Costs in centimetres so they sort.
	let idx = |c: (i64, i64)| c.1 as usize * nx + c.0 as usize;
	let h = |c: (i64, i64)| {
		let (dx, dz) = ((c.0 - g.0).abs() as f32, (c.1 - g.1).abs() as f32);
		((dx.max(dz) + (std::f32::consts::SQRT_2 - 1.0) * dx.min(dz)) * RCELL * 100.0) as u32
	};
	let mut cost = vec![u32::MAX; nx * nz];
	let mut prev = vec![usize::MAX; nx * nz];
	let mut heap = BinaryHeap::new();
	cost[idx(s)] = 0;
	heap.push(Reverse((h(s), idx(s))));
	let mut expanded = 0;
	let mut found = false;
	while let Some(Reverse((_, i))) = heap.pop() {
		let c = ((i % nx) as i64, (i / nx) as i64);
		if c == g {
			found = true;
			break;
		}
		expanded += 1;
		if expanded > 60_000 {
			break;
		}
		for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
			let n = (c.0 + dx, c.1 + dz);
			if r.at(n.0, n.1) {
				continue;
			}
			let diag = dx != 0 && dz != 0;
			if diag && (r.at(c.0 + dx, c.1) || r.at(c.0, c.1 + dz)) {
				continue;
			}
			let step = if diag { 71 } else { 50 };
			let nc = cost[i].saturating_add(step);
			if nc < cost[idx(n)] {
				cost[idx(n)] = nc;
				prev[idx(n)] = i;
				heap.push(Reverse((nc + h(n), idx(n))));
			}
		}
	}
	if !found {
		return None;
	}
	let mut cells = vec![g];
	let mut i = idx(g);
	while prev[i] != usize::MAX {
		i = prev[i];
		cells.push(((i % nx) as i64, (i / nx) as i64));
	}
	cells.reverse();
	// String-pull: keep only the cells where the line of sight to the next breaks.
	let mut keep = vec![cells[0]];
	let mut anchor = 0;
	while anchor + 1 < cells.len() {
		let mut next = anchor + 1;
		for j in (anchor + 1..cells.len()).rev() {
			if r.los(cells[anchor], cells[j]) {
				next = j;
				break;
			}
		}
		keep.push(cells[next]);
		anchor = next;
	}
	// Source first (`from`), listener last (`to`), corners between.
	let mut pts = vec![from];
	for c in keep.iter().skip(1).take(keep.len().saturating_sub(2)) {
		let (x, z) = r.centre(*c);
		pts.push(Vec3::new(x, 0.0, z));
	}
	pts.push(to);
	let total_xz: f32 = pts
		.windows(2)
		.map(|p| Vec3::new(p[1].x - p[0].x, 0.0, p[1].z - p[0].z).length())
		.sum();
	let mut run = 0.0;
	let n = pts.len();
	for k in 0..n {
		if k > 0 {
			run += Vec3::new(pts[k].x - pts[k - 1].x, 0.0, pts[k].z - pts[k - 1].z).length();
		}
		let t = if total_xz > 1e-4 { run / total_xz } else { 0.0 };
		pts[k].y = from.y + (to.y - from.y) * t;
	}
	// Cut corners the raster only needed for its own grid: skip any point the
	// exact boxes let us see past.
	let mut simple = vec![pts[0]];
	let mut k = 0;
	while k + 1 < pts.len() {
		let mut j = pts.len() - 1;
		while j > k + 1 && !w.clear(pts[k], pts[j], 0.5) {
			j -= 1;
		}
		simple.push(pts[j]);
		k = j;
	}
	let pts = simple;
	let n = pts.len();
	let len: f32 = pts.windows(2).map(|p| p[0].distance(p[1])).sum();
	let mut turn = 0.0;
	let mut bends = 0;
	for k in 1..n - 1 {
		let a = (pts[k] - pts[k - 1]).normalize_or_zero();
		let b = (pts[k + 1] - pts[k]).normalize_or_zero();
		let ang = a.dot(b).clamp(-1.0, 1.0).acos();
		if ang > 0.05 {
			turn += ang;
			bends += 1;
		}
	}
	(len < direct * 4.0 + 25.0).then_some(Route { len, pts, turn, bends })
}

// ---------------------------------------------------------------------------
// Per-source evaluation
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct SourceOpts {
	/// The old distance law `1 / (1 + (d / reach)^2)`, needed to weigh a longer route.
	pub reach: f32,
	/// 1 for a single line, 5 for the jittered bundle.
	pub rays:  usize,
	pub route: bool,
	pub air:   bool
}

impl SourceOpts {
	pub fn traced(reach: f32) -> SourceOpts {
		SourceOpts {
			reach,
			rays: 5,
			route: true,
			air: true
		}
	}
	pub fn simple(reach: f32) -> SourceOpts {
		SourceOpts {
			reach,
			rays: 1,
			route: false,
			air: false
		}
	}
}

/// What stands between a source and the listener.
#[derive(Clone, Copy, Debug)]
pub struct SourceFx {
	/// Low-band amplitude relative to the same sound in free air at the same
	/// distance: 1 when nothing is in the way, 0..1 behind walls. Multiply the old
	/// distance falloff by it.
	pub gain:        f32,
	pub gain_hf:     f32,
	pub cutoff_hz:   f32,
	/// Unit vector from the listener to where the sound seems to come from.
	pub dir:         Vec3,
	/// The path the sound effectively travels (the doorway route when that carries it).
	pub path_len:    f32,
	/// Seconds later than the straight line it arrives.
	pub extra_delay: f32,
	/// 0 clear .. 1 fully walled in.
	pub occlusion:   f32,
	/// Share of the sound arriving by the doorway route.
	pub routed:      f32
}

pub fn falloff(
	d: f32,
	reach: f32
) -> f32 {
	1.0 / (1.0 + (d / reach.max(0.1)).powi(2))
}

pub fn evaluate_source(
	w: &AcousticWorld,
	src: Vec3,
	ear: Vec3,
	o: &SourceOpts
) -> SourceFx {
	let to = src - ear;
	let d = to.length();
	let dir0 = if d > 0.05 { to / d } else { Vec3::Z };
	// Aim a bundle of rays at points around the source.
	let up = if dir0.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
	let u = dir0.cross(up).normalize_or_zero();
	let v = u.cross(dir0).normalize_or_zero();
	let offs = [Vec3::ZERO, u * 0.45, -u * 0.45, v * 0.45, -v * 0.45];
	let n = o.rays.clamp(1, 5);
	let mut e = [0.0f32; BANDS];
	for off in &offs[..n] {
		let (k, _) = w.permeate(ear, src + *off);
		for b in 0..BANDS {
			e[b] += k[b] / n as f32;
		}
	}
	if o.air {
		let a = air_default(d);
		e[HF] *= a[HF];
	}
	let mut total = e;
	let mut dir = dir0;
	let mut path_len = d;
	let mut delay = 0.0;
	let mut routed = 0.0;
	if o.route && e[LF] < 0.7 && to.y.abs() < 2.5 && d < 40.0 {
		if let Some(rt) = find_route(w, src, ear) {
			// Each bend of a diffracted path loses the highs faster than the lows.
			let q = rt.turn / std::f32::consts::FRAC_PI_2;
			let diff = [10f32.powf(-1.5 * q / 10.0), 10f32.powf(-8.0 * q / 10.0)];
			let f = falloff(rt.len, o.reach) / falloff(d, o.reach);
			let air = if o.air { air_default(rt.len) } else { [1.0; BANDS] };
			let er = [f * f * diff[LF] * air[LF], f * f * diff[HF] * air[HF]];
			let wr = er[LF] / (er[LF] + e[LF]).max(1e-9);
			for b in 0..BANDS {
				total[b] = e[b] + er[b];
			}
			// The last corner before the listener is where it seems to come from.
			let corner = rt.pts[rt.pts.len() - 2];
			let cd = (corner - ear).normalize_or_zero();
			if cd != Vec3::ZERO {
				dir = (dir0 * (1.0 - wr) + cd * wr).normalize_or(dir0);
			}
			path_len = d + (rt.len - d) * wr;
			delay = ((rt.len - d) / SPEED_OF_SOUND * wr).clamp(0.0, 0.15);
			routed = wr;
		}
	}
	let a = [total[LF].min(1.0).sqrt(), total[HF].min(1.0).sqrt()];
	let ratio = (a[HF] / a[LF].max(1e-4)).min(1.0);
	SourceFx {
		gain: a[LF],
		gain_hf: a[HF],
		cutoff_hz: cutoff_for_ratio(ratio),
		dir,
		path_len,
		extra_delay: delay,
		occlusion: (1.0 - e[LF]).clamp(0.0, 1.0),
		routed
	}
}

/// How many metres to add to a noise's distance because of what is in the way (for
/// the guard's ears): 0 with nothing between, about 0.45 m per decibel lost.
pub fn hearing_penalty(
	w: &AcousticWorld,
	src: Vec3,
	ear: Vec3,
	radius: f32
) -> f32 {
	let fx = evaluate_source(
		w,
		src,
		ear,
		&SourceOpts {
			reach: (radius * 0.5).max(2.0),
			rays:  3,
			route: true,
			air:   false
		}
	);
	if fx.gain >= 0.99 {
		return 0.0;
	}
	let db = -20.0 * fx.gain.max(1e-3).log10();
	(db * 0.45).min(radius * 0.5)
}

// ---------------------------------------------------------------------------
// Persistent bounce paths and the echogram
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct PathCfg {
	pub rays:       usize,
	pub bounces:    usize,
	pub max_range:  f32,
	pub min_energy: f32,
	pub seed:       u64
}

impl Default for PathCfg {
	fn default() -> Self {
		PathCfg {
			rays:       48,
			bounces:    14,
			max_range:  60.0,
			min_energy: 0.002,
			seed:       0x5a17_a9e5
		}
	}
}

#[derive(Clone, Copy)]
struct Bounce {
	pos:    Vec3,
	normal: Vec3,
	dir:    Vec3,
	mat:    Material,
	index:  u32,
	/// Path length from the origin to this bounce.
	len:    f32,
	/// Energy left after it, per band.
	e:      [f32; BANDS]
}

#[derive(Clone)]
struct Path {
	origin:  Vec3,
	b:       Vec<Bounce>,
	/// Energy at the point this ray left the world.
	escaped: Option<[f32; BANDS]>,
	/// Share of its bounces that can see the origin.
	vis:     f32,
	lf:      Vec<f32>,
	hf:      Vec<f32>
}

fn splitmix(mut x: u64) -> u64 {
	x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
	let mut z = x;
	z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
	z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
	z ^ (z >> 31)
}

/// A reproducible point on the unit sphere from a seed.
pub fn hash_dir(seed: u64) -> Vec3 {
	let a = splitmix(seed);
	let b = splitmix(a);
	let z = (a >> 11) as f32 / (1u64 << 53) as f32 * 2.0 - 1.0;
	let t = (b >> 11) as f32 / (1u64 << 53) as f32 * std::f32::consts::TAU;
	let r = (1.0 - z * z).max(0.0).sqrt();
	Vec3::new(r * t.cos(), z, r * t.sin())
}

/// `n` evenly spread directions.
pub fn fibonacci(n: usize) -> Vec<Vec3> {
	let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
	(0..n)
		.map(|i| {
			let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
			let r = (1.0 - y * y).max(0.0).sqrt();
			let t = golden * i as f32;
			Vec3::new(r * t.cos(), y, r * t.sin())
		})
		.collect()
}

/// One listener's (or one cluster of sources') bounce paths, kept between frames.
pub struct RayPaths {
	pub cfg:         PathCfg,
	origin:          Vec3,
	dirs:            Vec<Vec3>,
	scatter:         Vec<Vec3>,
	paths:           Vec<Path>,
	generation:      u64,
	cursor:          usize,
	/// Rays re-cast in full on the last update (a test hook).
	pub last_recast: usize,
	/// Rays traced from scratch on the last update.
	pub last_fresh:  usize
}

impl RayPaths {
	pub fn new(
		cfg: PathCfg,
		origin: Vec3
	) -> Self {
		let dirs = fibonacci(cfg.rays);
		let scatter = (0..cfg.rays * cfg.bounces)
			.map(|i| hash_dir(cfg.seed ^ (i as u64).wrapping_mul(0x2545_f491_4f6c_dd1d)))
			.collect();
		let paths = (0..cfg.rays)
			.map(|_| Path {
				origin,
				b: Vec::new(),
				escaped: None,
				vis: 0.0,
				lf: vec![0.0; BINS],
				hf: vec![0.0; BINS]
			})
			.collect();
		RayPaths {
			cfg,
			origin,
			dirs,
			scatter,
			paths,
			generation: u64::MAX,
			cursor: 0,
			last_recast: 0,
			last_fresh: 0
		}
	}

	pub fn origin(&self) -> Vec3 {
		self.origin
	}

	/// Bring every path up to date for `origin` and rebuild the echogram rows.
	/// `window` rays get a full re-cast (the rest the cheap check), and the window
	/// rotates, so every ray is fully checked every `rays / window` updates.
	pub fn update(
		&mut self,
		w: &AcousticWorld,
		origin: Vec3,
		window: usize
	) {
		let n = self.paths.len();
		if w.generation != self.generation {
			for p in &mut self.paths {
				p.b.clear();
				p.escaped = None;
				p.origin = origin;
			}
			self.generation = w.generation;
		}
		self.origin = origin;
		let window = window.min(n);
		self.last_recast = 0;
		self.last_fresh = 0;
		for i in 0..n {
			let in_window = (i + n - self.cursor) % n < window;
			self.revalidate(w, i, in_window);
			if self.extend(w, i) {
				self.last_fresh += 1;
			}
			self.write_row(w, i);
		}
		self.cursor = (self.cursor + window) % n.max(1);
	}

	fn revalidate(
		&mut self,
		w: &AcousticWorld,
		i: usize,
		full: bool
	) {
		let origin = self.origin;
		let dir0 = self.dirs[i];
		let max = self.cfg.max_range;
		let p = &mut self.paths[i];
		let moved = p.origin.distance(origin) > 0.02;
		if (moved || full) && !p.b.is_empty() {
			let first = p.b[0].pos + p.b[0].normal * 0.02;
			let mut ok = w.clear(origin, first, 0.0);
			if ok && full {
				self.last_recast += 1;
				ok = w
					.cast(origin, dir0, max)
					.is_some_and(|h| h.index == p.b[0].index && (origin + dir0 * h.t).distance(p.b[0].pos) < 0.5);
			}
			if !ok {
				p.b.clear();
				p.escaped = None;
			}
		}
		if moved {
			// Lengths follow the origin; the surfaces are kept.
			let mut prev = origin;
			let mut len = 0.0;
			for b in &mut p.b {
				len += prev.distance(b.pos);
				b.len = len;
				prev = b.pos;
			}
			p.origin = origin;
		}
	}

	/// Add the bounces a path is missing. True if it traced anything.
	fn extend(
		&mut self,
		w: &AcousticWorld,
		i: usize
	) -> bool {
		let cfg = self.cfg;
		let origin = self.origin;
		let mut grew = false;
		let p = &mut self.paths[i];
		while p.b.len() < cfg.bounces && p.escaped.is_none() {
			let n = p.b.len();
			let (from, dir, e, len0) = match p.b.last() {
				None => (origin, self.dirs[i], [1.0; BANDS], 0.0),
				Some(b) => (b.pos + b.normal * 0.02, b.dir, b.e, b.len)
			};
			if e[LF].max(e[HF]) < cfg.min_energy {
				break;
			}
			match w.cast(from, dir, cfg.max_range) {
				None => p.escaped = Some(e),
				Some(h) => {
					let pr = h.mat.props();
					let pos = from + dir * h.t;
					let mirror = dir - 2.0 * dir.dot(h.normal) * h.normal;
					let mut rnd = self.scatter[i * cfg.bounces + n];
					if rnd.dot(h.normal) < 0.0 {
						rnd = -rnd;
					}
					let out = (mirror * (1.0 - pr.scatter) + rnd * pr.scatter).normalize_or(mirror);
					p.b.push(Bounce {
						pos,
						normal: h.normal,
						dir: out,
						mat: h.mat,
						index: h.index,
						len: len0 + h.t,
						e: [e[LF] * (1.0 - pr.absorb[LF]), e[HF] * (1.0 - pr.absorb[HF])]
					});
				}
			}
			grew = true;
		}
		grew
	}

	/// The echogram row of ray `i`: each bounce that can see the origin adds its
	/// energy at (path length so far + the way back) / speed of sound.
	fn write_row(
		&mut self,
		w: &AcousticWorld,
		i: usize
	) {
		let origin = self.origin;
		let p = &mut self.paths[i];
		p.lf.iter_mut().for_each(|v| *v = 0.0);
		p.hf.iter_mut().for_each(|v| *v = 0.0);
		let mut seen = 0;
		for b in &p.b {
			let back = b.pos + b.normal * 0.02;
			if !w.clear(origin, back, 0.3) {
				continue;
			}
			seen += 1;
			let total = b.len + origin.distance(back);
			let bin = (total / SPEED_OF_SOUND * 1000.0 / BIN_MS) as usize;
			if bin >= BINS {
				continue;
			}
			let air = air_default(total);
			p.lf[bin] += b.e[LF] * air[LF];
			p.hf[bin] += b.e[HF] * air[HF];
		}
		p.vis = if p.b.is_empty() {
			0.0
		} else {
			seen as f32 / p.b.len() as f32
		};
	}

	/// Sum the rows into one echogram.
	pub fn echogram(&self) -> Echogram {
		let mut g = Echogram::new();
		g.rays = self.paths.len() as u32;
		g.depth = self.cfg.bounces as u32;
		let (mut rough, mut hits, mut seg, mut segs) = (0.0, 0.0, 0.0, 0.0);
		for p in &self.paths {
			for (a, v) in g.lf.iter_mut().zip(&p.lf) {
				*a += v;
			}
			for (a, v) in g.hf.iter_mut().zip(&p.hf) {
				*a += v;
			}
			if let Some(e) = p.escaped {
				g.outside += (e[LF] + e[HF]) * 0.5;
			}
			let mut prev = 0.0;
			for b in &p.b {
				rough += b.mat.props().scatter;
				hits += 1.0;
				seg += b.len - prev;
				segs += 1.0;
				prev = b.len;
			}
		}
		if hits > 0.0 {
			g.roughness = rough / hits;
		}
		if segs > 0.0 {
			g.mean_free_path = (seg / segs).max(0.3);
			g.gap_s = g.mean_free_path / SPEED_OF_SOUND;
		}
		// Rays that stopped only because they ran out of bounces carry on as a virtual
		// tail, decaying at the room's mean rate (over all rays, so a ray that happened
		// to bounce between two hard walls doesn't set the whole room's decay) and
		// spaced by its mean free path: a long ring isn't cut off by the bounce limit.
		let mut ln = [0.0f32; BANDS];
		let mut n_ln = 0.0;
		for p in &self.paths {
			if let Some(l) = p.b.last() {
				let n = p.b.len() as f32;
				for b in 0..BANDS {
					ln[b] += l.e[b].max(1e-6).ln() / n;
				}
				n_ln += 1.0;
			}
		}
		if n_ln > 0.0 {
			let keep = [(ln[LF] / n_ln).exp().min(0.999), (ln[HF] / n_ln).exp().min(0.999)];
			for p in &self.paths {
				let Some(l) = p.b.last() else { continue };
				if p.b.len() < self.cfg.bounces || p.escaped.is_some() || l.e[LF].max(l.e[HF]) < self.cfg.min_energy {
					continue;
				}
				let (mut e, mut t) = (l.e, l.len);
				for _ in 0..4000 {
					t += g.mean_free_path;
					e = [e[LF] * keep[LF], e[HF] * keep[HF]];
					let bin = (t / SPEED_OF_SOUND * 1000.0 / BIN_MS) as usize;
					if bin >= BINS || e[LF].max(e[HF]) < 1e-5 {
						break;
					}
					g.lf[bin] += e[LF] * p.vis;
					g.hf[bin] += e[HF] * p.vis;
				}
			}
		}
		g
	}

	/// Total bounces cached (a test hook).
	pub fn bounce_count(&self) -> usize {
		self.paths.iter().map(|p| p.b.len()).sum()
	}
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) mod scenes {
	use super::*;

	pub fn b(
		min: [f32; 3],
		max: [f32; 3],
		mat: Material
	) -> Box3 {
		Box3::new(Vec3::from(min), Vec3::from(max), mat)
	}

	/// A closed room `w x h x d` with its floor at y = 0 (walls 0.3 thick), centred on `at`.
	pub fn room(
		at: Vec3,
		w: f32,
		h: f32,
		d: f32,
		wall: Material,
		floor: Material,
		ceil: Material
	) -> Vec<Box3> {
		let (x0, x1, z0, z1) = (at.x - w / 2.0, at.x + w / 2.0, at.z - d / 2.0, at.z + d / 2.0);
		let t = 0.3;
		vec![
			b([x0 - t, -t, z0 - t], [x1 + t, 0.0, z1 + t], floor),
			b([x0 - t, h, z0 - t], [x1 + t, h + t, z1 + t], ceil),
			b([x0 - t, 0.0, z0 - t], [x0, h, z1 + t], wall),
			b([x1, 0.0, z0 - t], [x1 + t, h, z1 + t], wall),
			b([x0, 0.0, z0 - t], [x1, h, z0], wall),
			b([x0, 0.0, z1], [x1, h, z1 + t], wall),
		]
	}

	pub fn world(boxes: Vec<Box3>) -> AcousticWorld {
		AcousticWorld::new(boxes, 1)
	}

	/// Two 8 m rooms side by side, a 1.2 m doorway between them at z = 0..1.2 on x = 8.
	pub fn two_rooms() -> AcousticWorld {
		let mut v = room(
			Vec3::new(0.0, 0.0, 0.0),
			16.0,
			3.0,
			16.0,
			Material::Concrete,
			Material::Concrete,
			Material::Concrete
		);
		// Dividing wall at x = 0 with a doorway at z in [-0.6, 0.6].
		v.push(b([-0.15, 0.0, -8.0], [0.15, 3.0, -0.6], Material::Concrete));
		v.push(b([-0.15, 0.0, 0.6], [0.15, 3.0, 8.0], Material::Concrete));
		v.push(b([-0.15, 2.1, -0.6], [0.15, 3.0, 0.6], Material::Concrete));
		world(v)
	}
}

#[cfg(test)]
mod tests {
	use super::{scenes::*, *};
	use crate::audio::acoustics::reverb::derive;

	const EAR: f32 = 1.6;

	#[test]
	fn clear_sound_is_untouched() {
		let w = two_rooms();
		let ear = Vec3::new(-6.0, EAR, -5.0);
		let src = Vec3::new(-2.0, EAR, -2.0);
		let fx = evaluate_source(&w, src, ear, &SourceOpts::traced(10.0));
		assert!(fx.gain > 0.999, "{}", fx.gain);
		assert!(fx.cutoff_hz > 8000.0);
		assert!((fx.dir - (src - ear).normalize()).length() < 1e-3);
		assert_eq!(fx.routed, 0.0);
	}

	#[test]
	fn a_wall_quietens_and_muffles() {
		let w = two_rooms();
		let ear = Vec3::new(-6.0, EAR, -7.0);
		let behind = Vec3::new(6.0, EAR, -7.0);
		let clear = Vec3::new(-3.0, EAR, -7.0);
		let fx = evaluate_source(&w, behind, ear, &SourceOpts::traced(6.0));
		let fc = evaluate_source(&w, clear, ear, &SourceOpts::traced(6.0));
		assert!(fx.gain < fc.gain * 0.5, "{} vs {}", fx.gain, fc.gain);
		assert!(
			fx.cutoff_hz < fc.cutoff_hz * 0.7 && fx.cutoff_hz < 3000.0,
			"{}",
			fx.cutoff_hz
		);
		assert!(fx.occlusion > 0.3);
		// Hearing: more metres to cross for the guard.
		assert!(hearing_penalty(&w, behind, ear, 20.0) > 1.0);
		assert_eq!(hearing_penalty(&w, clear, ear, 20.0), 0.0);
	}

	#[test]
	fn a_doorway_sets_the_direction() {
		let w = two_rooms();
		// Listener in the west room off to the south, source in the east room off to the south
		// too: the straight line is walled, the way round is through the doorway at (0, 0).
		let ear = Vec3::new(-6.0, EAR, -4.0);
		let src = Vec3::new(6.0, EAR, -4.0);
		let fx = evaluate_source(&w, src, ear, &SourceOpts::traced(10.0));
		let to_door = (Vec3::new(0.0, EAR, 0.0) - ear).normalize();
		let to_src = (src - ear).normalize();
		let ang = |a: Vec3, b: Vec3| a.dot(b).clamp(-1.0, 1.0).acos().to_degrees();
		assert!(fx.routed > 0.0, "route share {}", fx.routed);
		assert!(ang(fx.dir, to_door) < 30.0, "dir {:?} vs door {:?}", fx.dir, to_door);
		assert!(ang(fx.dir, to_src) > ang(fx.dir, to_door));
		assert!(fx.extra_delay > 0.0 && fx.path_len > ear.distance(src));
		// Through the door in a straight line it is clear.
		let straight = evaluate_source(
			&w,
			Vec3::new(6.0, EAR, 0.0),
			Vec3::new(-6.0, EAR, 0.0),
			&SourceOpts::traced(10.0)
		);
		assert!(straight.gain > 0.99 && straight.routed == 0.0);
	}

	#[test]
	fn ring_time_hall_beats_closet() {
		let hall = world(room(
			Vec3::ZERO,
			30.0,
			8.0,
			18.0,
			Material::PolishedConcrete,
			Material::PolishedConcrete,
			Material::PolishedConcrete
		));
		let closet = world(room(
			Vec3::ZERO,
			2.0,
			2.4,
			2.4,
			Material::Drywall,
			Material::Cloth,
			Material::Cloth
		));
		let run = |w: &AcousticWorld, at: Vec3| {
			let mut p = RayPaths::new(PathCfg::default(), at);
			p.update(w, at, 48);
			derive(&p.echogram())
		};
		let h = run(&hall, Vec3::new(0.0, 1.6, 0.0));
		let c = run(&closet, Vec3::new(0.0, 1.2, 0.0));
		assert!(h.decay() > c.decay() * 3.0, "hall {} closet {}", h.decay(), c.decay());
		assert!(h.wet > c.wet);
		assert!(h.sane() && c.sane());
		assert!(h.room_size > c.room_size);
	}

	#[test]
	fn outdoors_is_dry() {
		let ground = world(vec![b([-200.0, -1.0, -200.0], [200.0, 0.0, 200.0], Material::Dirt)]);
		let at = Vec3::new(0.0, 1.6, 0.0);
		let mut p = RayPaths::new(PathCfg::default(), at);
		p.update(&ground, at, 48);
		let r = derive(&p.echogram());
		assert!(r.outside > 0.3, "{}", r.outside);
		assert!(r.decay() < 1.0);
	}

	#[test]
	fn deterministic() {
		let w = two_rooms();
		let at = Vec3::new(-4.0, 1.6, -3.0);
		let run = || {
			let mut p = RayPaths::new(PathCfg::default(), at);
			p.update(&w, at, 12);
			let g = p.echogram();
			(g.lf.clone(), g.hf.clone(), derive(&g))
		};
		let (a, b2, pa) = run();
		let (c, d, pb) = run();
		assert_eq!(a, c);
		assert_eq!(b2, d);
		assert_eq!(pa, pb);
		let fx1 = evaluate_source(&w, Vec3::new(5.0, 1.6, 5.0), at, &SourceOpts::traced(8.0));
		let fx2 = evaluate_source(&w, Vec3::new(5.0, 1.6, 5.0), at, &SourceOpts::traced(8.0));
		assert_eq!(fx1.gain, fx2.gain);
		assert_eq!(fx1.dir, fx2.dir);
	}

	#[test]
	fn paths_persist_and_are_extended_not_retraced() {
		let w = two_rooms();
		let mut p = RayPaths::new(PathCfg::default(), Vec3::new(-4.0, 1.6, -3.0));
		p.update(&w, Vec3::new(-4.0, 1.6, -3.0), 12);
		assert!(p.last_fresh > 40, "first update traces everything: {}", p.last_fresh);
		let n0 = p.bounce_count();
		assert!(n0 > 48 * 5);
		// Same place again: nothing new to trace, and only the window re-cast.
		p.update(&w, Vec3::new(-4.0, 1.6, -3.0), 12);
		assert_eq!(p.last_fresh, 0);
		assert_eq!(p.last_recast, 12);
		assert_eq!(p.bounce_count(), n0);
		// A small step keeps nearly every path.
		p.update(&w, Vec3::new(-3.9, 1.6, -3.0), 12);
		assert!(p.bounce_count() * 10 > n0 * 8, "{} of {}", p.bounce_count(), n0);
		assert!(p.last_fresh < 24, "fresh {}", p.last_fresh);
		// The scene changing invalidates everything.
		let w2 = AcousticWorld::new(w.boxes().to_vec(), 2);
		p.update(&w2, Vec3::new(-3.9, 1.6, -3.0), 12);
		assert!(p.last_fresh > 40);
	}

	#[test]
	fn bounds_and_no_nan() {
		let w = two_rooms();
		for (i, src) in [
			Vec3::ZERO,
			Vec3::new(1000.0, 1.0, 1000.0),
			Vec3::new(-6.0, 1.6, -4.0),
			Vec3::new(0.0, -50.0, 0.0)
		]
		.into_iter()
		.enumerate()
		{
			for ear in [Vec3::ZERO, Vec3::new(-6.0, 1.6, -4.0), src, Vec3::new(7.0, 20.0, 7.0)] {
				for o in [SourceOpts::traced(10.0), SourceOpts::simple(10.0)] {
					let fx = evaluate_source(&w, src, ear, &o);
					assert!((0.0..=1.0).contains(&fx.gain), "{i}: gain {}", fx.gain);
					assert!((0.0..=1.0).contains(&fx.gain_hf));
					assert!(fx.cutoff_hz.is_finite() && fx.cutoff_hz >= 100.0 && fx.cutoff_hz <= 20_000.0);
					assert!(fx.dir.is_finite() && (fx.dir.length() - 1.0).abs() < 1e-3);
					assert!(fx.path_len.is_finite() && fx.extra_delay.is_finite());
				}
			}
		}
		let empty = world(vec![]);
		let mut p = RayPaths::new(PathCfg::default(), Vec3::ZERO);
		p.update(&empty, Vec3::ZERO, 8);
		assert!(derive(&p.echogram()).sane());
	}

	#[test]
	fn thousand_boxes_sixty_four_rays_within_a_generous_budget() {
		// A grid of rooms: ~1000 boxes.
		let mut boxes = Vec::new();
		for ix in 0..12 {
			for iz in 0..12 {
				boxes.extend(
					room(
						Vec3::new(ix as f32 * 12.0, 0.0, iz as f32 * 12.0),
						10.0,
						3.0,
						10.0,
						Material::Concrete,
						Material::Concrete,
						Material::Concrete
					)[..6]
						.to_vec()
				);
			}
		}
		assert!(boxes.len() >= 800);
		let w = world(boxes);
		let cfg = PathCfg {
			rays: 64,
			..Default::default()
		};
		let at = Vec3::new(6.0, 1.6, 6.0);
		let start = std::time::Instant::now();
		let mut p = RayPaths::new(cfg, at);
		p.update(&w, at, 16);
		let first = start.elapsed();
		let start = std::time::Instant::now();
		for k in 0..10 {
			p.update(&w, at + Vec3::X * 0.05 * k as f32, 16);
		}
		let steady = start.elapsed() / 10;
		for _ in 0..50 {
			let _ = evaluate_source(&w, Vec3::new(30.0, 1.6, 30.0), at, &SourceOpts::traced(10.0));
		}
		// Generous: a debug test build is slow; it must still be milliseconds, not seconds.
		assert!(first.as_millis() < 2000, "first update took {first:?}");
		assert!(steady.as_millis() < 1000, "steady update took {steady:?}");
		assert!(derive(&p.echogram()).sane());
	}

	#[test]
	fn the_grid_finds_the_same_hits_as_brute_force() {
		let w = two_rooms();
		let o = Vec3::new(-3.0, 1.6, 2.0);
		for i in 0..200 {
			let d = hash_dir(i);
			let fast = w.cast(o, d, 60.0).map(|h| h.t);
			let slow = w
				.boxes()
				.iter()
				.filter(|b| !b.inside(o))
				.filter_map(|b| slab(b, o, d))
				.filter(|(tn, tf, _)| *tf >= 0.0 && *tn > 1e-4 && *tn <= 60.0)
				.map(|(tn, _, _)| tn)
				.fold(None, |a: Option<f32>, t| Some(a.map_or(t, |x| x.min(t))));
			assert_eq!(fast.is_some(), slow.is_some());
			if let (Some(a), Some(b)) = (fast, slow) {
				assert!((a - b).abs() < 1e-3);
			}
		}
	}
}
