//! Textures and materials for the abandoned map: the photo scans picked and
//! wrapped at real-world scale, the plain colours, the water and the decals.

mod plain;
mod scans;
mod wrap;

use bevy::prelude::*;
pub(in crate::maps::abandoned) use plain::decal_mat;
use plain::{plain_materials, water_and_decals};
use scans::{load_scans, pick_scanned, pick_surfaces};
use wrap::{register_wall_swap, wrap_surfaces};

use super::geometry::rock_mesh;
use crate::world::{Builder, Mat};

/// Everything the build steps share: materials and the meshes there are many of.
#[derive(Clone)]
pub(super) struct Scene {
	pub(super) duct_h:        Handle<StandardMaterial>,
	pub(super) grate_h:       Handle<StandardMaterial>,
	pub(super) red_metal_h:   Handle<StandardMaterial>,
	pub(super) more_floors:   Vec<Mat>,
	pub(super) worn_walls:    Vec<Mat>,
	pub(super) worn_tiles:    Mat,
	pub(super) dirty_tiles:   Mat,
	pub(super) lino:          Mat,
	pub(super) outside:       crate::outside::Surfaces,
	pub(super) desk_wood:     Mat,
	pub(super) painted3:      Mat,
	pub(super) floor_dmg:     Mat,
	pub(super) ceiling:       Mat,
	pub(super) wall_hall:     Mat,
	pub(super) wall_office:   Mat,
	pub(super) wall_back:     Mat,
	pub(super) raw:           Mat,
	pub(super) grunge:        Mat,
	pub(super) moss:          Mat,
	pub(super) facade:        Mat,
	pub(super) floor:         Mat,
	pub(super) floor_back:    Mat,
	pub(super) dirt:          Mat,
	pub(super) rust:          Mat,
	pub(super) rust_orange:   Mat,
	pub(super) wood:          Mat,
	pub(super) wall_white:    Mat,
	pub(super) wall_grey:     Mat,
	pub(super) wall_green:    Mat,
	pub(super) dado:          Mat,
	pub(super) rubble_m:      Handle<StandardMaterial>,
	pub(super) rebar_m:       Handle<StandardMaterial>,
	pub(super) grid_m:        Handle<StandardMaterial>,
	pub(super) galv_m:        Handle<StandardMaterial>,
	pub(super) cable_m:       Handle<StandardMaterial>,
	pub(super) pipe_m:        Handle<StandardMaterial>,
	pub(super) paper_ms:      [Handle<StandardMaterial>; 3],
	pub(super) leaf_ms:       [Handle<StandardMaterial>; 3],
	pub(super) flake_ms:      [Handle<StandardMaterial>; 2],
	pub(super) glass_m:       Handle<StandardMaterial>,
	pub(super) fabric_m:      Handle<StandardMaterial>,
	pub(super) card_m:        Handle<StandardMaterial>,
	pub(super) tin_m:         Handle<StandardMaterial>,
	pub(super) bottle_m:      Handle<StandardMaterial>,
	pub(super) diffuser_m:    Handle<StandardMaterial>,
	pub(super) tile_ms:       Vec<Handle<StandardMaterial>>,
	pub(super) flood_water_m: Handle<StandardMaterial>,
	pub(super) puddle_m:      Handle<StandardMaterial>,
	pub(super) damp_m:        Handle<StandardMaterial>,
	pub(super) stain_ms:      Vec<Handle<StandardMaterial>>,
	pub(super) mould_ms:      Vec<Handle<StandardMaterial>>,
	pub(super) tide_img:      Handle<Image>,
	pub(super) unit_cube:     Handle<Mesh>,
	pub(super) tile_mesh:     Handle<Mesh>,
	pub(super) rocks:         Vec<Handle<Mesh>>,
	pub(super) paper_mesh:    Handle<Mesh>,
	pub(super) leaf_mesh:     Handle<Mesh>
}

/// The set made first, kept for good: it's some two hundred 2k pictures, the same on every level,
/// and decoding them again on each reload (with the last level's still in memory) took longer
/// every time and could fill a machine's memory.
static KEPT: std::sync::Mutex<Option<Scene>> = std::sync::Mutex::new(None);

/// Every texture and material the maps share.
pub(super) fn load(
	commands: &mut Commands,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer
) -> Scene {
	let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
	if let Some(s) = kept.as_ref().filter(|s| mats.contains(&s.raw.handle)) {
		// (The walls' upgrade is a resource, and goes with the old level.)
		if let Some(w) = crate::antitile::remembered() {
			commands.insert_resource(w);
		}
		return s.clone();
	}
	let s = make(commands, mats, images, assets);
	*kept = Some(s.clone());
	s
}

/// Generate and load every texture and material, in the order the map needs them.
fn make(
	commands: &mut Commands,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer
) -> Scene {
	let (scans, spares) = load_scans();
	let a = pick_surfaces(images, mats, scans);
	let b = pick_scanned(images, mats, spares);
	let w = wrap_surfaces(commands, mats, &a, &b);
	register_wall_swap(commands, assets, &w, &b);
	let p = plain_materials(mats, &a, &b);
	let d = water_and_decals(images, mats);
	Scene {
		duct_h:        b.duct_h,
		grate_h:       b.grate_h,
		red_metal_h:   b.red_metal_h,
		more_floors:   b.more_floors,
		worn_walls:    b.worn_walls,
		worn_tiles:    w.worn_tiles,
		dirty_tiles:   w.dirty_tiles,
		lino:          w.lino,
		outside:       w.outside,
		desk_wood:     w.desk_wood,
		painted3:      w.painted3,
		floor_dmg:     w.floor_dmg,
		ceiling:       w.ceiling,
		wall_hall:     w.wall_hall,
		wall_office:   w.wall_office,
		wall_back:     w.wall_back,
		raw:           w.raw,
		grunge:        w.grunge,
		moss:          w.moss,
		facade:        w.facade,
		floor:         w.floor,
		floor_back:    w.floor_back,
		dirt:          w.dirt,
		rust:          w.rust,
		rust_orange:   w.rust_orange,
		wood:          w.wood,
		wall_white:    w.wall_white,
		wall_grey:     w.wall_grey,
		wall_green:    w.wall_green,
		dado:          w.dado,
		rubble_m:      p.rubble_m,
		rebar_m:       p.rebar_m,
		grid_m:        p.grid_m,
		galv_m:        p.galv_m,
		cable_m:       p.cable_m,
		pipe_m:        p.pipe_m,
		paper_ms:      p.paper_ms,
		leaf_ms:       p.leaf_ms,
		flake_ms:      p.flake_ms,
		glass_m:       p.glass_m,
		fabric_m:      p.fabric_m,
		card_m:        p.card_m,
		tin_m:         p.tin_m,
		bottle_m:      p.bottle_m,
		diffuser_m:    p.diffuser_m,
		tile_ms:       d.tile_ms,
		flood_water_m: d.flood_water_m,
		puddle_m:      d.puddle_m,
		damp_m:        d.damp_m,
		stain_ms:      d.stain_ms,
		mould_ms:      d.mould_ms,
		tide_img:      d.tide_img,
		unit_cube:     Default::default(),
		tile_mesh:     Default::default(),
		rocks:         Default::default(),
		paper_mesh:    Default::default(),
		leaf_mesh:     Default::default()
	}
}

impl Scene {
	/// Shared meshes for things there are many of.
	pub(super) fn add_shared_meshes(
		&mut self,
		b: &mut Builder
	) {
		self.unit_cube = b.meshes.add(crate::world::box_mesh(Vec3::ONE, Vec3::ZERO, 1.0));
		self.tile_mesh = b.meshes.add(Cuboid::new(0.59, 0.016, 1.19));
		self.rocks = (0..8).map(|i| b.meshes.add(rock_mesh(i))).collect();
		self.paper_mesh = b.meshes.add(Cuboid::new(0.21, 0.0015, 0.297));
		self.leaf_mesh = b.meshes.add(Cuboid::new(0.06, 0.0015, 0.04));
	}
}
