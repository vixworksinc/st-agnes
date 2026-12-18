//! A patrol car: a black saloon with white doors and roof, lofted from its cross-sections, with
//! its lamps lit. The front is -Z, the ground is y = 0. (`systems` flashes the lights on top.)

use std::f32::consts::FRAC_PI_2;

use bevy::{
	prelude::*,
	render::{
		mesh::{Indices, PrimitiveTopology},
		render_asset::RenderAssetUsages
	}
};

/// A slice across the car: where along it, its foot, its top, half its width.
type Slice = (f32, f32, f32, f32);

const BODY: [Slice; 11] = [
	(-2.42, 0.36, 0.56, 0.70),
	(-2.36, 0.28, 0.68, 0.82),
	(-2.18, 0.24, 0.76, 0.89),
	(-1.60, 0.22, 0.86, 0.93),
	(-0.85, 0.22, 0.94, 0.94),
	(0.10, 0.22, 0.96, 0.94),
	(1.10, 0.22, 0.97, 0.94),
	(1.75, 0.24, 0.98, 0.93),
	(2.20, 0.28, 0.94, 0.89),
	(2.38, 0.32, 0.86, 0.83),
	(2.44, 0.40, 0.66, 0.74)
];
/// The glass: windscreen, side windows, rear window in one dark shell.
const GLASS: [Slice; 7] = [
	(-1.02, 0.90, 0.93, 0.74),
	(-0.62, 0.90, 1.18, 0.76),
	(-0.18, 0.90, 1.41, 0.77),
	(0.25, 0.90, 1.45, 0.77),
	(0.85, 0.90, 1.42, 0.77),
	(1.30, 0.90, 1.20, 0.76),
	(1.72, 0.90, 0.96, 0.74)
];

/// Half of a slice's outline, from the bottom in the middle up to the top in the middle.
fn outline(
	(_, foot, top, w): Slice,
	cabin: bool
) -> [Vec2; 8] {
	let h = top - foot;
	if cabin {
		// Leaning in towards the roof.
		let lean = 0.36 * h;
		return [
			Vec2::new(0.0, foot),
			Vec2::new(w, foot),
			Vec2::new(w, foot),
			Vec2::new(w - lean * 0.45, foot + h * 0.5),
			Vec2::new(w - lean * 0.85, foot + h * 0.86),
			Vec2::new(w - lean * 1.15, foot + h * 0.96),
			Vec2::new(w * 0.4, top),
			Vec2::new(0.0, top)
		];
	}
	[
		Vec2::new(0.0, foot),
		Vec2::new(w * 0.93, foot),
		Vec2::new(w * 0.98, foot + h * 0.14),
		Vec2::new(w, foot + h * 0.5),
		Vec2::new(w * 0.985, foot + h * 0.78),
		Vec2::new(w * 0.94, foot + h * 0.93),
		Vec2::new(w * 0.8, top - h * 0.012),
		Vec2::new(0.0, top)
	]
}

/// Skin over the slices, closed at both ends; `puff` grows it outwards a little.
fn loft(
	slices: &[Slice],
	cabin: bool,
	puff: f32
) -> Mesh {
	let ring = |s: Slice| -> Vec<Vec3> {
		let half = outline(s, cabin);
		let grow = |p: Vec2| Vec2::new(if p.x > 0.0 { p.x + puff } else { 0.0 }, p.y + puff * (p.y - s.1) / (s.2 - s.1).max(0.01));
		let right = half.iter().map(|p| grow(*p)).map(|p| Vec3::new(p.x, p.y, s.0));
		let left = half[1..7].iter().rev().map(|p| grow(*p)).map(|p| Vec3::new(-p.x, p.y, s.0));
		right.chain(left).collect()
	};
	let rings: Vec<Vec<Vec3>> = slices.iter().map(|s| ring(*s)).collect();
	let n = rings[0].len();
	let mut pos: Vec<[f32; 3]> = rings.iter().flatten().map(|p| p.to_array()).collect();
	let mut idx: Vec<u32> = Vec::new();
	for r in 0..rings.len() - 1 {
		for k in 0..n {
			let (a, b) = ((r * n + k) as u32, (r * n + (k + 1) % n) as u32);
			let (c, d) = (a + n as u32, b + n as u32);
			idx.extend([a, b, c, b, d, c]);
		}
	}
	for (r, front) in [(0, true), (rings.len() - 1, false)] {
		let mid = rings[r].iter().sum::<Vec3>() / n as f32;
		let m = pos.len() as u32;
		pos.push(mid.to_array());
		for k in 0..n {
			let (a, b) = ((r * n + k) as u32, (r * n + (k + 1) % n) as u32);
			idx.extend(if front { [m, b, a] } else { [m, a, b] });
		}
	}
	let uv = vec![[0.0f32, 0.0]; pos.len()];
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
	mesh.insert_indices(Indices::U32(idx));
	mesh.compute_smooth_normals();
	mesh
}

/// Every part, under `root`.
pub(super) fn build(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	root: Entity
) {
	let mut mat = |c: [f32; 3], rough: f32, metal: f32, glow: [f32; 3]| {
		mats.add(StandardMaterial {
			base_color: Color::srgb(c[0], c[1], c[2]),
			perceptual_roughness: rough,
			metallic: metal,
			reflectance: 0.6,
			emissive: LinearRgba::rgb(glow[0], glow[1], glow[2]),
			..default()
		})
	};
	let off = [0.0; 3];
	let black = mat([0.012, 0.013, 0.016], 0.2, 0.2, off);
	let white = mat([0.74, 0.75, 0.76], 0.24, 0.05, off);
	let glass = mat([0.008, 0.01, 0.012], 0.06, 0.0, off);
	let rubber = mat([0.012, 0.012, 0.012], 0.92, 0.0, off);
	let steel = mat([0.42, 0.43, 0.45], 0.35, 0.9, off);
	let trim = mat([0.02, 0.02, 0.02], 0.65, 0.0, off);
	let lamp = mat([1.0, 0.98, 0.92], 0.3, 0.0, [34.0, 31.0, 25.0]);
	let tail = mat([0.4, 0.01, 0.01], 0.3, 0.0, [5.0, 0.12, 0.08]);
	let plate = mat([0.6, 0.6, 0.55], 0.5, 0.0, off);
	let red = mat([0.2, 0.0, 0.0], 0.3, 0.0, [30.0, 1.0, 1.0]);
	let blue = mat([0.0, 0.0, 0.2], 0.3, 0.0, [1.0, 3.0, 36.0]);
	let mut put = |mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
		commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t, ChildOf(root)));
	};
	let at = Transform::from_xyz;
	let cube = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
	put(loft(&BODY, false, 0.0), &black, at(0.0, 0.0, 0.0));
	put(loft(&GLASS, true, 0.0), &glass, at(0.0, 0.0, 0.0));
	// White doors, and the roof.
	let doors: Vec<Slice> = vec![(-0.68, 0.3, 0.945, 0.94), (0.10, 0.3, 0.957, 0.94), (0.98, 0.3, 0.966, 0.94)];
	put(loft(&doors, false, 0.007), &white, at(0.0, 0.0, 0.0));
	put(cube(1.02, 0.03, 1.02), &white, at(0.0, 1.437, 0.33));
	// The posts between the windows, the line between the doors, the handles, the mirrors.
	for s in [-1.0f32, 1.0] {
		put(
			cube(0.03, 0.5, 0.07),
			&black,
			at(s * 0.695, 1.18, 0.3).with_rotation(Quat::from_rotation_z(s * 0.33))
		);
		put(cube(0.006, 0.6, 0.014), &trim, at(s * 0.949, 0.62, 0.14));
		for z in [-0.1, 0.78] {
			put(cube(0.025, 0.025, 0.13), &steel, at(s * 0.95, 0.83, z));
		}
		put(cube(0.17, 0.12, 0.09), &black, at(s * 0.95, 1.02, -0.66));
		put(cube(0.02, 0.09, 3.1), &trim, at(s * 0.945, 0.27, 0.0));
		// Lamps.
		put(cube(0.36, 0.13, 0.08), &lamp, at(s * 0.6, 0.63, -2.345));
		put(cube(0.34, 0.15, 0.06), &tail, at(s * 0.6, 0.76, 2.375));
	}
	put(cube(0.7, 0.15, 0.06), &trim, at(0.0, 0.6, -2.39));
	put(cube(1.5, 0.12, 0.1), &trim, at(0.0, 0.4, -2.41));
	put(cube(1.5, 0.12, 0.1), &trim, at(0.0, 0.42, 2.42));
	put(cube(0.32, 0.14, 0.02), &plate, at(0.0, 0.64, 2.45));
	// The push bar.
	for x in [-0.3f32, 0.3] {
		put(cube(0.06, 0.5, 0.06), &trim, at(x, 0.55, -2.5));
	}
	for y in [0.42f32, 0.72] {
		put(cube(0.66, 0.05, 0.05), &trim, at(0.0, y, -2.51));
	}
	let on_side = Quat::from_rotation_z(FRAC_PI_2);
	for (x, z) in [(-1.0f32, -1.48f32), (1.0, -1.48), (-1.0, 1.46), (1.0, 1.46)] {
		let s = x.signum();
		let w = |y: f32, off: f32| at(x * 0.83 + s * off, y, z).with_rotation(on_side);
		// The arch, the tyre, the wheel, its cap.
		put(Cylinder::new(0.4, 0.232).into(), &trim, w(0.36, 0.0));
		put(Cylinder::new(0.335, 0.25).into(), &rubber, w(0.335, 0.0));
		put(Cylinder::new(0.205, 0.262).into(), &steel, w(0.335, 0.0));
		put(Cylinder::new(0.07, 0.275).into(), &trim, w(0.335, 0.0));
	}
	// The bar on the roof.
	put(cube(1.16, 0.035, 0.24), &trim, at(0.0, 1.49, 0.3));
	put(cube(0.5, 0.1, 0.22), &red, at(-0.3, 1.555, 0.3));
	put(cube(0.5, 0.1, 0.22), &blue, at(0.3, 1.555, 0.3));
	put(cube(0.1, 0.1, 0.22), &steel, at(0.0, 1.555, 0.3));
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_shell_faces_outwards() {
		for (m, mid) in [(loft(&BODY, false, 0.0), Vec3::new(0.0, 0.55, 0.0)), (loft(&GLASS, true, 0.0), Vec3::new(0.0, 1.1, 0.3))] {
			let pos = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
			let nor = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
			let out = pos.iter().zip(nor).filter(|(p, n)| (Vec3::from(**p) - mid).dot(Vec3::from(**n)) > 0.0).count();
			assert!(out * 10 > pos.len() * 9, "{out} of {}", pos.len());
		}
	}
}
