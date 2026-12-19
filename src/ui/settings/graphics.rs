use super::*;

/// Shadow map sizes by tier: the sun's cascades and the spot/point light maps
/// (the flashlight beam uses the latter).
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowQuality {
	Low,
	Medium,
	High
}

impl ShadowQuality {
	pub fn sun_map(self) -> usize {
		match self {
			Self::Low => 1024,
			Self::Medium => 2048,
			Self::High => 4096
		}
	}

	pub fn light_map(self) -> usize {
		match self {
			Self::Low => 1024,
			Self::Medium => 1536,
			Self::High => 2048
		}
	}
}

/// Graphics quality: the expensive parts of the picture, scaled down a step at a time.
/// Ultra is the full look; each step down trades some of it for frame rate.
#[allow(clippy::type_complexity)]
pub(super) fn graphics(
	mut commands: Commands,
	settings: Res<Settings>,
	mut shadow_map: Option<ResMut<bevy::light::DirectionalLightShadowMap>>,
	mut light_map: Option<ResMut<bevy::light::PointLightShadowMap>>,
	mut tier: ResMut<ShadowQuality>,
	mut cams: Query<(Entity, Option<&mut bevy::light::VolumetricFog>), With<WorldCamera>>,
	new: Query<(), Added<WorldCamera>>,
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
	let (shadow, ao, ssr, fog) = match q {
		0 => (ShadowQuality::Low, None, false, 24),
		1 => (ShadowQuality::Medium, Some(Ao::Low), false, 40),
		2 => (ShadowQuality::High, Some(Ao::Medium), true, 64),
		_ => (ShadowQuality::High, Some(Ao::High), true, 80)
	};
	*tier = shadow;
	if let Some(m) = shadow_map.as_mut() {
		if m.size != shadow.sun_map() {
			m.size = shadow.sun_map();
		}
	}
	if let Some(m) = light_map.as_mut() {
		if m.size != shadow.light_map() {
			m.size = shadow.light_map();
		}
	}
	let ssr = ssr && !std::env::args().any(|a| a == "--no-ssr");
	for (e, fog_c) in &mut cams {
		match ao {
			Some(quality_level) => {
				commands.entity(e).insert(ScreenSpaceAmbientOcclusion {
					quality_level,
					constant_object_thickness: 0.4,
					..default()
				});
			}
			None => {
				commands.entity(e).remove::<ScreenSpaceAmbientOcclusion>();
			}
		}
		if ssr {
			commands.entity(e).insert(ScreenSpaceReflections {
				// (0.16-0.19 had one cut-off, 0.25; 0.20 fades in and out: no fade-in, out just under it.)
			min_perceptual_roughness:  0.0..0.0001,
			max_perceptual_roughness:  0.24..0.25,
				thickness:                      0.25,
				linear_steps:                   24,
				linear_march_exponent:          1.0,
				bisection_steps:                4,
				use_secant:                     true,
				..default()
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

/// How far the moon's shadows reach. Every frame they're drawn the whole wood is drawn
/// again for each ring of them, which out of doors is the dearest thing in the picture;
/// inside, all that's left of the moon is what comes in at the windows near you.
pub(super) fn moon_shadows(
	mut commands: Commands,
	settings: Res<Settings>,
	cams: Query<&Transform, With<WorldCamera>>,
	suns: Query<Entity, With<DirectionalLight>>,
	new: Query<(), Added<DirectionalLight>>,
	mut last: Local<Option<(u8, bool)>>
) {
	let Ok(cam) = cams.single() else { return };
	let now = (settings.graphics, crate::story::inside_building(cam.translation));
	if *last == Some(now) && new.is_empty() {
		return;
	}
	*last = Some(now);
	let (cascades, far) = match now {
		(0, true) => (1, 14.0),
		(_, true) => (2, 24.0),
		(0, false) => (2, 40.0),
		(1, false) => (2, 50.0),
		(_, false) => (3, 60.0)
	};
	for e in &suns {
		commands.entity(e).insert(
			bevy::light::CascadeShadowConfigBuilder {
				num_cascades:            cascades,
				minimum_distance:        0.1,
				first_cascade_far_bound: 6.0,
				maximum_distance:        far,
				overlap_proportion:      0.25
			}
			.build()
		);
	}
}
