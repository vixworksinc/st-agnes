//! The grey night-time test level: grid floor, crates, stairs, ramp, jump
//! platforms, pillars, lamp posts and a dark building for the flashlight.
//! It is data: `assets/maps/test.ron` and the files it includes.

use bevy::prelude::*;

use super::data;
use crate::{
	player::{Player, WorldCamera},
	world::Colliders
};

#[allow(clippy::too_many_arguments)]
pub fn build(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut colliders: ResMut<Colliders>,
	mut player: ResMut<Player>,
	cam: Query<Entity, With<WorldCamera>>,
	assets: Res<AssetServer>
) {
	data::build_level(
		&mut commands,
		&mut meshes,
		&mut mats,
		&mut images,
		&mut colliders,
		&mut player,
		&cam,
		&assets,
		&data::maps_dir().join("test.ron")
	);
}

/// The data version builds exactly what the Rust version did: `golden/test_map.txt` is the dump
/// (colliders, meshes, materials, lights, interactables) of the Rust version.
#[cfg(test)]
mod tests {
	use super::*;
	use crate::maps::data::testutil::*;

	#[test]
	fn test_map_matches_what_the_rust_code_built() {
		let mut app = test_app();
		run(&mut app, build);
		let got = dump(&mut app);
		if let Err(e) = same(&got, include_str!("data/golden/test_map.txt")) {
			panic!("test map differs from the original: {e}");
		}
	}
}
