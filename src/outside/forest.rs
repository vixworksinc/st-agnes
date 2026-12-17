//! The forest: spruces, dead snags and fallen logs.

use bevy::prelude::*;

use super::{
	logic::from_building,
	scatter::{FallenLogs, Forest},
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
	more: &Surfaces,
	p: &Forest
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
	let variants: Vec<(Handle<Mesh>, Option<Handle<Mesh>>)> = (0..p.variants)
		.map(|i| {
			let dead = i >= p.variants - p.dead;
			let (trunk, crown) = tree(&mut Rng::new(p.seed + i as u64), dead);
			(b.meshes.add(trunk), crown.map(|m| b.meshes.add(m)))
		})
		.collect();
	let mut placed: Vec<Vec2> = Vec::new();
	let mut tries = 0;
	let live = p.variants - p.dead;
	while placed.len() < p.count && tries < p.tries {
		tries += 1;
		let at = Vec2::new(
			rng.range(-p.half_width, p.half_width),
			rng.range(-p.half_width, p.half_width)
		);
		let d = from_building(at.x, at.y);
		// A clearing round the building that thins out into forest.
		let keep = tex::smoothstep(p.clearing.0, p.clearing.1, d);
		let (lx0, lz0, lx1, lz1) = crate::hospital::LOT;
		let m = p.lot_margin;
		let in_lot = at.x > lx0 - m && at.x < lx1 + m && at.y > lz0 - m && at.y < lz1;
		if in_lot
			|| super::near_road(at, p.road_margin)
			|| !rng.chance(keep)
			|| p.keep_clear.iter().any(|&(x, z, r)| at.distance(Vec2::new(x, z)) < r)
		{
			continue;
		}
		if placed.iter().any(|q| q.distance(at) < p.spacing) {
			continue;
		}
		placed.push(at);
		let v = (rng.f() * variants.len() as f32) as usize % variants.len();
		let v = if v >= live && rng.chance(p.dead_swap) {
			v - live
		} else {
			v
		}; // dead trees are rarer
		let scale = rng.range(p.scale.0, p.scale.1);
		let t = Transform::from_xyz(at.x, -p.sink, at.y)
			.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
			.with_scale(Vec3::splat(scale));
		b.commands
			.spawn((Mesh3d(variants[v].0.clone()), MeshMaterial3d(more.bark.clone()), t));
		if let Some(crown) = &variants[v].1 {
			b.commands
				.spawn((Mesh3d(crown.clone()), MeshMaterial3d(needles_m.clone()), t));
		}
		let half = p.trunk_half * scale;
		b.invisible(
			Vec3::new(at.x - half, 0.0, at.y - half),
			Vec3::new(at.x + half, p.trunk_height, at.y + half)
		);
	}
}

/// Fallen logs.
pub(super) fn fallen_logs(
	b: &mut Builder,
	rng: &mut Rng,
	more: &Surfaces,
	p: &FallenLogs
) {
	for _ in 0..p.tries {
		let at = Vec2::new(
			rng.range(-p.half_width, p.half_width),
			rng.range(-p.half_width, p.half_width)
		);
		let (lx0, lz0, lx1, lz1) = crate::hospital::LOT;
		let m = p.lot_margin;
		if from_building(at.x, at.y) < p.building_gap
			|| p.keep_clear.iter().any(|&(x, z, r)| at.distance(Vec2::new(x, z)) < r)
			|| (at.x > lx0 - m && at.x < lx1 + m && at.y > lz0 - m && at.y < lz1)
		{
			continue;
		}
		if super::near_road(at, p.road_margin) {
			continue;
		}
		let len = rng.range(p.length.0, p.length.1);
		let r = rng.range(p.radius.0, p.radius.1);
		let yaw = rng.range(0.0, 6.28);
		let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
		let centre = Vec3::new(at.x, r * 0.8, at.y);
		b.rod(centre - dir * len * 0.5, centre + dir * len * 0.5, r, &more.bark_flat);
		b.invisible(
			centre - Vec3::new(len * 0.5 * dir.x.abs() + r, r, len * 0.5 * dir.z.abs() + r),
			centre + Vec3::new(len * 0.5 * dir.x.abs() + r, r, len * 0.5 * dir.z.abs() + r)
		);
	}
}
