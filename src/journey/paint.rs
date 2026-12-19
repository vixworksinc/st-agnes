//! The pictures the road and the woods are made of: tarmac with its lines, mown grass, a spray
//! of leaves, treetops from above, and road signs.

use bevy::{asset::RenderAssetUsages, prelude::*};

use crate::{
	maps::mall::kit,
	textures::{self as tex, bake, fbm2, hash, smoothstep, worley2, Pbr, Px, Rng}
};

/// Metres of road in one go round of its picture.
pub const ALONG: f32 = 12.0;

/// Tarmac. u goes along it (`ALONG` metres), v across, from the left edge to the right.
pub fn tarmac(
	half: f32,
	lines: Lines,
	seed: u32
) -> Pbr {
	bake(1024, 0.55, move |u, v| {
		let s = u * ALONG;
		let x = (v * 2.0 - 1.0) * half;
		let big = fbm2(u, v, 4, 3, seed);
		let (g, _, gid) = worley2(u, v, 190, seed + 1);
		let stone = smoothstep(0.62, 0.2, g);
		let fine = fbm2(u, v, 220, 2, seed + 2);
		// Where the wheels go it's polished; down the middle of the lane there's oil.
		let mut wheel = 0.0f32;
		let mut oil = 0.0f32;
		for c in lines.lanes() {
			let d = (x - c).abs();
			wheel = wheel.max((-((d - 0.82) / 0.34).powi(2)).exp());
			oil = oil.max((-(d / 0.42).powi(2)).exp());
		}
		let mut c = 0.235 + 0.045 * (big - 0.5) + 0.05 * (fine - 0.5) + (0.12 * gid - 0.02) * stone;
		c *= 1.0 - 0.14 * wheel;
		c *= 1.0 - 0.2 * oil * (0.4 + big);
		let mut rough = 0.9 - 0.16 * wheel - 0.1 * oil;
		let mut height = 0.55 + 0.3 * stone * (1.0 - 0.5 * wheel) + 0.1 * fine;
		// A sealed crack here and there, wandering across; the joint between the lanes.
		for k in 0..3 {
			let at = hash(k, 3, 1, seed) * ALONG;
			let w = (fbm2(v * 0.5 + k as f32 * 0.31, 0.37, 9, 3, seed + 9) - 0.5) * 2.2;
			let d = (s - at - w).abs().min((s - at - w + ALONG).abs()).min((s - at - w - ALONG).abs());
			let on = smoothstep(0.05, 0.028, d) * smoothstep(0.35, 0.5, fbm2(v, k as f32 * 0.27, 5, 2, seed + 12));
			c += (0.075 - c) * on;
			rough += (0.5 - rough) * on;
			height += 0.06 * on;
		}
		let mut tint = Vec3::new(1.0, 1.0, 1.015);
		// Gravel and dust gathered at the edges.
		let edge = smoothstep(half - 0.55, half, x.abs()) * (0.5 + big);
		tint = tint.lerp(Vec3::new(1.12, 1.03, 0.9), edge.min(1.0));
		c += 0.05 * edge;
		rough += 0.05 * edge;
		let mut color = Vec3::splat(c) * tint;
		let (paint, yellow) = lines.paint(s, x, half);
		if paint > 0.0 {
			// Worn off the tops of the stones.
			let worn = paint * smoothstep(0.12, 0.42, fbm2(u, v, 60, 3, seed + 20) + 0.12 - 0.22 * stone * wheel);
			let p = if yellow { Vec3::new(0.86, 0.62, 0.12) } else { Vec3::splat(0.84) };
			color = color.lerp(p * (0.88 + 0.16 * fine), worn);
			rough += (0.55 - rough) * worn;
			height += 0.07 * worn;
		}
		Px { color, height, rough, metal: 0.0 }
	})
}

#[derive(Clone, Copy, PartialEq)]
pub enum Lines {
	/// Yellow on the left, dashes down the middle, white on the right.
	Motorway,
	Ramp,
	/// Two yellows down the middle and a white at either edge.
	County,
	Bare
}

/// The track: two wheel ruts with wet in them, grass and dead leaves down the middle.
pub fn track(half: f32) -> Pbr {
	bake(1024, 1.6, move |u, v| {
		let x = (v * 2.0 - 1.0) * half;
		let wander = (fbm2(u, 0.3, 5, 2, 301) - 0.5) * 0.5;
		let x = x + wander;
		let big = fbm2(u, v, 5, 4, 302);
		let fine = fbm2(u, v, 90, 3, 303);
		let (g, _, gid) = worley2(u, v, 70, 304);
		let stone = smoothstep(0.30, 0.16, g) * ((gid * 7.0).fract() < 0.3) as u8 as f32;
		let rut = [-0.80f32, 0.80].iter().map(|c| (-((x - c) / 0.27).powi(2)).exp()).fold(0.0, f32::max);
		let mid = (-(x / 0.36).powi(2)).exp();
		let side = smoothstep(1.35, 1.9, x.abs());
		// Leaves, each a small patch of its own colour.
		let (l, m, id) = worley2(u + fine * 0.004, v, 46, 305);
		let leaf = smoothstep(0.05, 0.16, m - l) * (((id * 13.0).fract() < 0.30 + 0.55 * mid + 0.6 * side - 0.5 * rut) as u8 as f32);
		let mud = Vec3::new(0.26, 0.205, 0.15) * (0.62 + 0.5 * big + 0.3 * (fine - 0.5));
		let green = Vec3::new(0.21, 0.22, 0.10) * (0.6 + 0.7 * fine);
		let hue = match ((id * 41.0).fract() * 5.0) as u32 {
			0 => Vec3::new(0.52, 0.27, 0.09),
			1 => Vec3::new(0.40, 0.17, 0.07),
			2 => Vec3::new(0.56, 0.40, 0.16),
			_ => Vec3::new(0.30, 0.20, 0.11)
		};
		let mut c = mud.lerp(green, (mid * 0.75 + side * 0.5) * smoothstep(0.35, 0.6, fine + 0.12));
		c = c.lerp(Vec3::splat(0.36), stone * 0.8);
		c = c.lerp(hue * (0.7 + 0.4 * fine), leaf);
		let wet = rut * smoothstep(0.50, 0.62, big);
		c *= 1.0 - 0.55 * wet - 0.2 * rut;
		Px { color: c, height: (0.62 - 0.42 * rut + 0.14 * mid + 0.16 * fine + 0.12 * stone + 0.10 * leaf).clamp(0.0, 1.0), rough: 0.94 - 0.78 * wet, metal: 0.0 }
	})
}

impl Lines {
	fn lanes(self) -> &'static [f32] {
		match self {
			Lines::Motorway => &[-1.85, 1.85],
			Lines::Ramp => &[0.0],
			Lines::County => &[-1.75, 1.75],
			Lines::Bare => &[]
		}
	}
	fn paint(
		self,
		s: f32,
		x: f32,
		_half: f32
	) -> (f32, bool) {
		let bar = |at: f32, w: f32| smoothstep(w * 0.5 + 0.012, w * 0.5 - 0.008, (x - at).abs());
		match self {
			Lines::Motorway => {
				let y = bar(-3.8, 0.15);
				let dash = smoothstep(0.0, 0.03, s - 4.5) * smoothstep(0.0, 0.03, 7.55 - s);
				let w = bar(3.8, 0.15).max(bar(0.0, 0.15) * dash);
				if y > w { (y, true) } else { (w, false) }
			}
			Lines::Ramp => {
				let y = bar(-2.35, 0.14);
				let w = bar(2.35, 0.14);
				if y > w { (y, true) } else { (w, false) }
			}
			Lines::County => {
				let y = bar(-0.13, 0.11).max(bar(0.13, 0.11));
				let w = bar(-3.45, 0.11).max(bar(3.45, 0.11));
				if y > w { (y, true) } else { (w, false) }
			}
			Lines::Bare => (0.0, false)
		}
	}
}

/// Rough verge grass at the end of the year: three metres of it.
pub fn grass() -> Pbr {
	const N: usize = 1024;
	let mut rng = Rng::new(8123);
	let mut px = vec![(Vec3::new(0.13, 0.115, 0.06), 0.0f32); N * N];
	for k in 0..52_000 {
		let deep = k as f32 / 52_000.0;
		let (x, y) = (rng.f() * N as f32, rng.f() * N as f32);
		let a = rng.f() * std::f32::consts::TAU;
		let len = rng.range(14.0, 46.0);
		let patch = fbm2(x / N as f32, y / N as f32, 4, 3, 77);
		// Green, gone to straw in places.
		let straw = smoothstep(0.42, 0.68, patch + rng.range(-0.16, 0.16));
		let c = Vec3::new(0.19, 0.25, 0.075).lerp(Vec3::new(0.46, 0.39, 0.2), straw) * rng.range(0.55, 1.15) * (0.45 + 0.6 * deep);
		let bend = rng.range(-0.5, 0.5);
		let mut p = Vec2::new(x, y);
		for i in 0..len as usize {
			let t = i as f32 / len;
			let d = Vec2::from_angle(a + bend * t);
			p += d;
			let wide = if t < 0.7 { 1 } else { 0 };
			for w in 0..=wide {
				let q = p + Vec2::new(-d.y, d.x) * w as f32;
				let (i, j) = ((q.x as i32).rem_euclid(N as i32) as usize, (q.y as i32).rem_euclid(N as i32) as usize);
				px[j * N + i] = (c * (0.75 + 0.45 * t), 0.2 + 0.8 * deep * (0.4 + 0.6 * t));
			}
		}
	}
	bake(N, 0.9, move |u, v| {
		let (c, h) = px[((v * N as f32) as usize).min(N - 1) * N + ((u * N as f32) as usize).min(N - 1)];
		Px { color: c, height: h, rough: 0.92, metal: 0.0 }
	})
}

/// Treetops from above, 70 m of them: for the woods too far off to be trees.
pub fn canopy() -> Pbr {
	bake(1024, 3.2, |u, v| {
		let wob = (fbm2(u, v, 60, 2, 5) - 0.5) * 0.012;
		let (d, d2, id) = worley2(u + wob, v - wob, 13, 91);
		let (b, _, _) = worley2(u, v, 70, 92);
		let leaf = fbm2(u, v, 130, 3, 93);
		let dome = (1.0 - d * d * 1.15).max(0.0);
		let clump = 1.0 - b;
		let gap = smoothstep(0.02, 0.2, d2 - d);
		let k = (id * 97.0).fract();
		let c = match (id * 12.0) as u32 {
			0..=2 => Vec3::new(0.62, 0.3, 0.07),
			3 | 4 => Vec3::new(0.5, 0.13, 0.06),
			5 | 6 => Vec3::new(0.63, 0.45, 0.12),
			7..=9 => Vec3::new(0.24, 0.27, 0.09),
			_ => Vec3::new(0.12, 0.17, 0.08)
		};
		let shade = (0.3 + 0.5 * clump * gap + 0.4 * leaf) * (0.8 + 0.3 * k) * (0.5 + 0.5 * dome.sqrt());
		Px { color: c * shade, height: (0.75 * dome.sqrt() * gap + 0.3 * clump + 0.1 * leaf).min(1.0), rough: 0.95, metal: 0.0 }
	})
}

/// A spray of leaves on a clear card, white: the tree they're on colours them.
pub fn leaves() -> Image {
	const N: usize = 512;
	let mut px = vec![[150u8, 140, 125, 0]; N * N];
	let mut rng = Rng::new(4107);
	let put = |px: &mut Vec<[u8; 4]>, p: Vec2, c: f32| {
		if p.x >= 0.0 && p.y >= 0.0 && p.x < N as f32 && p.y < N as f32 {
			let g = (c.clamp(0.0, 1.0) * 255.0) as u8;
			px[p.y as usize * N + p.x as usize] = [g, (g as f32 * 0.97) as u8, (g as f32 * 0.92) as u8, 255];
		}
	};
	// Twigs out from the middle, and leaves along them.
	for _ in 0..34 {
		let a = rng.range(0.0, std::f32::consts::TAU);
		let reach = rng.range(90.0, 235.0);
		let from = Vec2::splat(N as f32 * 0.5) + Vec2::from_angle(rng.range(0.0, 6.28)) * rng.range(0.0, 40.0);
		let bend = rng.range(-0.8, 0.8);
		let mut p = from;
		for i in 0..reach as usize {
			let t = i as f32 / reach;
			let d = Vec2::from_angle(a + bend * t);
			p += d;
			put(&mut px, p, 0.24);
			put(&mut px, p + Vec2::X, 0.2);
			if i % 13 == 6 {
				for side in [-1.0f32, 1.0] {
					let la = a + bend * t + side * rng.range(0.5, 1.3);
					let (along, len, wide) = (Vec2::from_angle(la), rng.range(19.0, 31.0), rng.range(6.5, 10.5));
					let across = Vec2::new(-along.y, along.x);
					let tone = rng.range(0.6, 1.0);
					for k in 0..(len * 2.0) as i32 {
						let f = k as f32 / (len * 2.0);
						// Broad low down and drawn out to a point, with a toothed edge.
						let w = wide * (f * std::f32::consts::PI).sin().powf(0.7) * (1.0 - 0.35 * f) * if k % 7 < 2 { 0.86 } else { 1.0 };
						for j in (-w * 2.0) as i32..=(w * 2.0) as i32 {
							let o = j as f32 * 0.5;
							let vein = if o.abs() < 0.8 { 1.18 } else { 1.0 - 0.1 * (((f * 9.0 + o.abs() * 0.12).fract() < 0.16) as u32 as f32) };
							put(&mut px, p + along * (f * len) + across * o, tone * vein * (0.86 + 0.14 * side * o.signum()));
						}
					}
				}
			}
		}
	}
	let data: Vec<u8> = px.into_iter().flatten().collect();
	let mut img = tex::with_mips_clamped(N, N, data);
	tex::keep_coverage(&mut img, N, N, 0.42);
	img
}

/// One line of a sign: the words, how high they are (of the board), and where from its top.
pub struct Words<'a>(pub &'a str, pub f32, pub f32);

/// A sign: words on a coloured board with a border, `w` by `h` metres.
pub fn board(
	images: &mut Assets<Image>,
	w: f32,
	h: f32,
	back: [u8; 3],
	ink: [u8; 3],
	font: &'static str,
	lines: &[Words]
) -> Handle<Image> {
	let ppm = (1024.0 / w.max(h)).min(340.0);
	let (pw, ph) = ((w * ppm) as usize, (h * ppm) as usize);
	let mut px = vec![back; pw * ph];
	let (m, b) = ((ph as f32 * 0.03) as usize + 2, (ph as f32 * 0.018) as usize + 2);
	for y in 0..ph {
		for x in 0..pw {
			let e = x.min(y).min(pw - 1 - x).min(ph - 1 - y);
			if e >= m && e < m + b {
				px[y * pw + x] = ink;
			}
		}
	}
	for Words(text, high, top) in lines {
		let hand = kit::Hand { font, space: 0.015, lean: 0.0, mark: kit::Mark::None };
		let mut lh = ((high * ph as f32) as usize).max(8);
		let (mut lw, mut inked) = kit::write(text, hand, lh);
		// Too long for the board: smaller.
		if lw as f32 > pw as f32 * 0.9 {
			lh = (lh as f32 * pw as f32 * 0.9 / lw as f32) as usize;
			(lw, inked) = kit::write(text, hand, lh);
		}
		let (x0, y0) = ((pw - lw.min(pw)) / 2, (top * ph as f32) as usize);
		for y in 0..lh.min(ph.saturating_sub(y0)) {
			for x in 0..lw.min(pw) {
				let a = inked[y * lw + x];
				let p = &mut px[(y + y0) * pw + x + x0];
				for c in 0..3 {
					p[c] = (p[c] as f32 * (1.0 - a) + ink[c] as f32 * a) as u8;
				}
			}
		}
	}
	let data: Vec<u8> = px.into_iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect();
	let mut i = tex::with_mips_clamped(pw, ph, data);
	i.asset_usage = RenderAssetUsages::RENDER_WORLD;
	images.add(i)
}
