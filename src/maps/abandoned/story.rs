//! What the story needs: breakable panes, the alarm sign, room names, the guard's graph and the outside.

use bevy::prelude::*;

use super::{
	geometry::decal,
	logic::{FLOOD_FLOOR, T, X0, X1, Z0, Z1},
	materials::{decal_mat, Scene}
};
use crate::{
	interact::{Action, Interactable},
	textures::{self as tex, Rng},
	world::{Aabb, Builder, Mat}
};

/// Hook the hall and wing panes up to the story.
pub(super) fn window_panes(
	b: &mut Builder,
	hall_panes: &[(Entity, usize, Aabb)],
	ext: &crate::maps::extension::Ext
) {
	// ---- what the story needs ----------------------------------------------------
	let mut panes: Vec<crate::story::Pane> = Vec::new();
	for (glass, collider, bounds) in hall_panes.iter().chain(ext.panes.iter()) {
		let i = panes.len();
		b.commands.entity(*glass).insert(Interactable {
			prompt: "Break the window".into(),
			bounds: Aabb::new(
				bounds.min - Vec3::new(0.0, 0.0, 0.4),
				bounds.max + Vec3::new(0.0, 0.0, 0.4)
			),
			action: Action::Story(crate::story::StoryAction::BreakWindow(i))
		});
		panes.push(crate::story::Pane {
			glass:    *glass,
			collider: *collider,
			bounds:   *bounds,
			broken:   false
		});
	}
	b.commands.insert_resource(crate::story::Windows(panes));
}

/// The roll-up door is wired to an alarm. A sign says so.
pub(super) fn alarm_sign(
	mut b: &mut Builder,
	mut mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) {
	// The roll-up door is wired to an alarm. A sign says so.
	let sign_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.6, 0.06, 0.04),
		perceptual_roughness: 0.6,
		..default()
	});
	let sign_pos = Vec3::new(2.5, 1.7, Z0 - T - 0.02);
	b.commands.spawn((
		Mesh3d(b.meshes.add(Cuboid::new(0.7, 0.45, 0.02))),
		MeshMaterial3d(sign_m),
		Transform::from_translation(sign_pos),
		Interactable {
			prompt: "Read the sign".into(),
			bounds: Aabb::from_center_size(sign_pos, Vec3::new(0.8, 0.55, 0.3)),
			action: Action::Message(
				"WARNING: THIS DOOR IS ALARMED. Security responds to any entry. Trespassers will be prosecuted.".into()
			)
		}
	));
	let door_box = Aabb::new(Vec3::new(-1.6, 0.0, Z0 - T - 0.4), Vec3::new(1.6, 2.8, Z0));
	b.commands.spawn((
		Transform::from_xyz(0.0, 1.2, Z0 - T),
		Interactable {
			prompt: "Try the door".into(),
			bounds: door_box,
			action: Action::Story(crate::story::StoryAction::TryDoor)
		}
	));
	let warn_img = images.add(tex::graffiti(
		"ALARMED",
		Vec3::new(0.95, 0.95, 0.9),
		None,
		false,
		0.6,
		2001
	));
	let warn_m = decal_mat(&mut mats, warn_img, 0.6);
	decal(
		&mut b,
		&warn_m,
		sign_pos - Vec3::Z * 0.012,
		Vec2::new(0.62, 0.23),
		Vec3::NEG_Z,
		0.0,
		0.004
	);
}

/// Room names for the story.
pub(super) fn room_list(
	b: &mut Builder,
	ext: &crate::maps::extension::Ext
) {
	let mut rooms: Vec<(String, Aabb)> = vec![
		(
			"Roof collapse".into(),
			Aabb::new(Vec3::new(-3.6, -1.0, 0.9), Vec3::new(1.1, 4.0, 4.6))
		),
		(
			"Security office".into(),
			Aabb::new(Vec3::new(X0, -1.0, Z0), Vec3::new(-6.0, 4.0, -2.0))
		),
		(
			"Flooded back room".into(),
			Aabb::new(Vec3::new(5.0, -1.0, Z0), Vec3::new(X1, 4.0, -1.0))
		),
		(
			"Entrance".into(),
			Aabb::new(Vec3::new(-6.0, -1.0, Z0), Vec3::new(5.0, 4.0, -1.0))
		),
		(
			"Main hall".into(),
			Aabb::new(Vec3::new(X0, -1.0, -2.0), Vec3::new(X1, 4.0, Z1))
		),
	];
	rooms.extend(ext.rooms.iter().cloned());
	b.commands.insert_resource(crate::story::RoomList(rooms));
	b.commands.insert_resource(crate::security::Vents(ext.vents.clone()));
}

/// The guard's walking graph: the hall's ground floor, then the wing and upper floors.
pub(super) fn guard_graph(
	b: &mut Builder,
	ext: &crate::maps::extension::Ext
) {
	// The guard's walking graph: the hall's ground floor, then the wing and upper floors.
	let mut nodes = ext.nodes.clone();
	let mut edges = ext.edges.clone();
	let base = nodes.len();
	let ground = [
		(-9.0, -5.0),
		(-9.1, -0.8),
		(-6.0, 2.0),
		(-8.0, 6.0),
		(-4.5, 6.8),
		(3.0, 6.8),
		(8.5, 5.0),
		(6.0, 1.5),
		(7.8, 0.2),
		(7.8, -3.0),
		(10.5, -5.5),
		(0.0, -5.0),
		(-4.0, -4.5),
		(3.0, -3.0),
		(-1.5, -1.0),
		(-10.8, 0.6)
	];
	for (x, z) in ground {
		let y = if x > 5.0 && z < -1.0 { FLOOD_FLOOR } else { 0.0 };
		nodes.push(Vec3::new(x, y, z));
	}
	for (a, c) in [
		(0, 1),
		(1, 2),
		(2, 3),
		(3, 4),
		(4, 5),
		(5, 6),
		(6, 7),
		(7, 8),
		(8, 9),
		(9, 10),
		(7, 14),
		(14, 11),
		(11, 12),
		(11, 13),
		(13, 7),
		(12, 14),
		(2, 14),
		(1, 15),
		(15, 2)
	] {
		edges.push((base + a, base + c));
	}
	edges.push((base + 15, ext.hall_link));
	// His spare batteries are kept up in the nurses' station: the ground floor's cut off.
	let station = Vec3::new(-25.0, crate::maps::extension::LEVEL, -4.6);
	let office = (0..nodes.len())
		.min_by(|x, y| nodes[*x].distance(station).total_cmp(&nodes[*y].distance(station)))
		.unwrap_or(base);
	b.commands
		.insert_resource(crate::guard::NavGraph::new(nodes, edges, office, base + 11));
}

/// Outside: the clearing, the woods and the shed.
pub(super) fn surroundings(
	mut b: &mut Builder,
	mut mats: &mut Assets<StandardMaterial>,
	mut images: &mut Assets<Image>,
	mut rng: &mut Rng,
	assets: &AssetServer,
	scene: &Scene
) {
	let Scene {
		outside,
		raw,
		floor,
		dirt,
		rust,
		wood,
		galv_m,
		..
	} = scene;
	// ---- outside: the clearing, the woods and the shed --------------------------------
	crate::outside::build(
		&mut b,
		&mut mats,
		&mut images,
		&mut rng,
		assets,
		&dirt,
		&wood,
		&rust,
		&raw,
		&galv_m,
		&outside
	);
	crate::outside::road(&mut b, &mut mats, &mut images, &mut rng, &assets, &raw, &galv_m);
	if !crate::journey::on() {
		crate::scenery::build(&mut b, &mut mats, &mut rng);
	}
	crate::hospital::build(
		&mut b,
		&assets,
		&mut mats,
		&mut rng,
		&rust,
		&raw,
		&galv_m,
		&Mat {
			handle: floor.handle.clone(),
			tile:   3.0
		}
	);
	crate::hospital::car_park_dress(&mut b, &mut mats, &mut images, &assets, &raw, &galv_m);
	crate::overgrowth::build(&mut b, &assets, &mut mats, &mut images, &mut rng);
}
