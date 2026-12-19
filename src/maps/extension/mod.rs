//! The rest of the building around the detailed ground-floor hall: three more
//! floors on top of it, and a four-storey west wing (a corridor, big rooms on
//! both sides and a switchback stairwell). The roof collapse in the hall
//! continues up through every floor, so from the rubble you can see the sky
//! through four storeys of broken slabs.
//!
//! Also returns what the story needs: breakable ground-floor windows, rooms to
//! photograph, and the guard's walking graph.

mod basement;
mod consts;
mod dress;
mod elevator;
mod floors;
#[cfg(test)]
mod full_tests;
mod logic;
mod props;
mod rooms;
mod services;
mod structure;
#[cfg(test)]
mod structure_tests;
mod walls;
mod windows;

use basement::*;
use bevy::{light::NotShadowCaster, prelude::*};
pub use consts::*;
use dress::*;
use elevator::*;
use floors::*;
pub use logic::*;
pub use props::*;
use services::*;
use walls::*;
use windows::*;

use super::signs::{Sign, Style};
use crate::{
	textures::Rng,
	world::{Aabb, Builder, Mat}
};

/// A crawl-in vent low in a corridor wall, for hiding from the guard.
#[derive(Clone, Copy, Debug)]
pub struct Vent {
	/// Feet, in the corridor in front of the opening.
	pub mouth:  Vec3,
	/// Your eye, tucked inside the duct.
	pub eye:    Vec3,
	/// Looking out of the vent into the corridor.
	pub yaw:    f32,
	/// The opening, for the E prompt.
	pub bounds: Aabb
}

#[derive(Default)]
pub struct Ext {
	pub vents:     Vec<Vent>,
	/// Breakable ground-floor windows: (glass entity, collider index, opening).
	pub panes:     Vec<(Entity, usize, Aabb)>,
	pub rooms:     Vec<(String, Aabb)>,
	pub nodes:     Vec<Vec3>,
	pub edges:     Vec<(usize, usize)>,
	/// Node indices of the wing's ground-floor corridor east end, to join to the hall.
	pub hall_link: usize,
	pub dust:      Vec<Aabb>,
	/// Room plaques, direction signs and floor directories, put up by abandoned.rs.
	pub signs:     Vec<Sign>,
	/// The lift: its car, its derelict doors and ladder (handed to `lift` as a resource).
	pub shaft:     Option<crate::lift::Shaft>
}

impl Ext {
	fn node(
		&mut self,
		p: Vec3
	) -> usize {
		self.nodes.push(p);
		self.nodes.len() - 1
	}
	fn link(
		&mut self,
		a: usize,
		b: usize
	) {
		self.edges.push((a, b));
	}
}

pub fn build(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng
) -> Ext {
	// The shell of the building (slabs, outer walls, corridor walls, stairs) is data.
	structure::build(b, kit);
	let mut ext = Ext::default();
	let mut stair_nodes: Vec<(usize, usize, usize)> = Vec::new();
	let mut ground_west = 0;
	let mut corridor_ends: Vec<(usize, usize, usize)> = Vec::new();

	for k in 0..FLOORS {
		let f = Floor::new(k);
		structure::rims(b, kit, rng, k);
		let (wing_south, wing_north, west) = wing_window_holes(&f);
		if !f.ground {
			hall_block(b, kit, rng, &mut ext, &f);
		}
		window_fillings(b, kit, rng, &mut ext, &f, &wing_south, &wing_north, &west);
		wing_partitions(b, kit, rng, &mut ext, &f);
		stairs_up(&mut ext, &f, &mut stair_nodes);
		let corridor_end = wing_rooms(b, kit, rng, &mut ext, &f, &mut ground_west, &mut corridor_ends);
		hall_ring(&mut ext, &f, corridor_end);
	}
	basement(b, kit, rng, &mut ext, ground_west);
	if let Some(shaft) = ext.shaft.take() {
		b.commands.insert_resource(shaft);
	}
	// Stairs join each floor's corridor to the next.
	for (k, bottom, top) in stair_nodes.clone() {
		if k == 0 {
			continue; // buried: nobody uses the ground-floor stairs
		}
		let here = corridor_ends.iter().find(|c| c.0 == k).unwrap().1;
		let above = corridor_ends.iter().find(|c| c.0 == k + 1).unwrap().1;
		ext.link(here, bottom);
		ext.link(top, above);
	}
	ext
}
