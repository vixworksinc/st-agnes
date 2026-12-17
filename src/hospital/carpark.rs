//! The car park's cracked concrete: the random part. The pour itself, the bay lines and the hatching
//! are data (`assets/maps/hospital/car_park.ron`); here the cracks, potholes and heaved chunks are
//! scattered over it from the seeded random numbers.

use bevy::prelude::*;

use super::{logic::walk, LOT};
use crate::{
	outside::scatter::CarParkWear,
	textures::Rng,
	world::{Builder, Mat}
};

/// Break up the pour: long wandering cracks that fork, potholes down to the dirt, and chunks heaved up by the roots.
pub(super) fn car_park(
	b: &mut Builder,
	rng: &mut Rng,
	concrete: &Mat,
	crack: &Handle<StandardMaterial>,
	soil: &Handle<StandardMaterial>,
	wear: &CarParkWear
) {
	let lines = crack_lines(rng, wear);
	spawn_cracks(b, lines, crack);
	potholes(b, rng, soil, crack, wear);
	heaved_chunks(b, rng, concrete, wear);
}

/// Long wandering cracks that fork: each a (start, end, width) segment.
fn crack_lines(
	rng: &mut Rng,
	wear: &CarParkWear
) -> Vec<(Vec2, Vec2, f32)> {
	let (lx0, lz0, lx1, lz1) = LOT;
	let inside = |p: Vec2| p.x > lx0 + 0.3 && p.x < lx1 - 0.3 && p.y > lz0 + 0.3 && p.y < lz1 - 0.3;
	let mut lines: Vec<(Vec2, Vec2, f32)> = Vec::new();
	for _ in 0..wear.cracks {
		let p = Vec2::new(rng.range(lx0, lx1), rng.range(lz0, lz1));
		let dir = rng.range(0.0, std::f32::consts::TAU);
		let len = wear.crack_steps.0 + rng.below(wear.crack_steps.1);
		let w = rng.range(wear.crack_width.0, wear.crack_width.1);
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
	crack: &Handle<StandardMaterial>,
	wear: &CarParkWear
) {
	let (lx0, lz0, lx1, lz1) = LOT;
	for _ in 0..wear.potholes {
		let p = Vec2::new(rng.range(lx0 + 1.0, lx1 - 1.0), rng.range(lz0 + 1.0, lz1 - 1.0));
		let r = rng.range(wear.pothole_r.0, wear.pothole_r.1);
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
	concrete: &Mat,
	wear: &CarParkWear
) {
	let (lx0, lz0, lx1, lz1) = LOT;
	for _ in 0..wear.chunks {
		let p = Vec2::new(rng.range(lx0 + 1.0, lx1 - 1.0), rng.range(lz0 + 1.0, lz1 - 1.0));
		let r = rng.range(wear.chunk_r.0, wear.chunk_r.1);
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
