//! How dark the night is. Every number that decides how much light the world has
//! without the torch lives here, so the darkness can be tuned in one place.
//!
//! Units: ambient is `AmbientLight::brightness` (cd/m2) and the moon is lux, both
//! seen through the camera's EV100 9.7 (about 1/1000), so 1.0 of ambient is roughly
//! 1 out of 255 on a pale wall.
//!
//! Nothing here is a visibility assist: the only things that lift the dark are the
//! lights placed in the world (strip lights, monitors, windows, torches, the beam).

use bevy::prelude::*;

use crate::{gameplay::backrooms, player::Player};

/// Ambient inside the building and its wing (almost none: the torch is the light).
pub const AMBIENT_INDOORS: f32 = 0.05;
/// And in the mall: the power's off, so only a touch more than the hospital (a big space,
/// with the moon coming in through the dome). With the power on it was 150.
pub const AMBIENT_MALL: f32 = if crate::maps::mall::POWER { 150.0 } else { 0.25 };
pub const AMBIENT_MALL_COLOR: Color = if crate::maps::mall::POWER { Color::srgb(1.0, 0.9, 0.78) } else { AMBIENT_COLOR };
/// Ambient outside: none. The moon is a directional light and the sky does not fill.
pub const AMBIENT_OUTDOORS: f32 = 0.0;
/// Ambient tint: faint blue, whatever little there is.
pub const AMBIENT_COLOR: Color = Color::srgb(0.55, 0.66, 1.0);
/// The moon's illuminance. It makes silhouettes and the window pools, not a lit night.
pub const MOON_LUX: f32 = 35.0;
/// The moon's colour.
pub const MOON_COLOR: Color = Color::srgb(0.6, 0.72, 1.0);
/// Scale on the fake moonlight bounce lights that sit in each window.
pub const WINDOW_BOUNCE: f32 = 0.02;
/// Scale on each backrooms style's ambient: the panels are the light there, not the air.
pub const AMBIENT_BACKROOMS_SCALE: f32 = 0.05;
/// Scale on the backrooms' panel lights (they still light their rooms, a bit less).
pub const BACKROOMS_PANEL_DIM: f32 = 0.6;
/// Strength of the reflection environment on the hand camera with the torch off and on.
pub const HAND_ENV_OFF: f32 = 0.6;
pub const HAND_ENV_ON: f32 = 14.0;
/// Fraction of the picture the eye loses just after bright light (flash blindness).
pub const DAZZLE_DIM: f32 = 0.5;
/// Log10 cd/m2 of adaptation above the steady level at which the dazzle is complete.
pub const DAZZLE_SPAN: f32 = 2.0;

/// The building and wing footprint on the ground plane (x min, x max, z min, z max).
const BUILDING: (f32, f32, f32, f32) = (-58.0, 14.0, -10.0, 10.0);

/// Ambient brightness for a position: the building gets `AMBIENT_INDOORS`.
pub fn ambient_at(p: Vec3) -> f32 {
	if crate::world::mall() {
		return if crate::story::inside_building(p) { AMBIENT_MALL } else { AMBIENT_OUTDOORS };
	}
	let (x0, x1, z0, z1) = BUILDING;
	if p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1 {
		AMBIENT_INDOORS
	} else {
		AMBIENT_OUTDOORS
	}
}

/// How much of the picture is left while the eye is `dazzle` (0..1) blinded.
pub fn dazzle_gain(dazzle: f32) -> f32 {
	1.0 - DAZZLE_DIM * dazzle.clamp(0.0, 1.0)
}

/// 0..1 blindness from the eye being adapted brighter than the light now is.
pub fn dazzle_from(
	current: f32,
	target: f32
) -> f32 {
	((current - target) / DAZZLE_SPAN).clamp(0.0, 1.0)
}

/// Keeps the ambient at the level of wherever the player stands (not in the yellow rooms).
pub fn follow_ambient(
	player: Res<Player>,
	mut ambient: ResMut<GlobalAmbientLight>
) {
	if backrooms::inside(player.pos) {
		return;
	}
	let want = ambient_at(player.pos);
	if (ambient.brightness - want).abs() > 1e-4 {
		ambient.brightness = want;
		ambient.color = if want == AMBIENT_MALL { AMBIENT_MALL_COLOR } else { AMBIENT_COLOR };
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_dark_is_darker_than_it_was() {
		assert!(AMBIENT_INDOORS <= 0.5 && AMBIENT_OUTDOORS <= AMBIENT_INDOORS);
		assert!(MOON_LUX < 400.0);
	}

	#[test]
	fn inside_and_outside_pick_their_ambient() {
		assert_eq!(ambient_at(Vec3::new(0.0, 1.0, 0.0)), AMBIENT_INDOORS);
		assert_eq!(ambient_at(Vec3::new(0.0, 1.0, -30.0)), AMBIENT_OUTDOORS);
	}

	#[test]
	fn dazzle_only_ever_dims() {
		assert_eq!(dazzle_gain(0.0), 1.0);
		assert!(dazzle_gain(1.0) < 1.0 && dazzle_gain(1.0) > 0.0);
		assert_eq!(dazzle_gain(9.0), dazzle_gain(1.0));
		// Adapted darker than the light: no dazzle, never a boost.
		assert_eq!(dazzle_from(-2.0, 0.5), 0.0);
		assert_eq!(dazzle_from(1.0, -3.0), 1.0);
	}
}
