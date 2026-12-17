//! The car park in front of the building: a cracked concrete pour with potholes,
//! heaved chunks and painted bays.

use bevy::prelude::*;

use super::{logic::walk, Palette, LOT};
use crate::{
	textures::Rng,
	world::{Builder, Mat}
};

/// One old pour of concrete over the whole lot, broken up, with its bay markings.
pub(super) fn car_park(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng,
	gravel: &Mat,
	palette: &Palette
) {
	let Palette { asphalt, line, .. } = palette;
	let (lx0, lz0, lx1, lz1) = LOT;
	// One old pour of concrete over the whole lot, broken up: long wandering cracks that
	// fork, potholes down to the dirt, and chunks heaved up by the roots.
	let concrete = Mat {
		handle: mats
			.get(&gravel.handle)
			.cloned()
			.map(|m| {
				mats.add(StandardMaterial {
					base_color: Color::srgb(0.8, 0.8, 0.82),
					perceptual_roughness: 0.9,
					..m
				})
			})
			.unwrap_or_else(|| asphalt.clone()),
		tile:   gravel.tile * 1.6
	};
	b.piece(
		Vec3::new((lx0 + lx1) / 2.0, -0.005, (lz0 + lz1) / 2.0),
		Vec3::new(lx1 - lx0, 0.03, lz1 - lz0),
		Quat::IDENTITY,
		&concrete,
		Vec3::ZERO
	);
	let crack = mats.add(StandardMaterial {
		base_color: Color::srgb(0.03, 0.03, 0.025),
		perceptual_roughness: 1.0,
		..default()
	});
	let soil = mats.add(StandardMaterial {
		base_color: Color::srgb(0.11, 0.09, 0.07),
		perceptual_roughness: 1.0,
		..default()
	});
	let lines = crack_lines(rng);
	spawn_cracks(b, lines, &crack);
	potholes(b, rng, &soil, &crack);
	heaved_chunks(b, rng, &concrete);
	bay_lines(b, line);
}

/// Long wandering cracks that fork: each a (start, end, width) segment.
fn crack_lines(rng: &mut Rng) -> Vec<(Vec2, Vec2, f32)> {
	let (lx0, lz0, lx1, lz1) = LOT;
	let inside = |p: Vec2| p.x > lx0 + 0.3 && p.x < lx1 - 0.3 && p.y > lz0 + 0.3 && p.y < lz1 - 0.3;
	let mut lines: Vec<(Vec2, Vec2, f32)> = Vec::new();
	for _ in 0..70 {
		let p = Vec2::new(rng.range(lx0, lx1), rng.range(lz0, lz1));
		let dir = rng.range(0.0, std::f32::consts::TAU);
		let len = 8 + rng.below(30);
		let w = rng.range(0.015, 0.045);
		walk(&mut lines, rng, &inside, p, dir, len, w, 0);
		if rng.chance(0.5) {
			walk(&mut lines, rng, &inside, p, dir + std::f32::consts::PI, len / 2, w, 0);
		}
	}
	lines
}

/// All the cracks as one flat mesh.
fn spawn_cracks(
	b: &mut Builder,
	lines: Vec<(Vec2, Vec2, f32)>,
	crack: &Handle<StandardMaterial>
) {
	let (mut pos, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<u32>::new());
	for (p, q, w) in &lines {
		let d = (*q - *p).normalize_or_zero();
		let (p, q) = (*p - d * w, *q + d * w);
		let n = Vec2::new(-d.y, d.x) * *w * 0.5;
		let base = pos.len() as u32;
		for c in [p - n, p + n, q + n, q - n] {
			pos.push([c.x, 0.0115, c.y]);
		}
		idx.extend([
			base,
			base + 1,
			base + 2,
			base,
			base + 2,
			base + 3,
			base,
			base + 2,
			base + 1,
			base,
			base + 3,
			base + 2
		]);
	}
	let count = pos.len();
	let mesh = Mesh::new(
		bevy::render::mesh::PrimitiveTopology::TriangleList,
		bevy::asset::RenderAssetUsages::RENDER_WORLD
	)
	.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
	.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; count])
	.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; count])
	.with_inserted_indices(bevy::render::mesh::Indices::U32(idx));
	b.commands.spawn((
		Mesh3d(b.meshes.add(mesh)),
		MeshMaterial3d(crack.clone()),
		Transform::IDENTITY,
		bevy::pbr::NotShadowCaster
	));
}

/// Potholes: ragged patches where the concrete has gone and the soil shows.
fn potholes(
	b: &mut Builder,
	rng: &mut Rng,
	soil: &Handle<StandardMaterial>,
	crack: &Handle<StandardMaterial>
) {
	let (lx0, lz0, lx1, lz1) = LOT;
	for _ in 0..22 {
		let p = Vec2::new(rng.range(lx0 + 1.0, lx1 - 1.0), rng.range(lz0 + 1.0, lz1 - 1.0));
		let r = rng.range(0.3, 1.1);
		for _ in 0..4 {
			let o = Vec2::new(rng.range(-r, r), rng.range(-r, r)) * 0.4;
			let rr = r * rng.range(0.5, 0.9);
			b.deco(
				Cylinder::new(rr, 0.004).mesh().resolution(7).into(),
				&soil,
				Transform::from_xyz(p.x + o.x, 0.0117, p.y + o.y)
					.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
					.with_scale(Vec3::new(1.0, 1.0, rng.range(0.5, 1.0)))
			);
			b.deco(
				Cylinder::new(rr + 0.04, 0.003).mesh().resolution(7).into(),
				&crack,
				Transform::from_xyz(p.x + o.x, 0.0112, p.y + o.y)
					.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
			);
		}
	}
}

/// Chunks broken loose and pushed up, edges showing.
fn heaved_chunks(
	b: &mut Builder,
	rng: &mut Rng,
	concrete: &Mat
) {
	let (lx0, lz0, lx1, lz1) = LOT;
	for _ in 0..12 {
		let p = Vec2::new(rng.range(lx0 + 1.0, lx1 - 1.0), rng.range(lz0 + 1.0, lz1 - 1.0));
		let r = rng.range(0.2, 0.5);
		let tilt = Quat::from_rotation_y(rng.range(0.0, 6.28))
			* Quat::from_rotation_x(rng.range(-0.12, 0.12))
			* Quat::from_rotation_z(rng.range(-0.12, 0.12));
		let mesh: Mesh = Cylinder::new(r, 0.05).mesh().resolution(4 + rng.below(2) as u32).into();
		b.deco(
			mesh,
			&concrete.handle,
			Transform::from_xyz(p.x, rng.range(-0.01, 0.03), p.y)
				.with_rotation(tilt)
				.with_scale(Vec3::new(rng.range(0.6, 1.4), 1.0, rng.range(0.4, 0.9)))
		);
	}
}

/// Two rows of bays, west of the door, nose to the building and back to back; hatching where the ambulances stopped.
fn bay_lines(
	b: &mut Builder,
	line: &Handle<StandardMaterial>
) {
	for row_z in [-12.0f32, -22.0] {
		let mut x = -40.0;
		while x < -14.0 {
			b.deco(
				Cuboid::new(0.1, 0.035, 4.6).into(),
				&line,
				Transform::from_xyz(x, 0.0, row_z - 2.3)
			);
			x += 2.6;
		}
	}
	// Hatching where the ambulances stopped.
	for i in 0..6 {
		let x = 6.0 + i as f32 * 0.9;
		b.deco(
			Cuboid::new(0.12, 0.035, 3.0).into(),
			&line,
			Transform::from_xyz(x, 0.0, -11.5).with_rotation(Quat::from_rotation_y(0.6))
		);
	}
}
