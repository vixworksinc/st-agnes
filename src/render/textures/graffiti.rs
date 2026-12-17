//! Graffiti: stroke-font tags with outlines, shadows and drips; weed blades.

use super::*;

/// A colourful bubble-letter graffiti piece: drop shadow, thick dark outline,
/// top-to-bottom gradient fill, white highlight, overspray, worn by the wall.
pub fn graffiti_piece(
	text: &str,
	top: Vec3,
	bottom: Vec3,
	outline: Vec3,
	shadow: Vec3,
	seed: u32
) -> Image {
	let (w, h) = (1024usize, 400usize);
	let mut rng = Rng::new(seed as u64);
	let cap = h as f32 * 0.46;
	let letter_w = cap * 0.62;
	let gap = cap * 0.08;
	let chars: Vec<char> = text.chars().collect();
	let total: f32 = chars
		.iter()
		.map(|c| if *c == ' ' { cap * 0.35 } else { letter_w + gap })
		.sum();
	let scale = ((w as f32 * 0.82) / total).min(1.0);
	let (cap, letter_w, gap) = (cap * scale, letter_w * scale, gap * scale);
	let radius = cap * 0.15;
	let mut segs: Vec<(Vec2, Vec2)> = Vec::new();
	let mut x = (w as f32 - total * scale) * 0.5 + radius;
	let base_y = h as f32 * 0.5 - cap * 0.5;
	for (i, c) in chars.iter().enumerate() {
		if *c == ' ' {
			x += cap * 0.35;
			continue;
		}
		// Letters bounce up and down and lean a little each way.
		let ly = base_y + (i as f32 * 1.7 + seed as f32).sin() * cap * 0.08;
		let lean = rng.range(-0.15, 0.15);
		for stroke in glyph(*c) {
			let pts: Vec<Vec2> = stroke
				.iter()
				.map(|&(gx, gy)| Vec2::new(x + gx * letter_w + (0.5 - gy) * lean * cap, ly + gy * cap))
				.collect();
			for p in pts.windows(2) {
				segs.push((p[0], p[1]));
			}
		}
		x += letter_w + gap;
	}
	let sdf = move |p: Vec2| -> f32 {
		let mut d = f32::MAX;
		for &(a, b) in &segs {
			let ab = b - a;
			let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
			d = d.min((p - (a + ab * t)).length());
		}
		d - radius
	};
	let shadow_off = Vec2::new(radius * 0.55, radius * 0.45);
	let hl_off = Vec2::new(-radius * 0.35, -radius * 0.4);
	let outline_w = radius * 0.32;
	decal(w, h, move |u, v| {
		let p = Vec2::new(u * w as f32, v * h as f32);
		let d = sdf(p);
		if d > radius * 2.5 {
			// Far from the letters: only sparse overspray.
			let s = hash(p.x as i32, p.y as i32, 5, seed);
			let a = smoothstep(0.985, 1.0, s) * 0.5 * (-(d - radius * 2.5) / (radius * 3.0)).exp();
			return [outline.x, outline.y, outline.z, a];
		}
		let soft = 1.5;
		let ds = sdf(p - shadow_off);
		let a_shadow = smoothstep(outline_w + soft, outline_w - soft, ds);
		let a_out = smoothstep(outline_w + soft, outline_w - soft, d);
		let a_fill = smoothstep(soft, -soft, d);
		let dh = sdf(p - hl_off) + radius * 0.72;
		let a_hl = smoothstep(soft, -soft, dh) * a_fill * smoothstep(-radius * 0.2, 0.0, d - radius * -0.9);
		let gy = ((v - 0.25) / 0.5).clamp(0.0, 1.0);
		let fill = top.lerp(bottom, gy) * (0.9 + 0.2 * fbm2(u, v, 20, 3, seed + 2));
		let mut c = shadow;
		let mut a = a_shadow;
		c = c.lerp(outline, a_out);
		a = a.max(a_out);
		c = c.lerp(fill, a_fill);
		c = c.lerp(Vec3::splat(0.95), a_hl * 0.85);
		let wear = smoothstep(0.22, 0.42, fbm2(u, v, 6, 5, seed + 1)) * (0.75 + 0.25 * fbm2(u, v, 32, 2, seed + 3));
		[c.x, c.y, c.z, a * wear]
	})
}

/// A clump of weeds as a few double-sided triangle blades (meshes in local space).
pub fn weed_blades(
	rng: &mut Rng,
	height: f32
) -> Vec<(Vec3, Vec3, Vec3)> {
	let n = 5 + (rng.f() * 8.0) as usize;
	(0..n)
		.map(|_| {
			let a = rng.range(0.0, TAU);
			let base = Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(0.0, 0.08);
			let lean = Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(0.05, 0.4) * height;
			let h = height * rng.range(0.4, 1.0);
			let side = Vec3::new(-a.sin(), 0.0, a.cos()) * rng.range(0.012, 0.03);
			(base - side, base + side, base + lean + Vec3::Y * h)
		})
		.collect()
}

/// Spray-painted text with overspray, drips, an optional outline and wear.
pub fn graffiti(
	text: &str,
	fill: Vec3,
	outline: Option<Vec3>,
	drippy: bool,
	weight: f32,
	seed: u32
) -> Image {
	let (w, h) = (1024usize, 384usize);
	let mut rng = Rng::new(seed as u64);

	// Lay out the strokes in pixel space.
	let cap = h as f32 * 0.5;
	let letter_w = cap * 0.72;
	let gap = cap * 0.16;
	let chars: Vec<char> = text.chars().collect();
	let total: f32 = chars
		.iter()
		.map(|c| if *c == ' ' { cap * 0.45 } else { letter_w + gap })
		.sum();
	let scale = ((w as f32 * 0.9) / total).min(1.0);
	let (cap, letter_w, gap) = (cap * scale, letter_w * scale, gap * scale);
	let radius = cap * 0.075 * weight;
	let slant = 0.22;

	let mut segs: Vec<(Vec2, Vec2, f32)> = Vec::new();
	let mut x = (w as f32 - total * scale) * 0.5;
	let base_y = h as f32 * 0.5 - cap * 0.5;
	for c in &chars {
		if *c == ' ' {
			x += cap * 0.45;
			continue;
		}
		let lw = letter_w * rng.range(0.9, 1.1);
		let lh = cap * rng.range(0.92, 1.1);
		let ly = base_y + rng.range(-0.06, 0.06) * cap;
		for stroke in glyph(*c) {
			let pts: Vec<Vec2> = stroke
				.iter()
				.map(|&(gx, gy)| {
					let jx = rng.range(-0.04, 0.04);
					let jy = rng.range(-0.04, 0.04);
					let px = x + (gx + jx) * lw + (1.0 - gy) * slant * lh;
					Vec2::new(px, ly + (gy + jy) * lh)
				})
				.collect();
			for p in pts.windows(2) {
				segs.push((p[0], p[1], radius * rng.range(0.85, 1.1)));
			}
			// Drips from the lowest point of some strokes.
			if drippy && rng.chance(0.55) {
				let low = pts.iter().copied().fold(pts[0], |a, b| if b.y > a.y { b } else { a });
				let len = cap * rng.range(0.1, 0.9);
				let r = radius * rng.range(0.22, 0.38);
				let end = low + Vec2::new(rng.range(-2.0, 2.0), len);
				segs.push((low, end, r));
				segs.push((end, end + Vec2::new(0.0, 0.5), r * 1.6));
			}
		}
		x += lw + gap;
	}

	let outline_r = radius * 0.9;
	decal(w, h, move |u, v| {
		let p = Vec2::new(u * w as f32, v * h as f32);
		let mut sd = f32::MAX;
		for &(a, b, r) in &segs {
			let ab = b - a;
			let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
			sd = sd.min((p - (a + ab * t)).length() - r);
		}
		let soft = radius * 0.25;
		let fill_a = smoothstep(soft, -soft, sd);
		let spray = hash(p.x as i32, p.y as i32, 9, seed);
		let over = (-(sd.max(0.0)) / (radius * 0.9)).exp() * smoothstep(0.55, 1.0, spray) * 0.7;
		let wear = smoothstep(0.25, 0.5, fbm2(u, v, 6, 5, seed + 1)) * (0.7 + 0.3 * fbm2(u, v, 24, 2, seed + 2));
		let (mut c, mut a) = (fill, (fill_a + over * (1.0 - fill_a)).min(1.0));
		if let Some(oc) = outline {
			let out_a = smoothstep(soft, -soft, sd - outline_r);
			c = oc.lerp(fill, fill_a);
			a = (out_a + over * (1.0 - out_a)).min(1.0);
		}
		[c.x, c.y, c.z, a * wear]
	})
}

/// Single-stroke letters in a 0..1 box (y down).
fn glyph(c: char) -> Vec<Vec<(f32, f32)>> {
	let o: Vec<(f32, f32)> = (0..=12)
		.map(|i| {
			let a = i as f32 / 12.0 * TAU;
			(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin())
		})
		.collect();
	let p = vec![
		(0.0, 1.0),
		(0.0, 0.0),
		(0.7, 0.0),
		(1.0, 0.2),
		(1.0, 0.35),
		(0.7, 0.5),
		(0.0, 0.5),
	];
	match c.to_ascii_uppercase() {
		'A' => vec![vec![(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)], vec![(0.2, 0.6), (0.8, 0.6)]],
		'B' => vec![
			vec![
				(0.0, 0.0),
				(0.0, 1.0),
				(0.7, 1.0),
				(1.0, 0.8),
				(1.0, 0.65),
				(0.7, 0.5),
				(0.0, 0.5),
			],
			vec![(0.0, 0.0), (0.6, 0.0), (0.9, 0.15), (0.9, 0.35), (0.6, 0.5)],
		],
		'C' => vec![vec![
			(1.0, 0.15),
			(0.7, 0.0),
			(0.3, 0.0),
			(0.0, 0.3),
			(0.0, 0.7),
			(0.3, 1.0),
			(0.7, 1.0),
			(1.0, 0.85),
		]],
		'D' => vec![vec![
			(0.0, 0.0),
			(0.0, 1.0),
			(0.6, 1.0),
			(1.0, 0.65),
			(1.0, 0.35),
			(0.6, 0.0),
			(0.0, 0.0),
		]],
		'E' => vec![
			vec![(1.0, 0.0), (0.0, 0.0), (0.0, 1.0), (1.0, 1.0)],
			vec![(0.0, 0.5), (0.7, 0.5)],
		],
		'F' => vec![vec![(1.0, 0.0), (0.0, 0.0), (0.0, 1.0)], vec![(0.0, 0.5), (0.7, 0.5)]],
		'G' => vec![vec![
			(1.0, 0.15),
			(0.7, 0.0),
			(0.3, 0.0),
			(0.0, 0.3),
			(0.0, 0.7),
			(0.3, 1.0),
			(0.7, 1.0),
			(1.0, 0.75),
			(1.0, 0.55),
			(0.55, 0.55),
		]],
		'H' => vec![
			vec![(0.0, 0.0), (0.0, 1.0)],
			vec![(1.0, 0.0), (1.0, 1.0)],
			vec![(0.0, 0.5), (1.0, 0.5)],
		],
		'I' => vec![vec![(0.5, 0.0), (0.5, 1.0)]],
		'K' => vec![
			vec![(0.0, 0.0), (0.0, 1.0)],
			vec![(1.0, 0.0), (0.0, 0.55)],
			vec![(0.3, 0.4), (1.0, 1.0)],
		],
		'L' => vec![vec![(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)]],
		'M' => vec![vec![(0.0, 1.0), (0.0, 0.0), (0.5, 0.6), (1.0, 0.0), (1.0, 1.0)]],
		'N' => vec![vec![(0.0, 1.0), (0.0, 0.0), (1.0, 1.0), (1.0, 0.0)]],
		'O' => vec![o],
		'P' => vec![p],
		'R' => vec![p, vec![(0.4, 0.5), (1.0, 1.0)]],
		'S' => vec![vec![
			(1.0, 0.1),
			(0.7, 0.0),
			(0.3, 0.0),
			(0.0, 0.2),
			(0.1, 0.45),
			(0.9, 0.55),
			(1.0, 0.8),
			(0.7, 1.0),
			(0.3, 1.0),
			(0.0, 0.9),
		]],
		'T' => vec![vec![(0.0, 0.0), (1.0, 0.0)], vec![(0.5, 0.0), (0.5, 1.0)]],
		'U' => vec![vec![
			(0.0, 0.0),
			(0.0, 0.7),
			(0.3, 1.0),
			(0.7, 1.0),
			(1.0, 0.7),
			(1.0, 0.0),
		]],
		'V' => vec![vec![(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)]],
		'W' => vec![vec![(0.0, 0.0), (0.25, 1.0), (0.5, 0.4), (0.75, 1.0), (1.0, 0.0)]],
		'X' => vec![vec![(0.0, 0.0), (1.0, 1.0)], vec![(1.0, 0.0), (0.0, 1.0)]],
		'Y' => vec![vec![(0.0, 0.0), (0.5, 0.5), (1.0, 0.0)], vec![(0.5, 0.5), (0.5, 1.0)]],
		'?' => vec![
			vec![
				(0.0, 0.2),
				(0.3, 0.0),
				(0.7, 0.0),
				(1.0, 0.2),
				(1.0, 0.35),
				(0.5, 0.55),
				(0.5, 0.75),
			],
			vec![(0.5, 0.93), (0.5, 0.97)],
		],
		'!' => vec![vec![(0.5, 0.0), (0.5, 0.7)], vec![(0.5, 0.93), (0.5, 0.97)]],
		'<' => vec![vec![(1.0, 0.1), (0.0, 0.5), (1.0, 0.9)]],
		'-' => vec![vec![(0.1, 0.5), (0.9, 0.5)]],
		_ => vec![]
	}
}

/// For alpha-masked foliage: scale each mip level's alpha so the same share of
/// texels passes the mask `cutoff` as at full size. (Box-filtered alpha averages
/// toward the background, so far away the needles fall under the cutoff and the
/// trees go see-through.) `img` must be RGBA8 with the chain from `with_mips`.
pub fn keep_coverage(
	img: &mut Image,
	w: usize,
	h: usize,
	cutoff: f32
) {
	let Some(data) = img.data.as_mut() else { return };
	let cut = cutoff * 255.0;
	let coverage = |px: &[u8], s: f32| {
		px.chunks_exact(4).filter(|p| p[3] as f32 * s > cut).count() as f32 / (px.len() / 4).max(1) as f32
	};
	let base = coverage(&data[..w * h * 4], 1.0);
	let (mut lw, mut lh, mut off) = (w, h, w * h * 4);
	while (lw > 1 || lh > 1) && off < data.len() {
		lw = (lw / 2).max(1);
		lh = (lh / 2).max(1);
		let len = lw * lh * 4;
		let level = &mut data[off..off + len];
		// Binary search for the alpha scale that gives the base coverage.
		let (mut lo, mut hi) = (1.0f32, 64.0f32);
		for _ in 0..20 {
			let mid = (lo + hi) * 0.5;
			if coverage(level, mid) < base {
				lo = mid;
			} else {
				hi = mid;
			}
		}
		for p in level.chunks_exact_mut(4) {
			p[3] = (p[3] as f32 * hi).min(255.0) as u8;
		}
		off += len;
	}
}
