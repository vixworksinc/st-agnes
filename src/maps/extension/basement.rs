//! The basement: the stairs down, the boiler room side and the MKULTRA room.

use super::*;

/// The basement, under the west end of the wing: a straight flight down from the
/// ground-floor corridor, and at its foot a door either side - the morgue to the
/// north, the boiler room to the south.
pub(super) fn basement(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext,
	top: usize
) {
	let tiles = kit.walls[3 % kit.walls.len()].clone();
	shell(b, kit, &tiles);
	stairs_down(b, kit);
	stair_walls(b, kit, &tiles);
	door_frames(b, kit);
	emergency_lamp(b, kit);
	foot_signs(ext);

	mk_room(b, kit, rng, ext);

	dress_rooms(b, kit, rng, ext);

	guard_route(ext, top);
}

/// Floor, the outer walls, and the east wall.
fn shell(
	b: &mut Builder,
	kit: &Kit,
	tiles: &Mat
) {
	let (wx, oz0, oz1) = (WX0 - T, Z0 - T, Z1 + T);
	b.wall(Vec3::new(wx, BY - 0.4, oz0), Vec3::new(BX1 + 0.2, BY, oz1), &kit.floor);
	b.wall(Vec3::new(wx, BY, oz0), Vec3::new(WX0, BC, oz1), &tiles);
	b.wall(Vec3::new(WX0, BY, oz0), Vec3::new(BX1 + 0.2, BC, Z0), &tiles);
	b.wall(Vec3::new(WX0, BY, Z1), Vec3::new(BX1 + 0.2, BC, oz1), &kit.raw);
	b.wall(Vec3::new(BX1, BY, Z0), Vec3::new(BX1 + 0.2, BC, Z1), &kit.raw);
}

/// The stairs: one long flight between the two rooms' walls, with handrails.
fn stairs_down(
	b: &mut Builder,
	kit: &Kit
) {
	// The stairs: one long flight between the two rooms' walls.
	let steps = 24;
	let rise = -BY / steps as f32;
	let run = (STAIR_TOP - STAIR_FOOT) / steps as f32;
	for i in 0..steps - 1 {
		let x_hi = STAIR_TOP - run * i as f32;
		b.wall(
			Vec3::new(x_hi - run, BY, -CORR + PART),
			Vec3::new(x_hi, -rise * (i + 1) as f32, CORR - PART),
			&kit.raw
		);
	}
	// Handrails down both sides.
	for z in [-CORR + PART + 0.06, CORR - PART - 0.06] {
		b.rod(
			Vec3::new(STAIR_TOP, 0.92, z),
			Vec3::new(STAIR_FOOT, BY + 0.92, z),
			0.022,
			&kit.metal
		);
		for t in [0.0, 0.33, 0.66, 1.0] {
			let x = STAIR_TOP + (STAIR_FOOT - STAIR_TOP) * t;
			let y = BY * t;
			b.rod(Vec3::new(x, y, z), Vec3::new(x, y + 0.92, z), 0.014, &kit.metal);
		}
	}
}

/// The rooms' walls along the stairs, with a door each at the foot.
fn stair_walls(
	b: &mut Builder,
	kit: &Kit,
	tiles: &Mat
) {
	let door = [(BDOOR - 0.7, BDOOR + 0.7, 0.0, 2.3)];
	holed_wall(b, true, WX0, BX1, (-CORR - PART, -CORR + PART), BY, BC, &door, &|_| {
		tiles.clone()
	});
	// (The boiler room's wall has a second door, at the far end: the MKULTRA room.)
	let doors_n = [door[0], (MK_DOOR - 0.45, MK_DOOR + 0.45, 0.0, 2.05)];
	holed_wall(b, true, WX0, BX1, (CORR - PART, CORR + PART), BY, BC, &doors_n, &|_| {
		kit.raw.clone()
	});
}

/// Door frames at the foot of the stairs, and the morgue's open door.
fn door_frames(
	b: &mut Builder,
	kit: &Kit
) {
	// Door frames.
	for side in [-1.0f32, 1.0] {
		let z = side * CORR;
		for x in [BDOOR - 0.74, BDOOR + 0.74] {
			b.deco(
				Cuboid::new(0.08, 2.34, 0.26).into(),
				&kit.metal,
				Transform::from_xyz(x, BY + 1.17, z)
			);
		}
		b.deco(
			Cuboid::new(1.56, 0.08, 0.26).into(),
			&kit.metal,
			Transform::from_xyz(BDOOR, BY + 2.34, z)
		);
	}
	// The morgue's door hangs open into the room; the boiler room's is gone.
	b.deco(
		Cuboid::new(0.05, 2.2, 1.3).into(),
		&kit.metal,
		Transform::from_xyz(BDOOR - 0.68, BY + 1.12, -CORR - PART - 0.66).with_rotation(Quat::from_rotation_y(-0.25))
	);
}

/// A red emergency lamp over the foot of the stairs.
fn emergency_lamp(
	b: &mut Builder,
	kit: &Kit
) {
	// A red emergency lamp over the foot of the stairs, still on its battery.
	b.commands.spawn((
		PointLight {
			color: Color::srgb(1.0, 0.12, 0.08),
			intensity: 1_800.0,
			range: 7.0,
			radius: 0.05,
			shadow_maps_enabled: false,
			..default()
		},
		Transform::from_xyz(WX0 + 0.3, BC - 0.3, 0.0)
	));
	b.deco(
		Cuboid::new(0.12, 0.1, 0.3).into(),
		&kit.rust.handle,
		Transform::from_xyz(WX0 + 0.08, BC - 0.25, 0.0)
	);
}

/// Signs at the foot of the stairs.
fn foot_signs(ext: &mut Ext) {
	let wall = CORR - PART - 0.022;
	ext.signs.push(Sign::new(
		&["Morgue"],
		Vec3::new(BDOOR, BY + 2.62, -wall),
		Vec3::Z,
		0.1,
		Style::Red
	));
	ext.signs.push(Sign::new(
		&["Boiler room"],
		Vec3::new(BDOOR, BY + 2.62, wall),
		Vec3::NEG_Z,
		0.08,
		Style::Blue
	));
	ext.signs.push(Sign::new(
		&["B01", "Morgue"],
		Vec3::new(STAIR_FOOT + 0.45, BY + 1.6, -wall),
		Vec3::Z,
		0.05,
		Style::Blue
	));
	ext.signs.push(Sign::new(
		&["Authorised", "staff only"],
		Vec3::new(STAIR_FOOT + 0.45, BY + 1.2, -wall),
		Vec3::Z,
		0.035,
		Style::White
	));
	ext.signs.push(Sign::new(
		&["B02", "Boiler room"],
		Vec3::new(STAIR_FOOT + 0.55, BY + 1.6, wall),
		Vec3::NEG_Z,
		0.05,
		Style::Blue
	));
	ext.signs.push(Sign::new(
		&["Danger", "Hot pipes"],
		Vec3::new(STAIR_FOOT + 0.55, BY + 1.2, wall),
		Vec3::NEG_Z,
		0.035,
		Style::Red
	));
	ext.signs.push(Sign::new(
		&["Basement", "^ Way out"],
		Vec3::new(WX0 + 0.022, BY + 2.0, 0.0),
		Vec3::X,
		0.07,
		Style::Green
	));
}

/// The morgue and the boiler room, dressed.
fn dress_rooms(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext
) {
	// The rooms themselves.
	for (name, z0, z1) in [("Morgue", Z0, -CORR), ("Boiler room", CORR, Z1)] {
		let area = Aabb::new(Vec3::new(WX0, BY - 0.5, z0), Vec3::new(BX1, BC, z1));
		ext.rooms.push((format!("{name} (basement)"), area));
		dress_room(b, kit, rng, area, name, BDOOR, false);
		ext.dust.push(Aabb::new(Vec3::new(WX0, BY, z0), Vec3::new(BX1, BC, z1)));
	}
}

/// The guard's way down, and round both rooms.
fn guard_route(
	ext: &mut Ext,
	top: usize
) {
	let mid = ext.node(Vec3::new(-47.0, -2.2, 0.0));
	let foot = ext.node(Vec3::new(BDOOR, BY, 0.0));
	ext.link(top, mid);
	ext.link(mid, foot);
	// Into the MKULTRA room, through the boiler room's far door.
	let mk_out = ext.node(Vec3::new(MK_DOOR, BY, 2.2));
	let mk_in = ext.node(Vec3::new(MK_DOOR - 0.3, BY, 0.2));
	ext.link(mk_out, mk_in);
	let mut mk_from = None;
	for side in [-1.0f32, 1.0] {
		let inside = ext.node(Vec3::new(BDOOR, BY, side * 2.6));
		let a = ext.node(Vec3::new(-45.0, BY, side * 4.2));
		let c = ext.node(Vec3::new(-36.5, BY, side * 4.2));
		ext.link(foot, inside);
		ext.link(inside, a);
		ext.link(a, c);
		if side > 0.0 {
			mk_from = Some(c);
		}
	}
	if let Some(c) = mk_from {
		ext.link(c, mk_out);
	}
}

/// B03: a little concrete room with one chair facing one old television.
pub(super) fn mk_room(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext
) {
	use std::f32::consts::FRAC_PI_2;
	let w = CORR - PART;
	// The wall that makes it small, and its door's frame.
	b.wall(Vec3::new(MK_WEST - 0.2, BY, -w), Vec3::new(MK_WEST, BC, w), &kit.raw);
	for x in [MK_DOOR - 0.48, MK_DOOR + 0.48] {
		b.deco(
			Cuboid::new(0.07, 2.1, 0.26).into(),
			&kit.metal,
			Transform::from_xyz(x, BY + 1.05, CORR)
		);
	}
	b.deco(
		Cuboid::new(1.03, 0.07, 0.26).into(),
		&kit.metal,
		Transform::from_xyz(MK_DOOR, BY + 2.08, CORR)
	);
	// A steel door, hanging open into the room against the east wall.
	let hinge = Vec3::new(MK_DOOR + 0.45, BY, w);
	let open = Quat::from_rotation_y(1.35);
	b.deco(
		Cuboid::new(0.88, 2.0, 0.05).into(),
		&kit.rust.handle,
		Transform::from_translation(hinge + open * Vec3::new(-0.44, 1.0, -0.03)).with_rotation(open)
	);
	let tip = hinge + open * Vec3::new(-0.88, 0.0, 0.0);
	b.invisible(
		hinge.min(tip) - Vec3::new(0.04, 0.0, 0.04),
		hinge.max(tip) + Vec3::new(0.04, 2.0, 0.04)
	);
	// Signs on the boiler-room side.
	let face = CORR + PART + 0.022;
	ext.signs.push(Sign::new(
		&["MKULTRA"],
		Vec3::new(MK_DOOR, BY + 2.4, face),
		Vec3::Z,
		0.075,
		Style::Red
	));
	ext.signs.push(Sign::new(
		&["B03", "Restricted"],
		Vec3::new(MK_DOOR - 0.95, BY + 1.55, face),
		Vec3::Z,
		0.04,
		Style::White
	));
	ext.signs.push(Sign::new(
		&["Authorised", "staff only"],
		Vec3::new(MK_DOOR - 0.95, BY + 1.15, face),
		Vec3::Z,
		0.03,
		Style::Red
	));
	// And inside, over the set.
	ext.signs.push(Sign::new(
		&["MKULTRA"],
		Vec3::new(MK_WEST + 0.022, BY + 2.35, 0.0),
		Vec3::X,
		0.07,
		Style::White
	));
	ext.signs.push(Sign::new(
		&["Session room", "Do not look away"],
		Vec3::new(MK_WEST + 0.022, BY + 1.95, 0.0),
		Vec3::X,
		0.03,
		Style::Red
	));

	// The television, on a low cabinet against the end wall, facing the chair.
	let (tv_back, tv_front) = (MK_WEST + 0.05, MK_WEST + 0.8);
	b.wall(
		Vec3::new(tv_back, BY, -0.45),
		Vec3::new(tv_front - 0.05, BY + 0.62, 0.45),
		&kit.wood
	);
	let y0 = BY + 0.62;
	// Wood-effect case, deep at the back for the tube.
	b.solid(
		Vec3::new(tv_front - 0.42, y0, -0.33),
		Vec3::new(tv_front, y0 + 0.52, 0.33),
		&kit.wood.handle
	);
	b.solid(
		Vec3::new(tv_front - 0.7, y0 + 0.05, -0.25),
		Vec3::new(tv_front - 0.42, y0 + 0.45, 0.25),
		&kit.metal
	);
	// The dark face of it: the bezel round the screen, the knob panel.
	b.deco(
		Cuboid::new(0.02, 0.44, 0.52).into(),
		&kit.metal,
		Transform::from_xyz(tv_front - 0.002, y0 + 0.27, 0.03)
	);
	for (i, y) in [0.36f32, 0.24, 0.12].iter().enumerate() {
		let r = if i == 2 { 0.018 } else { 0.032 };
		b.deco(
			Cylinder::new(r, 0.03).into(),
			&kit.rust.handle,
			Transform::from_xyz(tv_front + 0.02, y0 + y, -0.27).with_rotation(Quat::from_rotation_z(FRAC_PI_2))
		);
	}
	// Rabbit ears.
	for s in [-1.0f32, 1.0] {
		b.rod(
			Vec3::new(tv_front - 0.3, y0 + 0.52, s * 0.03),
			Vec3::new(tv_front - 0.38, y0 + 0.95, s * 0.32),
			0.006,
			&kit.metal
		);
	}
	b.deco(
		Sphere::new(0.035).into(),
		&kit.metal,
		Transform::from_xyz(tv_front - 0.3, y0 + 0.53, 0.0)
	);
	// The screen itself: tv.rs lights it.
	b.commands.spawn((
		crate::tv::TvScreen {
			size: Vec2::new(0.44, 0.224)
		},
		Transform::from_xyz(tv_front + 0.017, y0 + 0.27, 0.06).with_rotation(Quat::from_rotation_y(FRAC_PI_2))
	));

	// The chair: old wood, leather straps on the arms, facing the set from 1.1 m.
	let seat = Vec3::new(MK_WEST + 2.15, BY + 0.46, 0.06);
	b.commands.spawn((
		crate::tv::TvChair { seat, yaw: FRAC_PI_2 },
		Transform::from_translation(seat)
	));
	b.deco(
		Cuboid::new(0.5, 0.05, 0.5).into(),
		&kit.wood.handle,
		Transform::from_translation(seat - Vec3::Y * 0.025)
	);
	for (dx, dz) in [(-0.22f32, -0.22f32), (-0.22, 0.22), (0.22, -0.22), (0.22, 0.22)] {
		b.rod(
			seat + Vec3::new(dx, -0.05, dz),
			Vec3::new(seat.x + dx, BY, seat.z + dz),
			0.025,
			&kit.wood.handle
		);
	}
	// High back, behind (to the east of) the seat.
	b.deco(
		Cuboid::new(0.05, 0.7, 0.48).into(),
		&kit.wood.handle,
		Transform::from_translation(seat + Vec3::new(0.24, 0.4, 0.0)).with_rotation(Quat::from_rotation_z(-0.08))
	);
	for s in [-1.0f32, 1.0] {
		let arm = seat + Vec3::new(-0.02, 0.22, s * 0.26);
		b.deco(
			Cuboid::new(0.5, 0.04, 0.07).into(),
			&kit.wood.handle,
			Transform::from_translation(arm)
		);
		b.rod(
			arm + Vec3::new(-0.2, 0.0, 0.0),
			Vec3::new(arm.x - 0.2, seat.y, arm.z),
			0.018,
			&kit.wood.handle
		);
		// A strap round the arm, buckle undone.
		b.deco(
			Cuboid::new(0.06, 0.06, 0.09).into(),
			&kit.fabric,
			Transform::from_translation(arm + Vec3::new(-0.08, 0.0, 0.0))
		);
		b.deco(
			Cuboid::new(0.025, 0.02, 0.025).into(),
			&kit.metal,
			Transform::from_translation(arm + Vec3::new(-0.08, 0.035, s * 0.04))
		);
	}
	b.invisible(
		Vec3::new(seat.x - 0.27, BY, seat.z - 0.3),
		Vec3::new(seat.x + 0.27, seat.y + 0.3, seat.z + 0.3)
	);

	// A filing cabinet, one drawer out, and the session notes all over the floor.
	b.solid(
		Vec3::new(BX1 - 0.5, BY, -w),
		Vec3::new(BX1 - 0.05, BY + 1.3, -w + 0.6),
		&kit.metal
	);
	b.deco(
		Cuboid::new(0.4, 0.25, 0.5).into(),
		&kit.metal,
		Transform::from_xyz(BX1 - 0.6, BY + 1.0, -w + 0.3)
	);
	for _ in 0..26 {
		let p = Vec3::new(
			rng.range(MK_WEST + 0.9, BX1 - 0.3),
			BY + 0.006,
			rng.range(-w + 0.15, w - 0.15)
		);
		let m = kit.paper[(rng.f() * kit.paper.len() as f32) as usize % kit.paper.len()].clone();
		b.commands.spawn((
			Mesh3d(kit.paper_mesh.clone()),
			MeshMaterial3d(m),
			Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))),
			NotShadowCaster
		));
	}
	ext.rooms.push((
		"MKULTRA room (basement)".into(),
		Aabb::new(Vec3::new(MK_WEST, BY - 0.5, -w), Vec3::new(BX1, BC, w))
	));
}

/// The ground-floor stairs: the flights above came down. Slabs and rubble fill the
/// stairwell to just under the first floor; there's no way up here.
pub(super) fn buried_stairs(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng
) {
	let (x0, x1) = (SX0 + PART, SX1);
	// Solid as far as anyone's concerned.
	b.invisible(Vec3::new(x0, 0.0, Z0), Vec3::new(x1, LEVEL - 0.25, STRIP + 0.2));
	// The mound itself: rough concrete heaped to the ceiling at the back, spilling forward.
	for i in 0..60 {
		let z = rng.range(Z0, STRIP + 0.3);
		let depth = ((STRIP + 0.3 - z) / (STRIP + 0.3 - Z0)).clamp(0.0, 1.0);
		let h = (0.6 + depth * (LEVEL - 0.9)) * rng.range(0.75, 1.0);
		let x = rng.range(x0 + 0.3, x1 - 0.3);
		let s = Vec3::new(rng.range(0.8, 1.8), rng.range(0.5, 1.1), rng.range(0.7, 1.5));
		let c = Vec3::new(x, (h - s.y * 0.4).max(s.y * 0.4), z);
		let rot = Quat::from_euler(
			EulerRot::YXZ,
			rng.range(0.0, 3.1),
			rng.range(-0.5, 0.5),
			rng.range(-0.5, 0.5)
		);
		let mat = if i % 3 == 0 { &kit.raw } else { &kit.floor };
		b.deco(
			Cuboid::new(s.x, s.y, s.z).into(),
			&mat.handle,
			Transform::from_translation(c).with_rotation(rot)
		);
	}
	// Fallen slabs leaning every which way.
	for i in 0..7 {
		let c = Vec3::new(
			rng.range(x0 + 0.8, x1 - 0.8),
			0.6 + i as f32 * 0.55,
			rng.range(Z0 + 1.0, STRIP - 0.6)
		);
		let size = Vec3::new(rng.range(1.6, 3.2), 0.22, rng.range(1.4, 2.8));
		b.piece(
			c,
			size,
			Quat::from_euler(
				EulerRot::YXZ,
				rng.range(0.0, 3.1),
				rng.range(-0.7, 0.7),
				rng.range(-0.6, 0.6)
			),
			&kit.raw,
			c
		);
		if rng.chance(0.7) {
			let end = c + Vec3::new(rng.range(-0.6, 0.6), rng.range(0.2, 0.7), rng.range(-0.6, 0.6));
			b.polyline(&[c, (c + end) * 0.5 + Vec3::Y * 0.1, end], 0.008, &kit.rebar);
		}
	}
	// A spill of chunks out of the stairwell door into the corridor.
	for _ in 0..70 {
		let p = Vec3::new(rng.range(x0, x1), 0.0, rng.range(STRIP - 1.0, -CORR + 0.6));
		let h = (1.0 - (p.z - STRIP + 1.0) / 2.6).clamp(0.0, 1.0);
		let s = rng.range(0.08, 0.35);
		let t = Transform::from_translation(p + Vec3::Y * h * rng.range(0.0, 1.2))
			.with_rotation(rng.rot())
			.with_scale(Vec3::splat(s));
		b.commands.spawn((
			Mesh3d(kit.rocks[rng.below(kit.rocks.len())].clone()),
			MeshMaterial3d(kit.rubble.clone()),
			t
		));
	}
	b.invisible(Vec3::new(x0, 0.0, STRIP - 0.2), Vec3::new(x1, 0.7, STRIP + 0.6));
}
