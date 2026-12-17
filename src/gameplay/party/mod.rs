//! The party, and the trip. Two silly easter eggs that share one effect.
//!
//! * THE TRIP (mushrooms): three patches of glowing toadstools in the woods
//!   (`spawn::PATCHES`). Press E on one and you trip: the film pass warps and
//!   colours the picture (`render::film`, `TripLook`), coloured lights follow you,
//!   a mirror ball hangs wherever you look, hallucinated guards and Siren Head
//!   dance round you, the music warps and a heartbeat comes up. It eases in over
//!   about four seconds, holds for twenty, then wears off over about five
//!   seconds (dying, being caught, respawning, the menu or a new run clear it in two). A further
//!   patch while tripping does not stack but tops the hold back up. It never makes you safe: the
//!   guard is untouched and can still catch you; Esc pauses as ever.
//! * THE SECRET ENDING (the party): find the little mirror ball behind the shed
//!   (`spawn::BALL_SPOT`) and press E. The picture cuts to a dance floor far off the
//!   map: a spinning disco ball throwing coloured dots, lasers, smoke, confetti,
//!   balloons, a lit chequered floor, synthesised house music, and every guard and Siren
//!   Head dancing (hats on) round a table of cartoon "disco dust": they take turns to
//!   bend over it and go hyper. Hold E at the table to join in. Credits roll over it with a
//!   thanks-for-dancing line, then it fades and you wake where you were. It is not tied to
//!   the normal endings: it can only be started while playing, and gives the run back.
//! * "Reduce flashing" (settings, on by default) caps every full-screen pulse at a gentle
//!   rate and amplitude, in the trip and in the party.
//!
//! The real guard is simply held still while you are away (`Guard::held`) and let go after;
//! the wardens and Siren Head of the backrooms only run when you are on their level, which
//! the stage never is. The dancers are copies of the models.
//!
//! * `logic`: the trip curve (pure, tested). `dance`: beat clock, poses, formations (pure,
//!   tested). `music`: the synthesised track and one-shots (pure, tested).
//! * `spawn`, `systems`, `audio`: the ECS side. `test`: `--party-test`.

use bevy::prelude::*;

pub mod audio;
pub mod dance;
pub mod logic;
pub mod music;
mod spawn;
mod systems;
mod test;

use logic::Trip;

pub struct PartyPlugin;

/// Where the party ending is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flow {
	Idle,
	/// Fading to black (seconds in).
	GoingOut(f32),
	/// On the dance floor.
	Dancing,
	/// Fading out of the party (seconds in).
	GoingHome(f32),
	/// Back where you were, fading in (seconds in).
	Waking(f32)
}

/// Where you were before the party.
#[derive(Clone, Copy, Debug)]
pub struct Saved {
	pub pos:   Vec3,
	pub yaw:   f32,
	pub pitch: f32
}

#[derive(Resource)]
pub struct Party {
	pub trip:         Trip,
	pub flow:         Flow,
	/// Seconds since the party started (the credits' clock).
	pub t:            f32,
	/// Free-running clock the beat and the dancing read.
	pub clock:        f32,
	pub saved:        Option<Saved>,
	/// The main guard's `held` before the party.
	pub guard_held:   Option<bool>,
	pub reduce:       bool,
	/// 0 clear, 1 black.
	pub fade:         f32,
	/// The player's own hype (0..1), from the table.
	pub player_hyper: f32,
	pub hold:         f32,
	pub next_snort:   f32,
	pub turn:         usize,
	/// How long the party lasts (the credits).
	pub duration:     f32,
	pub stage_built:  bool
}

impl Default for Party {
	fn default() -> Self {
		Self {
			trip:         Trip::default(),
			flow:         Flow::Idle,
			t:            0.0,
			clock:        0.0,
			saved:        None,
			guard_held:   None,
			reduce:       true,
			fade:         0.0,
			player_hyper: 0.0,
			hold:         0.0,
			next_snort:   6.0,
			turn:         0,
			duration:     systems::PARTY_SECS,
			stage_built:  false
		}
	}
}

impl Party {
	pub fn partying(&self) -> bool {
		self.flow == Flow::Dancing
	}
}

/// The root of everything on the stage.
#[derive(Component)]
pub struct StageRoot;

impl Plugin for PartyPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Party>()
			.add_systems(Startup, (spawn::make_kit, audio::make_sounds))
			.add_plugins(systems::PartySystems)
			.add_systems(
				Update,
				test::run.run_if(|| std::env::args().any(|a| a == "--party-test"))
			);
	}
}
