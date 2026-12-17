//! Plain-colour materials, ceiling tiles, water and the decal materials.

use bevy::prelude::*;

use super::{
	super::logic::{PAINT_HALL, PAINT_OFFICE},
	scans::{PickedA, PickedB}
};
use crate::textures::{self as tex};

pub(super) struct Plain {
	pub(super) rubble_m:   Handle<StandardMaterial>,
	pub(super) rebar_m:    Handle<StandardMaterial>,
	pub(super) grid_m:     Handle<StandardMaterial>,
	pub(super) galv_m:     Handle<StandardMaterial>,
	pub(super) cable_m:    Handle<StandardMaterial>,
	pub(super) pipe_m:     Handle<StandardMaterial>,
	pub(super) paper_ms:   [Handle<StandardMaterial>; 3],
	pub(super) leaf_ms:    [Handle<StandardMaterial>; 3],
	pub(super) flake_ms:   [Handle<StandardMaterial>; 2],
	pub(super) glass_m:    Handle<StandardMaterial>,
	pub(super) fabric_m:   Handle<StandardMaterial>,
	pub(super) card_m:     Handle<StandardMaterial>,
	pub(super) tin_m:      Handle<StandardMaterial>,
	pub(super) bottle_m:   Handle<StandardMaterial>,
	pub(super) diffuser_m: Handle<StandardMaterial>
}

pub(super) struct Watery {
	pub(super) tile_ms:       Vec<Handle<StandardMaterial>>,
	pub(super) flood_water_m: Handle<StandardMaterial>,
	pub(super) puddle_m:      Handle<StandardMaterial>,
	pub(super) damp_m:        Handle<StandardMaterial>,
	pub(super) stain_ms:      Vec<Handle<StandardMaterial>>,
	pub(super) mould_ms:      Vec<Handle<StandardMaterial>>,
	pub(super) tide_img:      Handle<Image>
}

/// Plain-colour materials, and those for meshes without tangents (rods, rocks, spheres).
pub(super) fn plain_materials(
	mats: &mut Assets<StandardMaterial>,
	a: &PickedA,
	b: &PickedB
) -> Plain {
	let raw_albedo = a.raw_albedo.clone();
	let raw_mr = a.raw_mr.clone();
	let rust_albedo = a.rust_albedo.clone();
	let rust_mr = a.rust_mr.clone();
	let wood_albedo = a.wood_albedo.clone();
	let debris_albedo = b.debris_albedo.clone();
	let debris_arm = b.debris_arm.clone();
	let galv_rust_albedo = b.galv_rust_albedo.clone();
	let galv_rust_arm = b.galv_rust_arm.clone();
	let rust_coarse_albedo = b.rust_coarse_albedo.clone();
	let rust_coarse_arm = b.rust_coarse_arm.clone();
	let paint_hall = PAINT_HALL;
	let paint_office = PAINT_OFFICE;
	// Materials for meshes without tangents (rods, rocks, spheres): no normal map.
	let _ = (&raw_albedo, &raw_mr);
	let rubble_m = mats.add(StandardMaterial {
		base_color_texture: Some(debris_albedo.clone()),
		metallic_roughness_texture: Some(debris_arm.clone()),
		perceptual_roughness: 1.0,
		metallic: 1.0,
		..default()
	});
	let _ = (&rust_albedo, &rust_mr);
	let rebar_m = mats.add(StandardMaterial {
		base_color_texture: Some(rust_coarse_albedo.clone()),
		metallic_roughness_texture: Some(rust_coarse_arm.clone()),
		perceptual_roughness: 1.0,
		metallic: 1.0,
		..default()
	});
	let plain = |c: Color, rough: f32, metal: f32| StandardMaterial {
		base_color: c,
		perceptual_roughness: rough,
		metallic: metal,
		..default()
	};
	let grid_m = mats.add(plain(Color::srgb(0.74, 0.73, 0.69), 0.55, 0.4));
	let galv_m = mats.add(plain(Color::srgb(0.55, 0.56, 0.56), 0.5, 0.75));
	let cable_m = mats.add(plain(Color::srgb(0.04, 0.04, 0.04), 0.6, 0.0));
	let pipe_m = mats.add(StandardMaterial {
		base_color_texture: Some(galv_rust_albedo.clone()),
		metallic_roughness_texture: Some(galv_rust_arm.clone()),
		perceptual_roughness: 1.0,
		metallic: 1.0,
		..default()
	});
	let _wood_m = mats.add(StandardMaterial {
		base_color_texture: Some(wood_albedo),
		perceptual_roughness: 0.9,
		..default()
	});
	let paper_ms = [
		mats.add(plain(Color::srgb(0.86, 0.85, 0.8), 0.9, 0.0)),
		mats.add(plain(Color::srgb(0.78, 0.72, 0.56), 0.9, 0.0)),
		mats.add(plain(Color::srgb(0.6, 0.52, 0.38), 0.9, 0.0))
	];
	let leaf_ms = [
		mats.add(plain(Color::srgb(0.45, 0.3, 0.12), 0.8, 0.0)),
		mats.add(plain(Color::srgb(0.35, 0.22, 0.1), 0.8, 0.0)),
		mats.add(plain(Color::srgb(0.5, 0.42, 0.18), 0.8, 0.0))
	];
	let flake_ms = [
		mats.add(plain(Color::srgb(paint_hall.x, paint_hall.y, paint_hall.z), 0.7, 0.0)),
		mats.add(plain(
			Color::srgb(paint_office.x, paint_office.y, paint_office.z),
			0.7,
			0.0
		))
	];
	let glass_m = mats.add(StandardMaterial {
		base_color: Color::srgba(0.5, 0.56, 0.52, 0.28),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.12,
		reflectance: 0.6,
		cull_mode: None,
		double_sided: true,
		..default()
	});
	let fabric_m = mats.add(plain(Color::srgb(0.52, 0.47, 0.4), 0.95, 0.0));
	let card_m = mats.add(plain(Color::srgb(0.45, 0.35, 0.22), 0.95, 0.0));
	let tin_m = mats.add(plain(Color::srgb(0.6, 0.58, 0.55), 0.35, 0.9));
	let bottle_m = mats.add(StandardMaterial {
		base_color: Color::srgba(0.15, 0.35, 0.15, 0.6),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.1,
		reflectance: 0.6,
		..default()
	});
	let diffuser_m = mats.add(plain(Color::srgb(0.82, 0.82, 0.78), 0.4, 0.0));
	Plain {
		rubble_m,
		rebar_m,
		grid_m,
		galv_m,
		cable_m,
		pipe_m,
		paper_ms,
		leaf_ms,
		flake_ms,
		glass_m,
		fabric_m,
		card_m,
		tin_m,
		bottle_m,
		diffuser_m
	}
}

/// Ceiling tiles, water and the decal materials.
pub(super) fn water_and_decals(
	images: &mut Assets<Image>,
	mut mats: &mut Assets<StandardMaterial>
) -> Watery {
	let tile_ms: Vec<Handle<StandardMaterial>> = [(101, 0.0), (102, 0.45), (103, 0.8), (104, 1.0)]
		.into_iter()
		.map(|(seed, stain)| {
			let p = tex::ceiling_tile(seed, stain);
			let (albedo, normal, mr) = (images.add(p.albedo), images.add(p.normal), images.add(p.mr));
			mats.add(StandardMaterial {
				base_color_texture: Some(albedo),
				normal_map_texture: Some(normal),
				metallic_roughness_texture: Some(mr),
				perceptual_roughness: 1.0,
				metallic: 1.0,
				..default()
			})
		})
		.collect();

	let water_normal = images.add(tex::water_normal(77));
	let water = |alpha: f32| StandardMaterial {
		base_color: Color::srgba(0.045, 0.05, 0.04, alpha),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.04,
		reflectance: 0.55,
		normal_map_texture: Some(water_normal.clone()),
		..default()
	};
	let flood_water_m = mats.add(water(0.9));
	let puddle_m = mats.add(water(0.8));
	let damp_m = mats.add(StandardMaterial {
		base_color: Color::srgba(0.08, 0.07, 0.05, 0.45),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.25,
		..default()
	});

	// Decal textures.
	let stain_ms: Vec<_> = (0..3)
		.map(|i| {
			let h = images.add(tex::water_stain(200 + i));
			decal_mat(&mut mats, h, 0.6)
		})
		.collect();
	let mould_ms: Vec<_> = (0..2)
		.map(|i| {
			let h = images.add(tex::mould(300 + i));
			decal_mat(&mut mats, h, 0.9)
		})
		.collect();
	let tide_img = images.add(tex::tide_band(400));
	Watery {
		tile_ms,
		flood_water_m,
		puddle_m,
		damp_m,
		stain_ms,
		mould_ms,
		tide_img
	}
}

/// A transparent decal material from an image.
pub(in crate::maps::abandoned) fn decal_mat(
	mats: &mut Assets<StandardMaterial>,
	image: Handle<Image>,
	rough: f32
) -> Handle<StandardMaterial> {
	mats.add(StandardMaterial {
		base_color_texture: Some(image),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: rough,
		..default()
	})
}
