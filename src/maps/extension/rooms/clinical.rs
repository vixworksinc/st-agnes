//! Wards and the clinical rooms: reception, pharmacy, theatre, X-ray.

use super::*;

/// Beds in a row along the window wall, head to the wall, every 2.3 m; with
/// `both`, a second row along the corridor wall. Curtain rails round each bed.
#[allow(clippy::too_many_arguments)]
pub(super) fn ward(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	curtains: bool,
	iv: f32,
	both: bool
) {
	let top = s.y + 2.35;
	let mut x = s.x0 + 1.6;
	while x < s.x1 - 1.1 {
		let shoved = rng.chance(0.22);
		let (jx, jy) = if shoved {
			(rng.range(-0.35, 0.35), rng.range(-0.45, 0.45))
		} else {
			(0.0, 0.0)
		};
		if rng.chance(0.88)
			&& bed(b, kit, rng, plan, s.at(x + jx, 1.12 + jy.abs() * 0.3), s.face_in() + jy)
			&& rng.chance(iv)
		{
			iv_stand(b, kit, plan, s.at(x + 0.8, 0.45));
		}
		if rng.chance(0.5) {
			if put(
				b,
				plan,
				&kit.props.nightstand,
				s.at(x + jx + 0.8, 0.35),
				s.face_in(),
				Vec2::splat(0.26),
				0.62,
				true
			) && rng.chance(0.35)
			{
				let at = s.at(x + jx + 0.8, 0.35) + Vec3::Y * 0.62;
				prop(
					b,
					&kit.props.alarm,
					Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))),
					Vec2::ZERO,
					0.0,
					false
				);
			}
		}
		if both && rng.chance(0.75) {
			bed(b, kit, rng, plan, s.at(x - jx, s.depth - 1.12), s.face_in() + PI - jy);
		}
		if curtains {
			// The divider to the next bed, and (sometimes) the front drawn across.
			let dx = x + 1.15;
			if dx > s.x0 + 1.5 && dx < s.x1 - 1.5 {
				curtain(b, kit, rng, s.at(dx, 0.08), s.at(dx, 2.3), top);
			}
			if rng.chance(0.35) {
				{
					let jitter = rng.range(-0.3, 0.6);
					curtain(b, kit, rng, s.at(x - 1.1, 2.3), s.at(x + jitter, 2.3), top);
				}
			}
		}
		x += 2.3;
	}
	if curtains {
		// The front rail along the whole row, hung off the ceiling.
		let lift = Vec3::Y * (top + 0.05 - s.y);
		b.rod(
			s.at(s.x0 + 1.5, 2.3) + lift,
			s.at(s.x1 - 1.5, 2.3) + lift,
			0.012,
			&kit.metal
		);
		let mut hx = s.x0 + 2.0;
		while hx < s.x1 - 1.5 {
			b.rod(
				s.at(hx, 2.3) + Vec3::Y * (top - s.y),
				s.at(hx, 2.3) + Vec3::Y * (s.ceil - s.y),
				0.006,
				&kit.metal
			);
			hx += 3.0;
		}
	}
	// A wheelchair or two left by the beds, and a trolley.
	for _ in 0..2 {
		let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth * 0.5 + rng.range(-0.6, 0.6));
		wheelchair(b, kit, rng, plan, at);
	}
	let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 0.5);
	put(
		b,
		plan,
		&kit.props.cart,
		at,
		s.face_in() + FRAC_PI_2,
		Vec2::new(0.64, 0.38),
		0.96,
		true
	);
}

/// A counter facing the door with the desk behind it; chairs along the corridor wall.
pub(super) fn station(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	reception: bool
) {
	let cx = (s.x0 + s.x1) * 0.5 + rng.range(-1.0, 1.0);
	if counter(b, kit, plan, s.at(cx, 2.0), 3.6, true) {
		let tv = s.at(cx + rng.range(-1.2, 1.2), 2.0) + Vec3::Y * 1.055;
		prop(
			b,
			&kit.props.tv,
			Transform::from_translation(tv)
				.with_rotation(Quat::from_rotation_y(s.face_in() + PI + rng.range(-0.3, 0.3))),
			Vec2::ZERO,
			0.0,
			false
		);
		paperwork(b, kit, rng, s.at(cx, 2.0) + Vec3::Y * 1.055, 1.5);
		counter(b, kit, plan, s.at(cx + 2.12, 1.25), 1.5, false);
		prop(
			b,
			&kit.props.radio,
			Transform::from_translation(s.at(cx - 1.3, 2.0) + Vec3::Y * 1.055)
				.with_rotation(Quat::from_rotation_y(s.face_in() + PI)),
			Vec2::ZERO,
			0.0,
			false
		);
	}
	desk(b, kit, rng, plan, s.at(cx - 0.4, 0.62), s.face_in());
	put(
		b,
		plan,
		&kit.props.drawer,
		s.at(cx - 3.0, 0.55),
		s.face_in(),
		Vec2::new(0.86, 0.5),
		1.09,
		true
	);
	for x in [cx + 3.4, cx + 4.4, cx - 4.4] {
		put(
			b,
			plan,
			&kit.props.rack,
			s.at(x, 0.35),
			s.face_in(),
			Vec2::new(0.46, 0.3),
			1.9,
			true
		);
	}
	// Chairs to wait in, along the corridor wall, facing the counter.
	let n = if reception { 12 } else { 6 };
	chairs(
		b,
		kit,
		rng,
		plan,
		s.at(s.x0 + 1.6, s.depth - 0.4),
		Vec3::X * 0.66,
		n,
		s.face_in() + PI
	);
	let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 1.4);
	wheelchair(b, kit, rng, plan, at);
	put(
		b,
		plan,
		&kit.props.bin,
		s.at(cx + 1.0, 0.35),
		s.face_in(),
		Vec2::new(0.93, 0.28),
		0.9,
		true
	);
}

/// Shelving along the window wall, a counter near the door.
pub(super) fn pharmacy(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let mut x = s.x0 + 1.9;
	while x < s.x1 - 1.6 {
		if put(
			b,
			plan,
			&kit.props.rack,
			s.at(x, 0.35),
			s.face_in(),
			Vec2::new(0.46, 0.3),
			1.9,
			true
		) && rng.chance(0.5)
		{
			let item = if rng.chance(0.5) {
				&kit.props.medkit
			} else {
				&kit.props.bleach
			};
			prop(
				b,
				item,
				Transform::from_translation(s.at(x + rng.range(-0.2, 0.2), 0.35) + Vec3::Y * 1.9)
					.with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))),
				Vec2::ZERO,
				0.0,
				false
			);
		}
		x += 0.95;
	}
	let cx = (s.x0 + s.x1) * 0.5;
	if counter(b, kit, plan, s.at(cx, s.depth - 1.9), 4.0, true) {
		paperwork(b, kit, rng, s.at(cx, s.depth - 1.9) + Vec3::Y * 1.055, 1.6);
	}
	for _ in 0..5 {
		let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(1.0, 2.0));
		put(
			b,
			plan,
			&kit.props.crate_,
			at,
			rng.range(0.0, TAU),
			Vec2::new(0.24, 0.13),
			0.27,
			true
		);
	}
}

/// The table under its big dead lamp, instrument trolleys, a gurney by the door.
pub(super) fn theatre(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let cx = (s.x0 + s.x1) * 0.5 + rng.range(-1.0, 1.0);
	let c = s.at(cx, 1.5);
	if claim(plan, c, Vec2::new(1.2, 0.5)) {
		let m = &kit.metal;
		b.deco(
			Cylinder::new(0.16, 0.75).into(),
			m,
			Transform::from_translation(c + Vec3::Y * 0.375)
		);
		b.deco(
			Cuboid::new(0.7, 0.06, 0.5).into(),
			m,
			Transform::from_translation(c + Vec3::Y * 0.03)
		);
		b.solid(c + Vec3::new(-1.0, 0.75, -0.3), c + Vec3::new(1.0, 0.86, 0.3), m);
		b.invisible(c + Vec3::new(-0.3, 0.0, -0.3), c + Vec3::new(0.3, 0.75, 0.3));
		b.deco(
			Cuboid::new(1.9, 0.07, 0.52).into(),
			&kit.fabric,
			Transform::from_translation(c + Vec3::Y * 0.9).with_rotation(Quat::from_rotation_y(rng.range(-0.06, 0.06)))
		);
		// The theatre lamp: a big dish on a jointed arm from the ceiling.
		let hub = Vec3::new(c.x, s.ceil, c.z);
		let elbow = hub + Vec3::new(0.3, -0.9, 0.0);
		let lamp = c + Vec3::new(0.1, 2.0, 0.0);
		b.rod(hub, elbow, 0.03, m);
		b.rod(elbow, lamp + Vec3::Y * 0.12, 0.025, m);
		b.deco(
			ConicalFrustum {
				radius_top:    0.12,
				radius_bottom: 0.42,
				height:        0.16
			}
			.mesh()
			.resolution(32)
			.into(),
			m,
			Transform::from_translation(lamp).with_rotation(Quat::from_rotation_z(0.15))
		);
		b.deco(
			Cylinder::new(0.38, 0.01).mesh().resolution(32).into(),
			&kit.glass,
			Transform::from_translation(lamp - Vec3::Y * 0.08).with_rotation(Quat::from_rotation_z(0.15))
		);
	}
	for (dx, dr) in [(-1.8, 1.1), (1.8, 2.0), (2.6, 0.6)] {
		put(
			b,
			plan,
			&kit.props.cart,
			s.at(cx + dx, dr),
			s.face_in() + rng.range(-0.6, 0.6),
			Vec2::new(0.64, 0.38),
			0.96,
			true
		);
	}
	iv_stand(b, kit, plan, s.at(cx - 1.4, 2.3));
	for (dx, dr) in [(-0.6, 2.4), (0.9, 0.6)] {
		put(
			b,
			plan,
			&kit.props.stool,
			s.at(cx + dx, dr),
			rng.range(0.0, TAU),
			Vec2::splat(0.2),
			0.88,
			true
		);
	}
	put(
		b,
		plan,
		&kit.props.drawer,
		s.at(cx - 3.6, 0.55),
		s.face_in(),
		Vec2::new(0.86, 0.5),
		1.09,
		true
	);
	put(
		b,
		plan,
		&kit.props.bin,
		s.at(cx + 3.8, 0.4),
		s.face_in(),
		Vec2::new(0.93, 0.28),
		0.9,
		true
	);
	// A gurney left along the corridor wall.
	let g = s.at(s.x0 + 3.0 + rng.range(0.0, 3.0), s.depth - 0.6);
	{
		let jitter = rng.range(-0.2, 0.2);
		bed(b, kit, rng, plan, g, s.face_in() + FRAC_PI_2 + jitter);
	}
}

/// The X-ray table with its tube on a column, the lead screen and the desk behind it.
pub(super) fn xray(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let m = &kit.metal;
	let cx = (s.x0 + s.x1) * 0.5 + rng.range(-1.0, 1.0);
	let c = s.at(cx, 1.5);
	if claim(plan, c, Vec2::new(1.4, 0.55)) {
		b.solid(c + Vec3::new(-1.05, 0.0, -0.36), c + Vec3::new(1.05, 0.78, 0.36), m);
		b.deco(
			Cuboid::new(2.0, 0.05, 0.6).into(),
			&kit.fabric,
			Transform::from_translation(c + Vec3::Y * 0.81)
		);
		// The column at the foot, the arm over the table, the tube head hanging off it.
		let col = c + Vec3::new(1.25, 0.0, 0.0);
		b.solid(col + Vec3::new(-0.12, 0.0, -0.12), col + Vec3::new(0.12, 2.3, 0.12), m);
		b.deco(
			Cuboid::new(1.4, 0.14, 0.18).into(),
			m,
			Transform::from_translation(c + Vec3::new(0.6, 1.95, 0.0))
		);
		b.deco(
			Cuboid::new(0.36, 0.3, 0.3).into(),
			m,
			Transform::from_translation(c + Vec3::new(0.0, 1.73, 0.0)).with_rotation(Quat::from_rotation_z(0.12))
		);
		b.deco(
			Cuboid::new(0.3, 0.06, 0.3).into(),
			&kit.glass,
			Transform::from_translation(c + Vec3::new(0.0, 1.56, 0.0))
		);
	}
	// The lead screen the radiographer stood behind, and their desk.
	let sc = s.at(cx - 3.0, s.depth - 2.0);
	if claim(plan, sc, Vec2::new(0.65, 0.1)) {
		b.solid(sc + Vec3::new(-0.6, 0.1, -0.04), sc + Vec3::new(0.6, 2.0, 0.04), m);
		b.deco(
			Cuboid::new(0.5, 0.4, 0.02).into(),
			&kit.glass,
			Transform::from_translation(sc + Vec3::new(0.0, 1.6, 0.0))
		);
	}
	desk(b, kit, rng, plan, s.at(cx - 3.0, s.depth - 1.0), s.face_in() + PI);
	for x in [cx + 3.4, cx + 4.3] {
		put(
			b,
			plan,
			&kit.props.rack,
			s.at(x, 0.35),
			s.face_in(),
			Vec2::new(0.46, 0.3),
			1.9,
			true
		);
	}
}
