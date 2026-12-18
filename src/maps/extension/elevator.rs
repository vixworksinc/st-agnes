//! The lift shaft, its doors and cab.

use super::*;

/// The lift car, stuck at the ground floor with its doors forced: a roof hatch
/// you can push open and climb through, then a service ladder up the shaft wall
/// to the first floor's landing. Above that the ladder has torn away.
pub(super) fn elevator(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext
) {
	let (x0, x1, z0, z1, top) = (SH_X0 + 0.05, SH_X1 - 0.05, SH_Z0 + 0.06, SH_Z1 - 0.06, 2.5);
	// Everything of the car rides the shaft once the power is on (see `lift`): its parts hang
	// off one root so they move together, and its colliders are remembered (car-local).
	let mut parts: Vec<Entity> = Vec::new();
	let mut junk: Vec<Entity> = Vec::new();
	let mut cables: Vec<(Entity, f32)> = Vec::new();
	let col0 = b.colliders.len();
	car_shell(b, kit, rng, (x0, x1, z0, z1, top), &mut parts, &mut junk);

	// Ceiling with the hatch hole.
	let (hx0, hx1, hz0, hz1) = (-13.9, -13.15, 2.45, 3.2);
	let (hinge, hatch_col) = car_roof(
		b,
		kit,
		(x0, x1, z0, z1, top),
		(hx0, hx1, hz0, hz1),
		&mut parts,
		&mut cables
	);
	let car_cols: Vec<(usize, Aabb)> = (col0..b.colliders.len()).map(|i| (i, b.colliders[i])).collect();
	let car = b
		.commands
		.spawn((Transform::default(), Visibility::default(), crate::lift::CarRoot))
		.id();
	b.commands.entity(car).add_children(&parts);

	let (lz0, lz1) = shaft_ladder(b, kit, top, &mut junk);

	let (hatch_prompt, ladder_prompt) = story_prompts(b, (hx0, hx1, hz0, hz1), top);
	let (doors, door_col, door_prompt) = ground_lift_doors(b, kit);
	ext.shaft = Some(crate::lift::Shaft {
		car,
		car_cols,
		cables,
		junk,
		junk_cols: Vec::new()
	});
	b.commands.insert_resource(crate::story::Elevator {
		doors,
		door_col,
		door_prompt,
		doors_open: false,
		hinge,
		hatch_col,
		hatch_open: false,
		hatch_prompt,
		ladder_prompt,
		car_floor: Vec3::new((hx0 + hx1) * 0.5, 0.08, (hz0 + hz1) * 0.5),
		roof: Vec3::new(-14.45, top + 0.09, 1.75),
		// Low on the ladder: the working car (once the power's on) can stand just above.
		ladder_top: Vec3::new(SH_X0 + 0.35, LEVEL - 2.0, (lz0 + lz1) * 0.5),
		landing: Vec3::new(X0 + 0.9, LEVEL, (SH_DOOR.0 + SH_DOOR.1) * 0.5)
	});
}

/// The car: floor, walls, doorway, jammed doors and the rubbish inside.
fn car_shell(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	car: (f32, f32, f32, f32, f32),
	parts: &mut Vec<Entity>,
	junk: &mut Vec<Entity>
) {
	let m = &kit.metal;
	let (x0, x1, z0, z1, top) = car;
	// Floor, back, sides, front either side of the doorway, header.
	parts.push(b.wall(Vec3::new(x0, 0.0, z0), Vec3::new(x1, 0.08, z1), &kit.grate));
	parts.push(b.solid(Vec3::new(x0, 0.0, z1 - 0.04), Vec3::new(x1, top, z1), m));
	parts.push(b.solid(Vec3::new(x0, 0.0, z0), Vec3::new(x0 + 0.04, top, z1), m));
	parts.push(b.solid(Vec3::new(x0, 0.0, z0), Vec3::new(x1, top, z0 + 0.04), m));
	// Front, facing the hall: the doorway between.
	parts.push(b.solid(Vec3::new(x1 - 0.04, 0.0, z0), Vec3::new(x1, top, SH_DOOR.0), m));
	parts.push(b.solid(Vec3::new(x1 - 0.04, 0.0, SH_DOOR.1), Vec3::new(x1, top, z1), m));
	parts.push(b.solid(Vec3::new(x1 - 0.04, 2.2, SH_DOOR.0), Vec3::new(x1, top, SH_DOOR.1), m));
	// Car doors, jammed half open.
	for (a, c) in [
		(SH_DOOR.0 - 0.02, SH_DOOR.0 + 0.3),
		(SH_DOOR.1 - 0.28, SH_DOOR.1 + 0.02)
	] {
		let e = b.deco(
			Cuboid::new(0.03, 2.15, c - a).into(),
			m,
			Transform::from_xyz(x1 - 0.08, 1.1, (a + c) * 0.5)
		);
		parts.push(e);
		junk.push(e);
	}
	// Inside: handrail, the button panel, a dead light, rubbish on the floor.
	parts.push(b.rod(
		Vec3::new(x0 + 0.3, 0.95, z1 - 0.1),
		Vec3::new(x1 - 0.3, 0.95, z1 - 0.1),
		0.018,
		m
	));
	let e = b.deco(
		Cuboid::new(0.02, 0.5, 0.18).into(),
		m,
		Transform::from_xyz(x1 - 0.05, 1.25, SH_DOOR.0 - 0.3)
	);
	parts.push(e);
	junk.push(e);
	for k in 0..4 {
		let e = b.deco(
			Cylinder::new(0.016, 0.01).into(),
			&kit.metal,
			Transform::from_xyz(x1 - 0.065, 1.08 + k as f32 * 0.09, SH_DOOR.0 - 0.3)
				.with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
		);
		parts.push(e);
		junk.push(e);
	}
	parts.push(b.deco(
		Cuboid::new(0.6, 0.04, 0.25).into(),
		m,
		Transform::from_xyz((x0 + x1) * 0.5 + 0.4, top - 0.06, (z0 + z1) * 0.5 - 0.5)
	));
	for _ in 0..8 {
		let p = Vec3::new(rng.range(x0 + 0.2, x1 - 0.2), 0.085, rng.range(z0 + 0.3, z1 - 0.2));
		let t = Transform::from_translation(p).with_scale(Vec3::splat(rng.range(0.04, 0.12)));
		let e = b
			.commands
			.spawn((
				Mesh3d(kit.rocks[rng.below(kit.rocks.len())].clone()),
				MeshMaterial3d(kit.rubble.clone()),
				t
			))
			.id();
		parts.push(e);
	}
}

/// The car roof with its hatch hole, the hatch itself, and the cables up into the dark.
/// Returns the hatch hinge and its collider index.
fn car_roof(
	b: &mut Builder,
	kit: &Kit,
	car: (f32, f32, f32, f32, f32),
	hatch: (f32, f32, f32, f32),
	parts: &mut Vec<Entity>,
	cables: &mut Vec<(Entity, f32)>
) -> (Entity, usize) {
	let m = &kit.metal;
	let (x0, x1, z0, z1, top) = car;
	let (hx0, hx1, hz0, hz1) = hatch;
	let mut ceil = |b: &mut Builder, a: Vec3, c: Vec3| {
		let e = b.solid(a, c, m);
		b.commands.entity(e).insert(crate::ending::CarRoof);
		parts.push(e);
	};
	ceil(b, Vec3::new(x0, top, z0), Vec3::new(hx0, top + 0.08, z1));
	ceil(b, Vec3::new(hx1, top, z0), Vec3::new(x1, top + 0.08, z1));
	ceil(b, Vec3::new(hx0, top, z0), Vec3::new(hx1, top + 0.08, hz0));
	ceil(b, Vec3::new(hx0, top, hz1), Vec3::new(hx1, top + 0.08, z1));
	// The hatch: hinged on its east edge; a collider over the hole until it's open.
	let hinge = b
		.commands
		.spawn((
			Transform::from_xyz(hx1, top + 0.08, (hz0 + hz1) * 0.5),
			Visibility::default()
		))
		.id();
	let panel = b
		.commands
		.spawn((
			crate::ending::CarRoof,
			Mesh3d(b.meshes.add(Cuboid::new(hx1 - hx0, 0.03, hz1 - hz0))),
			MeshMaterial3d(m.clone()),
			Transform::from_xyz(-(hx1 - hx0) * 0.5, 0.0, 0.0)
		))
		.id();
	b.commands.entity(hinge).add_child(panel);
	parts.push(hinge);
	let hatch_col = b.colliders.len();
	b.colliders
		.push(Aabb::new(Vec3::new(hx0, top, hz0), Vec3::new(hx1, top + 0.08, hz1)));
	// On the roof: the crosshead and hoist cables running up into the dark.
	parts.push(b.deco(
		Cuboid::new(x1 - x0, 0.14, 0.16).into(),
		&kit.rust.handle,
		Transform::from_xyz((x0 + x1) * 0.5, top + 0.15, z1 - 0.45)
	));
	for dx in [-0.3, -0.1, 0.1, 0.3] {
		let x = (x0 + x1) * 0.5 + dx;
		let (a, c) = (top + 0.2, LEVEL * FLOORS as f32 - 0.5);
		let e = b.rod(
			Vec3::new(x, a, z1 - 0.45),
			Vec3::new(x, c, z1 - 0.45),
			0.008,
			&kit.metal
		);
		cables.push((e, c - a));
	}
	(hinge, hatch_col)
}

/// Service ladder on the back (west) wall, from the car roof to just above the first floor.
/// Returns its two rail z positions.
fn shaft_ladder(
	b: &mut Builder,
	kit: &Kit,
	top: f32,
	junk: &mut Vec<Entity>
) -> (f32, f32) {
	// Service ladder on the back (west) wall, from the car roof to just above the first floor.
	let lx = SH_X0 + 0.06;
	let (lz0, lz1) = (2.3, 2.76);
	// The rails end just under the first floor: the working car (from floor 1 up) stops above.
	let ladder_top = LEVEL - 0.15;
	for z in [lz0, lz1] {
		junk.push(b.rod(
			Vec3::new(lx, top + 0.08, z),
			Vec3::new(lx, ladder_top, z),
			0.016,
			&kit.rust.handle
		));
		// Torn off above: a bent stub.
		junk.push(b.rod(
			Vec3::new(lx, ladder_top, z),
			Vec3::new(lx + 0.18, ladder_top + 0.3, z + (z - 2.53) * 0.6),
			0.016,
			&kit.rust.handle
		));
	}
	let mut y = top + 0.35;
	while y < ladder_top {
		junk.push(b.rod(Vec3::new(lx, y, lz0), Vec3::new(lx, y, lz1), 0.012, &kit.rust.handle));
		y += 0.3;
	}
	// A length of the old ladder still hangs from one bolt much higher up.
	let hang = Vec3::new(lx + 0.1, LEVEL * 2.0 + 1.2, 2.53);
	for (dz, tilt) in [(-0.23, 0.25), (0.23, 0.25)] {
		junk.push(b.rod(
			hang + Vec3::new(0.0, 0.0, dz),
			hang + Vec3::new(0.5 * tilt, -1.6, dz + 0.1),
			0.016,
			&kit.rust.handle
		));
	}
	let zone = Aabb::new(
		Vec3::new(SH_X0, top - 0.4, lz0 - 0.15),
		Vec3::new(SH_X0 + 0.7, ladder_top - 0.2, lz1 + 0.15)
	);
	b.commands.insert_resource(crate::world::Ladders(vec![zone]));
	(lz0, lz1)
}

/// What the story needs to drive the hatch and the climb: (hatch prompt, ladder prompt).
fn story_prompts(
	b: &mut Builder,
	hatch: (f32, f32, f32, f32),
	top: f32
) -> (Entity, Entity) {
	let (hx0, hx1, hz0, hz1) = hatch;
	// What the story needs to drive the hatch and the climb.
	let hatch_bounds = Aabb::new(
		Vec3::new(hx0 - 0.1, top - 0.3, hz0 - 0.1),
		Vec3::new(hx1 + 0.1, top + 0.4, hz1 + 0.1)
	);
	let hatch_prompt = b
		.commands
		.spawn((
			Transform::from_translation(hatch_bounds.min),
			crate::interact::Interactable {
				prompt: "Push the hatch open".into(),
				bounds: hatch_bounds,
				action: crate::interact::Action::Story(crate::story::StoryAction::Hatch)
			}
		))
		.id();
	let door_bounds = Aabb::new(
		Vec3::new(SH_X0 + 0.8, LEVEL, SH_DOOR.0),
		Vec3::new(X0 + 0.4, LEVEL + 2.2, SH_DOOR.1)
	);
	let ladder_prompt = b
		.commands
		.spawn((
			Transform::from_translation(door_bounds.min),
			crate::interact::Interactable {
				prompt: "Climb down the ladder".into(),
				bounds: door_bounds,
				action: crate::interact::Action::Story(crate::story::StoryAction::ShaftLadder)
			}
		))
		.id();
	(hatch_prompt, ladder_prompt)
}

/// Ground floor landing doors, shut: pried open once you know the stairs are gone.
/// Returns the door entities, their collider index and the prompt.
fn ground_lift_doors(
	b: &mut Builder,
	kit: &Kit
) -> ([Entity; 2], usize, Entity) {
	// Ground floor landing doors, shut: pried open once you know the stairs are gone.
	let mut doors = [Entity::PLACEHOLDER; 2];
	for (i, (a, c)) in [
		(SH_DOOR.0, (SH_DOOR.0 + SH_DOOR.1) * 0.5),
		((SH_DOOR.0 + SH_DOOR.1) * 0.5, SH_DOOR.1)
	]
	.into_iter()
	.enumerate()
	{
		doors[i] = b.deco(
			Cuboid::new(0.04, 2.18, c - a - 0.005).into(),
			&kit.rust.handle,
			Transform::from_xyz(X0 + 0.03, 1.1, (a + c) * 0.5)
		);
	}
	let door_col = b.colliders.len();
	b.colliders.push(Aabb::new(
		Vec3::new(X0 - T, 0.0, SH_DOOR.0),
		Vec3::new(X0 + 0.06, 2.2, SH_DOOR.1)
	));
	let lift_doors = Aabb::new(
		Vec3::new(X0 - T, 0.0, SH_DOOR.0 - 0.1),
		Vec3::new(X0 + 0.12, 2.2, SH_DOOR.1 + 0.1)
	);
	let door_prompt = b
		.commands
		.spawn((
			Transform::from_translation(lift_doors.min),
			crate::interact::Interactable {
				prompt: "Pry the lift doors open".into(),
				bounds: lift_doors,
				action: crate::interact::Action::Story(crate::story::StoryAction::LiftDoors)
			}
		))
		.id();
	(doors, door_col, door_prompt)
}

/// The lift doors on the floors above: shut, rusted in place, a dead call button. (Once the
/// power is on `lift` clears these away and puts working doors in.)
pub(super) fn shut_lift_doors(
	b: &mut Builder,
	kit: &Kit,
	ext: &mut Ext,
	y0: f32
) {
	let mut junk = Vec::new();
	let mid = (SH_DOOR.0 + SH_DOOR.1) * 0.5;
	for (a, c) in [(SH_DOOR.0, mid), (mid, SH_DOOR.1)] {
		junk.push(b.deco(
			Cuboid::new(0.04, 2.18, c - a - 0.006).into(),
			&kit.rust.handle,
			Transform::from_xyz(X0 - 0.06, y0 + 1.1, (a + c) * 0.5)
		));
	}
	let col = b.colliders.len();
	b.colliders.push(Aabb::new(
		Vec3::new(X0 - T, y0, SH_DOOR.0),
		Vec3::new(X0, y0 + 2.2, SH_DOOR.1)
	));
	// Frame, sill, the floor-number plate and the call button.
	junk.push(b.deco(
		Cuboid::new(0.06, 0.1, SH_DOOR.1 - SH_DOOR.0 + 0.2).into(),
		&kit.metal,
		Transform::from_xyz(X0 + 0.01, y0 + 2.25, mid)
	));
	for z in [SH_DOOR.0 - 0.05, SH_DOOR.1 + 0.05] {
		junk.push(b.deco(
			Cuboid::new(0.06, 2.3, 0.1).into(),
			&kit.metal,
			Transform::from_xyz(X0 + 0.01, y0 + 1.15, z)
		));
	}
	junk.push(b.deco(
		Cuboid::new(0.14, 0.03, SH_DOOR.1 - SH_DOOR.0).into(),
		&kit.metal,
		Transform::from_xyz(X0 + 0.02, y0 + 0.015, mid)
	));
	junk.push(b.deco(
		Cuboid::new(0.02, 0.18, 0.1).into(),
		&kit.metal,
		Transform::from_xyz(X0 + 0.02, y0 + 1.2, SH_DOOR.1 + 0.35)
	));
	if let Some(s) = ext.shaft.as_mut() {
		s.junk.extend(junk);
		s.junk_cols.push(col);
	}
}

/// The first floor's lift doors: forced apart, a gap to squeeze through.
pub(super) fn landing_doors(
	b: &mut Builder,
	kit: &Kit,
	ext: &mut Ext,
	y0: f32
) {
	let mut junk = Vec::new();
	for (a, c) in [
		(SH_DOOR.0 - 0.02, SH_DOOR.0 + 0.25),
		(SH_DOOR.1 - 0.25, SH_DOOR.1 + 0.02)
	] {
		junk.push(b.deco(
			Cuboid::new(0.04, 2.18, c - a).into(),
			&kit.metal,
			Transform::from_xyz(X0 - T - 0.03, y0 + 1.1, (a + c) * 0.5)
		));
	}
	// Sill and frame.
	junk.push(b.deco(
		Cuboid::new(0.14, 0.03, SH_DOOR.1 - SH_DOOR.0).into(),
		&kit.metal,
		Transform::from_xyz(X0 - T * 0.5, y0 + 0.015, (SH_DOOR.0 + SH_DOOR.1) * 0.5)
	));
	if let Some(s) = ext.shaft.as_mut() {
		s.junk.extend(junk);
	}
}
