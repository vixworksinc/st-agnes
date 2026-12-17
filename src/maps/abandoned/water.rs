//! Water: the flooded back room, puddles, floating debris and the drips.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{pbr::NotShadowCaster, prelude::*};

use super::{
	effects::{Drip, Floating, Ripple, WaterMats},
	logic::{DROP, FLOOD_FLOOR, FLOOD_WATER, H, PUDDLES, X1, Z0},
	materials::Scene
};
use crate::{textures::Rng, world::Builder};

/// The flooded back room, puddles, floating debris and the submerged chair.
pub(super) fn flood(
	b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		rust,
		wood,
		paper_ms,
		bottle_m,
		flood_water_m,
		puddle_m,
		damp_m,
		paper_mesh,
		..
	} = scene;
	// ========================================================================
	// Water
	// ========================================================================
	let flat = |m: Mesh| m.with_generated_tangents().unwrap();
	// The flooded back room.
	let fw = Vec2::new(X1 - 5.15, -1.15 - Z0);
	b.deco(
		flat(Rectangle::new(fw.x, fw.y).into()),
		&flood_water_m,
		Transform::from_xyz((5.15 + X1) / 2.0, FLOOD_WATER, (Z0 - 1.15) / 2.0)
			.with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
	);
	// Puddles: under the roof hole, seeping out of the back room, under the office leak.
	let circle = b.meshes.add(flat(Circle::new(1.0).mesh().resolution(48).into()));
	for (c, r, rot) in PUDDLES {
		let (c, r) = (Vec2::from(c), Vec2::from(r));
		let rot = Quat::from_rotation_y(rot) * Quat::from_rotation_x(-FRAC_PI_2);
		b.inst(
			&circle,
			&damp_m,
			Transform::from_xyz(c.x, 0.0025, c.y)
				.with_rotation(rot)
				.with_scale(Vec3::new(r.x * 1.25, r.y * 1.25, 1.0))
		);
		b.inst(
			&circle,
			&puddle_m,
			Transform::from_xyz(c.x, 0.004, c.y)
				.with_rotation(rot)
				.with_scale(Vec3::new(r.x, r.y, 1.0))
		);
	}
	// Floating debris in the flood.
	for _ in 0..10 {
		let base = Vec3::new(rng.range(5.6, 11.6), FLOOD_WATER + 0.002, rng.range(-7.6, -1.6));
		let rot = Quat::from_rotation_y(rng.range(0.0, TAU));
		let e = b.inst(
			&paper_mesh,
			&paper_ms[2],
			Transform::from_translation(base).with_rotation(rot)
		);
		b.commands.entity(e).insert(Floating {
			base,
			rot,
			phase: rng.range(0.0, TAU)
		});
	}
	for _ in 0..2 {
		let base = Vec3::new(rng.range(6.0, 11.0), FLOOD_WATER + 0.01, rng.range(-7.0, -2.0));
		let rot = Quat::from_rotation_y(rng.range(0.0, TAU));
		let e = b.piece(base, Vec3::new(1.1, 0.03, 0.12), rot, &wood, base);
		b.commands.entity(e).insert(Floating {
			base,
			rot,
			phase: rng.range(0.0, TAU)
		});
	}
	b.deco(
		Cylinder::new(0.04, 0.25).into(),
		&bottle_m,
		Transform::from_xyz(9.0, FLOOD_WATER + 0.02, -3.2).with_rotation(Quat::from_rotation_z(FRAC_PI_2))
	);
	// Submerged chair.
	let sc = Vec3::new(6.5, FLOOD_FLOOR, -6.5);
	b.piece(
		sc + Vec3::Y * 0.45,
		Vec3::new(0.45, 0.04, 0.45),
		Quat::from_rotation_y(0.6),
		&rust,
		Vec3::ZERO
	);
	b.piece(
		sc + Vec3::new(0.0, 0.7, -0.2),
		Vec3::new(0.45, 0.5, 0.03),
		Quat::from_rotation_y(0.6),
		&rust,
		Vec3::ZERO
	);
}

/// Drips, each with a ripple ring.
pub(super) fn drips(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		flood_water_m,
		puddle_m,
		..
	} = scene;
	// Drips, each with a ripple ring.
	let drop_m = mats.add(StandardMaterial {
		base_color: Color::srgba(0.8, 0.85, 0.9, 0.5),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.05,
		..default()
	});
	let ring = b.meshes.add(Annulus::new(0.9, 1.0).mesh().resolution(40));
	let drop_mesh = b.meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap());
	for (top, floor_y, period) in [
		(Vec3::new(9.2, 3.0, -4.6), FLOOD_WATER, 1.3),
		(Vec3::new(-3.4, H - 0.05, 1.05), 0.004, 2.1),
		(Vec3::new(-3.0, H - 0.05, 0.5), 0.004, 3.4),
		(Vec3::new(-10.5, DROP, -3.0), 0.004, 2.7),
		(Vec3::new(8.2, DROP, 0.6), 0.004, 4.0)
	] {
		let rm = mats.add(StandardMaterial {
			base_color: Color::srgba(0.85, 0.9, 0.95, 0.0),
			alpha_mode: AlphaMode::Blend,
			unlit: true,
			..default()
		});
		let ripple = b
			.commands
			.spawn((
				Mesh3d(ring.clone()),
				MeshMaterial3d(rm.clone()),
				Transform::from_xyz(top.x, floor_y + 0.002, top.z)
					.with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
					.with_scale(Vec3::splat(0.001)),
				Ripple { age: 9.0, mat: rm },
				NotShadowCaster
			))
			.id();
		b.commands.spawn((
			Mesh3d(drop_mesh.clone()),
			MeshMaterial3d(drop_m.clone()),
			Transform::from_translation(top).with_scale(Vec3::splat(0.0001)),
			Drip {
				top,
				floor: floor_y,
				t: rng.range(0.0, period),
				period,
				ripple
			},
			NotShadowCaster
		));
	}
	b.commands
		.insert_resource(WaterMats(vec![(flood_water_m.clone(), 4.0), (puddle_m.clone(), 1.0)]));
}
