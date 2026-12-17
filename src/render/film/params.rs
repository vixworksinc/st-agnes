//! The film camera and the eye, as plain numbers: what the lens, sensor and
//! eyes are set to, how the eye adapts, and how all of that becomes the
//! uniform the pass reads. No ECS plumbing here, so it is unit-testable.

use bevy::{
	math::Vec4,
	prelude::{Component, Resource},
	render::{extract_component::ExtractComponent, render_resource::ShaderType}
};

// ---- the camera ---------------------------------------------------------------

/// How the display turns numbers into light. The surface is encoded with the
/// piecewise sRGB curve; for a monitor that is really a pure power curve the
/// picture is pre-corrected so the light that comes out is right.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GammaMode {
	#[default]
	Srgb,
	G22,
	G24
}

impl GammaMode {
	pub const ALL: [GammaMode; 3] = [GammaMode::Srgb, GammaMode::G22, GammaMode::G24];

	/// The display's power curve; 0 means piecewise sRGB (no correction).
	pub fn exponent(self) -> f32 {
		match self {
			GammaMode::Srgb => 0.0,
			GammaMode::G22 => 2.2,
			GammaMode::G24 => 2.4
		}
	}

	pub fn from_index(i: u8) -> Self {
		Self::ALL[(i as usize).min(2)]
	}

	pub fn label(self) -> &'static str {
		match self {
			GammaMode::Srgb => "sRGB",
			GammaMode::G22 => "2.2",
			GammaMode::G24 => "2.4"
		}
	}
}

/// A real camera's settings, on the world camera.
#[derive(Component, Clone, Debug)]
pub struct FilmCamera {
	pub aperture_f_stop:      f32,
	/// Degrees; 180 is the film standard. Sets the motion-blur length, and the
	/// exposure time in physical mode.
	pub shutter_angle:        f32,
	pub sensor_iso:           f32,
	pub focal_length_mm:      f32,
	/// Let the focal length set the field of view (otherwise the Field of view
	/// setting does, and the focal length follows it).
	pub lens_sets_fov:        bool,
	pub sensor_width_mm:      f32,
	/// Where the focus plane is (autofocus moves it).
	pub focus_distance_m:     f32,
	pub lens_distortion_k1:   f32,
	/// Display-space grain, 0 none.
	pub film_grain_intensity: f32,
	pub white_balance_kelvin: f32,
	pub vignette_intensity:   f32,
	/// Fraction of the image height the red and blue fringes sit apart at the corners.
	pub chromatic_aberration: f32,
	pub lens_flare_intensity: f32,
	/// Fixed EV100, instead of whatever the map set.
	pub exposure_override:    Option<f32>,
	/// Exposure from aperture, shutter and ISO (otherwise those leave exposure alone).
	pub physical_exposure:    bool,
	pub gamma:                GammaMode,
	/// Brightness calibration: 1 is neutral.
	pub gamma_calibration:    f32
}

impl Default for FilmCamera {
	fn default() -> Self {
		Self {
			aperture_f_stop:      2.0,
			shutter_angle:        180.0,
			sensor_iso:           800.0,
			focal_length_mm:      20.0,
			lens_sets_fov:        false,
			sensor_width_mm:      24.9,
			focus_distance_m:     10.0,
			lens_distortion_k1:   0.0,
			film_grain_intensity: 0.05,
			white_balance_kelvin: REFERENCE_KELVIN,
			vignette_intensity:   0.45,
			chromatic_aberration: 0.0016,
			lens_flare_intensity: 0.35,
			exposure_override:    None,
			physical_exposure:    false,
			gamma:                GammaMode::Srgb,
			gamma_calibration:    1.0
		}
	}
}

pub const REFERENCE_KELVIN: f32 = 6500.0;
/// Frame rate the shutter angle is measured against.
pub const FILM_FPS: f32 = 24.0;

/// Horizontal field of view, in radians.
pub fn horizontal_fov(
	sensor_width_mm: f32,
	focal_length_mm: f32
) -> f32 {
	2.0 * (sensor_width_mm / (2.0 * focal_length_mm.max(0.01))).atan()
}

/// The focal length that gives this horizontal field of view.
pub fn focal_length_for(
	sensor_width_mm: f32,
	hfov: f32
) -> f32 {
	sensor_width_mm / (2.0 * (hfov * 0.5).tan().max(1e-4))
}

/// Horizontal to vertical field of view.
pub fn vfov_from_hfov(
	hfov: f32,
	aspect: f32
) -> f32 {
	2.0 * ((hfov * 0.5).tan() / aspect).atan()
}

/// Vertical to horizontal field of view.
pub fn hfov_from_vfov(
	vfov: f32,
	aspect: f32
) -> f32 {
	2.0 * ((vfov * 0.5).tan() * aspect).atan()
}

/// Exposure time for a shutter angle at the film frame rate.
pub fn exposure_time(shutter_angle: f32) -> f32 {
	(shutter_angle / 360.0).max(1e-4) / FILM_FPS
}

/// EV at ISO 100 for an aperture, exposure time and ISO.
pub fn ev100_for(
	f_stop: f32,
	seconds: f32,
	iso: f32
) -> f32 {
	(f_stop * f_stop / seconds).log2() - (iso / 100.0).log2()
}

/// How long the motion blur is, relative to the usual 180 degrees.
pub fn blur_scale(shutter_angle: f32) -> f32 {
	(shutter_angle / 180.0).clamp(0.0, 4.0)
}

/// Autofocus, one frame: slide toward the target in log distance, quick to
/// settle, a little lag when it has to travel far.
pub fn focus_step(
	now: f32,
	target: f32,
	dt: f32
) -> f32 {
	let k = 1.0 - (-dt * 4.0).exp();
	let (n, t) = (now.max(0.1).ln(), target.max(0.1).ln());
	(n + (t - n) * k).exp()
}

/// Colour temperature to linear RGB (Tanner Helland's fit), 1000..40000 K.
pub fn kelvin_to_rgb(kelvin: f32) -> [f32; 3] {
	let t = kelvin.clamp(1000.0, 40000.0) / 100.0;
	let r = if t <= 66.0 {
		255.0
	} else {
		329.698727446 * (t - 60.0).powf(-0.1332047592)
	};
	let g = if t <= 66.0 {
		99.4708025861 * t.ln() - 161.1195681661
	} else {
		288.1221695283 * (t - 60.0).powf(-0.0755148492)
	};
	let b = if t >= 66.0 {
		255.0
	} else if t <= 19.0 {
		0.0
	} else {
		138.5177312231 * (t - 10.0).ln() - 305.0447927307
	};
	let c = |v: f32| (v.clamp(0.0, 255.0) / 255.0).powf(2.2);
	[c(r), c(g), c(b)]
}

/// The gain that makes light of this colour temperature come out neutral,
/// relative to the 6500 K reference, keeping brightness the same.
pub fn white_balance_gain(kelvin: f32) -> [f32; 3] {
	let (l, r) = (kelvin_to_rgb(kelvin), kelvin_to_rgb(REFERENCE_KELVIN));
	let raw = [r[0] / l[0].max(1e-3), r[1] / l[1].max(1e-3), r[2] / l[2].max(1e-3)];
	let y = |g: [f32; 3]| 0.2126 * g[0] + 0.7152 * g[1] + 0.0722 * g[2];
	let norm = y(raw).max(1e-3);
	[raw[0] / norm, raw[1] / norm, raw[2] / norm]
}

// ---- the eye ------------------------------------------------------------------

/// The eye: what it has adapted to, and how fast that moves.
#[derive(Component, Clone, Debug)]
pub struct EyeAdaptation {
	/// log10 cd/m2 the eye is adapted to.
	pub current_adaptation: f32,
	/// Seconds (game time) to lose dark adaptation, going into light: fast.
	pub light_tau:          f32,
	/// Seconds (game time) to gain it, going into the dark: slow.
	pub dark_tau:           f32,
	/// Game time runs the eye faster than a real one, or it would take minutes.
	pub time_scale:         f32,
	/// How hard night vision shows, 0..1.
	pub strength:           f32,
	/// Radial gain at the edge of the view in the dark (rods live out there).
	pub peripheral_gain:    f32,
	/// The blind spot where there are no rods; off unless asked for.
	pub foveal_mask:        bool
}

impl Default for EyeAdaptation {
	fn default() -> Self {
		Self {
			current_adaptation: -1.0,
			light_tau:          0.6,
			dark_tau:           9.0,
			time_scale:         1.0,
			strength:           0.85,
			peripheral_gain:    0.12,
			foveal_mask:        false
		}
	}
}

/// Below this (log10 cd/m2) vision is all rods; above `PHOTOPIC_FROM` all cones.
pub const SCOTOPIC_UNTIL: f32 = -2.3;
pub const PHOTOPIC_FROM: f32 = 0.5;
/// What the eye settles at with the torch on: well into cone vision.
pub const TORCH_ADAPT: f32 = 0.7;

/// The light the eye settles on from the camera's exposure alone: a lower
/// EV100 is a brighter scene.
pub fn metered_adaptation(ev100: f32) -> f32 {
	// 100 cd/m2 at EV 10 (the 12.5 calibration), then the night is much dimmer
	// than the number says: pulled down so a lit room sits near mesopic.
	(0.125 * 2f32.powf(ev100)).log10() - 3.0
}

/// What the eye is heading for: the metered light, but the torch overrides it.
pub fn adaptation_target(
	ev100: f32,
	flashlight: bool
) -> f32 {
	let metered = metered_adaptation(ev100);
	if flashlight {
		metered.max(TORCH_ADAPT)
	} else {
		metered
	}
}

/// One frame of adapting: fast toward light, slow toward dark.
pub fn adapt_step(
	eye: &EyeAdaptation,
	target: f32,
	dt: f32
) -> f32 {
	let tau = if target > eye.current_adaptation {
		eye.light_tau
	} else {
		eye.dark_tau
	};
	let k = 1.0 - (-dt * eye.time_scale / tau.max(1e-3)).exp();
	eye.current_adaptation + (target - eye.current_adaptation) * k
}

fn smoothstep(
	a: f32,
	b: f32,
	x: f32
) -> f32 {
	let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

/// 0 photopic (cones, colour) .. 1 scotopic (rods), continuous in log luminance.
pub fn scotopic_weight(log_luminance: f32) -> f32 {
	1.0 - smoothstep(SCOTOPIC_UNTIL, PHOTOPIC_FROM, log_luminance)
}

/// The dark-adapted eye is more sensitive: a gain on the picture, up to about 1.5x.
pub fn sensitivity_gain(log_luminance: f32) -> f32 {
	1.0 + 0.5 * scotopic_weight(log_luminance)
}

// ---- the uniform --------------------------------------------------------------

// (encase's derive leaves unused size-check functions behind.)
#[allow(dead_code)]
mod uniform {
	use super::*;

	/// Everything the pass reads, packed in vec4s.
	#[derive(Component, Clone, Copy, Default, Debug, PartialEq, ExtractComponent, ShaderType)]
	pub struct FilmUniform {
		/// time, aspect, vhs strength, glitch 0..1
		pub a:   Vec4,
		/// grain, iso grain scale, chromatic aberration, flare
		pub b:   Vec4,
		/// vignette, lens k1, sensitivity gain, brightness exponent (1/calibration)
		pub c:   Vec4,
		/// white balance gain rgb, display gamma exponent (0 = sRGB)
		pub wb:  Vec4,
		/// adaptation log10, eye strength, foveal mask, peripheral gain
		pub eye: Vec4
	}
}
pub use uniform::FilmUniform;

/// What the player has chosen (settings), as multipliers on the camera's own values.
#[derive(Resource, Clone, Debug)]
pub struct UserLook {
	pub grain:      f32,
	pub chromatic:  f32,
	pub gamma:      GammaMode,
	pub brightness: f32,
	pub foveal:     bool
}

impl Default for UserLook {
	fn default() -> Self {
		Self {
			grain:      1.0,
			chromatic:  1.0,
			gamma:      GammaMode::Srgb,
			brightness: 1.0,
			foveal:     false
		}
	}
}

/// Grain gets stronger with ISO: noise goes with the square root of the gain.
pub fn iso_grain_scale(iso: f32) -> f32 {
	(iso / 400.0).max(0.05).sqrt()
}

/// Pack camera, eye and user choices into the pass's uniform.
pub fn derive_uniform(
	film: &FilmCamera,
	eye: &EyeAdaptation,
	user: &UserLook,
	time: f32,
	aspect: f32,
	vhs: f32,
	glitch: f32
) -> FilmUniform {
	let wb = white_balance_gain(film.white_balance_kelvin);
	let mode = if user.gamma != GammaMode::Srgb {
		user.gamma
	} else {
		film.gamma
	};
	FilmUniform {
		a:   Vec4::new(time, aspect, vhs, glitch.clamp(0.0, 1.0)),
		b:   Vec4::new(
			film.film_grain_intensity * user.grain,
			iso_grain_scale(film.sensor_iso),
			film.chromatic_aberration * user.chromatic,
			film.lens_flare_intensity
		),
		c:   Vec4::new(
			film.vignette_intensity,
			film.lens_distortion_k1,
			sensitivity_gain(eye.current_adaptation).powf(eye.strength),
			1.0 / (film.gamma_calibration * user.brightness).clamp(0.3, 3.0)
		),
		wb:  Vec4::new(wb[0], wb[1], wb[2], mode.exponent()),
		eye: Vec4::new(
			eye.current_adaptation,
			eye.strength,
			if eye.foveal_mask || user.foveal { 1.0 } else { 0.0 },
			eye.peripheral_gain
		)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn fov_round_trips() {
		let f = focal_length_for(24.9, 1.6);
		assert!((horizontal_fov(24.9, f) - 1.6).abs() < 1e-4);
		// 36 mm sensor, 18 mm lens is 90 degrees.
		assert!((horizontal_fov(36.0, 18.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
	}

	#[test]
	fn hfov_and_vfov_round_trip() {
		let v = 1.1;
		assert!((vfov_from_hfov(hfov_from_vfov(v, 1.78), 1.78) - v).abs() < 1e-5);
	}

	#[test]
	fn vfov_to_hfov_widens() {
		let v = 1.0f32;
		assert!(hfov_from_vfov(v, 16.0 / 9.0) > v);
		assert!((hfov_from_vfov(v, 1.0) - v).abs() < 1e-5);
	}

	#[test]
	fn physical_exposure_matches_the_sunny_16_rule() {
		// f/16 at 1/ISO seconds is EV 15 at ISO 100.
		assert!((ev100_for(16.0, 1.0 / 100.0, 100.0) - 14.64).abs() < 0.05);
		// Doubling ISO lowers the EV100 needed by a stop.
		let a = ev100_for(2.0, 1.0 / 48.0, 100.0);
		let b = ev100_for(2.0, 1.0 / 48.0, 200.0);
		assert!((a - b - 1.0).abs() < 1e-4);
		assert!((exposure_time(180.0) - 1.0 / 48.0).abs() < 1e-6);
	}

	#[test]
	fn blur_is_proportional_to_the_angle() {
		assert_eq!(blur_scale(180.0), 1.0);
		assert_eq!(blur_scale(90.0), 0.5);
		assert_eq!(blur_scale(0.0), 0.0);
	}

	#[test]
	fn autofocus_converges_and_never_overshoots() {
		let mut f = 1.0;
		for _ in 0..600 {
			f = focus_step(f, 30.0, 1.0 / 60.0);
			assert!(f <= 30.0 + 1e-3);
		}
		assert!((f - 30.0).abs() < 0.05);
	}

	#[test]
	fn reference_white_balance_is_neutral() {
		let g = white_balance_gain(REFERENCE_KELVIN);
		for c in g {
			assert!((c - 1.0).abs() < 1e-3, "{g:?}");
		}
	}

	#[test]
	fn warm_light_is_corrected_toward_blue() {
		let g = white_balance_gain(3200.0);
		assert!(g[2] > g[0], "{g:?}");
		let y = 0.2126 * g[0] + 0.7152 * g[1] + 0.0722 * g[2];
		assert!((y - 1.0).abs() < 1e-4);
	}

	#[test]
	fn vision_goes_from_cones_to_rods_continuously() {
		assert_eq!(scotopic_weight(2.0), 0.0);
		assert_eq!(scotopic_weight(-5.0), 1.0);
		let mut last = 1.0;
		let mut l = -4.0;
		while l < 2.0 {
			let w = scotopic_weight(l);
			assert!(w <= last + 1e-6, "not monotonic at {l}");
			assert!((last - w) < 0.05, "jump at {l}");
			last = w;
			l += 0.01;
		}
	}

	#[test]
	fn the_eye_loses_dark_adaptation_faster_than_it_gains_it() {
		let eye = EyeAdaptation {
			current_adaptation: -2.0,
			..default_eye()
		};
		let up = adapt_step(&eye, 0.7, 1.0) - eye.current_adaptation;
		let eye2 = EyeAdaptation {
			current_adaptation: 0.7,
			..default_eye()
		};
		let down = eye2.current_adaptation - adapt_step(&eye2, -2.0, 1.0);
		assert!(up > 0.0 && down > 0.0);
		// Same distance would be 2.7 either way; going up moves much more per second.
		assert!(up / 2.7 > 3.0 * down / 2.7);
	}

	fn default_eye() -> EyeAdaptation {
		EyeAdaptation::default()
	}

	#[test]
	fn adaptation_settles_on_the_target() {
		let mut eye = EyeAdaptation::default();
		for _ in 0..6000 {
			eye.current_adaptation = adapt_step(&eye, -1.5, 1.0 / 60.0);
		}
		assert!((eye.current_adaptation + 1.5).abs() < 0.01);
	}

	#[test]
	fn the_torch_overrides_the_metering() {
		assert!(adaptation_target(9.7, true) > adaptation_target(9.7, false));
		assert!(adaptation_target(9.7, true) >= TORCH_ADAPT);
		// A brighter scene (lower EV) is metered brighter.
		assert!(metered_adaptation(6.0) < metered_adaptation(11.0));
	}

	#[test]
	fn gamma_presets() {
		assert_eq!(GammaMode::Srgb.exponent(), 0.0);
		assert_eq!(GammaMode::from_index(1), GammaMode::G22);
		assert_eq!(GammaMode::from_index(99), GammaMode::G24);
	}

	#[test]
	fn uniform_carries_the_choices() {
		let film = FilmCamera::default();
		let eye = EyeAdaptation::default();
		let user = UserLook {
			grain: 0.0,
			foveal: true,
			gamma: GammaMode::G22,
			brightness: 2.0,
			..default()
		};
		let u = derive_uniform(&film, &eye, &user, 3.0, 2.0, 1.0, 5.0);
		assert_eq!(u.a.w, 1.0);
		assert_eq!(u.b.x, 0.0);
		assert_eq!(u.eye.z, 1.0);
		assert_eq!(u.wb.w, 2.2);
		assert!((u.c.w - 0.5).abs() < 1e-6);
	}

	fn default<T: Default>() -> T {
		T::default()
	}
}
