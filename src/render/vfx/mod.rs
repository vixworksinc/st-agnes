//! World-space atmosphere effects: pooled particles (plaster flecks, drizzle,
//! fireflies, breath), the flashlight's volumetric shaft, soft hotspot and
//! dying battery, strip-light sync points, and low fog banks over the floor.
//! `params` is the pure logic; `systems` the Bevy side.

mod params;
mod systems;

use bevy::prelude::*;
pub use params::Quality;

pub struct VfxPlugin;

impl Plugin for VfxPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		let q = Quality::from_env();
		app.insert_resource(VfxQuality(q));
		if q == Quality::Off {
			return;
		}
		app.init_resource::<systems::StripSync>()
			.init_resource::<systems::Active>()
			.insert_resource(systems::TorchCharge::new())
			.add_systems(
				Update,
				(
					systems::spawn_pool,
					systems::count_active,
					systems::move_motes,
					// No breath puffs: the puff was a solid ball floating in front of your face.
					systems::strip_sync,
					systems::fog_banks
				)
					.chain()
			)
			// After the item system sets the beam's strength for the frame.
			.add_systems(PostUpdate, systems::torch.before(TransformSystem::TransformPropagate));
	}
}

/// How much of the world-space effects run. No settings row: set `VFX=off|low|high`.
#[derive(Resource, Clone, Copy)]
pub struct VfxQuality(pub Quality);
