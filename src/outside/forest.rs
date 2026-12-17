//! The forest: spruces, dead snags and fallen logs.

use bevy::prelude::*;

use super::{
	logic::{from_building, EDGE, SHED},
	trees::{needle_card, tree},
	Surfaces
};
use crate::{
	textures::{self as tex, Rng},
	world::Builder
};

/// The forest: spruces thinning out from the clearing, and a few dead snags.
pub(super) fn forest(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	more: &Surfaces
) {
	// No grass: the ground round the building is dead.
	// ---- the forest -------------------------------------------------------------------
	// Bark: the pine bark scan (see abandoned.rs).
	let needles_m = mats.add(StandardMaterial {
		base_color_texture: Some(images.add(needle_card())),
		alpha_mode: AlphaMode::Mask(0.45),
		perceptual_roughness: 0.7,
		reflectance: 0.35,
		double_sided: true,
		cull_mode: None,
		// (No diffuse transmission: it let the light through the needles and the
		// crowns looked see-through.)
		..default()
	});
	let variants: Vec<(Handle<Mesh>, Option<Handle<Mesh>>)> = (0..10)
		.map(|i| {
			let dead = i >= 8;
			let (trunk, crown) = tree(&mut Rng::new(900 + i), dead);
			(b.meshes.add(trunk), crown.map(|m| b.meshes.add(m)))
		})
		.collect();
	let mut placed: Vec<Vec2> = Vec::new();
	let mut tries = 0;
	while placed.len() < 650 && tries < 20000 {
		tries += 1;
		let p = Vec2::new(rng.range(-EDGE, EDGE), rng.range(-EDGE, EDGE));
		let d = from_building(p.x, p.y);
		// A clearing round the building that thins out into forest.
		let keep = tex::smoothstep(16.0, 34.0, d);
		let (lx0, lz0, lx1, lz1) = crate::hospital::LOT;
		let in_lot = p.x > lx0 - 3.0 && p.x < lx1 + 3.0 && p.y > lz0 - 3.0 && p.y < lz1;
		if in_lot
			|| super::near_road(p, 5.5)
			|| !rng.chance(keep)
			|| p.distance(Vec2::new(SHED.x, SHED.z)) < 7.0
			|| p.distance(Vec2::new(-6.0, -40.0)) < 9.0
		{
			continue;
		}
		if placed.iter().any(|q| q.distance(p) < 2.6) {
			continue;
		}
		placed.push(p);
		let v = (rng.f() * variants.len() as f32) as usize % variants.len();
		let v = if v >= 8 && rng.chance(0.6) { v - 8 } else { v }; // dead trees are rarer
		let scale = rng.range(0.8, 1.25);
		let t = Transform::from_xyz(p.x, -0.05, p.y)
			.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
			.with_scale(Vec3::splat(scale));
		b.commands
			.spawn((Mesh3d(variants[v].0.clone()), MeshMaterial3d(more.bark.clone()), t));
		if let Some(crown) = &variants[v].1 {
			b.commands
				.spawn((Mesh3d(crown.clone()), MeshMaterial3d(needles_m.clone()), t));
		}
		b.invisible(
			Vec3::new(p.x - 0.22 * scale, 0.0, p.y - 0.22 * scale),
			Vec3::new(p.x + 0.22 * scale, 6.0, p.y + 0.22 * scale)
		);
	}
}

/// Fallen logs.
pub(super) fn fallen_logs(
	b: &mut Builder,
	rng: &mut Rng,
	more: &Surfaces
) {
	for _ in 0..30 {
		let p = Vec2::new(rng.range(-90.0, 90.0), rng.range(-90.0, 90.0));
		let (lx0, lz0, lx1, lz1) = crate::hospital::LOT;
		if from_building(p.x, p.y) < 14.0
			|| p.distance(Vec2::new(SHED.x, SHED.z)) < 6.0
			|| (p.x > lx0 - 8.0 && p.x < lx1 + 8.0 && p.y > lz0 - 8.0 && p.y < lz1)
		{
			continue;
		}
		if super::near_road(p, 6.0) {
			continue;
		}
		let len = rng.range(3.0, 8.0);
		let r = rng.range(0.15, 0.3);
		let yaw = rng.range(0.0, 6.28);
		let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
		let centre = Vec3::new(p.x, r * 0.8, p.y);
		b.rod(centre - dir * len * 0.5, centre + dir * len * 0.5, r, &more.bark_flat);
		b.invisible(
			centre - Vec3::new(len * 0.5 * dir.x.abs() + r, r, len * 0.5 * dir.z.abs() + r),
			centre + Vec3::new(len * 0.5 * dir.x.abs() + r, r, len * 0.5 * dir.z.abs() + r)
		);
	}
}
