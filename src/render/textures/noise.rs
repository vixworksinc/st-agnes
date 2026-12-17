//! Random numbers and tileable noise.

use super::*;

pub struct Rng(u64);

impl Rng {
	pub fn new(seed: u64) -> Self {
		Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
	}
	pub fn f(&mut self) -> f32 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		(self.0 >> 40) as f32 / (1u64 << 24) as f32
	}
	pub fn range(
		&mut self,
		a: f32,
		b: f32
	) -> f32 {
		a + (b - a) * self.f()
	}
	/// A whole number in 0..n.
	pub fn below(
		&mut self,
		n: usize
	) -> usize {
		((self.f() * n as f32) as usize).min(n.saturating_sub(1))
	}

	pub fn chance(
		&mut self,
		p: f32
	) -> bool {
		self.f() < p
	}
	/// Uniform random rotation.
	pub fn rot(&mut self) -> Quat {
		Quat::from_euler(
			EulerRot::YXZ,
			self.range(0.0, TAU),
			self.range(0.0, TAU),
			self.range(0.0, TAU)
		)
	}
}

#[inline]
pub fn hash(
	x: i32,
	y: i32,
	z: i32,
	seed: u32
) -> f32 {
	let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
		^ (y as u32).wrapping_mul(0xD816_3841)
		^ (z as u32).wrapping_mul(0xCB1A_B31F)
		^ seed.wrapping_mul(0x9E37_79B9);
	h ^= h >> 13;
	h = h.wrapping_mul(0x5BD1_E995);
	h ^= h >> 15;
	(h & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
pub fn smoothstep(
	e0: f32,
	e1: f32,
	x: f32
) -> f32 {
	let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

#[inline]
fn fade(t: f32) -> f32 {
	t * t * (3.0 - 2.0 * t)
}

/// Periodic value noise, 0..1. Periods are in lattice cells.
pub fn vnoise2(
	x: f32,
	y: f32,
	px: i32,
	py: i32,
	seed: u32
) -> f32 {
	let (xi, yi) = (x.floor() as i32, y.floor() as i32);
	let (fx, fy) = (fade(x - xi as f32), fade(y - yi as f32));
	let w = |a: i32, p: i32| a.rem_euclid(p.max(1));
	let h = |dx: i32, dy: i32| hash(w(xi + dx, px), w(yi + dy, py), 0, seed);
	let a = h(0, 0) + (h(1, 0) - h(0, 0)) * fx;
	let b = h(0, 1) + (h(1, 1) - h(0, 1)) * fx;
	a + (b - a) * fy
}

/// Tileable fractal noise over a 0..1 tile, 0..1 output.
pub fn fbm2(
	u: f32,
	v: f32,
	period: i32,
	octaves: u32,
	seed: u32
) -> f32 {
	fbm2a(u, v, period, period, octaves, seed)
}

/// Anisotropic version: different base periods in u and v (for streaks).
pub fn fbm2a(
	u: f32,
	v: f32,
	px: i32,
	py: i32,
	octaves: u32,
	seed: u32
) -> f32 {
	let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
	let (mut px, mut py) = (px, py);
	for o in 0..octaves {
		sum += amp * vnoise2(u * px as f32, v * py as f32, px, py, seed.wrapping_add(o * 101));
		norm += amp;
		amp *= 0.5;
		px *= 2;
		py *= 2;
	}
	sum / norm
}

/// Periodic cellular noise: (nearest distance, second nearest, id of nearest cell).
pub fn worley2(
	u: f32,
	v: f32,
	cells: i32,
	seed: u32
) -> (f32, f32, f32) {
	let (x, y) = (u * cells as f32, v * cells as f32);
	let (xi, yi) = (x.floor() as i32, y.floor() as i32);
	let (mut f1, mut f2, mut id) = (9.0f32, 9.0f32, 0.0);
	for dy in -1..=1 {
		for dx in -1..=1 {
			let (cx, cy) = (xi + dx, yi + dy);
			let (wx, wy) = (cx.rem_euclid(cells), cy.rem_euclid(cells));
			let px = cx as f32 + hash(wx, wy, 1, seed);
			let py = cy as f32 + hash(wx, wy, 2, seed);
			let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
			if d < f1 {
				f2 = f1;
				f1 = d;
				id = hash(wx, wy, 3, seed);
			} else if d < f2 {
				f2 = d;
			}
		}
	}
	(f1, f2, id)
}

pub fn vnoise3(
	x: f32,
	y: f32,
	z: f32,
	p: i32,
	seed: u32
) -> f32 {
	let (xi, yi, zi) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
	let (fx, fy, fz) = (fade(x - xi as f32), fade(y - yi as f32), fade(z - zi as f32));
	let w = |a: i32| a.rem_euclid(p);
	let h = |dx, dy, dz| hash(w(xi + dx), w(yi + dy), w(zi + dz), seed);
	let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
	let x00 = l(h(0, 0, 0), h(1, 0, 0), fx);
	let x10 = l(h(0, 1, 0), h(1, 1, 0), fx);
	let x01 = l(h(0, 0, 1), h(1, 0, 1), fx);
	let x11 = l(h(0, 1, 1), h(1, 1, 1), fx);
	l(l(x00, x10, fy), l(x01, x11, fy), fz)
}
