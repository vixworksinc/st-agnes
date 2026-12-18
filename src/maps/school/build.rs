//! The school's shell: floors, walls, windows, stairs, the gym and the front.

use super::{plan::*, *};

/// Everything the school is made of.
#[derive(Clone)]
pub struct Kit {
	pub brick:   Mat,
	pub white:   Mat,
	pub band:    Mat,
	pub floor:   Mat,
	pub lino:    Mat,
	pub wood:    Mat,
	pub tiles:   Mat,
	pub ceiling: Mat,
	pub raw:     Mat,
	pub trim:    Handle<StandardMaterial>,
	pub dark:    Handle<StandardMaterial>,
	pub steel:   Handle<StandardMaterial>,
	pub glass:   Handle<StandardMaterial>,
	pub line:    Handle<StandardMaterial>,
	pub red:     Handle<StandardMaterial>,
	pub yellow:  Handle<StandardMaterial>,
	pub board:   Handle<StandardMaterial>,
	pub chrome:  Handle<StandardMaterial>,
	pub lockers: [Handle<StandardMaterial>; 3]
}

impl Kit {
	/// Plain pale table tops.
	pub fn white_top(&self) -> Mat {
		Mat {
			handle: self.line.clone(),
			tile:   1.0
		}
	}
}

/// A hole in a wall or a floor: across one way, then the other.
pub type Hole = (f32, f32, f32, f32);

/// What's left of a rectangle with holes in it, as rectangles.
pub fn cut(
	a: (f32, f32),
	b: (f32, f32),
	holes: &[Hole],
	also: &[f32]
) -> Vec<Hole> {
	let cuts = |r: (f32, f32), more: Vec<f32>| {
		let mut v = vec![r.0, r.1];
		v.extend(more.into_iter().filter(|x| *x > r.0 && *x < r.1));
		v.sort_by(f32::total_cmp);
		v.dedup_by(|x, y| (*x - *y).abs() < 1e-4);
		v
	};
	let us = cuts(a, holes.iter().flat_map(|h| [h.0, h.1]).collect());
	let vs = cuts(b, holes.iter().flat_map(|h| [h.2, h.3]).chain(also.iter().copied()).collect());
	let mut out: Vec<Hole> = Vec::new();
	for v in vs.windows(2) {
		let mut run: Option<(f32, f32)> = None;
		for u in us.windows(2) {
			let (x, y) = ((u[0] + u[1]) * 0.5, (v[0] + v[1]) * 0.5);
			if holes.iter().any(|h| x > h.0 && x < h.1 && y > h.2 && y < h.3) {
				out.extend(run.take().map(|r| (r.0, r.1, v[0], v[1])));
			} else {
				run = Some((run.map_or(u[0], |r| r.0), u[1]));
			}
		}
		out.extend(run.map(|r| (r.0, r.1, v[0], v[1])));
	}
	out
}

/// A box whose texture's `up` is up: the world's boxes have it upside down, which shows in
/// deep relief (bumps lit from below, joints sliding the wrong way).
fn faced(
	b: &mut Builder,
	min: Vec3,
	max: Vec3,
	mat: &Mat,
	solid: bool
) {
	use bevy::render::mesh::VertexAttributeValues;
	let (min, max) = (min.min(max), min.max(max));
	let mid = (min + max) * 0.5;
	let mut mesh = crate::world::box_mesh(max - min, mid, 1.0 / mat.tile);
	if let Some(VertexAttributeValues::Float32x4(t)) = mesh.attribute_mut(Mesh::ATTRIBUTE_TANGENT) {
		t.iter_mut().for_each(|t| t[3] = -t[3]);
	}
	if solid {
		b.colliders.push(Aabb { min, max });
	}
	b.deco(mesh, &mat.handle, Transform::from_translation(mid));
}

/// A wall along x (or z), `w` its two faces. Below `band` above its floor it's the school's
/// colour.
#[allow(clippy::too_many_arguments)]
fn wall(
	b: &mut Builder,
	along_x: bool,
	u: (f32, f32),
	w: (f32, f32),
	y: (f32, f32),
	holes: &[Hole],
	mat: &Mat,
	band: Option<&Mat>
) {
	const BAND: f32 = 1.25;
	let also = if band.is_some() { vec![y.0 + BAND] } else { vec![] };
	for (u0, u1, y0, y1) in cut(u, y, holes, &also) {
		let m = match band {
			Some(m) if y1 <= y.0 + BAND + 1e-3 => m,
			_ => mat
		};
		let (min, max) = if along_x {
			(Vec3::new(u0, y0, w.0), Vec3::new(u1, y1, w.1))
		} else {
			(Vec3::new(w.0, y0, u0), Vec3::new(w.1, y1, u1))
		};
		faced(b, min, max, m, true);
	}
}

fn slab(
	b: &mut Builder,
	x: (f32, f32),
	z: (f32, f32),
	top: f32,
	holes: &[Hole],
	mat: &Mat
) {
	for (x0, x1, z0, z1) in cut(x, z, holes, &[]) {
		b.wall(Vec3::new(x0, top - 0.3, z0), Vec3::new(x1, top, z1), mat);
	}
}

/// A thin sheet of something on the floor or the ceiling, with no thickness to trip on.
fn sheet(
	b: &mut Builder,
	min: Vec3,
	max: Vec3,
	mat: &Mat
) {
	faced(b, min, max, mat, false);
}

pub fn deco(
	b: &mut Builder,
	min: Vec3,
	max: Vec3,
	m: &Handle<StandardMaterial>
) {
	b.deco(
		Cuboid::from_size(max - min).into(),
		m,
		Transform::from_translation((min + max) * 0.5)
	);
}

/// A room's windows: across x, and up.
pub(super) fn windows(
	x0: f32,
	x1: f32,
	y: f32
) -> Vec<Hole> {
	let n = ((x1 - x0 - 0.8) / 2.7).floor().max(1.0);
	let step = (x1 - x0) / n;
	(0..n as usize)
		.map(|i| {
			let c = x0 + step * (i as f32 + 0.5);
			(c - 0.9, c + 0.9, y + 1.05, y + 2.95)
		})
		.collect()
}

pub fn shell(
	b: &mut Builder,
	k: &Kit
) {
	let rooms = rooms();
	let top = FLOORS as f32 * LEVEL;
	let wells: Vec<Hole> = STAIRS.iter().map(|s| (*s, s + STAIR_W, -Z, HOLE)).collect();

	// ---- floors and the roof
	for f in 0..FLOORS {
		let y = f as f32 * LEVEL;
		let mut holes = if f > 0 { wells.clone() } else { vec![] };
		if f == 1 {
			holes.push((X0, GYM, -Z, Z));
		}
		slab(b, (X0, X1), (-Z, Z), y, &holes, &k.floor);
	}
	slab(b, (X0 - 0.3, X1 + 0.3), (-Z - 0.3, Z + 0.3), top, &[], &k.raw);
	for (x, z) in [
		((X0 - 0.3, X1 + 0.3), (-Z - 0.3, -Z - 0.05)),
		((X0 - 0.3, X1 + 0.3), (Z + 0.05, Z + 0.3)),
		((X0 - 0.3, X0 - 0.05), (-Z, Z)),
		((X1 + 0.05, X1 + 0.3), (-Z, Z))
	] {
		b.wall(Vec3::new(x.0, top, z.0), Vec3::new(x.1, top + 0.8, z.1), &k.brick);
	}

	// ---- the outer walls: paint inside, brick outside, the same windows through both
	for side in [-1.0f32, 1.0] {
		let mut holes: Vec<Hole> = rooms
			.iter()
			.filter(|r| r.side == side)
			.flat_map(|r| windows(r.x0, r.x1, r.y()))
			.collect();
		// High ones in the gym.
		holes.extend((0..5).map(|i| {
			let c = -49.5 + i as f32 * 4.25;
			(c - 1.2, c + 1.2, 5.8, 8.4)
		}));
		if side < 0.0 {
			// Over the stairs, between the floors.
			for s in STAIRS {
				for f in 0..FLOORS - 1 {
					let y = (f as f32 + 0.5) * LEVEL;
					holes.push((s + 1.6, s + 4.4, y + 1.1, y + 2.9));
				}
			}
		}
		for h in &holes {
			window(b, k, *h, side);
		}
		if side < 0.0 {
			holes.push((FRONT.0, FRONT.1, 0.0, 2.6));
		} else {
			holes.push(super::ways::gap());
		}
		let z = |from: f32, to: f32| if side > 0.0 { (Z + from, Z + to) } else { (-Z - to, -Z - from) };
		for f in 0..FLOORS {
			let y = (f as f32 * LEVEL, (f + 1) as f32 * LEVEL - 0.3);
			wall(b, true, (X0, X1), z(0.0, 0.1), y, &holes, &k.white, None);
		}
		wall(b, true, (X0 - 0.3, X1 + 0.3), z(0.1, 0.3), (-0.3, top - 0.3), &holes, &k.brick, None);
	}
	let fire: [Hole; 1] = [(FIRE.0, FIRE.1, 0.0, 2.4)];
	for f in 0..FLOORS {
		let y = (f as f32 * LEVEL, (f + 1) as f32 * LEVEL - 0.3);
		wall(b, false, (-Z, Z), (X0 - 0.1, X0), y, &fire, &k.white, None);
		wall(b, false, (-Z, Z), (X1, X1 + 0.1), y, &[], &k.white, None);
	}
	wall(b, false, (-Z - 0.1, Z + 0.1), (X0 - 0.3, X0 - 0.1), (-0.3, top - 0.3), &fire, &k.brick, None);
	wall(b, false, (-Z - 0.1, Z + 0.1), (X1 + 0.1, X1 + 0.3), (-0.3, top - 0.3), &[], &k.brick, None);

	// ---- inside walls, floor by floor
	for f in 0..FLOORS {
		let y = f as f32 * LEVEL;
		let up = (y, y + LEVEL - 0.3);
		let from = corridor_from(f);
		for side in [-1.0f32, 1.0] {
			let mut holes: Vec<Hole> = rooms
				.iter()
				.filter(|r| r.floor == f && r.side == side)
				.map(|r| (r.door() - 0.6, r.door() + 0.6, y, y + 2.2))
				.collect();
			if side < 0.0 {
				holes.extend(STAIRS.iter().map(|s| (s + 0.2, s + STAIR_W - 0.2, y, y + 3.0)));
				if f == 0 {
					holes.push((-2.2, 5.2, y, y + 3.0));
				}
			}
			let w = if side > 0.0 { (CORR, CORR + T) } else { (-CORR - T, -CORR) };
			wall(b, true, (from, X1), w, up, &holes, &k.white, None);
			// The walls between one room and the next.
			let mut xs: Vec<f32> = rooms
				.iter()
				.filter(|r| r.floor == f && r.side == side)
				.flat_map(|r| [r.x0, r.x1])
				.collect();
			if side < 0.0 {
				xs.extend(STAIRS.iter().flat_map(|s| [*s, s + STAIR_W]));
			}
			xs.retain(|x| *x > from + 0.5 && *x < X1 - 0.5);
			xs.sort_by(f32::total_cmp);
			xs.dedup_by(|a, b| (*a - *b).abs() < 0.3);
			for x in xs {
				let z = if side > 0.0 { (CORR + T, Z) } else { (-Z, -CORR - T) };
				wall(b, false, z, (x - T * 0.5, x + T * 0.5), up, &[], &k.white, None);
			}
		}
		// The ceiling, hung below the floor above: not over the stairs.
		let mut holes = vec![];
		if f < FLOORS - 1 {
			holes = wells.clone();
		}
		for (x0, x1, z0, z1) in cut((from, X1), (-Z, Z), &holes, &[]) {
			sheet(
				b,
				Vec3::new(x0, y + 3.3, z0),
				Vec3::new(x1, y + 3.33, z1),
				&k.ceiling
			);
		}
	}
	// The gym's end wall: double doors below, a window from the corridor above.
	wall(
		b,
		false,
		(-Z, Z),
		(GYM - T, GYM),
		(0.0, 2.0 * LEVEL - 0.3),
		&[(-1.0, 1.0, 0.0, 2.3), (-1.5, 1.5, LEVEL + 1.0, LEVEL + 2.6)],
		&k.white,
		None
	);
	b.solid(
		Vec3::new(GYM - 0.1, LEVEL + 1.0, -1.5),
		Vec3::new(GYM - 0.07, LEVEL + 2.6, 1.5),
		&k.glass
	);

	// ---- what's underfoot in each room, its door and its number
	for r in &rooms {
		let m = match r.kind {
			Kind::Library | Kind::Office | Kind::Music => &k.wood,
			Kind::Kitchen | Kind::Changing => &k.tiles,
			// (The corridor's terrazzo carries on in.)
			_ => {
				door(b, k, r);
				continue;
			}
		};
		let (z0, z1) = if r.side > 0.0 { (CORR + T, Z) } else { (-Z, -CORR - T) };
		sheet(
			b,
			Vec3::new(r.x0 + T * 0.5, r.y() - 0.01, z0),
			Vec3::new(r.x1 - T * 0.5, r.y() + 0.012, z1),
			m
		);
		door(b, k, r);
	}
	for s in STAIRS {
		stairs(b, k, s);
	}
	gym(b, k);
	front(b, k);
}

/// The glass, the frame and its bars, in both skins of the wall.
fn window(
	b: &mut Builder,
	k: &Kit,
	h: Hole,
	side: f32
) {
	let z = side * (Z + 0.14);
	b.solid(
		Vec3::new(h.0, h.2, z - 0.01),
		Vec3::new(h.1, h.3, z + 0.01),
		&k.glass
	);
	let mid = (h.0 + h.1) * 0.5;
	let bar = h.2 + (h.3 - h.2) * 0.62;
	for (x0, x1, y0, y1) in [
		(h.0, h.1, h.2, h.2 + 0.06),
		(h.0, h.1, h.3 - 0.06, h.3),
		(h.0, h.0 + 0.06, h.2, h.3),
		(h.1 - 0.06, h.1, h.2, h.3),
		(mid - 0.025, mid + 0.025, h.2, h.3),
		(h.0, h.1, bar - 0.025, bar + 0.025)
	] {
		deco(b, Vec3::new(x0, y0, z - 0.04), Vec3::new(x1, y1, z + 0.04), &k.trim);
	}
	// The sill.
	let (a, c) = (side * (Z - 0.1), side * (Z + 0.36));
	deco(
		b,
		Vec3::new(h.0 - 0.05, h.2 - 0.05, a.min(c)),
		Vec3::new(h.1 + 0.05, h.2, a.max(c)),
		&k.trim
	);
}

/// A classroom door, standing open into the room, in its frame.
fn door(
	b: &mut Builder,
	k: &Kit,
	r: &Room
) {
	let (y, s, d) = (r.y(), r.side, r.door());
	let z = s * (CORR + T * 0.5);
	for x in [d - 0.6, d + 0.56] {
		deco(b, Vec3::new(x, y, z - 0.11), Vec3::new(x + 0.04, y + 2.24, z + 0.11), &k.trim);
	}
	deco(b, Vec3::new(d - 0.6, y + 2.2, z - 0.11), Vec3::new(d + 0.6, y + 2.24, z + 0.11), &k.trim);
	// Back against the wall beside the doorway.
	let x = d - 0.62;
	let at = s * (CORR + T + 0.06);
	let (z0, z1) = if s > 0.0 { (at, at + 0.04) } else { (at - 0.04, at) };
	b.piece(
		Vec3::new(x - 0.5, y + 1.1, (z0 + z1) * 0.5),
		Vec3::new(1.0, 2.16, 0.04),
		Quat::from_rotation_y(s * 0.08),
		&k.wood,
		Vec3::new(d, y, 0.0)
	);
	deco(
		b,
		Vec3::new(x - 0.6, y + 1.35, z0 - 0.02),
		Vec3::new(x - 0.35, y + 1.9, z1 + 0.02),
		&k.dark
	);
}

/// Two flights with a half landing to each storey, and a wall up the middle.
fn stairs(
	b: &mut Builder,
	k: &Kit,
	x: f32
) {
	const N: usize = 14;
	let half = LEVEL * 0.5;
	let run = (HOLE - TURN) / N as f32;
	let mid = x + 3.0;
	for f in 0..FLOORS - 1 {
		let y = f as f32 * LEVEL;
		for i in 0..N {
			let rise = half / N as f32 * (i + 1) as f32;
			// Up away from the corridor on the west side...
			let z1 = HOLE - run * i as f32;
			b.wall(
				Vec3::new(x + 0.08, y + rise - 0.26, z1 - run),
				Vec3::new(mid - 0.1, y + rise, z1),
				&k.floor
			);
			// ...and back towards it on the east.
			let z0 = TURN + run * i as f32;
			b.wall(
				Vec3::new(mid + 0.1, y + half + rise - 0.26, z0),
				Vec3::new(x + STAIR_W - 0.08, y + half + rise, z0 + run),
				&k.floor
			);
			deco(
				b,
				Vec3::new(x + 0.08, y + rise, z1 - 0.05),
				Vec3::new(mid - 0.1, y + rise + 0.006, z1),
				&k.yellow
			);
			deco(
				b,
				Vec3::new(mid + 0.1, y + half + rise, z0),
				Vec3::new(x + STAIR_W - 0.08, y + half + rise + 0.006, z0 + 0.05),
				&k.yellow
			);
		}
		b.wall(
			Vec3::new(x + 0.08, y + half - 0.26, -Z),
			Vec3::new(x + STAIR_W - 0.08, y + half, TURN),
			&k.floor
		);
	}
	let top = (FLOORS - 1) as f32 * LEVEL;
	faced(
		b,
		Vec3::new(mid - 0.1, 0.0, TURN),
		Vec3::new(mid + 0.1, top + 1.05, HOLE),
		&k.white,
		true
	);
	// At the top, nobody walks off into the well.
	faced(
		b,
		Vec3::new(x + 0.08, top, HOLE - 0.1),
		Vec3::new(mid + 0.1, top + 1.05, HOLE),
		&k.white,
		true
	);
}

fn gym(
	b: &mut Builder,
	k: &Kit
) {
	let (x0, x1) = (X0, GYM - T);
	sheet(b, Vec3::new(x0, -0.01, -Z), Vec3::new(x1, 0.014, Z), &k.wood);
	let cx = (x0 + x1) * 0.5;
	// The court: an outline, the halfway line, the circle and the keys.
	let y = (0.014, 0.018);
	let (a, c) = (x0 + 1.6, x1 - 1.6);
	let zs = 5.4;
	for (p0, p1) in [
		((a, -zs), (c, -zs + 0.06)),
		((a, zs - 0.06), (c, zs)),
		((a, -zs), (a + 0.06, zs)),
		((c - 0.06, -zs), (c, zs)),
		((cx - 0.03, -zs), (cx + 0.03, zs)),
		((a, -1.8), (a + 4.6, -1.74)),
		((a, 1.74), (a + 4.6, 1.8)),
		((a + 4.54, -1.8), (a + 4.6, 1.8)),
		((c - 4.6, -1.8), (c, -1.74)),
		((c - 4.6, 1.74), (c, 1.8)),
		((c - 4.6, -1.8), (c - 4.54, 1.8))
	] {
		deco(b, Vec3::new(p0.0, y.0, p0.1), Vec3::new(p1.0, y.1, p1.1), &k.line);
	}
	b.deco(
		Torus::new(1.74, 1.8).into(),
		&k.line,
		Transform::from_xyz(cx, 0.0, 0.0).with_scale(Vec3::new(1.0, 0.6, 1.0))
	);
	// Hoops.
	for (x, d) in [(x0 + 1.0, 1.0f32), (x1 - 1.0, -1.0)] {
		b.rod(
			Vec3::new(x - d * 1.0, 3.4, 0.0),
			Vec3::new(x, 3.4, 0.0),
			0.05,
			&k.steel
		);
		b.solid(Vec3::new(x - 0.03, 2.9, -0.9), Vec3::new(x + 0.03, 4.0, 0.9), &k.line);
		for (y0, y1, z) in [(3.05, 3.5, 0.3), (3.05, 3.1, 0.0), (3.45, 3.5, 0.0)] {
			let z0 = if z == 0.0 { 0.3 } else { 0.025 };
			for s in [-1.0f32, 1.0] {
				deco(
					b,
					Vec3::new(x + d * 0.032 - 0.004, y0, s * z - z0),
					Vec3::new(x + d * 0.032 + 0.004, y1, s * z + z0),
					&k.red
				);
			}
		}
		b.deco(
			Torus::new(0.215, 0.245).into(),
			&k.red,
			Transform::from_xyz(x + d * 0.3, 3.05, 0.0)
		);
	}
	// Bleachers down both sides, short of the doors.
	for s in [-1.0f32, 1.0] {
		let (from, to) = (x0 + 5.5, x1 - 3.0);
		for i in 0..4 {
			let (near, far) = (Z - 0.6 * (i + 1) as f32, Z - 0.6 * i as f32);
			let h = 0.42 * (4 - i) as f32;
			let (z0, z1) = if s > 0.0 { (near, far) } else { (-far, -near) };
			b.wall(
				Vec3::new(from, h - 0.06, z0),
				Vec3::new(to, h, z1),
				&k.wood
			);
			b.solid(
				Vec3::new(from + 0.05, 0.0, (z0 + z1) * 0.5 - 0.22),
				Vec3::new(to - 0.05, h - 0.06, (z0 + z1) * 0.5 + 0.22),
				&k.dark
			);
		}
	}
	// Roof beams.
	for i in 0..5 {
		let x = x0 + 2.2 + i as f32 * 4.3;
		deco(
			b,
			Vec3::new(x - 0.12, 2.0 * LEVEL - 0.85, -Z),
			Vec3::new(x + 0.12, 2.0 * LEVEL - 0.3, Z),
			&k.steel
		);
	}
}

/// The front: a canopy over the doors (`ways`), the name across the bricks and a flagpole.
fn front(
	b: &mut Builder,
	k: &Kit
) {
	b.wall(Vec3::new(-1.2, 2.95, -12.0), Vec3::new(4.2, 3.15, -8.3), &k.raw);
	for x in [-0.9, 3.7] {
		b.solid(Vec3::new(x, 0.0, -11.8), Vec3::new(x + 0.2, 2.95, -11.6), &k.trim);
	}
	b.rod(Vec3::new(-6.0, 0.0, -14.0), Vec3::new(-6.0, 9.0, -14.0), 0.05, &k.steel);
	b.invisible(Vec3::new(-6.08, 0.0, -14.08), Vec3::new(-5.92, 3.0, -13.92));
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn cutting_a_hole_leaves_the_rest() {
		let area = |v: &[Hole]| v.iter().map(|r| (r.1 - r.0) * (r.3 - r.2)).sum::<f32>();
		let left = cut((0.0, 10.0), (0.0, 4.0), &[(2.0, 3.0, 0.0, 2.0), (6.0, 8.0, 1.0, 3.0)], &[1.25]);
		assert!((area(&left) - (40.0 - 2.0 - 4.0)).abs() < 1e-3);
		assert!(!left.iter().any(|r| r.0 < 2.5 && r.1 > 2.5 && r.2 < 1.0 && r.3 > 1.0));
		assert_eq!(cut((0.0, 1.0), (0.0, 1.0), &[(-1.0, 2.0, -1.0, 2.0)], &[]).len(), 0);
	}

	#[test]
	fn windows_stay_inside_their_room() {
		for r in rooms() {
			for w in windows(r.x0, r.x1, r.y()) {
				assert!(w.0 > r.x0 + 0.1 && w.1 < r.x1 - 0.1, "{}", r.name);
			}
		}
	}
}
