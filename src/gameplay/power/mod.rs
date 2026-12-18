//! The generator. The building's mains is dead until the generator in the basement's
//! boiler room is cranked back to life, a minigame that's played while the world
//! carries on, the guard included. Once it runs: the lights, the lift and the
//! security panel all come back.
//!
//! * `logic`   pure state machines for the four minigames, and every difficulty knob
//! * `spawn`   where the boxes are, and building them
//! * `systems` using a box, input, noise, the world's reaction, the `--power-test` bot
//! * `ui`      the panel on screen
//!
//! Co-op: each box is a `Shared::Power(i)` in the story's shared-world channel, so
//! whoever finishes a box finishes it for everyone (the puzzle itself is played
//! locally by whoever opened it).

use bevy::prelude::*;

use crate::world::MapChoice;

pub mod logic;
pub mod spawn;
mod systems;
mod ui;

use logic::Mini;

pub struct PowerPlugin;

impl Plugin for PowerPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<PowerState>()
			.add_systems(
				Update,
				(
					spawn::spawn,
					systems::use_box,
					systems::drive.after(crate::interact::interact),
					systems::effects,
					systems::gate_panel,
					systems::generator_sound,
					ui::panel
				)
					.chain()
					.run_if(resource_equals(MapChoice::Abandoned))
			)
			.add_systems(
				Update,
				systems::power_test
					.before(systems::drive)
					.run_if(|| std::env::args().any(|a| a == "--power-test"))
			);
	}
}

/// A power box in the world.
#[derive(Component)]
pub struct PowerBox(pub usize);

/// The dead lamp's red glow, put out when the box comes on.
#[derive(Component)]
pub struct RedGlow(pub usize);

/// A minigame in progress.
pub struct Session {
	pub box_i:   usize,
	pub mini:    Mini,
	/// Seconds since you opened the panel.
	pub t:       f32,
	pub fails:   u32,
	/// 0..1: how close the guard is.
	pub guard:   f32,
	/// He has eyes on you.
	pub seen:    bool,
	/// Seconds left of the red failure flash.
	pub flash:   f32,
	/// The last switch pressed and for how long it lights: (slot, seconds, was it right).
	pub pressed: Option<(usize, f32, bool)>,
	/// Mouse held (the tuning dial).
	pub hold:    bool
}

#[derive(Resource, Default)]
pub struct PowerState {
	/// Which boxes are on.
	pub on:      Vec<bool>,
	pub session: Option<Session>,
	/// The boxes whose lights have been put on.
	lit:         Vec<bool>,
	lamps:       Vec<Handle<StandardMaterial>>,
	/// Attempts so far, so a retry plays a different puzzle.
	attempts:    u64,
	seed:        u64
}

impl PowerState {
	fn reset(
		&mut self,
		n: usize
	) {
		self.on = vec![false; n];
		self.lit = vec![false; n];
		self.lamps.clear();
		self.session = None;
		self.attempts = 0;
		self.seed = systems::world_seed();
	}

	pub fn count(&self) -> usize {
		self.on.iter().filter(|b| **b).count()
	}

	pub fn total(&self) -> usize {
		self.on.len()
	}

	pub fn stage(&self) -> logic::Stage {
		logic::stage(self.count(), self.total())
	}
}
