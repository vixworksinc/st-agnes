//! Debris round the building: loose bricks, rubble heaps, wall stumps, brush and vent stacks.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use super::{
	logic::{door_path, near_wall},
	meshes::brick_texture,
	scatter::Debris
};
use crate::{
	textures::Rng,
	world::{Builder, Mat}
};

/// Shared materials and meshes for the debris.
pub(super) struct DebrisKit {
	brick:       Mat,
	brick_bits:  [Handle<StandardMaterial>; 4],
	render_bits: [Handle<StandardMaterial>; 2],
	concrete:    Handle<StandardMaterial>,
	twig_m:      Handle<StandardMaterial>,
	brick_mesh:  Handle<Mesh>,
	half_mesh:   Handle<Mesh>,
	chunk_mesh:  Handle<Mesh>,
	flake_mesh:  Handle<Mesh>
}

/// What's lying around the building: brick and concrete debris thickest along
/// the walls, rubble heaps, the stumps of an outbuilding's walls, heaps of dead
/// brush, a few beams; on the roof, squat vent stacks.
pub(super) fn debris(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	raw: &Mat,
	wood: &Mat,
	p: &Debris
) {
	// (They swept up round the mall.)
	if crate::world::mall() {
		return;
	}
	let kit = debris_kit(b, mats, images, raw);
	loose_bricks(b, rng, &kit, p);
	concrete_chunks(b, rng, &kit, p);
	rubble_heaps(b, rng, &kit, p);
	wall_stumps(b, rng, &kit, p);
	brush_heaps(b, rng, &kit, p);
	beams(b, rng, wood, p);
	if !crate::world::school() {
		vent_stacks(b, mats, rng, raw, &kit, p);
	}
}

/// The brick texture, tinted brick and render bits, and the shared meshes.
fn debris_kit(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	raw: &Mat
) -> DebrisKit {
	let brick_tex = brick_texture();
	let brick = Mat {
		handle: mats.add(StandardMaterial {
			base_color_texture: Some(images.add(brick_tex.albedo)),
			normal_map_texture: Some(images.add(brick_tex.normal)),
			metallic_roughness_texture: Some(images.add(brick_tex.mr)),
			perceptual_roughness: 1.0,
			metallic: 1.0,
			..default()
		}),
		tile:   1.0
	};
	let base = mats.get(&raw.handle).cloned().unwrap_or_default();
	let tinted = |mats: &mut Assets<StandardMaterial>, col: Color| {
		mats.add(StandardMaterial {
			base_color: col,
			..base.clone()
		})
	};
	let brick_bits = [
		tinted(mats, Color::srgb(0.95, 0.62, 0.5)),
		tinted(mats, Color::srgb(0.85, 0.5, 0.4)),
		tinted(mats, Color::srgb(1.0, 0.95, 0.88)),
		tinted(mats, Color::srgb(0.7, 0.66, 0.6))
	];
	let render_bits = [
		tinted(mats, Color::srgb(1.05, 0.85, 0.82)),
		tinted(mats, Color::srgb(1.05, 0.98, 0.88))
	];
	let concrete = raw.handle.clone();
	let twig_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.17, 0.14, 0.12),
		perceptual_roughness: 0.95,
		..default()
	});
	let brick_mesh = b.meshes.add(Cuboid::new(0.25, 0.065, 0.12));
	let half_mesh = b.meshes.add(Cuboid::new(0.12, 0.065, 0.12));
	let chunk_mesh = b.meshes.add(Cuboid::new(1.0, 1.0, 1.0));
	let flake_mesh = b.meshes.add(Cuboid::new(1.0, 0.02, 1.0));
	DebrisKit {
		brick,
		brick_bits,
		render_bits,
		concrete,
		twig_m,
		brick_mesh,
		half_mesh,
		chunk_mesh,
		flake_mesh
	}
}

/// Loose bricks, halves and broken render along the walls.
fn loose_bricks(
	b: &mut Builder,
	rng: &mut Rng,
	kit: &DebrisKit,
	d: &Debris
) {
	let DebrisKit {
		brick_mesh,
		half_mesh,
		flake_mesh,
		brick_bits,
		render_bits,
		..
	} = kit;
	// Loose bricks, halves and broken render along the walls.
	for i in 0..d.bricks {
		let p = near_wall(rng, d.brick_spread);
		if door_path(p) {
			continue;
		}
		let (mesh, m) = if i % d.half_every == 0 {
			(half_mesh.clone(), &brick_bits[rng.below(4)])
		} else {
			(brick_mesh.clone(), &brick_bits[rng.below(4)])
		};
		let on_edge = rng.chance(0.25);
		let rot = Quat::from_rotation_y(rng.range(0.0, TAU))
			* Quat::from_rotation_x(if on_edge { FRAC_PI_2 } else { rng.range(-0.12, 0.12) });
		let y = if on_edge { 0.04 } else { 0.02 };
		b.commands.spawn((
			Mesh3d(mesh),
			MeshMaterial3d(m.clone()),
			Transform::from_xyz(p.x, y, p.y).with_rotation(rot)
		));
	}
	for _ in 0..d.flakes {
		let p = near_wall(rng, d.flake_spread);
		if door_path(p) {
			continue;
		}
		let s = rng.range(0.08, 0.35);
		let m = &render_bits[rng.below(2)];
		b.commands.spawn((
			Mesh3d(flake_mesh.clone()),
			MeshMaterial3d(m.clone()),
			Transform::from_xyz(p.x, 0.01, p.y)
				.with_rotation(
					Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_z(rng.range(-0.15, 0.15))
				)
				.with_scale(Vec3::new(s, 1.0, s * rng.range(0.4, 1.0)))
		));
	}
}

/// Concrete chunks, further out too.
fn concrete_chunks(
	b: &mut Builder,
	rng: &mut Rng,
	kit: &DebrisKit,
	d: &Debris
) {
	let DebrisKit {
		chunk_mesh, concrete, ..
	} = kit;
	for _ in 0..d.chunks {
		let p = near_wall(rng, d.chunk_spread);
		if door_path(p) {
			continue;
		}
		let s = Vec3::new(rng.range(0.1, 0.55), rng.range(0.06, 0.3), rng.range(0.1, 0.5));
		if s.x.max(s.z) > 0.32 {
			let r = s.x.max(s.z) * 0.4;
			b.invisible(
				Vec3::new(p.x - r, -0.1, p.y - r),
				Vec3::new(p.x + r, s.y * 0.6, p.y + r)
			);
		}
		b.commands.spawn((
			Mesh3d(chunk_mesh.clone()),
			MeshMaterial3d(concrete.clone()),
			Transform::from_xyz(p.x, s.y * 0.35, p.y)
				.with_rotation(Quat::from_euler(
					EulerRot::YXZ,
					rng.range(0.0, TAU),
					rng.range(-0.3, 0.3),
					rng.range(-0.3, 0.3)
				))
				.with_scale(s)
		));
	}
}

/// Rubble heaps: brick and concrete piled into mounds.
fn rubble_heaps(
	b: &mut Builder,
	rng: &mut Rng,
	kit: &DebrisKit,
	d: &Debris
) {
	let DebrisKit {
		chunk_mesh,
		brick_mesh,
		brick_bits,
		concrete,
		..
	} = kit;
	for &((cx, cz), r, h) in &d.heaps {
		let centre = Vec2::new(cx, cz);
		let n = (r * r * d.heap_density) as usize;
		for _ in 0..n {
			let ang = rng.range(0.0, TAU);
			let rr = r * rng.f().sqrt();
			let p = centre + Vec2::new(ang.cos(), ang.sin()) * rr;
			let top = h * (1.0 - (rr / r).powi(2)).max(0.0);
			let y = top * rng.range(0.55, 1.0);
			let big = rng.chance(0.3);
			let (mesh, m, scale) = if big {
				(
					chunk_mesh.clone(),
					concrete.clone(),
					Vec3::new(rng.range(0.15, 0.6), rng.range(0.08, 0.3), rng.range(0.15, 0.5))
				)
			} else {
				(brick_mesh.clone(), brick_bits[rng.below(4)].clone(), Vec3::ONE)
			};
			b.commands.spawn((
				Mesh3d(mesh),
				MeshMaterial3d(m),
				Transform::from_xyz(p.x, y, p.y)
					.with_rotation(Quat::from_euler(
						EulerRot::YXZ,
						rng.range(0.0, TAU),
						rng.range(-0.8, 0.8),
						rng.range(-0.8, 0.8)
					))
					.with_scale(scale)
			));
		}
		// Solid: stepped tiers you can clamber up.
		let tiers = ((h / 0.3).ceil() as usize).max(1);
		for t in 0..tiers {
			let top = h * (t + 1) as f32 / tiers as f32;
			let reach = r * (1.0 - top / h).max(0.0).sqrt() * 0.92 + 0.15;
			b.invisible(
				Vec3::new(centre.x - reach, -0.1, centre.y - reach),
				Vec3::new(centre.x + reach, top * 0.9, centre.y + reach)
			);
		}
	}
}

/// What's left of an outbuilding east of the hall: brick wall stumps with broken tops.
fn wall_stumps(
	b: &mut Builder,
	rng: &mut Rng,
	kit: &DebrisKit,
	d: &Debris
) {
	let DebrisKit { brick, .. } = kit;
	for &((x0, z0), (x1, z1)) in &d.wall_stumps {
		let (from, to) = (Vec2::new(x0, z0), Vec2::new(x1, z1));
		let len = from.distance(to);
		let dir = (to - from) / len;
		let cols = (len / 0.25) as usize;
		let mut h = rng.range(0.4, 1.4);
		for k in 0..cols {
			h = (h + rng.range(-0.18, 0.18)).clamp(0.08, 1.6);
			if rng.chance(0.06) {
				continue; // a gap
			}
			let p = from + dir * (k as f32 + 0.5) * 0.25;
			let hw = Vec2::new(
				dir.x.abs() * 0.125 + dir.y.abs() * 0.12,
				dir.y.abs() * 0.125 + dir.x.abs() * 0.12
			);
			let top = (h * 13.0).round() / 13.0;
			b.wall(
				Vec3::new(p.x - hw.x, -0.02, p.y - hw.y),
				Vec3::new(p.x + hw.x, top, p.y + hw.y),
				&brick
			);
		}
	}
}

/// Heaps of dead brush and branches.
fn brush_heaps(
	b: &mut Builder,
	rng: &mut Rng,
	kit: &DebrisKit,
	d: &Debris
) {
	let DebrisKit { twig_m, .. } = kit;
	let reach = d.brush_radius;
	for &(cx, cz) in &d.brush_heaps {
		let centre = Vec2::new(cx, cz);
		for _ in 0..d.twigs {
			let ang = rng.range(0.0, TAU);
			let rr = reach * rng.f().sqrt();
			let p0 = centre + Vec2::new(ang.cos(), ang.sin()) * rr;
			let y0 = 0.6 * (1.0 - (rr / reach).powi(2)) * rng.f();
			let len = rng.range(0.4, 1.6);
			let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.25, 0.5), rng.range(-1.0, 1.0)).normalize() * len;
			let a0 = Vec3::new(p0.x, y0, p0.y);
			let mid = a0 + d * 0.5 + Vec3::new(rng.range(-0.08, 0.08), rng.range(-0.05, 0.08), rng.range(-0.08, 0.08));
			let r = rng.range(0.005, 0.016);
			b.polyline(&[a0, mid, a0 + d], r, &twig_m);
			if rng.chance(0.5) {
				let fork = mid + Vec3::new(rng.range(-0.3, 0.3), rng.range(0.0, 0.25), rng.range(-0.3, 0.3));
				b.rod(mid, fork, r * 0.6, &twig_m);
			}
		}
	}
}

/// A few beams and boards thrown out of the windows.
fn beams(
	b: &mut Builder,
	rng: &mut Rng,
	wood: &Mat,
	d: &Debris
) {
	for _ in 0..d.beams {
		let p = near_wall(rng, d.beam_spread);
		if door_path(p) {
			continue;
		}
		let size = Vec3::new(rng.range(1.2, 3.2), rng.range(0.03, 0.12), rng.range(0.12, 0.22));
		let tilt = rng.range(-0.1, 0.25);
		b.piece(
			Vec3::new(p.x, size.y * 0.5 + tilt.max(0.0) * size.x * 0.4, p.y),
			size,
			Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_z(tilt),
			wood,
			Vec3::new(p.x, 0.0, p.y)
		);
	}
}

/// Vent stacks on the roof.
fn vent_stacks(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng,
	raw: &Mat,
	kit: &DebrisKit,
	d: &Debris
) {
	let DebrisKit { brick_bits, .. } = kit;
	let base = mats.get(&raw.handle).cloned().unwrap_or_default();
	let tinted = |mats: &mut Assets<StandardMaterial>, col: Color| {
		mats.add(StandardMaterial {
			base_color: col,
			..base.clone()
		})
	};
	let roof = crate::maps::extension::FLOORS as f32 * crate::maps::extension::LEVEL;
	let stack = b.meshes.add(Cylinder::new(0.38, 0.9).mesh().resolution(20));
	let cap = b.meshes.add(Cylinder::new(0.46, 0.06).mesh().resolution(20));
	let rust_cap = tinted(mats, Color::srgb(0.6, 0.35, 0.22));
	for &x in &d.vent_x {
		for &z in &d.vent_z {
			if rng.chance(d.vent_skip) {
				continue;
			}
			// (Not up through the floor that's on the wing's roof.)
			if x < -11.5 {
				rng.range(-0.06, 0.06);
				continue;
			}
			b.commands.spawn((
				Mesh3d(stack.clone()),
				MeshMaterial3d(brick_bits[3].clone()),
				Transform::from_xyz(x, roof + 0.45, z)
			));
			b.commands.spawn((
				Mesh3d(cap.clone()),
				MeshMaterial3d(rust_cap.clone()),
				Transform::from_xyz(x, roof + 0.93, z).with_rotation(Quat::from_rotation_x(rng.range(-0.06, 0.06)))
			));
		}
	}
}
