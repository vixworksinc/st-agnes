//! Pure data and geometry for the hospital exterior: the block-letter font and
//! the random walk that lays out the car park's cracks. No ECS types.

use bevy::prelude::*;

use crate::textures::Rng;

pub(super) const FONT: &[(char, [&str; 7])] = &[
	('A', [" ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"]),
	('C', [" ####", "#    ", "#    ", "#    ", "#    ", "#    ", " ####"]),
	('E', ["#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####"]),
	('G', [" ####", "#    ", "#    ", "#  ##", "#   #", "#   #", " ####"]),
	('H', ["#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"]),
	('I', ["#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "#####"]),
	('L', ["#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####"]),
	('M', ["#   #", "## ##", "# # #", "# # #", "#   #", "#   #", "#   #"]),
	('N', ["#   #", "##  #", "# # #", "#  ##", "#   #", "#   #", "#   #"]),
	('O', [" ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### "]),
	('P', ["#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    "]),
	('R', ["#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #"]),
	('S', [" ####", "#    ", "#    ", " ### ", "    #", "    #", "#### "]),
	('T', ["#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  "]),
	('Y', ["#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  "]),
	('.', ["     ", "     ", "     ", "     ", "     ", "     ", "  #  "])
];

/// A crack: a random walk that narrows as it goes and sometimes forks.
pub(super) fn walk(
	out: &mut Vec<(Vec2, Vec2, f32)>,
	rng: &mut Rng,
	inside: &dyn Fn(Vec2) -> bool,
	mut p: Vec2,
	mut dir: f32,
	len: usize,
	w: f32,
	depth: u32
) {
	for i in 0..len {
		dir += rng.range(-0.45, 0.45);
		let step = rng.range(0.25, 0.6);
		let q = p + Vec2::new(dir.cos(), dir.sin()) * step;
		if !inside(q) {
			return;
		}
		let mid = (p + q) * 0.5;
		let ww = w * (1.0 - i as f32 / len as f32 * 0.7);
		let _ = mid;
		out.push((p, q, ww));
		if depth < 2 && rng.chance(0.08) {
			let side = if rng.chance(0.5) { 0.8 } else { -0.8 };
			walk(out, rng, inside, q, dir + side, len / 2, ww * 0.7, depth + 1);
		}
		p = q;
	}
}
