//! The big open hall on each upper floor.

use super::*;

/// The big open hall on each upper floor, round the collapse.
pub(super) fn hall(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	area: Aabb,
	name: &str
) {
	let y = area.min.y + 0.5;
	let mut plan = Plan {
		lo:    Vec2::new(area.min.x + 0.1, area.min.z + 0.1),
		hi:    Vec2::new(area.max.x - 0.1, area.max.z - 0.1),
		taken: Vec::new()
	};
	reserve_hall(&mut plan);
	let north = Side {
		outer: Z0,
		inward: 1.0,
		depth: Z1 - Z0,
		x0: X0 + 0.1,
		x1: X1 - 0.1,
		y,
		ceil: area.max.y
	};
	// Every floor's hall has its nurses' station in the middle, east of the collapse.
	nurses_station(b, kit, rng, &mut plan, y, name == "Nurses' station");
	hall_furniture(b, kit, rng, &mut plan, &north, y, name);
	for _ in 0..2 {
		let at = Vec3::new(rng.range(-10.0, 10.0), y, rng.range(-6.5, -4.0));
		wheelchair(b, kit, rng, &mut plan, at);
	}
}

/// Keep free: the collapse, the columns, the way in from the wing, the lift doors and the filing-cabinet corners.
pub(super) fn reserve_hall(plan: &mut Plan) {
	// The collapse, the columns, the way in from the wing, the lift doors.
	plan.keep(Vec2::new(-4.8, -0.3), Vec2::new(2.3, 5.8));
	for cx in [-6.0f32, 6.0] {
		for cz in [-3.0f32, 5.5] {
			plan.keep(Vec2::new(cx - 0.5, cz - 0.5), Vec2::new(cx + 0.5, cz + 0.5));
		}
	}
	// The four corners, where a filing cabinet may go (archives.rs).
	for (cx, cz) in [(X0, Z0), (X0, Z1), (X1, Z0), (X1, Z1)] {
		plan.keep(Vec2::new(cx - 1.4, cz - 1.5), Vec2::new(cx + 1.4, cz + 1.5));
	}
	plan.keep(Vec2::new(X0, -2.0), Vec2::new(X0 + 2.6, 2.0));
	plan.keep(Vec2::new(X0, 1.2), Vec2::new(X0 + 2.0, 4.2));
}

/// What stands in the hall, by floor.
pub(super) fn hall_furniture(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	north: &Side,
	y: f32,
	name: &str
) {
	let east = |z: f32, r: f32| Vec3::new(X1 - r, y, z);
	match name {
		"Nurses' station" | "Maternity unit" | "Psychiatric unit" => {
			ward_row(b, kit, rng, plan, &north);
			let mut z = -5.2;
			while z < 6.8 {
				if rng.chance(0.85) {
					{
						let jitter = rng.range(-0.2, 0.2);
						bed(b, kit, rng, plan, east(z, 1.12), -FRAC_PI_2 + jitter);
					}
				}
				z += 2.3;
			}
		}
		"Administration" | "Outpatients" => {
			// Waiting chairs along the north wall, backs to the windows, and a second row.
			for r in [0.5f32, 2.2] {
				chairs(
					b,
					kit,
					rng,
					plan,
					north.at(X0 + 3.0, r),
					Vec3::X * 0.66,
					26,
					north.face_in()
				);
			}
			let mut z = -5.0;
			while z < 6.8 {
				if rng.chance(0.6) {
					put(
						b,
						plan,
						&kit.props.rack,
						east(z, 0.35),
						-FRAC_PI_2,
						Vec2::new(0.46, 0.3),
						1.9,
						true
					);
				}
				z += 2.4;
			}
		}
		"Surgery floor" => {
			// Gurneys parked nose to tail along the wall, trolleys and drips.
			let mut x = X0 + 3.0;
			while x < X1 - 1.5 {
				if rng.chance(0.8) {
					{
						let jitter = rng.range(-0.25, 0.25);
						bed(b, kit, rng, plan, north.at(x, 0.6), FRAC_PI_2 + jitter);
					}
				}
				if rng.chance(0.4) {
					iv_stand(b, kit, plan, north.at(x + 1.0, 1.4));
				}
				x += 2.3;
			}
			let mut z = -5.0;
			while z < 6.8 {
				put(
					b,
					plan,
					&kit.props.cart,
					east(z, 0.5),
					-FRAC_PI_2 + rng.range(-0.3, 0.3),
					Vec2::new(0.64, 0.38),
					0.96,
					true
				);
				z += 1.9;
			}
		}
		_ => {
			// The top floor: where everything broken got dumped.
			storage(b, kit, rng, plan, &north);
			let mut z = -5.0;
			while z < 6.8 {
				if rng.chance(0.5) {
					put(
						b,
						plan,
						&kit.props.rack,
						east(z, 0.35),
						-FRAC_PI_2,
						Vec2::new(0.46, 0.3),
						1.9,
						true
					);
				} else {
					{
						let jitter = rng.range(-0.4, 0.4);
						bed(b, kit, rng, plan, east(z, 1.1), -FRAC_PI_2 + jitter);
					}
				}
				z += 2.2;
			}
		}
	}
}

/// The nurses' station: a U of counters in the middle of the hall, open to the east,
/// with the desk, the old monitor, files and a chair or two inside it.
pub(super) fn nurses_station(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	y: f32,
	note: bool
) {
	let (cx, cz) = (5.4, 1.2);
	let at = |x: f32, z: f32| Vec3::new(x, y, z);
	counter(b, kit, plan, at(cx, cz - 1.45), 3.6, true);
	counter(b, kit, plan, at(cx, cz + 1.45), 3.6, true);
	counter(b, kit, plan, at(cx - 1.95, cz), 2.3, false);
	for (x, z, yaw) in [(cx - 0.6, cz - 1.45, 0.0), (cx + 0.9, cz + 1.45, PI)] {
		let tv = at(x, z) + Vec3::Y * 1.055;
		prop(
			b,
			&kit.props.tv,
			Transform::from_translation(tv).with_rotation(Quat::from_rotation_y(yaw + rng.range(-0.3, 0.3))),
			Vec2::ZERO,
			0.0,
			false
		);
	}
	paperwork(b, kit, rng, at(cx + 0.6, cz - 1.45) + Vec3::Y * 1.055, 1.0);
	paperwork(b, kit, rng, at(cx - 0.6, cz + 1.45) + Vec3::Y * 1.055, 1.0);
	prop(
		b,
		&kit.props.radio,
		Transform::from_translation(at(cx - 1.95, cz + 0.5) + Vec3::Y * 1.055)
			.with_rotation(Quat::from_rotation_y(FRAC_PI_2)),
		Vec2::ZERO,
		0.0,
		false
	);
	// Inside: swivel chairs, a drug trolley, a bin.
	for _ in 0..2 {
		let p = at(cx + rng.range(-0.8, 0.8), cz + rng.range(-0.5, 0.5));
		put(
			b,
			plan,
			&kit.props.plastic_chair,
			p,
			rng.range(0.0, TAU),
			Vec2::splat(0.3),
			0.5,
			true
		);
	}
	put(
		b,
		plan,
		&kit.props.cart,
		at(cx + 1.3, cz),
		FRAC_PI_2,
		Vec2::new(0.64, 0.38),
		0.96,
		true
	);
	if note {
		if let Some(i) = crate::lore::note_for("Nurses' station") {
			let p = at(cx - 1.95, cz - 0.4) + Vec3::Y * 1.055;
			prop(
				b,
				&kit.props.clipboard,
				Transform::from_translation(p),
				Vec2::ZERO,
				0.0,
				false
			);
			crate::lore::place_note(b.commands, p, i);
		}
	}
}

/// One row of curtained beds along a wall (the hall's ward).
pub(super) fn ward_row(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let top = s.y + 2.35;
	let mut x = s.x0 + 1.6;
	while x < s.x1 - 1.1 {
		if rng.chance(0.85) {
			let jy = if rng.chance(0.2) { rng.range(-0.4, 0.4) } else { 0.0 };
			bed(b, kit, rng, plan, s.at(x, 1.12), s.face_in() + jy);
		}
		let dx = x + 1.15;
		if dx < s.x1 - 1.0 {
			curtain(b, kit, rng, s.at(dx, 0.08), s.at(dx, 2.3), top);
		}
		x += 2.3;
	}
}
