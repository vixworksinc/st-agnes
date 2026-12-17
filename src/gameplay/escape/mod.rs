//! Escape minigames: short, hard puzzles played while a guard is after you.
//!
//! * `machine`   the shared state machine: input, clock, mistakes, chase pressure
//! * `lock`      padlock, a four-digit code scrawled on a note nearby
//! * `wires`     fuse box, coloured wires to terminals that won't hold still
//! * `barricade` drag furniture into the gaps against a pounding door
//! * `hide`      a locker: breath meter against the sweep of his torch
//! * `vent`      screws backed out to a quickening rhythm
//! * `radio`     a drifting dial, one safe channel among decoys
//! * `spots`     where they are in the world (the wing corridor, and every backrooms level)
//! * `systems`   using a spot, input, the world's reaction, the `--escape-test` bot
//! * `ui`        the panel on screen
//!
//! The world carries on while one is open: the guard keeps coming (`guard_gap` in the
//! machine is his real distance in seconds), a mistake is noise that he can hear, and
//! losing one only jams that spot for a while. Winning dazes the nearest guards.
//! Co-op: each spot is played, and jams, locally.

use bevy::prelude::*;

use crate::world::MapChoice;

pub mod barricade;
pub mod hide;
pub mod lock;
mod machine;
pub mod radio;
mod spots;
mod systems;
mod ui;
pub mod vent;
pub mod wires;

pub use machine::{Input, Kind, Machine, Mini, Phase, Step, CALM_GAP, KINDS};
use spots::Spot;

pub struct EscapePlugin;

impl Plugin for EscapePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<EscapeState>()
			.add_systems(
				Update,
				(
					spots::spawn_main,
					spots::spawn_backrooms,
					systems::use_spot.after(crate::interact::interact),
					systems::drive,
					systems::lamps,
					ui::panel
				)
					.chain()
					.run_if(resource_equals(MapChoice::Abandoned))
			)
			.add_systems(
				Update,
				systems::escape_test
					.before(systems::drive)
					.run_if(|| std::env::args().any(|a| a == "--escape-test"))
			);
	}
}

/// A prop in the world that starts a minigame.
#[derive(Component)]
pub struct EscapeProp(#[allow(dead_code)] pub usize);

/// The little status lamp on a prop (red: jammed, amber: ready, green: done).
#[derive(Component)]
pub struct EscapeLamp(pub usize);

/// A minigame in progress.
pub struct Active {
	pub spot: usize,
	pub m:    Machine
}

#[derive(Resource, Default)]
pub struct EscapeState {
	pub spots:        Vec<Spot>,
	pub active:       Option<Active>,
	/// Which spots are solved, and until when (seconds of game time) each is jammed.
	pub done:         Vec<bool>,
	pub jammed:       Vec<f32>,
	/// Backrooms levels whose spots have been placed.
	pub placed:       Vec<usize>,
	pub attempts:     u64,
	pub seed:         u64,
	/// The last attempt's verdict, for the test bot: (spot, won).
	pub last:         Option<(usize, bool)>,
	/// The test bot's keys (replaces the keyboard when set).
	pub bot:          Option<Input>,
	/// Open this spot next frame (the test bot's E press).
	pub request:      Option<usize>,
	/// Pretend the guard is this many seconds away (the test bot).
	pub gap_override: Option<f32>
}
