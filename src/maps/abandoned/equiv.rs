//! The data version of the building builds what the Rust version did: `golden/abandoned.txt`
//! is the dump (colliders, meshes, materials, lights, interactions) of the all-Rust build,
//! made with stand-in materials of known colours and tiles. The comparison ignores spawn
//! order (colliders and entities are sorted), since the data files group things by room.

use bevy::prelude::*;

use super::{ceiling, collapse, decals, materials::Scene, props, shell, water};
use crate::{
	maps::data::testutil::*,
	textures::Rng,
	world::{Builder, Colliders, Mat}
};

/// Materials that tell each other apart in a dump: every one has its own colour and tile.
pub(super) fn stand_in_scene(
	mats: &mut Assets<StandardMaterial>,
	b: &mut Builder
) -> Scene {
	let n = std::cell::Cell::new(0u32);
	let h = |mats: &mut Assets<StandardMaterial>| {
		n.set(n.get() + 1);
		let k = n.get();
		let f = |q: u32| ((k * q) % 97) as f32 / 97.0;
		mats.add(StandardMaterial {
			base_color: Color::srgb(f(31), f(17), f(7)),
			perceptual_roughness: 0.3 + f(5) * 0.5,
			..default()
		})
	};
	let m = |mats: &mut Assets<StandardMaterial>| Mat {
		handle: h(mats),
		tile:   1.0 + (n.get() % 5) as f32 * 0.5
	};
	let mut scene = Scene {
		duct_h:        h(mats),
		grate_h:       h(mats),
		red_metal_h:   h(mats),
		more_floors:   vec![],
		worn_walls:    vec![],
		worn_tiles:    m(mats),
		dirty_tiles:   m(mats),
		lino:          m(mats),
		outside:       crate::outside::Surfaces {
			ground:    m(mats),
			dirt:      m(mats),
			bark:      h(mats),
			bark_flat: h(mats),
			planks:    m(mats),
			roof:      m(mats),
			door:      m(mats)
		},
		desk_wood:     m(mats),
		painted3:      m(mats),
		floor_dmg:     m(mats),
		ceiling:       m(mats),
		wall_hall:     m(mats),
		wall_office:   m(mats),
		wall_back:     m(mats),
		raw:           m(mats),
		grunge:        m(mats),
		moss:          m(mats),
		facade:        m(mats),
		floor:         m(mats),
		floor_back:    m(mats),
		dirt:          m(mats),
		rust:          m(mats),
		rust_orange:   m(mats),
		wood:          m(mats),
		wall_white:    m(mats),
		wall_grey:     m(mats),
		wall_green:    m(mats),
		dado:          m(mats),
		rubble_m:      h(mats),
		rebar_m:       h(mats),
		grid_m:        h(mats),
		galv_m:        h(mats),
		cable_m:       h(mats),
		pipe_m:        h(mats),
		paper_ms:      [h(mats), h(mats), h(mats)],
		leaf_ms:       [h(mats), h(mats), h(mats)],
		flake_ms:      [h(mats), h(mats)],
		glass_m:       h(mats),
		fabric_m:      h(mats),
		card_m:        h(mats),
		tin_m:         h(mats),
		bottle_m:      h(mats),
		diffuser_m:    h(mats),
		tile_ms:       (0..4).map(|_| h(mats)).collect(),
		flood_water_m: h(mats),
		puddle_m:      h(mats),
		damp_m:        h(mats),
		stain_ms:      (0..3).map(|_| h(mats)).collect(),
		mould_ms:      (0..3).map(|_| h(mats)).collect(),
		tide_img:      Default::default(),
		unit_cube:     Default::default(),
		tile_mesh:     Default::default(),
		rocks:         Default::default(),
		paper_mesh:    Default::default(),
		leaf_mesh:     Default::default()
	};
	scene.add_shared_meshes(b);
	scene
}

/// Everything of the building that needs no images or assets, in build order.
pub(super) fn pipeline(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut colliders: ResMut<Colliders>,
	assets: Res<AssetServer>
) {
	let mut rng = Rng::new(12345);
	let mut b = Builder {
		commands:  &mut commands,
		meshes:    &mut meshes,
		colliders: &mut colliders.0
	};
	let scene = stand_in_scene(&mut mats, &mut b);
	build_hall(&mut b, &mut mats, &mut images, &assets, &mut rng, &scene);
}

/// The same steps, in the same order, as `build` in mod.rs (minus the parts that need images from disk).
fn build_hall(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer,
	rng: &mut Rng,
	scene: &Scene
) {
	let built = super::data::build_building(b, mats, images, assets, scene);
	assert!(built.errors.is_empty(), "{:?}", built.errors);
	shell::south_wall(b, mats, rng, scene);
	shell::door_shutter(b, scene);
	collapse::roof_slab(b, rng, scene);
	collapse::collapse_debris(b, rng, scene);
	let fallen = ceiling::ceiling_tiles(b, rng, scene);
	ceiling::ceiling_rails(b, rng, scene);
	ceiling::ceiling_fallen(b, rng, scene, fallen);
	ceiling::ceiling_ducts(b, rng, scene);
	collapse::columns(b, rng, scene);
	collapse::rubble(b, rng, scene);
	props::office(b, rng, scene);
	props::litter(b, rng, scene);
	props::paint_flakes(b, rng, scene);
	water::flood(b, rng, scene);
	water::drips(b, mats, rng, scene);
}

/// Colliders and entities sorted, collider numbers dropped.
fn unordered(dump: &str) -> String {
	let mut lines: Vec<String> = dump
		.lines()
		.map(|l| match l.strip_prefix("collider ").and_then(|r| r.split_once(' ')) {
			Some((n, rest)) if n.parse::<usize>().is_ok() => format!("collider {rest}"),
			_ => l.to_string()
		})
		.collect();
	lines.sort();
	lines.join("\n") + "\n"
}

#[test]
fn hall_matches_what_the_rust_code_built() {
	let mut app = test_app();
	run(&mut app, pipeline);
	let got = unordered(&dump(&mut app));
	if std::env::var("WRITE_GOLDEN").is_ok() {
		std::fs::write(
			concat!(env!("CARGO_MANIFEST_DIR"), "/src/maps/data/golden/abandoned.txt"),
			&got
		)
		.unwrap();
	}
	if let Ok(path) = std::env::var("DUMP_GOT") {
		std::fs::write(path, &got).unwrap();
	}
	if let Err(e) = same(&got, &unordered(include_str!("../data/golden/abandoned.txt"))) {
		panic!("the building differs from the original: {e}");
	}
}
