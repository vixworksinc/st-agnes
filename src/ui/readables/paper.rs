//! Paper, procedurally: the sheet under the text. Fibres, age, foxing, a coffee
//! ring, folds, tape, a torn edge. Pure logic over `image_gen::Raster`, seeded.
//! Also the ruled "fake text" used on the small 3D copies (too far away to read).

use super::{
	catalogue::Kind,
	image_gen::{self, fbm, g, Col, Raster, Rnd}
};

/// The base colour of the paper for each kind of thing.
pub fn base_colour(kind: Kind) -> Col {
	match kind {
		Kind::Newspaper => [0.74, 0.71, 0.62],
		Kind::Magazine => [0.82, 0.8, 0.74],
		Kind::Book => [0.86, 0.82, 0.7],
		Kind::Diary | Kind::Letter => [0.9, 0.86, 0.74],
		Kind::Note => [0.93, 0.9, 0.55],
		Kind::Memo => [0.88, 0.9, 0.9],
		Kind::Chart | Kind::Report => [0.9, 0.88, 0.78],
		Kind::Poster => [0.95, 0.92, 0.8],
		Kind::Map => [0.84, 0.8, 0.66],
		Kind::Photo | Kind::Evidence => [0.9, 0.9, 0.88],
		Kind::Polaroid => [0.95, 0.94, 0.9],
		Kind::Xray => [0.1, 0.12, 0.16],
		Kind::Paper => [0.92, 0.9, 0.82]
	}
}

/// The ink the text is in.
pub fn ink_colour(kind: Kind) -> Col {
	match kind {
		Kind::Note | Kind::Diary | Kind::Letter => [0.1, 0.12, 0.38],
		Kind::Newspaper | Kind::Magazine | Kind::Poster => [0.07, 0.06, 0.06],
		Kind::Xray => [0.8, 0.9, 1.0],
		_ => [0.12, 0.11, 0.1]
	}
}

/// A sheet `w` x `h` with age on it. `wear` 0..1 is how much.
pub fn sheet(
	kind: Kind,
	w: usize,
	h: usize,
	seed: u64,
	wear: f32
) -> Raster {
	let base = base_colour(kind);
	let mut r = Raster::new(w, h, base);
	let mut rnd = Rnd::new(seed ^ 0x51ab);
	// Fibres and blotches.
	for y in 0..h {
		for x in 0..w {
			let (fx, fy) = (x as f32, y as f32);
			let fine = fbm(fx * 0.9, fy * 0.9, seed, 2) - 0.5;
			let blot = fbm(fx * 0.04, fy * 0.04, seed ^ 7, 3) - 0.5;
			let k = 1.0 + fine * 0.07 + blot * (0.12 + 0.35 * wear);
			let tint = [1.0, 0.97 - blot * 0.1, 0.9 - blot * 0.25];
			let p = &mut r.px[y * w + x];
			for i in 0..3 {
				p[i] = (p[i] * k * tint[i].min(1.0)).clamp(0.0, 1.0);
			}
		}
	}
	if kind == Kind::Xray {
		return r;
	}
	// Foxing: small brown spots.
	for _ in 0..(wear * 40.0) as usize {
		let (x, y) = (rnd.range(0.0, w as f32), rnd.range(0.0, h as f32));
		r.ellipse(
			x,
			y,
			rnd.range(0.6, 2.2),
			rnd.range(0.6, 2.2),
			[0.45, 0.33, 0.15],
			rnd.range(0.1, 0.4)
		);
	}
	// Water stains: soft darker patches with a harder rim.
	for _ in 0..(1.0 + wear * 2.0) as usize {
		let (x, y, rr) = (
			rnd.range(0.0, w as f32),
			rnd.range(0.0, h as f32),
			rnd.range(w as f32 * 0.08, w as f32 * 0.25)
		);
		r.glow(x, y, rr, [0.5, 0.4, 0.22], 0.35);
		ring(&mut r, x, y, rr * 0.8, 1.2, [0.45, 0.35, 0.18], 0.25, &mut rnd);
	}
	// A coffee ring on some.
	if rnd.f() < 0.35 + wear * 0.3 {
		let rr = (w.min(h) as f32) * rnd.range(0.12, 0.2);
		let (x, y) = (rnd.range(rr, w as f32 - rr), rnd.range(rr, h as f32 - rr));
		ring(&mut r, x, y, rr, 2.0, [0.32, 0.2, 0.1], 0.55, &mut rnd);
		ring(&mut r, x, y, rr * 0.97, 1.0, [0.28, 0.17, 0.08], 0.3, &mut rnd);
	}
	// Folds: a cross, as if folded in four.
	if rnd.f() < 0.6 {
		fold_line(&mut r, true, h as f32 * rnd.range(0.45, 0.55));
		if rnd.f() < 0.7 {
			fold_line(&mut r, false, w as f32 * rnd.range(0.45, 0.55));
		}
	}
	// Tape at a top corner.
	if rnd.f() < 0.4 {
		let left = rnd.f() < 0.5;
		let (cx, cy) = (if left { 4.0 } else { w as f32 - 4.0 }, 3.0);
		let a: f32 = if left { 0.7 } else { -0.7 };
		let pts = [(-9.0, -4.0), (9.0, -4.0), (9.0, 4.0), (-9.0, 4.0)].map(|(x, y): (f32, f32)| {
			(
				cx + x * f32::cos(a) - y * f32::sin(a),
				cy + x * f32::sin(a) + y * f32::cos(a)
			)
		});
		r.polygon(&pts, [0.85, 0.82, 0.6], 0.55);
	}
	// Darkened, ragged edges.
	let edge = 1.5 + wear * 3.0;
	r.shade(move |u, v| {
		let d = u.min(1.0 - u).min(v.min(1.0 - v));
		1.0 - (1.0 - (d * 18.0 / edge).min(1.0)).powi(2) * (0.12 + 0.25 * wear)
	});
	r
}

#[allow(clippy::too_many_arguments)]
fn ring(
	r: &mut Raster,
	cx: f32,
	cy: f32,
	rad: f32,
	thick: f32,
	c: Col,
	a: f32,
	rnd: &mut Rnd
) {
	let steps = (rad * 6.0).max(24.0) as usize;
	let gap = rnd.range(0.0, 6.28);
	for i in 0..steps {
		let t = i as f32 / steps as f32 * 6.2832;
		// The ring is broken where the mug was lifted.
		if ((t - gap).rem_euclid(6.2832)) < 0.5 {
			continue;
		}
		let wob = rad + (t * 3.0 + gap).sin() * rad * 0.03;
		r.blend((cx + t.cos() * wob) as i32, (cy + t.sin() * wob) as i32, c, a);
		if thick > 1.0 {
			r.blend(
				(cx + t.cos() * (wob + 1.0)) as i32,
				(cy + t.sin() * (wob + 1.0)) as i32,
				c,
				a * 0.6
			);
		}
	}
}

fn fold_line(
	r: &mut Raster,
	horizontal: bool,
	at: f32
) {
	let (w, h) = (r.w, r.h);
	let n = if horizontal { w } else { h };
	for i in 0..n {
		for d in -1i32..=1 {
			let (x, y) = if horizontal {
				(i as i32, at as i32 + d)
			} else {
				(at as i32 + d, i as i32)
			};
			let (c, a) = if d == 0 { (g(0.2), 0.16) } else { (g(1.0), 0.1) };
			r.blend(x, y, c, a);
		}
	}
}

/// Lines of fake script on a sheet: grey bars of random length, standing in for
/// text too small to read from the floor. `lines` of them from `top` down.
pub fn fake_text(
	r: &mut Raster,
	kind: Kind,
	seed: u64,
	margin: f32,
	top: f32,
	lines: usize
) {
	let mut rnd = Rnd::new(seed ^ 0x7e47);
	let ink = ink_colour(kind);
	let (w, h) = (r.w as f32, r.h as f32);
	let step = ((h - top - margin) / lines.max(1) as f32).clamp(3.0, 9.0);
	for i in 0..lines {
		let y = top + i as f32 * step;
		if y > h - margin {
			break;
		}
		let mut x = margin;
		while x < w - margin - 4.0 {
			let word = rnd.range(3.0, 14.0).min(w - margin - x);
			r.rect(x, y, x + word, y + (step * 0.34).max(1.0), ink);
			// Soften: ink is never solid on old paper.
			x += word + rnd.range(2.0, 4.0);
		}
		if rnd.f() < 0.2 {
			// A short last line of a paragraph.
			continue;
		}
	}
}

/// A headline strip for newspapers and posters.
pub fn headline(
	r: &mut Raster,
	kind: Kind,
	seed: u64
) {
	let mut rnd = Rnd::new(seed ^ 0xbead);
	let (w, _h) = (r.w as f32, r.h as f32);
	let ink = ink_colour(kind);
	r.rect(4.0, 5.0, w - 4.0, 7.0, ink);
	let mut x = 8.0;
	while x < w - 14.0 {
		let wd = rnd.range(8.0, 22.0).min(w - 8.0 - x);
		r.rect(x, 10.0, x + wd, 17.0, ink);
		x += wd + 4.0;
	}
	r.rect(4.0, 20.0, w - 4.0, 21.0, ink);
}

/// A finished texture for the small 3D copy of an item: the paper, a headline or a
/// picture, some fake text.
pub fn object_texture(
	kind: Kind,
	image: Option<&str>,
	w: usize,
	h: usize,
	seed: u64
) -> Raster {
	let wear = 0.35 + (seed % 7) as f32 * 0.07;
	let mut r = sheet(kind, w, h, seed, wear.min(0.9));
	match kind {
		Kind::Photo | Kind::Evidence | Kind::Polaroid | Kind::Xray | Kind::Map => {
			if let Some(img) = image {
				// Border (a white frame, a polaroid's thick chin).
				let (bx, by, bb) = if kind == Kind::Polaroid {
					(5.0, 5.0, h as f32 * 0.25)
				} else {
					(3.0, 3.0, 3.0)
				};
				let (iw, ih) = ((w as f32 - bx * 2.0) as usize, (h as f32 - by - bb) as usize);
				let pic = image_gen::render_sized(img, iw.max(8), ih.max(8));
				for y in 0..pic.h {
					for x in 0..pic.w {
						let p = pic.get(x, y);
						r.blend(bx as i32 + x as i32, by as i32 + y as i32, p, 1.0);
					}
				}
			}
		}
		Kind::Newspaper | Kind::Magazine => {
			headline(&mut r, kind, seed);
			fake_text(&mut r, kind, seed, 6.0, 26.0, 14);
			if let Some(img) = image {
				let pic = image_gen::render_sized(img, w / 2 - 6, h / 4);
				for y in 0..pic.h {
					for x in 0..pic.w {
						r.blend(6 + x as i32, 28 + y as i32, pic.get(x, y), 1.0);
					}
				}
			}
		}
		Kind::Book => {
			fake_text(&mut r, kind, seed, 8.0, 10.0, 12);
		}
		Kind::Poster => {
			headline(&mut r, kind, seed);
			if let Some(img) = image {
				let pic = image_gen::render_sized(img, w - 24, h / 2 - 4);
				for y in 0..pic.h {
					for x in 0..pic.w {
						r.blend(12 + x as i32, 24 + y as i32, pic.get(x, y), 1.0);
					}
				}
			}
			fake_text(&mut r, kind, seed, 8.0, h as f32 * 0.62, 6);
		}
		_ => {
			fake_text(&mut r, kind, seed, 6.0, 8.0, 14);
			if let Some(img) = image {
				let pic = image_gen::render_sized(img, w / 2, h / 4);
				for y in 0..pic.h {
					for x in 0..pic.w {
						r.blend(
							(w / 4) as i32 + x as i32,
							(h * 2 / 3) as i32 + y as i32,
							pic.get(x, y),
							1.0
						);
					}
				}
			}
		}
	}
	r
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sheets_are_deterministic_and_sized() {
		let a = sheet(Kind::Memo, 80, 100, 5, 0.5);
		let b = sheet(Kind::Memo, 80, 100, 5, 0.5);
		let c = sheet(Kind::Memo, 80, 100, 6, 0.5);
		assert_eq!(a.to_rgba(), b.to_rgba());
		assert_ne!(a.to_rgba(), c.to_rgba());
		assert_eq!((a.w, a.h), (80, 100));
	}

	#[test]
	fn paper_catches_light() {
		// The paper must be pale enough to pick out in the torch beam.
		let r = sheet(Kind::Paper, 64, 64, 3, 0.6);
		let mean: f32 = (0..64)
			.flat_map(|y| (0..64).map(move |x| (x, y)))
			.map(|(x, y)| r.lum(x, y))
			.sum::<f32>()
			/ 4096.0;
		assert!(mean > 0.55, "paper too dark: {mean}");
	}

	#[test]
	fn object_textures_build_for_every_kind() {
		for k in [
			Kind::Paper,
			Kind::Newspaper,
			Kind::Book,
			Kind::Photo,
			Kind::Polaroid,
			Kind::Poster,
			Kind::Xray,
			Kind::Map,
			Kind::Note
		] {
			let t = object_texture(k, Some("corridor"), 96, 128, 11);
			assert_eq!(t.to_rgba().len(), 96 * 128 * 4);
		}
	}
}
