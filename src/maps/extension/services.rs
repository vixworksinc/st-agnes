//! Corridor services: vents, risers, ducts and air conditioners.

use super::*;

/// A vent: an opening low in the corridor wall at `x` (`side` -1 north, +1 south),
/// a sheet-metal duct running back into the room behind, and its grille lying
/// on the corridor floor where someone pulled it off. The duct and the frame round the
/// opening are data (`extension/vents.ron`, put where `vent_spots` says); this
/// hangs the grille, which lies on one side or the other by chance, and tells the story where it is.
pub(super) fn vent(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	x: f32,
	side: f32,
	y0: f32
) -> Vent {
	let wall = side * (CORR + PART); // the room-side face of the corridor wall
	let face = side * (CORR - PART) - side * 0.01;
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

/// The corridor's random fittings: the old strip lights down the ceiling (dead, some
/// flickering) and the fire extinguishers. The rest of the corridor's services (the air duct, the
/// pipes, wall lamps, payphone, fuse boxes) are data, `assets/maps/extension/services.ron`.
pub(super) fn corridor_services(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	y0: f32,
	y1: f32
) {
	let props = &kit.props;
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
}
