//! The roof slab with its collapse, the debris that fell through, the columns and the rubble.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{
	logic::{COLLAPSE, H, HOLE_MAX, HOLE_MIN, OX0, OX1, OZ0, OZ1, ROOF},
	materials::Scene
};
use crate::{textures::Rng, world::Builder};

/// Roof slab with the collapse: jagged teeth and rebar around the hole.
pub(super) fn roof_slab(
	mut b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene { raw, rebar_m, .. } = scene;
	let ox0 = OX0;
	let ox1 = OX1;
	let oz0 = OZ0;
	let oz1 = OZ1;
	// ========================================================================
	// Roof slab with the collapse
	// ========================================================================
	let roof = |b: &mut Builder, min: Vec3, max: Vec3| {
		b.wall(min, max, &raw);
	};
	roof(&mut b, Vec3::new(ox0, H, oz0), Vec3::new(HOLE_MIN.x, H + ROOF, oz1));
	roof(&mut b, Vec3::new(HOLE_MAX.x, H, oz0), Vec3::new(ox1, H + ROOF, oz1));
	roof(
		&mut b,
		Vec3::new(HOLE_MIN.x, H, oz0),
		Vec3::new(HOLE_MAX.x, H + ROOF, HOLE_MIN.y)
	);
	roof(
		&mut b,
		Vec3::new(HOLE_MIN.x, H, HOLE_MAX.y),
		Vec3::new(HOLE_MAX.x, H + ROOF, oz1)
	);
	// Jagged teeth around the hole, with rebar poking out.
	for i in 0..44 {
		let side = i % 4;
		let f = rng.f();
		let (pos, inward) = match side {
			0 => (
				Vec3::new(HOLE_MIN.x.lerp(HOLE_MAX.x, f), H + ROOF / 2.0, HOLE_MIN.y),
				Vec3::Z
			),
			1 => (
				Vec3::new(HOLE_MIN.x.lerp(HOLE_MAX.x, f), H + ROOF / 2.0, HOLE_MAX.y),
				Vec3::NEG_Z
			),
			2 => (
				Vec3::new(HOLE_MIN.x, H + ROOF / 2.0, HOLE_MIN.y.lerp(HOLE_MAX.y, f)),
				Vec3::X
			),
			_ => (
				Vec3::new(HOLE_MAX.x, H + ROOF / 2.0, HOLE_MIN.y.lerp(HOLE_MAX.y, f)),
				Vec3::NEG_X
			)
		};
		let depth = rng.range(0.08, 0.5);
		let size = Vec3::new(rng.range(0.2, 0.6), ROOF * rng.range(0.5, 1.0), depth);
		let yaw = Quat::from_rotation_arc(Vec3::Z, inward);
		let droop = Quat::from_axis_angle(yaw * Vec3::X, rng.range(0.0, 0.35));
		b.piece(
			pos + inward * depth * 0.45 - Vec3::Y * depth * 0.1,
			size,
			droop * yaw,
			&raw,
			pos
		);
		if rng.chance(0.55) {
			let start = pos + Vec3::Y * rng.range(-0.1, 0.1);
			let len = rng.range(0.4, 1.4);
			let mid = start + inward * len * 0.5 - Vec3::Y * rng.range(0.05, 0.3);
			let end = mid + inward * len * 0.3 - Vec3::Y * rng.range(0.2, 0.9);
			b.polyline(&[start, mid, end], 0.007, &rebar_m);
		}
	}
	// Rebar mesh sagging across the hole.
	for i in 0..5 {
		let z = HOLE_MIN.y + 0.4 + i as f32 * 0.65;
		let sag = rng.range(0.3, 1.1);
		let pts: Vec<Vec3> = (0..=8)
			.map(|k| {
				let f = k as f32 / 8.0;
				let x = HOLE_MIN.x.lerp(HOLE_MAX.x, f);
				Vec3::new(x, H + 0.1 - sag * (f * PI).sin(), z + rng.range(-0.05, 0.05))
			})
			.collect();
		if i != 2 {
			b.polyline(&pts, 0.006, &rebar_m);
		} else {
			// One snapped bar dangling.
			b.polyline(&pts[..4], 0.006, &rebar_m);
			b.rod(pts[3], pts[3] + Vec3::new(0.1, -1.1, 0.2), 0.006, &rebar_m);
		}
	}
}

/// What fell through the hole: a hanging slab, a ramp slab and the broken column.
pub(super) fn collapse_debris(
	b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		raw,
		rubble_m,
		rebar_m,
		rocks,
		..
	} = scene;
	// A slab hanging off the east edge of the hole on its rebar.
	let hinge = Vec3::new(HOLE_MAX.x, H + 0.05, 2.8);
	let a: f32 = 1.05;
	let dir = Vec3::new(-a.cos(), -a.sin(), 0.0);
	b.piece(
		hinge + dir * 0.75,
		Vec3::new(1.5, 0.3, 1.9),
		Quat::from_rotation_z(a),
		&raw,
		hinge
	);
	for k in 0..6 {
		let z = 2.0 + k as f32 * 0.32;
		let p = Vec3::new(HOLE_MAX.x + 0.02, H + 0.12, z);
		b.polyline(
			&[
				p,
				p + Vec3::new(-0.1, -0.15, 0.0),
				p + dir * 0.25 + Vec3::new(0.0, -0.05, 0.0)
			],
			0.007,
			&rebar_m
		);
	}
	// A slab fallen on the rubble, forming a ramp.
	let (fs_x0, fs_x1, fs_z0, fs_z1, fs_h): (f32, f32, f32, f32, f32) = (-3.0, -0.4, 1.3, 3.3, 1.1);
	let fs_len = ((fs_z1 - fs_z0).powi(2) + fs_h * fs_h).sqrt();
	let fs_ang = (fs_h / (fs_z1 - fs_z0)).atan();
	b.piece(
		Vec3::new((fs_x0 + fs_x1) / 2.0, fs_h / 2.0 + 0.02, (fs_z0 + fs_z1) / 2.0),
		Vec3::new(fs_x1 - fs_x0, 0.3, fs_len + 0.2),
		Quat::from_rotation_x(-fs_ang) * Quat::from_rotation_y(0.0),
		&raw,
		Vec3::new(3.0, 0.0, 1.0)
	);
	b.slope_z(fs_x0, fs_x1, fs_z0, fs_z1, 0.0, fs_h + 0.15);
	// Broken column under the collapse, its top lying beside it.
	let col_c = Vec2::new(0.0, 3.5);
	b.wall(
		Vec3::new(col_c.x - 0.25, 0.0, col_c.y - 0.25),
		Vec3::new(col_c.x + 0.25, 1.25, col_c.y + 0.25),
		&raw
	);
	for _ in 0..6 {
		let c = Vec3::new(
			col_c.x + rng.range(-0.2, 0.2),
			1.25 + rng.range(0.0, 0.12),
			col_c.y + rng.range(-0.2, 0.2)
		);
		b.deco_rock(
			&rocks[rng.f() as usize % 8],
			&rubble_m,
			c,
			Vec3::new(rng.range(0.15, 0.3), rng.range(0.1, 0.25), rng.range(0.15, 0.3)),
			rng.rot()
		);
	}
	for (dx, dz) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
		let base = Vec3::new(col_c.x + dx, 1.0, col_c.y + dz);
		let top = base + Vec3::new(dx * rng.range(0.5, 2.5), rng.range(0.5, 1.1), dz * rng.range(0.5, 2.5));
		b.polyline(&[base, base + Vec3::Y * 0.4, top], 0.009, &rebar_m);
	}
	let fallen = Quat::from_rotation_y(0.7) * Quat::from_rotation_z(FRAC_PI_2);
	let fallen_c = Vec3::new(1.4, 0.25, 2.0);
	b.piece(
		fallen_c,
		Vec3::new(0.5, 2.6, 0.5),
		fallen,
		&raw,
		Vec3::new(9.0, 0.0, 0.0)
	);
	let axis = fallen * Vec3::Y;
	for k in -2..=2 {
		let p = fallen_c + axis * (k as f32 * 0.5);
		b.invisible(p - Vec3::new(0.28, 0.25, 0.28), p + Vec3::new(0.28, 0.27, 0.28));
	}
}

/// Concrete columns, spalled to show their bars.
pub(super) fn columns(
	b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene { raw, rebar_m, .. } = scene;
	// ========================================================================
	// Columns
	// ========================================================================
	for c in [
		Vec2::new(-6.0, 3.5),
		Vec2::new(6.0, 3.5),
		Vec2::new(-3.0, -4.5),
		Vec2::new(3.0, -4.5)
	] {
		b.wall(
			Vec3::new(c.x - 0.25, 0.0, c.y - 0.25),
			Vec3::new(c.x + 0.25, H, c.y + 0.25),
			&raw
		);
		// Spalled corners showing their bars.
		for _ in 0..2 {
			let (sx, sz) = (
				if rng.chance(0.5) { 1.0 } else { -1.0 },
				if rng.chance(0.5) { 1.0 } else { -1.0 }
			);
			let y0 = rng.range(0.1, 3.5);
			let p = Vec3::new(c.x + sx * 0.245, y0, c.y + sz * 0.245);
			b.rod(p, p + Vec3::Y * rng.range(0.2, 0.6), 0.009, &rebar_m);
		}
	}
}

/// Rubble across the floor.
pub(super) fn rubble(
	mut b: &mut Builder,
	mut rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		rubble_m,
		rebar_m,
		rocks,
		..
	} = scene;
	// ========================================================================
	// Rubble
	// ========================================================================
	let rubble = |b: &mut Builder, rng: &mut Rng, center: Vec2, radius: Vec2, count: usize, floor_y: f32| {
		for _ in 0..count {
			let a = rng.range(0.0, TAU);
			let r = rng.f().sqrt();
			let p = center + Vec2::new(a.cos() * radius.x, a.sin() * radius.y) * r;
			let size = 0.04 + 0.42 * rng.f().powi(3) * (1.2 - r);
			let scale = Vec3::new(
				size * rng.range(0.8, 1.6),
				size * rng.range(0.5, 1.0),
				size * rng.range(0.8, 1.6)
			);
			let pos = Vec3::new(p.x, floor_y + scale.y * 0.3, p.y);
			b.deco_rock(&rocks[(rng.f() * 8.0) as usize % 8], &rubble_m, pos, scale, rng.rot());
			if size > 0.2 {
				b.invisible(
					pos - scale * 0.4 - Vec3::Y * 0.2,
					pos + Vec3::new(scale.x * 0.4, scale.y * 0.35, scale.z * 0.4)
				);
			}
			if size > 0.15 && rng.chance(0.3) {
				let d = rng.rot() * Vec3::X;
				b.rod(pos, pos + d * rng.range(0.2, 0.6), 0.006, &rebar_m);
			}
		}
	};
	rubble(&mut b, &mut rng, COLLAPSE, Vec2::new(2.6, 2.2), 160, 0.0);
	rubble(&mut b, &mut rng, Vec2::new(-11.2, 2.0), Vec2::new(1.4, 2.2), 70, 0.0);
	rubble(&mut b, &mut rng, Vec2::new(-12.9, 2.0), Vec2::new(0.8, 2.0), 40, -0.02);
	rubble(&mut b, &mut rng, Vec2::new(4.3, 7.2), Vec2::new(1.4, 0.7), 45, 0.0);
	rubble(&mut b, &mut rng, Vec2::new(0.0, 0.0), Vec2::new(11.5, 7.5), 260, 0.0);
}
