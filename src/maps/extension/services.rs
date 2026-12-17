//! Corridor services: vents, risers, ducts and air conditioners.

use super::*;

/// A vent: an opening low in the corridor wall at `x` (`side` -1 north, +1 south),
/// a sheet-metal duct running back into the room behind, and its grille lying
/// on the corridor floor where someone pulled it off.
pub(super) fn vent(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	x: f32,
	side: f32,
	y0: f32
) -> Vent {
	let wall = side * (CORR + PART); // the room-side face of the corridor wall
	let back = side * (CORR + PART + VENT_DEPTH);
	let (z_a, z_b) = (wall.min(back), wall.max(back));
	let t = 0.05;
	// Top, sides, back, and a floor pan.
	b.wall(
		Vec3::new(x - VENT_W - t, y0 + VENT_H, z_a),
		Vec3::new(x + VENT_W + t, y0 + VENT_H + t, z_b),
		&kit.duct
	);
	b.wall(
		Vec3::new(x - VENT_W - t, y0, z_a),
		Vec3::new(x - VENT_W, y0 + VENT_H, z_b),
		&kit.duct
	);
	b.wall(
		Vec3::new(x + VENT_W, y0, z_a),
		Vec3::new(x + VENT_W + t, y0 + VENT_H, z_b),
		&kit.duct
	);
	let (bz0, bz1) = if side > 0.0 { (back - t, back) } else { (back, back + t) };
	b.wall(
		Vec3::new(x - VENT_W, y0, bz0),
		Vec3::new(x + VENT_W, y0 + VENT_H, bz1),
		&kit.duct
	);
	b.piece(
		Vec3::new(x, y0 + 0.01, (z_a + z_b) * 0.5),
		Vec3::new(VENT_W * 2.0, 0.02, VENT_DEPTH),
		Quat::IDENTITY,
		&kit.duct,
		Vec3::new(x, 0.0, 0.0)
	);
	// A steel frame round the opening, on the corridor side.
	let face = side * (CORR - PART) - side * 0.01;
	for (cx, w, cy, h) in [
		(x, VENT_W * 2.0 + 0.12, VENT_H + 0.03, 0.06),
		(x - VENT_W - 0.03, 0.06, VENT_H * 0.5, VENT_H + 0.06),
		(x + VENT_W + 0.03, 0.06, VENT_H * 0.5, VENT_H + 0.06)
	] {
		b.deco(
			Cuboid::new(w, h, 0.03).into(),
			&kit.metal,
			Transform::from_xyz(cx, y0 + cy, face)
		);
	}
	// The grille, pulled off and left against the wall beside the opening.
	let gx = x + if rng.chance(0.5) { 1.0 } else { -1.0 };
	let grille = b
		.commands
		.spawn((
			Transform::from_xyz(gx, y0 + 0.36, face - side * 0.12).with_rotation(Quat::from_rotation_x(side * 0.22)),
			Visibility::default()
		))
		.id();
	let frame = b.deco(
		Cuboid::new(VENT_W * 2.0, VENT_H, 0.02).into(),
		&kit.metal,
		Transform::from_xyz(0.0, 0.0, side * 0.012)
	);
	b.commands.entity(grille).add_child(frame);
	for i in 0..8 {
		let slat = b.deco(
			Cuboid::new(VENT_W * 2.0 - 0.06, 0.035, 0.05).into(),
			&kit.metal,
			Transform::from_xyz(0.0, -VENT_H * 0.4 + i as f32 * VENT_H * 0.8 / 7.0, -side * 0.01)
				.with_rotation(Quat::from_rotation_x(0.6))
		);
		b.commands.entity(grille).add_child(slat);
	}
	let bounds = Aabb::new(
		Vec3::new(x - VENT_W, y0, side * (CORR - PART) - side * 0.25),
		Vec3::new(x + VENT_W, y0 + VENT_H, wall)
	);
	Vent {
		mouth: Vec3::new(x, y0, side * (CORR - 0.55)),
		eye: Vec3::new(x, y0 + 0.42, side * (CORR + PART + 0.75)),
		// Looking back out toward the corridor: facing -side along z.
		yaw: if side > 0.0 { 0.0 } else { std::f32::consts::PI },
		bounds
	}
}

/// Two risers from floor to ceiling in a room corner: a steel one with a valve
/// and a grey plastic drain beside it.
pub(super) fn risers(
	b: &mut Builder,
	props: &Props,
	at: Vec3,
	ceiling: f32
) {
	let mut y = at.y;
	while y < ceiling - 0.05 {
		let (piece, len) = if ceiling - y >= 2.0 {
			(&props.riser, 2.0)
		} else {
			(&props.riser_short, 0.6)
		};
		place(b, piece, Transform::from_translation(Vec3::new(at.x, y, at.z)), false);
		y += len;
	}
	place(
		b,
		&props.valve,
		Transform::from_translation(Vec3::new(at.x, at.y + 1.1, at.z))
			.with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
		false
	);
	let mut y = at.y;
	while y < ceiling - 0.05 {
		place(
			b,
			&props.riser_pvc,
			Transform::from_translation(Vec3::new(at.x - 0.18, y, at.z)),
			false
		);
		y += 2.0;
	}
	b.colliders.push(Aabb {
		min: Vec3::new(at.x - 0.25, at.y, at.z - 0.08),
		max: Vec3::new(at.x + 0.06, ceiling, at.z + 0.08)
	});
}

/// The corridor's services under the ceiling: a big rectangular air duct hung
/// on wires down one side (a length of it sagging, one length fallen), and a
/// run of small steel and plastic pipes on brackets along the other wall.
pub(super) fn corridor_services(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	y0: f32,
	y1: f32
) {
	let props = &kit.props;
	let along_x = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
	let (zd, yd) = (0.48, y1 - 0.27);
	let n = ((-14.6 - -50.0) / 1.8) as usize;
	let (sag, fallen) = (usize::MAX - 1, usize::MAX);
	for i in 0..n {
		let x = -50.0 + i as f32 * 1.8;
		if i == fallen {
			// Down on the floor, at an angle across the corridor.
			let c = Vec3::new(x + 0.9, y0 + 0.25, rng.range(-0.25, 0.25));
			let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 + rng.range(-0.5, 0.5))
				* Quat::from_rotation_z(rng.range(-0.3, 0.3));
			place(
				b,
				&props.duct,
				Transform::from_translation(c - rot * Vec3::Z * 0.9).with_rotation(rot),
				true
			);
			b.colliders.push(Aabb {
				min: c - Vec3::new(0.85, 0.25, 0.55),
				max: c + Vec3::new(0.85, 0.27, 0.55)
			});
			continue;
		}
		let t = if i == sag {
			// Torn off its hanger at one end and swinging down.
			Transform::from_xyz(x, yd, zd).with_rotation(along_x * Quat::from_rotation_x(-0.32))
		} else {
			Transform::from_xyz(x, yd, zd).with_rotation(along_x)
		};
		place(b, &props.duct, t, true);
		{
			place(
				b,
				&props.duct_wire,
				Transform::from_xyz(x + 0.1, yd, zd).with_rotation(along_x),
				false
			);
		}
		if i % 4 == 2 && i != sag {
			// A grille on the duct's side.
			place(
				b,
				&props.duct_vent,
				Transform::from_xyz(x + 0.9, yd, zd - 0.36).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
				false
			);
		}
	}
	// The old strip lights down the corridor ceiling: dead, some hanging loose.
	let mut x = -49.0;
	while x < -14.0 {
		if rng.chance(0.85) {
			let hang = Quat::IDENTITY;
			prop(
				b,
				&props.tube_light,
				Transform::from_xyz(x, y1 - 0.01, 0.0)
					.with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * hang),
				Vec2::ZERO,
				0.0,
				false
			);
			if hang == Quat::IDENTITY && rng.chance(0.2) {
				crate::hazards::flicker_light(b.commands, Vec3::new(x, y1 - 0.15, 0.0), rng.below(1 << 30) as u64);
			}
		}
		x += 4.0;
	}
	// Caged lamps over the doors, a payphone on the wall.
	let mut x = -46.0;
	while x < -16.0 {
		prop(
			b,
			&props.wall_lamp,
			Transform::from_xyz(x, y1 - 0.7, CORR - PART - 0.01)
				.with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
			Vec2::ZERO,
			0.0,
			false
		);
		x += 8.0;
	}
	prop(
		b,
		&props.payphone,
		Transform::from_xyz(-38.0, y0 + 0.95, -CORR + PART + 0.01),
		Vec2::ZERO,
		0.0,
		false
	);
	// A fuse box or two on the corridor wall.
	for fx in [-44.5, -27.5] {
		prop(
			b,
			&props.fuse_box,
			Transform::from_xyz(fx, y0 + 0.9, CORR - PART - 0.22)
				.with_rotation(Quat::from_rotation_y(std::f32::consts::PI))
				.with_scale(Vec3::splat(0.8)),
			Vec2::ZERO,
			0.0,
			false
		);
	}
	// Fire extinguishers on the wall every so often (a couple long gone).
	let mut x = -47.0;
	while x < -16.0 {
		if rng.chance(0.7) && wall_clear(y0, x, -1.0, 0.5) {
			prop(
				b,
				&props.extinguisher,
				Transform::from_xyz(x, y0 + 0.45, -CORR + PART + 0.13),
				Vec2::ZERO,
				0.0,
				false
			);
		}
		x += 9.5;
	}
	// Pipes on the far wall.
	let zw = -CORR + PART;
	let mut x = -50.5;
	while x < -15.0 {
		for (dy, pvc) in [(0.16, false), (0.29, false), (0.43, true)] {
			let piece = if pvc { &props.thin_pvc } else { &props.thin_pipe };
			place(b, piece, Transform::from_xyz(x, y1 - dy, zw + 0.1), false);
			place(b, &props.thin_support, Transform::from_xyz(x + 0.3, y1 - dy, zw), false);
		}
		x += 2.0;
	}
}

/// A round duct across the back of the hall block, on straps.
pub(super) fn hall_duct(
	b: &mut Builder,
	kit: &Kit,
	y1: f32
) {
	let props = &kit.props;
	let along_x = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
	let (z, y) = (-6.3, y1 - 0.26);
	let mut x = -9.6;
	while x < 10.0 {
		place(
			b,
			&props.round_duct,
			Transform::from_xyz(x, y, z).with_rotation(along_x),
			true
		);
		place(
			b,
			&props.round_brace,
			Transform::from_xyz(x + 0.2, y, z).with_rotation(along_x),
			false
		);
		x += 1.42;
	}
}

/// Air-conditioning units on the ground outside the wing, between the windows.
pub fn aircons(
	b: &mut Builder,
	kit: &Kit
) {
	for x in [-44.0, -36.0, -28.0] {
		let z = Z1 + T + 0.24;
		prop(
			b,
			&kit.props.aircon,
			Transform::from_xyz(x, 0.32, z),
			Vec2::new(0.9, 0.2),
			0.93,
			true
		);
	}
}
