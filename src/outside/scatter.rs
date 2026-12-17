//! The numbers behind everything that is scattered at random from a seed: the forest, fallen logs,
//! leaf litter, bare earth (`assets/maps/outside/scatter.ron`) and the cracks of the car park
//! (`assets/maps/hospital/scatter.ron`). The placing stays in Rust; how much, how big and where not
//! is data, so it can be changed without recompiling. Read when the map is built.

use serde::{de::DeserializeOwned, Deserialize};

/// A circle `(x, z, radius)` that trees and logs keep out of.
pub type Circle = (f32, f32, f32);

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Scatter {
	pub forest:      Forest,
	pub fallen_logs: FallenLogs,
	pub leaf_litter: LeafLitter,
	pub bare_earth:  BareEarth,
	pub debris:      Debris
}

/// Spruces thinning out from the clearing round the building, and a few dead snags.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Forest {
	/// Trees to place, and how many random spots to try before giving up.
	pub count:        usize,
	pub tries:        usize,
	/// Spots are drawn in a square, `half_width` m either side of the origin.
	pub half_width:   f32,
	/// A spot is kept with a chance rising from 0 to 1 between these distances (m) from the building.
	pub clearing:     (f32, f32),
	/// Kept out: the car park and this much round it (not on its south side), and the road and this much round it.
	pub lot_margin:   f32,
	pub road_margin:  f32,
	/// More places to keep out of.
	pub keep_clear:   Vec<Circle>,
	/// No two trunks closer than this (m).
	pub spacing:      f32,
	/// Tree shapes: `variants` of them, the last `dead` ones dead snags (a dead one is swapped for a
	/// live one with chance `dead_swap`). The shapes are grown from `seed + index`.
	pub variants:     usize,
	pub dead:         usize,
	pub dead_swap:    f32,
	pub seed:         u64,
	/// Each tree is scaled by a random amount in this range, sunk `sink` m, and gets a collider
	/// `trunk_half` m either side and `trunk_height` high.
	pub scale:        (f32, f32),
	pub sink:         f32,
	pub trunk_half:   f32,
	pub trunk_height: f32
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct FallenLogs {
	/// Spots to try (those too close to things are skipped), in a square `half_width` m either side.
	pub tries:        usize,
	pub half_width:   f32,
	/// Kept out: within `building_gap` m of the building, the circles, the car park and `lot_margin` round
	/// it, the road and `road_margin` round it.
	pub building_gap: f32,
	pub keep_clear:   Vec<Circle>,
	pub lot_margin:   f32,
	pub road_margin:  f32,
	pub length:       (f32, f32),
	pub radius:       (f32, f32)
}

/// Overlapping patches of the leaf-litter scan at other scales, so its tiling does not line up.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct LeafLitter {
	pub count:        usize,
	/// The patches lie within the playable area plus this much.
	pub margin:       f32,
	/// Not within this many m of the building.
	pub building_gap: f32,
	/// Width and depth range (m).
	pub size:         (f32, f32),
	/// Height of the first patch; each of five the next layer is `layer_step` higher (against z-fighting).
	pub y:            f32,
	pub layer_step:   f32,
	/// Variants of the scan: (tint, metres per texture repeat).
	pub tints:        Vec<((f32, f32, f32), f32)>,
	pub uv_shift:     f32
}

/// Trodden bare earth: hugging the building's walls, and a few patches out on the old paths.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct BareEarth {
	pub count:        usize,
	/// How many of `count` hug the walls (the rest are out in the clearing).
	pub near:         usize,
	/// How far out from the wall a near patch is (m).
	pub near_out:     (f32, f32),
	pub near_size:    ((f32, f32), (f32, f32)),
	pub far_size:     ((f32, f32), (f32, f32)),
	/// Far patches lie within the playable area less this much.
	pub far_inset:    f32,
	pub building_gap: f32,
	pub y:            f32,
	pub layer_step:   f32,
	pub uv_shift:     f32
}

/// What lies round the building: loose bricks and concrete along the walls, rubble heaps, stumps of an
/// outbuilding's walls, heaps of dead brush, beams, and vent stacks on the roof.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Debris {
	/// Loose bricks (every `half_every`-th is a half), thickest within `brick_spread` m of a wall.
	pub bricks:       usize,
	pub half_every:   usize,
	pub brick_spread: f32,
	/// Flakes of broken render.
	pub flakes:       usize,
	pub flake_spread: f32,
	/// Chunks of concrete, further out.
	pub chunks:       usize,
	pub chunk_spread: f32,
	/// Heaps of rubble: centre (x, z), radius, height. About `heap_density` pieces per square meter.
	pub heaps:        Vec<((f32, f32), f32, f32)>,
	pub heap_density: f32,
	/// Stumps of brick wall from one point to another (x, z).
	pub wall_stumps:  Vec<((f32, f32), (f32, f32))>,
	/// Heaps of brush at these centres, each of `twigs` branches within `brush_radius` m.
	pub brush_heaps:  Vec<(f32, f32)>,
	pub twigs:        usize,
	pub brush_radius: f32,
	/// Beams and boards thrown out of the windows: how many to try, how far from the wall at most.
	pub beams:        usize,
	pub beam_spread:  f32,
	/// Vent stacks on the roof: one at every (x, z) of these two lists crossed, each left out with chance `vent_skip`.
	pub vent_x:       Vec<f32>,
	pub vent_z:       Vec<f32>,
	pub vent_skip:    f32
}

/// The cracks, potholes and heaved chunks of the car park's concrete.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct CarParkWear {
	/// Long cracks that wander and fork: how many start, how many steps long (the first is the lowest, the
	/// second how many above it are possible) and how wide (m).
	pub cracks:      usize,
	pub crack_steps: (usize, usize),
	pub crack_width: (f32, f32),
	/// Potholes: how many, how big (radius m); each is four overlapping ragged blobs.
	pub potholes:    usize,
	pub pothole_r:   (f32, f32),
	/// Chunks of concrete heaved up: how many, how big (radius m).
	pub chunks:      usize,
	pub chunk_r:     (f32, f32)
}

/// Read `file` (relative to the maps directory) as `T`. Problems are logged and give `None`.
pub fn load<T: DeserializeOwned>(file: &str) -> Option<T> {
	let path = crate::maps::data::maps_dir().join(file);
	let text = match std::fs::read_to_string(&path) {
		Ok(t) => t,
		Err(e) => {
			bevy::log::error!("{}: {e}", path.display());
			return None;
		}
	};
	match ron::from_str(&text) {
		Ok(v) => Some(v),
		Err(e) => {
			bevy::log::error!("{file}: {e}");
			None
		}
	}
}
