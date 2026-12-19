//! The building shell. The walls, slab and partitions are data (`assets/maps/abandoned/*.ron`); what is
//! left here is what is random or animated: the south windows' dressing and their breakable panes, the
//! smashed window's ragged edges, and the roll-up door's slats and chain.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{light::NotShadowCaster, prelude::*};

use super::{
	geometry::jagged_edge,
	logic::{WindowStyle, DOOR_HALF, HEAD, OZ1, SILL, T, WINDOWS, WIN_HALF, Z0, Z1},
	materials::Scene,
	windows::window_dressing
};
use crate::{
	textures::Rng,
	world::{Aabb, Builder}
};

/// South wall with five windows, each sealed with glass an axe can break (or boards). Returns the breakable panes and the glass material.
pub(super) fn south_wall(
	mut b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	mut rng: &mut Rng,
	scene: &Scene
) -> (Vec<(Entity, usize, Aabb)>, Handle<StandardMaterial>) {
	let Scene {
		raw,
		rust,
		wood,
		rebar_m,
		glass_m,
		..
	} = scene;
	let oz1 = OZ1;
	let windows = WINDOWS;
	let win_half = WIN_HALF;
	let sill = SILL;
	let head = HEAD;
	// The five windows of the south wall (the wall is south_wall.ron).
	let pane_m = mats.add(StandardMaterial {
		base_color: Color::srgba(0.42, 0.46, 0.42, 0.22),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.08,
		reflectance: 0.7,
		..default()
	});
	let mut hall_panes: Vec<(Entity, usize, Aabb)> = Vec::new();
	for (cx, style) in windows {
		if style == WindowStyle::Smashed {
			// The wall under this window is knocked through almost to the floor (south_wall.ron); its edges are ragged.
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
	}
	(hall_panes, pane_m)
}

/// The roll-up door in the north wall (the wall, rails, housing and bottom bar are `north_door.ron`):
/// 30 slats, each dented and bowed a little differently, and the chain through the hasp to a ring in the
/// floor with its padlock's shackle.
pub(super) fn door_shutter(
	b: &mut Builder,
	scene: &Scene
) {
	let Scene {
		rust,
		rust_orange,
		galv_m,
		..
	} = scene;
	let door_half = DOOR_HALF;
	let door_h = 3.0;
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
	// Chain through the handle to a ring in the floor, and the shackle on the padlock.
	let zf = Z0 - T * 0.5 - 0.035;
	for k in 0..7 {
		let t = k as f32 / 6.0;
		let pos = Vec3::new(0.35 + t * 0.05, 0.3 - t * 0.26, zf - 0.06 - (t * PI).sin() * 0.03);
		let rot = Quat::from_rotation_z(0.2) * Quat::from_rotation_y(if k % 2 == 0 { 0.0 } else { FRAC_PI_2 });
		b.deco(
			Torus::new(0.012, 0.03).into(),
			galv_m,
			Transform::from_translation(pos).with_rotation(rot * Quat::from_rotation_x(FRAC_PI_2))
		);
	}
	b.deco(
		Torus::new(0.006, 0.022).into(),
		galv_m,
		Transform::from_xyz(0.36, 0.255, zf - 0.09).with_rotation(Quat::from_rotation_x(FRAC_PI_2))
	);
}
