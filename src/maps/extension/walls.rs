//! Wall and slab primitives the floors are assembled from.

use bevy::prelude::*;

use crate::world::{Builder, Mat};

/// A wall box given along-axis range `u`, thickness range `w` and height range.
pub(super) fn wbox(
	b: &mut Builder,
	along_x: bool,
	u: (f32, f32),
	w: (f32, f32),
	y: (f32, f32),
	m: &Mat
) {
	if u.1 - u.0 < 0.01 || y.1 - y.0 < 0.01 {
		return;
	}
	let (min, max) = if along_x {
		(Vec3::new(u.0, y.0, w.0), Vec3::new(u.1, y.1, w.1))
	} else {
		(Vec3::new(w.0, y.0, u.0), Vec3::new(w.1, y.1, u.1))
	};
	b.wall(min, max, m);
}

/// A wall from u0 to u1 with openings `holes` = (u_from, u_to, bottom, top), heights relative to y0.
#[allow(clippy::too_many_arguments)]
pub(super) fn holed_wall(
	b: &mut Builder,
	along_x: bool,
	u0: f32,
	u1: f32,
	w: (f32, f32),
	y0: f32,
	y1: f32,
	holes: &[(f32, f32, f32, f32)],
	mat: &dyn Fn(f32) -> Mat
) {
	let mut u = u0;
	let mut sorted: Vec<_> = holes.to_vec();
	sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
	for (h0, h1, bot, top) in sorted {
		let m = mat((h0 + h1) * 0.5);
		wbox(b, along_x, (u, h0), w, (y0, y1), &mat((u + h0) * 0.5));
		wbox(b, along_x, (h0, h1), w, (y0, y0 + bot), &m);
		wbox(b, along_x, (h0, h1), w, (y0 + top, y1), &m);
		u = h1;
	}
	wbox(b, along_x, (u, u1), w, (y0, y1), &mat((u + u1) * 0.5));
}

/// A slab with an optional rectangular hole (x0, z0, x1, z1).
pub(super) fn slab(
	b: &mut Builder,
	x: (f32, f32),
	z: (f32, f32),
	y: (f32, f32),
	hole: Option<(f32, f32, f32, f32)>,
	m: &Mat
) {
	match hole {
		None => {
			b.wall(Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1), m);
		}
		Some((hx0, hz0, hx1, hz1)) => {
			b.wall(Vec3::new(x.0, y.0, z.0), Vec3::new(hx0, y.1, z.1), m);
			b.wall(Vec3::new(hx1, y.0, z.0), Vec3::new(x.1, y.1, z.1), m);
			b.wall(Vec3::new(hx0, y.0, z.0), Vec3::new(hx1, y.1, hz0), m);
			b.wall(Vec3::new(hx0, y.0, hz1), Vec3::new(hx1, y.1, z.1), m);
		}
	}
}
