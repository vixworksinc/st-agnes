//! The ending. With every file on your phone, if he gets his hands on you,
//! there's no fight: he drives you back into the lift doors, they give, and you
//! go down the shaft. A long fall into black, a thud. You come to on your back
//! in the lift car, under the hole you tore through its roof, and crawl out
//! through the doors you prised open at the start - onto the ground floor, into
//! red and blue light beaming in through the windows. Then the tape ends.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{light::NotShadowCaster, light::VolumetricLight, prelude::*, camera::visibility::RenderLayers};

use crate::{
	guard::{Guard, Mode},
	maps::extension::{FLOORS, LEVEL},
	player::{Player, WorldCamera},
	story::{Noise, Outcome, Story, Subtitles},
	viewmodel::VmCamera,
	world::{Aabb, Colliders}
};

mod death;
mod debug;
mod fall;
mod logic;
mod scene;

use death::{fall_death, team_fall};
pub use debug::falldeath_test;
use debug::test;
use fall::fall;
use logic::{beat, black, look_from, smooth, Script};
pub use scene::police;
use scene::{broken_roof, flash};

pub struct EndingPlugin;

impl Plugin for EndingPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Update, track_files)
			.add_systems(
				PostUpdate,
				fall.before(bevy::transform::TransformSystems::Propagate)
			)
			.add_systems(Update, flash)
			.add_systems(PostUpdate, fall_death)
			.add_systems(Update, team_fall)
			.add_systems(
				Update,
				falldeath_test.run_if(|| std::env::args().any(|a| a == "--falldeath-test"))
			)
			.add_systems(Update, test.run_if(|| std::env::args().any(|a| a == "--fall-test")));
	}
}

/// Noise radii the audio plays as the landing thud and the distant siren.
pub const THUD: f32 = 49.0;
pub const SIREN: f32 = 49.5;

/// The lift shaft's landing doors, in the wall between the wing and the hall.
const DOOR_X: f32 = -12.0;
const DOOR_Z: f32 = 2.6;
/// Lying in the car, under the hole.
const CAR_X: f32 = -14.3;
const HOLE: Vec3 = Vec3::new(-13.6, 2.5, 2.6);

fn track_files(
	archives: Res<crate::archives::Archives>,
	mut story: ResMut<Story>
) {
	// (There's no shaft to go down at the school.)
	let done = archives.all_done() && !crate::world::pages() && !crate::journey::on();
	if story.all_files != done {
		story.all_files = done;
	}
	if std::env::args().any(|a| a == "--fall-test") {
		story.all_files = true;
	}
}

/// The lift car's roof panels (built in extension.rs): swapped for a torn one when you come through it.
#[derive(Component)]
pub struct CarRoof;

#[derive(Component)]
struct Police(f32);
