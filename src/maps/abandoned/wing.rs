//! The rest of the building: three more floors and the west wing.

use bevy::prelude::*;

use super::materials::{decal_mat, Scene};
use crate::{
	textures::{self as tex, Rng},
	world::{Builder, Mat}
};

/// The rest of the building: three more floors and the west wing.
pub(super) fn build_wing(
	mut b: &mut Builder,
	mut mats: &mut Assets<StandardMaterial>,
	mut images: &mut Assets<Image>,
	mut rng: &mut Rng,
	assets: &AssetServer,
	scene: &Scene,
	pane_m: &Handle<StandardMaterial>
) -> crate::maps::extension::Ext {
	let Scene {
		duct_h,
		grate_h,
		red_metal_h,
		more_floors,
		worn_walls,
		worn_tiles,
		dirty_tiles,
		lino,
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
		rust,
		wood,
		wall_white,
		wall_grey,
		wall_green,
		rubble_m,
		rebar_m,
		galv_m,
		paper_ms,
		glass_m,
		fabric_m,
		stain_ms,
		mould_ms,
		rocks,
		paper_mesh,
		..
	} = scene;
	// ========================================================================
	// The rest of the building: three more floors and the west wing
	// ========================================================================
	let tag_ms: Vec<Handle<StandardMaterial>> = [
		"KILROY", "NOBODY", "LOOK UP", "RUN", "ZERO", "ST AGNES", "HELP", "4EVER"
	]
	.iter()
	.enumerate()
	.map(|(i, w)| {
		let colors = [
			Vec3::new(0.03, 0.03, 0.03),
			Vec3::new(0.7, 0.08, 0.06),
			Vec3::new(0.1, 0.3, 0.8),
			Vec3::new(0.9, 0.9, 0.88)
		];
		let img = images.add(tex::graffiti(w, colors[i % 4], None, i % 3 == 0, 0.8, 1500 + i as u32));
		decal_mat(&mut mats, img, 0.55)
	})
	.collect();
	let kit = crate::maps::extension::Kit {
		walls:      if worn_walls.is_empty() {
			vec![
				wall_hall.clone(),
				wall_office.clone(),
				wall_back.clone(),
				wall_white.clone(),
				wall_grey.clone(),
				wall_green.clone(),
				raw.clone(),
				grunge.clone(),
				moss.clone(),
				wall_back.clone(),
				painted3.clone(),
			]
		} else {
			worn_walls
				.iter()
				.cloned()
				.chain([wall_office.clone(), wall_back.clone(), grunge.clone()])
				.collect()
		},
		raw:        raw.clone(),
		facade:     facade.clone(),
		floor:      floor.clone(),
		wood:       wood.clone(),
		rust:       rust.clone(),
		rebar:      rebar_m.clone(),
		rubble:     rubble_m.clone(),
		glass:      glass_m.clone(),
		pane:       pane_m.clone(),
		paper:      paper_ms.to_vec(),
		stains:     stain_ms.clone(),
		moulds:     mould_ms.clone(),
		tags:       tag_ms,
		rocks:      rocks.clone(),
		paper_mesh: paper_mesh.clone(),
		metal:      galv_m.clone(),
		fabric:     fabric_m.clone(),
		floor2:     floor_dmg.clone(),
		ceiling:    ceiling.clone(),
		floors:     [floor_dmg.clone(), worn_tiles.clone(), dirty_tiles.clone(), lino.clone()]
			.into_iter()
			.chain(more_floors.iter().cloned())
			.collect(),
		duct:       Mat {
			handle: duct_h.clone(),
			tile:   1.4
		},
		grate:      Mat {
			handle: grate_h.clone(),
			tile:   1.2
		},
		lift:       Mat {
			handle: red_metal_h.clone(),
			tile:   1.8
		},
		props:      crate::maps::extension::Props::load(&assets)
	};
	let ext = crate::maps::extension::build(&mut b, &kit, &mut rng);
	crate::maps::signs::spawn(b.commands, b.meshes, &mut mats, &mut images, &ext.signs);
	ext
}
