//! The shed behind the building. Its shell, door, workbench and the axe's mount
//! are data (`assets/maps/abandoned/shed.ron`); this file gives the data its
//! materials and hooks the story into the door and the axe.

use std::collections::HashMap;

use bevy::prelude::*;

use super::meshes::axe_parts;
use crate::{
	maps::data::{self, Built, Host},
	story::StoryProps,
	world::{Aabb, Builder, Mat}
};

/// The wooden shed behind the building, its door, and the axe inside.
#[allow(clippy::too_many_arguments)]
pub(super) fn shed(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer,
	wood: &Mat,
	rust: &Mat,
	door_m: &Mat,
	metal: &Handle<StandardMaterial>
) {
	let built = {
		let mut host = Host {
			mats: &mut *mats,
			images: &mut *images,
			assets,
			lib: HashMap::from([
				("planks".to_string(), wood.clone()),
				("roof".to_string(), rust.clone()),
				("door".to_string(), door_m.clone()),
				(
					"galv".to_string(),
					Mat {
						handle: metal.clone(),
						tile:   1.0
					}
				)
			])
		};
		data::build_area(b, &mut host, &data::maps_dir(), "abandoned/shed.ron").unwrap_or_default()
	};
	let axe = built.entities.get("axe").copied();
	if let Some(axe) = axe {
		shed_axe(b, mats, axe);
	}
	shed_story_props(b, mats, &built, axe);
}

/// The axe's model, hung on the data's `axe` node.
fn shed_axe(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	axe: Entity
) {
	let haft_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.55, 0.38, 0.2),
		perceptual_roughness: 0.55,
		..default()
	});
	let head_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.45, 0.45, 0.47),
		metallic: 1.0,
		perceptual_roughness: 0.35,
		..default()
	});
	let edge_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.85, 0.85, 0.87),
		metallic: 1.0,
		perceptual_roughness: 0.15,
		..default()
	});
	for (mesh, m, tr) in axe_parts() {
		let mat = match m {
			0 => haft_m.clone(),
			1 => head_m.clone(),
			_ => edge_m.clone()
		};
		let e = b
			.commands
			.spawn((Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(mat), tr))
			.id();
		b.commands.entity(axe).add_child(e);
	}
}

/// What the story needs to know about the shed: the door's hinge and collider (named `shed_door` in the data), the axe.
fn shed_story_props(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	built: &Built,
	axe: Option<Entity>
) {
	let door = built
		.entities
		.get("shed_door")
		.copied()
		.zip(built.colliders.get("shed_door").copied());
	b.commands.insert_resource(StoryProps {
		door_trap: Some(Aabb::new(Vec3::new(-1.6, -0.5, -8.35), Vec3::new(1.6, 3.0, -7.7))),
		shed_door: door,
		axe,
		glass_mat: mats.add(StandardMaterial {
			base_color: Color::srgba(0.6, 0.66, 0.62, 0.5),
			alpha_mode: AlphaMode::Blend,
			perceptual_roughness: 0.05,
			reflectance: 0.8,
			..default()
		}),
		shard_mesh: b.meshes.add(Triangle3d::new(
			Vec3::new(-0.5, 0.0, -0.4),
			Vec3::new(0.5, 0.0, -0.2),
			Vec3::new(0.0, 0.003, 0.6)
		))
	});
}

/// The data version builds exactly what the Rust version did: `golden/shed.txt` is the dump of the Rust
/// version, built with stand-in materials of known colours and tiles.
#[cfg(test)]
mod tests {
	use super::*;
	use crate::{maps::data::testutil::*, world::Colliders};

	#[test]
	fn shed_matches_what_the_rust_code_built() {
		let mut app = test_app();
		run(
			&mut app,
			|mut commands: Commands,
			 mut meshes: ResMut<Assets<Mesh>>,
			 mut mats: ResMut<Assets<StandardMaterial>>,
			 mut images: ResMut<Assets<Image>>,
			 assets: Res<AssetServer>,
			 mut colliders: ResMut<Colliders>| {
				let mut m = |r: f32, g: f32, tile: f32| Mat {
					handle: mats.add(StandardMaterial {
						base_color: Color::srgb(r, g, 0.2),
						..default()
					}),
					tile
				};
				let (wood, rust, door) = (m(0.6, 0.4, 2.0), m(0.7, 0.3, 3.0), m(0.2, 0.5, 1.5));
				let metal = mats.add(StandardMaterial {
					base_color: Color::srgb(0.9, 0.9, 0.9),
					..default()
				});
				let mut b = Builder {
					commands:  &mut commands,
					meshes:    &mut meshes,
					colliders: &mut colliders.0
				};
				shed(&mut b, &mut mats, &mut images, &assets, &wood, &rust, &door, &metal);
			}
		);
		if let Err(e) = same(&dump(&mut app), include_str!("../maps/data/golden/shed.txt")) {
			panic!("shed differs from the original: {e}");
		}
	}
}
