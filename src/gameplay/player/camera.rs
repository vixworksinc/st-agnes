//! The world camera: spawning it, autofocus, the over-the-shoulder view and the shot script.

use super::*;

pub fn spawn_camera(mut commands: Commands) {
	let cam = commands
		.spawn((
			WorldCamera,
			Camera3d::default(),
			Camera {
				order: 0,
				..default()
			},
			bevy::camera::Hdr,
			Projection::from(PerspectiveProjection {
				fov: FOV_DEGREES.to_radians(),
				near: 0.05,
				far: 4000.0,
				..default()
			}),
			Transform::from_translation(SPAWN + Vec3::Y * 1.6),
			// Shadows: temporal anti-aliasing smooths the soft-shadow and ambient-occlusion
			// sampling noise over frames; ambient occlusion darkens corners, creases and
			// the ground right under things, where the sky's light can't reach.
			Msaa::Off,
			TemporalAntiAliasing::default(),
			// A real lens: autofocus on whatever is under the crosshair, the rest soft.
			DepthOfField {
				mode: DepthOfFieldMode::Bokeh,
				focal_distance: 10.0,
				sensor_height: 0.07,
				aperture_f_stops: 2.0,
				max_circle_of_confusion_diameter: 48.0,
				..default()
			},
			crate::film::film_bundle(),
			ShadowFilteringMethod::Temporal,
			ScreenSpaceAmbientOcclusion {
				quality_level:             ScreenSpaceAmbientOcclusionQualityLevel::High,
				constant_object_thickness: 0.4,
				..default()
			},
			// Reflections in wet floors, glass and polished metal: screen-space
			// reflections, which need the deferred renderer (see main.rs).
			bevy::core_pipeline::prepass::DepthPrepass,
			bevy::core_pipeline::prepass::DeferredPrepass
		))
		.id();
	if !std::env::args().any(|a| a == "--no-ssr") {
		commands.entity(cam).insert(bevy::pbr::ScreenSpaceReflections {
			// (0.16-0.19 had one cut-off, 0.25; 0.20 fades in and out: no fade-in, out just under it.)
			min_perceptual_roughness:  0.0..0.0,
			max_perceptual_roughness:  0.24..0.25,
			thickness:                      0.25,
			linear_steps:                   24,
			linear_march_exponent:          1.0,
			bisection_steps:                4,
			use_secant:                     true,
			..default()
		});
	}
}

/// Focus on what the crosshair is on, like a camera's autofocus: quick to
/// settle, a little lag when it has to travel far. (The film camera holds the
/// focus distance; the depth of field follows it.)
pub(super) fn autofocus(
	time: Res<Time>,
	cols: Res<Colliders>,
	guards: Query<&crate::guard::Guard>,
	mut cam: Query<(&GlobalTransform, &mut crate::film::FilmCamera), With<WorldCamera>>
) {
	let Ok((gt, mut film)) = cam.single_mut() else { return };
	let origin = gt.translation();
	let dir = gt.forward().as_vec3();
	let mut hit = 120.0f32;
	for c in &cols.0 {
		if let Some(t) = c.ray(origin, dir) {
			if t > 0.05 && t < hit {
				hit = t;
			}
		}
	}
	// People too: focus on the guard if he's what you're looking at.
	for g in &guards {
		// (He's 2.1 m to the cap, head pushed out in front of him.)
		let b = Aabb::new(g.pos - Vec3::new(0.35, 0.0, 0.35), g.pos + Vec3::new(0.35, 2.15, 0.35));
		if let Some(t) = b.ray(origin, dir) {
			hit = hit.min(t.max(0.05));
		}
	}
	// (A cutscene says where to focus, and the camera's moving: no lag.)
	if let Some(d) = crate::tv::focus() {
		film.focus_distance_m = d;
		return;
	}
	film.focus_distance_m =
		crate::film::params::focus_step(film.focus_distance_m, hit.clamp(0.1, 120.0), time.delta_secs());
}

/// --tp-shot: over the shoulder, then the pause menu over it (shots/tp.png, shots/tp_pause.png).
pub(super) fn tp_shot(
	mut commands: Commands,
	time: Res<Time>,
	mut p: ResMut<Player>,
	mut controls: ResMut<Controls>,
	mut story: ResMut<crate::story::Story>,
	mut n: Local<u32>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	if t > 5.0 {
		p.third_person = true;
		controls.locked = *n < 1;
	}
	for (k, at, name) in [(0, 8.0, "tp"), (1, 9.5, "tp_pause")] {
		if *n == k && t > at {
			*n += 1;
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!(
					"shots/{name}.png"
				)));
		}
	}
	if t > 11.0 {
		exit.write(AppExit::Success);
	}
}

/// F5: over the shoulder (your own body drawn), and back. Either way the camera
/// ends up where the player can see from: never inside or through a wall.
pub(super) fn third_person(
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	cols: Res<Colliders>,
	mut p: ResMut<Player>,
	mut cam: Query<(Entity, &mut Transform), With<WorldCamera>>,
	mut vm: Query<&mut bevy::camera::visibility::RenderLayers, (With<crate::viewmodel::VmCamera>, Without<WorldCamera>)>,
	mut commands: Commands,
	mut shown: Local<bool>
) {
	if controls.locked && keys.just_pressed(KeyCode::F5) {
		p.third_person = !p.third_person;
	}
	if *shown != p.third_person {
		*shown = p.third_person;
		let tp = p.third_person;
		if let Ok((e, _)) = cam.single() {
			if tp {
				commands
					.entity(e)
					.insert(bevy::camera::visibility::RenderLayers::from_layers(&[
						0,
						crate::body::BODY_LAYER
					]));
			} else {
				commands.entity(e).insert(bevy::camera::visibility::RenderLayers::layer(0));
			}
		}
		// (That camera also draws the HUD, the camcorder overlay and the menus: it stays
		// on, it just stops drawing your hands.)
		for mut l in &mut vm {
			*l = bevy::camera::visibility::RenderLayers::layer(if tp { 7 } else { crate::viewmodel::VM_LAYER });
		}
	}
	let Ok((_, mut t)) = cam.single_mut() else { return };
	if p.hide.is_some() || p.seat.is_some() {
		return;
	}
	// From the middle of the head, inside the player's own box, out to where the
	// camera wants to be: stop short of anything in the way.
	let head = p.pos + Vec3::Y * (p.height - EYE_BELOW_TOP);
	let want = if p.third_person {
		t.translation + t.rotation * Vec3::new(0.5, 0.3, 3.0)
	} else {
		t.translation
	};
	let off = want - head;
	let len = off.length();
	if len < 1e-4 {
		return;
	}
	let dir = off / len;
	let hit = cols
		.0
		.iter()
		.filter_map(|b| b.ray(head, dir))
		.filter(|d| *d >= 0.0)
		.fold(f32::MAX, f32::min);
	let keep = 0.12;
	t.translation = if hit < len + keep {
		head + dir * (hit - keep).max(0.0)
	} else {
		want
	};
}
