//! The picked scans wrapped at real-world scale, and the shader-side wall swap.

use bevy::prelude::*;

use super::scans::{PickedA, PickedB};
use crate::{photo, world::Mat};

pub(super) struct Wrapped {
	pub(super) worn_tiles:  Mat,
	pub(super) dirty_tiles: Mat,
	pub(super) lino:        Mat,
	pub(super) outside:     crate::outside::Surfaces,
	pub(super) desk_wood:   Mat,
	pub(super) painted3:    Mat,
	pub(super) floor_dmg:   Mat,
	pub(super) ceiling:     Mat,
	pub(super) wall_hall:   Mat,
	pub(super) wall_office: Mat,
	pub(super) wall_back:   Mat,
	pub(super) raw:         Mat,
	pub(super) grunge:      Mat,
	pub(super) moss:        Mat,
	pub(super) facade:      Mat,
	pub(super) floor:       Mat,
	pub(super) floor_back:  Mat,
	pub(super) dirt:        Mat,
	pub(super) rust:        Mat,
	pub(super) rust_orange: Mat,
	pub(super) wood:        Mat,
	pub(super) wall_white:  Mat,
	pub(super) wall_grey:   Mat,
	pub(super) wall_green:  Mat,
	pub(super) dado:        Mat
}

/// Wrap the picked scans at real-world scale (each covers about 2 m).
pub(super) fn wrap_surfaces(
	commands: &mut Commands,
	mut mats: &mut Assets<StandardMaterial>,
	a: &PickedA,
	b: &PickedB
) -> Wrapped {
	let wall_white_h = a.wall_white_h.clone();
	let wall_grey_h = a.wall_grey_h.clone();
	let wall_green_h = a.wall_green_h.clone();
	let dado_h = a.dado_h.clone();
	let wall_hall = a.wall_hall.clone();
	let wall_office = a.wall_office.clone();
	let plaster_h = a.plaster_h.clone();
	let wall_back = a.wall_back.clone();
	let floor_h = a.floor_h.clone();
	let floor_back_h = a.floor_back_h.clone();
	let raw_h = a.raw_h.clone();
	let dirt_h = a.dirt_h.clone();
	let rust_h = a.rust_h.clone();
	let rust_orange_h = a.rust_orange_h.clone();
	let wood_h = a.wood_h.clone();
	let grunge_h = a.grunge_h.clone();
	let moss_h = a.moss_h.clone();
	let painted3_h = a.painted3_h.clone();
	let floor_dmg_h = a.floor_dmg_h.clone();
	let ceiling_h = a.ceiling_h.clone();
	let worn_tiles_h = b.worn_tiles_h.clone();
	let dirty_tiles_h = b.dirty_tiles_h.clone();
	let lino_h = b.lino_h.clone();
	let leaves_h = b.leaves_h.clone();
	let forest_dirt_h = b.forest_dirt_h.clone();
	let bark_h = b.bark_h.clone();
	let bark_albedo = b.bark_albedo.clone();
	let bark_arm = b.bark_arm.clone();
	let rust_coarse_h = b.rust_coarse_h.clone();
	let green_albedo = b.green_albedo.clone();
	let green_arm = b.green_arm.clone();
	let corrugated_h = b.corrugated_h.clone();
	let planks_h = b.planks_h.clone();
	let door_wood_h = b.door_wood_h.clone();
	let desk_wood_h = b.desk_wood_h.clone();
	let desk_albedo = b.desk_albedo.clone();
	let desk_arm = b.desk_arm.clone();
	let worn_tiles = Mat {
		handle: worn_tiles_h,
		tile:   2.0
	};
	let dirty_tiles = Mat {
		handle: dirty_tiles_h,
		tile:   1.6
	};
	let lino = Mat {
		handle: lino_h,
		tile:   2.0
	};
	let outside = crate::outside::Surfaces {
		ground:    Mat {
			handle: leaves_h,
			tile:   3.0
		},
		dirt:      Mat {
			handle: forest_dirt_h,
			tile:   3.0
		},
		bark:      bark_h,
		bark_flat: mats.add(StandardMaterial {
			base_color_texture: Some(bark_albedo),
			metallic_roughness_texture: Some(bark_arm),
			perceptual_roughness: 1.0,
			metallic: 1.0,
			..default()
		}),
		planks:    Mat {
			handle: planks_h,
			tile:   1.6
		},
		roof:      Mat {
			handle: corrugated_h,
			tile:   1.8
		},
		door:      Mat {
			handle: door_wood_h,
			tile:   1.2
		}
	};
	let desk_wood = Mat {
		handle: desk_wood_h,
		tile:   1.4
	};
	let flat = |mats: &mut Assets<StandardMaterial>, a: Handle<Image>, m: Handle<Image>| {
		mats.add(StandardMaterial {
			base_color_texture: Some(a),
			metallic_roughness_texture: Some(m),
			perceptual_roughness: 1.0,
			metallic: 1.0,
			..default()
		})
	};
	commands.insert_resource(photo::Surfaces {
		green_metal: flat(&mut mats, green_albedo, green_arm),
		desk_wood:   flat(&mut mats, desk_albedo, desk_arm)
	});
	let painted3 = Mat {
		handle: painted3_h,
		tile:   2.4
	};
	let floor_dmg = Mat {
		handle: floor_dmg_h,
		tile:   2.6
	};
	let ceiling = Mat {
		handle: ceiling_h,
		tile:   2.4
	};

	// Real-world scale: the scans each cover about 2 m.
	let wall_hall = Mat {
		handle: wall_hall,
		tile:   2.2
	};
	let wall_office = Mat {
		handle: wall_office,
		tile:   2.2
	};
	let wall_back = Mat {
		handle: wall_back,
		tile:   2.4
	};
	let raw = Mat {
		handle: raw_h,
		tile:   2.4
	};
	let grunge = Mat {
		handle: grunge_h,
		tile:   3.6
	};
	let moss = Mat {
		handle: moss_h,
		tile:   3.0
	};
	// Outer walls: the plaster scan, weathered by the facade shader (see facade.rs).
	let facade_h = mats
		.get(&plaster_h)
		.cloned()
		.map(|m| mats.add(m))
		.unwrap_or_else(|| raw.handle.clone());
	let facade = Mat {
		handle: facade_h.clone(),
		tile:   3.2
	};
	commands.insert_resource(crate::facade::FacadeSwap {
		from: facade_h,
		to:   None
	});
	let floor = Mat {
		handle: floor_h,
		tile:   2.6
	};
	let floor_back = Mat {
		handle: floor_back_h,
		tile:   2.4
	};
	let dirt = Mat {
		handle: dirt_h,
		tile:   3.0
	};
	let rust = Mat {
		handle: rust_h,
		tile:   1.6
	};
	let _ = rust_orange_h;
	let rust_orange = Mat {
		handle: rust_coarse_h,
		tile:   1.4
	};
	let wood = Mat {
		handle: wood_h,
		tile:   1.6
	};
	let wall_white = Mat {
		handle: wall_white_h,
		tile:   2.3
	};
	let wall_grey = Mat {
		handle: wall_grey_h,
		tile:   2.1
	};
	let wall_green = Mat {
		handle: wall_green_h,
		tile:   2.5
	};
	let dado = Mat {
		handle: dado_h,
		tile:   2.2
	};
	Wrapped {
		worn_tiles,
		dirty_tiles,
		lino,
		outside,
		desk_wood,
		painted3,
		floor_dmg,
		ceiling,
		wall_hall,
		wall_office,
		wall_back,
		raw,
		grunge,
		moss,
		facade,
		floor,
		floor_back,
		dirt,
		rust,
		rust_orange,
		wood,
		wall_white,
		wall_grey,
		wall_green,
		dado
	}
}

/// Inside walls and floors: shader-side anti-repeat and grime (antitile.rs).
pub(super) fn register_wall_swap(
	commands: &mut Commands,
	assets: &AssetServer,
	w: &Wrapped,
	b: &PickedB
) {
	let worn_tiles = w.worn_tiles.clone();
	let dirty_tiles = w.dirty_tiles.clone();
	let lino = w.lino.clone();
	let painted3 = w.painted3.clone();
	let floor_dmg = w.floor_dmg.clone();
	let ceiling = w.ceiling.clone();
	let wall_hall = w.wall_hall.clone();
	let wall_office = w.wall_office.clone();
	let wall_back = w.wall_back.clone();
	let raw = w.raw.clone();
	let grunge = w.grunge.clone();
	let moss = w.moss.clone();
	let floor = w.floor.clone();
	let floor_back = w.floor_back.clone();
	let wall_white = w.wall_white.clone();
	let wall_grey = w.wall_grey.clone();
	let wall_green = w.wall_green.clone();
	let dado = w.dado.clone();
	let more_floors = b.more_floors.clone();
	let worn_walls = b.worn_walls.clone();
	// Inside walls and floors: shader-side anti-repeat and grime (antitile.rs).
	let walls_grime = 0.32;
	let mut swap = vec![];
	for m in [
		&wall_hall,
		&wall_office,
		&wall_back,
		&wall_white,
		&wall_grey,
		&wall_green,
		&dado,
		&raw,
		&grunge,
		&moss,
		&painted3
	]
	.into_iter()
	.chain(worn_walls.iter())
	{
		swap.push((m.handle.clone(), walls_grime));
	}
	for m in [
		&floor,
		&floor_back,
		&floor_dmg,
		&ceiling,
		&worn_tiles,
		&dirty_tiles,
		&lino
	]
	.into_iter()
	.chain(more_floors.iter())
	{
		swap.push((m.handle.clone(), 0.0));
	}
	let mut wall_swap = crate::antitile::WallSwap::new(swap);
	{
		use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
		let repeat = |srgb: bool| {
			move |s: &mut ImageLoaderSettings| {
				s.is_srgb = srgb;
				s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
					address_mode_u: ImageAddressMode::Repeat,
					address_mode_v: ImageAddressMode::Repeat,
					..ImageSamplerDescriptor::linear()
				});
			}
		};
		wall_swap.brick = (
			assets.load_builder().with_settings(repeat(true)).load("textures/brick_wall_13/brick_wall_13_diff_2k.jpg"),
			assets.load_builder().with_settings(repeat(false)).load("textures/brick_wall_13/brick_wall_13_nor_gl_2k.jpg")
		);
	}
	crate::antitile::remember(&wall_swap);
	commands.insert_resource(wall_swap);
}
