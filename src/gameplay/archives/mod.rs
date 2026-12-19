//! The archives: steel filing cabinets hidden in about one room in nine. Search
//! one (E) and its top drawer screeches open; take the file out (E) and it lies
//! open on top of the cabinet; photograph it with your phone (K, then click).
//!
//! Which rooms get a cabinet changes every run.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::{
	interact::{Action, Interactable},
	maps::extension::LEVEL,
	story::{Noise, RoomList, StoryAction, Subtitles},
	textures::Rng,
	world::{Aabb, Colliders, MapChoice}
};

mod page;
mod spawn;

pub use spawn::file_seed;
use spawn::spawn;

pub struct ArchivesPlugin;

impl Plugin for ArchivesPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Archives>().add_systems(
			Update,
			(spawn, act, slide).run_if(crate::world::haunted)
		);
	}
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FileState {
	/// Drawer shut.
	Closed,
	/// Drawer open, the file still in it.
	Open,
	/// Lying open on top of the cabinet.
	Out,
	/// On your phone.
	Photographed
}

pub struct Cabinet {
	#[allow(dead_code)]
	pub room:        String,
	pub state:       FileState,
	/// Where the open file lies, for the phone to aim at.
	pub file_pos:    Vec3,
	drawer:          Entity,
	/// The drawer's travel, 0 shut to 1 open.
	open:            f32,
	pub out_dir:     Vec3,
	/// Which way its drawers face, in the world.
	pub front:       Vec3,
	pub drawer_home: Vec3,
	file_in_drawer:  Entity,
	file_on_top:     Entity,
	prompt:          Entity
}

#[derive(Resource, Default)]
pub struct Archives {
	pub cabinets: Vec<Cabinet>,
	placed:       bool,
	first_drawer: bool
}

impl Archives {
	pub fn total(&self) -> usize {
		self.cabinets.len()
	}
	pub fn photographed(&self) -> usize {
		self.cabinets
			.iter()
			.filter(|c| c.state == FileState::Photographed)
			.count()
	}
	pub fn all_done(&self) -> bool {
		self.placed && self.cabinets.iter().all(|c| c.state == FileState::Photographed)
	}
	/// A file that's out and not yet photographed, if any.
	pub fn waiting(&self) -> Option<&Cabinet> {
		self.cabinets.iter().find(|c| c.state == FileState::Out)
	}
	pub fn open_drawer(&self) -> Option<&Cabinet> {
		self.cabinets.iter().find(|c| c.state == FileState::Open)
	}
	pub fn mark_photographed(
		&mut self,
		i: usize
	) {
		self.cabinets[i].state = FileState::Photographed;
	}
	/// A teammate photographed file `i` on their machine: it's done here too. The
	/// drawer stands open and empty, nothing left to take.
	pub fn photographed_elsewhere(
		&mut self,
		i: usize,
		commands: &mut Commands,
		vis: &mut Query<&mut Visibility>
	) {
		let Some(c) = self.cabinets.get_mut(i) else { return };
		if c.state == FileState::Photographed {
			return;
		}
		c.state = FileState::Photographed;
		for e in [c.file_in_drawer, c.file_on_top] {
			if let Ok(mut v) = vis.get_mut(e) {
				*v = Visibility::Hidden;
			}
		}
		if let Ok(mut ec) = commands.get_entity(c.prompt) {
			ec.remove::<crate::interact::Interactable>();
		}
	}
}

/// A drawer opening: the guard hears it wherever he is.
pub const DRAWER_NOISE: f32 = 61.0;

/// Rooms that never get a cabinet: open ruins, flooded, the way in.
/// How many files to photograph.
pub const FILES: usize = 6;

const SKIP: [&str; 4] = ["Roof collapse", "Flooded back room", "Main hall", "Entrance"];

/// E on a cabinet: open the drawer (loud), then take the file out.
#[allow(clippy::too_many_arguments)]
fn act(
	mut commands: Commands,
	mut events: MessageReader<StoryAction>,
	mut archives: ResMut<Archives>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<Subtitles>,
	mut vis: Query<&mut Visibility>,
	mut prompts: Query<&mut Interactable>
) {
	for ev in events.read() {
		let StoryAction::Cabinet(i) = ev else { continue };
		let first = archives.first_drawer;
		let others_done = archives
			.cabinets
			.iter()
			.enumerate()
			.all(|(j, c)| j == *i || c.state == FileState::Photographed);
		let Some(c) = archives.cabinets.get_mut(*i) else {
			continue;
		};
		let at = c.file_pos;
		match c.state {
			FileState::Closed => {
				// The top floor's cabinet is rusted shut: forcing it is loud, so it's the last one.
				let top = at.y > (crate::maps::extension::FLOORS - 1) as f32 * LEVEL - 0.6;
				if top && !others_done {
					subs.say(
						"Rusted shut. Forcing it would bring him running... get the other files first.",
						3.6
					);
					continue;
				}
				if top {
					subs.say(
						"Come on... come ON- got it. He heard that. He definitely heard that.",
						3.6
					);
				}
				c.state = FileState::Open;
				// Dry runners: it screeches, and he comes (guard/think.rs knows it by this).
				noise.write(Noise(at, DRAWER_NOISE));
				if let Ok(mut p) = prompts.get_mut(c.prompt) {
					p.prompt = "Take out the file".into();
				}
				if first {
					subs.say("Archive drawer. And the runners screech - he'll have heard that.", 3.4);
				}
				archives.first_drawer = false;
			}
			FileState::Open => {
				c.state = FileState::Out;
				noise.write(Noise(at, 3.0));
				if let Ok(mut v) = vis.get_mut(c.file_in_drawer) {
					*v = Visibility::Hidden;
				}
				if let Ok(mut v) = vis.get_mut(c.file_on_top) {
					*v = Visibility::Inherited;
				}
				commands.entity(c.prompt).remove::<Interactable>();
				subs.say("Got it. Now a photo of it.", 2.6);
			}
			_ => {}
		}
	}
}

/// Drawers slide out over a second.
fn slide(
	time: Res<Time>,
	mut archives: ResMut<Archives>,
	mut t: Query<&mut Transform>
) {
	for c in &mut archives.cabinets {
		let want = if c.state == FileState::Closed { 0.0 } else { 1.0 };
		if (c.open - want).abs() < 1e-3 {
			continue;
		}
		c.open = (c.open + (want - c.open).signum() * time.delta_secs() * 1.1).clamp(0.0, 1.0);
		let e = c.open * c.open * (3.0 - 2.0 * c.open);
		if let Ok(mut tr) = t.get_mut(c.drawer) {
			tr.translation = c.drawer_home + c.out_dir * 0.42 * e;
		}
	}
}
