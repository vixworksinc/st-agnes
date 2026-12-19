//! Ivy, moss and algae on the walls, and creepers over the wrecks.

use super::*;

/// The four outside faces of the building.
pub(super) fn building_faces() -> [Face; 4] {
	let (ba, bb) = crate::story::building();
	[
		Face {
			origin: Vec3::new(ba.x, 0.0, ba.y),
			along:  Vec3::X,
			out:    Vec3::NEG_Z,
			len:    bb.x - ba.x
		},
		Face {
			origin: Vec3::new(ba.x, 0.0, bb.y),
			along:  Vec3::X,
			out:    Vec3::Z,
			len:    bb.x - ba.x
		},
		Face {
			origin: Vec3::new(ba.x, 0.0, ba.y),
			along:  Vec3::Z,
			out:    Vec3::NEG_X,
			len:    bb.y - ba.y
		},
		Face {
			origin: Vec3::new(bb.x, 0.0, ba.y),
			along:  Vec3::Z,
			out:    Vec3::X,
			len:    bb.y - ba.y
		}
	]
}

/// The merged meshes ivy, stems, moss and algae are built into.
#[derive(Default)]
pub(super) struct Growth {
	pub(super) leaves: Quads,
	pub(super) stems:  Quads,
	pub(super) moss:   Quads,
	pub(super) algae:  Quads
}

/// Ivy climbing and hanging, moss, and algae streaks on one face of the building.
pub(super) fn grow_face(
	g: &mut Growth,
	rng: &mut Rng,
	f: &Face,
	top: f32
) {
	let Growth {
		leaves,
		stems,
		moss,
		algae
	} = g;
	// Climbing from the ground, in clumps.
	let plants = (f.len / 1.6) as usize;
	for _ in 0..plants {
		let u = rng.range(0.5, f.len - 0.5);
		if blocked(f, u) || rng.chance(0.15) {
			continue;
		}
		let reach = if rng.chance(0.15) {
			rng.range(18.0, top)
		} else if rng.chance(0.4) {
			rng.range(7.0, 18.0)
		} else {
			rng.range(2.5, 7.0)
		};
		for k in 0..(rng.range(1.0, 3.5) as usize) {
			let (du, r) = (k as f32 * rng.range(-0.4, 0.4), reach * rng.range(0.6, 1.0));
			ivy(leaves, stems, rng, f, u + du, 0.0, 1.0, r, 0);
		}
	}
	// Hanging off the roof edge.
	for _ in 0..(f.len / 5.0) as usize {
		let u = rng.range(0.5, f.len - 0.5);
		let r = rng.range(2.0, 9.0);
		ivy(leaves, stems, rng, f, u, top + 0.85, -1.0, r, 0);
	}
	// Moss along the foot of the wall, and blotches higher up.
	let mut u = 0.3;
	while u < f.len - 0.3 {
		let w = rng.range(0.6, 1.6);
		let h = rng.range(0.4, 1.3);
		let c = f.origin + f.along * u + Vec3::Y * (h * 0.5 - 0.05) + f.out * 0.012;
		moss.quad(c, f.along * w, Vec3::Y * h * 0.5, f.out, [0.0, 0.0, 1.0, 1.0]);
		u += w * rng.range(0.9, 1.6);
	}
	for _ in 0..(f.len * 0.6) as usize {
		let s = rng.range(0.4, 1.4);
		let c = f.origin + f.along * rng.range(0.5, f.len - 0.5) + Vec3::Y * rng.range(1.5, top - 1.0) + f.out * 0.012;
		moss.quad(c, f.along * s, Vec3::Y * s * 0.7, f.out, [0.0, 0.0, 1.0, 1.0]);
	}
	// Algae running down from every floor line, where the water sits.
	for k in 1..=FLOORS {
		let y = k as f32 * LEVEL - 0.05;
		let mut u = rng.range(0.0, 2.0);
		while u < f.len - 1.0 {
			if rng.chance(0.55) {
				let w = rng.range(0.8, 2.6);
				let h = rng.range(0.8, 2.6);
				let c = f.origin + f.along * (u + w * 0.5) + Vec3::Y * (y - h * 0.5) + f.out * 0.011;
				algae.quad(c, f.along * w * 0.5, Vec3::Y * h * 0.5, f.out, [0.0, 0.0, 1.0, 1.0]);
			}
			u += rng.range(1.5, 4.0);
		}
	}
}

/// Materials for the ivy, its stems, the moss and the algae.
pub(super) fn growth_materials(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> (
	Handle<StandardMaterial>,
	Handle<StandardMaterial>,
	Handle<StandardMaterial>,
	Handle<StandardMaterial>
) {
	let leaf_m = mats.add(StandardMaterial {
		base_color_texture: Some(images.add(ivy_leaves())),
		alpha_mode: AlphaMode::Mask(0.5),
		double_sided: true,
		cull_mode: None,
		perceptual_roughness: 0.45,
		reflectance: 0.35,
		diffuse_transmission: 0.25,
		..default()
	});
	let stem_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.16, 0.11, 0.07),
		perceptual_roughness: 0.9,
		double_sided: true,
		cull_mode: None,
		..default()
	});
	let moss_m = mats.add(StandardMaterial {
		base_color_texture: Some(images.add(moss_patch())),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 1.0,
		reflectance: 0.1,
		..default()
	});
	let algae_m = mats.add(StandardMaterial {
		base_color_texture: Some(images.add(streaks())),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.6,
		..default()
	});
	(leaf_m, stem_m, moss_m, algae_m)
}

/// Creepers smothering one dead car or ambulance.
pub(super) fn creep_over(
	leaves: &mut Quads,
	rng: &mut Rng,
	pos: Vec3,
	yaw: f32,
	size: Vec3
) {
	let rot = Quat::from_rotation_y(yaw);
	let (hw, hl, ht) = (size.x * 0.5 + 0.03, size.z * 0.5 + 0.03, size.y + 0.03);
	// How far the green has got: some cars nearly buried, others just caught at the wheels.
	let reach = rng.range(0.55, 1.0);
	let n = (size.x * size.z * 55.0 * reach) as usize;
	for _ in 0..n {
		// A point on the body: the sides (thick low down) or the roof and bonnet.
		let side = rng.f();
		let (local, nrm) = if side < 0.62 {
			let h = rng.f().powf(0.6 + (1.0 - reach) * 1.4) * ht;
			let h = ht - h;
			let s2 = rng.f();
			if s2 < 0.35 {
				(Vec3::new(-hw, h, rng.range(-hl, hl)), Vec3::NEG_X)
			} else if s2 < 0.7 {
				(Vec3::new(hw, h, rng.range(-hl, hl)), Vec3::X)
			} else if s2 < 0.85 {
				(Vec3::new(rng.range(-hw, hw), h, -hl), Vec3::NEG_Z)
			} else {
				(Vec3::new(rng.range(-hw, hw), h, hl), Vec3::Z)
			}
		} else {
			// Spilling over the top in drifts.
			let z = rng.range(-hl, hl);
			let x = rng.range(-hw, hw);
			if rng.f() > reach * 0.9 {
				continue;
			}
			(
				Vec3::new(x, ht * if z.abs() > hl * 0.55 && size.y < 2.0 { 0.62 } else { 1.0 }, z),
				Vec3::Y
			)
		};
		let c = pos + rot * (local + nrm * rng.range(0.0, 0.12));
		let n = rot * nrm;
		let size_l = rng.range(0.1, 0.19);
		let along = if n.y.abs() > 0.5 { rot * Vec3::X } else { Vec3::Y };
		let spin = Quat::from_axis_angle(n, rng.range(0.0, 6.28));
		let tilt = Quat::from_axis_angle(spin * along.cross(n).normalize_or_zero(), rng.range(0.3, 0.9));
		let right = tilt * spin * along.cross(n).normalize_or_zero();
		let up = tilt * spin * along;
		let cell = (rng.f() * 4.0) as u32 % 4;
		let (cu, cv) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5);
		leaves.quad(
			c,
			right * size_l,
			up * size_l,
			(n + Vec3::Y * 0.4).normalize(),
			[cu, cv, cu + 0.5, cv + 0.5]
		);
	}
}

/// The ivy, stems, moss and algae as four merged meshes.
pub(super) fn spawn_growth(
	b: &mut Builder,
	g: Growth,
	mats: (
		Handle<StandardMaterial>,
		Handle<StandardMaterial>,
		Handle<StandardMaterial>,
		Handle<StandardMaterial>
	)
) {
	let Growth {
		leaves,
		stems,
		moss,
		algae
	} = g;
	let (leaf_m, stem_m, moss_m, algae_m) = mats;
	info!("overgrowth: {} ivy leaves", leaves.pos.len() / 4);
	b.commands.spawn((
		Mesh3d(b.meshes.add(leaves.mesh())),
		MeshMaterial3d(leaf_m),
		Transform::IDENTITY
	));
	b.commands.spawn((
		Mesh3d(b.meshes.add(stems.mesh())),
		MeshMaterial3d(stem_m),
		Transform::IDENTITY,
		NotShadowCaster
	));
	b.commands.spawn((
		Mesh3d(b.meshes.add(moss.mesh())),
		MeshMaterial3d(moss_m),
		Transform::IDENTITY,
		NotShadowCaster
	));
	b.commands.spawn((
		Mesh3d(b.meshes.add(algae.mesh())),
		MeshMaterial3d(algae_m),
		Transform::IDENTITY,
		NotShadowCaster
	));
}
