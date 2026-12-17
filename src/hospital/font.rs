//! Block letters made of little bars, for the hospital's signs.

use bevy::prelude::*;

use super::logic::FONT;
use crate::world::Builder;

/// Block letters made of little bars, on a wall facing `-Z` (read from the north).
/// `fate(i)` per letter: None to leave it out, or Some(tilt in radians) — a
/// letter hanging off one fixing.
pub(super) fn letters(
	b: &mut Builder,
	text: &str,
	centre: Vec3,
	px: f32,
	depth: f32,
	mat: &Handle<StandardMaterial>,
	fate: &dyn Fn(usize) -> Option<f32>
) {
	let n = text.chars().count() as f32;
	let width = (n * 6.0 - 1.0) * px;
	// Seen from the north, reading left to right runs toward -X.
	let left = centre.x + width / 2.0;
	for (i, ch) in text.chars().enumerate() {
		let Some(glyph) = FONT.iter().find(|(c, _)| *c == ch).map(|(_, g)| g) else {
			continue;
		};
		let Some(tilt) = fate(i) else { continue };
		let lx = left - i as f32 * 6.0 * px;
		// The letter hangs from its top-left fixing.
		let pivot = Vec3::new(lx, centre.y + 3.5 * px, centre.z);
		let rot = Quat::from_rotation_z(tilt);
		for (row, line) in glyph.iter().enumerate() {
			let cells: Vec<bool> = line.chars().map(|c| c == '#').collect();
			let mut c = 0;
			while c < cells.len() {
				if !cells[c] {
					c += 1;
					continue;
				}
				let start = c;
				while c < cells.len() && cells[c] {
					c += 1;
				}
				let run = (c - start) as f32;
				let local = Vec3::new(-(start as f32 + run / 2.0) * px, -(row as f32 + 0.5) * px, 0.0);
				let at = pivot + rot * local;
				b.deco(
					Cuboid::new(run * px, px, depth).into(),
					mat,
					Transform::from_translation(at).with_rotation(rot)
				);
			}
		}
	}
}
