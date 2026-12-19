//! Outside the building: an overgrown clearing in the middle of a conifer
//! forest. Dense grass, hundreds of spruces (and a few dead trees), fallen logs,
//! and behind the building a wooden shed with an axe in it.
//!
//! Grass is built in 10 m chunk meshes (one draw each, hidden past 75 m); trees
//! are eight variant meshes placed many times, so the GPU instances them.

mod debris;
mod forest;
mod ground;
mod logic;
mod meshes;
mod road;
pub(crate) mod scatter;
mod shed;
mod trees;

use bevy::prelude::*;
pub(crate) use trees::needle_card;
pub use logic::{from_building, SHED};
#[allow(unused_imports)]
pub use meshes::{axe_parts, gable};
pub use road::{near_road, road, road_line};

use crate::{
	maps::data::{self, Host},
	textures::Rng,
	world::{Builder, Mat}
};

/// The hand-placed layout, from `assets/maps/outside/outside.ron`: the ground slabs and the edge of the
/// world, cinder blocks, the road's signs, lamps and guard rail, the wreck.
pub(crate) fn layout(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer,
	raw: &Mat,
	metal: &Handle<StandardMaterial>,
	ground_scan: &Mat
) {
	let mut host = Host {
		mats,
		images,
		assets,
		lib: std::collections::HashMap::from([
			("raw".to_string(), raw.clone()),
			("ground_scan".to_string(), ground_scan.clone()),
			(
				"metal".to_string(),
				Mat {
					handle: metal.clone(),
					tile:   1.0
				}
			)
		])
	};
	data::build_area(b, &mut host, &data::maps_dir(), "outside/outside.ron");
}

/// Scanned surfaces for the outside (see abandoned.rs).
#[derive(Clone)]
pub struct Surfaces {
	pub ground:    Mat,
	pub dirt:      Mat,
	pub bark:      Handle<StandardMaterial>,
	pub bark_flat: Handle<StandardMaterial>,
	pub planks:    Mat,
	pub roof:      Mat,
	pub door:      Mat
}

#[allow(clippy::too_many_arguments)]
pub fn build(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	assets: &AssetServer,
	dirt: &Mat,
	wood: &Mat,
	rust: &Mat,
	raw: &Mat,
	metal: &Handle<StandardMaterial>,
	more: &Surfaces
) {
	let scatter: Option<scatter::Scatter> = scatter::load("outside/scatter.ron");
	let (ground, bare) = ground::soil_materials(mats, more);
	if let Some(s) = &scatter {
		ground::litter_patches(b, mats, rng, more, &s.leaf_litter, logic::EDGE);
		ground::bare_patches(b, rng, &bare, &s.bare_earth, logic::EDGE);
	}
	let _ = (dirt, &ground);
	layout(b, mats, images, assets, raw, metal, &more.ground);
	if let Some(s) = &scatter {
		debris::debris(b, mats, images, rng, raw, wood, &s.debris);
		forest::forest(b, mats, images, rng, more, &s.forest);
		forest::fallen_logs(b, rng, more, &s.fallen_logs);
	}

	// ---- the shed ---------------------------------------------------------------------
	let _ = (wood, rust);
	if crate::world::mall() {
		// (It'd be standing in the middle of the shops.)
		return;
	}
	shed::shed(b, mats, images, assets, &more.planks, &more.roof, &more.door, metal);
}

/// The outside's hand-placed layout (ground slabs and the world's edge, cinder blocks, road signs, lamps,
/// guard rail, the wreck) built with stand-in materials and a fixed seed.
#[cfg(test)]
mod tests {
	use super::*;
	use crate::{hospital::golden, maps::data::testutil::*};

	#[test]
	fn static_layout_matches_the_golden_dump() {
		let mut app = test_app();
		run(
			&mut app,
			|mut commands: Commands,
			 mut meshes: ResMut<Assets<Mesh>>,
			 mut mats: ResMut<Assets<StandardMaterial>>,
			 mut images: ResMut<Assets<Image>>,
			 assets: Res<AssetServer>,
			 mut colliders: ResMut<crate::world::Colliders>| {
				let mut m = |r: f32, g: f32, tile: f32| Mat {
					handle: mats.add(StandardMaterial {
						base_color: Color::srgb(r, g, 0.3),
						..default()
					}),
					tile
				};
				let (raw, ground_scan) = (m(0.5, 0.5, 2.5), m(0.66, 0.62, 7.0));
				let metal = mats.add(StandardMaterial {
					base_color: Color::srgb(0.9, 0.9, 0.9),
					metallic: 1.0,
					..default()
				});
				let mut b = Builder {
					commands:  &mut commands,
					meshes:    &mut meshes,
					colliders: &mut colliders.0
				};
				layout(&mut b, &mut mats, &mut images, &assets, &raw, &metal, &ground_scan);
			}
		);
		golden::check_golden("outside_static", &golden::flat_dump(&mut app));
	}

	/// Forest, fallen logs, leaf litter and bare earth: random, seeded, with their numbers in
	/// `assets/maps/outside/scatter.ron`.
	#[test]
	fn scatter_matches_the_golden_dump() {
		let mut app = test_app();
		run(
			&mut app,
			|mut commands: Commands,
			 mut meshes: ResMut<Assets<Mesh>>,
			 mut mats: ResMut<Assets<StandardMaterial>>,
			 mut images: ResMut<Assets<Image>>,
			 mut colliders: ResMut<crate::world::Colliders>| {
				let mut m = |r: f32, g: f32, tile: f32| Mat {
					handle: mats.add(StandardMaterial {
						base_color: Color::srgb(r, g, 0.3),
						..default()
					}),
					tile
				};
				let (raw, wood) = (m(0.5, 0.5, 2.5), m(0.45, 0.3, 1.5));
				let (ground_s, dirt_s, planks, roof, door) = (
					m(0.4, 0.4, 3.0),
					m(0.5, 0.45, 2.0),
					m(0.1, 0.1, 1.0),
					m(0.1, 0.2, 1.0),
					m(0.1, 0.3, 1.0)
				);
				let more = Surfaces {
					ground: ground_s,
					dirt: dirt_s,
					bark: mats.add(StandardMaterial {
						base_color: Color::srgb(0.3, 0.2, 0.1),
						..default()
					}),
					bark_flat: mats.add(StandardMaterial {
						base_color: Color::srgb(0.35, 0.25, 0.1),
						..default()
					}),
					planks,
					roof,
					door
				};
				let mut b = Builder {
					commands:  &mut commands,
					meshes:    &mut meshes,
					colliders: &mut colliders.0
				};
				let mut rng = Rng::new(5);
				let s: scatter::Scatter = scatter::load("outside/scatter.ron").expect("scatter.ron");
				let (_ground, bare) = ground::soil_materials(&mut mats, &more);
				ground::litter_patches(&mut b, &mut mats, &mut rng, &more, &s.leaf_litter, logic::EDGE);
				ground::bare_patches(&mut b, &mut rng, &bare, &s.bare_earth, logic::EDGE);
				forest::forest(&mut b, &mut mats, &mut images, &mut rng, &more, &s.forest);
				forest::fallen_logs(&mut b, &mut rng, &more, &s.fallen_logs);
				debris::debris(&mut b, &mut mats, &mut images, &mut rng, &raw, &wood, &s.debris);
			}
		);
		golden::check_golden("outside_scatter", &golden::flat_dump(&mut app));
	}
}
