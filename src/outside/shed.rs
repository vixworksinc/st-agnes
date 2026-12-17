//! The shed behind the building: shell, door, workbench and the axe.

use bevy::prelude::*;

use super::{
	logic::{shed_dims, ShedDims},
	meshes::{axe_parts, gable}
};
use crate::{
	interact::{Action, Interactable},
	story::{StoryAction, StoryProps},
	world::{Aabb, Builder, Mat}
};

/// The wooden shed behind the building, its door, and the axe inside.
pub(super) fn shed(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	wood: &Mat,
	rust: &Mat,
	door_m: &Mat,
	metal: &Handle<StandardMaterial>
) {
	shed_shell(b, wood, rust);
	let (hinge, col) = shed_door(b, door_m, metal);
	shed_workbench(b, mats, wood);
	let axe = shed_axe(b, mats);
	shed_story_props(b, mats, hinge, col, axe);
}

/// Walls, a sloping corrugated roof resting on them, rafters and the slab.
fn shed_shell(
	b: &mut Builder,
	wood: &Mat,
	rust: &Mat
) {
	let ShedDims {
		x,
		z,
		hw,
		hd,
		t,
		door,
		pitch,
		lo,
		hi
	} = shed_dims();
	b.wall(Vec3::new(x - hw, 0.0, z + hd - t), Vec3::new(x + hw, hi, z + hd), wood);
	for sx in [x - hw, x + hw - t] {
		b.wall(Vec3::new(sx, 0.0, z - hd), Vec3::new(sx + t, lo, z + hd), wood);
		b.deco(
			gable(t, 2.0 * hd, hi - lo, wood.tile),
			&wood.handle,
			Transform::from_xyz(sx, lo, z - hd)
		);
	}
	b.wall(Vec3::new(x - hw, 0.0, z - hd), Vec3::new(door.0, lo, z - hd + t), wood);
	b.wall(Vec3::new(door.1, 0.0, z - hd), Vec3::new(x + hw, lo, z - hd + t), wood);
	b.wall(
		Vec3::new(door.0, door.2, z - hd),
		Vec3::new(door.1, lo, z - hd + t),
		wood
	);
	// Sloping corrugated roof, resting on the walls, overhanging all round.
	let roof_rot = Quat::from_rotation_x(-pitch);
	b.piece(
		Vec3::new(x, (lo + hi) * 0.5 + 0.03, z),
		Vec3::new(hw * 2.0 + 0.4, 0.04, (hd * 2.0) / pitch.cos() + 0.5),
		roof_rot,
		rust,
		Vec3::new(x, 0.0, z)
	);
	// Rafters showing under the eaves.
	for k in 0..5 {
		let rx = x - hw + 0.1 + k as f32 * (hw * 2.0 - 0.2) / 4.0;
		b.deco(
			Cuboid::new(0.06, 0.09, (hd * 2.0) / pitch.cos() + 0.4).into(),
			&wood.handle,
			Transform::from_xyz(rx, (lo + hi) * 0.5 - 0.04, z).with_rotation(roof_rot)
		);
	}
	b.wall(
		Vec3::new(x - hw - 0.2, -0.02, z - hd - 0.2),
		Vec3::new(x + hw + 0.2, 0.05, z + hd + 0.2),
		wood
	);
}

/// The door, on a hinge at its left edge. Opened by the story. Returns the hinge entity and its collider.
fn shed_door(
	b: &mut Builder,
	door_m: &Mat,
	metal: &Handle<StandardMaterial>
) -> (Entity, usize) {
	let ShedDims { x, z, hd, t, door, .. } = shed_dims();
	let hinge = b
		.commands
		.spawn((
			Transform::from_xyz(door.0, 0.0, z - hd + t * 0.5),
			Visibility::default()
		))
		.id();
	let leaf = b.piece(
		Vec3::new((door.1 - door.0) * 0.5, door.2 * 0.5 + 0.03, 0.0),
		Vec3::new(door.1 - door.0, door.2 - 0.04, 0.04),
		Quat::IDENTITY,
		door_m,
		Vec3::new(x, 0.0, 0.0)
	);
	b.commands.entity(hinge).add_child(leaf);
	let handle_m = metal.clone();
	let knob = b
		.commands
		.spawn((
			Mesh3d(b.meshes.add(Sphere::new(0.03))),
			MeshMaterial3d(handle_m),
			Transform::from_xyz(door.1 - door.0 - 0.1, 1.0, -0.04)
		))
		.id();
	b.commands.entity(hinge).add_child(knob);
	let col = b.colliders.len();
	b.colliders.push(Aabb::new(
		Vec3::new(door.0, 0.0, z - hd - 0.02),
		Vec3::new(door.1, door.2, z - hd + t + 0.02)
	));
	let door_box = Aabb::new(
		Vec3::new(door.0, 0.0, z - hd - 0.2),
		Vec3::new(door.1, door.2, z - hd + 0.2)
	);
	b.commands.entity(hinge).insert(Interactable {
		prompt: "Open the shed".into(),
		bounds: door_box,
		action: Action::Story(StoryAction::OpenShed)
	});
	(hinge, col)
}

/// Inside: a workbench and junk.
fn shed_workbench(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	wood: &Mat
) {
	let ShedDims { x, z, hd, .. } = shed_dims();
	b.piece(
		Vec3::new(x + 0.6, 0.85, z + hd - 0.4),
		Vec3::new(1.6, 0.06, 0.6),
		Quat::IDENTITY,
		wood,
		Vec3::ZERO
	);
	for dx in [-0.15, 1.35] {
		b.piece(
			Vec3::new(x + dx, 0.42, z + hd - 0.4),
			Vec3::new(0.06, 0.84, 0.5),
			Quat::IDENTITY,
			wood,
			Vec3::ZERO
		);
	}
	b.colliders.push(Aabb::new(
		Vec3::new(x - 0.2, 0.0, z + hd - 0.7),
		Vec3::new(x + 1.4, 0.9, z + hd)
	));
	let can_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.55, 0.12, 0.08),
		perceptual_roughness: 0.6,
		metallic: 0.6,
		..default()
	});
	b.deco(
		Cylinder::new(0.1, 0.3).into(),
		&can_m,
		Transform::from_xyz(x + 1.0, 1.03, z + hd - 0.35)
	);
}

/// The axe hanging on the back wall.
fn shed_axe(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>
) -> Entity {
	let ShedDims { x, z, hd, t, .. } = shed_dims();
	let axe = b
		.commands
		.spawn((
			Transform::from_xyz(x - 0.8, 1.3, z + hd - t - 0.05).with_rotation(Quat::from_rotation_z(0.25)),
			Visibility::default()
		))
		.id();
	let haft_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.55, 0.38, 0.2),
		perceptual_roughness: 0.55,
		..default()
	});
	let head_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.45, 0.45, 0.47),
		metallic: 1.0,
		perceptual_roughness: 0.35,
		..default()
	});
	let edge_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.85, 0.85, 0.87),
		metallic: 1.0,
		perceptual_roughness: 0.15,
		..default()
	});
	for (mesh, m, tr) in axe_parts() {
		let mat = match m {
			0 => haft_m.clone(),
			1 => head_m.clone(),
			_ => edge_m.clone()
		};
		let e = b
			.commands
			.spawn((Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(mat), tr))
			.id();
		b.commands.entity(axe).add_child(e);
	}
	let axe_pos = Vec3::new(x - 0.8, 1.3, z + hd - 0.1);
	b.commands.entity(axe).insert(Interactable {
		prompt: "Take the axe".into(),
		bounds: Aabb::from_center_size(axe_pos, Vec3::new(0.5, 0.9, 0.3)),
		action: Action::Story(StoryAction::TakeAxe)
	});
	axe
}

/// What the story needs to know about the shed.
fn shed_story_props(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	hinge: Entity,
	col: usize,
	axe: Entity
) {
	b.commands.insert_resource(StoryProps {
		door_trap:  Some(Aabb::new(Vec3::new(-1.6, -0.5, -8.35), Vec3::new(1.6, 3.0, -7.7))),
		shed_door:  Some((hinge, col)),
		axe:        Some(axe),
		glass_mat:  mats.add(StandardMaterial {
			base_color: Color::srgba(0.6, 0.66, 0.62, 0.5),
			alpha_mode: AlphaMode::Blend,
			perceptual_roughness: 0.05,
			reflectance: 0.8,
			..default()
		}),
		shard_mesh: b.meshes.add(Triangle3d::new(
			Vec3::new(-0.5, 0.0, -0.4),
			Vec3::new(0.5, 0.0, -0.2),
			Vec3::new(0.0, 0.003, 0.6)
		))
	});
}
