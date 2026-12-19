//! Sky, exposure and atmosphere: the night over the clearing.

use bevy::{post_process::bloom::Bloom, pbr::DistanceFog, pbr::FogFalloff, light::VolumetricFog, prelude::*, camera::Exposure};

use crate::{player::WorldCamera, render::darkness};

/// Night sky, exposure, bloom and the thin haze over the clearing.
pub(super) fn setup_sky(
	commands: &mut Commands,
	cam: &Query<Entity, With<WorldCamera>>
) {
	// ---- sky, exposure, atmosphere -------------------------------------------
	commands.insert_resource(ClearColor(Color::srgb(0.01, 0.012, 0.02)));
	// Night: only a little blue skylight. Indoors it's dark without a torch.
	// Out in the woods you get 40 m from the walls and no further.
	crate::player::WORLD_LIMIT.store(40f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
	commands.insert_resource(GlobalAmbientLight {
		color: darkness::AMBIENT_COLOR,
		brightness: darkness::AMBIENT_INDOORS,
		..default()
	});
	if let Ok(cam) = cam.single() {
		commands.entity(cam).insert((
			Exposure { ev100: 9.7 },
			Bloom {
				intensity: 0.06,
				// Only real highlights bloom: a wall the torch lights up mustn't fog the cone.
				prefilter: bevy::post_process::bloom::BloomPrefilter {
					threshold:          2.0,
					threshold_softness: 0.5
				},
				..Bloom::NATURAL
			},
			// Thin blue night haze over the clearing.
			DistanceFog {
				color:                      Color::srgba(0.008, 0.011, 0.018, 1.0),
				// No sun glow in the fog: it ignores walls and shines through the building.
				directional_light_color:    Color::NONE,
				directional_light_exponent: 30.0,
				falloff:                    FogFalloff::Exponential { density: 0.0035 }
			},
			VolumetricFog {
				ambient_intensity: 0.0,
				step_count: 80,
				jitter: 0.6,
				..default()
			}
		));
	}
}
