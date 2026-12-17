//! The outside road: a worn asphalt strip with its shoulders, baked as one 16 m x 16 m
//! tile. u runs along the road, v across it (the road's centre line is at v = 0.5, one
//! texture metre per metre of road). Everything wraps, so tiles join end to end.

use super::*;

/// Half the width of the asphalt, in metres.
pub const ROAD_HALF: f32 = 3.2;
/// Metres one texture repeat covers, in both directions.
pub const ROAD_TILE: f32 = 16.0;

/// Asphalt with aggregate, wheel tracks, oil, tar seams, patches, cracks with weeds, potholes,
/// puddles and faded paint, over gravel, dead grass and leaves on the shoulders.
pub fn asphalt_road(seed: u32) -> Pbr {
	bake(2048, 1.1, move |u, v| road_px(u, v, seed))
}

/// Soft bump 0..1 at `d` from a centre, `w` wide.
fn bump(
	d: f32,
	w: f32
) -> f32 {
	(-(d / w) * (d / w)).exp()
}

fn road_px(
	u: f32,
	v: f32,
	seed: u32
) -> Px {
	let s = u * ROAD_TILE;
	let x = (0.5 - v) * ROAD_TILE;
	let ax = x.abs();
	let big = fbm2(u, v, 6, 4, seed);
	let mid = fbm2(u, v, 24, 3, seed + 1);
	// The asphalt's edge wanders and crumbles.
	let edge = 3.28 + (fbm2(u, v, 40, 3, seed + 3) - 0.5) * 0.8 + (mid - 0.5) * 0.25;
	let a = smoothstep(edge + 0.03, edge - 0.05, ax);
	let asphalt = if a > 0.001 {
		Some(asphalt_px(u, v, s, x, ax, big, mid, edge, seed))
	} else {
		None
	};
	let shoulder = if a < 0.999 {
		Some(shoulder_px(u, v, ax, big, mid, edge, seed))
	} else {
		None
	};
	match (asphalt, shoulder) {
		(Some(p), None) => p,
		(None, Some(p)) => p,
		(Some(p), Some(q)) => Px {
			color:  q.color.lerp(p.color, a),
			height: q.height + (p.height - q.height) * a,
			rough:  q.rough + (p.rough - q.rough) * a,
			metal:  0.0
		},
		(None, None) => Px::default()
	}
}

#[allow(clippy::too_many_arguments)]
fn asphalt_px(
	u: f32,
	v: f32,
	s: f32,
	x: f32,
	ax: f32,
	big: f32,
	mid: f32,
	edge: f32,
	seed: u32
) -> Px {
	// Aggregate: stones in the binder, bared where the tyres have polished the top off.
	let (g1, _, gid) = worley2(u, v, 300, seed + 10);
	let stone = smoothstep(0.6, 0.2, g1);
	let fine = fbm2(u, v, 160, 2, seed + 2);
	let tracks = bump(ax - 0.75, 0.32) + bump(ax - 2.45, 0.32);
	let wear = (tracks * (0.55 + 0.9 * mid)).clamp(0.0, 1.0);
	let binder = 0.15 + 0.05 * mid + 0.035 * (fine - 0.5) + 0.015 * (big - 0.5);
	let stone_tone = 0.22 + 0.24 * gid;
	let mut c = binder + (stone_tone - binder) * stone * (0.3 + 0.6 * wear);
	let mut height = 0.62 + 0.22 * stone + 0.1 * (fine - 0.5) - 0.1 * wear * (1.0 - stone);
	let mut rough = 0.93 - 0.2 * wear * (0.4 + 0.6 * stone);
	let mut tint = Vec3::new(0.97, 0.98, 1.03);

	// Oil: a long drip stain down each lane's middle, and spots.
	let lane = bump(ax - 1.6, 0.5);
	let oil_big = smoothstep(0.64, 0.76, fbm2(u, v, 12, 3, seed + 31)) * lane;
	let (o1, _, oid) = worley2(u, v, 20, seed + 32);
	let oil_spot = smoothstep(0.16, 0.05, o1) * (oid > 0.82) as u32 as f32 * lane;
	let oil = (oil_big + oil_spot).clamp(0.0, 1.0);
	c *= 1.0 - 0.45 * oil;
	rough = rough + (0.42 - rough) * oil;

	// Old repairs: smoother, darker patches with a tar edge.
	let (cs, cx) = ((s / 4.0).floor(), ((x + 8.0) / 4.0).floor());
	let ph = hash(cs as i32, cx as i32, 0, seed + 50);
	if ph < 0.42 && (cx == 1.0 || cx == 2.0) {
		let ctr_s = cs * 4.0 + 2.0 + (hash(cs as i32, cx as i32, 1, seed + 50) - 0.5) * 0.8;
		let ctr_x = cx * 4.0 - 8.0 + 2.0 + (hash(cs as i32, cx as i32, 2, seed + 50) - 0.5) * 0.8;
		let hs = 0.6 + 1.2 * hash(cs as i32, cx as i32, 3, seed + 50);
		let hx = 0.5 + 1.0 * hash(cs as i32, cx as i32, 4, seed + 50);
		let w = (fbm2(u, v, 90, 2, seed + 51) - 0.5) * 0.12;
		let d = ((s - ctr_s).abs() - hs).max((x - ctr_x).abs() - hx) + w;
		let inside = smoothstep(0.015, -0.015, d);
		let rim = bump(d + 0.01, 0.03);
		c = c + (0.1 + 0.02 * fine - c) * inside * 0.8;
		c *= 1.0 - 0.6 * rim;
		height += 0.1 * inside - 0.06 * rim;
		rough = rough + (0.78 - rough) * inside;
	}

	// Cracks: alligator cracking in the weak spots and long cracks that run on.
	let wu = u + 0.012 * (fbm2(u, v, 30, 2, seed + 21) - 0.5);
	let wv = v + 0.012 * (fbm2(u, v, 30, 2, seed + 24) - 0.5);
	let am = smoothstep(0.58, 0.7, fbm2(u, v, 5, 3, seed + 20));
	let (a1, a2, _) = worley2(wu, wv, 16, seed + 22);
	let (l1, l2, _) = worley2(wu, wv, 3, seed + 23);
	let lm = smoothstep(0.3, 0.55, fbm2(u, v, 4, 2, seed + 25));
	let crack_a = smoothstep(0.07, 0.015, a2 - a1) * am;
	let crack_l = smoothstep(0.022, 0.004, l2 - l1) * lm;
	let edge_crack = smoothstep(0.03, 0.006, (ax - (edge - 0.5 + 0.12 * (mid - 0.5))).abs()) * 0.85;
	let crack = crack_a.max(crack_l).max(edge_crack);
	c *= 1.0 - 0.85 * crack;
	height -= 0.35 * crack;
	rough = rough.min(0.93) * (1.0 - 0.2 * crack) + 0.1 * crack;

	// Tar seams: the centre joint and the old pour joints across the lane.
	let sj = (s - 4.1).abs().min((s - 12.3).abs()) + 0.05 * (fbm2(u, v, 50, 2, seed + 60) - 0.5);
	let seam = smoothstep(0.03, 0.012, ax).max(smoothstep(0.035, 0.012, sj));
	c = c + (0.07 - c) * seam * 0.9;
	rough = rough + (0.28 - rough) * seam;
	height += 0.05 * seam;

	// Weeds up through the cracks, and the leaves the wind left.
	let (w1, _, wid) = worley2(u, v, 70, seed + 70);
	let weed = smoothstep(0.35, 0.1, w1) * smoothstep(0.35, 0.8, crack + crack_l * 0.5) * (wid > 0.35) as u32 as f32;
	let (lf1, _, lid) = worley2(u, v, 110, seed + 71);
	let leaf_dens = 0.1 + 0.6 * smoothstep(1.2, 3.2, ax) * smoothstep(0.35, 0.65, big);
	let leaf = smoothstep(0.34, 0.2, lf1) * (lid < leaf_dens) as u32 as f32;
	let mut col = Vec3::splat(c) * tint;
	tint = Vec3::new(0.3 + 0.18 * lid, 0.19 + 0.08 * lid, 0.08);
	col = col.lerp(tint, leaf * 0.85);
	col = col.lerp(Vec3::new(0.12, 0.2, 0.06), weed * 0.85);
	height += leaf * 0.06 + weed * 0.2;
	rough = rough + (0.9 - rough) * (leaf + weed).min(1.0);

	// Faded paint: double yellow centre lines, white edge lines, worn off in patches.
	let pw = smoothstep(0.3, 0.7, fbm2a(u, v, 36, 120, 3, seed + 80));
	let yellow = smoothstep(0.052, 0.04, (ax - 0.12).abs()) * pw;
	let white = smoothstep(0.07, 0.055, (ax - 2.98).abs())
		* (0.2 + 0.8 * pw)
		* smoothstep(0.35, 0.5, fbm2(u, v, 20, 2, seed + 81) + 0.2);
	let paint = (yellow + white).min(1.0);
	let paint_col = if yellow > white {
		Vec3::new(0.6, 0.48, 0.16)
	} else {
		Vec3::new(0.58, 0.58, 0.55)
	};
	col = col.lerp(paint_col * (0.65 + 0.35 * fine), paint * 0.85);
	rough = rough + (0.62 - rough) * paint;
	height += 0.05 * paint;

	// Potholes: a ragged bite down to the base, some holding water.
	let (hs, hx) = ((s / 8.0).floor(), ((x + 8.0) / 8.0).floor());
	let hh = hash(hs as i32, hx as i32, 5, seed + 90);
	let mut metal = 0.0;
	if hh < 0.5 {
		let r = 0.22 + 0.32 * hash(hs as i32, hx as i32, 6, seed + 90);
		let cs_ = hs * 8.0 + 1.5 + 5.0 * hash(hs as i32, hx as i32, 7, seed + 90);
		let lim = 2.6 - r;
		let cx_ = (hash(hs as i32, hx as i32, 8, seed + 90) * 2.0 - 1.0) * lim;
		let cx_ = if hx == 0.0 { -cx_.abs() } else { cx_.abs() };
		let warp = 1.0 + 0.45 * (fbm2(u, v, 60, 3, seed + 91) - 0.5);
		let d = (((s - cs_).powi(2) + (x - cx_).powi(2)).sqrt() / r) * warp;
		let hole = smoothstep(1.0, 0.82, d);
		let rim = bump(d - 1.05, 0.14) * (1.0 - hole);
		col = col.lerp(Vec3::new(0.24, 0.215, 0.18) * (0.7 + 0.6 * stone), hole);
		col *= 1.0 - 0.5 * rim;
		height = height + (0.18 - height) * hole - 0.1 * rim;
		rough = rough + (0.97 - rough) * hole;
		if hash(hs as i32, hx as i32, 9, seed + 90) < 0.6 {
			let wet = smoothstep(0.8, 0.7, d);
			col = col.lerp(Vec3::new(0.035, 0.04, 0.045), wet);
			rough = rough + (0.03 - rough) * wet;
			height = height + (0.22 - height) * wet;
			metal = 0.0;
		}
	}
	// Puddles lying in the ruts.
	let pud = fbm2(u, v, 9, 4, seed + 30) + 0.1 * tracks;
	let wet = smoothstep(0.72, 0.745, pud) * smoothstep(3.0, 2.7, ax);
	col = col.lerp(Vec3::new(0.04, 0.045, 0.05), wet * 0.9);
	rough = rough + (0.03 - rough) * wet;
	height = height + (0.3 - height) * wet * 0.8;
	Px {
		color: col,
		height,
		rough,
		metal
	}
}

fn shoulder_px(
	u: f32,
	v: f32,
	ax: f32,
	big: f32,
	mid: f32,
	edge: f32,
	seed: u32
) -> Px {
	let k = ax - edge;
	// Sand and gravel washed off the road, thinning out to dirt.
	let (g1, _, gid) = worley2(u, v, 150, seed + 100);
	let gravel_dens = smoothstep(2.4, 0.1, k) * (0.45 + 0.9 * (mid - 0.3)) + 0.12;
	let stone = smoothstep(0.5, 0.2, g1) * gravel_dens.clamp(0.0, 1.0);
	let dirt = Vec3::new(0.27, 0.225, 0.17) * (0.72 + 0.5 * mid);
	let stone_col = Vec3::new(0.34, 0.32, 0.29) * (0.65 + 0.7 * gid);
	let mut col = dirt.lerp(stone_col, stone * 0.8);
	let mut height = 0.5 + 0.25 * stone + 0.08 * (mid - 0.5);
	// The gutter: leaves and silt gathered along the edge.
	let gutter = smoothstep(0.0, 0.1, k) * smoothstep(0.9, 0.3, k);
	col = col.lerp(Vec3::new(0.15, 0.115, 0.08), gutter * 0.6);
	height -= 0.12 * gutter;
	// Dead grass creeping in from the outside, in tufts leaning along the road.
	let blades = fbm2a(u, v, 260, 40, 2, seed + 110);
	let grass_mask = smoothstep(0.46, 0.62, fbm2(u, v, 18, 4, seed + 40) + (k - 0.9) * 0.13);
	let grass_col =
		Vec3::new(0.26, 0.25, 0.1).lerp(Vec3::new(0.12, 0.17, 0.06), smoothstep(0.4, 0.8, big)) * (0.55 + 0.8 * blades);
	col = col.lerp(grass_col, grass_mask * 0.9);
	height += grass_mask * (0.2 + 0.25 * blades);
	// Fallen leaves.
	let (lf1, _, lid) = worley2(u, v, 120, seed + 120);
	let leaf = smoothstep(0.34, 0.2, lf1) * (lid < 0.45) as u32 as f32;
	col = col.lerp(Vec3::new(0.32 + 0.15 * lid, 0.2 + 0.07 * lid, 0.07), leaf * 0.8);
	// Out past the shoulder it is the forest floor.
	let far = smoothstep(5.0, 7.0, ax);
	col = col.lerp(Vec3::new(0.18, 0.15, 0.11) * (0.7 + 0.5 * mid), far * 0.7);
	Px {
		color: col,
		height,
		rough: 0.96,
		metal: 0.0
	}
}
