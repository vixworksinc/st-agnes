//! The basement rooms: the morgue and the boiler room.

use super::*;

/// A box from two corners given in any order.
pub(super) fn slab_box(
	b: &mut Builder,
	a: Vec3,
	c: Vec3,
	m: &Handle<StandardMaterial>,
	solid: bool
) {
	let (lo, hi) = (a.min(c), a.max(c));
	if solid {
		b.solid(lo, hi, m);
	} else {
		b.deco(
			Cuboid::from_size(hi - lo).into(),
			m,
			Transform::from_translation((lo + hi) * 0.5)
		);
	}
}

/// A shape under a sheet: a body, lying along `dir` from `at` (the middle of it).
pub(super) fn shrouded(
	b: &mut Builder,
	kit: &Kit,
	at: Vec3,
	yaw: f32
) {
	let rot = Quat::from_rotation_y(yaw);
	// Torso and legs, the head, the feet tenting the sheet at the end.
	b.deco(
		Capsule3d::new(0.19, 1.1).into(),
		&kit.fabric,
		Transform::from_translation(at + Vec3::Y * 0.1)
			.with_rotation(rot * Quat::from_rotation_x(FRAC_PI_2))
			.with_scale(Vec3::new(1.0, 1.0, 0.55))
	);
	b.deco(
		Sphere::new(0.13).into(),
		&kit.fabric,
		Transform::from_translation(at + rot * Vec3::new(0.0, 0.11, -0.82))
	);
	for dx in [-0.09, 0.09] {
		b.deco(
			Cone {
				radius: 0.06,
				height: 0.14
			}
			.into(),
			&kit.fabric,
			Transform::from_translation(at + rot * Vec3::new(dx, 0.17, 0.78))
		);
	}
	// The sheet itself, draped over and hanging down the sides.
	b.deco(
		Cuboid::new(0.66, 0.012, 2.0).into(),
		&kit.fabric,
		Transform::from_translation(at + Vec3::Y * 0.21).with_rotation(rot)
	);
	for side in [-1.0f32, 1.0] {
		b.deco(
			Cuboid::new(0.012, 0.26, 1.9).into(),
			&kit.fabric,
			Transform::from_translation(at + rot * Vec3::new(side * 0.33, 0.08, 0.0))
				.with_rotation(rot * Quat::from_rotation_z(side * 0.12))
		);
	}
}

/// The morgue: a bank of cold chambers along the back wall (one door hanging open,
/// its tray pulled out and not empty), two steel post-mortem tables under their
/// lamps, a hanging scale, a sink, and gurneys parked where they were left.
pub(super) fn morgue(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let (bx0, bx1) = cold_chambers(b, kit, rng, plan, s);
	let mid = (s.x0 + s.x1) * 0.5 + 1.5;
	post_mortem_tables(b, kit, rng, plan, s, mid);
	scale_and_sink(b, kit, plan, s, mid);
	gurneys_and_leftovers(b, kit, rng, plan, s, mid);
	// One cold light still on, over the chambers.
	b.commands.spawn((
		PointLight {
			color: Color::srgb(0.7, 0.85, 1.0),
			intensity: 9_000.0,
			range: 9.0,
			radius: 0.2,
			shadow_maps_enabled: false,
			..default()
		},
		Transform::from_translation(s.at((bx0 + bx1) * 0.5, 2.4) + Vec3::Y * (s.ceil - s.y - 0.3))
	));
}

/// The cold chambers: 4 across, 3 high, one door hanging open. Returns the bank's x range.
pub(super) fn cold_chambers(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) -> (f32, f32) {
	let m = &kit.metal;
	let face = s.face_in();
	let rot = Quat::from_rotation_y(face);
	// ---- the cold chambers: 4 across, 3 high ----
	let (bx0, bx1) = (s.x0 + 2.4, s.x0 + 6.4);
	let (cols, rows, depth, top) = (4, 3, 0.95, 2.1);
	plan.keep(
		Vec2::new(bx0 - 0.1, s.at(0.0, -0.2).z.min(s.at(0.0, depth + 1.9).z)),
		Vec2::new(bx1 + 0.1, s.at(0.0, -0.2).z.max(s.at(0.0, depth + 1.9).z))
	);
	slab_box(b, s.at(bx0, 0.0), s.at(bx1, depth) + Vec3::Y * top, m, true);
	let open = (1usize, 1usize);
	let cw = (bx1 - bx0) / cols as f32;
	let rh = (top - 0.15) / rows as f32;
	for c in 0..cols {
		for r in 0..rows {
			let cx = bx0 + cw * (c as f32 + 0.5);
			let cy = s.y + 0.15 + rh * (r as f32 + 0.5);
			let front = s.at(cx, depth + 0.012);
			if (c, r) == open {
				// A black hole where the door was; the door swung out on its hinge.
				b.deco(
					Cuboid::new(cw - 0.14, rh - 0.12, 0.02).into(),
					&kit.rust.handle,
					Transform::from_xyz(front.x, cy, front.z).with_rotation(rot)
				);
				let hinge = s.at(cx - cw * 0.5 + 0.07, depth + 0.03);
				let door_rot = Quat::from_rotation_y(face - 1.9);
				b.deco(
					Cuboid::new(cw - 0.14, rh - 0.12, 0.04).into(),
					m,
					Transform::from_translation(
						Vec3::new(hinge.x, cy, hinge.z) + door_rot * Vec3::new((cw - 0.14) * 0.5, 0.0, 0.0)
					)
					.with_rotation(door_rot)
				);
				// The tray, run out on its rails, with what was in there.
				let tray = s.at(cx, depth + 0.95);
				b.deco(
					Cuboid::new(0.62, 0.04, 1.9).into(),
					m,
					Transform::from_xyz(tray.x, cy - 0.12, tray.z).with_rotation(rot)
				);
				for dx in [-0.3, 0.3] {
					b.rod(
						Vec3::new(cx + dx, cy - 0.14, s.at(0.0, depth).z),
						Vec3::new(cx + dx, cy - 0.14, s.at(0.0, depth + 1.85).z),
						0.015,
						m
					);
				}
				shrouded(b, kit, Vec3::new(tray.x, cy - 0.1, tray.z), face);
				b.invisible(
					Vec3::new(cx - 0.35, s.y, s.at(0.0, depth).z.min(s.at(0.0, depth + 1.9).z)),
					Vec3::new(cx + 0.35, cy, s.at(0.0, depth).z.max(s.at(0.0, depth + 1.9).z))
				);
				continue;
			}
			b.deco(
				Cuboid::new(cw - 0.08, rh - 0.06, 0.03).into(),
				m,
				Transform::from_xyz(front.x, cy, front.z).with_rotation(rot)
			);
			// Latch handle and a card slot for the name.
			let latch = s.at(cx + cw * 0.3, depth + 0.07);
			b.deco(
				Cuboid::new(0.04, 0.18, 0.05).into(),
				&kit.rust.handle,
				Transform::from_xyz(latch.x, cy, latch.z).with_rotation(rot)
			);
			let card = s.at(cx - cw * 0.15, depth + 0.035);
			b.deco(
				Cuboid::new(0.12, 0.07, 0.01).into(),
				&kit.paper[rng.below(kit.paper.len())],
				Transform::from_xyz(card.x, cy + rh * 0.3, card.z).with_rotation(rot)
			);
		}
	}
	(bx0, bx1)
}

/// Two steel post-mortem tables under their lamps.
pub(super) fn post_mortem_tables(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	mid: f32
) {
	let m = &kit.metal;
	let face = s.face_in();
	for (i, dx) in [-2.2f32, 2.2].iter().enumerate() {
		let c = s.at(mid + dx, 3.3);
		if !claim(plan, c, Vec2::new(0.5, 1.2)) {
			continue;
		}
		let along = Quat::from_rotation_y(face + rng.range(-0.08, 0.08));
		b.deco(
			Cylinder::new(0.14, 0.78).into(),
			m,
			Transform::from_translation(c + Vec3::Y * 0.39)
		);
		b.deco(
			Cuboid::new(0.6, 0.05, 0.6).into(),
			m,
			Transform::from_translation(c + Vec3::Y * 0.025)
		);
		b.invisible(c + Vec3::new(-0.45, 0.0, -0.45), c + Vec3::new(0.45, 0.9, 0.45));
		// The top: a shallow steel tray with a lip, and the drain at the foot.
		let t = c + Vec3::Y * 0.84;
		b.deco(
			Cuboid::new(0.76, 0.04, 2.1).into(),
			m,
			Transform::from_translation(t).with_rotation(along)
		);
		for side in [-1.0f32, 1.0] {
			b.deco(
				Cuboid::new(0.03, 0.06, 2.1).into(),
				m,
				Transform::from_translation(t + along * Vec3::new(side * 0.37, 0.04, 0.0)).with_rotation(along)
			);
		}
		b.deco(
			Cylinder::new(0.04, 0.01).into(),
			&kit.rust.handle,
			Transform::from_translation(t + along * Vec3::new(0.0, 0.025, 0.95))
		);
		if i == 1 {
			shrouded(b, kit, t + Vec3::Y * 0.03, face + rng.range(-0.1, 0.1));
		}
		// An examination lamp over each, on a stalk from the ceiling.
		let hub = Vec3::new(c.x, s.ceil, c.z);
		let lamp = c + Vec3::Y * 2.2;
		b.rod(hub, lamp + Vec3::Y * 0.1, 0.02, m);
		b.deco(
			ConicalFrustum {
				radius_top:    0.08,
				radius_bottom: 0.3,
				height:        0.14
			}
			.mesh()
			.resolution(24)
			.into(),
			m,
			Transform::from_translation(lamp)
		);
	}
}

/// A hanging scale, and a long steel sink and drainer against the far end wall.
pub(super) fn scale_and_sink(
	b: &mut Builder,
	kit: &Kit,
	plan: &mut Plan,
	s: &Side,
	mid: f32
) {
	let m = &kit.metal;
	// A hanging scale, its dish swinging empty.
	let sc = s.at(mid + 4.6, 2.6);
	b.rod(Vec3::new(sc.x, s.ceil, sc.z), sc + Vec3::Y * 1.55, 0.01, m);
	b.deco(
		Cylinder::new(0.13, 0.16).into(),
		m,
		Transform::from_translation(sc + Vec3::Y * 1.45)
	);
	for a in [0.0f32, 2.1, 4.2] {
		b.rod(
			sc + Vec3::Y * 1.36,
			sc + Vec3::new(a.cos() * 0.2, 1.05, a.sin() * 0.2),
			0.004,
			m
		);
	}
	b.deco(
		ConicalFrustum {
			radius_top:    0.22,
			radius_bottom: 0.12,
			height:        0.08
		}
		.mesh()
		.resolution(24)
		.into(),
		m,
		Transform::from_translation(sc + Vec3::Y * 1.02)
	);
	// A long steel sink and drainer against the far end wall.
	let sink = Vec3::new(s.x1 - 0.35, s.y, s.at(0.0, 2.6).z);
	if claim(plan, sink, Vec2::new(0.35, 1.0)) {
		slab_box(
			b,
			sink + Vec3::new(-0.3, 0.0, -1.0),
			sink + Vec3::new(0.3, 0.9, 1.0),
			m,
			true
		);
		b.deco(
			Cuboid::new(0.5, 0.02, 0.7).into(),
			&kit.rust.handle,
			Transform::from_translation(sink + Vec3::new(0.0, 0.905, -0.4))
		);
		b.rod(
			sink + Vec3::new(0.25, 0.9, -0.4),
			sink + Vec3::new(0.25, 1.25, -0.4),
			0.015,
			m
		);
		b.rod(
			sink + Vec3::new(0.25, 1.25, -0.4),
			sink + Vec3::new(0.05, 1.2, -0.4),
			0.015,
			m
		);
	}
}

/// Gurneys, one of them occupied, a drain between the tables, and the usual leftovers.
pub(super) fn gurneys_and_leftovers(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	mid: f32
) {
	let face = s.face_in();
	// Gurneys, one of them occupied.
	for (j, (dx, r)) in [(-1.0f32, 5.6f32), (4.0, 5.4)].iter().enumerate() {
		let at = s.at(mid + dx, *r);
		let yaw = face + FRAC_PI_2 + rng.range(-0.3, 0.3);
		if bed(b, kit, rng, plan, at, yaw) && j == 0 {
			shrouded(b, kit, at + Vec3::Y * 0.62, yaw);
		}
	}
	// A drain in the floor between the tables, and the usual leftovers.
	b.deco(
		Cylinder::new(0.12, 0.01).into(),
		&kit.rust.handle,
		Transform::from_translation(s.at(mid, 3.3) + Vec3::Y * 0.006)
	);
	put(
		b,
		plan,
		&kit.props.cart,
		s.at(mid - 4.4, 3.0),
		face + rng.range(-0.5, 0.5),
		Vec2::new(0.64, 0.38),
		0.96,
		true
	);
	put(
		b,
		plan,
		&kit.props.bin,
		s.at(mid + 1.0, 0.4),
		face,
		Vec2::new(0.93, 0.28),
		0.9,
		true
	);
	put(
		b,
		plan,
		&kit.props.bleach,
		s.at(mid + 5.4, 0.4),
		face,
		Vec2::splat(0.12),
		0.3,
		false
	);
}

/// The boiler room: two big riveted boilers on plinths, their flues going up
/// through the ceiling, pipes everywhere, and one pilot light still burning.
pub(super) fn boiler(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
	let (m, rust) = (&kit.metal, &kit.rust.handle);
	let along = Quat::from_rotation_z(FRAC_PI_2);
	let mid = (s.x0 + s.x1) * 0.5 + 1.0;
	for (i, dx) in [-3.4f32, 2.2].iter().enumerate() {
		let c = s.at(mid + dx, 1.9);
		if !claim(plan, c, Vec2::new(2.0, 1.15)) {
			continue;
		}
		// Plinth, then the drum lying on it.
		b.wall(c + Vec3::new(-1.8, 0.0, -0.8), c + Vec3::new(1.8, 0.3, 0.8), &kit.raw);
		let drum = c + Vec3::Y * 1.25;
		b.deco(
			Cylinder::new(0.92, 3.3).mesh().resolution(32).into(),
			rust,
			Transform::from_translation(drum).with_rotation(along)
		);
		b.invisible(c + Vec3::new(-1.7, 0.3, -0.95), c + Vec3::new(1.7, 2.2, 0.95));
		for e in [-1.0f32, 1.0] {
			// Domed ends with bands of rivets.
			b.deco(
				Sphere::new(0.92).mesh().uv(24, 12).into(),
				rust,
				Transform::from_translation(drum + Vec3::X * e * 1.65).with_scale(Vec3::new(0.25, 1.0, 1.0))
			);
			b.deco(
				Torus::new(0.88, 0.95).into(),
				m,
				Transform::from_translation(drum + Vec3::X * e * 1.2).with_rotation(along)
			);
		}
		// The burner door at the front, and a gauge.
		let front = s.at(mid + dx - 1.95, 1.9) + Vec3::Y * 0.9;
		b.deco(
			Cuboid::new(0.12, 0.6, 0.6).into(),
			m,
			Transform::from_translation(front)
		);
		let gauge = drum + Vec3::new(0.4, 0.95, 0.0);
		b.rod(drum + Vec3::Y * 0.9, gauge, 0.02, m);
		b.deco(
			Cylinder::new(0.1, 0.05).into(),
			m,
			Transform::from_translation(gauge + Vec3::Y * 0.03)
		);
		// Flue up into the ceiling.
		let flue = drum + Vec3::new(1.0, 0.85, 0.0);
		b.deco(
			Cylinder::new(0.2, s.ceil - flue.y).into(),
			m,
			Transform::from_xyz(flue.x, (flue.y + s.ceil) * 0.5, flue.z)
		);
		if i == 0 {
			// Somehow, the pilot light is still lit.
			b.commands.spawn((
				PointLight {
					color: Color::srgb(1.0, 0.45, 0.12),
					intensity: 2_500.0,
					range: 6.0,
					radius: 0.05,
					shadow_maps_enabled: false,
					..default()
				},
				Transform::from_translation(front + Vec3::new(-0.25, -0.25, 0.0))
			));
		}
	}
	// Pipes along the ceiling and down the walls.
	let pz = [s.at(0.0, 0.25).z, s.at(0.0, 0.45).z, s.at(0.0, 3.6).z];
	for (j, z) in pz.iter().enumerate() {
		let y = s.ceil - 0.25 - j as f32 * 0.22;
		b.rod(
			Vec3::new(s.x0 + 0.3, y, *z),
			Vec3::new(s.x1 - 0.3, y, *z),
			0.07 + j as f32 * 0.02,
			if j == 2 { rust } else { m }
		);
	}
	for x in [s.x0 + 1.0, mid, s.x1 - 1.6] {
		let z = s.at(0.0, 0.25).z;
		b.rod(Vec3::new(x, s.y, z), Vec3::new(x, s.ceil - 0.25, z), 0.06, m);
	}
	for (scene, dr, half, h) in [
		(&kit.props.toolbox, 4.3f32, Vec2::splat(0.25), 0.3),
		(&kit.props.jerrycan, 4.6, Vec2::splat(0.2), 0.45),
		(&kit.props.ladder, 0.35, Vec2::new(0.25, 0.1), 2.0),
		(&kit.props.fuse_box, 0.15, Vec2::new(0.3, 0.12), 0.6)
	] {
		let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
		put(
			b,
			plan,
			scene,
			s.at(x, dr),
			s.face_in() + rng.range(-0.3, 0.3),
			half,
			h,
			true
		);
	}
	for _ in 0..3 {
		let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
		put(
			b,
			plan,
			&kit.props.steel_shelves,
			s.at(x, 4.9),
			s.face_in() + PI,
			Vec2::new(0.6, 0.25),
			1.8,
			true
		);
	}
}
