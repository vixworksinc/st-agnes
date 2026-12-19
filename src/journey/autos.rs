//! The cars: each a skin drawn over its side view and its plan, with its windows, seams, lamps
//! and trim painted on (and its wheel arches cut out) to the centimetre.
//!
//! A car's own space: x to its right, y up, z backwards (it faces -z), the ground under the
//! middle of its wheelbase at nought.

use std::f32::consts::{PI, TAU};

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::TextureFormat
};

use super::land::Sheet;
use crate::{
	maps::mall::kit::{rgb, Geo},
	textures::{fbm2, smoothstep, with_mips, Pbr, Px, Rng}
};

/// How a car's made. Lengths are back from its nose, heights off the ground (metres).
pub struct Shape {
	/// Its outline from the side, from under the nose, over the top, to under the tail.
	pub outline: &'static [(f32, f32)],
	pub half:    f32,
	pub floor:   f32,
	pub belt:    f32,
	pub roof:    f32,
	/// How much narrower it is at the roof, and how round its edges are.
	pub lean:    f32,
	pub round:   f32,
	/// How far the corners are swept back, front and rear.
	pub sweep:   (f32, f32),
	/// The axles and the wheels' radius.
	pub wheels:  (f32, f32, f32),
	/// The side windows.
	pub sides:   &'static [&'static [(f32, f32)]],
	/// The windscreen and back window: from, to, and how much of the width is frame.
	pub screens: &'static [(f32, f32, f32)],
	/// Black up to here.
	pub clad:    f32,
	pub seams:   &'static [(f32, f32, f32)],
	pub handles: &'static [(f32, f32)],
	/// The lamps: (height from, to, how far out from the middle they start, how far round).
	pub head:    (f32, f32, f32, f32),
	pub tail:    (f32, f32, f32, f32),
	pub grille:  (f32, f32, f32)
}

/// The van: a silver one-box people carrier, thirty years old.
pub const VAN: Shape = Shape {
	outline: &[
		(0.10, 0.24),
		(0.02, 0.34),
		(0.0, 0.50),
		(0.05, 0.66),
		(0.17, 0.79),
		(0.36, 0.90),
		(0.64, 1.02),
		(1.00, 1.25),
		(1.38, 1.49),
		(1.72, 1.67),
		(2.10, 1.755),
		(2.80, 1.79),
		(3.60, 1.78),
		(4.22, 1.73),
		(4.46, 1.63),
		(4.60, 1.35),
		(4.70, 1.02),
		(4.75, 0.80),
		(4.76, 0.46),
		(4.68, 0.26)
	],
	half:    0.91,
	floor:   0.25,
	belt:    0.98,
	roof:    1.79,
	lean:    0.2,
	round:   0.15,
	sweep:   (0.30, 0.10),
	wheels:  (0.98, 3.80, 0.325),
	sides:   &[
		&[(1.22, 1.00), (2.02, 0.99), (2.02, 1.56), (1.86, 1.56), (1.62, 1.44)],
		&[(2.13, 0.99), (3.22, 0.99), (3.22, 1.58), (2.13, 1.58)],
		&[(3.32, 0.99), (4.44, 1.00), (4.34, 1.40), (4.18, 1.55), (3.32, 1.58)]
	],
	screens: &[(0.70, 1.66, 0.90), (4.47, 4.64, 0.84)],
	clad:    0.50,
	seams:   &[(1.12, 0.34, 1.0), (2.075, 0.34, 1.6), (3.27, 0.34, 1.6), (4.42, 0.62, 1.0)],
	handles: &[(1.94, 0.88), (2.26, 0.88)],
	head:    (0.60, 0.78, 0.42, 0.52),
	tail:    (0.80, 1.28, 0.66, 0.14),
	grille:  (0.52, 0.585, 0.40)
};

const SEDAN: Shape = Shape {
	outline: &[
		(0.08, 0.20),
		(0.0, 0.32),
		(0.0, 0.52),
		(0.08, 0.66),
		(0.34, 0.77),
		(0.85, 0.87),
		(1.38, 0.95),
		(1.75, 1.18),
		(2.12, 1.38),
		(2.55, 1.445),
		(3.15, 1.43),
		(3.55, 1.29),
		(3.95, 1.07),
		(4.35, 1.01),
		(4.60, 0.97),
		(4.72, 0.78),
		(4.74, 0.45),
		(4.66, 0.24)
	],
	half:    0.90,
	floor:   0.20,
	belt:    0.94,
	roof:    1.445,
	lean:    0.27,
	round:   0.12,
	sweep:   (0.34, 0.16),
	wheels:  (0.93, 3.68, 0.325),
	sides:   &[
		&[(1.66, 0.97), (2.48, 0.95), (2.48, 1.36), (2.24, 1.33)],
		&[(2.57, 0.95), (3.36, 0.96), (3.34, 1.30), (3.02, 1.36), (2.57, 1.37)],
		&[(3.43, 0.97), (3.80, 1.01), (3.46, 1.22)]
	],
	screens: &[(1.42, 2.14, 0.88), (3.30, 3.94, 0.84)],
	clad:    0.0,
	seams:   &[(1.50, 0.30, 0.97), (2.525, 0.30, 1.36), (3.40, 0.62, 0.97), (1.36, 0.80, 0.95)],
	handles: &[(2.36, 0.83), (3.28, 0.84)],
	head:    (0.58, 0.74, 0.44, 0.48),
	tail:    (0.72, 0.92, 0.40, 0.26),
	grille:  (0.50, 0.66, 0.34)
};

const SUV: Shape = Shape {
	outline: &[
		(0.08, 0.28),
		(0.0, 0.42),
		(0.0, 0.70),
		(0.06, 0.90),
		(0.30, 1.00),
		(0.90, 1.07),
		(1.36, 1.12),
		(1.68, 1.40),
		(1.98, 1.64),
		(2.40, 1.73),
		(3.40, 1.745),
		(4.15, 1.70),
		(4.48, 1.60),
		(4.66, 1.18),
		(4.72, 0.95),
		(4.74, 0.50),
		(4.66, 0.32)
	],
	half:    0.95,
	floor:   0.28,
	belt:    1.10,
	roof:    1.745,
	lean:    0.18,
	round:   0.12,
	sweep:   (0.22, 0.10),
	wheels:  (0.93, 3.70, 0.375),
	sides:   &[
		&[(1.60, 1.12), (2.42, 1.11), (2.42, 1.63), (2.14, 1.60)],
		&[(2.52, 1.11), (3.36, 1.11), (3.36, 1.64), (2.52, 1.64)],
		&[(3.46, 1.12), (4.36, 1.15), (4.20, 1.57), (3.46, 1.63)]
	],
	screens: &[(1.40, 2.02, 0.88), (4.46, 4.64, 0.84)],
	clad:    0.44,
	seams:   &[(1.46, 0.46, 1.12), (2.47, 0.46, 1.64), (3.41, 0.70, 1.64), (1.34, 0.95, 1.12)],
	handles: &[(2.32, 0.99), (3.26, 0.99)],
	head:    (0.76, 0.93, 0.50, 0.40),
	tail:    (0.92, 1.24, 0.68, 0.18),
	grille:  (0.64, 0.90, 0.42)
};

const PICKUP: Shape = Shape {
	outline: &[
		(0.08, 0.34),
		(0.0, 0.48),
		(0.0, 0.86),
		(0.06, 1.02),
		(0.30, 1.10),
		(1.00, 1.15),
		(1.48, 1.18),
		(1.78, 1.46),
		(2.06, 1.72),
		(2.45, 1.81),
		(3.30, 1.81),
		(3.62, 1.73),
		(3.74, 1.30),
		(3.80, 1.17),
		(4.60, 1.16),
		(5.48, 1.17),
		(5.58, 1.05),
		(5.60, 0.60),
		(5.52, 0.44)
	],
	half:    0.97,
	floor:   0.36,
	belt:    1.16,
	roof:    1.81,
	lean:    0.16,
	round:   0.09,
	sweep:   (0.18, 0.05),
	wheels:  (1.02, 4.45, 0.40),
	sides:   &[&[(1.72, 1.19), (2.56, 1.18), (2.56, 1.70), (2.24, 1.67)], &[(2.66, 1.18), (3.52, 1.19), (3.46, 1.66), (2.66, 1.70)]],
	screens: &[(1.52, 2.10, 0.88), (3.60, 3.74, 0.80)],
	clad:    0.0,
	seams:   &[(1.56, 0.50, 1.18), (2.61, 0.50, 1.70), (3.66, 0.50, 1.24), (3.74, 0.50, 1.18)],
	handles: &[(2.46, 1.03), (3.40, 1.03)],
	head:    (0.84, 1.02, 0.56, 0.30),
	tail:    (0.72, 1.10, 0.80, 0.14),
	grille:  (0.66, 1.00, 0.50)
};

const TRACTOR: Shape = Shape {
	outline: &[
		(0.06, 0.42),
		(0.0, 0.58),
		(0.0, 1.30),
		(0.10, 1.62),
		(0.50, 1.80),
		(1.40, 1.95),
		(1.95, 2.05),
		(2.15, 2.50),
		(2.32, 2.92),
		(2.80, 3.35),
		(3.60, 3.78),
		(4.60, 3.92),
		(5.40, 3.94),
		(5.50, 3.80),
		(5.52, 1.30),
		(5.50, 0.60)
	],
	half:    1.22,
	floor:   0.45,
	belt:    2.02,
	roof:    3.94,
	lean:    0.06,
	round:   0.16,
	sweep:   (0.46, 0.0),
	wheels:  (1.10, 6.4, 0.52),
	sides:   &[&[(2.34, 2.08), (3.22, 2.06), (3.22, 2.78), (2.56, 2.76)]],
	screens: &[(1.98, 2.34, 0.90)],
	clad:    0.0,
	seams:   &[(2.16, 0.9, 2.1), (3.32, 0.9, 2.9), (1.92, 1.0, 2.05)],
	handles: &[(3.18, 1.75)],
	head:    (0.96, 1.22, 0.72, 0.34),
	tail:    (9.0, 9.0, 9.0, 0.0),
	grille:  (0.82, 1.62, 0.52)
};

impl Shape {
	pub fn len(&self) -> f32 {
		self.outline.iter().map(|p| p.0).fold(0.0, f32::max)
	}
	/// Back from the nose to the middle of the wheelbase.
	pub fn mid(&self) -> f32 {
		(self.wheels.0 + self.wheels.1) * 0.5
	}
	fn curve(&self) -> Curve {
		// Rounded off through its points.
		let p: Vec<Vec2> = self.outline.iter().map(|p| Vec2::from(*p)).collect();
		let n = p.len();
		let mut fine = Vec::new();
		for i in 0..n - 1 {
			let (a, b) = (p[i], p[i + 1]);
			let z = if i == 0 { a } else { p[i - 1] };
			let c = if i + 2 < n { p[i + 2] } else { b };
			let d = a.distance(b);
			let (m0, m1) = ((b - z).normalize_or_zero() * d * 0.9, (c - a).normalize_or_zero() * d * 0.9);
			for j in 0..14 {
				let t = j as f32 / 14.0;
				let (t2, t3) = (t * t, t * t * t);
				fine.push(a * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + b * (-2.0 * t3 + 3.0 * t2) + m1 * (t3 - t2));
			}
		}
		fine.push(p[n - 1]);
		let mut s = vec![0.0];
		for w in fine.windows(2) {
			s.push(s.last().unwrap() + w[0].distance(w[1]));
		}
		Curve { p: fine, s }
	}

	/// A point of its skin: `u` along the outline, `v` from under the middle, up the side, to
	/// the middle of the top. (back from the nose, up, out from the middle) and is it the top?
	fn skin(
		&self,
		c: &Curve,
		u: f32,
		v: f32
	) -> (Vec3, bool) {
		let (o, n) = c.at(u);
		let long = self.len();
		let top = o.y.max(self.floor + 0.02);
		// Seen from above it's narrower at the ends.
		let ends = 1.0 - 0.07 * (1.0 - o.x / 0.9).max(0.0).powi(2) - 0.05 * (1.0 - (long - o.x) / 0.7).max(0.0).powi(2);
		let wide = |y: f32| {
			let up = smoothstep(self.belt - 0.12, self.roof, y) * ((y - self.belt) / (self.roof - self.belt)).clamp(0.0, 1.0).max(0.0);
			let sill = 1.0 - ((y - self.floor) / 0.28).clamp(0.0, 1.0);
			self.half * ends * (1.0 - self.lean * up - 0.06 * sill * sill) - 0.012 * ((y - self.belt * 0.78).abs() * 3.0).min(1.0)
		};
		let r = self.round.min((top - self.floor) * 0.48);
		let shoulder = top - r;
		let w = wide(shoulder);
		let (y, z, over) = if v < 0.05 {
			(self.floor, wide(self.floor) * v / 0.05, false)
		} else if v < 0.62 {
			let y = self.floor + (shoulder - self.floor) * (v - 0.05) / 0.57;
			(y, wide(y), false)
		} else if v < 0.74 {
			let a = (v - 0.62) / 0.12 * PI * 0.5;
			(shoulder + r * a.sin(), w - r * (1.0 - a.cos()), true)
		} else {
			(top, (w - r) * (1.0 - (v - 0.74) / 0.26), true)
		};
		let k = z / (self.half * ends);
		let bow = 0.035 * (1.0 - k * k) * smoothstep(0.6, 0.8, v);
		let back = self.sweep.0 * smoothstep(1.1, 0.0, o.x) * k.powi(4) - self.sweep.1 * smoothstep(0.7, 0.0, long - o.x) * k.powi(4);
		(Vec3::new(o.x + back + n.x * bow, y + n.y * bow, z), over)
	}

	/// Into the car's own space; `side` is -1 (left) or 1.
	pub fn place(
		&self,
		p: Vec3,
		side: f32
	) -> Vec3 {
		Vec3::new(p.z * side, p.y, p.x - self.mid())
	}
}

struct Curve {
	p: Vec<Vec2>,
	s: Vec<f32>
}

impl Curve {
	/// The outline at a share of its length, and which way is out of it.
	fn at(
		&self,
		u: f32
	) -> (Vec2, Vec2) {
		let want = u.clamp(0.0, 1.0) * self.s[self.s.len() - 1];
		let i = self.s.partition_point(|s| *s <= want).clamp(1, self.s.len() - 1);
		let (a, b) = (self.p[i - 1], self.p[i]);
		let k = ((want - self.s[i - 1]) / (self.s[i] - self.s[i - 1]).max(1e-5)).clamp(0.0, 1.0);
		let d = (b - a).normalize_or(Vec2::X);
		(a.lerp(b, k), Vec2::new(-d.y, d.x))
	}
}

/// How far inside a polygon a point is (less than nothing: outside).
fn inside(
	p: Vec2,
	poly: &[(f32, f32)]
) -> f32 {
	let n = poly.len();
	let (mut d, mut within) = (f32::MAX, false);
	for i in 0..n {
		let (a, b) = (Vec2::from(poly[i]), Vec2::from(poly[(i + 1) % n]));
		let k = ((p - a).dot(b - a) / a.distance_squared(b)).clamp(0.0, 1.0);
		d = d.min(p.distance(a.lerp(b, k)));
		if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
			within = !within;
		}
	}
	if within { d } else { -d }
}

#[derive(Clone, Copy, PartialEq)]
enum Is {
	Paint,
	Glass,
	Rubber,
	Plastic,
	Head,
	Tail,
	Amber,
	Chrome,
	Nothing
}

impl Shape {
	fn is(
		&self,
		p: Vec3,
		over: bool
	) -> (Is, f32) {
		let long = self.len();
		let (f, r, rad) = self.wheels;
		// (The arches.)
		if !over || p.y < self.belt * 0.9 {
			for w in [f, r] {
				let d = Vec2::new(p.x - w, p.y - rad).length();
				if d < rad * 1.14 {
					return (Is::Nothing, 0.0);
				}
				if d < rad * 1.14 + 0.02 {
					return (Is::Plastic, 0.4);
				}
			}
		}
		if p.y < self.floor + 0.012 {
			return (Is::Plastic, 0.1);
		}
		// Windows.
		let k = p.z / self.half;
		for (a, b, w) in self.screens {
			if over {
				let e = (p.x - a).min(b - p.x).min((w - 0.0 - k / (1.0 - self.lean * ((p.y - self.belt) / (self.roof - self.belt)).clamp(0.0, 1.0))) * self.half);
				if e > 0.03 {
					return (Is::Glass, 0.0);
				}
				if e > 0.0 {
					return (Is::Rubber, 0.0);
				}
			}
		}
		for s in self.sides {
			let e = inside(Vec2::new(p.x, p.y), s);
			if e > 0.022 && p.z > self.half * 0.5 {
				return (Is::Glass, 0.0);
			}
			if e > 0.0 && p.z > self.half * 0.5 {
				return (Is::Rubber, 0.0);
			}
		}
		// (The pillars between the side windows are blacked out.)
		// Lamps.
		let (a, b, out, round) = self.head;
		if p.x < round && p.y > a && p.y < b && p.z > out {
			let e = (p.y - a).min(b - p.y).min(p.z - out).min(round - p.x);
			if e < 0.012 {
				return (Is::Rubber, 0.0);
			}
			return if p.x > round - 0.14 { (Is::Amber, 0.0) } else { (Is::Head, (p.z - out) / (self.half - out)) };
		}
		let (a, b, out, round) = self.tail;
		if p.x > long - round - 0.06 && p.y > a && p.y < b && p.z > out {
			let e = (p.y - a).min(b - p.y).min(p.z - out).min(p.x - (long - round - 0.06));
			if e < 0.01 {
				return (Is::Rubber, 0.0);
			}
			let h = (p.y - a) / (b - a);
			return if h < 0.2 { (Is::Amber, 0.0) } else { (Is::Tail, h) };
		}
		let (a, b, w) = self.grille;
		if p.x < 0.3 && p.y > a && p.y < b && p.z < w {
			let e = (p.y - a).min(b - p.y).min(w - p.z);
			if e < 0.012 {
				return (Is::Chrome, 0.0);
			}
			return if (p.y * 34.0).fract() < 0.35 { (Is::Chrome, 0.0) } else { (Is::Plastic, 0.0) };
		}
		// The bumpers' lower halves, and the strip along the side.
		if (p.x < 0.35 || p.x > long - 0.3) && (p.y < self.floor + 0.2) {
			return (Is::Plastic, 0.7);
		}
		if self.clad > 0.0 {
			if p.y < self.clad {
				return (Is::Plastic, 0.7);
			}
			if p.y < self.clad + 0.01 {
				return (Is::Rubber, 0.0);
			}
		}
		for (x, a, b) in self.seams {
			if (p.x - x).abs() < 0.005 && p.y > *a && p.y < *b && p.z > self.half * 0.55 {
				return (Is::Rubber, 0.0);
			}
		}
		for (x, y) in self.handles {
			let d = Vec2::new((p.x - x).abs() - 0.07, (p.y - y).abs() - 0.012).max(Vec2::ZERO).length();
			if d < 0.012 && p.z > self.half * 0.5 {
				return (Is::Plastic, 0.9);
			}
		}
		(Is::Paint, 0.0)
	}

	/// Its skin as a mesh, `put` in metres out (or in).
	fn shell(
		&self,
		(nu, nv): (usize, usize),
		put: f32,
		inward: bool,
		(u0, u1): (f32, f32)
	) -> Sheet {
		let c = self.curve();
		let mut m = Sheet::default();
		for side in [-1.0f32, 1.0] {
			let first = m.pos.len() as u32;
			for i in 0..=nu {
				for j in 0..=nv {
					let (u, v) = (u0 + (u1 - u0) * i as f32 / nu as f32, j as f32 / nv as f32);
					let e = 0.002;
					let at = |u: f32, v: f32| self.place(self.skin(&c, u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)).0, side);
					let p = at(u, v);
					let du = at(u + e, v) - at(u - e, v);
					let dv = at(u, v + e) - at(u, v - e);
					let mut n = du.cross(dv).normalize_or(Vec3::Y) * side;
					// (Out is away from the middle of it.)
					let heart = Vec3::new(0.0, (self.floor + self.belt) * 0.5, p.z * 0.6);
					if n.dot(p - heart) < 0.0 {
						n = -n;
					}
					// The middle line's the same from either side.
					if v >= 1.0 {
						n = Vec3::new(0.0, n.y, n.z).normalize_or(Vec3::Y);
					}
					m.v(p + n * put, if inward { -n } else { n }, Vec2::new(u, 1.0 - v), [1.0; 4]);
				}
			}
			let w = nv as u32 + 1;
			for i in 0..nu as u32 {
				for j in 0..nv as u32 {
					let a = first + i * w + j;
					if (side > 0.0) != inward {
						m.idx.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
					} else {
						m.idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
					}
				}
			}
		}
		m
	}
}

/// What a car's skin looks like: its colour, how rough and metal it is, and what glows.
struct Wrap {
	albedo:   Handle<Image>,
	mr:       Handle<Image>,
	emissive: Handle<Image>
}

/// `clear`: cut the windows right out (there's a cabin in there to be seen).
fn wrap(
	images: &mut Assets<Image>,
	s: &Shape,
	paint: [f32; 3],
	metal: f32,
	clear: bool,
	(w, h): (usize, usize)
) -> Wrap {
	let c = s.curve();
	let rows: Vec<Vec<[[u8; 4]; 3]>> = super::land::par(h, |y| {
		(0..w)
			.map(|x| {
				let (u, v) = ((x as f32 + 0.5) / w as f32, 1.0 - (y as f32 + 0.5) / h as f32);
				let (p, over) = s.skin(&c, u, v);
				let (what, k) = s.is(p, over);
				let grime = fbm2(p.x / 6.0 + 0.1, p.y / 6.0 + p.z / 9.0 + 0.2, 24, 4, 17);
				// Road dirt, thickest low down and behind the wheels.
				let dirt = (smoothstep(0.75, 0.25, p.y) * 0.6 + 0.1) * grime;
				let mut e = [0.0f32; 3];
				let (mut col, rough, met, a) = match what {
					Is::Paint => (paint, 0.26 + 0.1 * grime, metal, 1.0),
					Is::Glass if clear => ([0.0; 3], 0.1, 0.0, 0.0),
					Is::Glass => ([0.010, 0.012, 0.014], 0.06, 0.0, 1.0),
					Is::Rubber => ([0.012; 3], 0.6, 0.0, 1.0),
					Is::Plastic => ([0.02 + 0.016 * k; 3], 0.62, 0.0, 1.0),
					Is::Head => {
						// The bowl: bright in the middle, ribbed glass over it.
						let rib = 0.75 + 0.25 * (p.z * 260.0).sin();
						let mid = (-((k - 0.42) / 0.3).powi(2)).exp();
						e = [mid * rib, mid * rib * 0.93, mid * rib * 0.78];
						([0.55 * rib; 3], 0.12, 0.4, 1.0)
					}
					Is::Tail => {
						let cell = 0.7 + 0.3 * ((p.z * 300.0).sin() * (p.y * 300.0).sin());
						e = [0.16 * cell, 0.002, 0.002];
						([0.32 * cell, 0.006, 0.006], 0.15, 0.0, 1.0)
					}
					Is::Amber => ([0.5, 0.16, 0.012], 0.18, 0.0, 1.0),
					Is::Chrome => ([0.6; 3], 0.2, 1.0, 1.0),
					Is::Nothing => ([0.01; 3], 0.9, 0.0, 0.0)
				};
				if matches!(what, Is::Paint | Is::Plastic) {
					for (c, d) in col.iter_mut().zip([0.085, 0.072, 0.055]) {
						*c += (d - *c) * dirt * 0.5;
					}
				}
				let srgb = |c: f32| (Color::linear_rgb(c, c, c).to_srgba().red.clamp(0.0, 1.0) * 255.0) as u8;
				[
					[srgb(col[0]), srgb(col[1]), srgb(col[2]), (a * 255.0) as u8],
					[255, ((rough + 0.35 * dirt).min(1.0) * 255.0) as u8, (met * (1.0 - 0.5 * dirt) * 255.0) as u8, 255],
					[srgb(e[0]), srgb(e[1]), srgb(e[2]), 255]
				]
			})
			.collect()
	});
	let mut layer = |k: usize, f: TextureFormat| {
		let data: Vec<u8> = rows.iter().flat_map(|r| r.iter().flat_map(|p| p[k])).collect();
		let mut i = with_mips(w, h, 4, data, f);
		i.asset_usage = RenderAssetUsages::RENDER_WORLD;
		images.add(i)
	};
	Wrap {
		albedo:   layer(0, TextureFormat::Rgba8UnormSrgb),
		mr:       layer(1, TextureFormat::Rgba8Unorm),
		emissive: layer(2, TextureFormat::Rgba8UnormSrgb)
	}
}

fn coat(
	mats: &mut Assets<StandardMaterial>,
	w: &Wrap
) -> Handle<StandardMaterial> {
	mats.add(StandardMaterial {
		base_color_texture: Some(w.albedo.clone()),
		metallic_roughness_texture: Some(w.mr.clone()),
		emissive_texture: Some(w.emissive.clone()),
		emissive: LinearRgba::rgb(26.0, 26.0, 26.0),
		metallic: 1.0,
		perceptual_roughness: 1.0,
		reflectance: 0.55,
		alpha_mode: AlphaMode::Mask(0.5),
		..default()
	})
}

/// Turned on a lathe: (out from the middle, along) round the x axis.
pub(super) fn lathe(
	m: &mut Sheet,
	at: Vec3,
	line: &[(f32, f32)],
	side: f32,
	n: usize,
	c: [f32; 4]
) {
	let mut push = |a: (f32, f32), b: (f32, f32)| {
		let d = Vec2::new(b.0 - a.0, b.1 - a.1).normalize_or(Vec2::Y);
		let nor = Vec2::new(d.y, -d.x);
		let first = m.pos.len() as u32;
		for k in 0..=n {
			let t = k as f32 / n as f32 * TAU;
			let ring = Vec3::new(0.0, t.sin(), t.cos());
			for p in [a, b] {
				m.v(at + ring * p.0 + Vec3::X * p.1 * side, (ring * nor.x + Vec3::X * nor.y * side).normalize_or(Vec3::X), Vec2::new(t * 2.0, p.1), c);
			}
		}
		for k in 0..n as u32 {
			let i = first + k * 2;
			if side > 0.0 {
				m.idx.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
			} else {
				m.idx.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2]);
			}
		}
	};
	for w in line.windows(2) {
		push(w[0], w[1]);
	}
}

/// A wheel standing at the middle of itself, its face to `side`.
pub(super) fn wheel(
	m: &mut Sheet,
	at: Vec3,
	r: f32,
	wide: f32,
	side: f32,
	spokes: usize
) {
	let tyre = [0.016, 0.016, 0.017, 1.0];
	let h = wide * 0.5;
	lathe(
		m,
		at,
		&[(r * 0.62, -h), (r * 0.9, -h), (r * 0.985, -h * 0.82), (r, -h * 0.6), (r, h * 0.6), (r * 0.985, h * 0.82), (r * 0.93, h * 0.98), (r * 0.8, h), (r * 0.665, h * 0.92)],
		side,
		30,
		tyre
	);
	let alloy = [0.42, 0.43, 0.44, 1.0];
	lathe(m, at, &[(r * 0.67, h * 0.92), (r * 0.64, h * 0.94), (r * 0.6, h * 0.6), (r * 0.58, h * 0.1)], side, 30, alloy);
	lathe(m, at, &[(r * 0.6, h * 0.1), (0.0, h * 0.1)], side, 30, [0.03, 0.03, 0.032, 1.0]);
	lathe(m, at, &[(r * 0.2, h * 0.3), (r * 0.18, h * 0.82), (r * 0.12, h * 0.88), (0.0, h * 0.9)], side, 16, alloy);
	let mut g = Geo::default();
	for k in 0..spokes {
		let a = k as f32 / spokes as f32 * TAU;
		let q = Quat::from_rotation_x(a);
		g.turned(at + q * Vec3::new(h * 0.6 * side, r * 0.39, 0.0), Vec3::new(h * 0.16, r * 0.24, r * 0.075), q * Quat::from_rotation_z(-0.12 * side), alloy);
	}
	m.take(g);
}

/// Everything there is to put a kind of car on the road.
#[derive(Clone)]
pub struct Kit {
	pub body:   Handle<Mesh>,
	pub under:  Handle<Mesh>,
	/// A pair of wheels on their axle.
	pub axle:   Handle<Mesh>,
	/// One wheel by itself, left and right.
	pub one:    [Handle<Mesh>; 2],
	pub brakes: Handle<Mesh>,
	pub paints: Vec<Handle<StandardMaterial>>,
	/// The axles' places in the car's space, and the wheels' radius.
	pub axles:  Vec<f32>,
	pub r:      f32,
	/// How far it reaches from the middle of its wheelbase, ahead and behind.
	pub reach:  (f32, f32),
	pub half:   f32,
	/// Lamps: out from the middle, up, ahead.
	pub lamps:  Vec3
}

#[derive(Resource, Clone)]
pub struct Garage {
	pub cars:    Vec<Kit>,
	pub tractor: Kit,
	pub trailer: Handle<Mesh>,
	pub plain:   Handle<StandardMaterial>,
	pub stop:    Handle<StandardMaterial>,
	pub van:     Kit,
	pub inner:   (Handle<Mesh>, Handle<StandardMaterial>),
	pub glass:   (Handle<Mesh>, Handle<StandardMaterial>)
}

fn kit(
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	s: &Shape,
	paints: &[([f32; 3], f32)],
	size: (usize, usize),
	clear: bool
) -> Kit {
	let (f, r, rad) = s.wheels;
	let mid = s.mid();
	let body = s.shell(if clear { (150, 72) } else { (96, 44) }, 0.0, false, (0.0, 1.0)).kept(false);
	let mut g = Geo::default();
	let black = [0.008, 0.008, 0.009, 1.0];
	let long = s.len();
	// Underneath, and the wells the wheels are in.
	g.bx(Vec3::new(-s.half * 0.6, s.floor - 0.02, 0.3 - mid), Vec3::new(s.half * 0.6, s.floor + 0.1, long - 0.3 - mid), black);
	let mut under = Sheet::default();
	for w in [f, r] {
		for side in [-1.0f32, 1.0] {
			let n = 14;
			for k in 0..n {
				let p = |k: usize, x: f32| {
					let a = PI * (k as f32 / n as f32 * 1.16 - 0.08);
					Vec3::new(x * side, rad + a.sin() * rad * 1.16, w - mid - a.cos() * rad * 1.16)
				};
				let (a, b) = (s.half * 0.52, s.half * 0.975);
				let q = [p(k, a), p(k, b), p(k + 1, b), p(k + 1, a)];
				let nor = (Vec3::new(0.0, rad, w - mid) - (q[0] + q[2]) * 0.5) * Vec3::new(0.0, 1.0, 1.0);
				g.flat(q, nor.normalize_or(Vec3::NEG_Y), black);
			}
			let x = s.half * 0.52 * side;
			g.flat(
				[
					Vec3::new(x, 0.12, w - mid - rad * 1.2),
					Vec3::new(x, 0.12, w - mid + rad * 1.2),
					Vec3::new(x, rad * 2.2, w - mid + rad * 1.2),
					Vec3::new(x, rad * 2.2, w - mid - rad * 1.2)
				],
				Vec3::X * side,
				black
			);
		}
	}
	// Mirrors.
	let mz = s.sides[0][0].0 + 0.14 - mid;
	let my = s.belt + 0.1;
	for side in [-1.0f32, 1.0] {
		let x = side * (s.half + 0.07);
		blob(&mut under, Vec3::new(x, my, mz), Vec3::new(0.10, 0.075, 0.055), Quat::IDENTITY, 0.6, black);
		g.turned(Vec3::new(side * (s.half - 0.02), my - 0.05, mz), Vec3::new(0.07, 0.016, 0.03), Quat::IDENTITY, black);
		g.flat(
			[
				Vec3::new(x - 0.08, my - 0.055, mz + 0.056),
				Vec3::new(x + 0.08, my - 0.055, mz + 0.056),
				Vec3::new(x + 0.08, my + 0.055, mz + 0.056),
				Vec3::new(x - 0.08, my + 0.055, mz + 0.056)
			],
			Vec3::Z,
			[0.12, 0.14, 0.16, 1.0]
		);
	}
	// Its number plates.
	for (z, y, n) in [(long - mid + 0.012, 0.62f32.max(s.floor + 0.3), Vec3::Z)] {
		let p = |x: f32, dy: f32| Vec3::new(x, y + dy, z);
		g.flat([p(-0.155, -0.075), p(0.155, -0.075), p(0.155, 0.075), p(-0.155, 0.075)], n, rgb(206, 208, 202));
		g.flat([p(-0.12, -0.035).with_z(z + 0.002), p(0.12, -0.035).with_z(z + 0.002), p(0.12, 0.03).with_z(z + 0.002), p(-0.12, 0.03).with_z(z + 0.002)], n, rgb(60, 66, 104));
	}
	under.take(g);
	let mut axle = Sheet::default();
	let tyre = if rad > 0.45 { 0.3 } else { 0.215 };
	for side in [-1.0f32, 1.0] {
		wheel(&mut axle, Vec3::new(side * (s.half - tyre * 0.5 - 0.005), 0.0, 0.0), rad, tyre, side, if rad > 0.45 { 8 } else { 5 });
	}
	// What lights up as it brakes: over the tail lamps.
	let mut b = Sheet::default();
	let c = s.curve();
	let (a, h, out, _) = s.tail;
	if a < 5.0 {
		for side in [-1.0f32, 1.0] {
			let mut g = Geo::default();
			let mut far = long;
			for i in 0..200 {
				let (p, _) = s.skin(&c, 0.6 + 0.4 * i as f32 / 200.0, 0.80);
				if (p.y - (a + h) * 0.5).abs() < 0.05 {
					far = p.x;
				}
			}
			let z = far - mid - 0.01;
			g.bx(Vec3::new((out + 0.04) * side, a + (h - a) * 0.3, z), Vec3::new((s.half * 0.86) * side, h - 0.02, z + 0.03), [1.0; 4]);
			b.take(g);
		}
	}
	Kit {
		body: meshes.add(body),
		under: meshes.add(under.kept(false)),
		axle: meshes.add(axle.kept(false)),
		one: [-1.0f32, 1.0].map(|s| {
			let mut m = Sheet::default();
			wheel(&mut m, Vec3::ZERO, rad, tyre, s, 5);
			meshes.add(m.kept(false))
		}),
		brakes: meshes.add(b.kept(false)),
		paints: paints
			.iter()
			.map(|(p, m)| {
				let w = wrap(images, s, *p, *m, clear, size);
				coat(mats, &w)
			})
			.collect(),
		axles: vec![f - mid, r - mid],
		r: rad,
		reach: (mid, long - mid),
		half: s.half,
		lamps: Vec3::new((s.head.2 + s.half) * 0.5, (s.head.0 + s.head.1) * 0.5, -mid)
	}
}

/// A squashed ball: `square` of 0 is round, towards 1 boxy.
pub fn blob(
	m: &mut Sheet,
	at: Vec3,
	half: Vec3,
	q: Quat,
	square: f32,
	c: [f32; 4]
) {
	let e = 1.0 - 0.82 * square;
	let pw = |v: f32| v.signum() * v.abs().powf(e);
	let (nu, nv) = (28usize, 18usize);
	let first = m.pos.len() as u32;
	let at_of = |i: f32, j: f32| {
		let (a, b) = (i / nu as f32 * TAU, (j / nv as f32 - 0.5) * PI);
		Vec3::new(pw(b.cos()) * pw(a.cos()), pw(b.sin()), pw(b.cos()) * pw(a.sin())) * half
	};
	for j in 0..=nv {
		for i in 0..=nu {
			let p = at_of(i as f32, j as f32);
			// (The way a superball faces.)
			let ne = 2.0 / e - 1.0;
			let u = p / half;
			let g = |v: f32, h: f32| v.signum() * v.abs().powf(ne) / h;
			let n = Vec3::new(g(u.x, half.x), g(u.y, half.y), g(u.z, half.z)).normalize_or(p.normalize_or(Vec3::Y));
			let a = u.abs();
			let uv = if a.y > a.x && a.y > a.z { Vec2::new(p.x, p.z) } else if a.x > a.z { Vec2::new(p.z, p.y) } else { Vec2::new(p.x, p.y) };
			m.v(at + q * p, q * n, uv * 2.0, c);
		}
	}
	let w = nu as u32 + 1;
	for j in 0..nv as u32 {
		for i in 0..nu as u32 {
			let a = first + j * w + i;
			m.idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
		}
	}
}

/// The trailer: a long white box, ribbed, on two axles.
fn trailer() -> Sheet {
	let mut g = Geo::default();
	let w = rgb(214, 215, 212);
	let (x, y0, y1, z0, z1) = (1.28f32, 1.15f32, 4.05f32, 0.0f32, 14.4f32);
	g.bx(Vec3::new(-x, y0, z0), Vec3::new(x, y1, z1), w);
	for i in 0..24 {
		let z = z0 + 0.3 + i as f32 * 0.6;
		for s in [-1.0f32, 1.0] {
			g.bx(Vec3::new(s * x, y0 + 0.14, z), Vec3::new(s * (x + 0.012), y1 - 0.12, z + 0.05), rgb(188, 190, 188));
		}
	}
	for s in [-1.0f32, 1.0] {
		g.bx(Vec3::new(s * x, y0 - 0.02, z0), Vec3::new(s * (x + 0.02), y0 + 0.13, z1), rgb(150, 152, 152));
		g.bx(Vec3::new(s * x, y1 - 0.1, z0), Vec3::new(s * (x + 0.02), y1 + 0.02, z1), rgb(150, 152, 152));
		// Red and white tape.
		for i in 0..18 {
			g.bx(Vec3::new(s * (x + 0.02), y0 + 0.03, 0.4 + i as f32 * 0.8), Vec3::new(s * (x + 0.024), y0 + 0.08, 0.7 + i as f32 * 0.8), if i % 2 == 0 { rgb(170, 20, 20) } else { rgb(230, 230, 230) });
		}
		g.bx(Vec3::new(s * 0.9 - 0.06, 0.5, 2.8), Vec3::new(s * 0.9 + 0.06, y0, 2.95), rgb(50, 50, 52));
		g.bx(Vec3::new(s * 0.75, y0, z1), Vec3::new(s * 0.72, y1 - 0.1, z1 + 0.03), rgb(120, 122, 122));
	}
	g.bx(Vec3::new(-0.01, y0, z1), Vec3::new(0.01, y1, z1 + 0.012), rgb(60, 60, 60));
	g.bx(Vec3::new(-1.1, 0.5, z1 - 0.1), Vec3::new(1.1, 0.62, z1), rgb(60, 60, 62));
	g.bx(Vec3::new(-0.45, 0.8, 9.5), Vec3::new(0.45, y0, 13.6), rgb(40, 40, 42));
	let mut m = Sheet::default();
	m.take(g);
	for z in [11.2f32, 12.5] {
		for s in [-1.0f32, 1.0] {
			wheel(&mut m, Vec3::new(s * 1.1, 0.5, z), 0.5, 0.32, s, 8);
		}
	}
	m
}

const SILVER: ([f32; 3], f32) = ([0.42, 0.43, 0.44], 0.55);

pub fn garage(
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Garage {
	let white = ([0.62, 0.62, 0.60], 0.0);
	let black = ([0.012, 0.012, 0.014], 0.25);
	let grey = ([0.10, 0.105, 0.11], 0.5);
	let red = ([0.26, 0.015, 0.012], 0.2);
	let blue = ([0.02, 0.05, 0.16], 0.4);
	let green = ([0.03, 0.07, 0.045], 0.35);
	let tan = ([0.34, 0.28, 0.2], 0.4);
	let sz = (1024, 512);
	let cars = vec![
		kit(meshes, mats, images, &SEDAN, &[SILVER, black, white, blue, red, tan], sz, false),
		kit(meshes, mats, images, &SUV, &[grey, white, black, green], sz, false),
		kit(meshes, mats, images, &PICKUP, &[white, red, grey], sz, false),
		kit(meshes, mats, images, &VAN, &[tan, green, white], sz, false),
	];
	let mut tractor = kit(meshes, mats, images, &TRACTOR, &[blue, white, red], sz, false);
	// (Its second back axle.)
	tractor.axles = vec![tractor.axles[0], tractor.axles[1] - 1.3, tractor.axles[1]];
	let van = kit(meshes, mats, images, &VAN, &[SILVER], (2048, 1024), true);
	let plain = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.55, metallic: 0.0, ..default() });
	let stop = mats.add(StandardMaterial { base_color: Color::srgb(0.6, 0.0, 0.0), emissive: LinearRgba::rgb(24.0, 0.6, 0.4), ..default() });
	// Inside: the same skin a hand's breadth in, lined; its windows open.
	let lining = {
		let s = &VAN;
		let c = s.curve();
		let (w, h) = (4096usize, 2048usize);
		let rows = super::land::par(h, |y| {
			(0..w)
				.flat_map(|x| {
					let (u, v) = ((x as f32 + 0.5) / w as f32, 1.0 - (y as f32 + 0.5) / h as f32);
					let (p, over) = s.skin(&c, u, v);
					let (what, _) = s.is(p, over);
					let weave = fbm2(p.x / 2.0, p.y / 2.0 + p.z / 2.0, 260, 2, 5);
					let big = fbm2(p.x / 6.0, p.y / 6.0 + p.z / 6.0, 14, 3, 6);
					// (How much of it's window, so the edge of the pillar's cut clean and not in steps.)
					let open = [(-0.375f32, -0.125f32), (0.125, -0.375), (0.375, 0.125), (-0.125, 0.375)]
						.iter()
						.filter(|(dx, dy)| {
							let (p, over) = s.skin(&c, (x as f32 + 0.5 + dx * 3.0) / w as f32, 1.0 - (y as f32 + 0.5 + dy * 3.0) / h as f32);
							s.is(p, over).0 == Is::Glass
						})
						.count();
					let a = [255, 190, 128, 64, 0][open];
					let col = match what {
						Is::Glass => [0.028, 0.032, 0.040],
						Is::Rubber => [0.012; 3],
						// The card of the doors: grey, a cloth panel let into it.
						_ if p.y < 1.0 && !over => {
							let panel = p.y > 0.62 && p.y < 0.9 && (p.x * 0.9).fract() > 0.06;
							let k = if panel { 0.80 + 0.25 * weave } else { 0.36 + 0.1 * weave };
							let k = if (p.y - 0.62).abs() < 0.004 || (p.y - 0.9).abs() < 0.004 { 0.15 } else { k };
							[0.068 * k, 0.090 * k, 0.122 * k]
						}
						// Pillars and headlining.
						_ => {
							let k = (1.0 + 0.5 * (weave - 0.5)) * (0.8 + 0.4 * big);
							// (Suede on the pillars, black cloth overhead.)
							if over && (2.0..4.4).contains(&p.x) {
								[0.026 * k, 0.027 * k, 0.030 * k]
							} else {
								[0.075 * k, 0.094 * k, 0.120 * k]
							}
						}
					};
					let srgb = |c: f32| (Color::linear_rgb(c, c, c).to_srgba().red.clamp(0.0, 1.0) * 255.0) as u8;
					[srgb(col[0]), srgb(col[1]), srgb(col[2]), a]
				})
				.collect::<Vec<u8>>()
		});
		let mut i = with_mips(w, h, 4, rows.into_iter().flatten().collect(), TextureFormat::Rgba8UnormSrgb);
		i.asset_usage = RenderAssetUsages::RENDER_WORLD;
		mats.add(StandardMaterial {
			base_color_texture: Some(images.add(i)),
			perceptual_roughness: 0.92,
			reflectance: 0.25,
			alpha_mode: AlphaMode::Mask(0.5),
			double_sided: false,
			..default()
		})
	};
	let inner = VAN.shell((320, 220), -0.045, true, (0.085, 0.93)).kept(false);
	// The glass: only where there's a window, seen from outside.
	let glass = VAN.shell((150, 72), -0.012, false, (0.0, 1.0)).kept(false);
	let pane = {
		let s = &VAN;
		let c = s.curve();
		let (w, h) = (1024usize, 512usize);
		let data: Vec<u8> = (0..w * h)
			.flat_map(|k| {
				let (u, v) = (((k % w) as f32 + 0.5) / w as f32, 1.0 - ((k / w) as f32 + 0.5) / h as f32);
				let (p, over) = s.skin(&c, u, v);
				let on = s.is(p, over).0 == Is::Glass;
				[30, 36, 38, if on { 70 } else { 0 }]
			})
			.collect();
		let mut i = with_mips(w, h, 4, data, TextureFormat::Rgba8UnormSrgb);
		i.asset_usage = RenderAssetUsages::RENDER_WORLD;
		mats.add(StandardMaterial {
			base_color_texture: Some(images.add(i)),
			perceptual_roughness: 0.05,
			reflectance: 0.6,
			alpha_mode: AlphaMode::Blend,
			..default()
		})
	};
	Garage {
		cars,
		tractor,
		trailer: meshes.add(trailer().kept(false)),
		plain,
		stop,
		van,
		inner: (meshes.add(inner), lining),
		glass: (meshes.add(glass), pane)
	}
}

pub use super::cabin::*;
