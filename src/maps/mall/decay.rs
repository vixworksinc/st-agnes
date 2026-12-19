//! Years of nobody: grime trodden into the floors, water come through the roof, the litter
//! and the glass, plaster down, boxes left where they were dropped. Cosmetic: nothing here
//! stands in anyone's way (bar the boxes pushed up against the staff corridor's far wall).

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{light::NotShadowCaster, prelude::*};

use super::{
	fronts::Build,
	kit::{self, rgb, M},
	plan::{self, units, FLOORS, NORTH, PASSAGE, SOUTH, STAFF, X0, X1, Z1},
	Loose
};
use crate::{maps::extension::LEVEL, textures as tex};

/// A soft-edged blot, white with the shape in its alpha (the material gives it its colour).
/// `stretch` > 1 runs it downwards, as a leak runs down a wall.
fn blot(
	images: &mut Assets<Image>,
	seed: u32,
	stretch: f32
) -> Handle<Image> {
	const N: usize = 256;
	let mut data = vec![0u8; N * N * 4];
	for y in 0..N {
		for x in 0..N {
			let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
			let (dx, dy) = (u - 0.5, (v - 0.5) / stretch.max(1.0));
			// A leak is heaviest where it came in (the top) and thins as it goes.
			let fade = if stretch > 1.0 { 1.0 - v * 0.7 } else { 1.0 };
			let r = (dx * dx + dy * dy).sqrt() * 2.0;
			let n = if stretch > 1.0 {
				tex::fbm2a(u, v, 8, 2, 4, seed)
			} else {
				tex::fbm2(u, v, 6, 4, seed)
			};
			let a = ((n * 1.25 - r * 0.95) * 3.2 * fade).clamp(0.0, 1.0);
			let i = (y * N + x) * 4;
			data[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
		}
	}
	kit::picture(images, N, N, data)
}

struct Kit {
	quad:   Handle<Mesh>,
	grime:  Vec<Handle<StandardMaterial>>,
	puddle: Vec<Handle<StandardMaterial>>,
	leak:   Vec<Handle<StandardMaterial>>
}

/// A flat thing laid on a surface facing `n`, turned `spin` about it.
fn lay(
	p: &mut Build,
	quad: &Handle<Mesh>,
	m: &Handle<StandardMaterial>,
	at: Vec3,
	n: Vec3,
	size: Vec2,
	spin: f32
) {
	p.commands.spawn((
		Mesh3d(quad.clone()),
		MeshMaterial3d(m.clone()),
		NotShadowCaster,
		Transform::from_translation(at)
			.with_rotation(Quat::from_rotation_arc(Vec3::Z, n) * Quat::from_rotation_z(spin))
			.with_scale(Vec3::new(size.x, size.y, 1.0)),
		Loose
	));
}

/// A model knocked over onto its side (its foot ends up `lift` off the floor).
fn tipped(
	p: &mut Build,
	name: &str,
	at: Vec3,
	yaw: f32,
	lift: f32
) {
	let scene: Handle<WorldAsset> = p
		.assets
		.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{name}/{name}.gltf")));
	p.commands.spawn((
		WorldAssetRoot(scene),
		Transform::from_translation(at + Vec3::Y * lift)
			.with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(FRAC_PI_2)),
		Loose
	));
}

/// Out on the concourse, clear of the atrium's hole, the fountain, the escalators and the
/// columns: somewhere a thing can lie.
fn open_floor(
	f: usize,
	x: f32,
	z: f32
) -> bool {
	let hole = if f == 0 { plan::void(1) } else { plan::void(f) }.grown(1.0);
	let in_hole = (x - hole.c.x).abs() < hole.a && (z - hole.c.y).abs() < hole.half(x);
	if f > 0 && in_hole {
		return false;
	}
	let (fc, fr) = plan::FOUNTAIN;
	if f == 0 && Vec2::new(x, z).distance(fc) < fr + 1.2 {
		return false;
	}
	for (a, b, _) in plan::RIDES {
		if x > a.min(b) - 1.5 && x < a.max(b) + 1.5 && (z - plan::MID).abs() < 2.6 {
			return false;
		}
	}
	!plan::columns().iter().any(|c| c.distance(Vec2::new(x, z)) < 0.9)
}

pub fn decay(p: &mut Build) {
	let quad = p.meshes.add(Rectangle::new(1.0, 1.0));
	let mut k = Kit {
		quad,
		grime: vec![],
		puddle: vec![],
		leak: vec![]
	};
	for s in 0..4u32 {
		let t = blot(p.images, 11 + s * 7, 1.0);
		let c = [(0.07, 0.055, 0.04, 0.8), (0.1, 0.085, 0.06, 0.7), (0.05, 0.05, 0.045, 0.85), (0.12, 0.09, 0.05, 0.6)][s as usize];
		k.grime.push(p.mats.add(StandardMaterial {
			base_color: Color::srgba(c.0, c.1, c.2, c.3),
			base_color_texture: Some(t.clone()),
			alpha_mode: AlphaMode::Blend,
			perceptual_roughness: 1.0,
			..default()
		}));
		k.puddle.push(p.mats.add(StandardMaterial {
			base_color: Color::srgba(0.015, 0.018, 0.02, 0.92),
			base_color_texture: Some(t),
			alpha_mode: AlphaMode::Blend,
			perceptual_roughness: 0.03,
			reflectance: 0.7,
			..default()
		}));
		let t = blot(p.images, 91 + s * 13, 3.0);
		k.leak.push(p.mats.add(StandardMaterial {
			base_color: Color::srgba(0.22, 0.15, 0.08, 0.75),
			base_color_texture: Some(t),
			alpha_mode: AlphaMode::Blend,
			perceptual_roughness: 0.9,
			..default()
		}));
	}
	let mould: Vec<_> = (0..3u32)
		.map(|s| {
			let t = blot(p.images, 301 + s * 17, 1.0);
			p.mats.add(StandardMaterial {
				base_color: Color::srgba([0.16, 0.2, 0.1][s as usize], [0.17, 0.18, 0.12][s as usize], [0.1, 0.12, 0.08][s as usize], 0.8),
				base_color_texture: Some(t),
				alpha_mode: AlphaMode::Blend,
				perceptual_roughness: 1.0,
				..default()
			})
		})
		.collect();
	MOULD.with(|m| *m.borrow_mut() = Some(mould));
	let glass = p.look.mats[&M::Glass].0.clone();
	let mut sprouts = Vec::new();
	for f in 0..FLOORS {
		concourse(p, &k, &glass, f);
		staff(p, &k, f);
		ceiling(p, f);
		// Weeds through the cracks: thickest at the bottom of the well, under the broken dome.
		let n = if f == 0 { 70 } else { 22 };
		for i in 0..n {
			let (x, z) = loop {
				let (x, z) = (p.rng.range(X0 + 0.6, X1 - 0.6), p.rng.range(NORTH + 0.4, SOUTH - 0.4));
				// (Half of them hug the shopfronts, the walls, the columns.)
				let z = if i % 2 == 0 { if z < plan::MID { NORTH + p.rng.range(0.15, 0.6) } else { SOUTH - p.rng.range(0.15, 0.6) } } else { z };
				if open_floor(f, x, z) {
					break (x, z);
				}
			};
			sprouts.push(Vec3::new(x, f as f32 * LEVEL, z));
		}
	}
	let mut walls = Vec::new();
	for f in 0..FLOORS {
		let y = f as f32 * LEVEL;
		let h = LEVEL - 0.35;
		walls.push(crate::render::overgrowth::InsideWall { origin: Vec3::new(X0, y, NORTH + 0.2), along: Vec3::Z, out: Vec3::X, len: SOUTH - NORTH - 0.4, high: h, climb: true });
		walls.push(crate::render::overgrowth::InsideWall { origin: Vec3::new(X1, y, SOUTH - 0.2), along: Vec3::NEG_Z, out: Vec3::NEG_X, len: SOUTH - NORTH - 0.4, high: h, climb: true });
		walls.push(crate::render::overgrowth::InsideWall { origin: Vec3::new(X1, y, Z1 - 0.01), along: Vec3::NEG_X, out: Vec3::NEG_Z, len: X1 - X0, high: 3.7, climb: f == 0 });
		// Hanging over the edge of every balcony, down into the well.
		if f > 0 {
			let ring = plan::void(f).ring(48);
			for i in 0..ring.len() {
				let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
				let along = (b - a).normalize_or_zero();
				let out = (plan::void(f).c - (a + b) * 0.5).normalize_or_zero();
				walls.push(crate::render::overgrowth::InsideWall {
					origin: Vec3::new(a.x, y - 2.6, a.y) + Vec3::new(out.x, 0.0, out.y) * 0.08,
					along: Vec3::new(along.x, 0.0, along.y),
					out: Vec3::new(out.x, 0.0, out.y),
					len: a.distance(b),
					high: 2.75,
					climb: false
				});
			}
		}
	}
	let mut b = crate::world::Builder {
		commands:  &mut *p.commands,
		meshes:    &mut *p.meshes,
		colliders: &mut *p.lot.cols
	};
	crate::render::overgrowth::inside(&mut b, p.assets, p.mats, p.images, p.rng, &walls, &sprouts);
	for u in units().iter().filter(|u| u.open()) {
		let y = u.y();
		for _ in 0..4 {
			let (x, t) = (p.rng.range(u.x0 + 0.5, u.x1 - 0.5), p.rng.range(0.6, plan::DEEP - 0.6));
			let m = k.grime[p.rng.below(4)].clone();
			let s = p.rng.range(0.8, 2.2);
			let spin = p.rng.range(0.0, PI);
			let lift = p.rng.range(0.0, 0.004);
			lay(p, &k.quad, &m, Vec3::new(x, y + 0.012 + lift, u.z(t)), Vec3::Y, Vec2::splat(s), spin);
		}
		litter(p, |p| (p.rng.range(u.x0 + 0.4, u.x1 - 0.4), p.rng.range(0.4, plan::DEEP - 0.4)), |x, t| Vec3::new(x, y, u.z(t)), 14);
		looted(p, u);
		shop_ceiling(p, u);
	}
	p.lot.flush(p.commands, p.meshes, p.look);
}

/// Paper, wrappers and bits of card, scattered.
fn litter(
	p: &mut Build,
	mut spot: impl FnMut(&mut Build) -> (f32, f32),
	at: impl Fn(f32, f32) -> Vec3,
	n: usize
) {
	for _ in 0..n {
		let (a, b) = spot(p);
		let c = at(a, b);
		let card = p.rng.chance(0.3);
		let (w, d) = if card { (p.rng.range(0.15, 0.4), p.rng.range(0.1, 0.3)) } else { (p.rng.range(0.08, 0.22), p.rng.range(0.06, 0.3)) };
		let shade = p.rng.range(0.55, 0.85);
		let colour = if card {
			rgb((150.0 * shade) as u8, (112.0 * shade) as u8, (72.0 * shade) as u8)
		} else {
			rgb((225.0 * shade) as u8, (220.0 * shade) as u8, (205.0 * shade) as u8)
		};
		let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_x(p.rng.range(-0.08, 0.08));
		p.lot.m(M::Cloth).turned(c + Vec3::Y * 0.006, Vec3::new(w * 0.5, 0.002, d * 0.5), q, colour);
	}
}

fn concourse(
	p: &mut Build,
	k: &Kit,
	glass: &Handle<StandardMaterial>,
	f: usize
) {
	let y = f as f32 * LEVEL;
	let spot = |p: &mut Build| loop {
		let (x, z) = (p.rng.range(X0 + 0.8, X1 - 0.8), p.rng.range(NORTH + 0.6, SOUTH - 0.6));
		if open_floor(f, x, z) {
			return (x, z);
		}
	};
	// Trodden-in dirt, darkest along the shopfronts where nobody swept.
	for i in 0..46 {
		let (x, mut z) = spot(p);
		if i % 2 == 0 {
			z = if z < plan::MID { NORTH + p.rng.range(0.2, 1.6) } else { SOUTH - p.rng.range(0.2, 1.6) };
		}
		let m = k.grime[p.rng.below(4)].clone();
		let s = Vec2::new(p.rng.range(1.0, 3.2), p.rng.range(0.9, 2.6));
		let spin = p.rng.range(0.0, PI);
		lay(p, &k.quad, &m, Vec3::new(x, y + 0.01 + i as f32 * 0.0001, z), Vec3::Y, s, spin);
	}
	// Where the roof lets the rain in: the top floor worst, and the bottom of the well.
	let wet = if f == 0 || f == FLOORS - 1 { 7 } else { 3 };
	for i in 0..wet {
		let (x, z) = spot(p);
		let m = k.puddle[p.rng.below(4)].clone();
		let s = Vec2::new(p.rng.range(1.2, 2.8), p.rng.range(1.0, 2.4));
		let spin = p.rng.range(0.0, PI);
		lay(p, &k.quad, &m, Vec3::new(x, y + 0.016 + i as f32 * 0.0002, z), Vec3::Y, s, spin);
	}
	litter(p, spot, |x, z| Vec3::new(x, y, z), 280);
	// Mud washed across it, where the water's run and dried, again and again.
	for i in 0..12 {
		let (x, z) = spot(p);
		let m = k.grime[p.rng.below(4)].clone();
		let s = Vec2::new(p.rng.range(4.0, 9.0), p.rng.range(2.5, 6.0));
		let spin = p.rng.range(0.0, PI);
		lay(p, &k.quad, &m, Vec3::new(x, y + 0.0085 + i as f32 * 0.0001, z), Vec3::Y, s, spin);
	}
	// Sheets of board and card over everything.
	for _ in 0..140 {
		let (x, z) = spot(p);
		let g = p.rng.range(90.0, 170.0);
		let brown = p.rng.chance(0.35);
		let c = if brown { rgb((g * 0.9) as u8, (g * 0.72) as u8, (g * 0.5) as u8) } else { rgb(g as u8, (g - 4.0) as u8, (g - 12.0) as u8) };
		let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_x(p.rng.range(-0.06, 0.06));
		let h = Vec3::new(p.rng.range(0.15, 0.6), 0.005, p.rng.range(0.12, 0.45));
		p.lot.m(M::Paint).turned(Vec3::new(x, y + 0.008 + p.rng.range(0.0, 0.01), z), h, q, c);
	}
	// Plaster and ceiling come down in lumps.
	for _ in 0..14 {
		let (x, z) = spot(p);
		let c = Vec3::new(x, y, z);
		for _ in 0..p.rng.below(6) + 4 {
			let o = Vec3::new(p.rng.range(-0.5, 0.5), 0.0, p.rng.range(-0.5, 0.5));
			let h = Vec3::new(p.rng.range(0.04, 0.16), p.rng.range(0.015, 0.05), p.rng.range(0.04, 0.16));
			let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_x(p.rng.range(-0.3, 0.3));
			let g = p.rng.range(140.0, 200.0) as u8;
			p.lot.m(M::Paint).turned(c + o + Vec3::Y * h.y, h, q, rgb(g, g, g - 8));
		}
		// And a ceiling panel, whole, face down where it landed.
		let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_z(p.rng.range(-0.12, 0.12));
		p.lot.m(M::Paint).turned(c + Vec3::new(0.6, 0.03, 0.2), Vec3::new(0.3, 0.008, 0.3), q, rgb(168, 164, 152));
	}
	// Glass out of a shopfront or two, and what's been dropped or dragged out.
	for _ in 0..4 {
		let north = p.rng.chance(0.5);
		let x = p.rng.range(X0 + 2.0, X1 - 2.0);
		let z0 = if north { NORTH + 0.25 } else { SOUTH - 0.25 };
		for _ in 0..18 {
			let at = Vec3::new(x + p.rng.range(-1.2, 1.2), y + 0.004 + p.rng.range(0.0, 0.003), z0 + p.rng.range(0.0, 1.4) * if north { 1.0 } else { -1.0 });
			let s = Vec2::new(p.rng.range(0.04, 0.2), p.rng.range(0.03, 0.14));
			let spin = p.rng.range(0.0, PI);
			lay(p, &k.quad, glass, at, Vec3::Y, s, spin);
		}
	}
	for _ in 0..10 {
		let (x, z) = spot(p);
		let at = Vec3::new(x, y, z);
		let yaw = p.rng.range(0.0, PI * 2.0);
		let size = p.rng.range(0.9, 1.3);
		match p.rng.below(6) {
			0 => tipped(p, "metal_trash_can", at, yaw, 0.24),
			1 => tipped(p, "plastic_monobloc_chair_01", at, yaw, 0.3),
			2 => p.model("plastic_bottle_gallon", at, yaw, 1.0, Vec2::ZERO, 0.0),
			3 => p.model("can_rusted", at, yaw, 1.0, Vec2::ZERO, 0.0),
			4 => tipped(p, "plastic_crate_01", at, yaw, 0.2),
			_ => p.model("cardboard_box_01", at, yaw, size, Vec2::ZERO, 0.0)
		}
	}
}

/// The staff corridor behind the south shops: stock and rubbish against the far wall, damp
/// coming down both walls, the floor never mopped.
/// The pipe run down each back corridor: from the stairs to the east end; heights and radii.
pub(super) const PIPES: (f32, f32) = (plan::FLIGHT.0 + 1.0, X1 - 0.2);
pub(super) const PIPE_AT: [(f32, f32); 2] = [(2.05, 0.07), (2.4, 0.055)];

/// Nothing stood against the back corridor's far wall here (no lockers, the dock, the stairs).
pub(super) fn far_clear(
	f: usize,
	x: f32
) -> bool {
	let lockers: &[f32] = match f {
		0 => &[-35.5, -18.5, 8.0],
		1 => &[-33.5, -13.5, 6.0],
		_ => &[-29.5, -14.5, 4.0]
	};
	x > plan::FLIGHT.0 + 1.0 && !lockers.iter().any(|l| (x - l).abs() < 1.3) && !(f == 0 && x > plan::DOCK.0 - 1.0 && x < plan::DOCK.1 + 1.0)
}

fn staff(
	p: &mut Build,
	k: &Kit,
	f: usize
) {
	let y = f as f32 * LEVEL;
	let doors: Vec<f32> = units()
		.iter()
		.filter(|u| u.floor == f && u.side > 0.0 && u.open())
		.map(|u| u.door())
		.collect();
	let clear = |x: f32| far_clear(f, x);
	// The old services along the far wall, high up: what bursts, now and then.
	let rust = p.mats.add(StandardMaterial {
		base_color: Color::srgb(0.34, 0.24, 0.17),
		metallic: 0.7,
		perceptual_roughness: 0.75,
		..default()
	});
	let gap = (f == 0).then_some((plan::DOCK.0 - 0.8, plan::DOCK.1 + 0.8));
	let runs: Vec<(f32, f32)> = match gap {
		Some((a, b)) => vec![(PIPES.0, a), (b, PIPES.1)],
		None => vec![PIPES]
	};
	for (a, b) in runs {
		for (hgt, r) in PIPE_AT {
			let mesh = p.meshes.add(Cylinder::new(r, b - a));
			p.commands.spawn((
				Mesh3d(mesh),
				MeshMaterial3d(rust.clone()),
				Transform::from_xyz((a + b) * 0.5, y + hgt, Z1 - 0.13).with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
				Loose
			));
		}
		let bracket = p.meshes.add(Cuboid::new(0.05, 0.5, 0.12));
		let mut x = a + 0.4;
		while x < b {
			p.commands.spawn((Mesh3d(bracket.clone()), MeshMaterial3d(rust.clone()), Transform::from_xyz(x, y + 2.22, Z1 - 0.07), Loose));
			x += 2.4;
		}
	}
	for i in 0..14 {
		let x = X0 + 2.0 + i as f32 * (X1 - X0 - 4.0) / 13.0 + p.rng.range(-1.2, 1.2);
		// Down the near wall (not over the doors or the passage), and the far one.
		if !doors.iter().any(|d| (x - d).abs() < 1.1) && !(x > PASSAGE.0 - 0.6 && x < PASSAGE.1 + 0.6) {
			let m = k.leak[p.rng.below(4)].clone();
			let s = Vec2::new(p.rng.range(0.5, 1.2), p.rng.range(1.6, 3.2));
			lay(p, &k.quad, &m, Vec3::new(x, y + 3.75 - s.y * 0.5, STAFF + 0.125 + i as f32 * 0.0003), Vec3::Z, s, 0.0);
		}
		let x2 = x + p.rng.range(-2.0, 2.0);
		if clear(x2) {
			let m = k.leak[p.rng.below(4)].clone();
			let s = Vec2::new(p.rng.range(0.5, 1.2), p.rng.range(1.6, 3.4));
			lay(p, &k.quad, &m, Vec3::new(x2, y + 3.75 - s.y * 0.5, Z1 - 0.005 - i as f32 * 0.0003), Vec3::NEG_Z, s, 0.0);
		}
	}
	for i in 0..18 {
		let x = p.rng.range(X0 + 1.0, X1 - 1.0);
		let z = p.rng.range(STAFF + 0.4, Z1 - 0.4);
		let m = k.grime[p.rng.below(4)].clone();
		let s = Vec2::new(p.rng.range(0.8, 2.4), p.rng.range(0.7, 1.6));
		let spin = p.rng.range(-0.3, 0.3);
		lay(p, &k.quad, &m, Vec3::new(x, y + 0.01 + i as f32 * 0.0001, z), Vec3::Y, s, spin);
	}
	if f == 0 || f == FLOORS - 1 {
		for i in 0..2 {
			let x = p.rng.range(X0 + 4.0, X1 - 4.0);
			let m = k.puddle[p.rng.below(4)].clone();
			lay(p, &k.quad, &m, Vec3::new(x, y + 0.015 + i as f32 * 0.0002, STAFF + 1.4), Vec3::Y, Vec2::new(2.2, 1.6), 0.0);
		}
	}
	litter(p, |p| (p.rng.range(X0 + 1.0, X1 - 1.0), p.rng.range(STAFF + 0.3, Z1 - 0.3)), |x, z| Vec3::new(x, y, z), 30);
	// Stock nobody came back for, up against the far wall (solid: there's room to pass).
	let mut x = X0 + 3.0;
	while x < X1 - 2.0 {
		x += p.rng.range(2.5, 6.0);
		if !clear(x) || x > X1 - 1.5 {
			continue;
		}
		let n = p.rng.below(3) + 1;
		for j in 0..n {
			let at = Vec3::new(x + j as f32 * 0.55, y, Z1 - 0.38);
			let yaw = p.rng.range(-0.25, 0.25);
			if p.rng.chance(0.25) {
				p.model("plastic_crate_01", at, yaw, 1.0, Vec2::new(0.25, 0.2), 0.32);
			} else {
				p.model("cardboard_box_01", at, yaw, 1.25, Vec2::new(0.26, 0.32), 0.42);
				if p.rng.chance(0.4) {
					let turn = yaw + p.rng.range(-0.4, 0.4);
					p.model("cardboard_box_01", at + Vec3::Y * 0.52, turn, 1.0, Vec2::ZERO, 0.0);
				}
			}
		}
		if p.rng.chance(0.3) {
			let at = Vec3::new(x + 1.0, y, Z1 - 0.9);
			let yaw = p.rng.range(0.0, PI * 2.0);
			tipped(p, "metal_trash_can", at, yaw, 0.24);
		}
	}
}

/// Cleared out: what was on the shelves is on the floor, trodden on, boxes split, clothes
/// pulled off the rails, the till's glass in pieces.
fn looted(
	p: &mut Build,
	u: &plan::Unit
) {
	let y = u.y();
	let colours = super::goods::palette(u.kind);
	for _ in 0..p.rng.below(40) + 45 {
		let (x, t) = (p.rng.range(u.x0 + 0.35, u.x1 - 0.35), p.rng.range(0.35, plan::DEEP - 0.35));
		let c = colours[p.rng.below(colours.len())];
		let shade = p.rng.range(0.55, 0.9);
		let c = [c[0] * shade, c[1] * shade, c[2] * shade, 1.0];
		let h = Vec3::new(p.rng.range(0.03, 0.14), p.rng.range(0.015, 0.07), p.rng.range(0.03, 0.12));
		// On its side, upside down, opened up.
		let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_x(if p.rng.chance(0.3) { FRAC_PI_2 } else { p.rng.range(-0.15, 0.15) });
		let lie = if q.mul_vec3(Vec3::Y).y.abs() < 0.5 { h.z.max(h.x) } else { h.y };
		p.lot.m(M::Gloss).turned(Vec3::new(x, y + lie + 0.004, u.z(t)), h, q, c);
	}
	// Clothes and cloth, dropped in heaps.
	for _ in 0..p.rng.below(10) + 6 {
		let (x, t) = (p.rng.range(u.x0 + 0.5, u.x1 - 0.5), p.rng.range(0.5, plan::DEEP - 0.5));
		let c = colours[p.rng.below(colours.len())];
		let at = Vec3::new(x, y, u.z(t));
		for j in 0..3 {
			let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_z(p.rng.range(-0.25, 0.25));
			let w = Vec3::new(p.rng.range(0.18, 0.4), 0.012, p.rng.range(0.15, 0.32));
			let o = Vec3::new(p.rng.range(-0.15, 0.15), 0.013 + j as f32 * 0.02, p.rng.range(-0.15, 0.15));
			p.lot.m(M::Cloth).turned(at + o, w, q, [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7, 1.0]);
		}
	}
	// Glass all over the front: the cases and the window, put through.
	for _ in 0..26 {
		let x = p.rng.range(u.x0 + 0.4, u.x1 - 0.4);
		let t = p.rng.range(-0.8, 1.6);
		let s = Vec2::new(p.rng.range(0.03, 0.18), p.rng.range(0.03, 0.12));
		let spin = p.rng.range(0.0, PI);
		let lift = p.rng.range(0.004, 0.008);
		let m = p.look.mats[&M::Glass].0.clone();
		let quad = p.meshes.add(Rectangle::new(1.0, 1.0));
		lay(p, &quad, &m, Vec3::new(x, y + lift, u.z(t)), Vec3::Y, s, spin);
	}
}

/// A suspended ceiling's grid over a rectangle at height `y` (looking down from above),
/// coming apart: tiles stained, tiles gone (black above), tiles hanging off one edge, and
/// the ones that came down lying on the floor at `floor`. `keep` says whether a cell's
/// there to be had (not over the well).
#[allow(clippy::too_many_arguments)]
fn grid(
	p: &mut Build,
	x: (f32, f32),
	z: (f32, f32),
	y: f32,
	floor: f32,
	keep: impl Fn(f32, f32) -> bool,
	gone: impl Fn(f32, f32) -> f32
) {
	const W: f32 = 1.2;
	const D: f32 = 0.6;
	let (nx, nz) = (((x.1 - x.0) / W) as usize, ((z.1 - z.0) / D) as usize);
	let ox = x.0 + (x.1 - x.0 - nx as f32 * W) * 0.5;
	let oz = z.0 + (z.1 - z.0 - nz as f32 * D) * 0.5;
	let bar = rgb(150, 146, 136);
	for i in 0..nx {
		for j in 0..nz {
			let (cx, cz) = (ox + (i as f32 + 0.5) * W, oz + (j as f32 + 0.5) * D);
			if !keep(cx, cz) {
				continue;
			}
			let c = Vec3::new(cx, y, cz);
			// The T-bars along two sides of every cell (bent and hanging, now and then).
			p.lot.tint(M::Steel, c + Vec3::new(-W * 0.5, -0.035, -D * 0.5), c + Vec3::new(W * 0.5, -0.02, -D * 0.5 + 0.024), bar);
			p.lot.tint(M::Steel, c + Vec3::new(-W * 0.5, -0.035, -D * 0.5), c + Vec3::new(-W * 0.5 + 0.024, -0.02, D * 0.5), bar);
			let r = p.rng.f();
			let gone = gone(cx, cz);
			if r < gone {
				// Gone: the dark above, and the tile below.
				p.lot.tint(M::Paint, c + Vec3::new(-W * 0.5, -0.012, -D * 0.5), c + Vec3::new(W * 0.5, -0.01, D * 0.5), rgb(6, 6, 7));
				if p.rng.chance(0.75) {
					let pieces = if p.rng.chance(0.4) { 2 } else { 1 };
					for k in 0..pieces {
						let w = if pieces == 2 { W * p.rng.range(0.3, 0.55) } else { W };
						let at = Vec3::new(cx + p.rng.range(-0.7, 0.7) + k as f32 * 0.3, floor, cz + p.rng.range(-0.5, 0.5));
						let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_z(p.rng.range(-0.1, 0.1)) * Quat::from_rotation_x(p.rng.range(-0.06, 0.06));
						let g = p.rng.range(105.0, 160.0) as u8;
						p.lot.m(M::Paint).turned(at + Vec3::Y * (0.012 + k as f32 * 0.016), Vec3::new(w * 0.5, 0.008, D * 0.5), q, rgb(g, g - 4, g - 14));
					}
				}
			} else if r < gone + 0.08 {
				// Hanging off one long edge.
				p.lot.tint(M::Paint, c + Vec3::new(-W * 0.5, -0.012, -D * 0.5), c + Vec3::new(W * 0.5, -0.01, D * 0.5), rgb(6, 6, 7));
				let drop = p.rng.range(0.5, 1.3);
				let hinge = c + Vec3::new(0.0, -0.03, -D * 0.5);
				let q = Quat::from_rotation_x(drop) * Quat::from_rotation_z(p.rng.range(-0.15, 0.15));
				let g = p.rng.range(110.0, 150.0) as u8;
				p.lot.m(M::Paint).turned(hinge + q * Vec3::new(0.0, 0.0, D * 0.5), Vec3::new(W * 0.48, 0.008, D * 0.5), q, rgb(g, g - 6, g - 16));
			} else {
				// Still up, browned by the leaks or just grey with it.
				let g = if p.rng.chance(0.25) { [p.rng.range(120.0, 150.0), p.rng.range(95.0, 118.0), p.rng.range(62.0, 80.0)] } else { [p.rng.range(150.0, 185.0); 3] };
				p.lot.tint(M::Paint, c + Vec3::new(-W * 0.5 + 0.012, -0.034, -D * 0.5 + 0.012), c + Vec3::new(W * 0.5 - 0.012, -0.022, D * 0.5 - 0.012), rgb(g[0] as u8, g[1] as u8, (g[2] - 8.0).max(0.0) as u8));
			}
		}
	}
}

/// The concourse's ceiling on a floor, as tiles, with the well kept clear.
fn ceiling(
	p: &mut Build,
	f: usize
) {
	let y = f as f32 * LEVEL;
	let hole = plan::void(f + 1).grown(0.9);
	let keep = move |x: f32, z: f32| !((x - hole.c.x).abs() < hole.a && (z - hole.c.y).abs() < hole.half(x));
	// Where it's given way altogether.
	let falls: Vec<(Vec2, f32)> = (0..3)
		.map(|_| loop {
			let (x, z) = (p.rng.range(X0 + 3.0, X1 - 3.0), p.rng.range(NORTH + 1.5, SOUTH - 1.5));
			if keep(x, z) && open_floor(f, x, z) {
				break (Vec2::new(x, z), p.rng.range(2.0, 3.6));
			}
		})
		.collect();
	let gone = {
		let falls = falls.clone();
		move |x: f32, z: f32| if falls.iter().any(|(c, r)| c.distance(Vec2::new(x, z)) < *r) { 0.92 } else { 0.3 }
	};
	let top = y + super::plan::SOFFIT;
	grid(p, (X0 + 0.05, X1 - 0.05), (NORTH + 0.35, SOUTH - 0.35), top, y, keep, gone);
	for (c, r) in falls {
		// Studs and cable down out of the hole, and the heap under it.
		for _ in 0..14 {
			let a = Vec3::new(c.x + p.rng.range(-r, r) * 0.8, top - 0.03, c.y + p.rng.range(-r, r) * 0.6);
			let len = p.rng.range(0.6, 2.6);
			let d = Vec3::new(p.rng.range(-0.6, 0.6), -1.0, p.rng.range(-0.6, 0.6)).normalize() * len;
			if p.rng.chance(0.5) {
				p.lot.m(M::Steel).tube(&[a, a + d * 0.5 + Vec3::new(0.0, -0.05, 0.0), a + d], 0.012, 6, rgb(120, 118, 112));
			} else {
				p.lot.m(M::Black).tube(&[a, a + d * 0.4 + Vec3::X * 0.1, a + d], 0.006, 4, rgb(20, 20, 20));
			}
		}
		for _ in 0..60 {
			let o = Vec2::new(p.rng.range(-1.0, 1.0), p.rng.range(-1.0, 1.0)) * r;
			let at = Vec3::new(c.x + o.x, y, c.y + o.y);
			if !open_floor(f, at.x, at.z) {
				continue;
			}
			let near = 1.0 - (o.length() / r).min(1.0);
			let q = Quat::from_rotation_y(p.rng.range(0.0, PI)) * Quat::from_rotation_x(p.rng.range(-0.35, 0.35) * near) * Quat::from_rotation_z(p.rng.range(-0.3, 0.3) * near);
			let g = p.rng.range(95.0, 165.0) as u8;
			let h = Vec3::new(p.rng.range(0.1, 0.5), p.rng.range(0.006, 0.03), p.rng.range(0.1, 0.4));
			p.lot.m(M::Paint).turned(at + Vec3::Y * (h.y + near * p.rng.range(0.0, 0.25)), h, q, rgb(g, g - 5, g - 15));
		}
	}
	// Mould across what's left of it.
	let quad = p.meshes.add(Rectangle::new(1.0, 1.0));
	for i in 0..26 {
		let (x, z) = (p.rng.range(X0 + 1.0, X1 - 1.0), p.rng.range(NORTH + 0.6, SOUTH - 0.6));
		if !keep(x, z) {
			continue;
		}
		let m = MOULD.with(|m| m.borrow().clone());
		let Some(m) = m else { continue };
		let s = Vec2::new(p.rng.range(1.0, 3.5), p.rng.range(0.8, 2.5));
		let spin = p.rng.range(0.0, PI);
		lay(p, &quad, &m[i % m.len()], Vec3::new(x, top - 0.037 - i as f32 * 0.0001, z), Vec3::NEG_Y, s, spin);
	}
}

thread_local! {
	/// The ceiling mould's materials, for `ceiling` (made in `decay`).
	static MOULD: std::cell::RefCell<Option<Vec<Handle<StandardMaterial>>>> = const { std::cell::RefCell::new(None) };
}

fn shop_ceiling(
	p: &mut Build,
	u: &plan::Unit
) {
	let (za, zb) = (u.z(0.3), u.z(plan::DEEP - 0.3));
	grid(p, (u.x0 + 0.25, u.x1 - 0.25), (za.min(zb), za.max(zb)), u.y() + 3.5, u.y(), |_, _| true, |_, _| 0.34);
}
