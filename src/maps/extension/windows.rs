//! Window fillings and the broken slab edge.

use super::*;

/// Glass, boards or an empty frame in an upper window, with an invisible barrier so you can't fall out.
#[allow(clippy::too_many_arguments)]
pub(super) fn window_fill(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	along_x: bool,
	u: (f32, f32),
	wall: f32,
	y0: f32,
	y1: f32,
	barrier_only: bool
) {
	let outward = if wall > 0.0 { 1.0 } else { -1.0 };
	let (w0, w1) = if outward > 0.0 {
		(wall, wall + T)
	} else {
		(wall - T, wall)
	};
	let min = if along_x {
		Vec3::new(u.0, y0, w0)
	} else {
		Vec3::new(w0, y0, u.0)
	};
	let max = if along_x {
		Vec3::new(u.1, y1, w1)
	} else {
		Vec3::new(w1, y1, u.1)
	};
	b.colliders.push(Aabb::new(min, max));
	if barrier_only {
		return;
	}
	let c = (min + max) * 0.5;
	let width = u.1 - u.0;
	let rot = if along_x {
		Quat::IDENTITY
	} else {
		Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
	};
	let roll = rng.f();
	if roll < 0.35 {
		// Grimy glass, a pane or two missing.
		let panes = 3;
		for i in 0..panes {
			if rng.chance(0.3) {
				continue;
			}
			let f = (i as f32 + 0.5) / panes as f32 - 0.5;
			let off = rot * Vec3::new(f * width, 0.0, 0.0);
			b.deco(
				Cuboid::new(width / panes as f32 - 0.04, y1 - y0 - 0.06, 0.006).into(),
				&kit.glass,
				Transform::from_translation(c + off).with_rotation(rot)
			);
		}
	} else if roll < 0.6 {
		// Boarded up, with gaps the light gets through.
		let n = 4 + (rng.f() * 3.0) as usize;
		for i in 0..n {
			let y = y0 + 0.15 + (y1 - y0 - 0.3) * i as f32 / (n - 1) as f32;
			let tilt = rng.range(-0.08, 0.08);
			let pos = Vec3::new(c.x, y, c.z) + rot * Vec3::new(0.0, 0.0, outward * 0.17);
			b.piece(
				pos,
				Vec3::new(width + 0.25, 0.16, 0.025),
				rot * Quat::from_rotation_z(tilt),
				&kit.wood,
				pos
			);
		}
	}
	// Otherwise the opening is empty.
	// Frame.
	for s in [-1.0, 1.0] {
		let pos = c + rot * Vec3::new(s * (width * 0.5 - 0.03), 0.0, 0.0);
		b.piece(pos, Vec3::new(0.06, y1 - y0, 0.08), rot, &kit.rust, pos);
	}
}

/// Broken teeth and bent rebar around a hole in a slab.
pub(super) fn rim_teeth(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	min: Vec2,
	max: Vec2,
	y: f32
) {
	for i in 0..28 {
		let f = rng.f();
		let (pos, inward) = match i % 4 {
			0 => (Vec3::new(min.x.lerp(max.x, f), y, min.y), Vec3::Z),
			1 => (Vec3::new(min.x.lerp(max.x, f), y, max.y), Vec3::NEG_Z),
			2 => (Vec3::new(min.x, y, min.y.lerp(max.y, f)), Vec3::X),
			_ => (Vec3::new(max.x, y, min.y.lerp(max.y, f)), Vec3::NEG_X)
		};
		let depth = rng.range(0.1, 0.45);
		let yaw = Quat::from_rotation_arc(Vec3::Z, inward);
		let droop = Quat::from_axis_angle(yaw * Vec3::X, rng.range(0.0, 0.4));
		b.piece(
			pos + inward * depth * 0.45,
			Vec3::new(rng.range(0.2, 0.6), ROOF * rng.range(0.5, 1.0), depth),
			droop * yaw,
			&kit.raw,
			pos
		);
		if rng.chance(0.5) {
			let end = pos + inward * rng.range(0.3, 0.9) - Vec3::Y * rng.range(0.2, 0.8);
			b.rod(pos, end, 0.007, &kit.rebar);
		}
	}
}
