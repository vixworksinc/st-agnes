//! Nature taking the place back: scanned bushes, ferns, nettles, grass tufts,
//! stumps and fallen trunks round the building and along the tree line; ivy
//! climbing the walls from the ground and hanging off the roof; moss and green
//! algae streaks down the facade under every sill.
//!
//! The ivy and moss are each one merged mesh, so the whole building's worth
//! costs a couple of draws.

mod growth;
mod images;
mod plants;
mod quads;

use bevy::{
	asset::RenderAssetUsages,
	pbr::NotShadowCaster,
	prelude::*,
	render::mesh::{Indices, PrimitiveTopology}
};
use growth::*;
use images::*;
use plants::*;
use quads::*;

use crate::{
	maps::extension::{FLOORS, LEVEL, WX0},
	textures::Rng,
	world::Builder
};

pub struct OvergrowthPlugin;

impl Plugin for OvergrowthPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Update, mask_blended);
	}
}

/// Scanned materials that come in as alpha-blended: cut out instead (far cheaper,
/// and they sort properly among a few hundred of them).
static MASKED: std::sync::Mutex<Vec<Handle<StandardMaterial>>> = std::sync::Mutex::new(Vec::new());

fn mask_blended(mut mats: ResMut<Assets<StandardMaterial>>) {
	let mut list = MASKED.lock().unwrap();
	if list.is_empty() {
		return;
	}
	list.retain(
		|h| match mats.get(h).map(|m| matches!(m.alpha_mode, AlphaMode::Blend)) {
			Some(true) => {
				if let Some(m) = mats.get_mut(h) {
					m.alpha_mode = AlphaMode::Mask(0.35);
				}
				false
			}
			Some(false) => false,
			None => true
		}
	);
}

// ---- textures --------------------------------------------------------------------------

// ---- merged quads ----------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn build(
	b: &mut Builder,
	assets: &AssetServer,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng
) {
	let top = FLOORS as f32 * LEVEL;

	// ---- ivy and moss on the walls ---------------------------------------------------------
	let faces = building_faces();
	let mut g = Growth::default();
	for f in faces.iter().filter(|_| !crate::world::mall()) {
		grow_face(&mut g, rng, f, top);
	}
	let (leaf_m, stem_m, moss_m, algae_m) = growth_materials(mats, images);
	// ---- creepers smothering the dead cars and ambulances ----
	let vehicles = crate::hospital::VEHICLES.lock().unwrap().clone();
	for &(pos, yaw, size) in &vehicles {
		creep_over(&mut g.leaves, rng, pos, yaw, size);
	}
	spawn_growth(b, g, (leaf_m, stem_m, moss_m, algae_m));

	// ---- scanned plants on the ground ----------------------------------------------------------
	let pl = load_plants(assets, mats);
	let c = Clearing::new();
	bushes(b, rng, &c, &pl);
	ferns_and_nettles(b, rng, &c, &pl);
	grass_and_weeds(b, rng, &c, &pl);
	wreck_vegetation(b, rng, &pl, &vehicles);
	dead_wood(b, rng, &c, &pl);
	let _ = WX0;
}
