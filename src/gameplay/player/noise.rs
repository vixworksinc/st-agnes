//! Smooth value noise for the hand-held camera.

use bevy::prelude::*;

/// Smooth 1-D value noise, -1..1.
fn vnoise(
	t: f32,
	seed: f32
) -> f32 {
	let h = |i: f32| ((i * 127.1 + seed * 311.7).sin() * 43758.545).fract() * 2.0 - 1.0;
	let (i, f) = (t.floor(), t.fract());
	let u = f * f * (3.0 - 2.0 * f);
	h(i) + (h(i + 1.0) - h(i)) * u
}

/// Two octaves of it.
pub(super) fn wobble(
	t: f32,
	seed: f32
) -> f32 {
	vnoise(t, seed) * 0.7 + vnoise(t * 2.3 + 5.1, seed + 9.0) * 0.3
}

/// The hand that never quite holds still: (yaw, pitch, roll, position) at time `tt`.
pub(super) fn hand_wobble(
	tt: f32,
	shake: f32
) -> (f32, f32, f32, Vec3) {
	let hand_yaw = wobble(tt * 0.35, 1.0) * 0.0045 * shake + wobble(tt * 2.6, 7.0) * 0.0009 * shake;
	let hand_pitch = wobble(tt * 0.3, 2.0) * 0.004 * shake + wobble(tt * 2.9, 8.0) * 0.0008 * shake;
	let hand_roll = wobble(tt * 0.25, 3.0) * 0.006 * shake;
	let hand_pos = Vec3::new(wobble(tt * 0.4, 4.0), wobble(tt * 0.45, 5.0), wobble(tt * 0.38, 6.0)) * 0.004 * shake;
	(hand_yaw, hand_pitch, hand_roll, hand_pos)
}
