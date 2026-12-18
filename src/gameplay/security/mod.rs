//! Security: CCTV cameras on the upper floors, the security office on floor 2
//! where you can shut them all down, and the vents low in the corridor walls
//! you can crawl into to get out of the guard's sight.
//!
//! A camera pans back and forth. Stay in its view for about a second and it
//! trips: its light goes red, it beeps, and the guard heads straight for where
//! you were standing. The minimap (minimap.rs) shows each camera's view cone.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

use crate::{
	guard::Guard,
	interact::{Action, InteractState, Interactable},
	maps::extension::{Vent, CONTROL_ROOM, LEVEL},
	player::{Hide, Player, WorldCamera},
	story::{Noise, Outcome, Story, StoryAction, Subtitles},
	textures::Rng,
	world::{Aabb, Colliders, MapChoice}
};

mod cameras;
mod control;
mod screens;
mod spawn;

use cameras::cameras;
use control::{control, vents};
use spawn::spawn;

pub struct SecurityPlugin;

impl Plugin for SecurityPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(
			Update,
			(
				spawn,
				screens::film.after(cameras),
				(cameras, control, vents.after(crate::interact::interact)).run_if(resource_exists::<Security>)
			)
				.run_if(resource_equals(MapChoice::Abandoned))
		);
	}
}

/// The vents, registered by the map.
#[derive(Resource, Default, Clone)]
pub struct Vents(pub Vec<Vent>);

pub struct Cam {
	/// The lens.
	pub pos:      Vec3,
	/// Which storey (0 = ground).
	pub floor:    usize,
	/// Where it's pointing now.
	pub yaw:      f32,
	base_yaw:     f32,
	sweep:        f32,
	phase:        f32,
	pitch:        f32,
	pub range:    f32,
	pub half_fov: f32,
	/// 0..1: how close it is to tripping.
	pub meter:    f32,
	/// Seconds left of being tripped (light red, won't trip again).
	pub tripped:  f32,
	head:         Entity,
	led:          Handle<StandardMaterial>
}

#[derive(Resource)]
pub struct Security {
	pub cams:    Vec<Cam>,
	pub powered: bool,
	screens:     Vec<screens::Screen>,
	dead:        Handle<StandardMaterial>,
	panel:       Option<Entity>,
	buttons:     Handle<StandardMaterial>,
	glow:        Option<Entity>,
	told_office: bool
}

/// (lens position, facing yaw, pan either side, range) for floor k.
fn camera_spots(k: usize) -> Vec<(Vec3, f32, f32, f32)> {
	let y = k as f32 * LEVEL + 3.75;
	let mut v = Vec::new();
	// The wing corridor, from one end or the other.
	if k % 2 == 1 {
		v.push((Vec3::new(-51.7, y, -0.9), -FRAC_PI_2, 0.28, 17.0));
	} else {
		v.push((Vec3::new(-12.6, y, 0.9), FRAC_PI_2, 0.28, 17.0));
	}
	// A corner of the open hall.
	v.push(match k {
		1 => (Vec3::new(11.6, y, 7.6), FRAC_PI_4, 0.6, 17.0),
		2 => (Vec3::new(11.6, y, -7.6), 3.0 * FRAC_PI_4, 0.6, 17.0),
		_ => (Vec3::new(-11.6, y, -7.6), -3.0 * FRAC_PI_4, 0.6, 17.0)
	});
	v
}

fn forward(yaw: f32) -> Vec3 {
	Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}
