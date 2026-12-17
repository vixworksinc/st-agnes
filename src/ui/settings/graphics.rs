use super::*;

/// Graphics quality: the expensive parts of the picture, scaled down a step at a time.
/// Ultra is the full look; each step down trades some of it for frame rate.
#[allow(clippy::type_complexity)]
pub(super) fn graphics(
	mut commands: Commands,
	settings: Res<Settings>,
	mut shadow_map: Option<ResMut<bevy::pbr::DirectionalLightShadowMap>>,
	mut cams: Query<(Entity, Option<&mut bevy::pbr::VolumetricFog>), With<WorldCamera>>,
	suns: Query<Entity, With<DirectionalLight>>,
	new: Query<(), Or<(Added<WorldCamera>, Added<DirectionalLight>)>>,
	mut last: Local<Option<u8>>
) {
	if std::env::args().any(|a| a == "--shots") {
		return;
	}
	let q = settings.graphics;
	if *last == Some(q) && new.is_empty() {
		return;
	}
	*last = Some(q);
	use bevy::pbr::{
		ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel as Ao, ScreenSpaceReflections
	};
	let (map, cascades, far, ao, ssr, fog) = match q {
		0 => (1024, 2, 40.0, None, false, 24),
		1 => (2048, 3, 60.0, Some(Ao::Low), false, 40),
		2 => (4096, 4, 90.0, Some(Ao::Medium), true, 64),
		_ => (4096, 4, 90.0, Some(Ao::High), true, 80)
	};
	if let Some(m) = shadow_map.as_mut() {
		if m.size != map {
			m.size = map;
		}
	}
	for e in &suns {
		commands.entity(e).insert(
			bevy::pbr::CascadeShadowConfigBuilder {
				num_cascades:            cascades,
				minimum_distance:        0.1,
				first_cascade_far_bound: 6.0,
				maximum_distance:        far,
				overlap_proportion:      0.25
			}
			.build()
		);
	}
	let ssr = ssr && !std::env::args().any(|a| a == "--no-ssr");
	for (e, fog_c) in &mut cams {
		match ao {
			Some(quality_level) => {
				commands.entity(e).insert(ScreenSpaceAmbientOcclusion {
					quality_level,
					constant_object_thickness: 0.4
				});
			}
			None => {
				commands.entity(e).remove::<ScreenSpaceAmbientOcclusion>();
			}
		}
		if ssr {
			commands.entity(e).insert(ScreenSpaceReflections {
				perceptual_roughness_threshold: 0.25,
				thickness:                      0.25,
				linear_steps:                   24,
				linear_march_exponent:          1.0,
				bisection_steps:                4,
				use_secant:                     true
			});
		} else {
			commands.entity(e).remove::<ScreenSpaceReflections>();
		}
		if let Some(mut f) = fog_c {
			f.step_count = fog;
		}
	}
	info!("graphics: {}", QUALITY[q as usize]);
}
