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
mod shed;
mod trees;

use bevy::prelude::*;
pub use logic::{from_building, SHED};
#[allow(unused_imports)]
pub use meshes::{axe_parts, gable};
pub use road::{near_road, road};

use crate::{
	textures::Rng,
	world::{Builder, Mat}
};

/// Scanned surfaces for the outside (see abandoned.rs).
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
	let (ground, bare) = ground::soil_materials(mats, more);
	ground::litter_patches(b, mats, rng, more);
	ground::bare_patches(b, rng, &bare);
	let _ = dirt;
	ground::ground_slabs(b, &ground);
	ground::cinder_steps(b, rng, raw);
	debris::debris(b, mats, images, rng, raw, wood);
	let _ = &more.ground;

	forest::forest(b, mats, images, rng, more);
	forest::fallen_logs(b, rng, more);

	// ---- the shed ---------------------------------------------------------------------
	let _ = (wood, rust);
	shed::shed(b, mats, images, assets, &more.planks, &more.roof, &more.door, metal);
}
