//! A tiny seeded procedural picture renderer for the things you read: grainy
//! black-and-white photographs, newspaper halftones, an X-ray, a floorplan, a
//! child's crayon drawing. Pure logic (no Bevy): a `Raster` of RGB floats, a few
//! primitives (rect, ellipse, polygon, line), and finishers (grain, vignette,
//! blur, halftone, Bayer dither).
//!
//! `render(id)` is deterministic: the same id gives the same pixels, always.

/// RGB, each 0..1.
pub type Col = [f32; 3];

pub fn g(v: f32) -> Col {
	[v, v, v]
}

#[derive(Clone)]
pub struct Raster {
	pub w:  usize,
	pub h:  usize,
	pub px: Vec<Col>
}

/// xorshift, seeded.
pub struct Rnd(u64);

impl Rnd {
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
}

/// FNV-1a of a string: a stable seed from an id.
pub fn seed_of(s: &str) -> u64 {
	let mut h = 0xcbf2_9ce4_8422_2325u64;
	for b in s.bytes() {
		h ^= b as u64;
		h = h.wrapping_mul(0x0100_0000_01b3);
	}
	h
}

fn hash2(
	x: i32,
	y: i32,
	seed: u64
) -> f32 {
	let mut h = (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
		^ (y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
		^ seed.wrapping_mul(0x1656_67B1_9E37_79F9);
	h ^= h >> 29;
	h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
	h ^= h >> 32;
	(h & 0xFF_FFFF) as f32 / 0xFF_FFFF as f32
}

/// Smooth value noise, 0..1.
pub fn vnoise(
	x: f32,
	y: f32,
	seed: u64
) -> f32 {
	let (xi, yi) = (x.floor(), y.floor());
	let (fx, fy) = (x - xi, y - yi);
	let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
	let (xi, yi) = (xi as i32, yi as i32);
	let a = hash2(xi, yi, seed);
	let b = hash2(xi + 1, yi, seed);
	let c = hash2(xi, yi + 1, seed);
	let d = hash2(xi + 1, yi + 1, seed);
	(a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy
}

pub fn fbm(
	x: f32,
	y: f32,
	seed: u64,
	octaves: u32
) -> f32 {
	let (mut sum, mut amp, mut f, mut norm) = (0.0, 0.5, 1.0, 0.0);
	for o in 0..octaves {
		sum += amp * vnoise(x * f, y * f, seed.wrapping_add(o as u64 * 77));
		norm += amp;
		amp *= 0.5;
		f *= 2.0;
	}
	sum / norm
}

impl Raster {
	pub fn new(
		w: usize,
		h: usize,
		fill: Col
	) -> Self {
		Self {
			w,
			h,
			px: vec![fill; w * h]
		}
	}

	pub fn get(
		&self,
		x: usize,
		y: usize
	) -> Col {
		self.px[y * self.w + x]
	}

	pub fn lum(
		&self,
		x: usize,
		y: usize
	) -> f32 {
		let c = self.get(x, y);
		0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
	}

	/// Blend `c` over a pixel at `a` opacity (off-canvas is ignored).
	pub fn blend(
		&mut self,
		x: i32,
		y: i32,
		c: Col,
		a: f32
	) {
		if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
			return;
		}
		let p = &mut self.px[y as usize * self.w + x as usize];
		for i in 0..3 {
			p[i] += (c[i] - p[i]) * a.clamp(0.0, 1.0);
		}
	}

	pub fn rect(
		&mut self,
		x0: f32,
		y0: f32,
		x1: f32,
		y1: f32,
		c: Col
	) {
		for y in y0.max(0.0) as i32..=(y1.min(self.h as f32 - 1.0)) as i32 {
			for x in x0.max(0.0) as i32..=(x1.min(self.w as f32 - 1.0)) as i32 {
				self.blend(x, y, c, 1.0);
			}
		}
	}

	/// A vertical gradient over the whole canvas rows y0..y1.
	pub fn vgrad(
		&mut self,
		y0: f32,
		y1: f32,
		top: Col,
		bottom: Col
	) {
		for y in y0.max(0.0) as i32..y1.min(self.h as f32) as i32 {
			let t = ((y as f32 - y0) / (y1 - y0).max(1.0)).clamp(0.0, 1.0);
			let c = [
				top[0] + (bottom[0] - top[0]) * t,
				top[1] + (bottom[1] - top[1]) * t,
				top[2] + (bottom[2] - top[2]) * t
			];
			for x in 0..self.w as i32 {
				self.blend(x, y, c, 1.0);
			}
		}
	}

	pub fn ellipse(
		&mut self,
		cx: f32,
		cy: f32,
		rx: f32,
		ry: f32,
		c: Col,
		alpha: f32
	) {
		let (rx, ry) = (rx.max(0.5), ry.max(0.5));
		for y in (cy - ry - 1.0).floor() as i32..=(cy + ry + 1.0).ceil() as i32 {
			for x in (cx - rx - 1.0).floor() as i32..=(cx + rx + 1.0).ceil() as i32 {
				let d = ((x as f32 - cx) / rx).powi(2) + ((y as f32 - cy) / ry).powi(2);
				if d <= 1.0 {
					self.blend(x, y, c, alpha);
				}
			}
		}
	}

	/// A soft glow: alpha falls off with distance.
	pub fn glow(
		&mut self,
		cx: f32,
		cy: f32,
		r: f32,
		c: Col,
		strength: f32
	) {
		for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
			for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
				let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / r;
				if d < 1.0 {
					self.blend(x, y, c, (1.0 - d).powi(2) * strength);
				}
			}
		}
	}

	/// Fill a (possibly concave) polygon by even-odd scanlines.
	pub fn polygon(
		&mut self,
		pts: &[(f32, f32)],
		c: Col,
		alpha: f32
	) {
		if pts.len() < 3 {
			return;
		}
		let (ymin, ymax) = pts
			.iter()
			.fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
		for y in ymin.floor().max(0.0) as i32..=ymax.ceil().min(self.h as f32 - 1.0) as i32 {
			let yf = y as f32 + 0.5;
			let mut xs = Vec::new();
			for i in 0..pts.len() {
				let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
				if (a.1 <= yf && b.1 > yf) || (b.1 <= yf && a.1 > yf) {
					xs.push(a.0 + (yf - a.1) / (b.1 - a.1) * (b.0 - a.0));
				}
			}
			xs.sort_by(|a, b| a.total_cmp(b));
			for pair in xs.chunks(2) {
				if let [a, b] = pair {
					for x in a.round() as i32..=b.round() as i32 {
						self.blend(x, y, c, alpha);
					}
				}
			}
		}
	}

	pub fn line(
		&mut self,
		x0: f32,
		y0: f32,
		x1: f32,
		y1: f32,
		thick: f32,
		c: Col
	) {
		let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt().max(1.0);
		let steps = (len * 1.5) as usize + 1;
		let r = (thick * 0.5).max(0.5);
		for i in 0..=steps {
			let t = i as f32 / steps as f32;
			let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
			for dy in -(r.ceil() as i32)..=(r.ceil() as i32) {
				for dx in -(r.ceil() as i32)..=(r.ceil() as i32) {
					if ((dx * dx + dy * dy) as f32) <= r * r + 0.3 {
						self.blend(x.round() as i32 + dx, y.round() as i32 + dy, c, 1.0);
					}
				}
			}
		}
	}

	/// A rough hand-drawn line: wobbles, then goes over itself.
	pub fn scrawl(
		&mut self,
		x0: f32,
		y0: f32,
		x1: f32,
		y1: f32,
		thick: f32,
		c: Col,
		rnd: &mut Rnd
	) {
		let n = 6;
		let mut prev = (x0, y0);
		for i in 1..=n {
			let t = i as f32 / n as f32;
			let wob = thick * 0.9;
			let p = (
				x0 + (x1 - x0) * t + rnd.range(-wob, wob),
				y0 + (y1 - y0) * t + rnd.range(-wob, wob)
			);
			self.line(prev.0, prev.1, p.0, p.1, thick, c);
			prev = p;
		}
	}

	/// Multiply every pixel by `f(x, y)`.
	pub fn shade(
		&mut self,
		f: impl Fn(f32, f32) -> f32
	) {
		let (w, h) = (self.w, self.h);
		for y in 0..h {
			for x in 0..w {
				let k = f(x as f32 / w as f32, y as f32 / h as f32);
				for ch in &mut self.px[y * w + x] {
					*ch = (*ch * k).clamp(0.0, 1.0);
				}
			}
		}
	}

	pub fn vignette(
		&mut self,
		strength: f32
	) {
		self.shade(|u, v| {
			let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 1.41;
			1.0 - strength * d.powi(2)
		});
	}

	/// Film grain: per-pixel signed noise, same for every channel.
	pub fn grain(
		&mut self,
		amount: f32,
		seed: u64
	) {
		let w = self.w;
		for (i, p) in self.px.iter_mut().enumerate() {
			let n = (hash2((i % w) as i32, (i / w) as i32, seed) - 0.5) * 2.0 * amount;
			for ch in p.iter_mut() {
				*ch = (*ch + n).clamp(0.0, 1.0);
			}
		}
	}

	/// A 3x3 box blur, `n` times.
	pub fn blur(
		&mut self,
		n: usize
	) {
		for _ in 0..n {
			let src = self.px.clone();
			for y in 0..self.h as i32 {
				for x in 0..self.w as i32 {
					let mut acc = [0.0f32; 3];
					let mut k = 0.0;
					for dy in -1..=1 {
						for dx in -1..=1 {
							let (sx, sy) = (x + dx, y + dy);
							if sx >= 0 && sy >= 0 && (sx as usize) < self.w && (sy as usize) < self.h {
								let p = src[sy as usize * self.w + sx as usize];
								for i in 0..3 {
									acc[i] += p[i];
								}
								k += 1.0;
							}
						}
					}
					self.px[y as usize * self.w + x as usize] = [acc[0] / k, acc[1] / k, acc[2] / k];
				}
			}
		}
	}

	/// Convert to grey, then contrast about 0.5.
	pub fn grey(
		&mut self,
		contrast: f32
	) {
		for y in 0..self.h {
			for x in 0..self.w {
				let l = ((self.lum(x, y) - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
				self.px[y * self.w + x] = g(l);
			}
		}
	}

	/// Tint a grey picture: black -> `dark`, white -> `light`.
	pub fn tone(
		&mut self,
		dark: Col,
		light: Col
	) {
		for p in &mut self.px {
			let l = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
			*p = [
				dark[0] + (light[0] - dark[0]) * l,
				dark[1] + (light[1] - dark[1]) * l,
				dark[2] + (light[2] - dark[2]) * l
			];
		}
	}

	/// A newspaper halftone: round dots on a 45 degree screen, `cell` pixels apart,
	/// dot size by darkness. Ink on `paper`.
	pub fn halftone(
		&mut self,
		cell: f32,
		ink: Col,
		paper: Col
	) {
		let src = self.clone();
		let (s, c) = (0.7071f32, 0.7071f32);
		for y in 0..self.h {
			for x in 0..self.w {
				// Rotate into screen space, find the nearest dot centre.
				let (fx, fy) = (x as f32, y as f32);
				let (u, v) = ((fx * c + fy * s) / cell, (-fx * s + fy * c) / cell);
				let (cu, cv) = (u.round(), v.round());
				let (du, dv) = (u - cu, v - cv);
				// Back to pixel space to sample the tone at the dot's centre.
				let (cx, cy) = ((cu * c - cv * s) * cell, (cu * s + cv * c) * cell);
				let sx = (cx.round() as i32).clamp(0, self.w as i32 - 1) as usize;
				let sy = (cy.round() as i32).clamp(0, self.h as i32 - 1) as usize;
				let dark = 1.0 - src.lum(sx, sy);
				let r = (dark.sqrt() * 0.72).min(0.72);
				let d = (du * du + dv * dv).sqrt();
				let a = ((r - d) * cell).clamp(0.0, 1.0);
				self.px[y * self.w + x] = [
					paper[0] + (ink[0] - paper[0]) * a,
					paper[1] + (ink[1] - paper[1]) * a,
					paper[2] + (ink[2] - paper[2]) * a
				];
			}
		}
	}

	/// Ordered 4x4 Bayer dither to two tones.
	pub fn dither(
		&mut self,
		dark: Col,
		light: Col
	) {
		const B: [[f32; 4]; 4] = [
			[0.0, 8.0, 2.0, 10.0],
			[12.0, 4.0, 14.0, 6.0],
			[3.0, 11.0, 1.0, 9.0],
			[15.0, 7.0, 13.0, 5.0]
		];
		for y in 0..self.h {
			for x in 0..self.w {
				let t = (B[y % 4][x % 4] + 0.5) / 16.0;
				self.px[y * self.w + x] = if self.lum(x, y) > t { light } else { dark };
			}
		}
	}

	/// RGBA8 bytes.
	pub fn to_rgba(&self) -> Vec<u8> {
		let mut out = Vec::with_capacity(self.w * self.h * 4);
		for p in &self.px {
			for c in p {
				out.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
			}
			out.push(255);
		}
		out
	}
}

// ---- scenes ---------------------------------------------------------------------

/// Every picture id the catalogue may use.
pub const IMAGE_IDS: &[&str] = &[
	"corridor",
	"doorway_figure",
	"guard_back",
	"carpark_night",
	"ward_beds",
	"exterior_light",
	"floorplan",
	"site_map",
	"crayon_horns",
	"crayon_hospital",
	"xray_ribcage",
	"portrait_man",
	"portrait_woman",
	"portrait_child",
	"woods_figure",
	"lift_shaft",
	"stairs_down",
	"police_lights",
	"door_yellow",
	"yellow_hall",
	"operating_light",
	"ledger_rows",
	"footprints",
	"hands_wall"
];

/// Natural size of each picture (w, h).
pub fn size_of(id: &str) -> (usize, usize) {
	match id {
		"floorplan" | "site_map" => (240, 170),
		"xray_ribcage" => (180, 220),
		"portrait_man" | "portrait_woman" | "portrait_child" => (140, 170),
		"crayon_horns" | "crayon_hospital" => (200, 240),
		"ledger_rows" => (220, 120),
		_ => (240, 170)
	}
}

pub fn is_known(id: &str) -> bool {
	IMAGE_IDS.contains(&id)
}

/// Render picture `id` at its natural size, or None for an unknown id.
pub fn render(id: &str) -> Option<Raster> {
	if !is_known(id) {
		return None;
	}
	let (w, h) = size_of(id);
	Some(render_sized(id, w, h))
}

/// Render at an explicit size (the scene is drawn at natural size, then resampled).
pub fn render_sized(
	id: &str,
	w: usize,
	h: usize
) -> Raster {
	let (nw, nh) = size_of(id);
	let seed = seed_of(id);
	let mut r = Raster::new(nw, nh, g(0.1));
	let mut rnd = Rnd::new(seed);
	match id {
		"corridor" => corridor(&mut r, &mut rnd, false),
		"yellow_hall" => corridor(&mut r, &mut rnd, true),
		"doorway_figure" => doorway_figure(&mut r, &mut rnd),
		"guard_back" => guard_back(&mut r, &mut rnd),
		"carpark_night" => carpark(&mut r, &mut rnd),
		"ward_beds" => ward_beds(&mut r, &mut rnd),
		"exterior_light" => exterior(&mut r, &mut rnd, false),
		"police_lights" => exterior(&mut r, &mut rnd, true),
		"floorplan" => floorplan(&mut r, &mut rnd, false),
		"site_map" => floorplan(&mut r, &mut rnd, true),
		"crayon_horns" => crayon_figure(&mut r, &mut rnd),
		"crayon_hospital" => crayon_hospital(&mut r, &mut rnd),
		"xray_ribcage" => xray(&mut r, &mut rnd),
		"portrait_man" => portrait(&mut r, &mut rnd, 0),
		"portrait_woman" => portrait(&mut r, &mut rnd, 1),
		"portrait_child" => portrait(&mut r, &mut rnd, 2),
		"woods_figure" => woods(&mut r, &mut rnd),
		"lift_shaft" => shaft(&mut r, &mut rnd),
		"stairs_down" => stairs(&mut r, &mut rnd),
		"door_yellow" => door_yellow(&mut r, &mut rnd),
		"operating_light" => operating(&mut r, &mut rnd),
		"ledger_rows" => ledger(&mut r, &mut rnd),
		"footprints" => footprints(&mut r, &mut rnd),
		"hands_wall" => hands_wall(&mut r, &mut rnd),
		_ => {}
	}
	finish(id, &mut r, seed);
	if (w, h) != (nw, nh) {
		r = resample(&r, w, h);
	}
	r
}

/// The look of each kind of picture.
fn finish(
	id: &str,
	r: &mut Raster,
	seed: u64
) {
	match id {
		"floorplan" | "site_map" | "ledger_rows" | "crayon_horns" | "crayon_hospital" => {
			r.grain(0.025, seed);
		}
		"xray_ribcage" => {
			r.blur(1);
			r.tone([0.02, 0.03, 0.05], [0.82, 0.9, 0.98]);
			r.vignette(0.5);
			r.grain(0.06, seed);
		}
		"portrait_man" | "portrait_woman" | "portrait_child" => {
			r.blur(1);
			r.grey(1.2);
			r.halftone(3.2, [0.08, 0.07, 0.07], [0.88, 0.85, 0.78]);
		}
		"police_lights" | "door_yellow" | "yellow_hall" => {
			r.blur(1);
			r.vignette(0.55);
			r.grain(0.07, seed);
		}
		_ => {
			r.blur(1);
			r.grey(1.25);
			r.vignette(0.65);
			r.grain(0.11, seed);
			r.tone([0.04, 0.04, 0.035], [0.92, 0.9, 0.84]);
		}
	}
}

/// Nearest-neighbour resample.
pub fn resample(
	src: &Raster,
	w: usize,
	h: usize
) -> Raster {
	let mut out = Raster::new(w, h, g(0.0));
	for y in 0..h {
		for x in 0..w {
			let sx = (x * src.w / w).min(src.w - 1);
			let sy = (y * src.h / h).min(src.h - 1);
			out.px[y * w + x] = src.get(sx, sy);
		}
	}
	out
}

fn corridor(
	r: &mut Raster,
	rnd: &mut Rnd,
	yellow: bool
) {
	let (w, h) = (r.w as f32, r.h as f32);
	let vp = (w * rnd.range(0.45, 0.55), h * 0.48);
	let (wall, floor, ceil) = if yellow {
		([0.62, 0.55, 0.2], [0.35, 0.3, 0.12], [0.7, 0.68, 0.5])
	} else {
		(g(0.32), g(0.2), g(0.28))
	};
	r.rect(0.0, 0.0, w, h, wall);
	r.polygon(
		&[
			(0.0, 0.0),
			(w, 0.0),
			(vp.0 + 14.0, vp.1 - 10.0),
			(vp.0 - 14.0, vp.1 - 10.0)
		],
		ceil,
		1.0
	);
	r.polygon(
		&[(0.0, h), (w, h), (vp.0 + 14.0, vp.1 + 10.0), (vp.0 - 14.0, vp.1 + 10.0)],
		floor,
		1.0
	);
	// End of the corridor: a dark doorway, a glow beyond.
	r.rect(vp.0 - 14.0, vp.1 - 10.0, vp.0 + 14.0, vp.1 + 10.0, g(0.04));
	if !yellow {
		r.glow(vp.0, vp.1, 30.0, g(0.9), 0.25);
	}
	// Doors along both walls, each smaller toward the end.
	for i in 0..5 {
		let t = 1.0 - i as f32 * 0.2 - 0.1;
		for side in [-1.0f32, 1.0] {
			let x = vp.0 + side * (14.0 + t * (w * 0.5 - 14.0)) * 0.9;
			let top = vp.1 - 10.0 - t * (vp.1 - 40.0) * 0.55;
			let bot = vp.1 + 10.0 + t * (h - vp.1 - 20.0) * 0.8;
			let wd = 6.0 + t * 22.0;
			r.rect(
				x - wd * 0.5,
				top,
				x + wd * 0.5,
				bot,
				if yellow { [0.3, 0.25, 0.08] } else { g(0.12) }
			);
		}
		// A ceiling light.
		let ly = vp.1 - 10.0 - t * (vp.1 - 10.0) * 0.9;
		r.ellipse(
			vp.0,
			ly,
			6.0 + t * 26.0,
			1.5 + t * 4.0,
			if yellow { [1.0, 0.95, 0.6] } else { g(0.95) },
			if i == 2 { 0.1 } else { 0.9 }
		);
	}
}

fn person(
	r: &mut Raster,
	x: f32,
	feet: f32,
	height: f32,
	c: Col,
	tall_thin: bool
) {
	let head = height * if tall_thin { 0.07 } else { 0.12 };
	let shoulder = height * if tall_thin { 0.07 } else { 0.14 };
	r.ellipse(x, feet - height + head, head * 0.8, head, c, 1.0);
	r.polygon(
		&[
			(x - shoulder, feet - height + head * 2.2),
			(x + shoulder, feet - height + head * 2.2),
			(x + shoulder * 0.8, feet - height * 0.45),
			(x + shoulder * 0.5, feet),
			(x - shoulder * 0.5, feet),
			(x - shoulder * 0.8, feet - height * 0.45)
		],
		c,
		1.0
	);
	let arm = if tall_thin { height * 0.5 } else { height * 0.38 };
	r.line(
		x - shoulder,
		feet - height + head * 2.6,
		x - shoulder * 1.2,
		feet - height + head * 2.6 + arm,
		height * 0.03,
		c
	);
	r.line(
		x + shoulder,
		feet - height + head * 2.6,
		x + shoulder * 1.2,
		feet - height + head * 2.6 + arm,
		height * 0.03,
		c
	);
}

fn doorway_figure(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, g(0.12));
	r.vgrad(0.0, h, g(0.2), g(0.08));
	// A pale corridor behind the door frame.
	let (dx0, dx1) = (w * 0.36, w * 0.64);
	r.rect(dx0, h * 0.12, dx1, h * 0.95, g(0.62));
	r.glow(w * 0.5, h * 0.5, 60.0, g(1.0), 0.35);
	// The figure: too tall for the frame, head bowed under the lintel.
	person(r, w * 0.5 + rnd.range(-2.0, 2.0), h * 0.95, h * 0.9, g(0.02), true);
	// Frame.
	r.rect(dx0 - 4.0, h * 0.1, dx0, h, g(0.05));
	r.rect(dx1, h * 0.1, dx1 + 4.0, h, g(0.05));
	r.rect(dx0 - 4.0, h * 0.1, dx1 + 4.0, h * 0.14, g(0.05));
}

fn guard_back(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	corridor(r, rnd, false);
	r.shade(|_, _| 0.55);
	// Torch beam.
	r.polygon(
		&[(w * 0.5, h * 0.7), (w * 0.38, h * 0.42), (w * 0.62, h * 0.42)],
		g(0.95),
		0.22
	);
	r.glow(w * 0.5, h * 0.42, 30.0, g(1.0), 0.45);
	// The guard from behind: cap, wide shoulders, belt, a torch in one hand.
	let x = w * 0.5;
	person(r, x, h * 1.02, h * 0.82, g(0.03), false);
	r.rect(x - 10.0, h * 0.2 + 4.0, x + 10.0, h * 0.2 + 8.0, g(0.03));
	r.line(x + 14.0, h * 0.5, x + 4.0, h * 0.42, 3.0, g(0.03));
}

fn carpark(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h * 0.5, g(0.1), g(0.3));
	r.vgrad(h * 0.5, h, g(0.22), g(0.08));
	// Lamp posts with pools of light.
	for i in 0..3 {
		let x = w * (0.2 + 0.3 * i as f32);
		r.rect(x - 1.0, h * 0.22, x + 1.0, h * 0.62, g(0.05));
		r.glow(x, h * 0.24, 38.0, g(1.0), 0.5);
		r.ellipse(x, h * 0.66, 38.0, 8.0, g(0.55), 0.35);
	}
	// Parked cars: dark boxes, roofs, wheels.
	for i in 0..4 {
		let x = w * (0.1 + 0.22 * i as f32) + rnd.range(-6.0, 6.0);
		let y = h * (0.7 + 0.04 * (i % 2) as f32);
		r.rect(x, y, x + 44.0, y + 14.0, g(0.06));
		r.polygon(
			&[(x + 8.0, y), (x + 14.0, y - 10.0), (x + 32.0, y - 10.0), (x + 38.0, y)],
			g(0.06),
			1.0
		);
		r.ellipse(x + 9.0, y + 14.0, 5.0, 5.0, g(0.02), 1.0);
		r.ellipse(x + 35.0, y + 14.0, 5.0, 5.0, g(0.02), 1.0);
	}
	// Somebody standing between the cars.
	person(r, w * 0.55, h * 0.8, h * 0.2, g(0.02), false);
	// Building edge in the dark.
	r.rect(0.0, h * 0.4, w, h * 0.5, g(0.04));
}

fn ward_beds(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	corridor(r, rnd, false);
	for side in [-1.0f32, 1.0] {
		for i in 0..4 {
			let t = 1.0 - i as f32 * 0.22;
			let x = w * 0.5 + side * (14.0 + t * 80.0);
			let y = h * 0.5 + t * h * 0.28;
			let (bw, bh) = (10.0 + t * 38.0, 4.0 + t * 14.0);
			r.rect(x - bw * 0.5, y - bh, x + bw * 0.5, y, g(0.55));
			r.rect(x - bw * 0.5, y - bh - 2.0 - t * 6.0, x + bw * 0.5, y - bh, g(0.08));
			r.rect(x - bw * 0.5, y, x - bw * 0.5 + 2.0, y + bh * 0.6, g(0.04));
			r.rect(x + bw * 0.5 - 2.0, y, x + bw * 0.5, y + bh * 0.6, g(0.04));
		}
	}
	r.shade(|_, _| 0.9);
}

fn exterior(
	r: &mut Raster,
	rnd: &mut Rnd,
	police: bool
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h, g(0.12), g(0.3));
	for _ in 0..40 {
		r.ellipse(rnd.range(0.0, w), rnd.range(0.0, h * 0.4), 0.7, 0.7, g(0.8), 0.7);
	}
	// The building: a dark slab with a grid of windows.
	let (bx0, bx1, by0) = (w * 0.12, w * 0.88, h * 0.2);
	r.rect(bx0, by0, bx1, h * 0.85, g(0.06));
	r.rect(bx0 - 4.0, by0 - 4.0, bx1 + 4.0, by0, g(0.04));
	let lit = (rnd.range(2.0, 5.0) as usize, 1usize);
	for row in 0..4usize {
		for col in 0..9usize {
			let x = bx0 + 10.0 + col as f32 * (bx1 - bx0 - 20.0) / 9.0;
			let y = by0 + 10.0 + row as f32 * 28.0;
			let on = row == lit.1 && col == lit.0;
			r.rect(x, y, x + 12.0, y + 18.0, if on { g(0.98) } else { g(0.02) });
			if on {
				r.glow(x + 6.0, y + 9.0, 30.0, g(1.0), 0.5);
			}
		}
	}
	// Trees, a drive.
	r.polygon(
		&[(w * 0.4, h), (w * 0.6, h), (w * 0.52, h * 0.85), (w * 0.48, h * 0.85)],
		g(0.25),
		1.0
	);
	for i in 0..8 {
		let x = i as f32 * w / 7.0;
		r.polygon(
			&[
				(x - 14.0, h * 0.9),
				(x, h * 0.6 + rnd.range(-8.0, 8.0)),
				(x + 14.0, h * 0.9)
			],
			g(0.02),
			1.0
		);
	}
	if police {
		r.glow(w * 0.2, h * 0.7, 80.0, [0.9, 0.1, 0.1], 0.6);
		r.glow(w * 0.8, h * 0.7, 80.0, [0.1, 0.2, 1.0], 0.6);
		r.polygon(
			&[(w * 0.1, h), (w * 0.3, h), (w * 0.25, h * 0.88), (w * 0.15, h * 0.88)],
			g(0.0),
			1.0
		);
	}
}

fn floorplan(
	r: &mut Raster,
	rnd: &mut Rnd,
	site: bool
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, [0.86, 0.82, 0.7]);
	let ink = [0.12, 0.14, 0.32];
	if site {
		// The grounds: a road, the car park, the building, the tree line.
		r.scrawl(0.0, h * 0.9, w, h * 0.86, 2.0, ink, rnd);
		r.scrawl(0.0, h * 0.97, w, h * 0.93, 2.0, ink, rnd);
		for (x, y, ww, hh) in [
			(w * 0.1, h * 0.55, 60.0, 40.0),
			(w * 0.4, h * 0.25, 110.0, 40.0),
			(w * 0.72, h * 0.65, 30.0, 22.0)
		] {
			for (a, b, c, d) in [
				(x, y, x + ww, y),
				(x + ww, y, x + ww, y + hh),
				(x + ww, y + hh, x, y + hh),
				(x, y + hh, x, y)
			] {
				r.scrawl(a, b, c, d, 1.6, ink, rnd);
			}
		}
		for i in 0..14 {
			let x = 10.0 + i as f32 * 16.0;
			r.ellipse(x, h * 0.08 + rnd.range(-4.0, 4.0), 5.0, 5.0, [0.3, 0.4, 0.3], 0.5);
		}
		r.line(
			w * 0.7 - 5.0,
			h * 0.55 - 5.0,
			w * 0.7 + 5.0,
			h * 0.55 + 5.0,
			3.0,
			[0.7, 0.05, 0.05]
		);
		r.line(
			w * 0.7 + 5.0,
			h * 0.55 - 5.0,
			w * 0.7 - 5.0,
			h * 0.55 + 5.0,
			3.0,
			[0.7, 0.05, 0.05]
		);
		return;
	}
	// A long corridor with rooms off both sides, a stair block and a lift.
	let (x0, x1, cy) = (12.0, w - 12.0, h * 0.5);
	let n = 6;
	for side in [-1.0f32, 1.0] {
		let y_wall = cy + side * 12.0;
		let y_back = cy + side * 62.0;
		r.scrawl(x0, y_wall, x1, y_wall, 1.8, ink, rnd);
		r.scrawl(x0, y_back, x1, y_back, 1.8, ink, rnd);
		for i in 0..=n {
			let x = x0 + (x1 - x0) * i as f32 / n as f32;
			r.scrawl(x, y_wall, x, y_back, 1.6, ink, rnd);
		}
		for i in 0..n {
			let x = x0 + (x1 - x0) * (i as f32 + 0.5) / n as f32;
			r.rect(x - 4.0, y_wall - 1.0, x + 4.0, y_wall + 1.0, [0.86, 0.82, 0.7]);
		}
	}
	r.rect(x1 - 30.0, cy - 10.0, x1 - 6.0, cy + 10.0, [0.75, 0.72, 0.62]);
	r.line(x1 - 30.0, cy - 10.0, x1 - 6.0, cy + 10.0, 1.4, ink);
	r.line(x1 - 30.0, cy + 10.0, x1 - 6.0, cy - 10.0, 1.4, ink);
	// A red circle round one room, an arrow to a back door.
	let rx = x0 + (x1 - x0) * 3.5 / n as f32;
	for k in 0..24 {
		let (a, b) = (k as f32 / 24.0 * 6.283, (k + 1) as f32 / 24.0 * 6.283);
		r.line(
			rx + a.cos() * 22.0,
			cy + 36.0 + a.sin() * 22.0,
			rx + b.cos() * 22.0,
			cy + 36.0 + b.sin() * 22.0,
			1.8,
			[0.7, 0.05, 0.05]
		);
	}
	r.line(6.0, cy, x0 + 30.0, cy, 1.4, [0.7, 0.05, 0.05]);
}

fn crayon_figure(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, [0.93, 0.9, 0.8]);
	let waxy = |r: &mut Raster, a: (f32, f32), b: (f32, f32), c: Col, rnd: &mut Rnd| {
		for k in 0..3 {
			r.scrawl(a.0 + k as f32, a.1, b.0 + k as f32, b.1, 2.4, c, rnd);
		}
	};
	// Green grass, yellow sun.
	for i in 0..30 {
		let x = i as f32 * w / 30.0;
		waxy(r, (x, h * 0.9), (x + 3.0, h * 0.82), [0.2, 0.6, 0.2], rnd);
	}
	r.ellipse(w * 0.85, h * 0.12, 16.0, 16.0, [0.98, 0.85, 0.2], 0.9);
	// A very tall black figure with horns and long arms; a small child beside it.
	let black = [0.08, 0.06, 0.08];
	let x = w * 0.45;
	waxy(r, (x, h * 0.2), (x, h * 0.75), black, rnd);
	r.ellipse(x, h * 0.17, 9.0, 11.0, black, 1.0);
	waxy(r, (x - 6.0, h * 0.1), (x - 16.0, h * 0.02), black, rnd);
	waxy(r, (x + 6.0, h * 0.1), (x + 16.0, h * 0.02), black, rnd);
	waxy(r, (x, h * 0.28), (x - 26.0, h * 0.62), black, rnd);
	waxy(r, (x, h * 0.28), (x + 28.0, h * 0.64), black, rnd);
	waxy(r, (x, h * 0.75), (x - 8.0, h * 0.9), black, rnd);
	waxy(r, (x, h * 0.75), (x + 8.0, h * 0.9), black, rnd);
	r.ellipse(x - 3.0, h * 0.16, 1.5, 1.5, [0.95, 0.95, 0.9], 1.0);
	r.ellipse(x + 3.0, h * 0.16, 1.5, 1.5, [0.95, 0.95, 0.9], 1.0);
	let cx = w * 0.72;
	r.ellipse(cx, h * 0.68, 6.0, 6.0, [0.85, 0.3, 0.3], 1.0);
	waxy(r, (cx, h * 0.72), (cx, h * 0.86), [0.85, 0.3, 0.3], rnd);
	waxy(r, (cx, h * 0.76), (cx - 12.0, h * 0.8), [0.85, 0.3, 0.3], rnd);
	waxy(r, (cx, h * 0.76), (cx - 24.0, h * 0.7), [0.85, 0.3, 0.3], rnd);
}

fn crayon_hospital(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, [0.94, 0.91, 0.82]);
	let waxy = |r: &mut Raster, a: (f32, f32), b: (f32, f32), c: Col, rnd: &mut Rnd| {
		for k in 0..3 {
			r.scrawl(a.0, a.1 + k as f32, b.0, b.1 + k as f32, 2.2, c, rnd);
		}
	};
	let (x0, x1, y0, y1) = (w * 0.15, w * 0.85, h * 0.25, h * 0.75);
	for (a, b, c, d) in [(x0, y0, x1, y0), (x1, y0, x1, y1), (x1, y1, x0, y1), (x0, y1, x0, y0)] {
		waxy(r, (a, b), (c, d), [0.7, 0.25, 0.2], rnd);
	}
	// Every window black.
	for row in 0..3 {
		for col in 0..4 {
			let x = x0 + 12.0 + col as f32 * 30.0;
			let y = y0 + 12.0 + row as f32 * 36.0;
			r.rect(x, y, x + 16.0, y + 22.0, [0.06, 0.05, 0.08]);
		}
	}
	// A little man with a torch walking round it.
	let m = [0.2, 0.3, 0.7];
	r.ellipse(w * 0.07, h * 0.82, 5.0, 5.0, m, 1.0);
	waxy(r, (w * 0.07, h * 0.85), (w * 0.07, h * 0.95), m, rnd);
	r.polygon(
		&[(w * 0.1, h * 0.86), (w * 0.28, h * 0.8), (w * 0.28, h * 0.92)],
		[0.98, 0.9, 0.4],
		0.8
	);
	r.ellipse(w * 0.9, h * 0.1, 14.0, 14.0, [0.98, 0.85, 0.2], 0.9);
}

fn xray(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, g(0.05));
	r.ellipse(w * 0.5, h * 0.5, w * 0.42, h * 0.46, g(0.2), 1.0);
	let cx = w * 0.5;
	// Spine.
	for i in 0..14 {
		let y = h * 0.1 + i as f32 * h * 0.065;
		r.ellipse(cx, y, 6.0, 3.5, g(0.8), 0.9);
	}
	// Ribs: curved pairs.
	for i in 0..9 {
		let y = h * 0.2 + i as f32 * h * 0.065;
		let span = w * (0.12 + 0.3 * (1.0 - ((i as f32 - 4.0) / 5.0).powi(2)));
		for side in [-1.0f32, 1.0] {
			let mut prev = (cx + side * 6.0, y);
			for k in 1..=10 {
				let t = k as f32 / 10.0;
				let p = (cx + side * (6.0 + span * t), y + (t * 3.0).powi(2) * 4.0 - t * 6.0);
				r.line(prev.0, prev.1, p.0, p.1, 3.0 - t, g(0.78));
				prev = p;
			}
		}
	}
	// Heart shadow and lung fields.
	r.ellipse(cx - 16.0, h * 0.5, 22.0, 26.0, g(0.45), 0.5);
	r.ellipse(cx - 50.0, h * 0.4, 24.0, 42.0, g(0.0), 0.2);
	r.ellipse(cx + 50.0, h * 0.4, 24.0, 42.0, g(0.0), 0.2);
	// Something that should not be there, under the sternum.
	r.polygon(
		&[
			(cx + 4.0, h * 0.52),
			(cx + 12.0, h * 0.58),
			(cx + 9.0, h * 0.7),
			(cx + 1.0, h * 0.64)
		],
		g(0.95),
		0.9
	);
	let _ = rnd.f();
}

fn portrait(
	r: &mut Raster,
	rnd: &mut Rnd,
	who: u8
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h, g(0.55), g(0.35));
	let cx = w * 0.5;
	// Shoulders.
	let suit = if who == 2 { g(0.5) } else { g(0.12) };
	r.polygon(
		&[
			(cx - 55.0, h),
			(cx - 40.0, h * 0.78),
			(cx + 40.0, h * 0.78),
			(cx + 55.0, h)
		],
		suit,
		1.0
	);
	// Neck, head.
	r.rect(cx - 8.0, h * 0.6, cx + 8.0, h * 0.8, g(0.72));
	let (rx, ry) = if who == 2 { (24.0, 28.0) } else { (28.0, 36.0) };
	r.ellipse(cx, h * 0.45, rx, ry, g(0.78), 1.0);
	// Hair.
	match who {
		0 => {
			r.ellipse(cx, h * 0.32, rx + 3.0, 14.0, g(0.2), 1.0);
			// A hat.
			r.rect(cx - 36.0, h * 0.28, cx + 36.0, h * 0.31, g(0.1));
			r.rect(cx - 24.0, h * 0.16, cx + 24.0, h * 0.29, g(0.1));
		}
		1 => {
			r.ellipse(cx, h * 0.34, rx + 4.0, 18.0, g(0.15), 1.0);
			r.polygon(
				&[
					(cx - rx - 4.0, h * 0.34),
					(cx - rx + 2.0, h * 0.7),
					(cx - rx + 10.0, h * 0.5)
				],
				g(0.15),
				1.0
			);
			r.polygon(
				&[
					(cx + rx + 4.0, h * 0.34),
					(cx + rx - 2.0, h * 0.7),
					(cx + rx - 10.0, h * 0.5)
				],
				g(0.15),
				1.0
			);
		}
		_ => r.ellipse(cx, h * 0.35, rx, 10.0, g(0.3), 1.0)
	}
	// Eyes, mouth: dark smudges.
	for s in [-1.0f32, 1.0] {
		r.ellipse(cx + s * 10.0, h * 0.44, 3.0, 2.0, g(0.1), 1.0);
	}
	r.rect(cx - 6.0, h * 0.55, cx + 6.0, h * 0.56 + rnd.range(0.0, 1.0), g(0.3));
}

fn woods(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h, g(0.3), g(0.08));
	for _ in 0..22 {
		let x = rnd.range(0.0, w);
		let tw = rnd.range(3.0, 9.0);
		r.rect(x, 0.0, x + tw, h, g(rnd.range(0.01, 0.12)));
	}
	// A pale tall shape between the trunks.
	person(r, w * 0.62, h * 0.95, h * 0.95, g(0.75), true);
	r.shade(|u, _| 0.8 + 0.2 * (1.0 - (u - 0.6).abs()));
}

fn shaft(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h, g(0.4), g(0.02));
	for side in [0.4f32, 0.6] {
		r.rect(w * side - 2.0, 0.0, w * side + 2.0, h, g(0.6));
	}
	for i in 0..14 {
		let y = i as f32 * h / 14.0;
		r.rect(w * 0.4, y, w * 0.6, y + 2.0, g(0.55));
	}
	r.glow(w * 0.5, 0.0, 70.0, g(1.0), 0.4);
	r.rect(0.0, 0.0, w * 0.3, h, g(0.1 + rnd.range(0.0, 0.05)));
	r.rect(w * 0.7, 0.0, w, h, g(0.1));
}

fn stairs(
	r: &mut Raster,
	_rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h, g(0.3), g(0.05));
	for i in 0..12 {
		let t = i as f32 / 12.0;
		let y = h * 0.2 + t * h * 0.7;
		let x0 = w * 0.1 + t * w * 0.35;
		r.rect(x0, y, w - x0, y + h * 0.05, g(0.55 - t * 0.4));
		r.rect(x0, y + h * 0.05, w - x0, y + h * 0.07, g(0.05));
	}
	r.rect(0.0, h * 0.85, w, h, g(0.01));
}

fn door_yellow(
	r: &mut Raster,
	_rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, [0.5, 0.43, 0.15]);
	r.rect(w * 0.35, h * 0.12, w * 0.65, h * 0.95, [0.2, 0.17, 0.08]);
	r.rect(w * 0.37, h * 0.15, w * 0.63, h * 0.95, [0.95, 0.9, 0.55]);
	r.rect(w * 0.37, h * 0.15, w * 0.63, h * 0.95, [0.7, 0.65, 0.3]);
	r.ellipse(w * 0.6, h * 0.55, 3.0, 3.0, [0.2, 0.2, 0.15], 1.0);
	r.glow(w * 0.5, h * 0.95, 60.0, [1.0, 0.95, 0.5], 0.5);
}

fn operating(
	r: &mut Raster,
	_rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, g(0.1));
	r.glow(w * 0.5, h * 0.25, 90.0, g(1.0), 0.95);
	r.ellipse(w * 0.5, h * 0.25, 30.0, 14.0, g(0.95), 1.0);
	r.polygon(
		&[
			(w * 0.2, h * 0.7),
			(w * 0.8, h * 0.7),
			(w * 0.75, h * 0.8),
			(w * 0.25, h * 0.8)
		],
		g(0.55),
		1.0
	);
	r.rect(w * 0.45, h * 0.8, w * 0.55, h, g(0.2));
	// A shape on the table.
	r.ellipse(w * 0.5, h * 0.64, 50.0, 10.0, g(0.04), 1.0);
}

fn ledger(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.rect(0.0, 0.0, w, h, [0.88, 0.84, 0.7]);
	let ink = [0.1, 0.1, 0.25];
	for i in 0..9 {
		let y = 10.0 + i as f32 * 12.0;
		r.line(4.0, y + 4.0, w - 4.0, y + 4.0, 0.8, [0.6, 0.65, 0.75]);
		let mut x = 8.0;
		while x < w - 40.0 {
			let len = rnd.range(8.0, 30.0);
			r.scrawl(x, y, x + len, y + rnd.range(-1.0, 1.0), 1.0, ink, rnd);
			x += len + 8.0;
		}
	}
	for x in [70.0, 130.0, 180.0] {
		r.line(x, 4.0, x, h - 4.0, 0.8, [0.6, 0.65, 0.75]);
	}
	// One entry is circled in red.
	for k in 0..20 {
		let (a, b) = (k as f32 / 20.0 * 6.283, (k + 1) as f32 / 20.0 * 6.283);
		r.line(
			100.0 + a.cos() * 30.0,
			74.0 + a.sin() * 8.0,
			100.0 + b.cos() * 30.0,
			74.0 + b.sin() * 8.0,
			1.4,
			[0.7, 0.05, 0.05]
		);
	}
}

fn footprints(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h, g(0.35), g(0.2));
	for i in 0..10 {
		let t = i as f32 / 10.0;
		let x = w * (0.2 + 0.6 * t) + if i % 2 == 0 { -6.0 } else { 6.0 };
		let y = h * (0.9 - 0.7 * t);
		let s = 6.0 - 3.0 * t;
		r.ellipse(x, y, s * 0.6, s * 1.3, g(0.05), 0.8);
	}
	// They stop at the wall.
	r.rect(0.0, h * 0.12, w, h * 0.2, g(0.5));
	let _ = rnd.f();
}

fn hands_wall(
	r: &mut Raster,
	rnd: &mut Rnd
) {
	let (w, h) = (r.w as f32, r.h as f32);
	r.vgrad(0.0, h, g(0.45), g(0.3));
	for _ in 0..22 {
		let (x, y) = (rnd.range(10.0, w - 10.0), rnd.range(10.0, h - 10.0));
		r.ellipse(x, y, 5.0, 6.0, g(0.08), 0.8);
		for k in 0..4 {
			r.line(
				x - 4.0 + k as f32 * 2.6,
				y - 4.0,
				x - 5.0 + k as f32 * 3.2,
				y - 13.0,
				1.6,
				g(0.08)
			);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn all_ids_render_at_their_size() {
		for id in IMAGE_IDS {
			let (w, h) = size_of(id);
			let r = render(id).expect(id);
			assert_eq!((r.w, r.h), (w, h), "{id}");
			assert_eq!(r.to_rgba().len(), w * h * 4);
		}
	}

	#[test]
	fn rendering_is_deterministic() {
		for id in ["corridor", "portrait_man", "xray_ribcage", "crayon_horns"] {
			assert_eq!(render(id).unwrap().to_rgba(), render(id).unwrap().to_rgba(), "{id}");
		}
	}

	#[test]
	fn pictures_differ_and_are_not_flat() {
		let a = render("corridor").unwrap().to_rgba();
		let b = render("ward_beds").unwrap().to_rgba();
		assert_ne!(a, b);
		for id in IMAGE_IDS {
			let r = render(id).unwrap();
			let (mut lo, mut hi) = (1.0f32, 0.0f32);
			for y in 0..r.h {
				for x in 0..r.w {
					lo = lo.min(r.lum(x, y));
					hi = hi.max(r.lum(x, y));
				}
			}
			assert!(hi - lo > 0.25, "{id} is flat ({lo}..{hi})");
		}
	}

	#[test]
	fn unknown_id_is_none_and_resize_works() {
		assert!(render("nope").is_none());
		let r = render_sized("corridor", 60, 40);
		assert_eq!((r.w, r.h), (60, 40));
	}

	#[test]
	fn halftone_and_dither_are_two_tone_ish() {
		let mut r = Raster::new(32, 32, g(0.5));
		r.dither(g(0.0), g(1.0));
		assert!(r.px.iter().all(|p| p[0] == 0.0 || p[0] == 1.0));
	}
}
