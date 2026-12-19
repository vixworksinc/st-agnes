//! The map you follow: tilted away from you and turning with the van, the roads drawn on it,
//! and a bright path from your wheels to where you're going. One painter does all three of
//! them: the corner of the screen, the screen in the dash, and the phone.

use std::f32::consts::PI;

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

use super::{
	drive,
	roads::{self, net, Kind, Turn, SITES, STORE},
	Journey, Stage
};

#[derive(Clone, Copy)]
pub struct Colors {
	pub land:  [f32; 3],
	pub woods: [f32; 3],
	pub edge:  [f32; 3],
	pub road:  [f32; 3],
	pub main:  [f32; 3],
	pub way:   [f32; 3],
	pub rim:   [f32; 3],
	/// How solid the ground is.
	pub alpha: f32
}

/// In the corner: dark, and you can see through it.
pub const NIGHT: Colors = Colors {
	land:  [0.075, 0.085, 0.10],
	woods: [0.085, 0.105, 0.105],
	edge:  [0.02, 0.025, 0.03],
	road:  [0.40, 0.43, 0.47],
	main:  [0.60, 0.62, 0.65],
	way:   [0.16, 0.56, 1.0],
	rim:   [0.02, 0.16, 0.42],
	alpha: 0.86
};

/// On the phone and in the dash: pale, like the real thing.
pub const DAY: Colors = Colors {
	land:  [0.855, 0.885, 0.92],
	woods: [0.78, 0.86, 0.83],
	edge:  [0.70, 0.745, 0.80],
	road:  [1.0, 1.0, 1.0],
	main:  [1.0, 0.93, 0.74],
	way:   [0.13, 0.42, 0.98],
	rim:   [0.05, 0.22, 0.66],
	alpha: 1.0
};

pub struct View {
	pub w:    usize,
	pub h:    usize,
	/// Pixels to the metre where you are, and how quickly it shrinks away from you.
	pub zoom: f32,
	pub tilt: f32,
	/// Where you are on it, from the top.
	pub foot: f32
}

pub struct Canvas {
	pub w:  usize,
	pub h:  usize,
	pub px: Vec<[f32; 4]>
}

impl Canvas {
	fn blend(
		&mut self,
		x: i32,
		y: i32,
		c: [f32; 3],
		a: f32
	) {
		if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || a <= 0.0 {
			return;
		}
		let p = &mut self.px[y as usize * self.w + x as usize];
		let a = a.min(1.0);
		for k in 0..3 {
			p[k] += (c[k] - p[k]) * a;
		}
		p[3] += (1.0 - p[3]) * a;
	}

	/// A line with round ends, thinner at one than the other.
	fn line(
		&mut self,
		a: Vec2,
		b: Vec2,
		ra: f32,
		rb: f32,
		c: [f32; 3],
		alpha: f32
	) {
		let r = ra.max(rb) + 1.0;
		let (lo, hi) = (a.min(b) - r, a.max(b) + r);
		if hi.x < 0.0 || hi.y < 0.0 || lo.x > self.w as f32 || lo.y > self.h as f32 {
			return;
		}
		let d = b - a;
		let l = d.length_squared().max(1e-4);
		for y in lo.y.max(0.0) as i32..=(hi.y.min(self.h as f32 - 1.0)) as i32 {
			for x in lo.x.max(0.0) as i32..=(hi.x.min(self.w as f32 - 1.0)) as i32 {
				let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
				let k = ((p - a).dot(d) / l).clamp(0.0, 1.0);
				let e = ra + (rb - ra) * k - p.distance(a + d * k) + 0.5;
				if e > 0.0 {
					self.blend(x, y, c, e.min(1.0) * alpha);
				}
			}
		}
	}

	fn dot(
		&mut self,
		p: Vec2,
		r: f32,
		c: [f32; 3],
		alpha: f32
	) {
		self.line(p, p, r, r, c, alpha);
	}

	/// A filled shape with corners in order round it.
	fn fill(
		&mut self,
		pts: &[Vec2],
		c: [f32; 3],
		alpha: f32
	) {
		let lo = pts.iter().fold(Vec2::MAX, |a, b| a.min(*b)) - 1.0;
		let hi = pts.iter().fold(Vec2::MIN, |a, b| a.max(*b)) + 1.0;
		let n = pts.len();
		for y in lo.y.max(0.0) as i32..=(hi.y.min(self.h as f32 - 1.0)) as i32 {
			for x in lo.x.max(0.0) as i32..=(hi.x.min(self.w as f32 - 1.0)) as i32 {
				// Four looks a pixel.
				let mut in_it = 0;
				for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
					let p = Vec2::new(x as f32 + ox, y as f32 + oy);
					let mut within = false;
					for i in 0..n {
						let (a, b) = (pts[i], pts[(i + 1) % n]);
						if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
							within = !within;
						}
					}
					in_it += within as u32;
				}
				self.blend(x, y, c, in_it as f32 * 0.25 * alpha);
			}
		}
	}

	pub fn bytes(&self) -> Vec<u8> {
		self.px
			.iter()
			.flat_map(|p| [(p[0].clamp(0.0, 1.0) * 255.0) as u8, (p[1].clamp(0.0, 1.0) * 255.0) as u8, (p[2].clamp(0.0, 1.0) * 255.0) as u8, (p[3].clamp(0.0, 1.0) * 255.0) as u8])
			.collect()
	}
}

/// Where the way there ends, on the map.
pub fn goal(stage: Stage) -> Vec2 {
	match stage {
		Stage::DriveStore | Stage::Store => STORE,
		Stage::DriveMall | Stage::Mall => SITES[0].at(),
		Stage::DriveSchool | Stage::School => SITES[1].at(),
		_ => SITES[2].at()
	}
}

pub fn paint(
	v: &View,
	col: &Colors,
	j: &Journey,
	t: f32
) -> Canvas {
	let n = net();
	let mut c = Canvas { w: v.w, h: v.h, px: vec![[col.land[0], col.land[1], col.land[2], col.alpha]; v.w * v.h] };
	let (f, me) = (drive::ahead(j.van.yaw), j.van.at);
	let r = Vec2::new(-f.y, f.x);
	let (cx, cy) = (v.w as f32 * 0.5, v.h as f32 * v.foot);
	// A place on the map, on the picture; and how near it looks (1 at your wheels).
	let see = |p: Vec2| -> Option<(Vec2, f32)> {
		let d = p - me;
		let (x, y) = (d.dot(r), d.dot(f));
		let deep = 1.0 + y * v.tilt;
		(deep > 0.25).then(|| (Vec2::new(cx + x * v.zoom / deep, cy - y * v.zoom / deep), 1.0 / deep))
	};
	let reach = 620.0f32;
	// ---- the woods, in patches
	{
		let step = 48.0;
		let g = (me / step).floor();
		for gx in -14..=14 {
			for gz in -14..=14 {
				let p = (g + Vec2::new(gx as f32, gz as f32)) * step;
				if (p - me).dot(f) < -90.0 || !woods(p) {
					continue;
				}
				let q = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|o| see(p + o * step).map(|s| s.0));
				if let [Some(a), Some(b), Some(cc), Some(d)] = q {
					c.fill(&[a, b, cc, d], col.woods, 1.0);
				}
			}
		}
	}
	// ---- the roads: their edges first, then the roads themselves, big ones last
	for pass in 0..2 {
		for kind in [Kind::Trail, Kind::County, Kind::Ramp, Kind::Motorway] {
			for road in n.roads.iter().filter(|r| r.kind == kind) {
				let wide = match kind {
					Kind::Motorway => 7.0,
					Kind::Ramp => 4.6,
					Kind::County => 5.6,
					Kind::Trail => 3.0
				};
				let paint = if kind == Kind::Motorway { col.main } else { col.road };
				for w in road.pts.windows(6).step_by(5) {
					let (a, b) = (w[0].flat(), w[5].flat());
					if a.distance(me) > reach {
						continue;
					}
					if let (Some((a, ka)), Some((b, kb))) = (see(a), see(b)) {
						let (ra, rb) = ((wide * v.zoom * ka).max(1.1), (wide * v.zoom * kb).max(1.1));
						if pass == 0 {
							c.line(a, b, ra + 1.3, rb + 1.3, col.edge, 1.0);
						} else {
							c.line(a, b, ra, rb, paint, 1.0);
						}
					}
				}
			}
		}
	}
	// ---- the way there: only what's still ahead of you
	if let Some(leg) = j.leg() {
		let from = j.s;
		let mut line: Vec<(Vec2, f32, f32)> = vec![];
		let mut s = from;
		while s < leg.len() && s < from + reach {
			if let Some((p, k)) = see(roads::at(&leg.pts, s).flat()) {
				line.push((p, k, s));
			}
			s += if s < from + 120.0 { 6.0 } else { 12.0 };
		}
		let end = roads::at(&leg.pts, leg.len()).flat();
		if leg.len() < from + reach {
			if let Some((p, k)) = see(end) {
				line.push((p, k, leg.len()));
			}
		}
		// (It starts under you, wherever you are on the road.)
		if let Some(first) = line.first_mut() {
			first.0 = first.0.lerp(Vec2::new(cx, cy), 0.6);
		}
		let half = 6.4 * v.zoom;
		for pass in 0..2 {
			for w in line.windows(2) {
				let (ra, rb) = ((half * w[0].1).max(2.2), (half * w[1].1).max(2.2));
				if pass == 0 {
					c.line(w[0].0, w[1].0, ra + 1.6, rb + 1.6, col.rim, 1.0);
				} else {
					c.line(w[0].0, w[1].0, ra, rb, col.way, 1.0);
				}
			}
		}
		// Arrowheads running along it.
		let gap = 34.0;
		let mut s = from + 14.0 + gap - (from - t * 16.0).rem_euclid(gap);
		while s < (from + 260.0).min(leg.len() - 4.0) {
			let q = roads::at(&leg.pts, s);
			let side = q.right();
			let tip = see(q.flat() + q.t * 5.0);
			let (a, b) = (see(q.flat() - q.t * 2.0 - side * 4.0), see(q.flat() - q.t * 2.0 + side * 4.0));
			if let (Some((tip, k)), Some((a, _)), Some((b, _))) = (tip, a, b) {
				let fade = (1.0 - (s - from) / 260.0).clamp(0.0, 1.0) * 0.95;
				c.line(a, tip, 1.5 * v.zoom * k + 0.2, 1.5 * v.zoom * k + 0.2, [1.0; 3], fade);
				c.line(b, tip, 1.5 * v.zoom * k + 0.2, 1.5 * v.zoom * k + 0.2, [1.0; 3], fade);
			}
			s += gap;
		}
		// The end of it, kept on the edge of the map while it's further off.
		let size = (v.h as f32 / 220.0).clamp(0.8, 2.2);
		let (mut p, _) = see(end).unwrap_or((Vec2::new(cx, 0.0), 1.0));
		let m = 13.0 * size;
		let off = p.y < m || p.x < m || p.x > v.w as f32 - m || p.y > v.h as f32 - m;
		if off {
			let o = Vec2::new(cx, cy);
			let to = end - me;
			let d = Vec2::new(to.dot(r), -to.dot(f)).normalize_or(Vec2::NEG_Y);
			let kx = if d.x.abs() < 1e-4 { 1e9 } else { ((v.w as f32 * 0.5 - m) / d.x.abs()).abs() };
			let ky = if d.y < 0.0 { (cy - m) / -d.y } else { (v.h as f32 - m - cy) / d.y.max(1e-4) };
			p = o + d * kx.min(ky);
		}
		let bob = if off { 0.0 } else { ((t * 3.0).sin() * 0.5 + 0.5) * 2.0 * size };
		pin(&mut c, p - Vec2::Y * bob, size, [0.96, 0.55, 0.08]);
	}
	// ---- you
	let size = (v.h as f32 / 220.0).clamp(0.8, 2.2);
	let me = Vec2::new(cx, cy);
	c.dot(me + Vec2::Y * 1.5, 12.5 * size, [0.0; 3], 0.35);
	c.dot(me, 11.5 * size, [1.0; 3], 1.0);
	c.dot(me, 10.0 * size, col.way, 1.0);
	let a = |x: f32, y: f32| me + Vec2::new(x, y) * size;
	c.fill(&[a(0.0, -7.2), a(5.4, 5.4), a(0.0, 2.6), a(-5.4, 5.4)], [1.0; 3], 1.0);
	c
}

fn woods(p: Vec2) -> bool {
	!(crate::textures::fbm2(p.x / 2600.0 + 3.0, p.y / 2600.0 + 3.0, 16, 3, 501) > 0.56)
}

fn pin(
	c: &mut Canvas,
	p: Vec2,
	k: f32,
	col: [f32; 3]
) {
	let head = p - Vec2::Y * 11.0 * k;
	c.line(head, p, 8.6 * k, 1.2 * k, [1.0; 3], 1.0);
	c.line(head, p, 7.2 * k, 0.4 * k, col, 1.0);
	c.dot(head, 3.0 * k, [1.0; 3], 1.0);
}

/// The arrow for what to do next, white on nothing.
pub fn sign(
	turn: Turn,
	n: usize
) -> Vec<u8> {
	let mut c = Canvas { w: n, h: n, px: vec![[1.0, 1.0, 1.0, 0.0]; n * n] };
	let k = n as f32 / 48.0;
	let p = |x: f32, y: f32| Vec2::new(x, y) * k;
	let mut draw = |line: &[(f32, f32)], head: Option<f32>| {
		for w in line.windows(2) {
			c.line(p(w[0].0, w[0].1), p(w[1].0, w[1].1), 3.1 * k, 3.1 * k, [1.0; 3], 1.0);
		}
		if let Some(a) = head {
			let e = line[line.len() - 1];
			let d = Vec2::new(a.cos(), a.sin());
			let s = Vec2::new(-d.y, d.x);
			let at = Vec2::new(e.0, e.1);
			c.fill(&[(at + d * 12.0) * k, (at + s * 9.5 - d * 1.0) * k, (at - s * 9.5 - d * 1.0) * k], [1.0; 3], 1.0);
		}
	};
	match turn {
		Turn::Left => draw(&[(33.0, 43.0), (33.0, 22.0), (30.0, 18.0), (17.0, 17.0)], Some(PI)),
		Turn::Right => draw(&[(15.0, 43.0), (15.0, 22.0), (18.0, 18.0), (31.0, 17.0)], Some(0.0)),
		Turn::KeepRight => {
			draw(&[(16.0, 43.0), (16.0, 8.0)], None);
			draw(&[(16.0, 34.0), (20.0, 26.0), (30.0, 17.0)], Some(-0.75));
		}
		Turn::Merge => {
			draw(&[(14.0, 43.0), (16.0, 34.0), (24.0, 26.0), (26.0, 18.0)], Some(-PI * 0.5));
		}
		Turn::Arrive => draw(&[(24.0, 43.0), (24.0, 18.0)], Some(-PI * 0.5))
	}
	c.bytes()
}

/// What's next: how far, what, and onto where.
pub fn next_turn(j: &Journey) -> Option<(f32, Turn, &'static str)> {
	let leg = j.leg()?;
	leg.turns.iter().find(|t| t.0 > j.s + 2.0).map(|t| (t.0 - j.s, t.1, t.2)).or(Some((0.0, Turn::Arrive, "")))
}

/// Feet close to, tenths of a mile further off.
pub fn far(m: f32) -> String {
	let ft = m * 3.281;
	if ft < 950.0 {
		format!("{:.0} ft", (ft / 50.0).round().max(0.0) * 50.0)
	} else {
		format!("{:.1} mi", m / 1609.3)
	}
}

pub fn place(stage: Stage) -> &'static str {
	match stage {
		Stage::DriveStore | Stage::Store => "Hollis Hardware",
		Stage::DriveMall | Stage::Mall => "Wintergrove Mall",
		Stage::DriveSchool | Stage::School => "Holloway High",
		_ => "St. Agnes General"
	}
}

pub fn blank(
	images: &mut Assets<Image>,
	w: usize,
	h: usize
) -> Handle<Image> {
	images.add(Image::new_fill(
		Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
		TextureDimension::D2,
		&[0, 0, 0, 0],
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	))
}

pub fn show(
	images: &mut Assets<Image>,
	h: &Handle<Image>,
	data: Vec<u8>
) {
	if let Some(mut i) = images.get_mut(h) {
		i.data = Some(data);
	}
}
