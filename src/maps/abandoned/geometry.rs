//! Geometry helpers specific to the abandoned map: broken edges, decals and rubble meshes.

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
/// How far each kind of decal stands off its wall, in metres. Decals that overlap on the same wall get
/// different layers, 3.5 mm apart, so none of them shares a plane with another kind (see
/// docs/zfight-report.md). The layers stack in this order: streaks, tide-lines, mould, stains, text graffiti, big pieces, tags.
pub(super) mod layer {
	pub const STREAK: f32 = 0.0075;
	pub const TIDE: f32 = 0.011;
	pub const MOULD: f32 = 0.0145;
	pub const STAIN: f32 = 0.018;
	pub const GRAFFITI: f32 = 0.0215;
	pub const ART: f32 = 0.025;
	pub const TAG: f32 = 0.0285;
}

/// A flat decal on a wall (or floor), standing `layer` metres off the surface (see [`layer`]).
pub(super) fn decal(
	b: &mut Builder,
	m: &Handle<StandardMaterial>,
	center: Vec3,
	size: Vec2,
	normal: Vec3,
	spin: f32,
	layer: f32
) {
	let rot = if normal.y.abs() > 0.5 {
		Quat::from_rotation_y(spin) * Quat::from_rotation_x(-FRAC_PI_2)
	} else {
		Quat::from_rotation_y(normal.x.atan2(normal.z)) * Quat::from_rotation_z(spin)
	};
	// Up to a millimetre of position-dependent jitter, so two of the same kind do not share a plane either.
	let lift = layer + (center.x * 13.1 + center.y * 7.3 + center.z * 3.7).sin().abs() * 0.001;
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
