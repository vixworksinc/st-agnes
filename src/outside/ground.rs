//! The ground: soil materials, leaf-litter and bare patches (the slabs and cinder-block steps are data).

use bevy::prelude::*;

use super::{
	logic::from_building,
	scatter::{BareEarth, LeafLitter},
	Surfaces
};
use crate::{
	story::building,
	textures::Rng,
	world::{Builder, Mat}
};

/// The clearing's soil: years of fallen leaves and needles over the dirt scan, and bare trodden earth.
pub(super) fn soil_materials(
	mats: &mut Assets<StandardMaterial>,
	more: &Surfaces
) -> (Mat, Mat) {
	// The soil outside: the dirt scan, darker and a little mossy.
	// Dead ground: the bare gravelly dirt scan, darkened and drained to a dead
	// grey-brown. Nothing grows here.
	// The clearing: years of fallen leaves and needles over the soil (the leaf litter scan).
	let ground = Mat {
		handle: mats
			.get(&more.ground.handle)
			.cloned()
			.map(|m| {
				mats.add(StandardMaterial {
					base_color: Color::srgb(0.66, 0.62, 0.56),
					..m
				})
			})
			.unwrap_or_else(|| more.ground.handle.clone()),
		tile:   7.0
	};
	// Bare, trodden earth: round the walls and in patches out into the clearing.
	let bare = Mat {
		handle: mats
			.get(&more.dirt.handle)
			.cloned()
			.map(|m| {
				mats.add(StandardMaterial {
					base_color: Color::srgb(0.6, 0.56, 0.5),
					..m
				})
			})
			.unwrap_or_else(|| more.dirt.handle.clone()),
		tile:   2.8
	};
	(ground, bare)
}

/// Break the litter's tiling up: overlapping patches at other scales, turned, shifted and
/// tinted a little lighter or darker, so no repeat lines up across the clearing.
pub(super) fn litter_patches(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng,
	more: &Surfaces,
	p: &LeafLitter,
	edge: f32
) {
	let litter: Vec<Mat> = p
		.tints
		.iter()
		.map(|&((r, g, bl), tile)| Mat {
			handle: mats
				.get(&more.ground.handle)
				.cloned()
				.map(|m| {
					mats.add(StandardMaterial {
						base_color: Color::srgb(r, g, bl),
						..m
					})
				})
				.unwrap_or_else(|| more.ground.handle.clone()),
			tile
		})
		.collect();
	let reach = edge + p.margin;
	let mut n = 0;
	while n < p.count {
		let (x, z) = (rng.range(-reach, reach), rng.range(-reach, reach));
		if from_building(x, z) < p.building_gap {
			continue;
		}
		n += 1;
		let size = Vec3::new(rng.range(p.size.0, p.size.1), 0.01, rng.range(p.size.0, p.size.1));
		let y = p.y + (n % 5) as f32 * p.layer_step;
		b.piece(
			Vec3::new(x, y, z),
			size,
			Quat::from_rotation_y(rng.range(0.0, 6.28)),
			&litter[n % litter.len()],
			Vec3::new(rng.f() * p.uv_shift, 0.0, rng.f() * p.uv_shift)
		);
	}
}

/// Bare earth: round the walls and in patches out into the clearing.
pub(super) fn bare_patches(
	b: &mut Builder,
	rng: &mut Rng,
	bare: &Mat,
	p: &BareEarth,
	edge: f32
) {
	let (a, c) = building();
	for i in 0..p.count {
		// Mostly hugging the building, a few out on the old paths.
		let near = i < p.near;
		let (x, z) = if near {
			let t = rng.f();
			let per = 2.0 * ((c.x - a.x) + (c.y - a.y));
			let mut u = t * per;
			let out = rng.range(p.near_out.0, p.near_out.1);
			let w = c.x - a.x;
			let h = c.y - a.y;
			if u < w {
				(a.x + u, a.y - out)
			} else {
				u -= w;
				if u < h {
					(c.x + out, a.y + u)
				} else {
					u -= h;
					if u < w {
						(c.x - u, c.y + out)
					} else {
						u -= w;
						(a.x - out, c.y - u)
					}
				}
			}
		} else {
			let reach = edge - p.far_inset;
			(rng.range(-reach, reach), rng.range(-reach, reach))
		};
		if from_building(x, z) < p.building_gap {
			continue;
		}
		let (sx, sz) = if near { p.near_size } else { p.far_size };
		let size = Vec3::new(rng.range(sx.0, sx.1), 0.01, rng.range(sz.0, sz.1));
		let y = p.y + (i % 7) as f32 * p.layer_step;
		b.piece(
			Vec3::new(x, y, z),
			size,
			Quat::from_rotation_y(rng.range(0.0, 6.28)),
			bare,
			Vec3::new(rng.f() * p.uv_shift, 0.0, rng.f() * p.uv_shift)
		);
	}
}
