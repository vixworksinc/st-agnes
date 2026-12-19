//! Hollis Hardware: the stop on the way, for gloves and masks and the rest. The shed behind its
//! gable front, racks to the roof down either side, and the five things on the list.
//!
//! Everything's laid out from the middle of its front wall: +x along it, +z in through the door.

use std::f32::consts::{PI, TAU};

use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, prelude::*, render::render_resource::TextureFormat};

use super::{
	autos::{blob, lathe, Garage},
	drive::Block,
	land::{Country, Sheet},
	paint::{self, Words},
	roads::{Site, STORE, STORE_LOT},
	Journey, Laid, Stage
};
use crate::{
	maps::mall::kit::{self, rgb, Geo},
	textures::{bake, fbm2, smoothstep, with_mips, worley2, Pbr, Px, Rng},
	world::{Aabb, Colliders}
};

const HALF: f32 = 15.0;
const DEEP: f32 = 25.0;
const ROOF: f32 = 5.7;
/// The gable's face is this far out over the pavement.
const PORCH: f32 = 4.0;

/// What's on the list: what to call it, and where it lies.
pub const LIST: [(&str, &str, Vec3); 5] = [
	("work gloves", "WORK GLOVES", Vec3::new(1.55, 0.96, 6.4)),
	("ski masks", "SKI MASKS", Vec3::new(-1.55, 0.96, 11.6)),
	("head torches", "HEAD TORCHES", Vec3::new(5.75, 0.96, 20.2)),
	("crowbar", "PRY BARS", Vec3::new(-6.9, 0.96, 18.8)),
	("holdalls", "HOLDALLS", Vec3::new(-6.9, 0.96, 7.2))
];

/// What you've got so far.
#[derive(Resource, Default)]
pub struct Basket {
	pub got: [bool; 5],
	/// The store's walls are in the way of you (its place in the list of what's solid).
	walls:   Option<(usize, usize)>
}

impl Basket {
	pub fn done(&self) -> bool {
		self.got.iter().all(|g| *g)
	}
}

#[derive(Component)]
pub struct Goods(pub usize);
#[derive(Component)]
pub struct Tube;
/// The ones that throw shadows, while you're there to see them.
#[derive(Component)]
pub struct Casts;

/// Cars that aren't going anywhere: (which of the garage's, its paint, where, which way).
const PARKED: [(usize, usize, f32, f32, f32); 3] = [(0, 4, 1.2, -9.4, 0.02), (1, 1, 7.6, -9.3, PI + 0.03), (2, 1, 19.4, -9.0, -0.02)];

/// Them, to drive into.
pub fn parked() -> impl Iterator<Item = Block> {
	PARKED.into_iter().map(|(_, _, x, z, yaw)| Block { at: STORE + Vec2::new(x, z), yaw, half: 0.95, long: (2.4, 2.4), vel: Vec2::ZERO })
}

// ---- pictures ------------------------------------------------------------------------------

/// Sand thrown at wet render.
fn stucco() -> Pbr {
	bake(1024, 1.3, |u, v| {
		let (d, _, id) = worley2(u, v, 150, 7);
		let blob = smoothstep(0.75, 0.15, d) * (0.5 + 0.5 * id);
		let fine = fbm2(u, v, 190, 3, 8);
		let big = fbm2(u, v, 3, 4, 9);
		let c = Vec3::new(0.735, 0.685, 0.60) * (0.90 + 0.10 * big + 0.07 * (blob - 0.4) + 0.05 * (fine - 0.5));
		Px { color: c, height: 0.3 + 0.45 * blob + 0.3 * fine, rough: 0.93, metal: 0.0 }
	})
}

/// A concrete floor, ground and sealed, with the joints sawn in it.
fn slab() -> Pbr {
	bake(2048, 0.35, |u, v| {
		let big = fbm2(u, v, 5, 5, 21);
		let mid = fbm2(u, v, 24, 4, 22);
		let (d, _, id) = worley2(u, v, 210, 23);
		let grit = smoothstep(0.35, 0.1, d) * ((id * 5.0).fract() < 0.4) as u8 as f32;
		let joint = [u, v].iter().map(|t| ((t * 2.0).fract() - 0.5).abs()).map(|e| smoothstep(0.4990, 0.4996, e)).fold(0.0, f32::max);
		let scuff = smoothstep(0.62, 0.72, fbm2(u * 1.0, v, 60, 2, 24)) * 0.5;
		let c = 0.37 + 0.13 * (big - 0.5) + 0.09 * (mid - 0.5) + 0.05 * grit * (id - 0.4);
		let c = Vec3::new(c * 0.985, c, c * 1.015) * (1.0 - 0.6 * joint);
		Px { color: c, height: 0.6 - 0.5 * joint + 0.01 * mid, rough: 0.178 + 0.03 * big + 0.012 * scuff + 0.4 * joint, metal: 0.0 }
	})
}

/// Rough-sawn boards.
fn boards() -> Pbr {
	bake(1024, 0.8, |u, v| {
		let plank = (v * 6.0).floor();
		let e = ((v * 6.0).fract() - 0.5).abs();
		let shift = plank * 0.37;
		let grain = fbm2(u * 1.0 + shift, v * 16.0, 10, 4, 41 + plank as u32);
		let ring = ((grain * 26.0 + u * 3.0).sin() * 0.5 + 0.5).powi(2);
		let c = Vec3::new(0.70, 0.49, 0.29) * (0.78 + 0.22 * grain + 0.10 * ring) * (0.92 + 0.14 * (shift * 3.7).fract());
		let gap = smoothstep(0.47, 0.495, e);
		Px { color: c * (1.0 - 0.7 * gap), height: 0.6 + 0.2 * ring - 0.5 * gap, rough: 0.72, metal: 0.0 }
	})
}

const CELLS: usize = 4;
/// Sixteen sides of boxes: cartons taped and labelled, and what's printed in colour.
fn boxes(images: &mut Assets<Image>) -> Handle<Image> {
	const N: usize = 512;
	let names = ["FRAGILE", "KESTREL TOOLS", "QTY 24", "BRANNOCK", "THIS SIDE UP", "OAKHURST MFG", "POWERHAUS", "VOLTAR 18V", "AQUASEAL", "RED FOX", "LUMEN", "GREENLINE", "IRONJAW", "SWITCHGEAR", "SATIN WHITE", "FIXINGS"];
	let faces = super::land::par(CELLS * CELLS, |k| {
		let mut rng = Rng::new(300 + k as u64);
		let back = match k {
			0..=5 => Vec3::new(0.64, 0.46, 0.29) * (0.88 + 0.05 * k as f32),
			6 | 7 => Vec3::new(0.95, 0.70, 0.06),
			8 => Vec3::new(0.08, 0.24, 0.58),
			9 => Vec3::new(0.70, 0.08, 0.07),
			10 => Vec3::new(0.90, 0.90, 0.88),
			11 => Vec3::new(0.12, 0.40, 0.18),
			12 => Vec3::new(0.07, 0.07, 0.08),
			13 => Vec3::new(0.52, 0.56, 0.60),
			14 => Vec3::new(0.86, 0.87, 0.89),
			_ => Vec3::new(0.80, 0.45, 0.10)
		};
		let carton = k < 6;
		let mut px: Vec<Vec3> = (0..N * N)
			.map(|i| {
				let (u, v) = ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
				let n = fbm2(u, v, 6, 4, k as u32 + 60);
				let flute = if carton { ((u * 190.0 * PI).sin() * 0.5 + 0.5) * 0.02 } else { 0.0 };
				let edge = u.min(v).min(1.0 - u).min(1.0 - v);
				let worn = smoothstep(0.016, 0.0, edge) * 0.14;
				back * (0.92 + 0.14 * (n - 0.3) - flute) + Vec3::splat(if carton { -worn * 0.5 } else { worn })
			})
			.collect();
		let mut fill = |x: std::ops::Range<f32>, y: std::ops::Range<f32>, c: Vec3, a: f32| {
			for j in (y.start * N as f32) as usize..(y.end * N as f32) as usize {
				for i in (x.start * N as f32) as usize..(x.end * N as f32) as usize {
					let p = &mut px[j.min(N - 1) * N + i.min(N - 1)];
					*p = p.lerp(c, a);
				}
			}
		};
		if carton {
			// Tape down the middle and over the top; a label, and the bars on it.
			fill(0.46..0.54, 0.0..1.0, back * 1.16, 0.6);
			fill(0.0..1.0, 0.0..0.004, back * 0.4, 0.8);
			let (x, y) = (rng.range(0.06, 0.12), rng.range(0.10, 0.5));
			fill(x..x + 0.30, y..y + 0.24, Vec3::splat(0.90), 1.0);
			for b in 0..22 {
				let bx = x + 0.02 + b as f32 * 0.0118;
				if rng.chance(0.6) {
					fill(bx..bx + rng.range(0.004, 0.009), y + 0.13..y + 0.22, Vec3::splat(0.06), 1.0);
				}
			}
			for l in 0..4 {
				fill(x + 0.02..x + rng.range(0.14, 0.27), y + 0.02 + l as f32 * 0.025..y + 0.03 + l as f32 * 0.025, Vec3::splat(0.2), 0.8);
			}
		} else {
			// A band, a pale panel, small print.
			let band = if back.element_sum() > 2.0 { Vec3::new(0.08, 0.20, 0.45) } else if k == 6 || k == 7 { Vec3::splat(0.05) } else { Vec3::new(0.94, 0.92, 0.88) };
			fill(0.0..1.0, 0.60..0.84, band, 1.0);
			fill(0.08..0.50, 0.64..0.80, Vec3::splat(0.5), 0.5);
			for l in 0..5 {
				fill(0.56..0.56 + rng.range(0.14, 0.34), 0.645 + l as f32 * 0.03..0.655 + l as f32 * 0.03, back * 0.5 + 0.2, 0.9);
			}
		}
		let hand = kit::Hand { font: "BebasNeue-Regular.ttf", space: 0.02, lean: if carton { 0.0 } else { 0.12 }, mark: kit::Mark::None };
		let mut h = if carton { 54 } else { 110 };
		let (mut w, mut ink) = kit::write(names[k], hand, h);
		if w > N * 86 / 100 {
			h = h * N * 86 / 100 / w;
			(w, ink) = kit::write(names[k], kit::Hand { font: "BebasNeue-Regular.ttf", space: 0.02, lean: if carton { 0.0 } else { 0.12 }, mark: kit::Mark::None }, h);
		}
		let c = if carton { Vec3::new(0.16, 0.11, 0.08) } else if back.element_sum() > 1.6 { Vec3::splat(0.04) } else { Vec3::splat(0.95) };
		let (x0, y0) = ((N - w) / 2, if carton { N * 80 / 100 } else { N * 26 / 100 });
		for y in 0..h.min(N - y0) {
			for x in 0..w {
				let p = &mut px[(y + y0) * N + x + x0];
				*p = p.lerp(c, ink[y * w + x] * if carton { 0.75 } else { 1.0 });
			}
		}
		px
	});
	let side = N * CELLS;
	let mut data = vec![255u8; side * side * 4];
	for (k, f) in faces.iter().enumerate() {
		let (cx, cy) = (k % CELLS * N, k / CELLS * N);
		for (i, c) in f.iter().enumerate() {
			let o = ((cy + i / N) * side + cx + i % N) * 4;
			for (b, v) in c.to_array().iter().enumerate() {
				data[o + b] = (v.clamp(0.0, 1.0) * 255.0) as u8;
			}
		}
	}
	let mut i = with_mips(side, side, 4, data, TextureFormat::Rgba8UnormSrgb);
	i.asset_usage = RenderAssetUsages::RENDER_WORLD;
	images.add(i)
}

// ---- pieces --------------------------------------------------------------------------------

/// A box with one of the printed sides on it all round.
fn carton(
	m: &mut Sheet,
	at: Vec3,
	half: Vec3,
	yaw: f32,
	cell: usize,
	shade: f32
) {
	let q = Quat::from_rotation_y(yaw);
	let o = Vec2::new((cell % CELLS) as f32, (cell / CELLS) as f32) / CELLS as f32;
	for (n, r) in [(Vec3::X, Vec3::NEG_Z), (Vec3::NEG_X, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::NEG_X), (Vec3::Y, Vec3::X)] {
		let up = if n == Vec3::Y { Vec3::NEG_Z } else { Vec3::Y };
		let first = m.pos.len() as u32;
		for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
			let p = (n + r * a + up * b) * half;
			let uv = o + Vec2::new(0.008 + 0.984 * (a * 0.5 + 0.5), 0.008 + 0.984 * (0.5 - b * 0.5)) / CELLS as f32;
			// (Darker low down, where it sits among the others.)
			let s = shade * if b < 0.0 && n != Vec3::Y { 0.66 } else { 1.0 };
			m.v(at + q * p, q * n, uv, [s, s, s, 1.0]);
		}
		m.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
	}
}

struct Bits {
	cards: Sheet,
	wood:  Geo,
	metal: Geo,
	plain: Sheet
}

/// A run of racking from z0 to z1, its front at `x` and its goods facing `face` (±1 along x).
fn rack(
	b: &mut Bits,
	rng: &mut Rng,
	cols: &mut Vec<Aabb>,
	x: f32,
	face: f32,
	(z0, z1): (f32, f32),
	tyres: bool
) {
	const D: f32 = 1.15;
	let back = x - face * D;
	cols.push(Aabb::new(Vec3::new(x, 0.0, z0), Vec3::new(back, 5.0, z1)));
	let steel = rgb(38, 54, 62);
	let bays = ((z1 - z0) / 2.6).round().max(1.0);
	let bay = (z1 - z0) / bays;
	for i in 0..=bays as usize {
		let z = z0 + bay * i as f32;
		for px in [x - face * 0.05, back + face * 0.05] {
			b.metal.bx(Vec3::new(px - 0.04, 0.0, z - 0.035), Vec3::new(px + 0.04, 4.35, z + 0.035), steel);
		}
		for k in 0..5 {
			let y = 0.2 + k as f32 * 0.82;
			b.metal.rod(Vec3::new(x - face * 0.06, y, z), Vec3::new(back + face * 0.06, y + 0.7, z), 0.014, 6, steel);
		}
	}
	// The back of it, and what's under the bottom shelf, in the dark.
	b.metal.bx(Vec3::new(back, 0.0, z0 + 0.03), Vec3::new(back + face * 0.012, 4.2, z1 - 0.03), rgb(46, 40, 36));
	if !tyres {
		b.metal.bx(Vec3::new(x - face * 0.10, 0.0, z0), Vec3::new(back, 0.06, z1), rgb(14, 13, 12));
	}
	let levels = [0.10f32, 1.12, 1.94, 2.76, 3.58];
	for (l, y) in levels.into_iter().enumerate() {
		if tyres && l == 0 {
			continue;
		}
		// The boards, and the beam along the front with its price tickets.
		b.wood.bx(Vec3::new(x - face * 0.02, y - 0.035, z0), Vec3::new(back, y, z1), [1.0; 4]);
		b.wood.bx(Vec3::new(x, y - 0.12, z0), Vec3::new(x - face * 0.045, y, z1), [0.97, 0.82, 0.66, 1.0]);
		let mut z = z0 + 0.3;
		while z < z1 - 0.2 {
			b.plain.take({
				let mut g = Geo::default();
				g.bx(Vec3::new(x + face * 0.004, y - 0.095, z), Vec3::new(x, y - 0.03, z + 0.11), if rng.chance(0.2) { rgb(240, 200, 40) } else { rgb(235, 235, 230) });
				g
			});
			z += rng.range(0.4, 1.0);
		}
		let room = levels.get(l + 1).map_or(1.15, |n| n - y - 0.16);
		let mut z = z0 + 0.10;
		// A good few of one thing, then a good few of another.
		while z < z1 - 0.25 {
			let kind = rng.below(10);
			let run = rng.range(0.7, 1.9);
			let end = (z + run).min(z1 - 0.10);
			let (w, h, d) = (rng.range(0.22, 0.52), rng.range(0.16, 0.42), rng.range(0.34, 0.95));
			let cell = if kind < 6 { rng.below(6) } else { 6 + rng.below(10) };
			if l == 0 && kind == 9 {
				// Sacks.
				while z + 0.5 < end {
					for s in 0..rng.below(3) + 2 {
						let c = [[0.55, 0.52, 0.46, 1.0], [0.20, 0.24, 0.30, 1.0], [0.62, 0.60, 0.56, 1.0]][rng.below(3)];
						blob(&mut b.plain, Vec3::new(x - face * 0.5, y + 0.09 + s as f32 * 0.15, z + 0.28), Vec3::new(0.40, 0.085, 0.26), Quat::from_rotation_y(rng.range(-0.08, 0.08)), 0.62, c);
					}
					z += 0.6;
				}
				continue;
			}
			while z + w < end + 0.1 && z + w < z1 - 0.04 {
				let high = ((room / h) as usize).clamp(1, 6);
				let tall = if rng.chance(0.75) { high } else { 1 + rng.below(high) };
				for s in 0..tall {
					let at = Vec3::new(x - face * (0.05 + d * 0.5 + rng.range(0.0, 0.05)), y + h * (s as f32 + 0.5), z + w * 0.5);
					carton(&mut b.cards, at, Vec3::new(d * 0.5, h * 0.5 - 0.002, w * 0.5 - 0.004), rng.range(-0.035, 0.035), cell, rng.range(0.82, 1.0) * if room < 1.0 && s + 1 == tall && tall == high { 0.80 } else { 0.94 } * if l == 0 { 0.82 } else { 1.0 });
				}
				z += w + 0.008;
			}
			z = z.max(end) + rng.range(0.02, 0.14);
		}
	}
	if tyres {
		let mut z = z0 + 0.30;
		while z < z1 - 0.2 {
			// (New ones, no wheels in them: tread blocks round the outside, hollow in the middle.)
			let (at, r, h) = (Vec3::new(x - face * 0.47, 0.47, z), 0.46f32, 0.135f32);
			let q = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
			let mut t = Sheet::default();
			lathe(
				&mut t,
				Vec3::ZERO,
				&[(r * 0.62, 0.2 * h), (r * 0.60, -h * 0.86), (r * 0.64, -h), (r * 0.86, -h * 1.04), (r * 0.965, -h * 0.84), (r * 0.975, 0.0), (r * 0.965, h * 0.84), (r * 0.86, h * 1.04), (r * 0.78, h * 1.0), (r * 0.76, h * 1.04), (r * 0.64, h), (r * 0.60, h * 0.86), (r * 0.62, -0.2 * h)],
				1.0,
				36,
				[0.020, 0.020, 0.022, 1.0]
			);
			let mut g = Geo::default();
			for k in 0..40 {
				let turn = Quat::from_rotation_x(k as f32 / 40.0 * TAU);
				for (lx, skew, half) in [(-0.70f32, 0.30f32, 0.030f32), (-0.24, -0.35, 0.024), (0.24, 0.35, 0.024), (0.70, -0.30, 0.030)] {
					g.turned(turn * Vec3::new(lx * h, r * 0.982, 0.0), Vec3::new(half, 0.009, 0.024), turn * Quat::from_rotation_y(skew), [0.026, 0.026, 0.028, 1.0]);
				}
			}
			t.take(g);
			let first = b.plain.pos.len() as u32;
			for i in 0..t.pos.len() {
				b.plain.v(at + q * Vec3::from(t.pos[i]), q * Vec3::from(t.nor[i]), Vec2::from(t.uv[i]), t.col[i]);
			}
			b.plain.idx.extend(t.idx.iter().map(|i| first + i));
			z += 0.335;
		}
	}
}

/// A face of letters stood off a wall, `h` high, reading the right way to somebody facing +z.
fn letters(
	images: &mut Assets<Image>,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	text: &str,
	(h, lean): (f32, f32),
	c: Color
) -> (f32, Handle<Mesh>, Handle<StandardMaterial>) {
	let (w, ink) = kit::write(text, kit::Hand { font: "BebasNeue-Regular.ttf", space: 0.03, lean, mark: kit::Mark::None }, 256);
	let data = ink.iter().flat_map(|a| [255, 255, 255, (a * 255.0) as u8]).collect();
	let pic = kit::picture(images, w, 256, data);
	let wide = h * w as f32 / 256.0;
	let mut m = Sheet::default();
	for i in 0..14 {
		// (A stack of them: the edge of the letter's the sides of the stack.)
		let z = 0.10 - 0.11 * i as f32 / 13.0;
		let k = if i == 13 { 1.0 } else { 0.42 };
		let first = m.pos.len() as u32;
		for (x, y, u, v) in [(0.5f32, -0.5f32, 0.0f32, 1.0f32), (-0.5, -0.5, 1.0, 1.0), (-0.5, 0.5, 1.0, 0.0), (0.5, 0.5, 0.0, 0.0)] {
			m.v(Vec3::new(x * wide, y * h, z), Vec3::NEG_Z, Vec2::new(u, v), [k, k, k, 1.0]);
		}
		m.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
	}
	let mat = mats.add(StandardMaterial { base_color: c, base_color_texture: Some(pic), alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: 0.45, cull_mode: None, ..default() });
	(wide, meshes.add(m.mesh(false)), mat)
}

#[allow(clippy::too_many_arguments)]
pub fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut basket: ResMut<Basket>,
	garage: Option<Res<Garage>>,
	j: Res<Journey>
) {
	basket.walls = None;
	if j.here != Site::Mall {
		return;
	}
	let began = std::time::Instant::now();
	let o = j.local(STORE, 0.0);
	let (st, fl, bo, tar) = std::thread::scope(|s| {
		let (a, b, c, d) = (s.spawn(stucco), s.spawn(slab), s.spawn(boards), s.spawn(|| paint::tarmac(6.0, paint::Lines::Bare, 172)));
		(a.join().unwrap(), b.join().unwrap(), c.join().unwrap(), d.join().unwrap())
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
	let (stucco, floor, wood, tar) = (dressed(st, 0.3), dressed(fl, 0.40), dressed(bo, 0.3), dressed(tar, 0.35));
	let printed = mats.add(StandardMaterial { base_color_texture: Some(boxes(&mut images)), perceptual_roughness: 0.62, reflectance: 0.4, ..default() });
	let plain = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.6, ..default() });
	let metal = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.42, metallic: 0.35, ..default() });
	let tube = mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(13.0, 14.0, 14.6), ..default() });
	let glass = mats.add(StandardMaterial { base_color: Color::srgba(0.22, 0.27, 0.28, 0.22), perceptual_roughness: 0.05, reflectance: 0.6, alpha_mode: AlphaMode::Blend, cull_mode: None, ..default() });
	let mut rng = Rng::new(1506);
	let mut cols: Vec<Aabb> = Vec::new();
	let mut spawn = |commands: &mut Commands, m: Mesh, mat: &Handle<StandardMaterial>, at: Vec3, shade: bool| {
		let mut e = commands.spawn((Country, Laid, Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), Transform::from_translation(o + at)));
		if !shade {
			e.insert(NotShadowCaster);
		}
		e.id()
	};

	// ---- the shell
	let (tan, green, dark) = (rgb(188, 176, 150), rgb(38, 84, 62), rgb(26, 28, 30));
	let mut b = Bits { cards: Sheet::default(), wood: Geo::default(), metal: Geo::default(), plain: Sheet::default() };
	let (mut g, mut s, mut pane, mut lit) = (Geo::default(), Geo::default(), Geo::default(), Geo::default());
	let mut wall = |cols: &mut Vec<Aabb>, g: &mut Geo, a: Vec3, b: Vec3, c: [f32; 4]| {
		g.bx(a, b, c);
		cols.push(Aabb::new(a, b));
	};
	let white = rgb(206, 206, 200);
	for e in [-1.0f32, 1.0] {
		wall(&mut cols, &mut g, Vec3::new(e * HALF, 0.0, 0.0), Vec3::new(e * (HALF + 0.2), ROOF + 0.3, DEEP), white);
		// The front, either side of the doors: ribbed tin.
		wall(&mut cols, &mut g, Vec3::new(e * 3.6, 0.0, 0.0), Vec3::new(e * (HALF + 0.2), ROOF, 0.2), white);
		let mut x = 3.6;
		while x < HALF {
			g.bx(Vec3::new(e * x, 0.0, -0.035), Vec3::new(e * (x + 0.20), 3.5, 0.0), tan);
			g.bx(Vec3::new(e * (x + 0.20), 0.0, -0.012), Vec3::new(e * (x + 0.30), 3.5, 0.0), tan);
			x += 0.30;
		}
	}
	wall(&mut cols, &mut g, Vec3::new(-HALF, 0.0, DEEP), Vec3::new(HALF, ROOF + 0.3, DEEP + 0.2), white);
	g.bx(Vec3::new(-3.6, 3.25, 0.0), Vec3::new(3.6, ROOF, 0.2), white);
	g.bx(Vec3::new(-HALF - 0.4, ROOF + 0.32, -0.2), Vec3::new(HALF + 0.4, ROOF + 0.45, DEEP + 0.4), rgb(90, 92, 94));
	// The roof's underside: tin deck on steel joists.
	g.bx(Vec3::new(-HALF, ROOF + 0.28, 0.0), Vec3::new(HALF, ROOF + 0.31, DEEP), rgb(74, 80, 84));
	for i in 0..(HALF * 2.0 / 0.3) as usize {
		let x = -HALF + i as f32 * 0.3;
		g.bx(Vec3::new(x, ROOF + 0.20, 0.2), Vec3::new(x + 0.14, ROOF + 0.29, DEEP), rgb(96, 102, 106));
	}
	for i in 0..6 {
		let z = 2.4 + i as f32 * 4.0;
		g.bx(Vec3::new(-HALF, ROOF + 0.12, z - 0.07), Vec3::new(HALF, ROOF + 0.16, z + 0.07), rgb(120, 126, 130));
		g.bx(Vec3::new(-HALF, ROOF - 0.30, z - 0.07), Vec3::new(HALF, ROOF - 0.26, z + 0.07), rgb(120, 126, 130));
		for k in 0..40 {
			let x = -HALF + k as f32 * 0.75;
			let (a, c) = if k % 2 == 0 { (ROOF - 0.28, ROOF + 0.14) } else { (ROOF + 0.14, ROOF - 0.28) };
			g.rod(Vec3::new(x, a, z), Vec3::new(x + 0.75, c, z), 0.013, 5, rgb(110, 116, 120));
		}
	}
	// The strips of light, along the aisles.
	for x in [-10.6f32, -5.9, -1.5, 1.5, 5.9, 10.6] {
		g.bx(Vec3::new(x - 0.06, 4.98, 1.2), Vec3::new(x + 0.06, 5.04, DEEP - 1.0), rgb(200, 202, 204));
		lit.bx(Vec3::new(x - 0.035, 4.945, 1.2), Vec3::new(x + 0.035, 4.98, DEEP - 1.0), [1.0; 4]);
	}
	// ---- the gable, out over the porch on its posts
	let (w, low, peak) = (9.6f32, 6.4f32, 9.9f32);
	let face = -PORCH;
	let outline = [(-HALF - 0.6, 3.5), (HALF + 0.6, 3.5), (HALF + 0.6, low - 0.5), (w, low - 0.5), (w, low), (w - 1.1, low), (0.0, peak), (-w + 1.1, low), (-w, low), (-w, low - 0.5), (-HALF - 0.6, low - 0.5)];
	// (Slices between its corners, so it's all one flat face.)
	let top = |x: f32| {
		let x = x.abs();
		if x > w { low - 0.5 } else if x > w - 1.1 { low } else { low + (peak - low) * (1.0 - x / (w - 1.1)) }
	};
	let cuts = [-HALF - 0.6, -w, -w + 1.1, 0.0, w - 1.1, w, HALF + 0.6];
	for c in cuts.windows(2) {
		let (a, d) = (c[0] + 1e-3, c[1] - 1e-3);
		for (z, n) in [(face, Vec3::NEG_Z), (face + 0.35, Vec3::Z)] {
			let p = [Vec3::new(a, 3.5, z), Vec3::new(d, 3.5, z), Vec3::new(d, top(d), z), Vec3::new(a, top(a), z)];
			s.flat(if n.z < 0.0 { [p[1], p[0], p[3], p[2]] } else { p }, n, [1.0; 4]);
		}
	}
	for c in outline[2..].windows(2) {
		let (a, d) = (Vec3::new(c[0].0, c[0].1, face + 0.17), Vec3::new(c[1].0, c[1].1, face + 0.17));
		let long = a.distance(d) * 0.5 + 0.10;
		let q = Quat::from_rotation_arc(Vec3::X, (d - a).normalize());
		g.turned((a + d) * 0.5, Vec3::new(long, 0.14, 0.27), q, green);
		g.turned((a + d) * 0.5 - Vec3::Y * 0.17, Vec3::new(long, 0.05, 0.22), q, rgb(104, 124, 78));
	}
	g.bx(Vec3::new(-HALF - 0.7, 3.38, face - 0.06), Vec3::new(HALF + 0.7, 3.62, face + 0.35), rgb(112, 130, 84));
	g.bx(Vec3::new(-HALF - 0.6, 3.46, face + 0.3), Vec3::new(HALF + 0.6, 3.52, 0.0), rgb(196, 192, 180));
	g.bx(Vec3::new(-HALF - 0.6, low - 0.55, face + 0.3), Vec3::new(HALF + 0.6, low - 0.5, 0.1), rgb(90, 92, 94));
	// The half-round window that isn't one.
	let sage = rgb(118, 134, 78);
	let arch: Vec<Vec3> = (0..=24).map(|i| Vec3::new((i as f32 / 24.0 * PI).cos() * 1.05, 7.55 + (i as f32 / 24.0 * PI).sin() * 1.05, face - 0.04)).collect();
	g.tube(&arch, 0.075, 8, sage);
	g.bx(Vec3::new(-1.14, 7.46, face - 0.11), Vec3::new(1.14, 7.62, face), sage);
	for a in [0.25f32, 0.5, 0.75] {
		let d = Vec3::new((a * PI).cos(), (a * PI).sin(), 0.0);
		g.rod(Vec3::new(0.0, 7.55, face - 0.04), Vec3::new(0.0, 7.55, face - 0.04) + d * 1.02, 0.06, 8, sage);
	}
	for x in [-14.6f32, -9.2, -4.6, 4.6, 9.2, 14.6] {
		wall(&mut cols, &mut g, Vec3::new(x - 0.14, 0.0, face + 0.02), Vec3::new(x + 0.14, 3.4, face + 0.30), rgb(222, 218, 206));
	}
	// ---- the doors: black frames, one pair slid open
	for x in [-3.6f32, -2.35, -1.15, 1.15, 2.35, 3.6] {
		g.bx(Vec3::new(x - 0.05, 0.0, 0.02), Vec3::new(x + 0.05, 3.3, 0.16), dark);
	}
	for y in [2.35f32, 3.25] {
		g.bx(Vec3::new(-3.6, y - 0.06, 0.02), Vec3::new(3.6, y + 0.06, 0.16), dark);
	}
	for e in [-1.0f32, 1.0] {
		pane.bx(Vec3::new(e * 1.2, 0.0, 0.08), Vec3::new(e * 3.55, 2.3, 0.10), [1.0; 4]);
		g.bx(Vec3::new(e * 1.2, 0.0, 0.03), Vec3::new(e * 3.55, 0.16, 0.15), dark);
		cols.push(Aabb::new(Vec3::new(e * 1.15, 0.0, 0.0), Vec3::new(e * 3.6, 3.3, 0.2)));
		g.bx(Vec3::new(e * 1.3, 0.95, 0.03), Vec3::new(e * 2.3, 1.0, 0.15), dark);
	}
	pane.bx(Vec3::new(-3.55, 2.42, 0.08), Vec3::new(3.55, 3.18, 0.10), [1.0; 4]);
	cols.push(Aabb::new(Vec3::new(-3.6, 2.35, 0.0), Vec3::new(3.6, 5.0, 0.2)));

	// ---- the racks
	for (x, f, z, t) in [
		(2.7f32, -1.0f32, (4.6f32, 22.0f32), false),
		(-2.7, 1.0, (4.6, 9.8), true),
		(-2.7, 1.0, (9.8, 22.0), false),
		(5.1, 1.0, (4.6, 22.0), false),
		(-5.1, -1.0, (4.6, 22.0), false),
		(9.4, -1.0, (4.6, 22.0), false),
		(-9.4, 1.0, (4.6, 22.0), false),
		(11.8, 1.0, (4.6, 22.0), false),
		(-11.8, -1.0, (4.6, 22.0), false)
	] {
		rack(&mut b, &mut rng, &mut cols, x, f, z, t);
	}
	// Along the back wall.
	let mut turned = Bits { cards: Sheet::default(), wood: Geo::default(), metal: Geo::default(), plain: Sheet::default() };
	rack(&mut turned, &mut rng, &mut Vec::new(), 0.0, 1.0, (-13.4, 13.4), false);
	cols.push(Aabb::new(Vec3::new(-13.4, 0.0, DEEP - 1.2), Vec3::new(13.4, 5.0, DEEP)));
	// ---- a red machine by the aisle's end, pallets by the door, crates
	for (x, z, c) in [(-3.35f32, 22.9f32, rgb(176, 22, 20)), (3.4, 22.9, rgb(176, 22, 20))] {
		wall(&mut cols, &mut g, Vec3::new(x - 0.34, 0.0, z - 0.3), Vec3::new(x + 0.34, 1.8, z + 0.3), c);
		g.bx(Vec3::new(x - 0.28, 0.9, z - 0.31), Vec3::new(x + 0.28, 1.7, z - 0.29), rgb(232, 228, 220));
	}
	// ---- the till
	wall(&mut cols, &mut g, Vec3::new(5.2, 0.0, 1.6), Vec3::new(8.6, 0.98, 2.4), rgb(120, 98, 72));
	g.bx(Vec3::new(5.1, 0.98, 1.5), Vec3::new(8.7, 1.03, 2.5), rgb(52, 54, 56));
	g.bx(Vec3::new(6.2, 1.03, 1.8), Vec3::new(6.6, 1.15, 2.2), dark);
	g.turned(Vec3::new(6.4, 1.34, 2.05), Vec3::new(0.2, 0.14, 0.015), Quat::from_rotation_x(0.2), dark);
	// ---- tables with what's on your list
	for (i, (_, _, at)) in LIST.iter().enumerate() {
		let (x, z) = (at.x, at.z);
		let t = 0.40;
		b.wood.bx(Vec3::new(x - t, 0.88, z - 0.55), Vec3::new(x + t, 0.94, z + 0.55), [1.0; 4]);
		for (dx, dz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
			b.wood.bx(Vec3::new(x + dx * 0.36 - 0.035, 0.0, z + dz * 0.5 - 0.035), Vec3::new(x + dx * 0.36 + 0.035, 0.88, z + dz * 0.5 + 0.035), [0.9; 4]);
		}
		for k in 0..5 {
			let h = rng.range(0.09, 0.16);
			carton(&mut b.cards, Vec3::new(x + rng.range(-0.18, 0.18), h, z - 0.4 + k as f32 * 0.2), Vec3::new(0.16, h, 0.092), rng.range(-0.1, 0.1), 6 + (i + k) % 8, 0.8);
		}
		cols.push(Aabb::new(Vec3::new(x - t, 0.0, z - 0.55), Vec3::new(x + t, 0.94, z + 0.55)));
		// A card on a stalk.
		g.rod(Vec3::new(x, 0.94, z + 0.45), Vec3::new(x, 1.46, z + 0.45), 0.009, 6, dark);
	}
	// ---- out front: compost and salt on pallets, shelves of boxes, a bin
	for (x, z) in [(-5.8f32, -0.9f32), (-7.4, -0.9), (5.9, -0.9), (11.2, -0.9)] {
		for k in 0..7 {
			b.wood.bx(Vec3::new(x - 0.6, 0.10, z - 0.5 + k as f32 * 0.15), Vec3::new(x + 0.6, 0.13, z - 0.4 + k as f32 * 0.15), [0.85; 4]);
		}
		for k in 0..3 {
			b.wood.bx(Vec3::new(x - 0.6 + k as f32 * 0.55, 0.0, z - 0.5), Vec3::new(x - 0.5 + k as f32 * 0.55, 0.10, z + 0.5), [0.75; 4]);
		}
		let c = [[0.10, 0.24, 0.10, 1.0], [0.55, 0.55, 0.52, 1.0], [0.30, 0.06, 0.05, 1.0]][rng.below(3)];
		for l in 0..6 {
			for k in 0..2 {
				blob(&mut b.plain, Vec3::new(x - 0.29 + k as f32 * 0.58, 0.21 + l as f32 * 0.15, z), Vec3::new(0.30, 0.085, 0.45), Quat::from_rotation_y(rng.range(-0.05, 0.05)), 0.6, c.map(|v| v * rng.range(0.85, 1.05)));
			}
		}
		cols.push(Aabb::new(Vec3::new(x - 0.6, 0.0, z - 0.5), Vec3::new(x + 0.6, 1.1, z + 0.5)));
	}
	for x in [8.5f32, -10.4] {
		for y in [0.12f32, 0.85, 1.58] {
			b.wood.bx(Vec3::new(x - 1.0, y - 0.03, -0.75), Vec3::new(x + 1.0, y, -0.12), [0.95; 4]);
			let mut bx = x - 0.95;
			while bx < x + 0.7 {
				let (w, h) = (rng.range(0.24, 0.46), rng.range(0.2, 0.42));
				carton(&mut b.cards, Vec3::new(bx + w * 0.5, y + h * 0.5, -0.44), Vec3::new(w * 0.5 - 0.005, h * 0.5, 0.25), rng.range(-0.05, 0.05), rng.below(15), 0.95);
				bx += w + 0.02;
			}
		}
		for e in [-1.0f32, 1.0] {
			b.metal.bx(Vec3::new(x + e - 0.03, 0.0, -0.76), Vec3::new(x + e + 0.03, 1.9, -0.11), rgb(40, 74, 60));
		}
		cols.push(Aabb::new(Vec3::new(x - 1.0, 0.0, -0.76), Vec3::new(x + 1.0, 1.9, -0.1)));
	}
	// ---- the ground: pavement, kerb, the car park and its bays
	g.bx(Vec3::new(-HALF - 1.0, -0.3, -PORCH - 0.6), Vec3::new(HALF + 1.0, -0.004, 0.0), rgb(150, 147, 140));
	let mut poles = Geo::default();
	for x in [-9.0f32, 14.0] {
		poles.rod(Vec3::new(x, 0.0, -13.0), Vec3::new(x, 7.6, -13.0), 0.07, 12, rgb(60, 62, 64));
		poles.bx(Vec3::new(x - 0.25, 0.0, -13.25), Vec3::new(x + 0.25, 0.55, -12.75), rgb(150, 147, 140));
		poles.bx(Vec3::new(x - 0.16, 7.55, -13.95), Vec3::new(x + 0.16, 7.68, -13.0), rgb(60, 62, 64));
		cols.push(Aabb::new(Vec3::new(x - 0.25, 0.0, -13.25), Vec3::new(x + 0.25, 3.0, -12.75)));
	}
	let mut lines = Sheet::default();
	let at = |x: f32| x - STORE.x;
	let mut lot = Geo::default();
	lot.flat(
		[Vec3::new(at(STORE_LOT.0 - 1.0), -0.012, STORE_LOT.2 - 3.6 - STORE.y), Vec3::new(at(STORE_LOT.0 - 1.0), -0.012, -PORCH - 0.5), Vec3::new(at(STORE_LOT.1 + 1.0), -0.012, -PORCH - 0.5), Vec3::new(at(STORE_LOT.1 + 1.0), -0.012, STORE_LOT.2 - 3.6 - STORE.y)],
		Vec3::Y,
		[1.0; 4]
	);
	let mut strip = |a: Vec2, b: Vec2, half: f32| {
		let d = (b - a).normalize();
		let s = Vec2::new(-d.y, d.x) * half;
		let first = lines.pos.len() as u32;
		for p in [a - s, a + s, b - s, b + s] {
			lines.v(Vec3::new(p.x, 0.002, p.y), Vec3::Y, Vec2::ZERO, [1.0; 4]);
		}
		lines.idx.extend([0, 2, 1, 1, 2, 3].map(|i| first + i));
	};
	for i in 0..=15 {
		let x = -18.4 + i as f32 * 3.1;
		strip(Vec2::new(x, -12.2), Vec2::new(x, -6.6), 0.05);
	}
	strip(Vec2::new(-18.4, -6.6), Vec2::new(28.1, -6.6), 0.05);
	// ---- what keeps you here: you don't wander off down the road
	cols.push(Aabb::new(Vec3::new(-40.0, -1.0, -45.0), Vec3::new(40.0, 0.0, DEEP + 5.0)));
	let (x0, x1, z0) = (at(STORE_LOT.0) - 1.0, at(STORE_LOT.1) + 1.0, STORE_LOT.2 - 4.0 - STORE.y);
	for (a, d) in [(Vec3::new(x0 - 1.0, 0.0, z0), Vec3::new(x0, 8.0, 1.0)), (Vec3::new(x1, 0.0, z0), Vec3::new(x1 + 1.0, 8.0, 1.0)), (Vec3::new(x0, 0.0, z0 - 1.0), Vec3::new(x1, 8.0, z0)), (Vec3::new(x0, 0.0, 0.5), Vec3::new(-HALF, 8.0, 1.5)), (Vec3::new(HALF, 0.0, 0.5), Vec3::new(x1, 8.0, 1.5))] {
		cols.push(Aabb::new(a, d));
	}

	let Bits { cards, wood: planks, metal: frames, plain: things } = b;
	spawn(&mut commands, poles.mesh(1.0), &metal, Vec3::ZERO, true);
	spawn(&mut commands, s.mesh(2.4), &stucco, Vec3::ZERO, true);
	spawn(&mut commands, g.mesh(1.0), &plain, Vec3::ZERO, true);
	spawn(&mut commands, pane.mesh(1.0), &glass, Vec3::ZERO, false);
	spawn(&mut commands, cards.mesh(false), &printed, Vec3::ZERO, true);
	spawn(&mut commands, planks.mesh(1.2), &wood, Vec3::ZERO, true);
	spawn(&mut commands, frames.mesh(1.0), &metal, Vec3::ZERO, true);
	spawn(&mut commands, things.mesh(false), &plain, Vec3::ZERO, true);
	spawn(&mut commands, lot.mesh(12.0), &tar, Vec3::ZERO, false);
	let white = mats.add(StandardMaterial { base_color: Color::srgb(0.78, 0.78, 0.76), perceptual_roughness: 0.65, ..default() });
	spawn(&mut commands, lines.mesh(false), &white, Vec3::ZERO, false);
	let l = spawn(&mut commands, lit.mesh(1.0), &tube, Vec3::ZERO, false);
	commands.entity(l).insert(Tube);
	let mut ground = Geo::default();
	ground.flat([Vec3::new(-HALF, 0.0, 0.0), Vec3::new(-HALF, 0.0, DEEP), Vec3::new(HALF, 0.0, DEEP), Vec3::new(HALF, 0.0, 0.0)], Vec3::Y, [1.0; 4]);
	spawn(&mut commands, ground.mesh(9.0), &floor, Vec3::ZERO, false);
	let quarter = Quat::from_rotation_y(PI * 0.5);
	let behind = Vec3::new(0.0, 0.0, DEEP - 1.2);
	for (m, mat) in [(turned.cards.mesh(false), &printed), (turned.wood.mesh(1.2), &wood), (turned.metal.mesh(1.0), &metal), (turned.plain.mesh(false), &plain)] {
		let e = spawn(&mut commands, m, mat, behind, false);
		commands.entity(e).insert(Transform::from_translation(o + behind).with_rotation(quarter));
	}

	// ---- words: over the door, the banners down the aisle, the cards on the tables
	for (text, h, lean, c, x, y) in [
		("HOLLIS", 1.75f32, 0.18f32, Color::srgb(0.80, 0.10, 0.07), 3.9f32, 5.15f32),
		("HOMEGROWN", 0.78, 0.2, Color::srgb(0.03, 0.035, 0.05), -3.1, 5.62),
		("HARDWARE", 0.86, 0.2, Color::srgb(0.03, 0.035, 0.05), -2.9, 4.72)
	] {
		let (_, m, mat) = letters(&mut images, &mut meshes, &mut mats, text, (h, lean), c);
		commands.spawn((Country, Laid, Mesh3d(m), MeshMaterial3d(mat), Transform::from_translation(o + Vec3::new(x, y, face - 0.11))));
	}
	let mut card = |commands: &mut Commands, w: f32, h: f32, back: [u8; 3], ink: [u8; 3], words: &[Words], at: Vec3, q: Quat, glow: f32, sag: bool| {
		let pic = paint::board(&mut images, w, h, back, ink, "BebasNeue-Regular.ttf", words);
		let mat = mats.add(StandardMaterial { base_color_texture: Some(pic.clone()), emissive_texture: Some(pic), emissive: LinearRgba::rgb(glow, glow, glow), perceptual_roughness: 0.7, ..default() });
		let mut m = Sheet::default();
		let n = 24u32;
		for i in 0..=n {
			let u = i as f32 / n as f32;
			let droop = if sag { -0.10 * (u * PI).sin() } else { 0.0 };
			let wave = if sag { 0.02 * (u * TAU * 2.0).sin() } else { 0.0 };
			for (y, v) in [(0.5f32, 0.0f32), (-0.5, 1.0)] {
				m.v(Vec3::new((u - 0.5) * w, y * h + droop, wave), Vec3::Z, Vec2::new(u, v), [1.0; 4]);
			}
			if i > 0 {
				let a = (i - 1) * 2;
				m.idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
			}
		}
		commands.spawn((Country, Laid, NotShadowCaster, Mesh3d(meshes.add(m.mesh(false))), MeshMaterial3d(mat), Transform::from_translation(o + at).with_rotation(q)));
	};
	let round = Quat::from_rotation_y(PI);
	let (yellow, ink) = ([246, 190, 22], [26, 24, 22]);
	for z in [6.2f32, 10.4, 14.6, 18.8] {
		// (Printed both sides.)
		for (q, dz) in [(round, 0.0), (Quat::IDENTITY, 0.012)] {
			card(&mut commands, 3.4, 0.82, yellow, ink, &[Words("HARDWARE", 0.52, 0.24)], Vec3::new(0.0, 3.95, z + dz), q, 0.0, true);
		}
	}
	for (_, name, at) in LIST {
		card(&mut commands, 0.46, 0.26, yellow, ink, &[Words(name, 0.34, 0.16), Words("ON YOUR LIST", 0.2, 0.62)], Vec3::new(at.x, 1.50, at.z + 0.44), round, 0.0, false);
	}
	card(&mut commands, 0.62, 0.46, [240, 238, 230], [30, 30, 34], &[Words("BACK IN 10 MIN", 0.2, 0.12), Words("H & P ACCOUNT: PAID", 0.17, 0.42), Words("TAKE WHAT'S ON THE LIST", 0.14, 0.68)], Vec3::new(7.5, 1.28, 1.9), round, 0.0, false);
	card(&mut commands, 1.1, 0.42, [22, 24, 30], [240, 240, 240], &[Words("KESTREL", 0.6, 0.2)], Vec3::new(5.4, 2.75, -0.06), round, 0.0, false);
	card(&mut commands, 0.5, 0.66, [236, 234, 226], [170, 24, 22], &[Words("OPEN", 0.28, 0.12), Words("7 TO 7", 0.2, 0.46), Words("SUN 9 TO 5", 0.14, 0.74)], Vec3::new(-2.9, 1.6, 0.05), round, 0.0, false);

	// ---- what you've come for
	let cloth = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.92, reflectance: 0.2, ..default() });
	for (i, (_, _, at)) in LIST.iter().enumerate() {
		let (soft, hard) = goods(i);
		commands.spawn((Goods(i), Country, Transform::from_translation(o + *at), Visibility::Inherited)).with_children(|p| {
			p.spawn((Laid, Mesh3d(meshes.add(soft.mesh(false))), MeshMaterial3d(cloth.clone())));
			p.spawn((Laid, Mesh3d(meshes.add(hard.mesh(1.0))), MeshMaterial3d(metal.clone())));
		});
	}
	// ---- light to see it by
	for x in [-10.6f32, -5.9, 0.0, 5.9, 10.6] {
		for z in [5.0f32, 12.5, 20.0] {
			commands.spawn((
				Tube,
				Country,
				PointLight { color: Color::srgb(0.93, 0.97, 1.0), intensity: 0.0, range: 13.0, radius: 0.3, shadow_maps_enabled: false, ..default() },
				Transform::from_translation(o + Vec3::new(x, 4.6, z))
			));
		}
	}
	for z in [4.2f32, 11.0, 18.0] {
		commands.spawn((
			Tube,
			Casts,
			Country,
			PointLight {
				color: Color::srgb(0.95, 0.98, 1.0),
				intensity: 0.0,
				range: 12.0,
				radius: 0.12,
				shadow_maps_enabled: false,
				shadow_depth_bias: 0.05,
				shadow_normal_bias: 1.2,
				..default()
			},
			Transform::from_translation(o + Vec3::new(0.0, 4.85, z))
		));
	}
	for x in [-10.0f32, 0.0, 10.0] {
		commands.spawn((Tube, Country, PointLight { color: Color::srgb(1.0, 0.86, 0.66), intensity: 0.0, range: 11.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(o + Vec3::new(x, 3.1, -2.2))));
	}
	// ---- on the sign, and over the car park
	for x in [-5.5f32, 0.0, 5.5] {
		commands.spawn((
			Tube,
			Country,
			SpotLight { color: Color::srgb(1.0, 0.90, 0.74), intensity: 1_900_000.0, range: 16.0, inner_angle: 0.35, outer_angle: 0.95, shadow_maps_enabled: false, ..default() },
			Transform::from_translation(o + Vec3::new(x, 3.9, face - 3.4)).looking_at(o + Vec3::new(x * 0.9, 6.6, face), Vec3::Y)
		));
	}
	for x in [-9.0f32, 14.0] {
		commands.spawn((
			Tube,
			Country,
			SpotLight { color: Color::srgb(1.0, 0.82, 0.58), intensity: 5_200_000.0, range: 26.0, inner_angle: 0.5, outer_angle: 1.15, shadow_maps_enabled: false, ..default() },
			Transform::from_translation(o + Vec3::new(x, 7.5, -13.6)).looking_at(o + Vec3::new(x, 0.0, -11.0), Vec3::Y)
		));
	}
	// ---- the cars outside
	if let Some(gar) = garage {
		for (k, paint, x, z, yaw) in PARKED {
			let kit = &gar.cars[k];
			commands.spawn((Country, Transform::from_translation(o + Vec3::new(x, 0.0, z)).with_rotation(Quat::from_rotation_y(yaw)), Visibility::Inherited)).with_children(|p| {
				p.spawn((Laid, Mesh3d(kit.body.clone()), MeshMaterial3d(kit.paints[paint % kit.paints.len()].clone())));
				p.spawn((Laid, Mesh3d(kit.under.clone()), MeshMaterial3d(gar.plain.clone())));
				for a in &kit.axles {
					p.spawn((Laid, Mesh3d(kit.axle.clone()), MeshMaterial3d(gar.plain.clone()), Transform::from_xyz(0.0, kit.r, *a)));
				}
			});
			cols.push(Aabb::new(Vec3::new(x - 0.95, 0.0, z - 2.3), Vec3::new(x + 0.95, 1.5, z + 2.3)));
		}
	}
	commands.insert_resource(Walls(cols.into_iter().map(|c| Aabb::new(c.min + o, c.max + o)).collect()));
	info!("the store's up in {:.1}s", began.elapsed().as_secs_f32());
}

/// What's solid about the store. (It only counts while you're there.)
#[derive(Resource)]
pub struct Walls(Vec<Aabb>);

/// One of the things on the list, lying on its table: what's cloth, what's hard.
fn goods(i: usize) -> (Sheet, Geo) {
	let (mut m, mut g) = (Sheet::default(), Geo::default());
	let black = [0.018, 0.018, 0.020, 1.0];
	match i {
		0 => {
			// Two pairs laid out flat.
			for k in 0..4 {
				let at = Vec3::new(if k % 2 == 0 { -0.13 } else { 0.06 }, 0.016, -0.26 + (k / 2) as f32 * 0.27);
				let e = if k % 2 == 0 { 1.0 } else { -1.0 };
				let q = Quat::from_rotation_y(0.08 * e);
				let mut part = |p: Vec3, h: Vec3, a: f32| blob(&mut m, at + q * p, h, q * Quat::from_rotation_y(a), 0.45, black);
				part(Vec3::new(0.0, 0.0, 0.02), Vec3::new(0.046, 0.017, 0.056), 0.0);
				part(Vec3::new(0.0, 0.002, 0.092), Vec3::new(0.040, 0.019, 0.036), 0.0);
				for (f, l) in [(-0.034f32, 0.036f32), (-0.012, 0.043), (0.011, 0.041), (0.033, 0.033)] {
					part(Vec3::new(f * 1.06, 0.0, -0.034 - l), Vec3::new(0.0105, 0.011, l), -f * 2.4);
				}
				part(Vec3::new(e * 0.058, 0.0, 0.004), Vec3::new(0.012, 0.012, 0.038), -e * 0.75);
				g.bx(at + Vec3::new(-0.034, 0.016, 0.072), at + Vec3::new(0.034, 0.021, 0.088), rgb(220, 120, 20));
			}
		}
		1 => {
			// On a foam head, and folded.
			blob(&mut m, Vec3::new(-0.05, 0.20, 0.05), Vec3::new(0.088, 0.135, 0.108), Quat::IDENTITY, 0.12, black);
			blob(&mut m, Vec3::new(-0.05, 0.06, 0.06), Vec3::new(0.076, 0.07, 0.082), Quat::IDENTITY, 0.25, black);
			for e in [-1.0f32, 1.0] {
				blob(&mut m, Vec3::new(-0.05 + e * 0.034, 0.228, -0.045), Vec3::new(0.024, 0.014, 0.014), Quat::from_rotation_y(-e * 0.3), 0.2, [0.75, 0.73, 0.68, 1.0]);
			}
			blob(&mut m, Vec3::new(-0.05, 0.138, -0.052), Vec3::new(0.030, 0.010, 0.010), Quat::IDENTITY, 0.2, [0.75, 0.73, 0.68, 1.0]);
			for k in 0..3 {
				blob(&mut m, Vec3::new(0.12, 0.018 + k as f32 * 0.03, -0.25), Vec3::new(0.10, 0.017, 0.12), Quat::from_rotation_y(0.1 * k as f32), 0.6, black);
			}
		}
		2 => {
			for k in 0..4 {
				let at = Vec3::new(-0.16 + (k % 2) as f32 * 0.3, 0.05, -0.3 + (k / 2) as f32 * 0.32);
				let ring: Vec<Vec3> = (0..=28).map(|i| at + Vec3::new((i as f32 / 28.0 * TAU).cos() * 0.085, 0.0, (i as f32 / 28.0 * TAU).sin() * 0.10)).collect();
				g.tube(&ring, 0.012, 6, rgb(206, 86, 16));
				g.turned(at - Vec3::Z * 0.112, Vec3::new(0.034, 0.026, 0.020), Quat::from_rotation_x(0.2), rgb(26, 27, 29));
				g.rod(at - Vec3::Z * 0.13, at - Vec3::Z * 0.150 - Vec3::Y * 0.004, 0.019, 18, rgb(215, 220, 224));
			}
		}
		3 => {
			for k in 0..3 {
				let x = -0.18 + k as f32 * 0.17;
				let mut line: Vec<Vec3> = vec![Vec3::new(x, 0.018, 0.36), Vec3::new(x, 0.018, 0.30), Vec3::new(x, 0.018, -0.22)];
				line.extend((1..=9).map(|i| {
					let a = i as f32 / 9.0 * PI * 0.86;
					Vec3::new(x, 0.018 + 0.052 * (1.0 - a.cos()), -0.22 - 0.052 * a.sin())
				}));
				g.tube(&line, 0.0115, 8, if k == 1 { rgb(150, 24, 18) } else { rgb(34, 46, 66) });
				g.turned(Vec3::new(x, 0.014, 0.385), Vec3::new(0.016, 0.005, 0.036), Quat::from_rotation_x(-0.12), rgb(120, 124, 128));
			}
		}
		_ => {
			for (at, c) in [(Vec3::new(0.0, 0.16, -0.12), black), (Vec3::new(0.02, 0.14, 0.26), [0.035, 0.045, 0.030, 1.0])] {
				blob(&mut m, at, Vec3::new(0.30, 0.155, 0.165), Quat::from_rotation_y(0.06), 0.58, c);
				for e in [-1.0f32, 1.0] {
					let strap: Vec<Vec3> = (0..=16)
						.map(|i| {
							let t = i as f32 / 16.0;
							at + Vec3::new(-0.12 + 0.24 * t, 0.12 + 0.13 * (t * PI).sin(), e * (0.10 - 0.03 * (t * PI).sin()))
						})
						.collect();
					g.tube(&strap, 0.010, 6, rgb(40, 40, 42));
				}
				g.bx(at + Vec3::new(-0.25, 0.150, -0.004), at + Vec3::new(0.25, 0.158, 0.004), rgb(150, 150, 152));
			}
		}
	}
	(m, g)
}

/// While you're there: its walls, its lights, and what you pick up.
#[allow(clippy::too_many_arguments)]
pub fn shop(
	j: Res<Journey>,
	title: Res<crate::title::Title>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<crate::Controls>,
	walls: Option<Res<Walls>>,
	mut basket: ResMut<Basket>,
	mut solid: ResMut<Colliders>,
	mut state: ResMut<crate::interact::InteractState>,
	cam: Query<&GlobalTransform, With<crate::player::WorldCamera>>,
	mut goods: Query<(&Goods, &mut Visibility), Without<Tube>>,
	mut lights: Query<(&mut PointLight, &GlobalTransform, Has<Casts>), With<Tube>>,
	mut spots: Query<(&mut Visibility, &SpotLight), (With<Tube>, Without<Goods>)>
) {
	let Some(walls) = walls else { return };
	let there = j.stage == Stage::Store && !title.on;
	match (there, basket.walls) {
		(true, None) => {
			basket.walls = Some((solid.0.len(), walls.0.len()));
			solid.0.extend(walls.0.iter().copied());
		}
		(false, Some((at, n))) => {
			if solid.0.len() >= at + n {
				solid.0.drain(at..at + n);
			}
			basket.walls = None;
		}
		_ => {}
	}
	let near = j.van.at.distance(STORE) < 330.0 && !title.on;
	let close = !title.on && (there || j.van.at.distance(STORE) < 60.0);
	for (mut l, t, casts) in &mut lights {
		if casts {
			if l.shadow_maps_enabled != close {
				l.shadow_maps_enabled = close;
				l.intensity = if close { 780_000.0 } else { 0.0 };
			}
			continue;
		}
		let inside = t.translation().y > 4.0;
		l.intensity = if !near { 0.0 } else if inside && close { 250_000.0 } else if inside { 520_000.0 } else { 260_000.0 };
	}
	for (mut v, _) in &mut spots {
		v.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
	}
	for (g, mut v) in &mut goods {
		v.set_if_neq(if basket.got[g.0] { Visibility::Hidden } else { Visibility::Inherited });
	}
	if !there || j.aboard {
		return;
	}
	let Ok(cam) = cam.single() else { return };
	let (eye, dir) = (cam.translation(), cam.forward().as_vec3());
	let o = j.local(STORE, 0.0);
	for (i, (name, _, at)) in LIST.iter().enumerate() {
		let mid = o + *at + Vec3::Y * 0.12;
		let far = eye.distance(mid);
		if basket.got[i] || far > 2.4 || (mid - eye).normalize().dot(dir) < 0.90 {
			continue;
		}
		state.prompt = Some(format!("Take the {name}"));
		if controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyE) {
			basket.got[i] = true;
			super::share::take(i);
			let left = basket.got.iter().filter(|g| !**g).count();
			state.message = Some((if left == 0 { "That's the list. Back to the van.".into() } else { format!("Got the {name}. {left} to go.") }, 3.5));
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn everything_on_the_list_can_be_reached() {
		// In an aisle, not inside a rack.
		for (name, _, at) in LIST {
			let x = at.x.abs();
			assert!((x + 0.4 < 2.7) || (x - 0.4 > 5.1 && x + 0.4 < 9.4), "{name}");
			assert!(at.z > 4.0 && at.z < 22.0, "{name}");
		}
	}

	#[test]
	fn the_van_gets_past_the_parked_cars() {
		for l in [0, 1] {
			for q in &super::super::roads::net().legs[l].pts {
				for b in parked() {
					assert!(q.flat().distance(b.at) > 3.4, "leg {l} at {}", q.s);
				}
			}
		}
	}
}
