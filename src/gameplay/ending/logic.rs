//! Pure helpers for the fall script: easing, beats and looking.

use bevy::prelude::*;

use crate::story::Story;

#[derive(Default)]
pub(super) struct Script {
	pub(super) floor_y: f32,
	pub(super) beats:   u32
}

/// Black, by how much: kept up through the story's own fade overlay.
pub(super) fn black(
	story: &mut Story,
	dt: f32,
	a: f32
) {
	story.fade = story.fade.max(a.clamp(0.0, 1.0) * 0.35 + dt);
}

/// A beat fires once, when its time comes.
pub(super) fn beat(
	sc: &mut Script,
	t: f32,
	n: u32,
	at: f32
) -> bool {
	if t >= at && sc.beats & (1 << n) == 0 {
		sc.beats |= 1 << n;
		true
	} else {
		false
	}
}

pub(super) fn smooth(t: f32) -> f32 {
	let t = t.clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

pub(super) fn look_from(
	eye: Vec3,
	at: Vec3
) -> (f32, f32) {
	let d = (at - eye).normalize_or_zero();
	(f32::atan2(-d.x, -d.z), d.y.asin())
}
