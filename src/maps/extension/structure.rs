//! The building's shell is data: `assets/maps/extension.ron` and the files it includes
//! (see docs/maps.md). This gives that data its materials and builds it.

use std::collections::HashMap;

use bevy::{ecs::system::SystemState, prelude::*};

use super::*;
use crate::{maps::data, world::Colliders};

/// How many interior wall surfaces the data can name (`wall_0` .. `wall_13`).
const WALL_NAMES: usize = 14;

/// The materials the data files name: the kit's surfaces. `wall_n` wraps round when the
/// kit has fewer wall surfaces.
pub(super) fn host_lib(kit: &Kit) -> HashMap<String, Mat> {
	let mut lib = HashMap::from([
		("facade".to_string(), kit.facade.clone()),
		("floor".to_string(), kit.floor.clone()),
		("raw".to_string(), kit.raw.clone()),
		("duct".to_string(), kit.duct.clone()),
		("rust".to_string(), kit.rust.clone()),
		(
			"metal".to_string(),
			Mat {
				handle: kit.metal.clone(),
				tile:   1.0
			}
		)
	]);
	for i in 0..WALL_NAMES {
		lib.insert(format!("wall_{i}"), kit.walls[i % kit.walls.len()].clone());
	}
	lib
}

/// Build the shell. It is queued, so it lands after the rest of the map, which keeps this
/// file free of the asset stores only the map's entry point holds.
pub(super) fn build(
	b: &mut Builder,
	kit: &Kit
) {
	let lib = host_lib(kit);
	b.commands.queue(move |world: &mut World| build_now(world, lib));
}

/// Build the shell into `world` right away.
pub(super) fn build_now(
	world: &mut World,
	lib: HashMap<String, Mat>
) {
	let mut state: SystemState<(
		Commands,
		ResMut<Assets<Mesh>>,
		ResMut<Assets<StandardMaterial>>,
		ResMut<Assets<Image>>,
		Res<AssetServer>,
		ResMut<Colliders>
	)> = SystemState::new(world);
	{
		let (mut commands, mut meshes, mut mats, mut images, assets, mut colliders) = state.get_mut(world).expect("the extension's build params");
		let mut b = Builder {
			commands:  &mut commands,
			meshes:    &mut meshes,
			colliders: &mut colliders.0
		};
		let mut host = data::Host {
			mats: &mut mats,
			images: &mut images,
			assets: &assets,
			lib
		};
		data::build_area(&mut b, &mut host, &data::maps_dir(), "extension.ron");
	}
	state.apply(world);
}

/// The jagged edge round the collapse's hole in the hall block's slabs (floors 2 and up, and the roof).
pub(super) fn rims(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	k: usize
) {
	if k >= 2 {
		// The collapse narrows as it goes up.
		let s = ((k - 1) as f32 * 0.3).min(1.2);
		rim_teeth(
			b,
			kit,
			rng,
			Vec2::new(-3.5 + s, 1.0 + s),
			Vec2::new(1.0 - s, 4.5 - s),
			k as f32 * LEVEL - ROOF / 2.0
		);
	}
	if k == FLOORS - 1 {
		let (top, s) = (FLOORS as f32 * LEVEL, 1.2);
		rim_teeth(
			b,
			kit,
			rng,
			Vec2::new(-3.5 + s, 1.0 + s),
			Vec2::new(1.0 - s, 4.5 - s),
			top - ROOF / 2.0
		);
	}
}
