//! The levels and how they connect. Pure data and logic (no Bevy), tested.
//!
//! Five levels, each at its own offset far off the map. Every level has four marked
//! points ("slots": 0 arrival, 1 exit, 2 and 3 spare) and a few of them hold a
//! transition. Only level 0's green exit leads out, to the surface. The others lead
//! deeper or sideways, and every transition has a way back, so the way home is
//! learnable but long:
//!
//! ```text
//!  surface <- L0 yellow --stairs--> L1 garage --dock door--> L2 tunnels --crack--> L3 pools --drain--> L4 offices
//!               ^  ^                  ^   ^                                           |  ^                |
//!               |  +---wrong door-----+---+------------------ no-clip crack -----------+  +---------------+
//!               +------------------------------------------------------------------------------ (door) --+
//! ```

use bevy::prelude::*;

use super::gen::Style;

pub const LEVELS: usize = 5;
/// Distance between level origins (m).
pub const SPACING: f32 = 400.0;
/// World x of level 0's origin.
pub const BASE: Vec3 = Vec3::new(4000.0, 0.0, 4000.0);

/// What a level is like, apart from how it looks (see `materials`).
pub struct Spec {
	pub name:       &'static str,
	pub style:      Style,
	/// Guards living here.
	pub guards:     usize,
	/// How far they see, how well they hear, how fast they patrol (x the base values).
	pub sight:      f32,
	pub ears:       f32,
	pub pace:       f32,
	/// Share of the guards that never leave their post.
	pub stationary: f32,
	/// Chance (by seed) that Siren Head lives here.
	pub siren:      f32
}

pub const SPECS: [Spec; LEVELS] = [
	Spec {
		name:       "Level 0: the yellow rooms",
		style:      Style::Yellow,
		guards:     20,
		sight:      1.0,
		ears:       1.0,
		pace:       1.0,
		stationary: 0.28,
		siren:      0.7
	},
	Spec {
		name:       "Level 1: the endless garage",
		style:      Style::Garage,
		guards:     9,
		sight:      1.3,
		ears:       0.8,
		pace:       1.25,
		stationary: 0.1,
		siren:      0.7
	},
	Spec {
		name:       "Level 2: the pipe tunnels",
		style:      Style::Tunnels,
		guards:     5,
		sight:      0.5,
		ears:       1.8,
		pace:       1.0,
		stationary: 0.4,
		siren:      0.9
	},
	Spec {
		name:       "Level 3: the flooded halls",
		style:      Style::Pools,
		guards:     6,
		sight:      0.8,
		ears:       1.0,
		pace:       0.75,
		stationary: 0.5,
		siren:      0.0
	},
	Spec {
		name:       "Level 4: the office floor",
		style:      Style::Offices,
		guards:     6,
		sight:      1.0,
		ears:       1.2,
		pace:       1.0,
		stationary: 0.3,
		siren:      0.0
	}
];

pub fn spec(level: usize) -> &'static Spec {
	&SPECS[level.min(LEVELS - 1)]
}

pub fn origin(level: usize) -> Vec3 {
	BASE + Vec3::X * SPACING * level as f32
}

/// Whether a point is in the backrooms region at all.
pub fn inside(p: Vec3) -> bool {
	p.x > BASE.x - 100.0
}

/// Which level a point belongs to.
pub fn level_at(p: Vec3) -> Option<usize> {
	if !inside(p) {
		return None;
	}
	Some((((p.x - BASE.x + 100.0) / SPACING).floor().max(0.0) as usize).min(LEVELS - 1))
}

/// What a transition looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
	/// The green-lit way out to the surface.
	Exit,
	StairsDown,
	StairsUp,
	/// A lone door standing in the open.
	Door,
	/// A no-clip crack in the wall.
	Crack,
	Ladder,
	Drain
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dest {
	Surface,
	/// Another level, arriving beside its marked point `slot`.
	Level(usize, usize)
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
	pub slot: usize,
	pub kind: Kind,
	pub to:   Dest
}

const fn link(
	slot: usize,
	kind: Kind,
	to: Dest
) -> Link {
	Link { slot, kind, to }
}

const L0: [Link; 3] = [
	link(1, Kind::Exit, Dest::Surface),
	link(2, Kind::StairsDown, Dest::Level(1, 0)),
	link(3, Kind::Door, Dest::Level(4, 1))
];
const L1: [Link; 3] = [
	link(0, Kind::StairsUp, Dest::Level(0, 2)),
	link(1, Kind::Door, Dest::Level(2, 0)),
	link(2, Kind::Crack, Dest::Level(3, 2))
];
const L2: [Link; 2] = [
	link(0, Kind::Ladder, Dest::Level(1, 1)),
	link(1, Kind::Crack, Dest::Level(3, 0))
];
const L3: [Link; 3] = [
	link(0, Kind::Ladder, Dest::Level(2, 1)),
	link(1, Kind::Drain, Dest::Level(4, 0)),
	link(2, Kind::Crack, Dest::Level(1, 2))
];
const L4: [Link; 2] = [
	link(0, Kind::Ladder, Dest::Level(3, 1)),
	link(1, Kind::Door, Dest::Level(0, 3))
];

pub fn links(level: usize) -> &'static [Link] {
	match level {
		0 => &L0,
		1 => &L1,
		2 => &L2,
		3 => &L3,
		_ => &L4
	}
}

/// The transition at a slot, if any.
#[cfg(test)]
pub fn link_at(
	level: usize,
	slot: usize
) -> Option<&'static Link> {
	links(level).iter().find(|l| l.slot == slot)
}

/// The seed of a level, from the world seed.
pub fn level_seed(
	seed: u64,
	level: usize
) -> u64 {
	seed.wrapping_add((level as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// Whether Siren Head lives on this level for this seed (the same on every machine).
pub fn has_siren(
	seed: u64,
	level: usize
) -> bool {
	let h = crate::textures::hash(level as i32, 77, 3, (seed ^ (seed >> 32)) as u32);
	h < spec(level).siren
}

/// Every level that can be reached from the surface entrance (level 0).
#[cfg(test)]
pub fn reachable() -> Vec<bool> {
	let mut seen = vec![false; LEVELS];
	let mut stack = vec![0];
	seen[0] = true;
	while let Some(l) = stack.pop() {
		for k in links(l) {
			if let Dest::Level(n, _) = k.to {
				if !seen[n] {
					seen[n] = true;
					stack.push(n);
				}
			}
		}
	}
	seen
}

/// Links to follow from `from` to the surface, fewest steps first (None if it cannot).
#[cfg(test)]
pub fn way_home(from: usize) -> Option<Vec<Link>> {
	let mut best: Vec<Option<Vec<Link>>> = vec![None; LEVELS];
	best[from] = Some(Vec::new());
	let mut queue = std::collections::VecDeque::from([from]);
	while let Some(l) = queue.pop_front() {
		let here = best[l].clone().unwrap_or_default();
		for k in links(l) {
			let mut route = here.clone();
			route.push(*k);
			match k.to {
				Dest::Surface => return Some(route),
				Dest::Level(n, _) if best[n].is_none() => {
					best[n] = Some(route);
					queue.push_back(n);
				}
				_ => {}
			}
		}
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::gameplay::backrooms::gen::Maze;

	#[test]
	fn every_level_is_reachable_and_returnable() {
		assert!(reachable().iter().all(|r| *r), "a level cannot be reached");
		for l in 0..LEVELS {
			let way = way_home(l).unwrap_or_else(|| panic!("no way home from level {l}"));
			assert!(way.len() <= LEVELS, "level {l}: way home is {} steps", way.len());
			assert_eq!(way.last().map(|k| k.to), Some(Dest::Surface));
		}
		// Only one way out to the surface.
		let exits = (0..LEVELS).flat_map(links).filter(|k| k.to == Dest::Surface).count();
		assert_eq!(exits, 1);
	}

	#[test]
	fn every_transition_has_its_way_back() {
		for l in 0..LEVELS {
			for k in links(l) {
				if let Dest::Level(n, slot) = k.to {
					let back = link_at(n, slot).unwrap_or_else(|| panic!("L{l} slot {} lands on nothing", k.slot));
					assert_eq!(
						back.to,
						Dest::Level(l, k.slot),
						"L{l}->L{n} does not come back to where it left"
					);
				}
			}
		}
	}

	#[test]
	fn the_way_home_is_a_real_journey() {
		// From the deepest level it takes several steps, not one.
		assert!(way_home(4).unwrap().len() >= 2);
		assert!(way_home(2).unwrap().len() >= 3);
		assert_eq!(way_home(0).unwrap().len(), 1);
	}

	#[test]
	fn levels_sit_apart_and_are_found_by_position() {
		for l in 0..LEVELS {
			let o = origin(l);
			assert_eq!(level_at(o + Vec3::new(120.0, 0.0, 120.0)), Some(l));
			assert_eq!(level_at(o + Vec3::new(1.0, 0.0, 1.0)), Some(l));
			assert!(super::super::gen::W as f32 * super::super::gen::CELL + 20.0 < SPACING);
		}
		assert_eq!(level_at(Vec3::new(20.0, 0.0, 0.0)), None);
	}

	#[test]
	fn every_linked_slot_is_a_floor_cell_of_its_level_and_reachable_from_arrival() {
		for l in 0..LEVELS {
			let m = Maze::generate_style(spec(l).style, level_seed(1234, l));
			let d = m.distances(m.spawn);
			for k in links(l) {
				let p = m.point(k.slot);
				assert!(m.is_floor(p.0 as i32, p.1 as i32));
				assert_ne!(d[p.1 * super::super::gen::W + p.0], usize::MAX, "L{l} slot {}", k.slot);
			}
		}
	}

	#[test]
	fn siren_lives_on_levels_zero_to_two_for_some_seeds_and_never_below() {
		for l in 3..LEVELS {
			assert!((0..200u64).all(|s| !has_siren(s, l)));
		}
		for l in 0..3 {
			assert!((0..200u64).any(|s| has_siren(s, l)), "level {l}");
		}
		assert_eq!(has_siren(9, 1), has_siren(9, 1));
	}
}
