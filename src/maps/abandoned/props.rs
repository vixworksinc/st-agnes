//! Props: drums, pallets, shelving, the office, litter and paint flakes.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{pbr::NotShadowCaster, prelude::*};

use super::{
	geometry::decal,
	logic::{in_collapse, FLOOD_WATER, SILL, X0, X1, Z0, Z1},
	materials::Scene
};
use crate::{
	interact::{Action, Interactable},
	textures::Rng,
	world::{Aabb, Builder}
};

/// Rusted drums, one on its side.
pub(super) fn drums(
	b: &mut Builder,
	scene: &Scene
) {
	let Scene { rust_orange, .. } = scene;
	// ========================================================================
	// Props
	// ========================================================================
	// Rusted drums, one on its side.
	let drum = b
		.meshes
		.add(Mesh::from(Cylinder::new(0.29, 0.88)).with_generated_tangents().unwrap());
	for (p, rot, solid) in [
		(Vec3::new(10.6, 0.44, 6.2), Quat::IDENTITY, true),
		(Vec3::new(11.2, 0.44, 5.5), Quat::from_rotation_y(1.0), true),
		(
			Vec3::new(9.7, 0.29, 5.4),
			Quat::from_rotation_y(0.4) * Quat::from_rotation_x(FRAC_PI_2),
			true
		),
		(
			Vec3::new(10.3, FLOOD_WATER + 0.18, -6.6),
			Quat::from_rotation_x(0.2),
			false
		)
	] {
		b.inst(
			&drum,
			&rust_orange.handle,
			Transform::from_translation(p).with_rotation(rot)
		);
		if solid {
			b.invisible(p - Vec3::new(0.3, p.y, 0.3), p + Vec3::new(0.3, 0.44, 0.3));
		}
	}
}

/// Pallets: a stack and one leaning on the wall.
pub(super) fn pallets(
	mut b: &mut Builder,
	scene: &Scene
) {
	let Scene { wood, .. } = scene;
	// Pallets: a stack and one leaning on the wall.
	let pallet = |b: &mut Builder, base: Vec3, rot: Quat| {
		for k in 0..3 {
			let z = (k as f32 - 1.0) * 0.5;
			b.piece(
				base + rot * Vec3::new(0.0, 0.05, z),
				Vec3::new(1.2, 0.1, 0.09),
				rot,
				&wood,
				base
			);
		}
		for k in 0..7 {
			let x = (k as f32 - 3.0) * 0.18;
			b.piece(
				base + rot * Vec3::new(x, 0.115, 0.0),
				Vec3::new(0.14, 0.022, 1.15),
				rot,
				&wood,
				base + Vec3::X * x
			);
		}
	};
	for k in 0..3 {
		pallet(
			&mut b,
			Vec3::new(10.5, k as f32 * 0.13, 1.5),
			Quat::from_rotation_y(k as f32 * 0.07)
		);
	}
	b.invisible(Vec3::new(9.85, 0.0, 0.85), Vec3::new(11.15, 0.4, 2.15));
	pallet(
		&mut b,
		Vec3::new(11.75, 0.0, 3.2),
		Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(-1.3)
	);
}

/// Rusted shelving with a collapsed shelf and soggy boxes.
pub(super) fn shelving(
	b: &mut Builder,
	scene: &Scene
) {
	let Scene { rust, card_m, .. } = scene;
	// Rusted shelving with a collapsed shelf and soggy boxes.
	let (sx, sz0, sz1) = (11.55, -0.3, 0.0);
	let _ = (sz0, sz1);
	for (dx, dz) in [(-0.2, 4.5), (0.2, 4.5), (-0.2, 6.3), (0.2, 6.3)] {
		let _ = dx;
		b.piece(
			Vec3::new(sx + dx, 1.0, dz - 3.5),
			Vec3::new(0.04, 2.0, 0.04),
			Quat::IDENTITY,
			&rust,
			Vec3::ZERO
		);
	}
	for (k, y) in [0.1, 0.7, 1.3, 1.9].iter().enumerate() {
		let rot = if k == 1 {
			Quat::from_rotation_x(0.35)
		} else {
			Quat::IDENTITY
		};
		let yy = if k == 1 { y - 0.15 } else { *y };
		b.piece(
			Vec3::new(sx, yy, 1.9),
			Vec3::new(0.45, 0.02, 1.85),
			rot,
			&rust,
			Vec3::new(0.0, *y, 0.0)
		);
	}
	b.invisible(Vec3::new(sx - 0.25, 0.0, 0.95), Vec3::new(sx + 0.25, 2.0, 2.85));
	for (p, s, r) in [
		(Vec3::new(sx, 1.45, 1.4), Vec3::new(0.4, 0.28, 0.45), 0.1),
		(Vec3::new(sx - 0.02, 2.05, 2.3), Vec3::new(0.38, 0.25, 0.5), -0.2),
		(Vec3::new(sx - 0.6, 0.12, 2.4), Vec3::new(0.45, 0.22, 0.4), 0.9)
	] {
		b.deco(
			Cuboid::from_size(s).into(),
			&card_m,
			Transform::from_translation(p).with_rotation(Quat::from_euler(EulerRot::YXZ, r, 0.05, -0.12))
		);
	}
}

/// Office: desk with a note, tipped chair, fallen filing cabinet, squatter's corner.
pub(super) fn office(
	mut b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		desk_wood,
		rust,
		wood,
		paper_ms,
		fabric_m,
		tin_m,
		bottle_m,
		stain_ms,
		paper_mesh,
		..
	} = scene;
	// Office: desk with a note, tipped chair, fallen filing cabinet, papers everywhere.
	let desk = Vec3::new(-10.2, 0.0, -6.8);
	b.piece(
		desk + Vec3::new(0.0, 0.74, 0.0),
		Vec3::new(1.6, 0.04, 0.8),
		Quat::from_rotation_z(0.02),
		&desk_wood,
		Vec3::ZERO
	);
	for (dx, dz) in [(-0.75, -0.35), (0.75, -0.35), (-0.75, 0.35), (0.75, 0.35)] {
		b.piece(
			desk + Vec3::new(dx, 0.36, dz),
			Vec3::new(0.05, 0.72, 0.05),
			Quat::IDENTITY,
			&rust,
			Vec3::ZERO
		);
	}
	b.piece(
		desk + Vec3::new(0.45, 0.45, 0.0),
		Vec3::new(0.5, 0.5, 0.72),
		Quat::IDENTITY,
		&desk_wood,
		Vec3::ONE
	);
	b.invisible(desk - Vec3::new(0.82, 0.0, 0.42), desk + Vec3::new(0.82, 0.76, 0.42));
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
	// Chair on its back.
	let chair = Vec3::new(-9.0, 0.0, -5.6);
	let cr = Quat::from_rotation_y(2.2) * Quat::from_rotation_x(-FRAC_PI_2 + 0.1);
	b.piece(
		chair + Vec3::new(0.0, 0.25, 0.0),
		Vec3::new(0.45, 0.04, 0.45),
		cr,
		&wood,
		Vec3::ZERO
	);
	b.piece(
		chair + cr * Vec3::new(0.0, 0.25, -0.22) + Vec3::Y * 0.25,
		Vec3::new(0.45, 0.45, 0.03),
		cr,
		&wood,
		Vec3::ZERO
	);
	// Filing cabinet on its side.
	b.piece(
		Vec3::new(-7.3, 0.24, -7.2),
		Vec3::new(1.3, 0.47, 0.62),
		Quat::from_rotation_y(0.15),
		&rust,
		Vec3::ZERO
	);
	b.invisible(Vec3::new(-8.0, 0.0, -7.6), Vec3::new(-6.6, 0.48, -6.8));
	// Squatter's corner: stained mattress, cans and a bottle.
	let matt = Vec3::new(-10.7, 0.09, 6.6);
	b.deco(
		Cuboid::new(1.9, 0.18, 0.9).into(),
		&fabric_m,
		Transform::from_translation(matt).with_rotation(Quat::from_rotation_y(0.08))
	);
	b.invisible(matt - Vec3::new(0.95, 0.09, 0.45), matt + Vec3::new(0.95, 0.09, 0.45));
	decal(
		&mut b,
		&stain_ms[1],
		matt + Vec3::Y * 0.091,
		Vec2::new(0.8, 1.2),
		Vec3::Y,
		0.4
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
	b.deco(
		Cylinder::new(0.035, 0.3).into(),
		&bottle_m,
		Transform::from_xyz(-9.4, 0.15, 6.9)
	);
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
