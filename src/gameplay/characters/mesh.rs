//! Pure mesh maths for the bodies: lathed surfaces and tapered limbs.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::mesh::{Indices, PrimitiveTopology}
};

/// A body surface from a profile of (height, half-width, half-depth, forward offset)
/// rings, bottom to top, closed at both ends. Facing -Z.
pub fn lathe(
	profile: &[(f32, f32, f32, f32)],
	seg: usize
) -> Mesh {
	let mut pos: Vec<[f32; 3]> = Vec::new();
	let mut idx: Vec<u32> = Vec::new();
	for &(y, rx, rz, fz) in profile {
		for s in 0..seg {
			let a = s as f32 / seg as f32 * TAU;
			pos.push([a.cos() * rx, y, a.sin() * rz - fz]);
		}
	}
	let rings = profile.len();
	for r in 0..rings - 1 {
		for s in 0..seg {
			let a = (r * seg + s) as u32;
			let b = (r * seg + (s + 1) % seg) as u32;
			let c = a + seg as u32;
			let d = b + seg as u32;
			idx.extend_from_slice(&[a, c, b, b, c, d]);
		}
	}
	// Caps.
	let bottom = pos.len() as u32;
	let (y0, _, _, f0) = profile[0];
	pos.push([0.0, y0, -f0]);
	let top = pos.len() as u32;
	let (y1, _, _, f1) = profile[rings - 1];
	pos.push([0.0, y1, -f1]);
	for s in 0..seg {
		let a = s as u32;
		let b = ((s + 1) % seg) as u32;
		idx.extend_from_slice(&[bottom, a, b]);
		let o = ((rings - 1) * seg) as u32;
		idx.extend_from_slice(&[top, o + b, o + a]);
	}
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
		.with_inserted_indices(Indices::U32(idx))
		.with_computed_normals()
}

/// A limb segment hanging down from its pivot: tapered, with rounded ends.
pub(super) fn taper(
	top: f32,
	bottom: f32,
	len: f32
) -> Mesh {
	let n = 7;
	let mut prof = Vec::new();
	// Rounded bottom end.
	for k in 0..=n {
		let a = k as f32 / n as f32 * FRAC_PI_2;
		prof.push((-len - bottom * a.cos() * 0.8, bottom * a.sin(), bottom * a.sin(), 0.0));
	}
	for k in 1..n {
		let t = k as f32 / n as f32;
		// A little muscle swell in the upper third.
		let r = bottom + (top - bottom) * t + (t * PI).sin() * 0.08 * top;
		prof.push((-len * (1.0 - t), r, r, 0.0));
	}
	for k in 0..=n {
		let a = (1.0 - k as f32 / n as f32) * FRAC_PI_2;
		prof.push((
			top * a.cos() * 0.8,
			top * a.sin().max(0.02),
			top * a.sin().max(0.02),
			0.0
		));
	}
	lathe(&prof, 20)
}
