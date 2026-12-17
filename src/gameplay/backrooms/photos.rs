//! Photographed surfaces for the yellow rooms: the chevron wallpaper and the brown
//! loop-pile carpet (`assets/textures/backrooms`). A photo is not a tile, so each is
//! made into one here: its slow lighting falloff (a bright middle, dark corners) is
//! divided out, a regular pattern is cropped to a whole number of repeats so it
//! meets itself at the edges, and a random one (the carpet) is cross-faded with a
//! half-shifted copy of itself near its edges.

use bevy::prelude::*;

/// A photo as sRGB colours 0..1, ready to sample as a tile.
pub struct Photo {
	w:          usize,
	h:          usize,
	px:         Vec<Vec3>,
	/// Mean luminance, for heights relative to it.
	pub mean_l: f32,
	/// Whether it is cross-faded at the edges when sampled (random surfaces).
	blend:      bool
}

pub fn luma(c: Vec3) -> f32 {
	c.dot(Vec3::new(0.299, 0.587, 0.114))
}

impl Photo {
	/// The wallpaper: a regular pattern, cropped to whole repeats.
	pub fn wallpaper() -> Option<Self> {
		Self::decode(include_bytes!("../../../assets/textures/backrooms/wallpaper.jpg"), true)
	}

	/// The carpet: random, cross-faded at the edges.
	pub fn carpet() -> Option<Self> {
		Self::decode(include_bytes!("../../../assets/textures/backrooms/carpet.jpg"), false)
	}

	fn decode(
		bytes: &[u8],
		periodic: bool
	) -> Option<Self> {
		// Bevy decodes a JPEG to 8-bit RGBA.
		let img = Image::from_buffer(
			bytes,
			bevy::image::ImageType::Extension("jpg"),
			bevy::image::CompressedImageFormats::NONE,
			true,
			bevy::image::ImageSampler::Default,
			bevy::asset::RenderAssetUsages::default()
		)
		.ok()?;
		let (w, h) = (img.width() as usize, img.height() as usize);
		let data = img.data.as_ref()?;
		let px: Vec<Vec3> = data
			.chunks_exact(4)
			.map(|p| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 255.0)
			.collect();
		let mut photo = Photo {
			w,
			h,
			px,
			mean_l: 0.5,
			blend: !periodic
		};
		// Flatten over cells of one pattern repeat each (so the pattern itself averages
		// out), or over a coarse grid for a random surface.
		let (cw, ch) = if periodic {
			let (pw, ph) = photo.periods();
			photo.crop(pw, ph);
			(pw, ph)
		} else {
			(w / 8, h / 6)
		};
		photo.flatten(cw.max(8), ch.max(8));
		photo.mean_l = photo.px.iter().map(|&c| luma(c)).sum::<f32>() / photo.px.len() as f32;
		Some(photo)
	}

	/// The pattern's repeat along x and along y, in pixels: the shift that best lines the
	/// picture up with itself (on a quarter-size grey copy), searched over a range that
	/// keeps at least three repeats in the photo.
	fn periods(&self) -> (usize, usize) {
		let s = 4;
		let (gw, gh) = (self.w / s, self.h / s);
		let g: Vec<f32> = (0..gw * gh)
			.map(|i| luma(self.px[(i / gw) * s * self.w + (i % gw) * s]))
			.collect();
		let mean = g.iter().sum::<f32>() / g.len() as f32;
		let g: Vec<f32> = g.iter().map(|v| v - mean).collect();
		let corr = |dx: usize, dy: usize| {
			let (mut sum, mut n) = (0.0, 0usize);
			for y in 0..gh - dy {
				for x in 0..gw - dx {
					sum += g[y * gw + x] * g[(y + dy) * gw + x + dx];
					n += 1;
				}
			}
			sum / n.max(1) as f32
		};
		let best = |len: usize, f: &dyn Fn(usize) -> f32| {
			(len / 24..=len / 3).max_by(|&a, &b| f(a).total_cmp(&f(b))).unwrap_or(len)
		};
		let px = best(gw, &|d| corr(d, 0)) * s;
		let py = best(gh, &|d| corr(0, d)) * s;
		(px, py)
	}

	/// Keep the middle `k * period` pixels each way, choosing the repeat counts that make
	/// the tile closest to square (it is baked into a square texture).
	fn crop(
		&mut self,
		pw: usize,
		ph: usize
	) {
		let (mx, my) = ((self.w / pw).max(1), (self.h / ph).max(1));
		let mut pick = (mx, my);
		let mut err = f32::MAX;
		for kx in 1..=mx {
			for ky in 1..=my {
				let a = (kx * pw) as f32 / (ky * ph) as f32;
				let e = a.ln().abs() - 0.02 * (kx * ky) as f32 / (mx * my) as f32;
				if e < err {
					err = e;
					pick = (kx, ky);
				}
			}
		}
		let (cw, ch) = (pick.0 * pw, pick.1 * ph);
		let (x0, y0) = ((self.w - cw) / 2, (self.h - ch) / 2);
		let mut px = Vec::with_capacity(cw * ch);
		for y in 0..ch {
			px.extend_from_slice(&self.px[(y0 + y) * self.w + x0..(y0 + y) * self.w + x0 + cw]);
		}
		self.px = px;
		self.w = cw;
		self.h = ch;
	}

	/// Divide out the light: each pixel over its smoothed cell average, times the mean.
	fn flatten(
		&mut self,
		cw: usize,
		ch: usize
	) {
		let (nx, ny) = (self.w.div_ceil(cw), self.h.div_ceil(ch));
		let mut cells = vec![Vec3::ZERO; nx * ny];
		let mut count = vec![0usize; nx * ny];
		for y in 0..self.h {
			for x in 0..self.w {
				let i = (y / ch) * nx + x / cw;
				cells[i] += self.px[y * self.w + x];
				count[i] += 1;
			}
		}
		for (c, n) in cells.iter_mut().zip(&count) {
			*c /= (*n).max(1) as f32;
		}
		let mean = cells.iter().copied().sum::<Vec3>() / cells.len() as f32;
		// Bilinear between cell centres (clamped at the borders).
		let cell = |x: isize, y: isize| {
			cells[(y.clamp(0, ny as isize - 1) as usize) * nx + x.clamp(0, nx as isize - 1) as usize]
		};
		for y in 0..self.h {
			let fy = (y as f32 + 0.5) / ch as f32 - 0.5;
			let (iy, ty) = (fy.floor() as isize, fy - fy.floor());
			for x in 0..self.w {
				let fx = (x as f32 + 0.5) / cw as f32 - 0.5;
				let (ix, tx) = (fx.floor() as isize, fx - fx.floor());
				let a = cell(ix, iy).lerp(cell(ix + 1, iy), tx);
				let b = cell(ix, iy + 1).lerp(cell(ix + 1, iy + 1), tx);
				let light = a.lerp(b, ty).max(Vec3::splat(0.02));
				let p = &mut self.px[y * self.w + x];
				*p = (*p / light * mean).clamp(Vec3::ZERO, Vec3::ONE);
			}
		}
	}

	/// Bilinear, wrapping.
	fn raw(
		&self,
		u: f32,
		v: f32
	) -> Vec3 {
		let fx = u.rem_euclid(1.0) * self.w as f32 - 0.5;
		let fy = v.rem_euclid(1.0) * self.h as f32 - 0.5;
		let (x0, y0) = (fx.floor(), fy.floor());
		let (tx, ty) = (fx - x0, fy - y0);
		let at = |x: f32, y: f32| {
			let x = (x as isize).rem_euclid(self.w as isize) as usize;
			let y = (y as isize).rem_euclid(self.h as isize) as usize;
			self.px[y * self.w + x]
		};
		let a = at(x0, y0).lerp(at(x0 + 1.0, y0), tx);
		let b = at(x0, y0 + 1.0).lerp(at(x0 + 1.0, y0 + 1.0), tx);
		a.lerp(b, ty)
	}

	/// The colour at `u, v` of the tile (0..1 each way).
	pub fn at(
		&self,
		u: f32,
		v: f32
	) -> Vec3 {
		if !self.blend {
			return self.raw(u, v);
		}
		// Near an edge, fade to a copy shifted by half (whose own seam is in the middle,
		// where this weight keeps it out).
		let edge = |t: f32| (t.min(1.0 - t) / 0.18).clamp(0.0, 1.0);
		let w = edge(u) * edge(v);
		let w = w * w * (3.0 - 2.0 * w);
		self.raw(u + 0.5, v + 0.5).lerp(self.raw(u, v), w)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_photos_decode_and_tile() {
		let wall = Photo::wallpaper().expect("wallpaper decodes");
		// Seven stripes across the photo: one repeat is about a seventh of its width.
		assert!(wall.w > 300 && wall.h > 300, "cropped to {}x{}", wall.w, wall.h);
		let aspect = wall.w as f32 / wall.h as f32;
		assert!((0.7..1.4).contains(&aspect), "near square, got {aspect}");
		// Opposite edges match: the last column is like the first.
		let edge: f32 = (0..wall.h)
			.map(|y| (luma(wall.px[y * wall.w]) - luma(wall.px[y * wall.w + wall.w - 1])).abs())
			.sum::<f32>()
			/ wall.h as f32;
		assert!(edge < 0.08, "left and right edges differ by {edge}");
		let carpet = Photo::carpet().expect("carpet decodes");
		// Wraps without a jump: either side of the seam is the same picture.
		// Wraps without a jump: across the seam, neighbouring pixels differ no more than
		// they do anywhere else.
		let step = 1.0 / carpet.w as f32;
		let diff = |u: f32| {
			(0..200)
				.map(|i| {
					let v = i as f32 / 200.0;
					(luma(carpet.at(u - step / 2.0, v)) - luma(carpet.at(u + step / 2.0, v))).abs()
				})
				.sum::<f32>()
				/ 200.0
		};
		let (seam, inside) = (diff(1.0), diff(0.37));
		assert!(seam < inside * 1.5 + 0.01, "carpet seam {seam} vs {inside}");
		// The light is flattened: the middle is no brighter than the corners.
		let mid = luma(carpet.raw(0.5, 0.5));
		let corner = luma(carpet.raw(0.05, 0.05));
		assert!((mid - corner).abs() < 0.25, "middle {mid} corner {corner}");
	}
}
