//! The car park's surface: one worn asphalt sheet (the road's asphalt, extended) baked for the
//! whole lot, with its markings painted into it so nothing sits coplanar on top: faded bay lines
//! and numbers, disabled bays, arrows, the ambulance hatching, a stop line. Cracks, patches, oil,
//! potholes, puddles, weeds and leaves are baked too, and the edge crumbles to gravel, grass and
//! dirt (the sheet's alpha) so the lot melts into the ground. Layout constants are shared with
//! `hospital::carpark_dress` (kerbs, wheel stops, numbers' bays).

use super::*;

/// The sheet in world metres: x0, z0, x1, z1. It reaches 1.5 m past the lot (for the crumbled edge)
/// and runs to the building's front wall at z = -8.3.
pub const SHEET: (f32, f32, f32, f32) = (-45.5, -35.0, 25.5, -8.3);
/// The lot itself (matches `hospital::LOT`).
pub const LOT_BOX: (f32, f32, f32, f32) = (-44.0, -34.0, 24.0, -9.0);
/// Where the spur from the road meets the lot's north edge: centre x and half width of the mouth.
pub const MOUTH: (f32, f32) = (-6.0, 3.2);
/// Bay lines: eleven, from x = -40 every 2.6 m. Row one's bays run z -14.4 .. -9.8 (nose to the
/// building), row two's -24.6 .. -19.9, with the aisle between.
pub const BAY_X0: f32 = -40.0;
pub const BAY_STEP: f32 = 2.6;
pub const BAYS: usize = 10;
pub const ROW1: (f32, f32) = (-14.4, -9.8);
pub const ROW2: (f32, f32) = (-24.6, -19.9);
/// The two disabled bays beside the ambulance bay (centres x), in row one's z range.
pub const DISABLED: [f32; 2] = [-9.7, -7.1];
/// Metres of the repeat the noise is periodic over (bigger than the sheet).
const NOISE_M: f32 = 72.0;
/// Pixels per metre across the sheet.
pub const PX_PER_M: f32 = 56.0;

/// Centre x of bay `k` (0-based) in a row.
pub fn bay_x(k: usize) -> f32 {
	BAY_X0 + BAY_STEP * (k as f32 + 0.5)
}

/// The surface set with its alpha (the ragged edge) in the albedo.
pub fn asphalt_lot(seed: u32) -> Pbr {
	let w = ((SHEET.2 - SHEET.0) * PX_PER_M) as usize;
	let h = ((SHEET.3 - SHEET.1) * PX_PER_M) as usize;
	bake_sheet(w, h, 1.1, move |x, z| lot_px(x, z, seed))
}

/// Like `bake` for a rectangle with an alpha, `f` taking world x and z.
fn bake_sheet(
	w: usize,
	h: usize,
	bump: f32,
	f: impl Fn(f32, f32) -> (Px, f32) + Sync
) -> Pbr {
	let px = par_grid(w, h, |x, y| {
		f(
			SHEET.0 + (x as f32 + 0.5) / w as f32 * (SHEET.2 - SHEET.0),
			SHEET.1 + (y as f32 + 0.5) / h as f32 * (SHEET.3 - SHEET.1)
		)
	});
	let mut albedo = Vec::with_capacity(w * h * 4);
	let mut mr = Vec::with_capacity(w * h * 4);
	let mut depth = Vec::with_capacity(w * h);
	for (p, a) in &px {
		let c = p.color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
		albedo.extend_from_slice(&[c.x as u8, c.y as u8, c.z as u8, (a.clamp(0.0, 1.0) * 255.0) as u8]);
		mr.extend_from_slice(&[
			0,
			(p.rough.clamp(0.0, 1.0) * 255.0) as u8,
			(p.metal.clamp(0.0, 1.0) * 255.0) as u8,
			255
		]);
		depth.push(((1.0 - p.height).clamp(0.0, 1.0) * 255.0) as u8);
	}
	let s = bump * w as f32 / 256.0 * 0.25;
	let at = |xx: isize, yy: isize| {
		px[(yy.clamp(0, h as isize - 1) as usize) * w + xx.clamp(0, w as isize - 1) as usize]
			.0
			.height
	};
	let normal: Vec<u8> = par_grid(w, h, |x, y| {
		let (x, y) = (x as isize, y as isize);
		let dx = (at(x + 1, y) - at(x - 1, y)) * 0.5 * s;
		let dy = (at(x, y + 1) - at(x, y - 1)) * 0.5 * s;
		let e = (Vec3::new(-dx, -dy, 1.0).normalize() * 0.5 + 0.5) * 255.0;
		[e.x as u8, e.y as u8, e.z as u8, 255u8]
	})
	.into_iter()
	.flatten()
	.collect();
	Pbr {
		albedo: with_mips(w, h, 4, albedo, TextureFormat::Rgba8UnormSrgb),
		normal: with_mips(w, h, 4, normal, TextureFormat::Rgba8Unorm),
		mr:     with_mips(w, h, 4, mr, TextureFormat::Rgba8Unorm),
		depth:  with_mips(w, h, 1, depth, TextureFormat::R8Unorm)
	}
}

/// A pothole of the lot, if grid cell (gx, gz) has one: centre x, z and radius. Public so the
/// dressing can put weeds and debris on their rims.
pub fn pothole(
	gx: i32,
	gz: i32
) -> Option<(f32, f32, f32)> {
	if hash(gx, gz, 5, 4401) > 0.34 {
		return None;
	}
	let r = 0.28 + 0.4 * hash(gx, gz, 6, 4401);
	let x = gx as f32 * 6.0 - 48.0 + r + (6.0 - 2.0 * r) * hash(gx, gz, 7, 4401);
	let z = gz as f32 * 6.0 - 36.0 + r + (6.0 - 2.0 * r) * hash(gx, gz, 8, 4401);
	// None in the doorway's hatching or outside the lot proper.
	(x > LOT_BOX.0 + 1.5 && x < LOT_BOX.2 - 1.5 && z > LOT_BOX.1 + 1.0 && z < LOT_BOX.3 - 0.8).then_some((x, z, r))
}

/// Every pothole of the lot.
pub fn potholes() -> Vec<(f32, f32, f32)> {
	let mut v = Vec::new();
	for gx in 0..=12 {
		for gz in 0..5 {
			v.extend(pothole(gx, gz));
		}
	}
	v
}

/// Whether the pothole's water (a puddle in it) is there.
pub fn pothole_wet(
	gx: i32,
	gz: i32
) -> bool {
	hash(gx, gz, 9, 4401) < 0.65
}

fn seg(
	p: Vec2,
	a: Vec2,
	b: Vec2
) -> f32 {
	let ab = b - a;
	let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
	(p - a - ab * t).length()
}

/// 3x5 digits, rows top to bottom, three bits each.
const DIGITS: [[u8; 5]; 10] = [
	[7, 5, 5, 5, 7],
	[2, 6, 2, 2, 7],
	[7, 1, 7, 4, 7],
	[7, 1, 7, 1, 7],
	[5, 5, 7, 1, 1],
	[7, 4, 7, 1, 7],
	[7, 4, 7, 5, 7],
	[7, 1, 1, 2, 2],
	[7, 5, 7, 5, 7],
	[7, 5, 7, 1, 7]
];

/// Coverage of the number `n` (1..=99) at local `a` (right) and `b` (up), cells `s` metres.
fn number(
	n: usize,
	a: f32,
	b: f32,
	s: f32
) -> f32 {
	let digits: Vec<usize> = if n >= 10 { vec![n / 10, n % 10] } else { vec![n] };
	let width = (digits.len() as f32 * 4.0 - 1.0) * s;
	let a = a + width * 0.5;
	let (i, j) = ((a / s).floor() as i32, (b / s).floor() as i32);
	if a < 0.0 || b < 0.0 || j >= 5 {
		return 0.0;
	}
	let (d, col) = (i / 4, i % 4);
	if d as usize >= digits.len() || col >= 3 {
		return 0.0;
	}
	let bits = DIGITS[digits[d as usize]][(4 - j) as usize];
	((bits >> (2 - col)) & 1) as f32
}

/// The wheelchair sign on its blue square: (blue, white) coverage at local `a`, `b` (1 m square).
fn disabled_sign(
	a: f32,
	b: f32
) -> (f32, f32) {
	let blue = ((a.abs() < 0.55 && b.abs() < 0.55) as u8) as f32;
	if blue == 0.0 {
		return (0.0, 0.0);
	}
	let p = Vec2::new(a, b);
	let head = (p - Vec2::new(-0.06, 0.34)).length() < 0.085;
	let body = seg(p, Vec2::new(-0.06, 0.22), Vec2::new(-0.06, -0.05)) < 0.04
		|| seg(p, Vec2::new(-0.06, -0.05), Vec2::new(0.2, -0.05)) < 0.04
		|| seg(p, Vec2::new(0.2, -0.05), Vec2::new(0.28, -0.3)) < 0.04
		|| seg(p, Vec2::new(-0.06, 0.15), Vec2::new(0.16, 0.15)) < 0.03;
	let wheel_d = (p - Vec2::new(-0.03, -0.14)).length();
	let wheel = (wheel_d - 0.27).abs() < 0.04 && !(a > 0.0 && b > -0.14);
	(1.0, (head || body || wheel) as u8 as f32)
}

/// A painted arrow from `at` along `dir`, 2 m long: coverage.
fn arrow(
	p: Vec2,
	at: Vec2,
	dir: Vec2
) -> f32 {
	let d = p - at;
	let (along, side) = (d.dot(dir), d.dot(Vec2::new(-dir.y, dir.x)));
	let shaft = along > -1.0 && along < 0.35 && side.abs() < 0.1;
	let head = along >= 0.2 && along < 1.0 && side.abs() < (1.0 - along) * 0.5;
	(shaft || head) as u8 as f32
}

/// Paint at world (x, z): coverage of (white, yellow, blue).
fn markings(
	x: f32,
	z: f32
) -> (f32, f32, f32) {
	let (mut white, mut yellow, mut blue) = (0.0f32, 0.0f32, 0.0f32);
	let k = ((x - BAY_X0) / BAY_STEP).round();
	let line_x = BAY_X0 + k * BAY_STEP;
	let in_row = |row: (f32, f32)| z > row.0 && z < row.1;
	// Bay lines: eleven in each row, a closed end line along the far side of each row.
	if k >= 0.0 && k <= BAYS as f32 && (x - line_x).abs() < 0.05 && (in_row(ROW1) || in_row(ROW2)) {
		white = 1.0;
	}
	if x > BAY_X0 && x < BAY_X0 + BAYS as f32 * BAY_STEP {
		if (z - ROW1.1).abs() < 0.05 || (z - ROW2.0).abs() < 0.05 {
			white = 1.0;
		}
	}
	// Bay numbers, 1..10 and 11..20, readable from the aisle.
	let bay = ((x - BAY_X0) / BAY_STEP).floor();
	if bay >= 0.0 && (bay as usize) < BAYS {
		let (cx, kk) = (bay_x(bay as usize), bay as usize);
		if z > ROW1.0 && z < ROW1.1 {
			white = white.max(number(kk + 1, cx - x, z - (ROW1.0 + 0.5), 0.1));
		}
		if z > ROW2.0 && z < ROW2.1 {
			white = white.max(number(kk + 11, x - cx, (ROW2.1 - 0.5) - z, 0.1));
		}
	}
	// Disabled bays beside the ambulance bay: their own lines, a blue square and the symbol.
	let dz = (ROW1.0, ROW1.1);
	for cx in DISABLED {
		let (l, r) = (cx - BAY_STEP * 0.5, cx + BAY_STEP * 0.5);
		if z > dz.0 && z < dz.1 && ((x - l).abs() < 0.05 || (x - r).abs() < 0.05) {
			yellow = 1.0;
		}
		if x > l && x < r && ((z - dz.1).abs() < 0.05) {
			yellow = 1.0;
		}
		let (bl, wh) = disabled_sign(cx - x, z - (dz.0 + 1.5));
		blue = blue.max(bl);
		white = white.max(wh);
	}
	// Direction arrows in the aisle (one way, east to west) and one at the entrance.
	let p = Vec2::new(x, z);
	let aisle = (ROW1.0 + ROW2.1) * 0.5;
	for ax in [-17.0f32, -26.0, -35.0] {
		white = white.max(arrow(p, Vec2::new(ax, aisle), Vec2::new(-1.0, 0.0)));
	}
	white = white.max(arrow(p, Vec2::new(MOUTH.0 + 1.6, -29.0), Vec2::new(0.0, 1.0)));
	// A stop line across the incoming lane, and a broken yellow centre line on the way in.
	if x > MOUTH.0 - 3.0 && x < MOUTH.0 - 0.05 && (z + 31.6).abs() < 0.14 {
		white = 1.0;
	}
	if (x - MOUTH.0).abs() < 0.07 && z < -27.0 && z > -33.9 && (z * 0.5).rem_euclid(1.0) < 0.55 {
		yellow = 1.0;
	}
	// Ambulance hatching: six stripes 0.9 m apart, turned 34.4 degrees (yellow-white).
	let th = 34.377f32.to_radians();
	for i in 0..6 {
		let (dx, dz) = (x - (6.0 + 0.9 * i as f32), z + 11.5);
		let (lx, lz) = (dx * th.cos() - dz * th.sin(), dx * th.sin() + dz * th.cos());
		if lx.abs() < 0.06 && lz.abs() < 1.5 {
			yellow = 1.0;
		}
	}
	// The hatching's box.
	if x > 5.3 && x < 11.2 && z > -13.2 && z < -9.6 && ((x - 5.3).abs() < 0.05 || (x - 11.2).abs() < 0.05) {
		yellow = 1.0;
	}
	(white, yellow, blue)
}

fn lot_px(
	x: f32,
	z: f32,
	seed: u32
) -> (Px, f32) {
	let u = (x - SHEET.0) / NOISE_M;
	let v = (z - SHEET.1) / NOISE_M;
	let c = |per_m: f32| (per_m * NOISE_M) as i32;
	let big = fbm2(u, v, c(0.4), 4, seed);
	let mid = fbm2(u, v, c(1.5), 3, seed + 1);

	// Distance in from the lot's edge (west, east, north; the spur's mouth and the wall are open),
	// wandering, and the sheet's alpha from it.
	let mouth = smoothstep(MOUTH.1 + 0.9, MOUTH.1 + 0.1, (x - MOUTH.0).abs());
	let t = (x - LOT_BOX.0).min(LOT_BOX.2 - x).min(z - LOT_BOX.1 + 20.0 * mouth)
		+ (fbm2(u, v, c(0.8), 3, seed + 3) - 0.5) * 1.5
		+ (mid - 0.5) * 0.4;
	let alpha = smoothstep(-1.2, -0.8, t) * (1.0 - mouth * smoothstep(-34.0, -34.12, z));

	let aggregate = {
		let (g1, _, gid) = worley2(u, v, c(26.0), seed + 10);
		(smoothstep(0.6, 0.2, g1), gid)
	};
	let (stone, gid) = aggregate;
	let fine = fbm2(u, v, c(10.0), 2, seed + 2);
	// Wear: the aisle and the lanes in take the traffic, the bays under cars do not.
	let in_aisle = smoothstep(ROW1.0 + 0.2, ROW1.0 - 0.6, z) * smoothstep(ROW2.1 - 0.2, ROW2.1 + 0.6, z);
	let wear = (in_aisle * 0.7 * (0.55 + 0.9 * mid)).clamp(0.0, 1.0);
	let binder = 0.15 + 0.05 * mid + 0.035 * (fine - 0.5) + 0.015 * (big - 0.5);
	let stone_tone = 0.22 + 0.24 * gid;
	let mut col_v = binder + (stone_tone - binder) * stone * (0.3 + 0.6 * wear);
	let mut height = 0.62 + 0.22 * stone + 0.1 * (fine - 0.5) - 0.1 * wear * (1.0 - stone);
	let mut rough = 0.93 - 0.2 * wear * (0.4 + 0.6 * stone);

	// Oil: drips under where engines sat, and long smears down the aisle.
	let (o1, _, oid) = worley2(u, v, c(0.42), seed + 32);
	let parked = smoothstep(ROW1.1 + 0.3, ROW1.1 - 1.5, z)
		* smoothstep(-26.0, -25.0, z).max(smoothstep(ROW2.1 - 1.2, ROW2.1 - 2.0, z))
		+ in_aisle * 0.4;
	let oil_spot = smoothstep(0.2, 0.05, o1) * (oid > 0.55) as u32 as f32 * parked.clamp(0.0, 1.0);
	let oil_big = smoothstep(0.66, 0.78, fbm2(u, v, c(0.75), 3, seed + 31)) * in_aisle;
	let oil = (oil_spot + oil_big).clamp(0.0, 1.0);
	col_v *= 1.0 - 0.5 * oil;
	rough += (0.4 - rough) * oil;

	// Old repairs: smoother, darker patches with a tar edge.
	let (cs, cx) = ((x / 4.0).floor(), (z / 4.0).floor());
	let ph = hash(cs as i32, cx as i32, 0, seed + 50);
	if ph < 0.3 {
		let ctr_s = cs * 4.0 + 2.0 + (hash(cs as i32, cx as i32, 1, seed + 50) - 0.5) * 1.0;
		let ctr_x = cx * 4.0 + 2.0 + (hash(cs as i32, cx as i32, 2, seed + 50) - 0.5) * 1.0;
		let hs = 0.5 + 1.1 * hash(cs as i32, cx as i32, 3, seed + 50);
		let hx = 0.5 + 0.9 * hash(cs as i32, cx as i32, 4, seed + 50);
		let w = (fbm2(u, v, c(5.5), 2, seed + 51) - 0.5) * 0.12;
		let d = ((x - ctr_s).abs() - hs).max((z - ctr_x).abs() - hx) + w;
		let inside = smoothstep(0.015, -0.015, d);
		let rim = bump(d + 0.01, 0.03);
		col_v += (0.1 + 0.02 * fine - col_v) * inside * 0.8;
		col_v *= 1.0 - 0.6 * rim;
		height += 0.1 * inside - 0.06 * rim;
		rough += (0.78 - rough) * inside;
	}

	// Cracks: alligator cracking in the weak spots, long cracks that run on, heaving round the edge.
	let wu = u + 0.012 * (fbm2(u, v, c(1.9), 2, seed + 21) - 0.5);
	let wv = v + 0.012 * (fbm2(u, v, c(1.9), 2, seed + 24) - 0.5);
	let am = smoothstep(0.56, 0.68, fbm2(u, v, c(0.3), 3, seed + 20));
	let (a1, a2, _) = worley2(wu, wv, c(1.0), seed + 22);
	let (l1, l2, _) = worley2(wu, wv, c(0.2), seed + 23);
	let lm = smoothstep(0.28, 0.5, fbm2(u, v, c(0.25), 2, seed + 25));
	let crack_a = smoothstep(0.07, 0.015, a2 - a1) * am;
	let crack_l = smoothstep(0.022, 0.004, l2 - l1) * lm;
	let edge_crack = smoothstep(0.03, 0.006, (t - 0.9 - 0.2 * (mid - 0.5)).abs()) * 0.8;
	let crack = crack_a.max(crack_l).max(edge_crack);
	col_v *= 1.0 - 0.85 * crack;
	height -= 0.35 * crack;
	rough = rough.min(0.93) * (1.0 - 0.2 * crack) + 0.1 * crack;

	// Tar seams: old pour joints every 5 m.
	let sj = ((x + 44.0).rem_euclid(8.5) - 4.25)
		.abs()
		.min(((z + 34.0).rem_euclid(8.3) - 4.15).abs());
	let seam = smoothstep(0.035, 0.012, sj + 0.03 * (fbm2(u, v, c(3.0), 2, seed + 60) - 0.5));
	col_v += (0.07 - col_v) * seam * 0.8;
	rough += (0.3 - rough) * seam;
	height += 0.05 * seam;

	let mut col = Vec3::splat(col_v) * Vec3::new(0.97, 0.98, 1.03);

	// Weeds up through the cracks, and the leaves the wind left, thicker toward the edges and corners.
	let (w1, _, wid) = worley2(u, v, c(4.4), seed + 70);
	let weed = smoothstep(0.35, 0.1, w1) * smoothstep(0.3, 0.8, crack + crack_l * 0.5) * (wid > 0.3) as u32 as f32;
	let (lf1, _, lid) = worley2(u, v, c(6.9), seed + 71);
	let near_edge = smoothstep(4.0, 0.5, t);
	let leaf_dens = 0.08 + 0.5 * near_edge * smoothstep(0.3, 0.65, big) + 0.15 * smoothstep(0.45, 0.7, mid);
	let leaf = smoothstep(0.34, 0.2, lf1) * (lid < leaf_dens) as u32 as f32;
	col = col.lerp(Vec3::new(0.3 + 0.18 * lid, 0.19 + 0.08 * lid, 0.08), leaf * 0.85);
	col = col.lerp(Vec3::new(0.12, 0.2, 0.06), weed * 0.85);
	height += leaf * 0.06 + weed * 0.2;
	rough += (0.9 - rough) * (leaf + weed).min(1.0);

	// Potholes: a ragged bite down to the base, most holding water.
	let (gx, gz) = (((x + 48.0) / 6.0).floor() as i32, ((z + 36.0) / 6.0).floor() as i32);
	let warp = 1.0 + 0.45 * (fbm2(u, v, c(3.75), 3, seed + 91) - 0.5);
	let mut wet = 0.0f32;
	for (dx, dz) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
		let Some((hx, hz, r)) = pothole(gx + dx, gz + dz) else {
			continue;
		};
		let d = (((x - hx).powi(2) + (z - hz).powi(2)).sqrt() / r) * warp;
		let hole = smoothstep(1.0, 0.82, d);
		let rim = bump(d - 1.05, 0.14) * (1.0 - hole);
		col = col.lerp(Vec3::new(0.24, 0.215, 0.18) * (0.7 + 0.6 * stone), hole);
		col *= 1.0 - 0.5 * rim;
		height = height + (0.1 - height) * hole - 0.1 * rim;
		rough += (0.97 - rough) * hole;
		if pothole_wet(gx + dx, gz + dz) {
			let w = smoothstep(0.8, 0.7, d);
			col = col.lerp(Vec3::new(0.035, 0.04, 0.045), w);
			rough += (0.03 - rough) * w;
			height += (0.14 - height) * w;
			wet = wet.max(w);
		}
	}
	// Puddles lying in the dips, mostly in the aisle.
	let pud = fbm2(u, v, c(0.56), 4, seed + 30) + 0.12 * in_aisle;
	let puddle = smoothstep(0.7, 0.725, pud) * smoothstep(0.0, 0.8, t);
	col = col.lerp(Vec3::new(0.04, 0.045, 0.05), puddle * 0.9);
	rough += (0.03 - rough) * puddle;
	height += (0.3 - height) * puddle * 0.8;

	// Paint: faded, flaked off in patches and worn away by the tyres.
	let (white, yellow, blue) = markings(x, z);
	let pw = smoothstep(0.25, 0.7, fbm2a(u, v, c(2.25), c(7.5), 3, seed + 80));
	let chip = smoothstep(0.3, 0.55, fbm2(u, v, c(14.0), 2, seed + 81) + 0.15);
	let wearaway = 1.0 - 0.55 * wear;
	let paint_k = (0.3 + 0.7 * pw) * chip * wearaway * (1.0 - 0.7 * crack) * (1.0 - wet.max(puddle));
	let cov = white.max(yellow).max(blue);
	let paint_col = if blue > 0.5 && white < 0.5 {
		Vec3::new(0.08, 0.22, 0.42)
	} else if yellow > white {
		Vec3::new(0.6, 0.48, 0.16)
	} else {
		Vec3::new(0.62, 0.62, 0.58)
	};
	col = col.lerp(paint_col * (0.65 + 0.35 * fine), cov * paint_k * 0.9);
	rough += (0.62 - rough) * cov * paint_k;
	height += 0.05 * cov * paint_k;

	// The crumbling edge: silt, gravel, dirt and grass creeping in, then the ground.
	let ap = smoothstep(0.7, 0.0, t);
	if ap > 0.0 {
		let (g1, _, gi) = worley2(u, v, c(9.0), seed + 100);
		let stones = smoothstep(0.5, 0.2, g1);
		let dirt = Vec3::new(0.2, 0.165, 0.12) * (0.7 + 0.5 * mid);
		let grit = Vec3::new(0.32, 0.3, 0.27) * (0.65 + 0.7 * gi);
		let mut e = dirt.lerp(grit, stones * 0.6 * smoothstep(-0.6, 0.5, t));
		let blades = fbm2a(u, v, c(16.0), c(2.5), 2, seed + 110);
		let grass_mask = smoothstep(0.42, 0.6, fbm2(u, v, c(1.1), 4, seed + 40) + (0.3 - t) * 0.28);
		let grass = Vec3::new(0.25, 0.24, 0.1).lerp(Vec3::new(0.11, 0.16, 0.05), smoothstep(0.4, 0.8, big))
			* (0.55 + 0.8 * blades);
		e = e.lerp(grass, grass_mask * 0.9);
		let (lf1, _, lid) = worley2(u, v, c(7.5), seed + 120);
		e = e.lerp(
			Vec3::new(0.3 + 0.15 * lid, 0.2 + 0.07 * lid, 0.07),
			smoothstep(0.34, 0.2, lf1) * (lid < 0.5) as u32 as f32 * 0.8
		);
		col = col.lerp(e, ap);
		height += ap * (grass_mask * (0.2 + 0.25 * blades) + 0.1 * stones - 0.15);
		rough += (0.96 - rough) * ap;
	}
	// A narrow gutter of silt along the building's wall.
	let wall = smoothstep(0.35, 0.0, -8.3 - z);
	col = col.lerp(Vec3::new(0.16, 0.13, 0.095), wall * 0.7);
	rough += (0.95 - rough) * wall;

	(
		Px {
			color: col,
			height,
			rough,
			metal: 0.0
		},
		alpha
	)
}

/// Soft bump 0..1 at `d` from a centre, `w` wide.
fn bump(
	d: f32,
	w: f32
) -> f32 {
	(-(d / w) * (d / w)).exp()
}
