//! The dead vehicles in the car park: ambulances, covered cars, and the junk around them.

use bevy::prelude::*;

use super::VEHICLES;
use crate::{
	textures::Rng,
	world::{Builder, Mat}
};

pub(super) struct Paint {
	pub(super) white:  Handle<StandardMaterial>,
	pub(super) red:    Handle<StandardMaterial>,
	pub(super) glass:  Handle<StandardMaterial>,
	pub(super) tyre:   Handle<StandardMaterial>,
	pub(super) blue:   Handle<StandardMaterial>,
	pub(super) chrome: Handle<StandardMaterial>
}

/// A part of a vehicle: `local` centre and size in its own frame (front is -Z).
fn part(
	b: &mut Builder,
	at: Vec3,
	rot: Quat,
	local: Vec3,
	size: Vec3,
	mat: &Handle<StandardMaterial>
) {
	b.deco(
		Cuboid::new(size.x, size.y, size.z).into(),
		mat,
		Transform::from_translation(at + rot * local).with_rotation(rot)
	);
}

fn wheel(
	b: &mut Builder,
	at: Vec3,
	rot: Quat,
	local: Vec3,
	r: f32,
	p: &Paint
) {
	let spin = rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
	b.deco(
		Cylinder::new(r, 0.26).into(),
		&p.tyre,
		Transform::from_translation(at + rot * local).with_rotation(spin)
	);
	b.deco(
		Cylinder::new(r * 0.55, 0.27).into(),
		&p.chrome,
		Transform::from_translation(at + rot * local).with_rotation(spin)
	);
}

/// A boxy old ambulance. `sag` drops one front corner (a flat), `open` swings the back doors.
pub(super) fn ambulance(
	b: &mut Builder,
	rng: &mut Rng,
	p: &Paint,
	rust: &Mat,
	pos: Vec3,
	yaw: f32,
	sag: f32,
	open: bool
) {
	VEHICLES.lock().unwrap().push((pos, yaw, Vec3::new(2.3, 2.7, 5.6)));
	let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(sag * 0.06) * Quat::from_rotation_x(-sag * 0.03);
	let at = pos + Vec3::Y * (0.0 - sag * 0.12);
	// Chassis, hood, cab, the box behind.
	part(b, at, rot, Vec3::new(0.0, 0.5, 0.2), Vec3::new(1.9, 0.22, 5.8), &p.tyre);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 0.95, -2.62),
		Vec3::new(2.0, 0.75, 0.75),
		&p.white
	);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 1.35, -1.8),
		Vec3::new(2.05, 1.55, 0.95),
		&p.white
	);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 1.7, 0.95),
		Vec3::new(2.25, 2.25, 4.1),
		&p.white
	);
	// Windscreen (cracked dark glass), side windows, the grille and bumper.
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 1.75, -2.28),
		Vec3::new(1.8, 0.62, 0.04),
		&p.glass
	);
	for sx in [-1.0, 1.0] {
		part(
			b,
			at,
			rot,
			Vec3::new(sx * 1.03, 1.75, -1.8),
			Vec3::new(0.03, 0.55, 0.7),
			&p.glass
		);
	}
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 0.92, -3.0),
		Vec3::new(1.4, 0.45, 0.04),
		&p.chrome
	);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 0.55, -3.05),
		Vec3::new(2.05, 0.2, 0.14),
		&p.chrome
	);
	// The red band all round, and red crosses on the sides and roof.
	for sx in [-1.0, 1.0] {
		part(
			b,
			at,
			rot,
			Vec3::new(sx * 1.13, 1.35, 0.95),
			Vec3::new(0.02, 0.24, 4.1),
			&p.red
		);
		part(
			b,
			at,
			rot,
			Vec3::new(sx * 1.03, 1.1, -1.8),
			Vec3::new(0.02, 0.24, 0.95),
			&p.red
		);
		part(
			b,
			at,
			rot,
			Vec3::new(sx * 1.135, 2.15, 1.3),
			Vec3::new(0.02, 0.7, 0.22),
			&p.red
		);
		part(
			b,
			at,
			rot,
			Vec3::new(sx * 1.135, 2.15, 1.3),
			Vec3::new(0.02, 0.22, 0.7),
			&p.red
		);
	}
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 2.835, 1.3),
		Vec3::new(0.9, 0.02, 0.28),
		&p.red
	);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 2.835, 1.3),
		Vec3::new(0.28, 0.02, 0.9),
		&p.red
	);
	// The light bar on the cab: dead, one lens smashed out.
	part(
		b,
		at,
		rot,
		Vec3::new(-0.45, 2.2, -1.9),
		Vec3::new(0.7, 0.14, 0.25),
		&p.red
	);
	part(
		b,
		at,
		rot,
		Vec3::new(0.45, 2.2, -1.9),
		Vec3::new(0.7, 0.14, 0.25),
		&p.blue
	);
	// Back doors: shut, or hanging open off their hinges.
	for sx in [-1.0f32, 1.0] {
		if open {
			let swing = Quat::from_rotation_y(sx * rng.range(1.2, 1.9));
			let hinge = Vec3::new(sx * 1.1, 1.7, 3.0);
			let r = rot * swing;
			b.deco(
				Cuboid::new(1.08, 2.1, 0.05).into(),
				&p.white,
				Transform::from_translation(at + rot * hinge + r * Vec3::new(-sx * 0.54, 0.0, 0.03)).with_rotation(r)
			);
		} else {
			part(
				b,
				at,
				rot,
				Vec3::new(sx * 0.55, 1.7, 3.02),
				Vec3::new(1.06, 2.1, 0.04),
				&p.white
			);
		}
	}
	if open {
		// Inside: the dark, and a stretcher half out.
		part(
			b,
			at,
			rot,
			Vec3::new(0.0, 1.7, 2.95),
			Vec3::new(2.0, 2.0, 0.02),
			&p.glass
		);
		part(
			b,
			at,
			rot,
			Vec3::new(0.2, 0.95, 3.3),
			Vec3::new(0.6, 0.08, 1.4),
			&p.chrome
		);
	}
	// Rust bubbling out along the sills and round the arches.
	for _ in 0..7 {
		let z = rng.range(-2.6, 2.8);
		let sx = if rng.chance(0.5) { -1.0 } else { 1.0 };
		let w = rng.range(0.25, 0.8);
		part(
			b,
			at,
			rot,
			Vec3::new(sx * 1.131, rng.range(0.7, 1.05), z),
			Vec3::new(0.02, rng.range(0.12, 0.35), w),
			&rust.handle
		);
	}
	for (x, z) in [(-1.0, -2.2), (1.0, -2.2), (-1.0, 1.8), (1.0, 1.8)] {
		wheel(b, at, rot, Vec3::new(x, 0.42, z), 0.42, p);
	}
	// Something to walk into: an axis-aligned box round it.
	let (hx, hz) = if (yaw.sin()).abs() > 0.7 {
		(3.1, 1.15)
	} else {
		(1.15, 3.1)
	};
	b.invisible(pos - Vec3::new(hx, 0.0, hz), pos + Vec3::new(hx, 2.8, hz));
}

/// A real car (a Poly Haven scan) under a dusty tarp, left where it was parked. Without
/// wheels it sits down on its hubs, the tarp nearly touching the ground.
pub(super) fn covered_car(
	b: &mut Builder,
	assets: &AssetServer,
	rng: &mut Rng,
	pos: Vec3,
	yaw: f32,
	wheels: bool
) {
	VEHICLES.lock().unwrap().push((pos, yaw, Vec3::new(1.8, 1.45, 4.3)));
	let path = "models/covered_car/covered_car.gltf";
	let prim = |mesh: usize| assets.load::<Mesh>(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path));
	let mat = |index: usize| {
		assets.load::<StandardMaterial>(
			GltfAssetLabel::Material {
				index,
				is_scale_inverted: false
			}
			.from_asset(path)
		)
	};
	// Settled unevenly: a little roll and pitch, lower without its wheels.
	let rot = Quat::from_rotation_y(yaw)
		* Quat::from_rotation_x(rng.range(-0.025, 0.025))
		* Quat::from_rotation_z(rng.range(-0.03, 0.03));
	let at = pos - Vec3::Y * if wheels { 0.0 } else { 0.24 };
	let root = b
		.commands
		.spawn((
			Transform::from_translation(at).with_rotation(rot),
			Visibility::default()
		))
		.id();
	let body = b
		.commands
		.spawn((
			Mesh3d(prim(4)),
			MeshMaterial3d(mat(1)),
			Transform::from_xyz(0.04, 0.0, 0.04)
		))
		.id();
	b.commands.entity(root).add_child(body);
	if wheels {
		for (m, mi, t) in [
			(0, 0, Vec3::new(0.76, 0.3, 1.28)),
			(1, 1, Vec3::new(-0.68, 0.3, 1.28)),
			(2, 1, Vec3::new(-0.67, 0.3, -1.3)),
			(3, 0, Vec3::new(0.75, 0.3, -1.3))
		] {
			let w = b
				.commands
				.spawn((Mesh3d(prim(m)), MeshMaterial3d(mat(mi)), Transform::from_translation(t)))
				.id();
			b.commands.entity(root).add_child(w);
		}
	}
	let (hx, hz) = if (yaw.sin()).abs() > 0.7 {
		(2.2, 0.92)
	} else {
		(0.92, 2.2)
	};
	b.invisible(pos - Vec3::new(hx, 0.0, hz), pos + Vec3::new(hx, 1.4, hz));
}

/// Loose tyres and rusted rims lying about.
pub(super) fn junk(
	b: &mut Builder,
	assets: &AssetServer,
	rng: &mut Rng,
	around: Vec3,
	n: usize
) {
	for i in 0..n {
		let name = if i % 2 == 0 { "old_tyre" } else { "rusted_wheel_rim_01" };
		let path = format!("models/{name}/{name}.gltf");
		let mesh = assets.load::<Mesh>(
			GltfAssetLabel::Primitive {
				mesh:      0,
				primitive: 0
			}
			.from_asset(path.clone())
		);
		let mat = assets.load::<StandardMaterial>(
			GltfAssetLabel::Material {
				index:             0,
				is_scale_inverted: false
			}
			.from_asset(path)
		);
		let a = rng.range(0.0, std::f32::consts::TAU);
		let d = rng.range(2.6, 4.2);
		let p = around + Vec3::new(a.cos() * d, 0.0, a.sin() * d);
		// Most lie flat; the odd one leans on its edge.
		let flat = rng.chance(0.75);
		let r = if name == "old_tyre" { 0.3 } else { 0.2 };
		let (y, rot) = if flat {
			(
				0.08,
				Quat::from_rotation_y(rng.f() * 6.28) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
			)
		} else {
			(
				r - 0.02,
				Quat::from_rotation_y(rng.f() * 6.28) * Quat::from_rotation_z(rng.range(-0.15, 0.15))
			)
		};
		b.commands.spawn((
			Mesh3d(mesh),
			MeshMaterial3d(mat),
			Transform::from_xyz(p.x, y, p.z).with_rotation(rot)
		));
	}
}

/// A rotting saloon car.
#[allow(dead_code)]
fn car(
	b: &mut Builder,
	rng: &mut Rng,
	p: &Paint,
	body: &Handle<StandardMaterial>,
	rust: &Mat,
	pos: Vec3,
	yaw: f32,
	wheels: bool
) {
	VEHICLES.lock().unwrap().push((pos, yaw, Vec3::new(1.8, 1.45, 4.3)));
	let rot = Quat::from_rotation_y(yaw);
	let at = pos - Vec3::Y * if wheels { 0.0 } else { 0.32 };
	part(b, at, rot, Vec3::new(0.0, 0.68, 0.0), Vec3::new(1.75, 0.62, 4.4), body);
	part(b, at, rot, Vec3::new(0.0, 1.2, 0.25), Vec3::new(1.5, 0.45, 2.1), body);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 1.2, 0.25),
		Vec3::new(1.52, 0.34, 1.9),
		&p.glass
	);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 0.5, -2.22),
		Vec3::new(1.7, 0.16, 0.1),
		&p.chrome
	);
	part(
		b,
		at,
		rot,
		Vec3::new(0.0, 0.5, 2.22),
		Vec3::new(1.7, 0.16, 0.1),
		&p.chrome
	);
	for _ in 0..5 {
		let sx = if rng.chance(0.5) { -1.0 } else { 1.0 };
		part(
			b,
			at,
			rot,
			Vec3::new(sx * 0.881, rng.range(0.5, 0.85), rng.range(-1.9, 1.9)),
			Vec3::new(0.02, rng.range(0.15, 0.4), rng.range(0.3, 0.9)),
			&rust.handle
		);
	}
	if wheels {
		for (x, z) in [(-0.82, -1.35), (0.82, -1.35), (-0.82, 1.35), (0.82, 1.35)] {
			wheel(b, at, rot, Vec3::new(x, 0.34, z), 0.34, p);
		}
	}
	let (hx, hz) = if (yaw.sin()).abs() > 0.7 {
		(2.3, 0.95)
	} else {
		(0.95, 2.3)
	};
	b.invisible(pos - Vec3::new(hx, 0.0, hz), pos + Vec3::new(hx, 1.5, hz));
}
