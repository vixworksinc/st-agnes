//! Dressing a room: picks the furnishings for its department.

use super::*;

/// Junk, damage and graffiti for a room.
#[allow(clippy::too_many_arguments)]
pub(super) fn dress_room(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	area: Aabb,
	name: &str,
	door_x: f32,
	open_hall: bool
) {
	let (min, max) = (area.min + Vec3::new(0.6, 0.5, 0.6), area.max - Vec3::new(0.6, 0.0, 0.6));
	let y = min.y;
	let rand_floor = |rng: &mut Rng| floor_point(rng, min, max, y);
	rubble_and_paper(b, kit, rng, open_hall, &rand_floor);
	floor_and_ceiling(b, kit, rng, area, open_hall);
	let y = area.min.y + 0.5 + 0.004;
	// Furniture, laid out for what the room was for (rooms.rs).
	rooms::furnish(b, kit, rng, area, name, door_x, open_hall);
	clutter(b, kit, rng, y, open_hall, &rand_floor);
	dead_lamps(b, kit, rng, area, open_hall, &rand_floor);
	ceiling_chunks(b, kit, rng, open_hall, &rand_floor);
	ceiling_stains(b, kit, rng, area, min, max);
	wall_decals(b, kit, rng, area, min, max, y, door_x, open_hall);
}

/// Anywhere on the floor, but not inside the lift shaft.
fn floor_point(
	rng: &mut Rng,
	min: Vec3,
	max: Vec3,
	y: f32
) -> Vec3 {
	loop {
		let p = Vec3::new(rng.range(min.x, max.x), y, rng.range(min.z, max.z));
		let k = ((y + 0.6) / LEVEL).round() as usize;
		let in_vent = vent_spots(k).iter().any(|(vx, side)| {
			(p.x - vx).abs() < VENT_W + 0.6 && p.z * side > CORR - 0.2 && p.z * side < CORR + VENT_DEPTH + 0.8
		});
		if !in_vent
			&& !(p.x > SHAFT.min.x - 0.5
				&& p.x < SHAFT.max.x + 0.5
				&& p.z > SHAFT.min.z - 0.6
				&& p.z < SHAFT.max.z + 0.5)
		{
			break p;
		}
	}
}

/// Rubble, fallen concrete and paper everywhere.
fn rubble_and_paper(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	open_hall: bool,
	rand_floor: &dyn Fn(&mut Rng) -> Vec3
) {
	// Rubble and fallen concrete.
	for _ in 0..(if open_hall { 40 } else { 22 }) {
		let p = rand_floor(rng);
		let s = rng.range(0.06, 0.35);
		let rock = kit.rocks[(rng.f() * kit.rocks.len() as f32) as usize % kit.rocks.len()].clone();
		b.commands.spawn((
			Mesh3d(rock),
			MeshMaterial3d(kit.rubble.clone()),
			Transform::from_translation(p + Vec3::Y * s * 0.25)
				.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
				.with_scale(Vec3::splat(s))
		));
	}
	// Paper everywhere.
	for _ in 0..30 {
		let p = rand_floor(rng) + Vec3::Y * 0.008;
		let m = kit.paper[(rng.f() * kit.paper.len() as f32) as usize % kit.paper.len()].clone();
		b.commands.spawn((
			Mesh3d(kit.paper_mesh.clone()),
			MeshMaterial3d(m),
			Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))),
			NotShadowCaster
		));
	}
}

/// Floor and ceiling surfaces: tiles or bare damaged concrete underfoot, peeling
/// paint overhead (thin world-mapped skins, kept clear of the lift shaft and the
/// hall's collapse).
fn floor_and_ceiling(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	area: Aabb,
	open_hall: bool
) {
	// Floor and ceiling surfaces: tiles or bare damaged concrete underfoot, peeling
	// paint overhead (thin world-mapped skins, kept clear of the lift shaft and the
	// hall's collapse).
	let mut holes = vec![(
		Vec2::new(SHAFT.min.x - 0.1, SHAFT.min.z - 0.1),
		Vec2::new(SHAFT.max.x + 0.1, SHAFT.max.z + 0.1)
	)];
	if open_hall {
		holes.push((Vec2::new(-4.0, 0.5), Vec2::new(1.5, 5.0)));
	}
	let floor_y = area.min.y + 0.5;
	// Some rooms keep the cracked floor; the rest get the damaged concrete scan.
	let new_floor = rng.chance(0.85);
	let under = &kit.floors[(rng.f() * kit.floors.len() as f32) as usize % kit.floors.len()];
	for (lo, hi) in cut(
		Vec2::new(area.min.x, area.min.z),
		Vec2::new(area.max.x, area.max.z),
		&holes
	) {
		let size = Vec3::new(hi.x - lo.x, 0.004, hi.y - lo.y);
		if size.x < 0.05 || size.z < 0.05 {
			continue;
		}
		let c = Vec3::new((lo.x + hi.x) * 0.5, floor_y + 0.002, (lo.y + hi.y) * 0.5);
		let m = crate::world::box_mesh(size, c, 1.0 / under.tile);
		if new_floor {
			let e = b.deco(m, &under.handle, Transform::from_translation(c));
			b.commands.entity(e).insert(NotShadowCaster);
		}
		let c = Vec3::new(c.x, area.max.y - 0.004, c.z);
		let m = crate::world::box_mesh(size, c, 1.0 / kit.ceiling.tile);
		let e = b.deco(m, &kit.ceiling.handle, Transform::from_translation(c));
		b.commands.entity(e).insert(NotShadowCaster);
	}
}

/// Clutter.
fn clutter(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	y: f32,
	open_hall: bool,
	rand_floor: &dyn Fn(&mut Rng) -> Vec3
) {
	let props = &kit.props;
	let spin = |rng: &mut Rng| rng.range(0.0, std::f32::consts::TAU);
	let rot_y = |a: f32| Quat::from_rotation_y(a);
	// Clutter.
	for _ in 0..(if open_hall { 14 } else { 7 }) {
		let p = Vec3::new(rand_floor(rng).x, y, rand_floor(rng).z);
		let at = Transform::from_translation(p).with_rotation(rot_y(spin(rng)));
		match (rng.f() * 8.0) as i32 {
			0 => prop(b, &props.cardboard, at, Vec2::new(0.19, 0.26), 0.34, true),
			1 => prop(b, &props.crate_, at, Vec2::new(0.24, 0.13), 0.27, true),
			2 => prop(b, &props.can, at, Vec2::ZERO, 0.0, false),
			3 => {
				let t = if rng.chance(0.5) {
					Transform::from_translation(p + Vec3::Y * 0.035)
						.with_rotation(at.rotation * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
				} else {
					at
				};
				prop(b, &props.bleach, t, Vec2::ZERO, 0.0, false)
			}
			4 => prop(b, &props.medkit, at, Vec2::ZERO, 0.0, false),
			5 => prop(b, &props.clipboard, at, Vec2::ZERO, 0.0, false),
			6 => prop(b, &props.binder, at, Vec2::ZERO, 0.0, false),
			7 => {
				let t = Transform::from_translation(p + Vec3::Y * 0.06)
					.with_rotation(at.rotation * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
				prop(b, &props.broom, t, Vec2::ZERO, 0.0, false)
			}
			8 => {
				// A stack of cement bags left by whoever started the repairs.
				let n = 1 + (rng.f() * 3.0) as usize;
				for i in 0..n {
					let t = Transform::from_translation(p + Vec3::Y * (i as f32 * 0.17))
						.with_rotation(at.rotation * rot_y(rng.range(-0.25, 0.25)));
					prop(
						b,
						&props.cement,
						t,
						if i == 0 { Vec2::new(0.23, 0.35) } else { Vec2::ZERO },
						n as f32 * 0.17,
						i == 0
					);
				}
			}
			9 => prop(b, &props.trashbag, at, Vec2::new(0.25, 0.22), 0.5, true),
			10 => {
				// Crutches dropped flat on the floor.
				let t = Transform::from_translation(p + Vec3::Y * 0.16)
					.with_rotation(at.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
				prop(b, &props.crutches, t, Vec2::ZERO, 0.0, false)
			}
			_ => {
				for _ in 0..(1 + (rng.f() * 3.0) as usize) {
					let o = Vec3::new(rng.range(-0.3, 0.3), 0.012, rng.range(-0.3, 0.3));
					prop(
						b,
						&props.tape,
						Transform::from_translation(p + o).with_rotation(rot_y(spin(rng))),
						Vec2::ZERO,
						0.0,
						false
					);
				}
			}
		}
	}
}

/// Dead lamps hanging from the ceiling.
fn dead_lamps(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	area: Aabb,
	open_hall: bool,
	rand_floor: &dyn Fn(&mut Rng) -> Vec3
) {
	let props = &kit.props;
	let spin = |rng: &mut Rng| rng.range(0.0, std::f32::consts::TAU);
	let rot_y = |a: f32| Quat::from_rotation_y(a);
	// Dead lamps hanging from the ceiling.
	for _ in 0..(if open_hall { 3 } else { 1 }) {
		let p = rand_floor(rng);
		prop(
			b,
			&props.lamp,
			Transform::from_translation(Vec3::new(p.x, area.max.y - 0.01, p.z)).with_rotation(rot_y(spin(rng))),
			Vec2::ZERO,
			0.0,
			false
		);
	}
}

/// Chunks of ceiling on the floor.
fn ceiling_chunks(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	open_hall: bool,
	rand_floor: &dyn Fn(&mut Rng) -> Vec3
) {
	for _ in 0..(if open_hall { 5 } else { 2 }) {
		let p = rand_floor(rng);
		let s = Vec3::new(rng.range(0.5, 1.4), rng.range(0.08, 0.2), rng.range(0.4, 1.1));
		b.piece(
			p + Vec3::Y * s.y * 0.5,
			s,
			Quat::from_rotation_y(rng.range(0.0, 6.28)) * Quat::from_rotation_x(rng.range(-0.15, 0.15)),
			&kit.raw,
			p
		);
	}
}

/// Leak stains on the ceiling.
fn ceiling_stains(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	area: Aabb,
	min: Vec3,
	max: Vec3
) {
	// Leak stains on the ceiling, mould and tags on the walls.
	let ceil = area.max.y - 0.01;
	for _ in 0..3 {
		let p = Vec3::new(rng.range(min.x, max.x), ceil, rng.range(min.z, max.z));
		let m = kit.stains[(rng.f() * kit.stains.len() as f32) as usize % kit.stains.len()].clone();
		let s = rng.range(1.0, 2.6);
		b.commands.spawn((
			Mesh3d(b.meshes.add(Rectangle::new(s, s))),
			MeshMaterial3d(m),
			Transform::from_translation(p).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
			NotShadowCaster
		));
	}
}

/// Mould and tags on the walls: not on the window wall, over a doorway or vent, or on the lift shaft.
#[allow(clippy::too_many_arguments)]
fn wall_decals(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	area: Aabb,
	min: Vec3,
	max: Vec3,
	y: f32,
	door_x: f32,
	open_hall: bool
) {
	let walls = [
		(Vec3::new(0.0, 0.0, area.min.z + 0.02), Vec3::Z, true),
		(Vec3::new(0.0, 0.0, area.max.z - 0.02), Vec3::NEG_Z, true),
		(Vec3::new(area.min.x + 0.02 + PART, 0.0, 0.0), Vec3::X, false),
		(Vec3::new(area.max.x - 0.02 - PART, 0.0, 0.0), Vec3::NEG_X, false)
	];
	let north = area.max.z < 0.0;
	let k = ((y + 0.6) / LEVEL).round() as usize;
	for i in 0..5 {
		if open_hall {
			break;
		}
		// Not on the window wall, not over a doorway or vent, not on the lift shaft.
		let pick = (rng.f() * 3.0) as usize;
		let (base, n, along_x) = match pick {
			0 => walls[if north { 1 } else { 0 }],
			1 => walls[2],
			_ => walls[3]
		};
		let mut p = base;
		if along_x {
			p.x = rng.range(min.x, max.x);
			if (p.x - door_x).abs() < 1.6
				|| vent_spots(k)
					.iter()
					.any(|(vx, side)| (*side < 0.0) == north && (p.x - vx).abs() < 1.4)
			{
				continue;
			}
		} else {
			p.z = rng.range(min.z, max.z);
			if p.z > SHAFT.min.z - 1.2 && p.z < SHAFT.max.z + 1.2 && p.x > SHAFT.min.x - 1.0 {
				continue;
			}
		}
		p.y = y + rng.range(0.5, 2.2);
		let (m, size) = if i < 3 {
			(
				kit.tags[(rng.f() * kit.tags.len() as f32) as usize % kit.tags.len()].clone(),
				Vec2::new(rng.range(0.7, 1.6), 0.0)
			)
		} else {
			(
				kit.moulds[(rng.f() * kit.moulds.len() as f32) as usize % kit.moulds.len()].clone(),
				Vec2::new(rng.range(0.8, 1.8), 0.0)
			)
		};
		let size = if i < 3 {
			Vec2::new(size.x, size.x * 0.375)
		} else {
			Vec2::new(size.x, size.x * 0.8)
		};
		let rot = Quat::from_rotation_y(n.x.atan2(n.z));
		b.commands.spawn((
			Mesh3d(b.meshes.add(Rectangle::new(size.x, size.y))),
			MeshMaterial3d(m),
			Transform::from_translation(p + n * 0.006).with_rotation(rot),
			NotShadowCaster
		));
	}
}
