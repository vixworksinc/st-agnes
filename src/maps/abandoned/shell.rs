//! The building shell: slab, outer walls and interior partitions.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{pbr::NotShadowCaster, prelude::*};

use super::{
	geometry::{corridor_doors, jagged_edge, split_x, split_x_neg, split_z, split_z_neg},
	logic::{
		WindowStyle, BD0, BD1, BREACH_TOP, BREACH_Z0, BREACH_Z1, DOOR_HALF, FLOOD_FLOOR, H, HEAD, OX0, OX1, OZ0, OZ1,
		SILL, T, WALL_BOTTOM, WINDOWS, WIN_HALF, X0, X1, Z0, Z1
	},
	materials::Scene,
	windows::window_dressing
};
use crate::{
	textures::Rng,
	world::{Aabb, Builder}
};

/// The building slab: everywhere at 0 except the sunken back room.
pub(super) fn ground_slab(
	b: &mut Builder,
	scene: &Scene
) {
	let Scene { floor, floor_back, .. } = scene;
	let ox0 = OX0;
	let ox1 = OX1;
	let oz0 = OZ0;
	let oz1 = OZ1;
	// ========================================================================
	// Ground, floors
	// ========================================================================
	// Building slab: everywhere at 0 except the sunken back room.
	b.wall(Vec3::new(ox0, -1.0, oz0), Vec3::new(5.0, 0.0, oz1), &floor);
	b.wall(Vec3::new(5.0, -1.0, -1.0), Vec3::new(ox1, 0.0, oz1), &floor);
	b.wall(
		Vec3::new(5.0, -1.0, oz0),
		Vec3::new(ox1, FLOOD_FLOOR, -1.0),
		&floor_back
	);
}

/// South wall with five windows, each sealed with glass an axe can break (or boards). Returns the breakable panes and the glass material.
pub(super) fn south_wall(
	mut b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	mut rng: &mut Rng,
	scene: &Scene
) -> (Vec<(Entity, usize, Aabb)>, Handle<StandardMaterial>) {
	let Scene {
		wall_hall,
		raw,
		facade,
		rust,
		wood,
		rebar_m,
		glass_m,
		..
	} = scene;
	let ox0 = OX0;
	let ox1 = OX1;
	let oz1 = OZ1;
	let windows = WINDOWS;
	let win_half = WIN_HALF;
	let sill = SILL;
	let head = HEAD;
	// ========================================================================
	// Outer walls (painted inside, bare concrete outside)
	// ========================================================================
	// South wall with five windows.
	let pane_m = mats.add(StandardMaterial {
		base_color: Color::srgba(0.42, 0.46, 0.42, 0.22),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.08,
		reflectance: 0.7,
		..default()
	});
	let mut hall_panes: Vec<(Entity, usize, Aabb)> = Vec::new();
	let mut x = ox0;
	for (cx, style) in windows {
		split_z(
			&mut b,
			Vec3::new(x, WALL_BOTTOM, Z1),
			Vec3::new(cx - win_half, head, oz1),
			&wall_hall,
			&facade
		);
		if style == WindowStyle::Smashed {
			// The wall under this window has been knocked through almost to the floor.
			split_z(
				&mut b,
				Vec3::new(cx - win_half, WALL_BOTTOM, Z1),
				Vec3::new(cx - 0.62, 0.72, oz1),
				&wall_hall,
				&facade
			);
			split_z(
				&mut b,
				Vec3::new(cx + 0.35, WALL_BOTTOM, Z1),
				Vec3::new(cx + win_half, 0.42, oz1),
				&wall_hall,
				&facade
			);
			split_z(
				&mut b,
				Vec3::new(cx - 0.62, WALL_BOTTOM, Z1),
				Vec3::new(cx + 0.35, 0.06, oz1),
				&wall_hall,
				&facade
			);
			jagged_edge(
				&mut b,
				&mut rng,
				Vec3::new(cx - 0.62, 0.72, Z1 + T / 2.0),
				Vec3::new(cx + 0.35, 0.06, Z1 + T / 2.0),
				&raw,
				&rebar_m
			);
			jagged_edge(
				&mut b,
				&mut rng,
				Vec3::new(cx + 0.35, 0.42, Z1 + T / 2.0),
				Vec3::new(cx + win_half, 0.42, Z1 + T / 2.0),
				&raw,
				&rebar_m
			);
		} else {
			split_z(
				&mut b,
				Vec3::new(cx - win_half, WALL_BOTTOM, Z1),
				Vec3::new(cx + win_half, sill, oz1),
				&wall_hall,
				&facade
			);
		}
		window_dressing(
			&mut b, &mut rng, cx, win_half, sill, head, style, &rust, &wood, &glass_m, &rebar_m
		);
		// Every window is sealed: boarded ones for good, the rest with glass an axe can break.
		let pane_bottom = if style == WindowStyle::Smashed { 0.06 } else { sill };
		let bounds = Aabb::new(
			Vec3::new(cx - win_half, pane_bottom, Z1),
			Vec3::new(cx + win_half, head, oz1)
		);
		let col = b.colliders.len();
		b.colliders.push(bounds);
		if style != WindowStyle::Boarded {
			let glass = b
				.commands
				.spawn((
					Mesh3d(b.meshes.add(Cuboid::new(win_half * 2.0, head - pane_bottom, 0.008))),
					MeshMaterial3d(pane_m.clone()),
					Transform::from_xyz(cx, (pane_bottom + head) / 2.0, oz1 - 0.06),
					NotShadowCaster
				))
				.id();
			hall_panes.push((glass, col, bounds));
		}
		x = cx + win_half;
	}
	split_z(
		&mut b,
		Vec3::new(x, WALL_BOTTOM, Z1),
		Vec3::new(ox1, head, oz1),
		&wall_hall,
		&facade
	);
	split_z(
		&mut b,
		Vec3::new(ox0, head, Z1),
		Vec3::new(ox1, H, oz1),
		&wall_hall,
		&facade
	);
	(hall_panes, pane_m)
}

/// North wall with the entrance: a roll-up door, shut, chained and padlocked.
pub(super) fn north_door(
	mut b: &mut Builder,
	scene: &Scene
) {
	let Scene {
		wall_hall,
		wall_office,
		wall_back,
		facade,
		rust,
		rust_orange,
		galv_m,
		..
	} = scene;
	let ox0 = OX0;
	let ox1 = OX1;
	let oz0 = OZ0;
	let door_half = DOOR_HALF;
	// North wall with the entrance: a roll-up door, shut, chained and padlocked.
	let door_h = 3.0;
	split_z_neg(
		&mut b,
		Vec3::new(ox0, WALL_BOTTOM, oz0),
		Vec3::new(-6.0, H, Z0),
		&wall_office,
		&facade
	);
	split_z_neg(
		&mut b,
		Vec3::new(-6.0, WALL_BOTTOM, oz0),
		Vec3::new(-door_half, H, Z0),
		&wall_hall,
		&facade
	);
	split_z_neg(
		&mut b,
		Vec3::new(door_half, WALL_BOTTOM, oz0),
		Vec3::new(5.0, H, Z0),
		&wall_hall,
		&facade
	);
	split_z_neg(
		&mut b,
		Vec3::new(5.0, WALL_BOTTOM, oz0),
		Vec3::new(ox1, H, Z0),
		&wall_back,
		&facade
	);
	split_z_neg(
		&mut b,
		Vec3::new(-door_half, door_h, oz0),
		Vec3::new(door_half, H, Z0),
		&wall_hall,
		&facade
	);
	for i in 0..30 {
		let y = door_h - 0.05 - i as f32 * 0.1;
		// A dent where someone once kicked it, and the odd slat bowed outward.
		let dent = (-((y - 0.7).powi(2) / 0.08)).exp() * 0.035;
		let bow = if i % 7 == 3 { 0.012 } else { 0.0 };
		b.deco(
			Cuboid::new(door_half * 2.0, 0.095, 0.03).into(),
			if i % 5 == 2 { &rust.handle } else { &rust_orange.handle },
			Transform::from_xyz(0.0, y, Z0 - T * 0.5 + dent - bow).with_rotation(Quat::from_rotation_x(0.04))
		);
	}
	b.invisible(
		Vec3::new(-door_half, 0.0, Z0 - T * 0.5 - 0.05),
		Vec3::new(door_half, door_h, Z0 - T * 0.5 + 0.05)
	);
	// Bottom bar, hasp, chain through the handle to a ring in the floor, padlock.
	let zf = Z0 - T * 0.5 - 0.035;
	b.deco(
		Cuboid::new(door_half * 2.0, 0.06, 0.05).into(),
		&rust.handle,
		Transform::from_xyz(0.0, 0.05, zf)
	);
	b.deco(
		Cuboid::new(0.18, 0.05, 0.04).into(),
		&galv_m,
		Transform::from_xyz(0.35, 0.32, zf - 0.02)
	);
	for k in 0..7 {
		let t = k as f32 / 6.0;
		let pos = Vec3::new(0.35 + t * 0.05, 0.3 - t * 0.26, zf - 0.06 - (t * PI).sin() * 0.03);
		let rot = Quat::from_rotation_z(0.2) * Quat::from_rotation_y(if k % 2 == 0 { 0.0 } else { FRAC_PI_2 });
		b.deco(
			Torus::new(0.012, 0.03).into(),
			&galv_m,
			Transform::from_translation(pos).with_rotation(rot * Quat::from_rotation_x(FRAC_PI_2))
		);
	}
	b.deco(
		Cuboid::new(0.07, 0.065, 0.025).into(),
		&galv_m,
		Transform::from_xyz(0.36, 0.21, zf - 0.09)
	);
	b.deco(
		Torus::new(0.006, 0.022).into(),
		&galv_m,
		Transform::from_xyz(0.36, 0.255, zf - 0.09).with_rotation(Quat::from_rotation_x(FRAC_PI_2))
	);
	b.piece(
		Vec3::new(0.0, door_h + 0.25, Z0 - T * 0.5),
		Vec3::new(door_half * 2.0 + 0.2, 0.5, 0.45),
		Quat::IDENTITY,
		&rust_orange,
		Vec3::ZERO
	);
	for sx in [-1.0, 1.0] {
		b.piece(
			Vec3::new(sx * (door_half - 0.03), door_h / 2.0, Z0 - T * 0.5),
			Vec3::new(0.06, door_h, 0.1),
			Quat::IDENTITY,
			&rust,
			Vec3::ZERO
		);
	}
}

/// West wall: double doors into the wing corridor, and the lift.
pub(super) fn west_wall(
	mut b: &mut Builder,
	scene: &Scene
) {
	let Scene {
		wall_hall,
		wall_office,
		facade,
		rust,
		wood,
		wall_white,
		..
	} = scene;
	let ox0 = OX0;
	let oz0 = OZ0;
	let oz1 = OZ1;
	let breach_z0 = BREACH_Z0;
	let breach_z1 = BREACH_Z1;
	let breach_top = BREACH_TOP;
	// West wall: double doors (long since off their hinges) into the wing corridor;
	// just south of them, the lift (its doors forced open).
	let (lift0, lift1) = crate::maps::extension::SH_DOOR;
	split_x_neg(
		&mut b,
		Vec3::new(ox0, WALL_BOTTOM, oz0),
		Vec3::new(X0, H, -2.0),
		&wall_office,
		&facade
	);
	split_x_neg(
		&mut b,
		Vec3::new(ox0, WALL_BOTTOM, -2.0),
		Vec3::new(X0, H, breach_z0),
		&wall_white,
		&facade
	);
	split_x_neg(
		&mut b,
		Vec3::new(ox0, WALL_BOTTOM, breach_z1),
		Vec3::new(X0, H, lift0),
		&wall_white,
		&facade
	);
	split_x_neg(
		&mut b,
		Vec3::new(ox0, 2.2, lift0),
		Vec3::new(X0, H, lift1),
		&wall_white,
		&facade
	);
	split_x_neg(
		&mut b,
		Vec3::new(ox0, WALL_BOTTOM, lift1),
		Vec3::new(X0, H, oz1),
		&wall_white,
		&facade
	);
	split_x_neg(
		&mut b,
		Vec3::new(ox0, breach_top, breach_z0),
		Vec3::new(X0, H, breach_z1),
		&wall_white,
		&facade
	);
	split_x_neg(
		&mut b,
		Vec3::new(ox0, WALL_BOTTOM, breach_z0),
		Vec3::new(X0, 0.12, breach_z1),
		&wall_hall,
		&facade
	);
	corridor_doors(&mut b, breach_z0, breach_z1, breach_top, &rust, &wood);
}

/// East wall, with two high windows in the back room.
pub(super) fn east_wall(
	mut b: &mut Builder,
	scene: &Scene
) {
	let Scene {
		wall_back,
		facade,
		rust,
		wall_grey,
		..
	} = scene;
	let ox1 = OX1;
	let oz0 = OZ0;
	let oz1 = OZ1;
	// East wall.
	// Back room part of the east wall: two high windows the low sun shines through onto the water.
	let east_windows = [(-6.6f32, -5.4f32), (-3.6, -2.4)];
	let (ew_sill, ew_head) = (2.1, 3.2);
	let mut z = oz0;
	for (w0, w1) in east_windows {
		split_x(
			&mut b,
			Vec3::new(X1, WALL_BOTTOM, z),
			Vec3::new(ox1, H, w0),
			&wall_back,
			&facade
		);
		split_x(
			&mut b,
			Vec3::new(X1, WALL_BOTTOM, w0),
			Vec3::new(ox1, ew_sill, w1),
			&wall_back,
			&facade
		);
		split_x(
			&mut b,
			Vec3::new(X1, ew_head, w0),
			Vec3::new(ox1, H, w1),
			&wall_back,
			&facade
		);
		for k in 0..3 {
			let zz = w0 + (w1 - w0) * (k as f32 + 0.5) / 3.0;
			b.piece(
				Vec3::new(X1 + 0.08, (ew_sill + ew_head) / 2.0, zz),
				Vec3::new(0.03, ew_head - ew_sill, 0.03),
				Quat::IDENTITY,
				&rust,
				Vec3::ZERO
			);
		}
		b.invisible(Vec3::new(X1, ew_sill, w0), Vec3::new(ox1, ew_head, w1));
		z = w1;
	}
	split_x(
		&mut b,
		Vec3::new(X1, WALL_BOTTOM, z),
		Vec3::new(ox1, H, -1.0),
		&wall_back,
		&facade
	);
	split_x(
		&mut b,
		Vec3::new(X1, WALL_BOTTOM, -1.0),
		Vec3::new(ox1, H, oz1),
		&wall_grey,
		&facade
	);
}

/// Interior partitions: the office and the back room.
pub(super) fn partitions(
	mut b: &mut Builder,
	scene: &Scene
) {
	let Scene {
		wall_hall,
		wall_office,
		wall_back,
		wood,
		glass_m,
		..
	} = scene;
	let bd0 = BD0;
	let bd1 = BD1;
	// ========================================================================
	// Partitions
	// ========================================================================
	// Office (NW): wall along z = -2 with a doorway, wall along x = -6 with a smashed interior window.
	let (od0, od1, part_door_h) = (-9.6, -8.6, 2.2);
	split_z(
		&mut b,
		Vec3::new(X0, WALL_BOTTOM, -2.15),
		Vec3::new(od0, H, -1.85),
		&wall_office,
		&wall_hall
	);
	split_z(
		&mut b,
		Vec3::new(od1, WALL_BOTTOM, -2.15),
		Vec3::new(-5.85, H, -1.85),
		&wall_office,
		&wall_hall
	);
	split_z(
		&mut b,
		Vec3::new(od0, part_door_h, -2.15),
		Vec3::new(od1, H, -1.85),
		&wall_office,
		&wall_hall
	);
	let (iw0, iw1, iw_sill, iw_head) = (-6.0, -3.4, 1.0, 2.2);
	split_x(
		&mut b,
		Vec3::new(-6.15, WALL_BOTTOM, Z0),
		Vec3::new(-5.85, H, iw0),
		&wall_office,
		&wall_hall
	);
	split_x(
		&mut b,
		Vec3::new(-6.15, WALL_BOTTOM, iw1),
		Vec3::new(-5.85, H, -2.15),
		&wall_office,
		&wall_hall
	);
	split_x(
		&mut b,
		Vec3::new(-6.15, WALL_BOTTOM, iw0),
		Vec3::new(-5.85, iw_sill, iw1),
		&wall_office,
		&wall_hall
	);
	split_x(
		&mut b,
		Vec3::new(-6.15, iw_head, iw0),
		Vec3::new(-5.85, H, iw1),
		&wall_office,
		&wall_hall
	);
	for (z, len) in [(-5.7, 0.5), (-3.65, 0.35)] {
		let shard = Triangle3d::new(
			Vec3::new(0.0, 0.0, 0.0),
			Vec3::new(0.0, len, 0.0),
			Vec3::new(0.0, 0.0, len * 0.7)
		);
		b.deco(shard.into(), &glass_m, Transform::from_xyz(-6.0, iw_sill, z));
	}
	// Broken office door lying in the hall.
	b.piece(
		Vec3::new(-8.4, 0.03, -0.9),
		Vec3::new(0.9, 0.045, 2.05),
		Quat::from_rotation_y(0.4),
		&wood,
		Vec3::ZERO
	);
	b.invisible(Vec3::new(-9.2, 0.0, -1.9), Vec3::new(-7.6, 0.055, 0.1));

	// Back room (NE): wall along z = -1 with a doorway, wall along x = 5.
	split_z(
		&mut b,
		Vec3::new(5.0, WALL_BOTTOM, -1.15),
		Vec3::new(bd0, H, -0.85),
		&wall_back,
		&wall_hall
	);
	split_z(
		&mut b,
		Vec3::new(bd1, WALL_BOTTOM, -1.15),
		Vec3::new(X1, H, -0.85),
		&wall_back,
		&wall_hall
	);
	split_z(
		&mut b,
		Vec3::new(bd0, part_door_h, -1.15),
		Vec3::new(bd1, H, -0.85),
		&wall_back,
		&wall_hall
	);
	split_x(
		&mut b,
		Vec3::new(4.85, WALL_BOTTOM, Z0),
		Vec3::new(5.15, H, -1.15),
		&wall_hall,
		&wall_back
	);
	// Its door hangs off one hinge.
	b.piece(
		Vec3::new(bd1 - 0.2, 1.0, -1.75),
		Vec3::new(0.045, 2.05, 0.85),
		Quat::from_rotation_y(0.5) * Quat::from_rotation_x(0.12) * Quat::from_rotation_z(-0.08),
		&wood,
		Vec3::ZERO
	);
}
