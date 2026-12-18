//! The building as data: walls, slab, partitions, roof, props, water, ceiling fixtures, all in
//! `assets/maps/abandoned.ron` and the files it includes. This gives those files the game's materials.

use std::collections::HashMap;

use bevy::prelude::*;

use super::materials::Scene;
use crate::{
	maps::data::{self, Built, Host},
	world::{Builder, Mat}
};

/// Names the data files give to the scene's materials. A scanned surface keeps its own tile
/// (meters per texture repeat); plain colours repeat every meter.
pub(super) fn library(scene: &Scene) -> HashMap<String, Mat> {
	let plain = |h: &Handle<StandardMaterial>| Mat {
		handle: h.clone(),
		tile:   1.0
	};
	let list = [
		("floor", scene.floor.clone()),
		("floor_back", scene.floor_back.clone()),
		("raw", scene.raw.clone()),
		("facade", scene.facade.clone()),
		("wall_hall", scene.wall_hall.clone()),
		("wall_office", scene.wall_office.clone()),
		("wall_back", scene.wall_back.clone()),
		("wall_white", scene.wall_white.clone()),
		("wall_grey", scene.wall_grey.clone()),
		("dado", scene.dado.clone()),
		("rust", scene.rust.clone()),
		("rust_orange", scene.rust_orange.clone()),
		("wood", scene.wood.clone()),
		("desk_wood", scene.desk_wood.clone()),
		("galv", plain(&scene.galv_m)),
		("grid", plain(&scene.grid_m)),
		("diffuser", plain(&scene.diffuser_m)),
		("glass", plain(&scene.glass_m)),
		("fabric", plain(&scene.fabric_m)),
		("bottle", plain(&scene.bottle_m)),
		("card", plain(&scene.card_m)),
		("pipe", plain(&scene.pipe_m)),
		("rebar", plain(&scene.rebar_m)),
		("flood_water", plain(&scene.flood_water_m)),
		("puddle", plain(&scene.puddle_m)),
		("damp", plain(&scene.damp_m))
	];
	list.into_iter().map(|(n, m)| (n.to_string(), m)).collect()
}

/// The names in `library`, for the editor's save check (a test keeps them the same).
pub const LIBRARY_NAMES: &[&str] = &["floor", "floor_back", "raw", "facade", "wall_hall", "wall_office", "wall_back", "wall_white", "wall_grey", "dado", "rust", "rust_orange", "wood", "desk_wood", "galv", "grid", "diffuser", "glass", "fabric", "bottle", "card", "pipe", "rebar", "flood_water", "puddle", "damp"];

/// The same library for `--edit assets/maps/abandoned.ron` / `--map`: builds the game's materials
/// so the file's names resolve, instead of failing every one of them and building nothing.
pub fn editor_library(
	commands: &mut Commands,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer
) -> HashMap<String, Mat> {
	library(&super::materials::load(commands, mats, images, assets))
}

/// Build everything `abandoned.ron` describes.
pub(super) fn build_building(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer,
	scene: &Scene
) -> Built {
	let mut host = Host {
		mats,
		images,
		assets,
		lib: library(scene)
	};
	data::build_area(b, &mut host, &data::maps_dir(), "abandoned.ron").unwrap_or_default()
}
