//! Geometry helpers specific to the abandoned map: split walls, broken edges,
//! the corridor doors, decals and rubble meshes.

use std::f32::consts::FRAC_PI_2;

use bevy::{pbr::NotShadowCaster, prelude::*, render::mesh::VertexAttributeValues};

use super::logic::{T, X0};
use crate::{
	textures::{self as tex, Rng},
	world::{Builder, Mat}
};

impl Builder<'_, '_, '_> {
	/// Spawn a shared mesh.
	pub(super) fn inst(
		&mut self,
		mesh: &Handle<Mesh>,
		mat: &Handle<StandardMaterial>,
		t: Transform
	) -> Entity {
		self.commands
			.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t))
			.id()
	}

	pub(super) fn deco_rock(
		&mut self,
		mesh: &Handle<Mesh>,
		mat: &Handle<StandardMaterial>,
		pos: Vec3,
		scale: Vec3,
		rot: Quat
	) {
		self.inst(
			mesh,
			mat,
			Transform::from_translation(pos).with_rotation(rot).with_scale(scale)
		);
	}
}

/// A wall split in two along Z: `inner` on the -Z half, `outer` on the +Z half.
pub(super) fn split_z(
	b: &mut Builder,
	min: Vec3,
	max: Vec3,
	neg: &Mat,
	pos: &Mat
) {
	let mid = (min.z + max.z) / 2.0;
	b.wall(min, Vec3::new(max.x, max.y, mid), neg);
	b.wall(Vec3::new(min.x, min.y, mid), max, pos);
}
/// North-wall version: the room is on the +Z side.
pub(super) fn split_z_neg(
	b: &mut Builder,
	min: Vec3,
	max: Vec3,
	inside: &Mat,
	outside: &Mat
) {
	split_z(b, min, max, outside, inside);
}
/// A wall split along X: `neg` on the -X half, `pos` on the +X half.
pub(super) fn split_x(
	b: &mut Builder,
	min: Vec3,
	max: Vec3,
	neg: &Mat,
	pos: &Mat
) {
	let mid = (min.x + max.x) / 2.0;
	b.wall(min, Vec3::new(mid, max.y, max.z), neg);
	b.wall(Vec3::new(mid, min.y, min.z), max, pos);
}
pub(super) fn split_x_neg(
	b: &mut Builder,
	min: Vec3,
	max: Vec3,
	inside: &Mat,
	outside: &Mat
) {
	split_x(b, min, max, outside, inside);
}

/// Broken concrete teeth and bars along an edge from `a` to `b`.
pub(super) fn jagged_edge(
	b: &mut Builder,
	rng: &mut Rng,
	a: Vec3,
	bb: Vec3,
	raw: &Mat,
	rebar: &Handle<StandardMaterial>
) {
	let n = ((bb - a).length() / 0.12).ceil() as i32;
	for i in 0..n {
		let p = a.lerp(bb, (i as f32 + rng.f()) / n as f32);
		let s = Vec3::new(rng.range(0.08, 0.22), rng.range(0.06, 0.2), T * rng.range(0.5, 1.0));
		b.piece(
			p + Vec3::Y * rng.range(-0.05, 0.05),
			s,
			Quat::from_euler(EulerRot::XYZ, rng.range(-0.3, 0.3), 0.0, rng.range(-0.5, 0.5)),
			raw,
			p
		);
		if rng.chance(0.35) {
			b.polyline(
				&[
					p,
					p + Vec3::new(rng.range(-0.1, 0.1), rng.range(0.15, 0.4), rng.range(-0.15, 0.15))
				],
				0.006,
				rebar
			);
		}
	}
}

/// Ragged edges and bars around the west-wall breach.
/// The double doors from the hall into the wing corridor: a painted steel frame
/// and architrave, one leaf swung wide open, the other
/// hanging off its bottom hinge and leaning into the hall.
pub(super) fn corridor_doors(
	b: &mut Builder,
	z0: f32,
	z1: f32,
	top: f32,
	frame: &Mat,
	wood: &Mat
) {
	let (xo, xi) = (X0 - T, X0);
	let xc = (xo + xi) / 2.0;
	let depth = T + 0.04;
	// Jambs and head, lining the opening.
	for z in [z0 + 0.04, z1 - 0.04] {
		b.piece(
			Vec3::new(xc, top / 2.0, z),
			Vec3::new(depth, top, 0.08),
			Quat::IDENTITY,
			frame,
			Vec3::ZERO
		);
	}
	b.piece(
		Vec3::new(xc, top - 0.05, (z0 + z1) / 2.0),
		Vec3::new(depth, 0.1, z1 - z0),
		Quat::IDENTITY,
		frame,
		Vec3::ZERO
	);
	// Architrave on the hall face.
	for z in [z0 - 0.04, z1 + 0.04] {
		b.piece(
			Vec3::new(xi + 0.015, top / 2.0, z),
			Vec3::new(0.03, top + 0.08, 0.1),
			Quat::IDENTITY,
			frame,
			Vec3::ZERO
		);
	}
	b.piece(
		Vec3::new(xi + 0.015, top + 0.04, (z0 + z1) / 2.0),
		Vec3::new(0.03, 0.1, z1 - z0 + 0.18),
		Quat::IDENTITY,
		frame,
		Vec3::ZERO
	);
	let leaf_w = (z1 - z0) / 2.0 - 0.06;
	let leaf_h = top - 0.15;
	// A leaf hinged at `hinge`, swung open by `a` (0 = shut) into the hall,
	// `dir` = which way it closes along z (+1 from the north jamb, -1 from the south).
	let leaf = |b: &mut Builder, hinge: Vec3, dir: f32, a: f32, lean: Quat| {
		let along = Vec3::new(a.sin(), 0.0, dir * a.cos());
		let rot = Quat::from_rotation_arc(Vec3::Z, along);
		let c = hinge + lean * (along * leaf_w / 2.0 + Vec3::Y * leaf_h / 2.0);
		b.piece(c, Vec3::new(0.045, leaf_h, leaf_w), lean * rot, wood, Vec3::ZERO);
		// Kick plate and push plate.
		let n = rot * Vec3::X;
		b.piece(
			c + lean * (n * 0.026 - Vec3::Y * (leaf_h / 2.0 - 0.15)),
			Vec3::new(0.006, 0.25, leaf_w - 0.06),
			lean * rot,
			frame,
			Vec3::ZERO
		);
		b.piece(
			c + lean * (n * 0.026 + Vec3::Y * 0.05 + along * (leaf_w / 2.0 - 0.18)),
			Vec3::new(0.006, 0.3, 0.1),
			lean * rot,
			frame,
			Vec3::ZERO
		);
	};
	// South leaf: swung right open, square to the wall (clear of the lift doors).
	leaf(b, Vec3::new(xi + 0.03, 0.02, z1 - 0.08), -1.0, 1.5, Quat::IDENTITY);
	// North leaf: torn off its top hinge, sagging out into the hall.
	leaf(
		b,
		Vec3::new(xi + 0.03, 0.02, z0 + 0.08),
		1.0,
		1.05,
		Quat::from_rotation_z(0.08)
	);
}

#[allow(dead_code)]
pub(super) fn breach_edges(
	b: &mut Builder,
	rng: &mut Rng,
	z0: f32,
	z1: f32,
	top: f32,
	raw: &Mat,
	rebar: &Handle<StandardMaterial>
) {
	let x = X0 - T / 2.0;
	// Lintel teeth hanging down.
	let n = ((z1 - z0) / 0.18) as i32;
	for i in 0..n {
		let z = z0 + (i as f32 + rng.f()) * (z1 - z0) / n as f32;
		let hang = rng.range(0.05, 0.55) * (1.0 - ((z - (z0 + z1) / 2.0) / ((z1 - z0) / 2.0)).abs()).max(0.2);
		b.piece(
			Vec3::new(x, top - hang / 2.0, z),
			Vec3::new(T * rng.range(0.6, 1.0), hang, rng.range(0.12, 0.28)),
			Quat::from_rotation_x(rng.range(-0.2, 0.2)),
			raw,
			Vec3::new(0.0, top, z)
		);
	}
	// Side teeth.
	for (z, dir) in [(z0, 1.0f32), (z1, -1.0)] {
		for k in 0..12 {
			let y = 0.1 + k as f32 * (top - 0.1) / 12.0;
			let out = rng.range(0.03, 0.4);
			b.piece(
				Vec3::new(x, y, z + dir * out / 2.0),
				Vec3::new(T * rng.range(0.6, 1.0), rng.range(0.12, 0.26), out),
				Quat::IDENTITY,
				raw,
				Vec3::new(0.0, y, z)
			);
		}
	}
	// Horizontal bars across the hole, bent, some cut.
	for k in 0..5 {
		let y = 0.45 + k as f32 * 0.45;
		for (z, dir) in [(z0, 1.0f32), (z1, -1.0)] {
			let len = rng.range(0.2, 1.1);
			let p0 = Vec3::new(x, y, z);
			let p1 = p0 + Vec3::new(0.0, 0.0, dir * len * 0.6);
			let p2 = p1 + Vec3::new(rng.range(-0.3, 0.3), rng.range(-0.4, 0.1), dir * len * 0.4);
			b.polyline(&[p0, p1, p2], 0.007, rebar);
		}
	}
	for k in 0..6 {
		let z = z0 + 0.3 + k as f32 * (z1 - z0 - 0.6) / 5.0;
		let p0 = Vec3::new(x, top, z);
		b.polyline(
			&[
				p0,
				p0 + Vec3::new(rng.range(-0.1, 0.1), -rng.range(0.3, 0.9), rng.range(-0.15, 0.15))
			],
			0.007,
			rebar
		);
	}
}
/// A flat decal on a wall (or floor), lifted a few millimetres off the surface.
pub(super) fn decal(
	b: &mut Builder,
	m: &Handle<StandardMaterial>,
	center: Vec3,
	size: Vec2,
	normal: Vec3,
	spin: f32
) {
	let rot = if normal.y.abs() > 0.5 {
		Quat::from_rotation_y(spin) * Quat::from_rotation_x(-FRAC_PI_2)
	} else {
		Quat::from_rotation_y(normal.x.atan2(normal.z)) * Quat::from_rotation_z(spin)
	};
	let lift = 0.004 + (center.x * 13.1 + center.y * 7.3 + center.z * 3.7).sin().abs() * 0.002;
	b.commands.spawn((
		Mesh3d(b.meshes.add(Rectangle::new(size.x, size.y))),
		MeshMaterial3d(m.clone()),
		Transform::from_translation(center + normal * lift).with_rotation(rot),
		NotShadowCaster
	));
}

/// A broken concrete chunk: a lumpy, flattened, flat-shaded icosphere.
pub(super) fn rock_mesh(seed: u32) -> Mesh {
	let mut m = Sphere::new(0.5).mesh().ico(1).unwrap();
	if let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
		for p in pos.iter_mut() {
			let v = Vec3::from(*p);
			let n = tex::hash((v.x * 97.0) as i32, (v.y * 97.0) as i32, (v.z * 97.0) as i32, seed);
			let v = v * (0.7 + 0.6 * n);
			*p = [v.x, v.y * 0.65, v.z];
		}
	}
	m.duplicate_vertices();
	m.compute_flat_normals();
	m
}
