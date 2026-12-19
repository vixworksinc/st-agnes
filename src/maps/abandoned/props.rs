//! Props that are random or wired to the story: the office's note, stain and cans, litter, paint flakes.
//! The furniture, drums, pallets and shelving are data (office.ron, storage.ron).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{light::NotShadowCaster, prelude::*};

use super::{
	geometry::decal,
	logic::{in_collapse, SILL, X0, X1, Z0, Z1},
	materials::Scene
};
use crate::{
	interact::{Action, Interactable},
	textures::Rng,
	world::{Aabb, Builder}
};

/// Office: desk with a note, tipped chair, fallen filing cabinet, squatter's corner.
pub(super) fn office(
	mut b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		paper_ms,
		tin_m,
		stain_ms,
		paper_mesh,
		..
	} = scene;
	// The furniture is office.ron. What is left: the note on the desk (the story knows which note it is),
	// the stain under the mattress, and the scattered cans.
	let desk = Vec3::new(-10.2, 0.0, -6.8);
	let note_pos = desk + Vec3::new(-0.3, 0.762, 0.05);
	let note = b.inst(
		&paper_mesh,
		&paper_ms[1],
		Transform::from_translation(note_pos).with_rotation(Quat::from_rotation_y(0.35))
	);
	b.commands.entity(note).insert(Interactable {
		prompt: "Read note".into(),
		bounds: Aabb::from_center_size(note_pos, Vec3::new(0.32, 0.05, 0.34)),
		action: Action::Story(crate::story::StoryAction::Note(
			crate::lore::note_for("Reception").unwrap_or(0)
		))
	});
	// Squatter's corner: the mattress (office.ron) has a stain on it, and cans lie around it.
	let matt = Vec3::new(-10.7, 0.09, 6.6);
	decal(
		&mut b,
		&stain_ms[1],
		matt + Vec3::Y * 0.091,
		Vec2::new(0.8, 1.2),
		Vec3::Y,
		0.4,
		0.004
	);
	let can = b.meshes.add(Cylinder::new(0.033, 0.12));
	for _ in 0..6 {
		let p = matt + Vec3::new(rng.range(-0.4, 1.6), -0.09 + 0.033, rng.range(-1.2, -0.5));
		b.inst(
			&can,
			&tin_m,
			Transform::from_translation(p)
				.with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(FRAC_PI_2))
		);
	}
}

/// Paper, leaves and glass on the floor.
pub(super) fn litter(
	b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		paper_ms,
		leaf_ms,
		glass_m,
		paper_mesh,
		leaf_mesh,
		..
	} = scene;
	// Paper, leaves, glass on the floor.
	for _ in 0..70 {
		let (x, z) = if rng.chance(0.5) {
			(rng.range(X0 + 0.3, -6.3), rng.range(Z0 + 0.3, -2.4))
		} else {
			(rng.range(X0 + 0.5, X1 - 0.5), rng.range(-0.5, Z1 - 0.5))
		};
		if in_collapse(x, z) {
			continue;
		}
		let rot = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(rng.range(-0.05, 0.05));
		let m = &paper_ms[(rng.f() * 3.0) as usize % 3];
		b.inst(
			&paper_mesh,
			m,
			Transform::from_xyz(x, 0.003 + rng.f() * 0.004, z).with_rotation(rot)
		);
	}
	for (center, spread, n) in [
		(Vec2::new(-11.0, 2.0), Vec2::new(1.5, 2.0), 90),
		(Vec2::new(4.5, 7.0), Vec2::new(1.5, 1.0), 60),
		(Vec2::new(-1.2, 2.8), Vec2::new(2.5, 2.0), 50)
	] {
		for _ in 0..n {
			let p = center + Vec2::new(rng.range(-1.0, 1.0) * spread.x, rng.range(-1.0, 1.0) * spread.y);
			let rot = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(rng.range(-0.3, 0.3));
			b.inst(
				&leaf_mesh,
				&leaf_ms[(rng.f() * 3.0) as usize % 3],
				Transform::from_xyz(p.x, 0.004, p.y)
					.with_rotation(rot)
					.with_scale(Vec3::splat(rng.range(0.7, 1.4)))
			);
		}
	}
	for wx in [-9.0, 9.0, -6.6] {
		for _ in 0..22 {
			let (x, z) = if wx < -6.5 {
				(rng.range(-6.8, -6.2), rng.range(-5.9, -3.5))
			} else {
				(wx + rng.range(-1.1, 1.1), rng.range(6.6, 7.8))
			};
			let s = rng.range(0.02, 0.09);
			let tri = Triangle3d::new(
				Vec3::ZERO,
				Vec3::new(s, 0.0, s * rng.range(0.2, 0.8)),
				Vec3::new(s * rng.range(-0.3, 0.6), 0.0, s)
			);
			b.deco(
				tri.into(),
				&glass_m,
				Transform::from_xyz(x, 0.004, z).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
			);
		}
	}
}

/// Paint flakes curling off the walls, and chips along the skirting.
pub(super) fn paint_flakes(
	mut b: &mut Builder,
	mut rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		flake_ms, unit_cube, ..
	} = scene;
	let sill = SILL;
	// Paint flakes curling off the walls, and chips along the skirting.
	let flake = |b: &mut Builder, rng: &mut Rng, p: Vec3, n: Vec3, m: &Handle<StandardMaterial>| {
		let s = Vec3::new(rng.range(0.03, 0.14), rng.range(0.02, 0.1), 0.0015);
		let face = Quat::from_rotation_y(n.x.atan2(n.z));
		let curl = Quat::from_rotation_x(-rng.range(0.15, 0.9)) * Quat::from_rotation_z(rng.range(-0.4, 0.4));
		let rot = face * curl;
		let center = p + n * 0.004 + rot * Vec3::new(0.0, -s.y * 0.5, 0.0);
		b.commands.spawn((
			Mesh3d(unit_cube.clone()),
			MeshMaterial3d(m.clone()),
			Transform::from_translation(center).with_rotation(rot).with_scale(s),
			NotShadowCaster
		));
	};
	for _ in 0..260 {
		// Pick a wall face in the hall.
		let (p, n) = match (rng.f() * 4.0) as i32 {
			0 => (Vec3::new(rng.range(-5.5, 4.8), rng.range(0.3, 3.3), Z0), Vec3::Z),
			1 => (Vec3::new(X1, rng.range(0.3, 3.3), rng.range(-0.6, 7.8)), Vec3::NEG_X),
			2 => (Vec3::new(X0, rng.range(0.3, 3.3), rng.range(4.0, 7.8)), Vec3::X),
			_ => (Vec3::new(rng.range(X0, X1), rng.range(0.2, sill), Z1), Vec3::NEG_Z)
		};
		flake(&mut b, &mut rng, p, n, &flake_ms[0]);
	}
	for _ in 0..80 {
		let p = Vec3::new(rng.range(X0, -6.2), rng.range(0.3, 3.3), Z0);
		flake(&mut b, &mut rng, p, Vec3::Z, &flake_ms[1]);
	}
	for _ in 0..260 {
		let (x, z) = match (rng.f() * 3.0) as i32 {
			0 => (rng.range(-5.5, 4.8), Z0 + rng.range(0.02, 0.4)),
			1 => (X1 - rng.range(0.02, 0.4), rng.range(-0.6, 7.8)),
			_ => (rng.range(X0, X1), Z1 - rng.range(0.02, 0.4))
		};
		let s = Vec3::new(rng.range(0.01, 0.05), 0.0015, rng.range(0.01, 0.04));
		b.commands.spawn((
			Mesh3d(unit_cube.clone()),
			MeshMaterial3d(flake_ms[0].clone()),
			Transform::from_xyz(x, 0.002, z)
				.with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)))
				.with_scale(s),
			NotShadowCaster
		));
	}
}
