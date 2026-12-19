//! The story: you're an urban explorer. Get into the abandoned building without
//! using its alarmed door, photograph every room, and get out without the
//! security guard calling the police.
//!
//! 1. Start outside. The building is locked up; the door is alarmed.
//! 2. Search around the back: an axe hangs in the shed.
//! 3. Break a window with it and climb in (the noise draws the guard).
//! 4. Photograph every room (Q), staying out of the guard's sight.
//! 5. Get back outside.

use bevy::prelude::*;

use crate::{
	hud::{Face, DIM, TEXT},
	player::Player,
	world::{Aabb, Colliders, MapChoice},
	Controls
};

mod actions;
mod elevator;
mod scenes;
pub mod ui;

use actions::{actions, check_end, door_trap};
use elevator::elevator;
use scenes::{edge_of_woods, intro, look_at, restart, stairs_blocked, subtitles};
use ui::{objective_ui, opening_ui, setup_ui};

pub struct StoryPlugin;

impl Plugin for StoryPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_message::<StoryAction>()
			.add_message::<Noise>()
			.init_resource::<Story>()
			.init_resource::<Windows>()
			.init_resource::<Detection>()
			.init_resource::<StoryProps>()
			.init_resource::<RoomList>()
			.init_resource::<Subtitles>()
			.add_systems(Startup, setup_ui)
			.add_systems(
				Update,
				(
					actions,
					door_trap,
					check_end,
					objective_ui,
					restart,
					subtitles,
					look_at,
					opening_ui
				)
					.run_if(crate::world::haunted)
			)
			.add_systems(
				Update,
				(intro, elevator, stairs_blocked, edge_of_woods).run_if(resource_equals(MapChoice::Abandoned))
			);
	}
}

/// The changes to the building that everyone in a co-op game shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shared {
	Window(usize),
	LiftDoors,
	Hatch,
	CamerasOff,
	Shed,
	/// A power box that's been switched on (power/).
	Power(usize),
	/// How far the endgame has got (1 police outside, 2 back door open): see endgame/.
	Endgame(u8),
	/// The light put on in the room at the top (severed/).
	TopLights,
	/// One of the school's pages.
	Page(usize)
}

impl StoryAction {
	/// The action itself, and whether a teammate did it (then: no axe needed, no
	/// swing, no subtitle, and it never moves you).
	pub fn split(&self) -> (StoryAction, bool) {
		match self {
			StoryAction::Teammate(s) => (
				match s {
					Shared::Window(i) => StoryAction::BreakWindow(*i),
					Shared::LiftDoors => StoryAction::LiftDoors,
					Shared::Hatch => StoryAction::Hatch,
					Shared::CamerasOff => StoryAction::CamerasOff,
					Shared::Shed => StoryAction::OpenShed,
					Shared::Power(i) => StoryAction::Power(*i),
					Shared::Endgame(n) => StoryAction::Endgame(*n),
					Shared::TopLights => StoryAction::TopLights,
					Shared::Page(i) => StoryAction::Page(*i)
				},
				true
			),
			e => (e.clone(), false)
		}
	}
}

/// What an `Interactable` can ask the story to do.
#[derive(Message, Clone, Debug)]
pub enum StoryAction {
	TryDoor,
	OpenShed,
	TakeAxe,
	BreakWindow(usize),
	/// A filing cabinet: handled in archives.rs.
	Cabinet(usize),
	/// The lift car's roof hatch: open it, climb through, or drop back down.
	Hatch,
	/// The first-floor landing: down the ladder, or (from the ladder) out.
	ShaftLadder,
	/// The ground floor lift doors: shut until you know the stairs are gone.
	LiftDoors,
	/// The back door in the hall's east wall: the way out once the police are outside.
	BackDoor,
	/// The endgame has reached this step (from a teammate: see `Shared::Endgame`).
	Endgame(u8),
	/// The control panel in the security office: kill the cameras.
	CamerasOff,
	/// Crawl into (or out of) a vent: handled in security.rs.
	Vent(usize),
	/// A valve by a burst pipe: handled in hazards.rs.
	Valve(usize),
	/// A note: handled in lore.rs.
	Note(usize),
	/// Something to read (a catalogue index): handled in ui/readables.
	Readable(usize),
	/// A button of the lift: a floor (0 to 7), 8 open the doors, 9 close them (see `lift`).
	Lift(u8),
	/// A power box: handled in power/.
	Power(usize),
	/// The light switch on the floor above the top one: handled in severed/.
	TopLights,
	/// A page another player took at the school: handled in maps/school/tallman.rs.
	Page(usize),
	/// Something a teammate did on their machine (co-op), done here too.
	Teammate(Shared)
}

/// A loud sound somewhere: the guard comes to look.
#[derive(Message, Clone, Copy)]
pub struct Noise(pub Vec3, pub f32);

/// How long the guard has had eyes on you, in seconds. Three and he calls the police.
#[derive(Resource, Default)]
pub struct Detection {
	pub seconds: f32,
	pub seen:    bool
}
/// The meter: full, and the guard comes for you.
pub const DETECT_LIMIT: f32 = 1.6;

#[derive(PartialEq, Clone, Debug)]
pub enum Outcome {
	Playing,
	Caught(String),
	Escaped
}

/// The lift: car hatch and the ladder up the shaft (built in extension.rs).
#[derive(Resource)]
pub struct Elevator {
	pub hinge:         Entity,
	pub hatch_col:     usize,
	pub hatch_open:    bool,
	pub hatch_prompt:  Entity,
	pub ladder_prompt: Entity,
	/// The ground floor landing doors: the two leaves, their collider, the prompt.
	pub doors:         [Entity; 2],
	pub door_col:      usize,
	pub door_prompt:   Entity,
	pub doors_open:    bool,
	/// Where you land: in the car, on its roof, at the ladder's top, out on the landing.
	pub car_floor:     Vec3,
	pub roof:          Vec3,
	pub ladder_top:    Vec3,
	pub landing:       Vec3
}

/// Rooms to photograph: (name, area). The first match wins. Registered by the map.
#[derive(Resource, Default)]
pub struct RoomList(pub Vec<(String, Aabb)>);

/// The building's footprint (outer wall faces).
pub const BUILDING: (Vec2, Vec2) = (Vec2::new(-52.3, -8.3), Vec2::new(12.3, 8.3));

/// The same, for whichever level it is.
pub fn building() -> (Vec2, Vec2) {
	if crate::world::mall() {
		(BUILDING.0, Vec2::new(BUILDING.1.x, crate::maps::mall::plan::Z1 + 0.3))
	} else {
		BUILDING
	}
}

pub fn inside_building(p: Vec3) -> bool {
	let (a, b) = building();
	p.x > a.x && p.x < b.x && p.z > a.y && p.z < b.y
}

#[derive(Resource)]
pub struct Story {
	pub outcome:           Outcome,
	pub has_axe:           bool,
	pub shed_open:         bool,
	pub windows_broken:    usize,
	pub been_inside:       bool,
	/// Seconds since the run ended (for the end screen fade).
	pub ended:             f32,
	/// Seconds left of the camera-flash overlay.
	flash:                 f32,
	/// Axe swing animation, 1 → 0.
	pub swing:             f32,
	/// Seconds of the opening scene played (counts while the mouse is locked).
	pub intro_t:           f32,
	/// The opening scene is over: you tried the door (or went round the back anyway).
	pub intro_done:        bool,
	pub door_tries:        u32,
	/// Turn the camera toward a point for this many seconds (a scripted look).
	pub look:              Option<(Vec3, f32)>,
	/// A short fade to black and back (climbing through the hatch).
	pub fade:              f32,
	/// Caught by the guard himself (he tackled you), not by the alarm.
	pub tackled:           bool,
	/// Seconds into the run (for the end card).
	pub run_time:          f32,
	pub seen_ladder:       bool,
	/// Seen the caved-in staircase: only then will you bother with the lift.
	pub seen_caved_stairs: bool,
	/// He's on you and you're fighting him off (struggle.rs).
	pub struggle:          Option<crate::struggle::Struggle>,
	/// Times you've thrown him off this run.
	pub escapes:           u32,
	/// After the last file: the room it was in (leaving it springs the guard).
	pub ambush_room:       Option<Aabb>,
	/// Seconds since the guard jumped you on the way out.
	pub ambush:            Option<f32>,
	/// Every file is on your phone: if he catches you now, it's the shaft (ending.rs).
	pub all_files:         bool,
	/// Seconds into the fall down the lift shaft.
	pub fall:              Option<f32>,
	/// The run ended in the shaft and the police lights.
	pub fell:              bool,
	/// The police got you (the end card says ARRESTED).
	pub arrested:          bool
}

impl Default for Story {
	fn default() -> Self {
		Self {
			outcome:           Outcome::Playing,
			has_axe:           false,
			shed_open:         false,
			windows_broken:    0,
			been_inside:       false,
			ended:             0.0,
			flash:             0.0,
			swing:             0.0,
			intro_t:           0.0,
			intro_done:        false,
			door_tries:        0,
			look:              None,
			fade:              0.0,
			tackled:           false,
			run_time:          0.0,
			seen_ladder:       false,
			seen_caved_stairs: false,
			struggle:          None,
			escapes:           0,
			ambush_room:       None,
			ambush:            None,
			all_files:         false,
			fall:              None,
			fell:              false,
			arrested:          false
		}
	}
}

/// One breakable window: the glass, its collider and its prompt.
pub struct Pane {
	pub glass:    Entity,
	pub collider: usize,
	pub bounds:   Aabb,
	pub broken:   bool
}

#[derive(Resource, Default)]
pub struct Windows(pub Vec<Pane>);

/// Things the map registers for the story to move or hide.
#[derive(Resource, Default)]
pub struct StoryProps {
	pub door_trap:  Option<Aabb>,
	/// Shed door hinge, its collider index, and the prompt entity.
	pub shed_door:  Option<(Entity, usize)>,
	pub axe:        Option<Entity>,
	pub glass_mat:  Handle<StandardMaterial>,
	pub shard_mesh: Handle<Mesh>
}
/// Lines of the explorer's thoughts, shown one after another at the bottom.
#[derive(Resource, Default)]
pub struct Subtitles {
	queue: std::collections::VecDeque<(String, f32)>,
	/// Seconds the current line has been up.
	shown: f32
}

impl Subtitles {
	pub fn say(
		&mut self,
		line: &str,
		secs: f32
	) {
		self.queue.push_back((line.to_string(), secs));
	}
	pub fn clear(&mut self) {
		self.queue.clear();
		self.shown = 0.0;
	}
}
