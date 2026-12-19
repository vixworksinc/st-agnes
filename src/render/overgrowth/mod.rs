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

/// A wall indoors for `inside`: its foot at `origin`, running `along` for `len`, facing `out`,
/// `high` tall. `climb`: ivy comes up it from the floor (else it only hangs off the top).
pub struct InsideWall {
	pub origin: Vec3,
	pub along:  Vec3,
	pub out:    Vec3,
	pub len:    f32,
	pub high:   f32,
	pub climb:  bool
}

/// Nature in through the roof of a building left to rot (the mall): ivy up and hanging down
/// the walls given, moss along their feet, damp running down them, and weeds, ferns and
/// grass coming up through the floor at `spots`.
pub fn inside(
	b: &mut Builder,
	assets: &AssetServer,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	walls: &[InsideWall],
	spots: &[Vec3]
) {
	let mut g = Growth::default();
	for w in walls {
		let f = Face {
			origin: w.origin,
			along:  w.along,
			out:    w.out,
			len:    w.len
		};
		if w.climb {
			for _ in 0..(w.len / 3.0) as usize {
				if rng.chance(0.45) {
					continue;
				}
				let u = rng.range(0.4, w.len - 0.4);
				let reach = rng.range(0.8, w.high);
				for k in 0..(rng.range(1.0, 3.0) as usize) {
					let (du, r) = (k as f32 * rng.range(-0.4, 0.4), reach * rng.range(0.6, 1.0));
					ivy(&mut g.leaves, &mut g.stems, rng, &f, u + du, 0.0, 1.0, r, 0);
				}
			}
			let mut u = 0.3;
			while u < w.len - 0.3 {
				let (l, h) = (rng.range(0.6, 1.8), rng.range(0.25, 0.9));
				if rng.chance(0.6) {
					let c = w.origin + w.along * u + Vec3::Y * (h * 0.5 - 0.02) + w.out * 0.012;
					g.moss.quad(c, w.along * l, Vec3::Y * h * 0.5, w.out, [0.0, 0.0, 1.0, 1.0]);
				}
				u += l * rng.range(1.0, 2.2);
			}
		}
		for _ in 0..(w.len / 4.0) as usize {
			if rng.chance(0.5) {
				continue;
			}
			let u = rng.range(0.4, w.len - 0.4);
			let r = rng.range(0.8, w.high * 0.8);
			ivy(&mut g.leaves, &mut g.stems, rng, &f, u, w.high - 0.05, -1.0, r, 0);
		}
		let mut u = rng.range(0.0, 2.0);
		while u < w.len - 1.0 {
			if rng.chance(0.5) {
				let (l, h) = (rng.range(0.6, 2.0), rng.range(0.8, w.high * 0.8));
				let c = w.origin + w.along * (u + l * 0.5) + Vec3::Y * (w.high - h * 0.5) + w.out * 0.011;
				g.algae.quad(c, w.along * l * 0.5, Vec3::Y * h * 0.5, w.out, [0.0, 0.0, 1.0, 1.0]);
			}
			u += rng.range(1.5, 4.0);
		}
	}
	let m = growth_materials(mats, images);
	spawn_growth(b, g, m);
	let pl = load_plants(assets, mats);
	for at in spots {
		let yaw = rng.range(0.0, 6.28);
		match rng.below(5) {
			0 => spawn(b, &pl.ferns[rng.below(pl.ferns.len())], *at, yaw, rng.range(1.2, 2.2), false),
			1 => spawn(b, &pl.nettles[rng.below(pl.nettles.len())], *at, yaw, rng.range(2.2, 3.6), false),
			2 => spawn(b, &pl.weeds[rng.below(pl.weeds.len())], *at, yaw, rng.range(2.4, 4.0), false),
			_ => spawn(b, &pl.grass[rng.below(pl.grass.len())], *at, yaw, rng.range(2.8, 4.6), false)
		}
	}
}
