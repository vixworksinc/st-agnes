//! Procedural meshes and textures for the outside: grass blades, the mesh
//! builder the trees use, shed gables, the axe and bare brick.

use bevy::{
	prelude::*,
	render::mesh::{Indices, PrimitiveTopology}
};

use super::logic::from_building;
use crate::textures::{self as tex, Rng};

/// One 10 m square of grass blades, denser where the ground is open.
#[allow(dead_code)]
fn grass_chunk(
	rng: &mut Rng,
	origin: Vec2,
	size: f32
) -> Option<Mesh> {
	let mut pos: Vec<[f32; 3]> = Vec::new();
	let mut nrm: Vec<[f32; 3]> = Vec::new();
	let mut col: Vec<[f32; 4]> = Vec::new();
	let mut idx: Vec<u32> = Vec::new();
	let cells = 40;
	let step = size / cells as f32;
	for gx in 0..cells {
		for gz in 0..cells {
			let x = origin.x + (gx as f32 + rng.f()) * step;
			let z = origin.y + (gz as f32 + rng.f()) * step;
			let d = from_building(x, z);
			if d < 1.2 {
				continue;
			}
			// Patchy: bare earth in places, thick near the edge of the trees.
			let patch = tex::fbm2(x / 40.0 + 50.0, z / 40.0 + 50.0, 64, 4, 71);
			let mut density = tex::smoothstep(0.18, 0.45, patch)
				* tex::smoothstep(1.2, 4.0, d)
				* (1.0 - 0.5 * tex::smoothstep(40.0, 70.0, d));
			// Near the walls the ground is trodden bare, with dry clumps here and there.
			let near = 1.0 - tex::smoothstep(7.0, 18.0, d);
			let clumps = tex::smoothstep(0.58, 0.72, tex::fbm2(x / 3.0 + 9.0, z / 3.0, 64, 3, 73));
			density *= 1.0 - near * (1.0 - clumps);
			let blades = (density * 4.0 + rng.f()) as usize;
			for _ in 0..blades {
				let bx = x + rng.range(-step, step) * 0.5;
				let bz = z + rng.range(-step, step) * 0.5;
				let h = rng.range(0.25, 0.75) * (0.6 + 0.6 * patch);
				let w = rng.range(0.012, 0.022);
				let yaw = rng.range(0.0, 6.28);
				let lean = Vec3::new(rng.range(-0.25, 0.25), 0.0, rng.range(-0.25, 0.25)) * h;
				let side = Vec3::new(yaw.cos(), 0.0, yaw.sin());
				let face = side.cross(Vec3::Y).normalize();
				let n = (face * 0.4 + Vec3::Y * 0.9).normalize();
				// Green-gold mix, dry tips, darker at the root.
				// Linear colours: a living green, the odd dry blade.
				let dry = rng.f().powi(5);
				let lush = rng.range(0.8, 1.2);
				let base_c = Vec3::new(0.008, 0.02, 0.004);
				let mid_c = (Vec3::new(0.018, 0.075, 0.022) * lush).lerp(Vec3::new(0.16, 0.13, 0.05), dry);
				let tip_c = (Vec3::new(0.04, 0.15, 0.05) * lush).lerp(Vec3::new(0.3, 0.25, 0.1), dry);
				let i0 = pos.len() as u32;
				let root = Vec3::new(bx, -0.03, bz);
				let pts = [
					(root - side * w, base_c),
					(root + side * w, base_c),
					(root + Vec3::Y * h * 0.5 + lean * 0.3 - side * w * 0.7, mid_c),
					(root + Vec3::Y * h * 0.5 + lean * 0.3 + side * w * 0.7, mid_c),
					(root + Vec3::Y * h + lean, tip_c)
				];
				for (p, c) in pts {
					pos.push(p.to_array());
					nrm.push(n.to_array());
					col.push([c.x, c.y, c.z, 1.0]);
				}
				idx.extend_from_slice(&[i0, i0 + 1, i0 + 3, i0, i0 + 3, i0 + 2, i0 + 2, i0 + 3, i0 + 4]);
			}
		}
	}
	if pos.is_empty() {
		return None;
	}
	Some(
		Mesh::new(
			PrimitiveTopology::TriangleList,
			bevy::asset::RenderAssetUsages::default()
		)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
		.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
		.with_inserted_indices(Indices::U32(idx))
	)
}

#[derive(Default)]
pub(super) struct MeshBuild {
	pub(super) pos: Vec<[f32; 3]>,
	pub(super) nrm: Vec<[f32; 3]>,
	pub(super) uv:  Vec<[f32; 2]>,
	pub(super) idx: Vec<u32>
}

impl MeshBuild {
	/// A tapered cylinder from a to b, UVs wrapping `u_repeat` times round.
	pub(super) fn tapered(
		&mut self,
		a: Vec3,
		b: Vec3,
		r0: f32,
		r1: f32,
		sides: usize,
		u_repeat: f32
	) {
		let axis = (b - a).normalize();
		let side = axis.any_orthonormal_vector();
		let side2 = axis.cross(side);
		let len = a.distance(b);
		let rings = ((len / 1.5) as usize).max(1);
		let i0 = self.pos.len() as u32;
		for ring in 0..=rings {
			let t = ring as f32 / rings as f32;
			let c = a.lerp(b, t);
			let r = r0 + (r1 - r0) * t.powf(0.8);
			for s in 0..=sides {
				let ang = s as f32 / sides as f32 * std::f32::consts::TAU;
				let n = side * ang.cos() + side2 * ang.sin();
				self.pos.push((c + n * r).to_array());
				self.nrm.push(n.to_array());
				self.uv.push([s as f32 / sides as f32 * u_repeat, t * len / 2.0]);
			}
		}
		let row = sides as u32 + 1;
		for ring in 0..rings as u32 {
			for s in 0..sides as u32 {
				let a = i0 + ring * row + s;
				let b = a + row;
				self.idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
			}
		}
	}

	/// Two crossed cards spanning a branch from `a` to `b`.
	pub(super) fn card(
		&mut self,
		a: Vec3,
		b: Vec3,
		width: f32,
		yaw: f32,
		rng: &mut Rng
	) {
		let along = b - a;
		let flat = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
		for k in 0..2 {
			let tilt = if k == 0 { 0.15 } else { 1.2 };
			let across = (flat * (1.0 - tilt * 0.5) + Vec3::Y * tilt * 0.6).normalize() * width * 0.5;
			let n = along.cross(across).normalize();
			let n = if n.y < 0.0 { -n } else { n };
			let n = (n + Vec3::Y * 0.6).normalize(); // softer, more volumetric shading
			let i0 = self.pos.len() as u32;
			let jitter = rng.range(-0.05, 0.05);
			for (p, uv) in [
				(a - across, [0.0, 1.0]),
				(a + across, [1.0, 1.0]),
				(b + across + Vec3::Y * jitter, [1.0, 0.0]),
				(b - across + Vec3::Y * jitter, [0.0, 0.0])
			] {
				self.pos.push(p.to_array());
				self.nrm.push(n.to_array());
				self.uv.push(uv);
			}
			self.idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
		}
	}

	pub(super) fn finish(
		self,
		tangents: bool
	) -> Mesh {
		let mut m = Mesh::new(
			PrimitiveTopology::TriangleList,
			bevy::asset::RenderAssetUsages::default()
		)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
		.with_inserted_indices(Indices::U32(self.idx));
		if tangents {
			m.generate_tangents().ok();
		}
		m
	}
}

/// A wedge filling the top of a side wall up to a sloping roof: `w` thick (x),
/// `d` deep (z), rising by `rise` from front (z = 0) to back (z = d).
pub(super) fn gable(
	w: f32,
	d: f32,
	rise: f32,
	tile: f32
) -> Mesh {
	let p = [
		Vec3::new(0.0, 0.0, 0.0),
		Vec3::new(0.0, 0.0, d),
		Vec3::new(0.0, rise, d),
		Vec3::new(w, 0.0, 0.0),
		Vec3::new(w, 0.0, d),
		Vec3::new(w, rise, d)
	];
	let tris: [[usize; 3]; 8] = [
		[0, 2, 1],
		[3, 4, 5],
		[1, 2, 5],
		[1, 5, 4],
		[0, 3, 5],
		[0, 5, 2],
		[0, 1, 4],
		[0, 4, 3]
	];
	let mut pos = Vec::new();
	let mut uv = Vec::new();
	for t in tris {
		for i in t {
			pos.push(p[i].to_array());
			uv.push([(p[i].z + p[i].x) / tile, p[i].y / tile]);
		}
	}
	Mesh::new(
		PrimitiveTopology::TriangleList,
		bevy::asset::RenderAssetUsages::default()
	)
	.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
	.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
	.with_computed_flat_normals()
}

/// An axe, about 80 cm long, head up: (mesh, 0 haft / 1 head / 2 edge, transform).
pub fn axe_parts() -> Vec<(Mesh, u8, Transform)> {
	vec![
		(
			Capsule3d::new(0.018, 0.74).into(),
			0,
			Transform::from_xyz(0.0, 0.0, 0.0)
		),
		(
			Cuboid::new(0.16, 0.07, 0.03).into(),
			1,
			Transform::from_xyz(0.05, 0.36, 0.0)
		),
		(
			Cuboid::new(0.04, 0.12, 0.012).into(),
			2,
			Transform::from_xyz(0.14, 0.36, 0.0)
		),
		(
			Cuboid::new(0.045, 0.05, 0.034).into(),
			1,
			Transform::from_xyz(-0.04, 0.36, 0.0)
		),
	]
}

/// Brick seen bare: 0.25 x 0.077 m courses, 1 m per texture repeat.
pub(super) fn brick_texture() -> tex::Pbr {
	tex::bake(512, 3.0, |u, v| {
		let rows = 13.0;
		let row = (v * rows).floor();
		let bu = u * 4.0 + 0.5 * (row % 2.0);
		let (cx, fx, fy) = (bu.floor(), bu.fract(), (v * rows).fract());
		let mortar = 1.0
			- tex::smoothstep(0.0, 0.05, fx)
				* tex::smoothstep(1.0, 0.95, fx)
				* tex::smoothstep(0.0, 0.16, fy)
				* tex::smoothstep(1.0, 0.84, fy);
		let h = tex::hash(cx as i32 & 3, row as i32, 0, 611);
		let grain = tex::fbm2(u * 24.0, v * 24.0, 24, 3, 612);
		let mut c = Vec3::new(0.58, 0.55, 0.5).lerp(Vec3::new(0.52, 0.32, 0.24), tex::smoothstep(0.45, 0.75, h));
		c *= 0.8 + 0.35 * grain;
		let col = c.lerp(Vec3::new(0.46, 0.44, 0.4), mortar);
		tex::Px {
			color:  col,
			height: (1.0 - mortar) * (0.7 + 0.3 * grain),
			rough:  0.92,
			metal:  0.0
		}
	})
}
