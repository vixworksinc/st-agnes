//! Photo-scanned surface sets: loading them and picking one material per surface.

use bevy::{pbr::ParallaxMappingMethod, prelude::*};

use super::super::logic::{PAINT_HALL, PAINT_OFFICE};
use crate::{
	photo,
	textures::{self as tex},
	world::Mat
};

pub(super) struct Scans {
	pub(super) peel:        Option<photo::PhotoSet>,
	pub(super) plaster:     Option<photo::PhotoSet>,
	pub(super) cracked:     Option<photo::PhotoSet>,
	pub(super) damaged:     Option<photo::PhotoSet>,
	pub(super) concrete:    Option<photo::PhotoSet>,
	pub(super) dirt_s:      Option<photo::PhotoSet>,
	pub(super) metal:       Option<photo::PhotoSet>,
	pub(super) planks:      Option<photo::PhotoSet>,
	pub(super) vintage:     Option<photo::PhotoSet>,
	pub(super) grunge:      Option<photo::PhotoSet>,
	pub(super) moss:        Option<photo::PhotoSet>,
	pub(super) painted3:    Option<photo::PhotoSet>,
	pub(super) floor_dmg_s: Option<photo::PhotoSet>,
	pub(super) ceiling_s:   Option<photo::PhotoSet>
}

/// Scans kept for the second batch of picks.
pub(super) struct Spares {
	pub(super) more:       Vec<Option<photo::PhotoSet>>,
	pub(super) fresh:      Vec<Option<photo::PhotoSet>>,
	pub(super) new_floors: Vec<Option<photo::PhotoSet>>
}

pub(super) struct PickedA {
	pub(super) wall_white_h:  Handle<StandardMaterial>,
	pub(super) wall_grey_h:   Handle<StandardMaterial>,
	pub(super) wall_green_h:  Handle<StandardMaterial>,
	pub(super) dado_h:        Handle<StandardMaterial>,
	pub(super) wall_hall:     Handle<StandardMaterial>,
	pub(super) wall_office:   Handle<StandardMaterial>,
	pub(super) plaster_h:     Handle<StandardMaterial>,
	pub(super) wall_back:     Handle<StandardMaterial>,
	pub(super) floor_h:       Handle<StandardMaterial>,
	pub(super) floor_back_h:  Handle<StandardMaterial>,
	pub(super) raw_h:         Handle<StandardMaterial>,
	pub(super) raw_albedo:    Handle<Image>,
	pub(super) raw_mr:        Handle<Image>,
	pub(super) dirt_h:        Handle<StandardMaterial>,
	pub(super) rust_h:        Handle<StandardMaterial>,
	pub(super) rust_albedo:   Handle<Image>,
	pub(super) rust_mr:       Handle<Image>,
	pub(super) rust_orange_h: Handle<StandardMaterial>,
	pub(super) wood_h:        Handle<StandardMaterial>,
	pub(super) wood_albedo:   Handle<Image>,
	pub(super) grunge_h:      Handle<StandardMaterial>,
	pub(super) moss_h:        Handle<StandardMaterial>,
	pub(super) painted3_h:    Handle<StandardMaterial>,
	pub(super) floor_dmg_h:   Handle<StandardMaterial>,
	pub(super) ceiling_h:     Handle<StandardMaterial>
}

pub(super) struct PickedB {
	pub(super) worn_tiles_h:       Handle<StandardMaterial>,
	pub(super) dirty_tiles_h:      Handle<StandardMaterial>,
	pub(super) lino_h:             Handle<StandardMaterial>,
	pub(super) leaves_h:           Handle<StandardMaterial>,
	pub(super) forest_dirt_h:      Handle<StandardMaterial>,
	pub(super) bark_h:             Handle<StandardMaterial>,
	pub(super) bark_albedo:        Handle<Image>,
	pub(super) bark_arm:           Handle<Image>,
	pub(super) debris_albedo:      Handle<Image>,
	pub(super) debris_arm:         Handle<Image>,
	pub(super) galv_rust_albedo:   Handle<Image>,
	pub(super) galv_rust_arm:      Handle<Image>,
	pub(super) rust_coarse_h:      Handle<StandardMaterial>,
	pub(super) rust_coarse_albedo: Handle<Image>,
	pub(super) rust_coarse_arm:    Handle<Image>,
	pub(super) green_albedo:       Handle<Image>,
	pub(super) green_arm:          Handle<Image>,
	pub(super) duct_h:             Handle<StandardMaterial>,
	pub(super) grate_h:            Handle<StandardMaterial>,
	pub(super) corrugated_h:       Handle<StandardMaterial>,
	pub(super) planks_h:           Handle<StandardMaterial>,
	pub(super) door_wood_h:        Handle<StandardMaterial>,
	pub(super) desk_wood_h:        Handle<StandardMaterial>,
	pub(super) desk_albedo:        Handle<Image>,
	pub(super) desk_arm:           Handle<Image>,
	pub(super) red_metal_h:        Handle<StandardMaterial>,
	pub(super) more_floors:        Vec<Mat>,
	pub(super) worn_walls:         Vec<Mat>
}

/// Load the photo-scanned surface sets (Poly Haven, CC0); a missing set is `None`.
pub(super) fn load_scans() -> (Scans, Spares) {
	// Photo-scanned surfaces (Poly Haven, CC0). A missing set falls back to a generated one.
	let mut sets = photo::load_sets(&[
		"peeling_painted_wall",
		"blue_plaster_weathered",
		"cracked_concrete",
		"damaged_concrete_floor_03",
		"cement_spoiled",
		"dirt",
		"metal_plate_02",
		"old_planks_02",
		"concrete_vintage",
		"concrete_grunge",
		"concrete_moss",
		"concrete_wall_003",
		"concrete_floor_damaged_01",
		"ceiling_interior",
		"worn_tile_floor",
		"dirty_tiles",
		"old_linoleum_flooring_01",
		"forest_leaves_02",
		"forest_ground_04",
		"pine_bark",
		"gravel_ground_01",
		"concrete_debris",
		"rusty_metal_02",
		"rust_coarse_01",
		"green_metal_rust",
		"rusty_metal_sheet",
		"metal_grate_rusty",
		"worn_corrugated_iron",
		"weathered_planks",
		"wood_peeling_paint_weathered",
		"wood_table_worn",
		"rusty_painted_metal",
		// Real abandoned interior walls (third batch).
		"worn_plaster_wall",
		"worn_cracked_plaster",
		"damaged_plaster",
		"rough_plaster_broken",
		"wall_bricks_plaster",
		"red_brick_plaster_patch_02",
		"broken_brick_wall",
		"peeling_painted_wall",
		// Fourth batch: worn floors, then tiled and bare walls.
		"concrete_floor_worn_001",
		"dirty_concrete",
		"worn_concrete_floor",
		"linoleum_brown",
		"terrazzo_tiles",
		"square_tiled_wall",
		"long_white_tiles",
		"painted_worn_brick",
		"cracked_concrete_wall"
	])
	.into_iter();
	let mut next = || sets.next().flatten();
	let (peel, plaster, cracked, damaged, concrete, dirt_s, metal, planks) =
		(next(), next(), next(), next(), next(), next(), next(), next());
	let (vintage, grunge, moss) = (next(), next(), next());
	let (painted3, floor_dmg_s, ceiling_s) = (next(), next(), next());
	let more: Vec<Option<photo::PhotoSet>> = (0..18).map(|_| next()).collect();
	let mut fresh: Vec<Option<photo::PhotoSet>> = (0..8).map(|_| next()).collect();
	let new_floors: Vec<Option<photo::PhotoSet>> = (0..5).map(|_| next()).collect();
	fresh.extend((0..4).map(|_| next()));
	(
		Scans {
			peel,
			plaster,
			cracked,
			damaged,
			concrete,
			dirt_s,
			metal,
			planks,
			vintage,
			grunge,
			moss,
			painted3,
			floor_dmg_s,
			ceiling_s
		},
		Spares {
			more,
			fresh,
			new_floors
		}
	)
}

/// One surface: the photo scan if there is one, else the generated fallback.
pub(super) fn pick_surface(
	images: &mut Assets<Image>,
	set: Option<photo::PhotoSet>,
	fallback: &dyn Fn() -> tex::Pbr,
	parallax: f32,
	mats: &mut Assets<StandardMaterial>
) -> (Handle<StandardMaterial>, Handle<Image>, Handle<Image>) {
	match set {
		Some(set) => {
			// Sets made from the player's own photos carry a height map: real
			// depth in the pits and cracks (parallax occlusion); sets without one get a
			// height map derived from colour and AO in `photo::load_set`.
			let depth = set.depth.map(|d| images.add(d));
			let albedo = images.add(set.albedo);
			let arm = images.add(set.arm);
			let normal = images.add(set.normal);
			(
				mats.add(StandardMaterial {
					base_color_texture: Some(albedo.clone()),
					normal_map_texture: Some(normal),
					metallic_roughness_texture: Some(arm.clone()),
					occlusion_texture: Some(arm.clone()),
					perceptual_roughness: 1.0,
					metallic: 1.0,
					// Tuned per quality by `parallax::ParallaxPlugin`.
					parallax_depth_scale: crate::parallax::scan_depth_scale(parallax),
					max_parallax_layer_count: 24.0,
					parallax_mapping_method: ParallaxMappingMethod::Relief { max_steps: 4 },
					depth_map: depth,
					..default()
				}),
				albedo,
				arm
			)
		}
		None => {
			let p = fallback();
			let albedo = images.add(p.albedo);
			let normal = images.add(p.normal);
			let mr = images.add(p.mr);
			let depth = images.add(p.depth);
			(
				mats.add(StandardMaterial {
					base_color_texture: Some(albedo.clone()),
					normal_map_texture: Some(normal),
					metallic_roughness_texture: Some(mr.clone()),
					perceptual_roughness: 1.0,
					metallic: 1.0,
					depth_map: Some(depth),
					parallax_depth_scale: crate::parallax::fallback_depth_scale(parallax),
					max_parallax_layer_count: 24.0,
					parallax_mapping_method: ParallaxMappingMethod::Relief { max_steps: 4 },
					..default()
				}),
				albedo,
				mr
			)
		}
	}
}

/// The main wall, floor and metal scans, and the paint colours repainted from the peeling wall.
pub(super) fn pick_surfaces(
	images: &mut Assets<Image>,
	mut mats: &mut Assets<StandardMaterial>,
	scans: Scans
) -> PickedA {
	let Scans {
		peel,
		plaster,
		cracked,
		damaged,
		concrete,
		dirt_s,
		metal,
		planks,
		vintage,
		grunge,
		moss,
		painted3,
		floor_dmg_s,
		ceiling_s
	} = scans;
	let paint_hall = PAINT_HALL;
	let paint_office = PAINT_OFFICE;
	let peel_mint = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.62, 0.74, 0.70)));
	let peel_beige = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.74, 0.68, 0.55)));

	let mut pick =
		|set: Option<photo::PhotoSet>,
		 fallback: &dyn Fn() -> tex::Pbr,
		 parallax: f32,
		 mats: &mut Assets<StandardMaterial>| pick_surface(images, set, fallback, parallax, mats);

	// More paint colours for the extra rooms, all from the same scanned peeling wall.
	let peel_white = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.8, 0.78, 0.72)));
	let peel_grey = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.55, 0.6, 0.6)));
	let peel_green = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.5, 0.62, 0.46)));
	let peel_dado = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.24, 0.4, 0.38)));
	let (wall_white_h, _, _) = pick(
		peel_white,
		&|| tex::painted_wall(41, Vec3::new(0.8, 0.78, 0.72)),
		0.006,
		&mut mats
	);
	let (wall_grey_h, _, _) = pick(
		peel_grey,
		&|| tex::painted_wall(43, Vec3::new(0.55, 0.6, 0.6)),
		0.006,
		&mut mats
	);
	let (wall_green_h, _, _) = pick(
		peel_green,
		&|| tex::painted_wall(47, Vec3::new(0.5, 0.62, 0.46)),
		0.006,
		&mut mats
	);
	let (dado_h, _, _) = pick(
		peel_dado,
		&|| tex::painted_wall(53, Vec3::new(0.24, 0.4, 0.38)),
		0.006,
		&mut mats
	);
	let (wall_hall, _, _) = pick(peel_mint, &|| tex::painted_wall(11, paint_hall), 0.006, &mut mats);
	let (wall_office, _, _) = pick(peel_beige, &|| tex::painted_wall(23, paint_office), 0.006, &mut mats);
	let (plaster_h, _, _) = pick(
		plaster.clone(),
		&|| tex::painted_wall(37, Vec3::new(0.6, 0.66, 0.7)),
		0.006,
		&mut mats
	);
	let (wall_back, _, _) = pick(
		vintage.or(plaster),
		&|| tex::painted_wall(37, Vec3::new(0.6, 0.66, 0.7)),
		0.006,
		&mut mats
	);
	let (floor_h, _, _) = pick(cracked, &|| tex::floor(5), 0.004, &mut mats);
	let (floor_back_h, _, _) = pick(damaged, &|| tex::floor(6), 0.004, &mut mats);
	let (raw_h, raw_albedo, raw_mr) = pick(concrete, &|| tex::raw_concrete(71), 0.006, &mut mats);
	let (dirt_h, _, _) = pick(dirt_s, &|| tex::dirt(3), 0.01, &mut mats);
	let (rust_h, rust_albedo, rust_mr) = pick(metal, &|| tex::rust(9, Vec3::new(0.35, 0.42, 0.36)), 0.0, &mut mats);
	let (rust_orange_h, _, _) = pick(None, &|| tex::rust(19, Vec3::new(0.7, 0.36, 0.12)), 0.0, &mut mats);
	let (wood_h, wood_albedo, _) = pick(planks, &|| tex::wood(4), 0.0, &mut mats);
	let (grunge_h, _, _) = pick(grunge, &|| tex::raw_concrete(73), 0.006, &mut mats);
	let (moss_h, _, _) = pick(moss, &|| tex::raw_concrete(79), 0.006, &mut mats);
	let (painted3_h, _, _) = pick(
		painted3,
		&|| tex::painted_wall(59, Vec3::new(0.75, 0.74, 0.68)),
		0.006,
		&mut mats
	);
	let (floor_dmg_h, _, _) = pick(floor_dmg_s, &|| tex::floor(8), 0.004, &mut mats);
	let (ceiling_h, _, _) = pick(
		ceiling_s,
		&|| tex::painted_wall(61, Vec3::new(0.7, 0.7, 0.66)),
		0.006,
		&mut mats
	);
	PickedA {
		wall_white_h,
		wall_grey_h,
		wall_green_h,
		dado_h,
		wall_hall,
		wall_office,
		plaster_h,
		wall_back,
		floor_h,
		floor_back_h,
		raw_h,
		raw_albedo,
		raw_mr,
		dirt_h,
		rust_h,
		rust_albedo,
		rust_mr,
		rust_orange_h,
		wood_h,
		wood_albedo,
		grunge_h,
		moss_h,
		painted3_h,
		floor_dmg_h,
		ceiling_h
	}
}

/// The second and later batches of scans: floors, props, doors and the abandoned-wall set.
pub(super) fn pick_scanned(
	images: &mut Assets<Image>,
	mut mats: &mut Assets<StandardMaterial>,
	spares: Spares
) -> PickedB {
	let Spares {
		mut more,
		fresh,
		new_floors
	} = spares;
	let mut pick =
		|set: Option<photo::PhotoSet>,
		 fallback: &dyn Fn() -> tex::Pbr,
		 parallax: f32,
		 mats: &mut Assets<StandardMaterial>| pick_surface(images, set, fallback, parallax, mats);

	let mut take = |i: usize| more[i].take();
	// The second batch of scans (Poly Haven, CC0).
	let (worn_tiles_h, _, _) = pick(take(0), &|| tex::floor(9), 0.004, &mut mats);
	let (dirty_tiles_h, _, _) = pick(take(1), &|| tex::floor(10), 0.004, &mut mats);
	let (lino_h, _, _) = pick(take(2), &|| tex::floor(11), 0.002, &mut mats);
	let (leaves_h, _, _) = pick(take(3), &|| tex::dirt(12), 0.008, &mut mats);
	let (forest_dirt_h, _, _) = pick(take(4), &|| tex::dirt(13), 0.008, &mut mats);
	let (bark_h, bark_albedo, bark_arm) = pick(take(5), &|| tex::wood(14), 0.0, &mut mats);
	let (_gravel_h, _, _) = pick(take(6), &|| tex::dirt(15), 0.006, &mut mats);
	let (_debris_h, debris_albedo, debris_arm) = pick(take(7), &|| tex::raw_concrete(16), 0.0, &mut mats);
	let (_galv_rust_h, galv_rust_albedo, galv_rust_arm) =
		pick(take(8), &|| tex::rust(17, Vec3::new(0.6, 0.6, 0.6)), 0.0, &mut mats);
	let (rust_coarse_h, rust_coarse_albedo, rust_coarse_arm) =
		pick(take(9), &|| tex::rust(18, Vec3::new(0.5, 0.3, 0.15)), 0.0, &mut mats);
	let (_green_h, green_albedo, green_arm) =
		pick(take(10), &|| tex::rust(20, Vec3::new(0.3, 0.42, 0.3)), 0.0, &mut mats);
	let (duct_h, _, _) = pick(take(11), &|| tex::rust(21, Vec3::new(0.55, 0.55, 0.55)), 0.0, &mut mats);
	let (grate_h, _, _) = pick(take(12), &|| tex::rust(22, Vec3::new(0.5, 0.3, 0.15)), 0.002, &mut mats);
	let (corrugated_h, _, _) = pick(take(13), &|| tex::rust(23, Vec3::new(0.5, 0.5, 0.5)), 0.004, &mut mats);
	let (planks_h, _, _) = pick(take(14), &|| tex::wood(24), 0.004, &mut mats);
	let (door_wood_h, _, _) = pick(take(15), &|| tex::wood(25), 0.002, &mut mats);
	let (desk_wood_h, desk_albedo, desk_arm) = pick(take(16), &|| tex::wood(26), 0.0, &mut mats);
	let (red_metal_h, _, _) = pick(take(17), &|| tex::rust(27, Vec3::new(0.6, 0.25, 0.2)), 0.0, &mut mats);
	let more_floors: Vec<Mat> = new_floors
		.into_iter()
		.enumerate()
		.filter(|(_, s)| s.is_some())
		.map(|(i, s)| Mat {
			handle: pick(s, &|| tex::floor(20 + i as u32), 0.004, &mut mats).0,
			tile:   2.2
		})
		.collect();
	// The abandoned-wall scans: each room gets one of these.
	// (Not the bare-brick scans, 4-6: a hospital's rooms are plastered and painted;
	// brick only shows where the plaster has come away, see antitile.wgsl.)
	let worn_walls: Vec<Mat> = fresh
		.into_iter()
		.enumerate()
		.filter(|(i, s)| s.is_some() && !(4..=6).contains(i))
		.map(|(i, s)| Mat {
			handle: pick(
				s,
				&|| tex::painted_wall(90 + i as u32, Vec3::new(0.7, 0.68, 0.62)),
				0.008,
				&mut mats
			)
			.0,
			tile:   2.6
		})
		.collect();
	PickedB {
		worn_tiles_h,
		dirty_tiles_h,
		lino_h,
		leaves_h,
		forest_dirt_h,
		bark_h,
		bark_albedo,
		bark_arm,
		debris_albedo,
		debris_arm,
		galv_rust_albedo,
		galv_rust_arm,
		rust_coarse_h,
		rust_coarse_albedo,
		rust_coarse_arm,
		green_albedo,
		green_arm,
		duct_h,
		grate_h,
		corrugated_h,
		planks_h,
		door_wood_h,
		desk_wood_h,
		desk_albedo,
		desk_arm,
		red_metal_h,
		more_floors,
		worn_walls
	}
}
