//! Inside the van: slate leather with pale piping, a lacquered dash with two dials in an oval,
//! a wide screen, round chromed vents, a console down the middle, and black patterned seats.

use std::f32::consts::{PI, TAU};

use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::TextureFormat};

use super::{autos::blob, land::Sheet};
use crate::{
	maps::mall::kit::{self, Geo},
	textures::{bake, fbm2, smoothstep, with_mips, worley2, Pbr, Px}
};

/// Where each of you sits, in the van's space: the hollow of the seat.
pub const SEATS: [Vec3; 4] = [
	Vec3::new(-0.40, 0.56, -0.38),
	Vec3::new(0.40, 0.56, -0.38),
	Vec3::new(-0.42, 0.56, 0.62),
	Vec3::new(0.42, 0.56, 0.62)
];
/// Your eyes, from there.
pub const EYE: Vec3 = Vec3::new(0.0, 0.79, -0.02);
/// The steering wheel: its hub, how far it leans back, and its size.
pub const HUB: Vec3 = Vec3::new(-0.40, 0.955, -0.80);
pub const RAKE: f32 = 0.42;
/// How much further round it goes than the road wheels do.
pub const LOCK: f32 = 7.5;
pub const RIM: f32 = 0.186;
/// The two dials: where they are on the panel (from its middle), and how long the needles are.
pub const DIALS: [(f32, f32); 2] = [(-0.092, 0.050), (0.092, 0.050)];
/// The panel they're on: its middle, lean and size.
pub const PANEL: (Vec3, f32, Vec2) = (Vec3::new(-0.40, 1.026, -0.948), 0.30, Vec2::new(0.330, 0.138));
/// The screen in the middle of the dash, the same.
pub const SCREEN: (Vec3, f32, Vec2) = (Vec3::new(0.0, 0.886, -0.920), 0.13, Vec2::new(0.300, 0.138));

pub struct Cabin {
	pub parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
	pub wheel: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
	pub panel: Handle<StandardMaterial>
}

/// (Over the leather's own grain.)
const SLATE: [f32; 4] = [0.085, 0.112, 0.152, 1.0];
const DEEP: [f32; 4] = [0.030, 0.036, 0.048, 1.0];
const BLACK: [f32; 4] = [0.012, 0.013, 0.015, 1.0];
const PIPING: [f32; 4] = [0.50, 0.52, 0.54, 1.0];
const WHITE: [f32; 4] = [1.0; 4];

/// The seats' cloth: black, with rows of small raised lozenges.
fn cloth() -> Pbr {
	bake(1024, 1.0, |u, v| {
		let thread = ((u * 256.0 * PI * 2.0).sin() * 0.5 + 0.5) * ((v * 256.0 * PI * 2.0).sin() * 0.5 + 0.5);
		let row = (v * 40.0).floor();
		let x = (u * 26.0 + (row as i32 % 2) as f32 * 0.5).fract() - 0.5;
		let y = (v * 40.0).fract() - 0.5;
		let leaf = smoothstep(0.04, -0.06, x.abs() * 0.95 + y.abs() * 1.1 - 0.42);
		let wear = fbm2(u, v, 5, 3, 31);
		let c = (0.030 + 0.022 * thread) * (1.0 + 0.95 * leaf) * (0.85 + 0.3 * wear);
		Px { color: to_srgb(Vec3::new(c, c * 1.0, c * 1.05)), height: 0.25 + 0.45 * leaf + 0.22 * thread, rough: 0.93, metal: 0.0 }
	})
}

/// Plain knitted cloth, for the seats' sides.
pub fn knit() -> Pbr {
	bake(512, 0.8, |u, v| {
		let a = (u * 96.0).fract() - 0.5;
		let b = (v * 64.0 + a.abs() * 1.2).fract();
		let loops = smoothstep(0.5, 0.2, (b - 0.5).abs()) * smoothstep(0.5, 0.36, a.abs());
		let c = 0.026 + 0.02 * loops + 0.006 * fbm2(u, v, 6, 3, 8);
		Px { color: to_srgb(Vec3::splat(c)), height: 0.2 + 0.6 * loops, rough: 0.95, metal: 0.0 }
	})
}

/// Leather: white, so what it's on colours it.
pub fn leather() -> Pbr {
	bake(1024, 0.55, |u, v| {
		let w = (fbm2(u, v, 24, 2, 3) - 0.5) * 0.012;
		let (d, e, id) = worley2(u + w, v - w, 78, 9);
		let pebble = smoothstep(0.0, 0.22, e - d);
		let tone = 0.90 + 0.08 * pebble + 0.04 * (id - 0.5) + 0.08 * (fbm2(u, v, 4, 3, 12) - 0.5);
		Px { color: Vec3::splat(tone), height: 0.3 + 0.6 * pebble, rough: 0.56 + 0.10 * (1.0 - pebble), metal: 0.0 }
	})
}

fn to_srgb(c: Vec3) -> Vec3 {
	let s = Color::linear_rgb(c.x, c.y, c.z).to_srgba();
	Vec3::new(s.red, s.green, s.blue)
}

fn byte(c: f32) -> u8 {
	(Color::linear_rgb(c, c, c).to_srgba().red.clamp(0.0, 1.0) * 255.0) as u8
}

/// Words onto a picture, about a point.
fn words(
	px: &mut [[f32; 3]],
	(w, h): (usize, usize),
	text: &str,
	at: Vec2,
	high: usize,
	c: [f32; 3]
) {
	let hand = kit::Hand { font: "BebasNeue-Regular.ttf", space: 0.05, lean: 0.0, mark: kit::Mark::None };
	let (tw, ink) = kit::write(text, hand, high);
	for y in 0..high {
		for x in 0..tw {
			let (i, j) = (at.x - tw as f32 * 0.5 + x as f32, at.y - high as f32 * 0.5 + y as f32);
			if i >= 0.0 && j >= 0.0 && (i as usize) < w && (j as usize) < h {
				let a = ink[y * tw + x];
				let p = &mut px[j as usize * w + i as usize];
				for k in 0..3 {
					p[k] += (c[k] - p[k]) * a;
				}
			}
		}
	}
}

/// The dials' faces, lit from behind: black, the figures pale, a copper ring round each, and
/// the little screen between them.
fn dials(images: &mut Assets<Image>) -> Handle<Image> {
	let (w, h) = (1280usize, (1280.0 * PANEL.2.y / PANEL.2.x) as usize);
	let ppm = w as f32 / PANEL.2.x;
	let mut px = vec![[0.0016f32, 0.0017, 0.002]; w * h];
	let pale = [0.80, 0.78, 0.74];
	let copper = Vec3::new(0.60, 0.30, 0.15);
	for (d, (at, r)) in DIALS.iter().enumerate() {
		let c = Vec2::new(w as f32 * 0.5 + at * ppm, h as f32 * 0.5);
		let r = r * ppm;
		for y in 0..h {
			for x in 0..w {
				let o = Vec2::new(x as f32, y as f32) - c;
				let k = o.length() / r;
				if k > 1.18 {
					continue;
				}
				let a = o.x.atan2(-o.y);
				// Brushed copper, catching the light in two fans; a fine bright line either side.
				let band = smoothstep(0.66, 0.69, k) * smoothstep(1.15, 1.12, k);
				let fan = 0.18 + 0.5 * (a * 1.0 + 0.6).cos().powi(6) + 0.10 * ((a * 240.0).sin() * 0.5 + 0.5);
				let line = smoothstep(0.012, 0.0, (k - 1.14).abs()) + 0.7 * smoothstep(0.010, 0.0, (k - 0.675).abs());
				let p = &mut px[y * w + x];
				for (i, p) in p.iter_mut().enumerate() {
					*p += copper[i] * (band * fan * 0.11 + line * 0.75);
				}
			}
		}
		let (n, sub) = if d == 0 { (12, 2) } else { (8, 5) };
		for i in 0..=n * sub {
			let a = dial_angle(i as f32 / (n * sub) as f32);
			let big = i % sub == 0;
			let col = if d == 1 && i >= 6 * sub { [1.0, 0.06, 0.02] } else { pale };
			let (dir, out) = (Vec2::new(a.sin(), -a.cos()), Vec2::new(a.cos(), a.sin()));
			let (from, half) = if big { (0.95, 2.6f32) } else { (1.02, 1.3) };
			for k in 0..80 {
				let rr = r * (from + (1.11 - from) * k as f32 / 80.0);
				let mut o = -half;
				while o <= half {
					let q = c + dir * rr + out * o;
					if q.x >= 0.0 && q.y >= 0.0 && (q.x as usize) < w && (q.y as usize) < h {
						px[q.y as usize * w + q.x as usize] = col;
					}
					o += 0.5;
				}
			}
			if big {
				let t = if d == 0 { format!("{}", i / sub * 10) } else { format!("{}", i / sub) };
				words(&mut px, (w, h), &t, c + dir * r * 0.82, if d == 0 { 24 } else { 30 }, col);
			}
		}
		words(&mut px, (w, h), if d == 0 { "MPH" } else { "x1000" }, c + Vec2::new(0.0, r * 0.40), 22, [0.45, 0.44, 0.42]);
	}
	let m = Vec2::new(w as f32 * 0.5, h as f32 * 0.5);
	words(&mut px, (w, h), "Range", m - Vec2::new(0.0, 96.0), 28, pale);
	words(&mut px, (w, h), "212 mi", m - Vec2::new(0.0, 40.0), 44, [0.12, 0.85, 0.35]);
	words(&mut px, (w, h), "87,406", m + Vec2::new(0.0, 44.0), 26, [0.5, 0.5, 0.5]);
	words(&mut px, (w, h), "58 F", m + Vec2::new(0.0, 96.0), 26, [0.5, 0.5, 0.5]);
	for x in -86..=86 {
		for y in 0..2 {
			px[(m.y as usize + 6 + y) * w + (m.x as i32 + x) as usize] = [0.35, 0.35, 0.35];
		}
	}
	let data: Vec<u8> = px.iter().flat_map(|c| [byte(c[0]), byte(c[1]), byte(c[2]), 255]).collect();
	let mut i = with_mips(w, h, 4, data, TextureFormat::Rgba8UnormSrgb);
	i.asset_usage = RenderAssetUsages::RENDER_WORLD;
	images.add(i)
}

/// Where a needle points for a share of the dial (from straight up, clockwise).
pub fn dial_angle(k: f32) -> f32 {
	(-130.0 + 260.0 * k.clamp(0.0, 1.0)).to_radians()
}

/// A flat thing on the dash, facing back and up at you: how it's turned.
pub fn facing(lean: f32) -> Quat {
	Quat::from_rotation_x(-lean)
}

/// A round of chrome (or anything) about a point, squashed to `size`.
fn ring(
	g: &mut Geo,
	at: Vec3,
	q: Quat,
	size: Vec2,
	r: f32,
	c: [f32; 4]
) {
	let line: Vec<Vec3> = (0..=48)
		.map(|i| {
			let a = i as f32 / 48.0 * TAU;
			at + q * Vec3::new(a.cos() * size.x, a.sin() * size.y, 0.0)
		})
		.collect();
	g.tube(&line, r, 8, c);
}

/// A flat oval.
fn disc(
	m: &mut Sheet,
	at: Vec3,
	q: Quat,
	size: Vec2,
	c: [f32; 4]
) {
	let n = q * Vec3::Z;
	let mid = m.v(at, n, Vec2::splat(0.5), c);
	for i in 0..=48u32 {
		let a = i as f32 / 48.0 * TAU;
		let o = Vec2::new(a.cos(), a.sin());
		m.v(at + q * (o * size).extend(0.0), n, o * 0.5 + 0.5, c);
		if i > 0 {
			m.idx.extend([mid, mid + i, mid + i + 1]);
		}
	}
}

/// A sheet from rows of points, its faces turned towards `to`.
fn drape(
	m: &mut Sheet,
	rows: &[Vec<Vec3>],
	to: Vec3,
	c: impl Fn(usize, usize) -> [f32; 4]
) {
	let (n, k) = (rows.len(), rows[0].len());
	let first = m.pos.len() as u32;
	let e = |i: usize, j: usize| rows[i.min(n - 1)][j.min(k - 1)];
	let mut sum = 0.0;
	let mut nor = Vec::with_capacity(n * k);
	for i in 0..n {
		for j in 0..k {
			let a = (e(i + 1, j) - e(i.saturating_sub(1), j)).cross(e(i, j + 1) - e(i, j.saturating_sub(1))).normalize_or(Vec3::Y);
			sum += a.dot(to);
			nor.push(a);
		}
	}
	let flip = if sum < 0.0 { -1.0 } else { 1.0 };
	for i in 0..n {
		let mut along = 0.0;
		for j in 0..k {
			if j > 0 {
				along += e(i, j).distance(e(i, j - 1));
			}
			m.v(e(i, j), nor[i * k + j] * flip, Vec2::new(e(i, j).x, along) * 2.4, c(i, j));
		}
	}
	for i in 0..n as u32 - 1 {
		for j in 0..k as u32 - 1 {
			let a = first + i * k as u32 + j;
			let b = a + k as u32;
			if flip > 0.0 {
				m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
			} else {
				m.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
			}
		}
	}
}

pub fn cabin(
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Cabin {
	let (a, b, c) = std::thread::scope(|s| {
		let (a, b, c) = (s.spawn(cloth), s.spawn(knit), s.spawn(leather));
		(a.join().unwrap(), b.join().unwrap(), c.join().unwrap())
	});
	let mut dressed = |set: Pbr, reflect: f32| {
		mats.add(StandardMaterial {
			base_color_texture: Some(images.add(set.albedo)),
			normal_map_texture: Some(images.add(set.normal)),
			metallic_roughness_texture: Some(images.add(set.mr)),
			perceptual_roughness: 1.0,
			metallic: 0.0,
			reflectance: reflect,
			..default()
		})
	};
	let cloth = dressed(a, 0.2);
	let knit = dressed(b, 0.2);
	let hide = dressed(c, 0.42);
	let lacquer = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.14, reflectance: 0.6, ..default() });
	let chrome_m = mats.add(StandardMaterial { base_color: Color::srgb(0.80, 0.81, 0.83), metallic: 1.0, perceptual_roughness: 0.20, ..default() });
	let mirror = mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.47, 0.52), metallic: 1.0, perceptual_roughness: 0.04, ..default() });
	let lit = mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(0.9, 0.86, 0.8), perceptual_roughness: 0.5, ..default() });
	let warn = mats.add(StandardMaterial { base_color: Color::srgb(0.75, 0.02, 0.02), emissive: LinearRgba::rgb(0.10, 0.0, 0.0), perceptual_roughness: 0.4, ..default() });

	// `d` leather and plastic, `l` lacquer, `chrome`, `glow` little lit marks.
	let (mut d, mut l) = (Sheet::default(), Sheet::default());
	let (mut g, mut chrome, mut glow, mut red, mut gloss) = (Geo::default(), Geo::default(), Geo::default(), Geo::default(), Geo::default());

	// ---- the dash, swept across from door to door
	let hood = |x: f32| (-((x + 0.40) / 0.225).powi(4)).exp();
	let bow = |x: f32| -0.045 * (x / 0.86).powi(2);
	let n = 160;
	let xs: Vec<f32> = (0..=n).map(|i| -0.87 + 1.74 * i as f32 / n as f32).collect();
	// Its padded top, over the dials and rolling down at the front.
	let top: Vec<Vec<Vec3>> = xs
		.iter()
		.map(|x| {
			let (k, b) = (hood(*x), bow(*x));
			[
				(0.962f32, 0.0f32, -1.72f32),
				(0.984, 0.0, -1.55),
				(0.990, 0.035, -1.30),
				(0.990, 0.104, -1.12),
				(0.988, 0.138, -1.00),
				(0.984, 0.143, -0.935),
				(0.976, 0.142, -0.912),
				(0.965, 0.139, -0.904),
				(0.956, 0.135, -0.907)
			]
			.iter()
			.map(|(y, up, z)| Vec3::new(*x, y + up * k, z + b * if *z > -1.2 { 1.0 } else { 0.3 }))
			.collect()
		})
		.collect();
	drape(&mut d, &top, Vec3::new(0.0, 1.0, 0.4), |_, _| SLATE);
	// The pale piping along its edge, and the stitches behind.
	let edge: Vec<Vec3> = top.iter().map(|r| r[8] + Vec3::new(0.0, -0.003, 0.0)).collect();
	g.tube(&edge, 0.0062, 8, PIPING);
	for r in top.iter().step_by(1) {
		let p = r[5].lerp(r[4], 0.35);
		g.turned(p + Vec3::Y * 0.0015, Vec3::new(0.0034, 0.0009, 0.0007), Quat::IDENTITY, PIPING);
	}
	// The lacquered face, set back under it.
	let face: Vec<Vec<Vec3>> = xs
		.iter()
		.map(|x| {
			let (k, b) = (hood(*x), bow(*x));
			[(0.958f32, 0.120f32, -0.958f32), (0.935, 0.09, -0.957), (0.90, 0.02, -0.953), (0.85, 0.0, -0.947), (0.812, 0.0, -0.943)]
				.iter()
				.map(|(y, up, z)| Vec3::new(*x, y + up * k, z + b - 0.012 * k))
				.collect()
		})
		.collect();
	drape(&mut l, &face, Vec3::Z, |_, _| [0.030, 0.043, 0.064, 1.0]);
	let strip: Vec<Vec3> = face.iter().map(|r| r[4] + Vec3::new(0.0, 0.0, 0.003)).collect();
	chrome.tube(&strip, 0.0028, 6, WHITE);
	// The roll below that, and the dark underneath down to the floor.
	let roll: Vec<Vec<Vec3>> = xs
		.iter()
		.map(|x| {
			let b = bow(*x);
			let knees = smoothstep(0.12, 0.30, x.abs());
			[
				(0.808f32, -0.950f32),
				(0.800, -0.922),
				(0.775, -0.905),
				(0.745, -0.908),
				(0.722, -0.930),
				(0.700, -0.965 - 0.02 * knees),
				(0.62, -0.985 - 0.04 * knees),
				(0.53, -1.02 - 0.08 * knees),
				(0.42, -1.10 - 0.10 * knees),
				(0.28, -1.16 - 0.10 * knees)
			]
			.iter()
			.map(|(y, z)| Vec3::new(*x, *y, z + b))
			.collect()
		})
		.collect();
	drape(&mut d, &roll, Vec3::Z, |_, j| if j < 5 { SLATE } else { DEEP });

	// ---- the dials, in their oval
	let (at, lean, size) = PANEL;
	let q = facing(lean);
	disc(&mut d, at - q * Vec3::Z * 0.002, q, size * 0.5 + 0.012, BLACK);
	ring(&mut chrome, at + q * Vec3::Z * 0.020, q, size * 0.5 + 0.013, 0.0042, WHITE);
	// (Its inner wall.)
	let wall: Vec<Vec<Vec3>> = (0..=48)
		.map(|i| {
			let a = i as f32 / 48.0 * TAU;
			[-0.004f32, 0.020].iter().map(|z| at + q * Vec3::new(a.cos() * (size.x * 0.5 + 0.012), a.sin() * (size.y * 0.5 + 0.012), *z)).collect()
		})
		.collect();
	drape(&mut d, &wall, Vec3::ZERO, |_, _| BLACK);
	let back: Vec<Vec<Vec3>> = wall.iter().rev().cloned().collect();
	drape(&mut d, &back, Vec3::ZERO, |_, _| BLACK);

	// ---- the wide screen, and the row of switches under it
	let (at, lean, size) = SCREEN;
	let q = facing(lean);
	gloss.turned(at - q * Vec3::Z * 0.0112, Vec3::new(size.x * 0.5 + 0.011, size.y * 0.5 + 0.011, 0.010), q, BLACK);
	for e in [-1.0f32, 1.0] {
		chrome.turned(at + q * Vec3::new(0.0, e * (size.y * 0.5 + 0.0115), -0.004), Vec3::new(size.x * 0.5 + 0.0125, 0.0012, 0.006), q, WHITE);
		chrome.turned(at + q * Vec3::new(e * (size.x * 0.5 + 0.0115), 0.0, -0.004), Vec3::new(0.0012, size.y * 0.5 + 0.0115, 0.006), q, WHITE);
	}
	let bar = Vec3::new(0.0, 0.786, -0.898);
	gloss.turned(bar, Vec3::new(0.160, 0.0125, 0.010), facing(0.12), BLACK);
	for x in [-0.142f32, 0.0, 0.142] {
		chrome.rod(bar + Vec3::new(x, 0.001, 0.008), bar + Vec3::new(x, 0.002, 0.026), 0.0115, 22, WHITE);
		gloss.rod(bar + Vec3::new(x, 0.002, 0.026), bar + Vec3::new(x, 0.002, 0.0272), 0.0088, 22, BLACK);
	}
	for x in [-0.108f32, -0.076, -0.044, 0.044, 0.076, 0.108] {
		g.turned(bar + Vec3::new(x, 0.001, 0.0105), Vec3::new(0.0145, 0.0075, 0.002), facing(0.12), DEEP);
		glow.turned(bar + Vec3::new(x, 0.001, 0.0128), Vec3::new(0.0075, 0.0011, 0.0003), facing(0.12), WHITE);
	}

	// ---- round vents: two in the middle with the clock between, one at each end
	let vents = [-1.0f32, 1.0].into_iter().flat_map(|s| {
		[(Vec3::new(s * 0.074, 0.728, -0.895), 0.036f32, facing(0.0)), (Vec3::new(s * 0.735, 0.888, -0.975), 0.037, Quat::from_rotation_y(-s * 0.22))]
	});
	for (at, r, q) in vents {
		disc(&mut d, at, q, Vec2::splat(r), BLACK);
		ring(&mut chrome, at + q * Vec3::Z * 0.008, q, Vec2::splat(r), 0.0040, WHITE);
		ring(&mut chrome, at + q * Vec3::Z * 0.006, q, Vec2::splat(r * 0.86), 0.0012, WHITE);
		for k in -2..=2 {
			let y = k as f32 * r * 0.31;
			let half = (r * r * 0.72 - y * y).max(0.0).sqrt();
			g.turned(at + q * Vec3::new(0.0, y, 0.004), Vec3::new(half, 0.0011, 0.006), q * Quat::from_rotation_x(0.5), [0.04, 0.042, 0.046, 1.0]);
			if k == 0 {
				chrome.turned(at + q * Vec3::new(0.0, y, 0.0095), Vec3::new(half, 0.0012, 0.001), q, WHITE);
			}
		}
		g.turned(at + q * Vec3::Z * 0.004, Vec3::new(0.0012, r * 0.8, 0.005), q, [0.04, 0.042, 0.046, 1.0]);
	}
	for s in [-1.0f32, 1.0] {
		// (The organ stop that opens it.)
		chrome.rod(Vec3::new(s * 0.680, 0.925, -0.975), Vec3::new(s * 0.680, 0.925, -0.945), 0.004, 10, WHITE);
		chrome.rod(Vec3::new(s * 0.680, 0.925, -0.945), Vec3::new(s * 0.680, 0.925, -0.941), 0.008, 14, WHITE);
	}
	let clock = Vec3::new(0.0, 0.738, -0.893);
	disc(&mut d, clock, Quat::IDENTITY, Vec2::splat(0.019), BLACK);
	ring(&mut chrome, clock + Vec3::Z * 0.004, Quat::IDENTITY, Vec2::splat(0.0205), 0.0028, WHITE);
	for h in 0..12 {
		let a = h as f32 / 12.0 * TAU;
		glow.turned(clock + Vec3::new(a.sin() * 0.0155, a.cos() * 0.0155, 0.001), Vec3::new(0.0005, 0.0018, 0.0003), Quat::from_rotation_z(-a), WHITE);
	}
	for (a, len) in [(1.2f32, 0.009f32), (4.6, 0.013)] {
		glow.turned(clock + Vec3::new(a.sin() * len * 0.5, a.cos() * len * 0.5, 0.002), Vec3::new(0.0006, len * 0.5, 0.0003), Quat::from_rotation_z(-a), WHITE);
	}

	// ---- the console: a lacquered slope down to between the seats
	let slope = |t: f32| Vec3::new(0.0, 0.690 - 0.135 * t - 0.03 * t * t, -0.905 + 0.40 * t);
	let rows: Vec<Vec<Vec3>> = (0..=14)
		.map(|i| {
			let x = -0.118 + 0.236 * i as f32 / 14.0;
			(0..=10).map(|j| slope(j as f32 / 10.0) + Vec3::new(x, 0.004 * (1.0 - (x / 0.118).powi(2)), 0.0)).collect()
		})
		.collect();
	drape(&mut l, &rows, Vec3::Y, |_, _| [0.030, 0.043, 0.064, 1.0]);
	for s in [-1.0f32, 1.0] {
		// Its padded sides, the piping on them.
		let side: Vec<Vec<Vec3>> = (0..=10)
			.map(|j| {
				let p = slope(j as f32 / 10.0);
				[(0.118f32, 0.004f32), (0.126, 0.016), (0.140, 0.018), (0.154, 0.006), (0.160, -0.03), (0.160, -0.40)].iter().map(|(x, y)| p + Vec3::new(s * x, *y, 0.0)).collect()
			})
			.collect();
		drape(&mut d, &side, Vec3::new(s, 1.0, 0.0), |_, j| if j < 4 { SLATE } else { DEEP });
		let pipe: Vec<Vec3> = (0..=10).map(|j| slope(j as f32 / 10.0) + Vec3::new(s * 0.1185, 0.0045, 0.0)).collect();
		chrome.tube(&pipe, 0.0022, 6, WHITE);
	}
	let lie = Quat::from_rotation_x(0.36) * Quat::from_rotation_x(-PI * 0.5);
	let on = |t: f32, x: f32, up: f32| slope(t) + Vec3::new(x, 0.004 + up, 0.0);
	gloss.turned(on(0.47, 0.0, 0.001), Vec3::new(0.092, 0.118, 0.0035), lie, BLACK);
	for s in [-1.0f32, 1.0] {
		// Two heater knobs, then the switches.
		let k = on(0.24, s * 0.066, 0.004);
		let up = lie * Vec3::Z;
		chrome.rod(k, k + up * 0.020, 0.0165, 24, WHITE);
		gloss.rod(k + up * 0.020, k + up * 0.0212, 0.0135, 24, BLACK);
		glow.turned(k + up * 0.0215, Vec3::new(0.006, 0.0016, 0.0003), lie, [1.0, 0.75, 0.4, 1.0]);
		for r in 0..5 {
			for c in 0..2 {
				let p = on(0.37 + r as f32 * 0.055, s * (0.050 + c as f32 * 0.030), 0.0055);
				g.turned(p, Vec3::new(0.0135, 0.0092, 0.002), lie, DEEP);
				glow.turned(p + up * 0.0022, Vec3::new(0.0045, 0.0007, 0.0003), lie, if (r + c) % 4 == 1 { [1.0, 0.45, 0.05, 1.0] } else { WHITE });
			}
		}
	}
	// The gear lever, out of its slot.
	let foot = on(0.42, 0.0, 0.004);
	chrome.turned(foot, Vec3::new(0.022, 0.050, 0.0025), lie, WHITE);
	g.turned(foot + Vec3::Y * 0.002, Vec3::new(0.018, 0.046, 0.0025), lie, BLACK);
	let tilt = Quat::from_rotation_x(0.22);
	blob(&mut d, foot + tilt * Vec3::Y * 0.025, Vec3::new(0.020, 0.030, 0.024), tilt, 0.4, DEEP);
	chrome.rod(foot + tilt * Vec3::Y * 0.04, foot + tilt * Vec3::Y * 0.085, 0.0075, 14, WHITE);
	blob(&mut d, foot + tilt * Vec3::Y * 0.110, Vec3::new(0.0195, 0.040, 0.025), tilt, 0.42, SLATE);
	ring(&mut chrome, foot + tilt * Vec3::Y * 0.142, tilt * Quat::from_rotation_x(-PI * 0.5), Vec2::splat(0.0135), 0.0018, WHITE);
	gloss.rod(foot + tilt * Vec3::Y * 0.142, foot + tilt * Vec3::Y * 0.1465, 0.0125, 20, BLACK);
	for (i, c) in [WHITE, WHITE, [1.0, 0.1, 0.05, 1.0]].into_iter().enumerate() {
		glow.turned(foot + Vec3::new(-0.029, 0.003 - i as f32 * 0.004, -0.014 + i as f32 * 0.014), Vec3::new(0.0022, 0.0028, 0.0003), lie, c);
	}
	// The starter, in its knurled ring.
	let st = on(0.76, 0.0, 0.004);
	let up = lie * Vec3::Z;
	chrome.rod(st, st + up * 0.010, 0.024, 28, WHITE);
	gloss.rod(st + up * 0.010, st + up * 0.0115, 0.0175, 24, BLACK);
	// The armrest behind it, two rows of stitches down it.
	blob(&mut d, Vec3::new(0.0, 0.555, -0.30), Vec3::new(0.105, 0.055, 0.215), Quat::from_rotation_x(0.03), 0.68, SLATE);
	for s in [-1.0f32, 1.0] {
		for i in 0..34 {
			g.turned(Vec3::new(s * 0.0065, 0.6105, -0.46 + i as f32 * 0.0096), Vec3::new(0.0006, 0.0008, 0.0034), Quat::IDENTITY, PIPING);
		}
	}
	g.bx(Vec3::new(-0.10, 0.28, -0.50), Vec3::new(0.10, 0.52, -0.09), DEEP);

	// ---- the glovebox: its line, and its catch
	let zf = |y: f32, x: f32| bow(x) + if y > 0.70 { -0.905 } else { -0.985 };
	for (a, b) in [((0.23f32, 0.700f32), (0.80f32, 0.700f32)), ((0.23, 0.555), (0.80, 0.555))] {
		let line: Vec<Vec3> = (0..=10)
			.map(|i| {
				let x = a.0 + (b.0 - a.0) * i as f32 / 10.0;
				Vec3::new(x, a.1, zf(a.1, x) - 0.012 - if a.1 < 0.6 { 0.055 } else { 0.0 })
			})
			.collect();
		g.tube(&line, 0.0022, 5, BLACK);
	}
	chrome.turned(Vec3::new(0.46, 0.765, -0.916), Vec3::new(0.036, 0.0085, 0.004), facing(-0.1), WHITE);
	gloss.turned(Vec3::new(0.46, 0.765, -0.9125), Vec3::new(0.032, 0.0062, 0.003), facing(-0.1), BLACK);

	// ---- the column, its stalks, the pedals, the floor
	let axis = facing(RAKE) * Vec3::Z;
	g.rod(HUB - axis * 0.30, HUB - axis * 0.055, 0.040, 18, DEEP);
	for s in [-1.0f32, 1.0] {
		let a = HUB - axis * 0.075;
		let b = a + Vec3::new(s * 0.135, 0.012, 0.0);
		g.rod(a, b, 0.0062, 10, BLACK);
		chrome.rod(a + (b - a) * 0.90, b + Vec3::new(s * 0.022, 0.002, 0.0), 0.0085, 14, WHITE);
	}
	for (x, w, h) in [(-0.44f32, 0.050f32, 0.036f32), (-0.30, 0.022, 0.085)] {
		let p = Vec3::new(x, 0.42, -1.10);
		g.turned(p, Vec3::new(w, h, 0.007), Quat::from_rotation_x(-0.6), BLACK);
		chrome.turned(p + Vec3::new(0.0, 0.004, 0.006), Vec3::new(w * 0.8, 0.002, 0.004), Quat::from_rotation_x(-0.6), WHITE);
	}
	g.bx(Vec3::new(-0.88, 0.26, -1.4), Vec3::new(0.88, 0.285, 1.95), BLACK);
	g.bx(Vec3::new(-0.86, 0.28, -0.70), Vec3::new(0.86, 0.34, 0.0), BLACK);

	// ---- the doors: a sweep of pale trim, the armrest, the speaker, the handle
	for s in [-1.0f32, 1.0] {
		for (z0, front) in [(-0.45f32, true), (0.68, false)] {
			blob(&mut d, Vec3::new(s * 0.795, 0.725, z0), Vec3::new(0.055, 0.030, 0.25), Quat::from_rotation_x(0.04), 0.55, SLATE);
			let sweep: Vec<Vec3> = (0..=14)
				.map(|i| {
					let t = i as f32 / 14.0;
					Vec3::new(s * (0.818 - 0.012 * (t * PI).sin()), 0.40 + 0.44 * t.powf(0.7), z0 - 0.34 + 0.16 * (t * PI * 0.5).cos() - 0.02)
				})
				.collect();
			if front {
				g.tube(&sweep, 0.010, 8, PIPING);
			}
			let sp = Vec3::new(s * 0.822, 0.47, z0 + 0.02);
			let q = Quat::from_rotation_y(-s * PI * 0.5);
			disc(&mut d, sp, q, Vec2::new(0.085, 0.085), BLACK);
			ring(&mut chrome, sp, q, Vec2::splat(0.086), 0.0026, WHITE);
			for r in 1..6 {
				ring(&mut g, sp + q * Vec3::Z * 0.001, q, Vec2::splat(r as f32 * 0.0145), 0.0011, [0.05, 0.05, 0.055, 1.0]);
			}
			chrome.rod(Vec3::new(s * 0.792, 0.845, z0 - 0.14), Vec3::new(s * 0.792, 0.845, z0 - 0.05), 0.0055, 10, WHITE);
			for k in 0..3 {
				gloss.turned(Vec3::new(s * 0.785, 0.757, z0 - 0.16 + k as f32 * 0.035), Vec3::new(0.010, 0.003, 0.012), Quat::IDENTITY, BLACK);
			}
		}
	}
	// Cup holder bottle? No: tidy. Overhead: the panel with its lamps, the mirror under it, visors.
	blob(&mut d, Vec3::new(0.0, 1.615, -0.60), Vec3::new(0.125, 0.028, 0.095), Quat::from_rotation_x(0.22), 0.72, DEEP);
	let oh = Quat::from_rotation_x(0.22) * Quat::from_rotation_x(PI * 0.5);
	let under = Vec3::new(0.0, 1.586, -0.595);
	gloss.turned(under, Vec3::new(0.052, 0.026, 0.004), oh, BLACK);
	glow.turned(under - Vec3::Y * 0.0045 + Vec3::Z * 0.012, Vec3::new(0.022, 0.0022, 0.0004), oh, [1.0, 0.35, 0.05, 1.0]);
	for s in [-1.0f32, 1.0] {
		chrome.rod(under + Vec3::new(s * 0.085, 0.006, 0.0), under + Vec3::new(s * 0.085, -0.005, 0.0), 0.0165, 20, WHITE);
		gloss.rod(under + Vec3::new(s * 0.085, -0.004, 0.0), under + Vec3::new(s * 0.085, -0.006, 0.0), 0.0125, 20, [0.4, 0.4, 0.38, 1.0]);
		blob(&mut d, Vec3::new(s * 0.40, 1.578, -0.70), Vec3::new(0.21, 0.012, 0.080), Quat::from_rotation_x(0.35), 0.85, DEEP);
	}
	let glass = Vec3::new(0.0, 1.470, -0.735);
	let yaw = Quat::from_rotation_y(-0.30) * Quat::from_rotation_x(0.10);
	blob(&mut d, glass + Vec3::new(0.0, 0.065, -0.005), Vec3::new(0.032, 0.040, 0.030), Quat::IDENTITY, 0.4, BLACK);
	blob(&mut d, glass, Vec3::new(0.127, 0.036, 0.016), yaw, 0.66, BLACK);
	let mut m = Geo::default();
	m.turned(glass + yaw * Vec3::Z * 0.0165, Vec3::new(0.114, 0.0275, 0.0008), yaw, WHITE);

	// ---- the seats: patterned down the middle, plain at the sides
	let (mut seat, mut sides) = (Sheet::default(), Sheet::default());
	let mut chair = |at: Vec3, wide: f32, front: bool| {
		let lean = Quat::from_rotation_x(0.21);
		let flat = Quat::from_rotation_x(0.09);
		let mid = wide - 0.085;
		blob(&mut sides, at + Vec3::new(0.0, -0.085, -0.15), Vec3::new(wide, 0.080, 0.265), flat, 0.66, WHITE);
		blob(&mut seat, at + Vec3::new(0.0, -0.066, -0.155), Vec3::new(mid, 0.078, 0.245), flat, 0.74, WHITE);
		blob(&mut sides, at + lean * Vec3::new(0.0, 0.285, 0.165), Vec3::new(wide, 0.335, 0.070), lean, 0.70, WHITE);
		blob(&mut seat, at + lean * Vec3::new(0.0, 0.275, 0.140), Vec3::new(mid, 0.290, 0.070), lean, 0.78, WHITE);
		for e in [-1.0f32, 1.0] {
			blob(&mut sides, at + flat * Vec3::new(e * (wide - 0.040), -0.045, -0.14), Vec3::new(0.055, 0.068, 0.245), flat, 0.45, WHITE);
			blob(&mut sides, at + lean * Vec3::new(e * (wide - 0.040), 0.255, 0.105), Vec3::new(0.056, 0.275, 0.075), lean * Quat::from_rotation_y(-e * 0.25), 0.45, WHITE);
			// The seam between.
			let seam: Vec<Vec3> = (0..=12).map(|i| at + lean * Vec3::new(e * (mid - 0.006), 0.02 + 0.52 * i as f32 / 12.0, 0.079)).collect();
			g.tube(&seam, 0.0016, 4, BLACK);
		}
		let heads: &[f32] = if wide > 0.5 { &[-0.42, 0.0, 0.42] } else { &[0.0] };
		for x in heads {
			blob(&mut sides, at + lean * Vec3::new(*x, 0.735, 0.145), Vec3::new(0.128, 0.098, 0.050), lean, 0.52, WHITE);
			for e in [-1.0f32, 1.0] {
				chrome.rod(at + lean * Vec3::new(x + e * 0.048, 0.58, 0.155), at + lean * Vec3::new(x + e * 0.048, 0.67, 0.150), 0.0058, 10, WHITE);
			}
		}
		g.bx(at + Vec3::new(-wide * 0.85, -0.28, -0.34), at + Vec3::new(wide * 0.85, -0.13, 0.12), BLACK);
		// The buckle, red; the belt, up to the pillar.
		let s = at.x.signum();
		if at.x.abs() > 0.1 {
			let b = at + Vec3::new(-s * (wide + 0.012), -0.02, 0.05);
			g.turned(b - Vec3::Y * 0.05, Vec3::new(0.008, 0.06, 0.012), Quat::from_rotation_x(-0.2), BLACK);
			red.turned(b + Vec3::new(0.0, 0.016, -0.004), Vec3::new(0.0075, 0.014, 0.011), Quat::from_rotation_x(-0.2), WHITE);
			let top = Vec3::new(s * 0.775, 1.22, at.z + 0.24);
			g.turned(top, Vec3::new(0.012, 0.035, 0.022), Quat::IDENTITY, DEEP);
			let low = Vec3::new(s * 0.80, 0.42, at.z + 0.22);
			let mid = (top + low) * 0.5;
			g.turned(mid, Vec3::new(0.0012, top.distance(low) * 0.5, 0.022), Quat::from_rotation_arc(Vec3::Y, (top - low).normalize()), [0.05, 0.05, 0.052, 1.0]);
		}
		let _ = front;
	};
	for (i, p) in SEATS.iter().enumerate() {
		chair(*p, 0.255, i < 2);
	}
	chair(Vec3::new(0.0, 0.56, 1.50), 0.70, false);

	// ---- the steering wheel, about its own hub, facing +z
	let (mut w, mut wc, mut wg, mut wl) = (Sheet::default(), Geo::default(), Geo::default(), Geo::default());
	let (nu, nv) = (84usize, 14usize);
	let first = w.pos.len() as u32;
	for i in 0..=nu {
		let a = i as f32 / nu as f32 * TAU;
		let o = Vec3::new(a.cos(), a.sin(), 0.0);
		// (Thicker where your thumbs rest.)
		let r = 0.0150 + 0.0022 * (-((a.sin() - 0.30) / 0.22).powi(2)).exp();
		for j in 0..=nv {
			let b = j as f32 / nv as f32 * TAU;
			let nn = o * b.cos() + Vec3::Z * b.sin();
			w.v(o * RIM + nn * r * Vec3::new(1.0, 1.0, 1.15), nn, Vec2::new(a * RIM, b * 0.016) * 2.4, SLATE);
		}
	}
	for i in 0..nu as u32 {
		for j in 0..nv as u32 {
			let a = first + i * (nv as u32 + 1) + j;
			let b = a + nv as u32 + 1;
			w.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
		}
	}
	// The pale stitching round the inside of the rim, zig-zag.
	for i in 0..150 {
		let a = i as f32 / 150.0 * TAU;
		let o = Vec3::new(a.cos(), a.sin(), 0.0);
		let r = RIM - 0.0135;
		wg.turned(
			o * r + Vec3::Z * 0.0085,
			Vec3::new(0.0005, 0.0034, 0.0005),
			Quat::from_rotation_z(a + if i % 2 == 0 { 0.7 } else { -0.7 }),
			PIPING
		);
	}
	// The hub, round, a ring on it and nothing in the ring.
	blob(&mut w, Vec3::new(0.0, 0.0, -0.004), Vec3::new(0.064, 0.064, 0.034), Quat::IDENTITY, 0.14, SLATE);
	ring(&mut wc, Vec3::new(0.0, 0.0, 0.0215), Quat::IDENTITY, Vec2::splat(0.046), 0.0017, WHITE);
	for s in [-1.0f32, 1.0] {
		// The spokes at either side, the switches let into them.
		blob(&mut w, Vec3::new(s * 0.110, 0.012, -0.006), Vec3::new(0.070, 0.026, 0.013), Quat::IDENTITY, 0.66, SLATE);
		wl.turned(Vec3::new(s * 0.106, 0.012, 0.0062), Vec3::new(0.034, 0.018, 0.0024), Quat::IDENTITY, BLACK);
		for e in [-1.0f32, 1.0] {
			wc.turned(Vec3::new(s * 0.106, 0.012 + e * 0.0184, 0.0062), Vec3::new(0.0345, 0.0007, 0.0028), Quat::IDENTITY, WHITE);
			wc.turned(Vec3::new(s * (0.106 + e * 0.0345), 0.012, 0.0062), Vec3::new(0.0007, 0.0184, 0.0028), Quat::IDENTITY, WHITE);
			wg.turned(Vec3::new(s * 0.106 + e * 0.015, 0.012, 0.0092), Vec3::new(0.0035, 0.0008, 0.0004), Quat::IDENTITY, PIPING);
			wg.turned(Vec3::new(s * 0.106, 0.012 + e * 0.009, 0.0092), Vec3::new(0.0008, 0.003, 0.0004), Quat::IDENTITY, PIPING);
		}
		// And the two going down, drawing together.
		let (a, b) = (Vec3::new(s * 0.032, -0.048, -0.008), Vec3::new(s * 0.022, -RIM + 0.004, -0.002));
		let q = Quat::from_rotation_arc(Vec3::NEG_Y, (b - a).normalize());
		blob(&mut w, (a + b) * 0.5, Vec3::new(0.0155, a.distance(b) * 0.56, 0.011), q, 0.7, SLATE);
	}
	wc.turned(Vec3::new(0.0, -RIM + 0.004, 0.0165), Vec3::new(0.0125, 0.0125, 0.0015), Quat::IDENTITY, WHITE);

	let faces = dials(images);
	let panel = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		emissive_texture: Some(faces),
		emissive: LinearRgba::rgb(1.5, 1.5, 1.5),
		perceptual_roughness: 0.25,
		reflectance: 0.3,
		..default()
	});
	let mut solid = |g: Geo, meshes: &mut Assets<Mesh>| {
		let mut s = Sheet::default();
		s.take(g);
		meshes.add(s.kept(false))
	};
	d.take(g);
	w.take(wg);
	let parts = vec![
		(meshes.add(d.kept(true)), hide.clone()),
		(meshes.add(l.kept(false)), lacquer.clone()),
		(solid(gloss, meshes), lacquer.clone()),
		(meshes.add(seat.kept(true)), cloth),
		(meshes.add(sides.kept(true)), knit),
		(solid(chrome, meshes), chrome_m.clone()),
		(solid(m, meshes), mirror),
		(solid(glow, meshes), lit),
		(solid(red, meshes), warn),
	];
	let wheel = vec![(meshes.add(w.kept(true)), hide), (solid(wc, meshes), chrome_m), (solid(wl, meshes), lacquer)];
	Cabin { parts, wheel, panel }
}
