//! A homage to "Slender: The Eight Pages": an easter egg. Eight scrawled pages are
//! hidden around the grounds, inside the hospital and in the backrooms; the more you
//! take, the nearer something tall and faceless in a black suit comes.
//!
//! * `logic`: his rules (pure, tested): he never moves while you look at him (camera
//!   frustum plus line of sight past the colliders); each time you look away he is
//!   closer; more pages mean shorter, longer hops; static and sound by nearness.
//! * `pages`: the eight crayon pages, drawn pixel by pixel from a seed (tested), and
//!   the reader overlay behind the `PageReader` trait (swap `Reader` for a richer one,
//!   e.g. the readables screen, when it exists).
//! * `spawn`: the figure (primitives under a joint rig) and the page spots, found by
//!   ray casts at the real walls.
//! * `audio`: drone, ringing, heartbeat, static and a paper rustle, all synthesised.
//! * `systems`: taking pages (E), the stalker, the static and sound, the corner
//!   counter, the jumpscare.
//! * `test`: `--slender-test`.
//!
//! Rules of the egg: he is out only after the first page, after the first three
//! minutes of a run, outside the backrooms, and never while the guard is near or
//! hunting, the guard has you, the endgame has started (all files taken, the fall) or
//! the `Truce` resource is set (the police scenes may set it). He is rare and optional
//! and takes nothing away from the main story: if he reaches you it is the normal
//! "caught" ending with the screamer. With all eight pages he blinks in and out around
//! you for 20 seconds (he cannot catch you then), vanishes, and "true" appears.
//!
//! Co-op: local per player, like the wardens and Siren Head. Each machine builds its
//! own pages and its own tall man, who follows only the local player; nothing is sent
//! over the net.

pub mod audio;
pub mod logic;
pub mod pages;
pub mod spawn;
mod systems;
mod test;

use bevy::prelude::*;
pub use logic::PAGES;

use crate::world::MapChoice;

pub struct SlenderPlugin;

impl Plugin for SlenderPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Slender>()
			.init_resource::<Truce>()
			.init_resource::<pages::Reader>()
			.add_message::<Take>()
			.add_systems(Startup, systems::setup.run_if(crate::world::haunted))
			.add_systems(
				Update,
				(
					systems::place_pages.run_if(resource_equals(MapChoice::Abandoned)),
					systems::aim.after(crate::interact::interact),
					systems::take,
					systems::reader,
					// (At the school it's the Gentleman who comes: maps/school/tallman.rs.)
					(systems::think, systems::body, systems::pose, systems::feel)
						.chain()
						.run_if(resource_equals(MapChoice::Abandoned)),
					systems::counter
				)
					.chain()
					.run_if(crate::world::haunted)
			);
		if std::env::args().any(|a| a == "--slender-test") {
			app.add_systems(Update, test::run.run_if(resource_equals(MapChoice::Abandoned)));
		}
	}
}

/// While set, he stays away (the police and endgame scenes can set it).
#[derive(Resource, Default)]
pub struct Truce(pub bool);

/// Take page `n` (sent by E on a page, or by the test script).
#[derive(Message)]
pub struct Take(pub usize);

#[derive(Resource)]
pub struct Slender {
	pub got:      [bool; PAGES],
	pub brain:    logic::Brain,
	/// Where he stands, if he is out.
	pub pos:      Option<Vec3>,
	pub yaw:      f32,
	/// Whether the player is looking at him.
	pub observed: bool,
	/// Whether the last chase has happened.
	pub done:     bool,
	/// Seconds the corner counter has left.
	pub counter:  f32,
	/// Seconds before he may try placing himself again after a failed try.
	pub cooldown: f32,
	/// The run clock last frame (a drop means a restart).
	pub last_run: f32,
	/// The test script poses him by hand.
	pub hold:     bool
}

impl Default for Slender {
	fn default() -> Self {
		Slender {
			got:      [false; PAGES],
			brain:    logic::Brain::new(0x7A11),
			pos:      None,
			yaw:      0.0,
			observed: false,
			done:     false,
			counter:  0.0,
			cooldown: 0.0,
			last_run: 0.0,
			hold:     false
		}
	}
}

impl Slender {
	pub fn count(&self) -> usize {
		self.got.iter().filter(|g| **g).count()
	}

	/// Back to a fresh run (pages are put back by `systems::think`).
	pub fn reset(&mut self) {
		*self = Slender::default();
	}
}
