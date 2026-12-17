//! The endgame: escape the police, and fall into the backrooms.
//!
//! 1. Photograph every file. Seven seconds later the police are outside: sirens, blue and
//!    red on the windows, four officers with torches (two by the cars in the car park, two
//!    pacing the front), a megaphone. The front is blocked and they arrest on contact if
//!    you are caught in the open. Objective: *Escape the police*.
//! 2. There is a service door in the hall's east wall, in the south-east corner past the
//!    barrels (`logic::back_door`, a sign marks it: `maps/abandoned/back_door.rs`). Open it
//!    and run east into the trees behind the building, 40 m, with the officers after you.
//! 3. At the edge of the woods the ground gives way and you fall into the backrooms (the
//!    long fall from `backrooms::transition`): the last act. Objective: find the green exit.
//! 4. The green exit lifts you out into the dawn; the credits roll.
//!
//! The easter egg still works in free roam (before the last file): stand against the edge of
//! the woods and the ground goes. In the police phase the edge holds you back, so the story
//! goes through the door; the story never needs the egg.
//!
//! Co-op: `Shared::Endgame(n)` goes over the net's shared-world channel (1: the police have
//! come, 2: the back door is open), so every player is in the same phase. The officers run
//! on each machine against its own player (like the backrooms' wardens), and falling,
//! landing and the way out are each player's own. The first player to surface ends THEIR run.
//!
//! * `logic`: phases, objectives, officer decisions (pure, tested).
//! * `systems`: the police, the door, the dawn.
//! * `test`: `--endgame-test`.

use bevy::prelude::*;

use crate::world::MapChoice;

pub mod logic;
mod systems;
mod test;

pub use logic::Phase;

/// Where the endgame is.
#[derive(Resource, Default)]
pub struct Endgame {
	pub phase:     Phase,
	/// Seconds in this phase.
	pub since:     f32,
	/// Seconds since the last file was photographed.
	pub files_t:   f32,
	/// The back door has been opened (by anyone).
	pub door_open: bool,
	/// The door's swing and collider have been applied.
	pub door_done: bool,
	/// The police know where you are (the door opened).
	pub alert:     bool,
	/// The police and their cars have been put up.
	pub spawned:   bool,
	/// Seconds of dawn.
	pub dawn_t:    f32,
	/// `--endgame-test`: pretend every file is photographed, and nobody arrests anyone.
	pub testing:   bool
}

/// The back door's hinge entity and its collider (named `back_door` in `east_wall.ron`).
#[derive(Resource)]
pub struct BackDoor {
	pub hinge: Entity,
	pub col:   usize
}

/// Everything the endgame puts up that goes away again (cars, officers, lights).
#[derive(Component)]
pub struct Prop;

pub struct EndgamePlugin;

impl Plugin for EndgamePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Endgame>().add_systems(
			Update,
			(
				systems::drive,
				systems::door,
				systems::police_up,
				systems::police,
				systems::car_lights,
				systems::megaphone,
				systems::dawn
			)
				.chain()
				.run_if(resource_equals(MapChoice::Abandoned))
		);
		if std::env::args().any(|a| a == "--endgame-test") {
			app.add_systems(Update, test::run.run_if(resource_equals(MapChoice::Abandoned)));
		}
	}
}
