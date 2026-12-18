//! What you carry: the flashlight, your phone (its camera is how you get the
//! files) and a few homemade firecrackers. Scroll to switch, or 1 / 2 / 3; K
//! goes straight to the phone.
//!
//! Firecrackers: click to set one down where you stand, then once any are set,
//! G sets them all off. The bang carries through the building and the guard
//! goes to look - for a while. Use it to pull him away before you open a
//! drawer or break a window.
//!
//! Noise: walking (and crouching) is silent. Running, landing a jump, drawers,
//! breaking glass and bangs make noise; the guard hears roughly where it came
//! from, not where you are.

use bevy::{input::mouse::MouseWheel, prelude::*, render::view::RenderLayers};

use crate::{
	archives::{Archives, FileState},
	hud::{Face, DIM, TEXT},
	player::{Player, WorldCamera},
	story::{Noise, Outcome, Story, Subtitles},
	viewmodel::{Flashlight, VmCamera, VM_LAYER},
	world::{Colliders, MapChoice},
	Controls
};

mod effects;
mod held;
mod hud;
mod models;
mod usage;

use effects::{flight, fuses, lifetimes, others_bangs, others_throws};
use held::{animate, footsteps};
use hud::{hud, setup_hud};
use models::setup_models;
use usage::{switch, use_item};

pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Inventory>()
			.add_systems(Startup, setup_hud)
			.add_systems(
				Update,
				(
					setup_models,
					switch,
					use_item,
					(others_throws, others_bangs, flight),
					fuses,
					footsteps,
					animate,
					hud,
					lifetimes
				)
					.run_if(resource_equals(MapChoice::Abandoned))
			);
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
	Flashlight,
	Phone,
	Firecrackers
}

const ITEMS: [Item; 3] = [Item::Flashlight, Item::Phone, Item::Firecrackers];
const START_CRACKERS: u32 = 4;
/// How far a bang carries (the guard hears it across a floor or two).
const BANG_RADIUS: f32 = 48.0;

#[derive(Resource)]
pub struct Inventory {
	pub selected:   Item,
	pub crackers:   u32,
	pub placed:     Vec<Entity>,
	/// Bangs still to go off: (where, seconds to go).
	fuses:          Vec<(Vec3, f32)>,
	/// 0 = lowered, 1 = in hand: one value per item.
	raise:          [f32; 3],
	/// Seconds left of the "you made noise" marker.
	pub noise_mark: f32,
	/// Seconds left of the phone's shutter flash.
	pub shutter:    f32,
	models:         Option<(Entity, Entity)>
}

impl Default for Inventory {
	fn default() -> Self {
		Self {
			selected:   Item::Flashlight,
			crackers:   START_CRACKERS,
			placed:     Vec::new(),
			fuses:      Vec::new(),
			raise:      [1.0, 0.0, 0.0],
			noise_mark: 0.0,
			shutter:    0.0,
			models:     None
		}
	}
}

impl Inventory {
	/// How far the flashlight is in hand (the viewmodel lowers it when you switch).
	pub fn torch_raise(&self) -> f32 {
		self.raise[0]
	}
	fn phone_up(&self) -> bool {
		self.selected == Item::Phone && self.raise[1] > 0.95
	}
}

/// Throw one of yours from `from` at `vel` (a scripted moment: the lift's hatch).
/// False if you're out.
pub fn throw_scripted(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	inv: &mut Inventory,
	from: Vec3,
	vel: Vec3
) -> bool {
	if inv.crackers == 0 {
		return false;
	}
	inv.crackers -= 1;
	models::spawn_thrown(commands, meshes, mats, from, vel, false);
	true
}

fn slot(i: Item) -> usize {
	ITEMS.iter().position(|x| *x == i).unwrap()
}

#[derive(Component)]
struct PhoneModel;
#[derive(Component)]
struct CrackerModel;
#[derive(Component)]
struct Placed;

/// A lit firecracker in the air: falls, bounces, goes off when its fuse runs out.
#[derive(Component)]
struct Thrown {
	vel: Vec3
}

/// Someone else's firecracker, drawn here: the bang is theirs to make heard.
#[derive(Component)]
struct Echo;

const THROW_SPEED: f32 = 11.0;
const THROW_FUSE: f32 = 1.6;
#[derive(Component)]
struct Lifetime {
	left: f32,
	grow: f32,
	rise: f32
}
