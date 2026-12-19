//! Character customisation. The data model (`schema`, `validate`, `presets`,
//! `store`, `wire`), the skeleton measurements and IK maths (`skeleton`, `ik`) and
//! the camera maths (`camera`) are pure and tested; `figure` builds the meshes,
//! `screen` is the menu with its 3D preview.

use bevy::prelude::*;

pub mod camera;
pub(crate) mod ik;
pub mod layout;
pub mod presets;
pub(crate) mod schema;
pub mod skeleton;
pub mod store;
pub mod validate;
pub mod wire;

mod face;
mod figure;
mod gear;
mod screen;
mod widgets;

pub use figure::spawn_figure;
pub use schema::Appearance;
pub use screen::Customizer;

/// The player's own character: edited in the customiser, drawn on the local body,
/// sent to the others.
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Look(pub Appearance);

impl Look {
	pub fn dims(&self) -> skeleton::Dims {
		skeleton::Dims::from(&self.0)
	}
}

pub struct CustomizePlugin;

impl Plugin for CustomizePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.insert_resource(Look(store::load()));
		screen::plugin(app);
	}
}
