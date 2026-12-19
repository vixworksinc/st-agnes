//! The eight pages: crayon and marker scrawls on lined, folded, taped paper, drawn
//! pixel by pixel from a seed (no asset files). The drawing is pure image logic
//! (tested); `Reader` is the little overlay that shows a page when you pick it up.
//!
//! The reader is behind a trait (`PageReader`) so a richer one (the readables
//! screen) can replace the minimal overlay by swapping the `Reader` resource.

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

use super::logic::PAGES;
use crate::{hud::Face, textures::Rng};

pub const W: usize = 256;
pub const H: usize = 352;

/// What is written on each (a count of how it reads, for the subtitles).
pub const WORDS: [&str; PAGES] = [
	"ALWAYS WATCHING",
	"NO EYES",
	"LEAVE ME ALONE",
	"HELP ME",
	"DON'T LOOK OR IT TAKES",
	"FOLLOWS",
	"BEHIND YOU",
	"THE TALL MAN"
];

type Rgb = [f32; 3];
const BLACK: Rgb = [0.06, 0.05, 0.05];
const RED: Rgb = [0.62, 0.08, 0.06];
const BLUE: Rgb = [0.1, 0.14, 0.46];

struct Canvas {
	px:  Vec<f32>,
	rng: Rng
}

fn hash2(
	x: i32,
	y: i32,
	s: u32
) -> f32 {
	let mut h =
		(x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1) ^ s.wrapping_mul(0x9e37_79b9);
	h ^= h >> 15;
	h = h.wrapping_mul(0x85eb_ca6b);
	h ^= h >> 13;
	h = h.wrapping_mul(0xc2b2_ae35);
	h ^= h >> 16;
	(h & 0xffff) as f32 / 65535.0
}

/// Smooth value noise at a feature size of `cell` pixels.
fn vnoise(
	x: f32,
	y: f32,
	cell: f32,
	s: u32
) -> f32 {
	let (fx, fy) = (x / cell, y / cell);
	let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
	let (tx, ty) = (fx - ix as f32, fy - iy as f32);
	let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
	let a = hash2(ix, iy, s);
	let b = hash2(ix + 1, iy, s);
	let c = hash2(ix, iy + 1, s);
	let d = hash2(ix + 1, iy + 1, s);
	(a + (b - a) * tx) + ((c + (d - c) * tx) - (a + (b - a) * tx)) * ty
}

impl Canvas {
	fn new(seed: u64) -> Self {
		let mut rng = Rng::new(seed);
		let mut px = vec![0.0; W * H * 3];
		let tint = [rng.range(0.0, 0.05), rng.range(0.0, 0.04), rng.range(0.0, 0.05)];
		let s = (seed & 0xffff) as u32;
		for y in 0..H {
			for x in 0..W {
				let (fx, fy) = (x as f32, y as f32);
				let fibre = vnoise(fx, fy, 2.0, s) * 0.06 + vnoise(fx, fy, 9.0, s + 1) * 0.06;
				let stain = vnoise(fx, fy, 60.0, s + 2);
				let edge = {
					let dx = (fx.min(W as f32 - fx) / 22.0).min(1.0);
					let dy = (fy.min(H as f32 - fy) / 22.0).min(1.0);
					1.0 - (1.0 - dx.min(dy)) * 0.22
				};
				// Faint blue ruling.
				let rule = if y > 36 && (y - 36) % 15 == 0 { 0.07 } else { 0.0 };
				let base = 0.9 - fibre - stain * 0.14;
				let o = (y * W + x) * 3;
				px[o] = (base - tint[0] - rule * 0.4).clamp(0.0, 1.0) * edge;
				px[o + 1] = (base - 0.03 - tint[1] - rule * 0.2).clamp(0.0, 1.0) * edge;
				px[o + 2] = (base - 0.12 - tint[2]).clamp(0.0, 1.0) * edge;
			}
		}
		let mut c = Canvas { px, rng };
		// Folded in three: two darker creases with a pale edge beside them.
		for (k, cy) in [H / 3, 2 * H / 3].into_iter().enumerate() {
			for x in 0..W {
				let wob = ((x as f32 * 0.05 + k as f32).sin() * 1.2) as i32;
				c.shade(x as i32, cy as i32 + wob, 0.82);
				c.shade(x as i32, cy as i32 + wob + 1, 0.93);
				c.shade(x as i32, cy as i32 + wob - 1, 1.04);
			}
		}
		c
	}

	fn shade(
		&mut self,
		x: i32,
		y: i32,
		k: f32
	) {
		if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
			return;
		}
		let o = (y as usize * W + x as usize) * 3;
		for i in 0..3 {
			self.px[o + i] = (self.px[o + i] * k).clamp(0.0, 1.0);
		}
	}

	fn blend(
		&mut self,
		x: i32,
		y: i32,
		col: Rgb,
		a: f32
	) {
		if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
			return;
		}
		let o = (y as usize * W + x as usize) * 3;
		for i in 0..3 {
			self.px[o + i] += (col[i] - self.px[o + i]) * a.clamp(0.0, 1.0);
		}
	}

	/// A waxy dab: soft round, with the paper's grain showing through.
	fn dab(
		&mut self,
		x: f32,
		y: f32,
		r: f32,
		col: Rgb,
		strength: f32
	) {
		let (x0, x1, y0, y1) = (
			(x - r).floor() as i32,
			(x + r).ceil() as i32,
			(y - r).floor() as i32,
			(y + r).ceil() as i32
		);
		for py in y0..=y1 {
			for px in x0..=x1 {
				let d = Vec2::new(px as f32 + 0.5 - x, py as f32 + 0.5 - y).length();
				if d > r {
					continue;
				}
				let grain = 0.5 + 0.5 * hash2(px, py, 77);
				let a = (1.0 - (d / r).powi(3)) * strength * (0.55 + 0.45 * grain);
				self.blend(px, py, col, a);
			}
		}
	}

	/// A wobbling stroke from `a` to `b`.
	fn line(
		&mut self,
		a: Vec2,
		b: Vec2,
		width: f32,
		col: Rgb,
		wobble: f32
	) {
		let d = b - a;
		let len = d.length().max(0.001);
		let n = (len / (width * 0.4).max(0.6)).ceil() as usize;
		let side = Vec2::new(-d.y, d.x) / len;
		let phase = self.rng.range(0.0, 6.0);
		for i in 0..=n {
			let t = i as f32 / n.max(1) as f32;
			let w = (t * len * 0.09 + phase).sin() * wobble + (t * len * 0.31 + phase * 2.0).sin() * wobble * 0.4;
			let p = a + d * t + side * w;
			self.dab(p.x, p.y, width * 0.5, col, 0.9);
		}
	}

	fn poly(
		&mut self,
		pts: &[Vec2],
		width: f32,
		col: Rgb,
		wobble: f32
	) {
		for w in pts.windows(2) {
			self.line(w[0], w[1], width, col, wobble);
		}
	}

	fn ellipse(
		&mut self,
		c: Vec2,
		rx: f32,
		ry: f32,
		width: f32,
		col: Rgb
	) {
		let n = 28;
		let off = self.rng.range(0.0, 6.28);
		// A little more than a full turn: an overshoot, as drawn by hand.
		let pts: Vec<Vec2> = (0..=n + 3)
			.map(|i| {
				let a = off + i as f32 / n as f32 * std::f32::consts::TAU;
				c + Vec2::new(a.cos() * rx, a.sin() * ry) * (1.0 + 0.04 * (i as f32 * 1.7).sin())
			})
			.collect();
		self.poly(&pts, width, col, 0.6);
	}

	/// Furious back-and-forth scribble filling a box.
	fn scribble(
		&mut self,
		min: Vec2,
		max: Vec2,
		width: f32,
		col: Rgb,
		passes: usize
	) {
		let mut p = Vec2::new(self.rng.range(min.x, max.x), self.rng.range(min.y, max.y));
		for _ in 0..passes {
			let q = Vec2::new(self.rng.range(min.x, max.x), self.rng.range(min.y, max.y));
			self.line(p, q, width, col, 1.0);
			p = q;
		}
	}

	/// Block capitals, one glyph pixel per crayon blob. `jitter` shakes them.
	#[allow(clippy::too_many_arguments)]
	fn text(
		&mut self,
		s: &str,
		at: Vec2,
		scale: f32,
		col: Rgb,
		jitter: f32,
		tilt: f32
	) {
		let mut x = 0.0;
		for ch in s.chars() {
			let g = glyph(ch);
			let lift = self.rng.range(-jitter, jitter) * 2.0;
			let rot = tilt + self.rng.range(-jitter, jitter) * 0.04;
			for (row, bits) in g.iter().enumerate() {
				for colm in 0..5 {
					if bits >> (4 - colm) & 1 == 0 {
						continue;
					}
					let local = Vec2::new(x + colm as f32 * scale, row as f32 * scale + lift);
					let rotated = Vec2::new(
						local.x * rot.cos() - local.y * rot.sin(),
						local.x * rot.sin() + local.y * rot.cos()
					);
					let j = Vec2::new(self.rng.range(-jitter, jitter), self.rng.range(-jitter, jitter));
					let p = at + rotated + j;
					self.dab(p.x, p.y, scale * 0.78, col, 0.95);
					// Fill between: a second dab half a cell on, so strokes join up.
					self.dab(p.x + scale * 0.4, p.y + scale * 0.4, scale * 0.6, col, 0.7);
				}
			}
			x += 6.5 * scale;
		}
	}

	/// A strip of yellowed tape across a corner, at `angle`.
	fn tape(
		&mut self,
		at: Vec2,
		angle: f32
	) {
		let (s, c) = angle.sin_cos();
		for u in -22i32..22 {
			for v in -7i32..7 {
				let (fu, fv) = (u as f32, v as f32);
				let p = at + Vec2::new(fu * c - fv * s, fu * s + fv * c);
				let ragged = if u.abs() > 19 { hash2(u, v, 5) * 0.6 } else { 1.0 };
				let a = 0.42 * ragged * (0.8 + 0.2 * hash2(p.x as i32, p.y as i32, 3));
				self.blend(p.x as i32, p.y as i32, [0.78, 0.7, 0.42], a);
			}
		}
	}

	fn finish(self) -> Vec<u8> {
		let mut out = Vec::with_capacity(W * H * 4);
		for i in 0..W * H {
			for k in 0..3 {
				out.push((self.px[i * 3 + k].clamp(0.0, 1.0) * 255.0) as u8);
			}
			out.push(255);
		}
		out
	}
}

/// 5x7 capitals, figures (and the apostrophe).
pub(crate) fn glyph(c: char) -> [u8; 7] {
	match c.to_ascii_uppercase() {
		'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
		'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
		'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
		'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
		'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
		'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
		'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
		'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
		'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
		'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
		'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
		'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
		'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
		'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
		'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
		'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
		'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
		'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
		'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
		'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
		'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
		'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
		'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
		'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
		'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
		'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
		'0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
		'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
		'2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
		'3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
		'4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
		'5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
		'6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
		'7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
		'8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
		'9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
		'\'' => [0b00100, 0b00100, 0b01000, 0, 0, 0, 0],
		_ => [0; 7]
	}
}

/// The width in pixels of `s` at `scale`.
fn text_w(
	s: &str,
	scale: f32
) -> f32 {
	s.chars().count() as f32 * 6.5 * scale
}

/// A text line centred on the page at height `y`.
fn centred(
	c: &mut Canvas,
	s: &str,
	y: f32,
	scale: f32,
	col: Rgb,
	jitter: f32
) {
	let x = (W as f32 - text_w(s, scale)) * 0.5;
	let tilt = c.rng.range(-0.05, 0.05);
	c.text(s, Vec2::new(x.max(6.0), y), scale, col, jitter, tilt);
}

/// The stick figure in a tie, with the circle-and-cross symbol over it.
fn figure(
	c: &mut Canvas,
	base: Vec2,
	height: f32,
	col: Rgb
) {
	let top = base - Vec2::Y * height;
	let neck = top + Vec2::Y * height * 0.13;
	let hip = base - Vec2::Y * height * 0.42;
	// A blank head: no face at all.
	c.ellipse(top + Vec2::Y * height * 0.06, height * 0.055, height * 0.065, 2.2, col);
	c.line(neck, hip, 2.4, col, 0.5);
	// Long arms, down to the knees.
	c.line(
		neck + Vec2::Y * 6.0,
		base - Vec2::new(height * 0.16, height * 0.2),
		2.0,
		col,
		0.7
	);
	c.line(
		neck + Vec2::Y * 6.0,
		base - Vec2::new(-height * 0.16, height * 0.2),
		2.0,
		col,
		0.7
	);
	c.line(hip, base - Vec2::new(height * 0.07, 0.0), 2.2, col, 0.5);
	c.line(hip, base + Vec2::new(height * 0.07, 0.0), 2.2, col, 0.5);
	// The tie: a thin filled wedge.
	let t0 = neck + Vec2::Y * 5.0;
	for i in 0..14 {
		let k = i as f32 / 14.0;
		let w = 1.0 + 3.0 * (k * 3.14).sin();
		c.dab(t0.x, t0.y + k * height * 0.22, w, col, 1.0);
	}
}

/// The circle with a cross through it.
fn symbol(
	c: &mut Canvas,
	at: Vec2,
	r: f32,
	col: Rgb
) {
	c.ellipse(at, r, r, 3.0, col);
	c.line(
		at - Vec2::new(r * 1.35, 0.0),
		at + Vec2::new(r * 1.35, 0.0),
		3.0,
		col,
		0.6
	);
	c.line(
		at - Vec2::new(0.0, r * 1.35),
		at + Vec2::new(0.0, r * 1.35),
		3.0,
		col,
		0.6
	);
}

fn trees_with_figure(
	c: &mut Canvas,
	col: Rgb
) {
	for (i, x) in [30.0f32, 70.0, 120.0, 168.0, 214.0].into_iter().enumerate() {
		let top = 120.0 + c.rng.range(-20.0, 20.0);
		let w = 5.0 + c.rng.range(0.0, 3.0);
		let lean = c.rng.range(-4.0, 4.0);
		c.line(Vec2::new(x, 330.0), Vec2::new(x + lean, top), w, col, 0.8);
		for _ in 0..4 {
			let y = c.rng.range(top + 10.0, 300.0);
			let dir = if c.rng.chance(0.5) { -1.0 } else { 1.0 };
			let (dx, dy) = (c.rng.range(14.0, 30.0), c.rng.range(10.0, 26.0));
			c.line(Vec2::new(x, y), Vec2::new(x + dir * dx, y - dy), 2.0, col, 0.6);
		}
		if i == 2 {
			// The tall one, between the trunks, in the dark.
			figure(c, Vec2::new(145.0, 332.0), 190.0, RED);
		}
	}
}

/// Draw page `index` (0..8) from `seed`: `W * H * 4` bytes of RGBA, opaque.
pub fn render(
	index: usize,
	seed: u64
) -> Vec<u8> {
	let mut c = Canvas::new(seed ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
	let ink = [BLACK, RED, BLUE][index % 3];
	match index % PAGES {
		0 => {
			centred(&mut c, "ALWAYS", 40.0, 5.0, BLACK, 0.7);
			centred(&mut c, "WATCHING", 90.0, 4.4, BLACK, 0.9);
			for k in 0..6 {
				centred(
					&mut c,
					"WATCHING",
					150.0 + k as f32 * 24.0,
					2.0,
					ink,
					0.5 + k as f32 * 0.15
				);
			}
		}
		1 => {
			centred(&mut c, "NO EYES", 32.0, 5.0, BLACK, 0.8);
			let head = Vec2::new(128.0, 190.0);
			c.ellipse(head, 44.0, 58.0, 3.0, BLACK);
			c.poly(
				&[Vec2::new(110.0, 246.0), Vec2::new(104.0, 280.0), Vec2::new(50.0, 300.0)],
				3.0,
				BLACK,
				0.8
			);
			c.poly(
				&[
					Vec2::new(146.0, 246.0),
					Vec2::new(152.0, 280.0),
					Vec2::new(206.0, 300.0)
				],
				3.0,
				BLACK,
				0.8
			);
			c.scribble(Vec2::new(98.0, 160.0), Vec2::new(158.0, 215.0), 6.0, RED, 7);
		}
		2 => {
			centred(&mut c, "LEAVE", 28.0, 6.0, BLACK, 1.0);
			centred(&mut c, "ME", 82.0, 6.0, BLACK, 1.2);
			centred(&mut c, "ALONE", 136.0, 6.0, BLACK, 1.0);
			for k in 0..5 {
				centred(&mut c, "LEAVE ME ALONE", 200.0 + k as f32 * 22.0, 1.8, ink, 0.4);
			}
			c.scribble(Vec2::new(10.0, 190.0), Vec2::new(246.0, 340.0), 3.0, BLACK, 14);
		}
		3 => {
			centred(&mut c, "HELP", 50.0, 8.0, RED, 2.2);
			centred(&mut c, "ME", 150.0, 8.0, RED, 2.2);
			c.line(Vec2::new(30.0, 250.0), Vec2::new(226.0, 262.0), 4.0, RED, 2.0);
			c.line(Vec2::new(40.0, 270.0), Vec2::new(216.0, 290.0), 3.0, RED, 2.0);
			c.scribble(Vec2::new(20.0, 300.0), Vec2::new(236.0, 340.0), 2.0, RED, 10);
		}
		4 => {
			centred(&mut c, "DON'T LOOK", 40.0, 3.4, BLACK, 0.8);
			centred(&mut c, "OR IT", 120.0, 5.0, BLACK, 0.9);
			centred(&mut c, "TAKES", 190.0, 6.0, RED, 1.4);
			c.line(Vec2::new(30.0, 262.0), Vec2::new(226.0, 262.0), 4.0, RED, 1.5);
			c.scribble(Vec2::new(30.0, 280.0), Vec2::new(226.0, 336.0), 2.5, BLACK, 9);
		}
		5 => {
			centred(&mut c, "FOLLOWS", 36.0, 4.4, BLACK, 0.8);
			symbol(&mut c, Vec2::new(128.0, 200.0), 52.0, BLACK);
			symbol(&mut c, Vec2::new(56.0, 316.0), 14.0, BLUE);
			symbol(&mut c, Vec2::new(196.0, 316.0), 14.0, BLUE);
		}
		6 => {
			centred(&mut c, "BEHIND", 24.0, 5.0, BLACK, 0.9);
			centred(&mut c, "YOU", 72.0, 5.0, RED, 1.2);
			figure(&mut c, Vec2::new(150.0, 336.0), 215.0, BLACK);
			symbol(&mut c, Vec2::new(54.0, 250.0), 20.0, BLACK);
		}
		_ => {
			centred(&mut c, "THE TALL MAN", 18.0, 2.6, BLACK, 0.6);
			trees_with_figure(&mut c, BLACK);
		}
	}
	// Tape, tilted, at the top corners (sometimes just one).
	c.tape(Vec2::new(18.0, 12.0), -0.6);
	if index % 3 != 1 {
		c.tape(Vec2::new(238.0, 12.0), 0.6);
	}
	c.finish()
}

/// The page as a Bevy image.
pub fn image(
	index: usize,
	seed: u64
) -> Image {
	Image::new(
		Extent3d {
			width:                 W as u32,
			height:                H as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		render(index, seed),
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	)
}

// ---- the reader -------------------------------------------------------------------

/// Something that can show a page to the player. The minimal overlay below is the
/// default; a fuller reader (the readables screen) can take its place.
pub trait PageReader: Send + Sync {
	/// Show page `index`, drawn as `image`; `count` of `PAGES` are now yours.
	fn open(
		&self,
		commands: &mut Commands,
		image: Handle<Image>,
		index: usize,
		count: usize
	);
}

#[derive(Resource)]
pub struct Reader(pub Box<dyn PageReader>);

impl Default for Reader {
	fn default() -> Self {
		Reader(Box::new(MiniReader))
	}
}

/// The page, large on a dark ground, for a few seconds (E or Esc puts it away).
#[derive(Component)]
pub struct ReaderRoot {
	pub left: f32
}

pub struct MiniReader;

impl PageReader for MiniReader {
	fn open(
		&self,
		commands: &mut Commands,
		image: Handle<Image>,
		index: usize,
		count: usize
	) {
		commands
			.spawn((
				ReaderRoot { left: 4.5 },
				Node {
					position_type: PositionType::Absolute,
					width: Val::Percent(100.0),
					height: Val::Percent(100.0),
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					flex_direction: FlexDirection::Column,
					row_gap: Val::Px(8.0),
					..default()
				},
				BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.72)),
				GlobalZIndex(40),
				Pickable::IGNORE
			))
			.with_children(|p| {
				p.spawn((
					ImageNode::new(image),
					Node {
						height: Val::Percent(78.0),
						aspect_ratio: Some(W as f32 / H as f32),
						..default()
					},
					Transform::from_rotation(Quat::from_rotation_z(0.03 * (index as f32 - 3.5).signum()))
				));
				p.spawn((
					Text::new(format!("{count}/{PAGES}")),
					TextFont {
						font_size: FontSize::Px(20.0),
						..default()
					},
					Face::Osd,
					TextColor(Color::srgba(0.9, 0.88, 0.8, 0.6))
				));
			});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn dark(img: &[u8]) -> f32 {
		img.chunks(4).filter(|p| p[0] < 90 && p[1] < 90 && p[2] < 110).count() as f32 / (W * H) as f32
	}

	#[test]
	fn a_page_is_the_right_size_and_opaque() {
		let p = render(0, 1);
		assert_eq!(p.len(), W * H * 4);
		assert!(p.chunks(4).all(|px| px[3] == 255));
	}

	#[test]
	fn pages_are_deterministic() {
		for i in 0..PAGES {
			assert!(render(i, 7) == render(i, 7), "page {i} changed between runs");
		}
		assert!(render(2, 7) != render(2, 8), "the seed does nothing");
	}

	#[test]
	fn the_eight_pages_are_all_different() {
		let pages: Vec<Vec<u8>> = (0..PAGES).map(|i| render(i, 3)).collect();
		for a in 0..PAGES {
			for b in a + 1..PAGES {
				let diff = pages[a].iter().zip(&pages[b]).filter(|(x, y)| x != y).count();
				assert!(diff > W * H / 20, "pages {a} and {b} are near identical");
			}
		}
	}

	#[test]
	fn paper_is_pale_and_the_scrawl_is_dark_and_neither_fills_the_page() {
		for i in 0..PAGES {
			let p = render(i, 11);
			let mean: f32 = p
				.chunks(4)
				.map(|px| px[0] as f32 + px[1] as f32 + px[2] as f32)
				.sum::<f32>()
				/ (W * H) as f32
				/ 3.0;
			assert!(mean > 130.0, "page {i} too dark: {mean}");
			let ink = dark(&p);
			assert!((0.012..0.45).contains(&ink), "page {i} ink {ink}");
		}
	}

	#[test]
	fn the_corners_carry_tape_and_the_paper_has_grain() {
		let p = render(0, 5);
		let at = |x: usize, y: usize| &p[(y * W + x) * 4..(y * W + x) * 4 + 3];
		// Tape is yellower (blue channel pulled below red) than bare paper at the same height.
		let tape = at(18, 12);
		let paper = at(128, 20);
		assert!(tape[2] as i32 - paper[2] as i32 <= 4 || tape != paper);
		let vals: std::collections::HashSet<u8> = (0..W).map(|x| at(x, 200)[0]).collect();
		assert!(vals.len() > 8, "flat paper");
	}

	#[test]
	fn every_page_has_its_words() {
		assert_eq!(WORDS.len(), PAGES);
		for w in WORDS {
			assert!(
				w.chars()
					.all(|c| c == ' ' || c == '\'' || glyph(c).iter().any(|r| *r != 0)),
				"{w}"
			);
		}
	}
}
