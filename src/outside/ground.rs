//! The ground: soil materials, leaf-litter and bare patches, the slabs and the
//! cinder-block steps.

use bevy::prelude::*;

use super::{
	logic::{from_building, EDGE},
	Surfaces
};
use crate::{
	story::BUILDING,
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

/// Break the litter's tiling up: overlapping patches at other scales.
pub(super) fn litter_patches(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng,
	more: &Surfaces
) {
	// Break the litter's tiling up: overlapping patches at other scales, turned, shifted and
	// tinted a little lighter or darker, so no repeat lines up across the clearing.
	let litter: Vec<Mat> = [
		(0.72, 0.66, 0.56, 4.3),
		(0.55, 0.52, 0.47, 5.6),
		(0.8, 0.7, 0.55, 3.1),
		(0.6, 0.6, 0.5, 6.4)
	]
	.iter()
	.map(|&(r, g, bl, tile)| Mat {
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
	let mut n = 0;
	while n < 520 {
		let (x, z) = (rng.range(-EDGE - 8.0, EDGE + 8.0), rng.range(-EDGE - 8.0, EDGE + 8.0));
		if from_building(x, z) < 0.3 {
			continue;
		}
		n += 1;
		let size = Vec3::new(rng.range(3.0, 9.0), 0.01, rng.range(3.0, 9.0));
		let y = -0.019 + (n % 5) as f32 * 0.0006;
		b.piece(
			Vec3::new(x, y, z),
			size,
			Quat::from_rotation_y(rng.range(0.0, 6.28)),
			&litter[n % litter.len()],
			Vec3::new(rng.f() * 9.0, 0.0, rng.f() * 9.0)
		);
	}
}

/// Bare earth: round the walls and in patches out into the clearing.
pub(super) fn bare_patches(
	b: &mut Builder,
	rng: &mut Rng,
	bare: &Mat
) {
	let (a, c) = BUILDING;
	for i in 0..170 {
		// Mostly hugging the building, a few out on the old paths.
		let near = i < 120;
		let (x, z) = if near {
			let t = rng.f();
			let per = 2.0 * ((c.x - a.x) + (c.y - a.y));
			let mut u = t * per;
			let out = rng.range(0.4, 3.2);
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
			(rng.range(-EDGE + 6.0, EDGE - 6.0), rng.range(-EDGE + 6.0, EDGE - 6.0))
		};
		if from_building(x, z) < 0.05 {
			continue;
		}
		let size = if near {
			Vec3::new(rng.range(2.0, 4.5), 0.01, rng.range(1.5, 3.5))
		} else {
			Vec3::new(rng.range(1.5, 4.0), 0.01, rng.range(1.2, 3.0))
		};
		let y = -0.016 + (i % 7) as f32 * 0.0015;
		b.piece(
			Vec3::new(x, y, z),
			size,
			Quat::from_rotation_y(rng.range(0.0, 6.28)),
			&bare,
			Vec3::new(rng.f() * 5.0, 0.0, rng.f() * 5.0)
		);
	}
}

/// The ground slabs round the building, and the invisible walls at the edge of the world.
pub(super) fn ground_slabs(
	b: &mut Builder,
	dirt: &Mat
) {
	let (a, c) = BUILDING;
	for (min, max) in [
		(
			Vec3::new(-EDGE - 20.0, -1.0, -EDGE - 20.0),
			Vec3::new(EDGE + 20.0, -0.02, a.y)
		),
		(
			Vec3::new(-EDGE - 20.0, -1.0, c.y),
			Vec3::new(EDGE + 20.0, -0.02, EDGE + 20.0)
		),
		(Vec3::new(-EDGE - 20.0, -1.0, a.y), Vec3::new(a.x, -0.02, c.y)),
		(Vec3::new(c.x, -1.0, a.y), Vec3::new(EDGE + 20.0, -0.02, c.y))
	] {
		b.wall(min, max, dirt);
	}
	for (min, max) in [
		(
			Vec3::new(-EDGE - 1.0, -1.0, -EDGE - 1.0),
			Vec3::new(EDGE + 1.0, 30.0, -EDGE)
		),
		(
			Vec3::new(-EDGE - 1.0, -1.0, EDGE),
			Vec3::new(EDGE + 1.0, 30.0, EDGE + 1.0)
		),
		(Vec3::new(-EDGE - 1.0, -1.0, -EDGE), Vec3::new(-EDGE, 30.0, EDGE)),
		(Vec3::new(EDGE, -1.0, -EDGE), Vec3::new(EDGE + 1.0, 30.0, EDGE))
	] {
		b.invisible(min, max);
	}
}

/// Old cinder blocks and a crate left under a few south windows.
pub(super) fn cinder_steps(
	b: &mut Builder,
	rng: &mut Rng,
	raw: &Mat
) {
	let (_, c) = BUILDING;
	for x in [-46.0, -34.0, -22.0, -9.0, 0.0, 9.0] {
		let z0 = c.y + 0.05;
		b.wall(
			Vec3::new(x - 0.45, -0.02, z0),
			Vec3::new(x + 0.45, 0.42, z0 + 0.55),
			raw
		);
		if rng.chance(0.5) {
			b.wall(
				Vec3::new(x - 0.2, 0.42, z0 + 0.05),
				Vec3::new(x + 0.25, 0.62, z0 + 0.45),
				raw
			);
		}
	}
}
