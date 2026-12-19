//! The picture's own camera and eyes: a real post-process pass on the world
//! camera (lens, film, the eye's night vision, and the VHS tape on top), driven
//! by a `FilmCamera` and an `EyeAdaptation` on that camera.
//!
//! - `params`: the numbers and the maths, no ECS (unit-tested).
//! - `pass`: the render-graph plumbing.
//! - `film.wgsl`: the pass itself.
//! - here: the systems that keep the camera, eye and uniform up to date.

pub mod frame;

use bevy::{
	core_pipeline::{dof::DepthOfField, motion_blur::MotionBlur},
	prelude::*,
	render::camera::Exposure
};

use crate::{player::WorldCamera, settings::Settings};

pub mod params;
mod pass;

pub use params::{EyeAdaptation, FilmCamera, FilmUniform, GammaMode, UserLook};

pub struct FilmPlugin;

/// The tape: how hard the VHS look is on (0 off, 1 on), and the interference
/// on top of it (0..1, the guard onto you, the tape ending).
#[derive(Resource, Default)]
pub struct Vhs {
	pub strength: f32,
	pub glitch:   f32
}

/// The psychedelic trip (gameplay/party): how hard it is on (0 off, 1 peak) and how
/// much flashing it may do (0 calm, 1 full). Written by the party plugin.
#[derive(Resource, Default)]
pub struct TripLook {
	pub strength: f32,
	pub flash:    f32
}

impl Plugin for FilmPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_plugins(pass::FilmPassPlugin)
			.add_systems(Startup, frame::bars)
			.add_systems(Update, frame::frame)
			.init_resource::<Vhs>()
			.init_resource::<TripLook>()
			.init_resource::<UserLook>()
			.add_systems(
				Update,
				(sync_user_look, sync_lens, apply_exposure, sync_motion_blur, update_eye).chain()
			)
			.add_systems(PostUpdate, drive.after(TransformSystem::TransformPropagate));
	}
}

/// The bundle that makes the world camera a film camera.
pub fn film_bundle() -> impl Bundle {
	// (The pass itself runs on the hand camera, last, over the world and the torch together,
	// so the tape's warp and wobble move both alike: `FilmUniform` is put on that one.)
	(FilmCamera::default(), EyeAdaptation::default())
}

fn sync_user_look(
	settings: Res<Settings>,
	mut look: ResMut<UserLook>
) {
	if !settings.is_changed() {
		return;
	}
	*look = UserLook {
		grain:      settings.grain,
		chromatic:  settings.chromatic,
		gamma:      GammaMode::from_index(settings.gamma),
		brightness: settings.brightness,
		foveal:     settings.foveal
	};
}

/// The lens follows the field-of-view setting, and the depth of field follows the lens.
fn sync_lens(
	mut cams: Query<(&mut FilmCamera, &mut Projection, Option<&mut DepthOfField>), With<WorldCamera>>,
	windows: Query<&Window>
) {
	let aspect = windows
		.iter()
		.next()
		.map(|w| w.width() / w.height().max(1.0))
		.unwrap_or(16.0 / 9.0);
	for (mut film, mut proj, dof) in &mut cams {
		if film.lens_sets_fov {
			let hfov = params::horizontal_fov(film.sensor_width_mm, film.focal_length_mm);
			if let Projection::Perspective(p) = &mut *proj {
				p.fov = params::vfov_from_hfov(hfov, aspect);
			}
		} else if let Projection::Perspective(p) = &*proj {
			let hfov = params::hfov_from_vfov(p.fov, aspect);
			let f = params::focal_length_for(film.sensor_width_mm, hfov);
			if (film.focal_length_mm - f).abs() > 1e-3 {
				film.focal_length_mm = f;
			}
		}
		if let Some(mut dof) = dof {
			if dof.focal_distance != film.focus_distance_m {
				dof.focal_distance = film.focus_distance_m;
			}
			if dof.aperture_f_stops != film.aperture_f_stop {
				dof.aperture_f_stops = film.aperture_f_stop;
			}
		}
	}
}

/// Exposure from the camera's settings, when they are asked to.
fn apply_exposure(mut cams: Query<(&FilmCamera, &mut Exposure)>) {
	for (film, mut exp) in &mut cams {
		let want = match (film.exposure_override, film.physical_exposure) {
			(Some(ev), _) => Some(ev),
			(None, true) => Some(params::ev100_for(
				film.aperture_f_stop,
				params::exposure_time(film.shutter_angle),
				film.sensor_iso
			)),
			_ => None
		};
		if let Some(ev) = want {
			if exp.ev100 != ev {
				exp.ev100 = ev;
			}
		}
	}
}

/// The motion blur's length comes from the shutter angle (the setting picks how many samples).
fn sync_motion_blur(mut cams: Query<(&FilmCamera, &mut MotionBlur)>) {
	for (film, mut blur) in &mut cams {
		let preset = match blur.samples {
			0..=2 => 0.25,
			3 => 0.5,
			_ => 1.0
		};
		let want = preset * params::blur_scale(film.shutter_angle);
		if (blur.shutter_angle - want).abs() > 1e-4 {
			blur.shutter_angle = want;
		}
	}
}

/// The eye: heads for what the exposure meters, with the torch overriding.
fn update_eye(
	time: Res<Time>,
	flashlight: Option<Res<crate::viewmodel::FlashlightState>>,
	look: Res<UserLook>,
	mut cams: Query<(&mut EyeAdaptation, &Exposure)>
) {
	let torch = flashlight.is_some_and(|f| f.on);
	for (mut eye, exp) in &mut cams {
		let target = params::adaptation_target(exp.ev100, torch);
		eye.current_adaptation = params::adapt_step(&eye, target, time.delta_secs());
		eye.dazzle = crate::render::darkness::dazzle_from(eye.current_adaptation, target);
		eye.foveal_mask = look.foveal;
	}
}

/// Pack it all into the pass's uniform.
fn drive(
	time: Res<Time>,
	vhs: Res<Vhs>,
	trip: Res<TripLook>,
	look: Res<UserLook>,
	windows: Query<&Window>,
	cams: Query<(&FilmCamera, &EyeAdaptation)>,
	mut out: Query<&mut FilmUniform, With<crate::gameplay::viewmodel::VmCamera>>
) {
	let aspect = windows
		.iter()
		.next()
		.map(|w| w.width() / w.height().max(1.0))
		.unwrap_or(16.0 / 9.0);
	let Some((film, eye)) = cams.iter().next() else { return };
	for mut u in &mut out {
		*u = params::derive_uniform(
			film,
			eye,
			&look,
			time.elapsed_secs_wrapped(),
			aspect,
			vhs.strength,
			vhs.glitch
		);
		u.trip = Vec4::new(trip.strength.clamp(0.0, 1.0), trip.flash.clamp(0.0, 1.0), 0.0, 0.0);
	}
}
