//! Waiting rooms, records, offices, the chapel, the laundry and the store.

use super::*;

/// Rows of chairs back to back (waiting hall), or tables with chairs round them
/// and the old television (day room).
pub(super) fn waiting(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	day_room: bool
) {
	if day_room {
		let mut x = s.x0 + 2.4;
		while x < s.x1 - 2.4 {
			let c = s.at(x + rng.range(-0.3, 0.3), 1.35);
			if put(
				b,
				plan,
				&kit.props.desk,
				c,
				s.face_in() + rng.range(-0.15, 0.15),
				Vec2::new(1.0, 0.48),
				0.79,
				true
			) {
				for (dx, dr, yaw) in [(-0.5, -0.85, 0.0), (0.5, -0.85, 0.0), (-0.5, 0.85, PI), (0.5, 0.85, PI)] {
					if rng.chance(0.75) {
						let at = c + Vec3::new(dx, 0.0, dr * s.inward);
						put(
							b,
							plan,
							&kit.props.plastic_chair,
							at,
							s.face_in() + yaw + rng.range(-0.5, 0.5),
							Vec2::splat(0.3),
							0.5,
							true
						);
					}
				}
				paperwork(b, kit, rng, c + Vec3::Y * 0.79, 0.6);
			}
			x += 3.4;
		}
		let tv = s.at(s.x1 - 2.2, s.depth - 0.5);
		if put(
			b,
			plan,
			&kit.props.cart,
			tv,
			s.face_in() + PI,
			Vec2::new(0.64, 0.38),
			0.96,
			true
		) {
			prop(
				b,
				&kit.props.tv,
				Transform::from_translation(tv + Vec3::Y * 0.96).with_rotation(Quat::from_rotation_y(s.face_in() + PI)),
				Vec2::ZERO,
				0.0,
				false
			);
		}
		let rx = rng.range(s.x0 + 2.0, s.x1 - 2.0);
		put(
			b,
			plan,
			&kit.props.rocker,
			s.at(rx, 0.7),
			s.face_in() + PI + rng.range(-0.4, 0.4),
			Vec2::splat(0.42),
			1.1,
			true
		);
		put(
			b,
			plan,
			&kit.props.side_table,
			s.at(rx + 0.8, 0.5),
			0.0,
			Vec2::splat(0.28),
			0.55,
			true
		);
		for _ in 0..2 {
			let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
			put(
				b,
				plan,
				&kit.props.sofa,
				s.at(x, s.depth - 0.5),
				s.face_in() + PI + rng.range(-0.2, 0.2),
				Vec2::new(0.9, 0.42),
				0.71,
				true
			);
		}
		chairs(
			b,
			kit,
			rng,
			plan,
			s.at(s.x0 + 1.6, s.depth - 0.4),
			Vec3::X * 0.66,
			10,
			s.face_in() + PI
		);
		wheelchair(b, kit, rng, plan, s.at((s.x0 + s.x1) * 0.5, s.depth - 1.5));
		return;
	}
	// Back-to-back rows near the window wall, and one along the corridor wall.
	let mut x = s.x0 + 1.6;
	while x < s.x1 - 3.0 {
		chairs(b, kit, rng, plan, s.at(x, 0.5), Vec3::X * 0.66, 4, s.face_in());
		chairs(b, kit, rng, plan, s.at(x, 1.85), Vec3::X * 0.66, 4, s.face_in());
		chairs(b, kit, rng, plan, s.at(x, 2.55), Vec3::X * 0.66, 4, s.face_in() + PI);
		x += 3.4;
	}
	chairs(
		b,
		kit,
		rng,
		plan,
		s.at(s.x0 + 1.6, s.depth - 0.4),
		Vec3::X * 0.66,
		20,
		s.face_in() + PI
	);
	for _ in 0..2 {
		put(
			b,
			plan,
			&kit.props.bin,
			s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 1.3),
			rng.range(0.0, TAU),
			Vec2::new(0.93, 0.28),
			0.9,
			true
		);
	}
}

/// Aisles of shelving, both sides of a walkway down the middle.
pub(super) fn records(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let mut x = s.x0 + 1.8;
	while x < s.x1 - 1.6 {
		for r in [0.5, 1.45, s.depth - 1.45, s.depth - 0.5] {
			if rng.chance(0.08) {
				continue;
			}
			let at = s.at(x + rng.range(-0.04, 0.04), r);
			if false {
				// One gone over, leaning on its neighbour.
				if claim(plan, at, Vec2::splat(0.55)) {
					let t = Transform::from_translation(at + Vec3::Y * 0.4)
						.with_rotation(Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(0.9));
					prop(b, &kit.props.rack, t, Vec2::ZERO, 0.0, false);
				}
			} else {
				let shelf = if rng.chance(0.4) {
					&kit.props.steel_shelves
				} else {
					&kit.props.rack
				};
				put(
					b,
					plan,
					shelf,
					at,
					FRAC_PI_2 + rng.range(-0.03, 0.03),
					Vec2::new(0.46, 0.3),
					1.9,
					true
				);
			}
		}
		// Boxes dumped in the aisle.
		if rng.chance(0.6) {
			let at = s.at(x + 0.85, rng.range(0.6, 2.0));
			put(
				b,
				plan,
				&kit.props.cardboard,
				at,
				rng.range(0.0, TAU),
				Vec2::new(0.2, 0.26),
				0.34,
				true
			);
		}
		x += 1.75;
	}
}

pub(super) fn office(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let cx = (s.x0 + s.x1) * 0.5;
	desk(b, kit, rng, plan, s.at(cx, 1.4), s.face_in() + PI);
	for dx in [-0.6, 0.6] {
		put(
			b,
			plan,
			&kit.props.wchair,
			s.at(cx + dx, 2.45),
			s.face_in() + PI + rng.range(-0.4, 0.4),
			Vec2::splat(0.3),
			0.5,
			true
		);
	}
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
	for x in [cx + 2.6, cx + 3.6] {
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
	put(
		b,
		plan,
		&kit.props.bin,
		s.at(cx + 1.6, 0.4),
		s.face_in(),
		Vec2::new(0.93, 0.28),
		0.9,
		true
	);
	put(
		b,
		plan,
		&kit.props.cupboard,
		s.at(cx - 4.6, 0.35),
		s.face_in(),
		Vec2::new(0.6, 0.3),
		1.18,
		true
	);
	put(
		b,
		plan,
		&kit.props.bookshelf,
		s.at(cx - 1.6, 0.35),
		s.face_in(),
		Vec2::new(0.69, 0.3),
		2.06,
		true
	);
	put(
		b,
		plan,
		&kit.props.plant,
		s.at(cx + 3.0, s.depth - 0.5),
		rng.range(0.0, TAU),
		Vec2::splat(0.32),
		1.3,
		true
	);
	prop(
		b,
		&kit.props.desk_lamp,
		Transform::from_translation(s.at(cx + 0.6, 1.4) + Vec3::Y * 0.79)
			.with_rotation(Quat::from_rotation_y(s.face_in() + 2.5)),
		Vec2::ZERO,
		0.0,
		false
	);
	put(
		b,
		plan,
		&kit.props.sofa,
		s.at(cx + 4.5, s.depth - 0.55),
		s.face_in() + PI,
		Vec2::new(0.9, 0.42),
		0.71,
		true
	);
	chairs(
		b,
		kit,
		rng,
		plan,
		s.at(s.x0 + 2.0, s.depth - 0.4),
		Vec3::X * 0.66,
		4,
		s.face_in() + PI
	);
}

/// Pews either side of an aisle facing the altar at one end, a cross on the wall.
pub(super) fn chapel(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let altar_x = s.x0 + 1.6;
	let mid = s.depth * 0.5;
	let c = s.at(altar_x, mid);
	if claim(plan, c, Vec2::new(0.5, 1.0)) {
		b.wall(c + Vec3::new(-0.4, 0.0, -0.9), c + Vec3::new(0.4, 1.0, 0.9), &kit.wood);
		b.deco(
			Cuboid::new(0.85, 0.02, 1.95).into(),
			&kit.fabric,
			Transform::from_translation(c + Vec3::Y * 1.01)
		);
	}
	// The cross on the end wall.
	let w = Vec3::new(s.x0 - 0.06, s.y, c.z);
	b.piece(
		w + Vec3::Y * 2.6,
		Vec3::new(0.08, 1.8, 0.16),
		Quat::IDENTITY,
		&kit.wood,
		w
	);
	b.piece(
		w + Vec3::Y * 3.05,
		Vec3::new(0.08, 0.16, 1.0),
		Quat::IDENTITY,
		&kit.wood,
		w
	);
	let mut x = s.x0 + 3.4;
	while x < s.x1 - 1.4 {
		for (r0, r1) in [(0.5, mid - 0.7), (mid + 0.7, s.depth - 0.4)] {
			if rng.chance(0.12) {
				continue;
			}
			let shove = if rng.chance(0.25) { rng.range(-0.3, 0.3) } else { 0.0 };
			let len = r1 - r0;
			let at = s.at(x, (r0 + r1) * 0.5);
			if !claim(plan, at, Vec2::new(0.4, len * 0.5)) {
				continue;
			}
			let rot = Quat::from_rotation_y(shove);
			let u = Vec3::ZERO;
			b.piece(at + Vec3::Y * 0.45, Vec3::new(0.42, 0.05, len), rot, &kit.wood, u);
			b.piece(
				at + rot * Vec3::new(0.2, 0.75, 0.0),
				Vec3::new(0.05, 0.55, len),
				rot * Quat::from_rotation_z(-0.12),
				&kit.wood,
				u
			);
			for e in [-0.5, 0.5] {
				b.piece(
					at + rot * Vec3::new(0.0, 0.23, e * (len - 0.05)),
					Vec3::new(0.44, 0.46, 0.05),
					rot,
					&kit.wood,
					u
				);
			}
			b.invisible(at - Vec3::new(0.3, 0.0, len * 0.5), at + Vec3::new(0.3, 0.5, len * 0.5));
		}
		x += 1.15;
	}
}

/// Washing machines along the window wall, laundry trolleys and bags of sheets.
pub(super) fn laundry(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let mut x = s.x0 + 1.9;
	let mut n = 0;
	while x < s.x1 - 1.6 && n < 10 {
		let c = s.at(x, 0.45);
		if claim(plan, c, Vec2::new(0.4, 0.4)) {
			b.solid(
				c + Vec3::new(-0.36, 0.0, -0.36),
				c + Vec3::new(0.36, 0.95, 0.36),
				&kit.metal
			);
			let door = c + Vec3::new(0.0, 0.5, 0.37 * s.inward);
			b.deco(
				Cylinder::new(0.22, 0.03).mesh().resolution(24).into(),
				&kit.glass,
				Transform::from_translation(door).with_rotation(Quat::from_rotation_x(FRAC_PI_2))
			);
			if rng.chance(0.3) {
				// Hanging open.
				b.deco(
					Cylinder::new(0.24, 0.04).mesh().resolution(24).into(),
					&kit.metal,
					Transform::from_translation(door + Vec3::new(-0.25, 0.0, 0.2 * s.inward))
						.with_rotation(Quat::from_rotation_z(FRAC_PI_2))
				);
			}
		}
		x += 0.85;
		n += 1;
	}
	for _ in 0..3 {
		let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(1.5, 2.2));
		put(
			b,
			plan,
			&kit.props.cart,
			at,
			s.face_in() + FRAC_PI_2 + rng.range(-0.4, 0.4),
			Vec2::new(0.64, 0.38),
			0.96,
			true
		);
	}
	for f in [0.3, 0.7] {
		prop(
			b,
			&kit.props.cage_light,
			Transform::from_translation(s.at(s.x0 + (s.x1 - s.x0) * f, s.depth * 0.5) + Vec3::Y * (s.ceil - s.y)),
			Vec2::ZERO,
			0.0,
			false
		);
	}
	// Piles of bagged sheets that never went anywhere.
	for _ in 0..3 {
		let c = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 0.6);
		for _ in 0..4 {
			let at = c + Vec3::new(rng.range(-0.6, 0.6), 0.0, rng.range(-0.3, 0.3));
			put(
				b,
				plan,
				&kit.props.trashbag,
				at,
				rng.range(0.0, TAU),
				Vec2::new(0.25, 0.22),
				0.5,
				true
			);
		}
	}
	let d = s.at((s.x0 + s.x1) * 0.5 + 3.0, s.depth - 1.0);
	if put(
		b,
		plan,
		&kit.props.desk,
		d,
		s.face_in(),
		Vec2::new(1.0, 0.48),
		0.79,
		true
	) {
		paperwork(b, kit, rng, d + Vec3::Y * 0.79, 0.6);
	}
}

/// Junk shoved against the walls: racks, stacked boxes, old beds, trolleys.
pub(super) fn storage(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let mut x = s.x0 + 1.9;
	while x < s.x1 - 1.6 {
		match (rng.f() * 4.0) as i32 {
			0 => {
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
			1 => {
				let base = s.at(x + rng.range(-0.1, 0.1), 0.4);
				if put(
					b,
					plan,
					&kit.props.cardboard,
					base,
					rng.range(-0.3, 0.3),
					Vec2::new(0.2, 0.26),
					1.0,
					true
				) {
					for i in 1..(1 + (rng.f() * 3.0) as usize) {
						prop(
							b,
							&kit.props.cardboard,
							Transform::from_translation(base + Vec3::Y * (i as f32 * 0.33))
								.with_rotation(Quat::from_rotation_y(rng.range(-0.4, 0.4))),
							Vec2::ZERO,
							0.0,
							false
						);
					}
				}
			}
			2 => {
				{
					let jitter = rng.range(-0.3, 0.3);
					bed(b, kit, rng, plan, s.at(x, 1.1), s.face_in() + jitter);
				}
				x += 0.6;
			}
			_ => {
				put(
					b,
					plan,
					&kit.props.cart,
					s.at(x, 0.5),
					s.face_in() + FRAC_PI_2,
					Vec2::new(0.64, 0.38),
					0.96,
					true
				);
			}
		}
		x += 1.0;
	}
	chairs(
		b,
		kit,
		rng,
		plan,
		s.at(s.x0 + 1.6, s.depth - 0.4),
		Vec3::X * 0.7,
		8,
		s.face_in() + PI
	);
	for _ in 0..2 {
		let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
		put(
			b,
			plan,
			&kit.props.steel_shelves,
			s.at(x, s.depth - 0.3),
			s.face_in() + PI,
			Vec2::new(0.3, 0.25),
			2.1,
			true
		);
	}
	let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(0.8, 2.0));
	put(
		b,
		plan,
		&kit.props.generator,
		at,
		rng.range(0.0, TAU),
		Vec2::new(0.42, 0.3),
		0.58,
		true
	);
	prop(
		b,
		&kit.props.cage_light,
		Transform::from_translation(s.at((s.x0 + s.x1) * 0.5, s.depth * 0.5) + Vec3::Y * (s.ceil - s.y)),
		Vec2::ZERO,
		0.0,
		false
	);
	let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(0.8, 2.0));
	put(
		b,
		plan,
		&kit.props.toolbox,
		at,
		rng.range(0.0, TAU),
		Vec2::splat(0.2),
		0.35,
		true
	);
	// Crates, fuel cans, a ladder leaning on the wall.
	for _ in 0..3 {
		let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(1.6, 2.4));
		put(
			b,
			plan,
			&kit.props.wcrate,
			at,
			rng.range(0.0, TAU),
			Vec2::new(0.26, 0.58),
			0.45,
			true
		);
	}
	for _ in 0..2 {
		let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(0.5, 2.0));
		put(
			b,
			plan,
			&kit.props.jerrycan,
			at,
			rng.range(0.0, TAU),
			Vec2::new(0.18, 0.1),
			0.46,
			true
		);
	}
	let lx = rng.range(s.x0 + 2.0, s.x1 - 2.0);
	let at = s.at(lx, 0.45);
	if claim(plan, at, Vec2::new(0.5, 0.4)) {
		let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(s.face_in()));
		prop(b, &kit.props.ladder, t, Vec2::ZERO, 0.0, false);
	}
}
