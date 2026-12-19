//! Where the minigames are: contextual props on the walls of the wing corridor on
//! every floor, and on a few cells of each backrooms level as it is built.

use bevy::prelude::*;

use super::{EscapeLamp, EscapeProp, EscapeState, Kind};
use crate::{
	backrooms::Backrooms,
	interact::{Action, Interactable},
	maps::extension::LEVEL,
	story::RoomList,
	textures::Rng,
	world::Aabb
};

/// One place a minigame can be played.
#[derive(Clone, Debug)]
pub struct Spot {
	pub kind:   Kind,
	/// Middle of the prop.
	pub at:     Vec3,
	/// Which way it faces, horizontal.
	pub facing: Vec3,
	/// Backrooms level it is on, if any.
	pub level:  Option<usize>,
	/// A note to read nearby (the padlock's code) goes here.
	pub note:   Option<Vec3>
}

impl Spot {
	/// Where you stand: a metre and a half in front, feet on the floor.
	pub fn stand(&self) -> Vec3 {
		let p = self.at + self.facing * 1.4;
		Vec3::new(p.x, self.at.y - self.height() + 0.02, p.z)
	}

	/// Height of the prop's middle above the floor.
	fn height(&self) -> f32 {
		match self.kind {
			Kind::Vent => 0.7,
			Kind::Hide | Kind::Barricade | Kind::Lock => 1.0,
			_ => 1.4
		}
	}

	pub fn yaw(&self) -> f32 {
		// Looking at it: opposite of its facing.
		self.facing.x.atan2(self.facing.z)
	}

	pub fn bounds(&self) -> Aabb {
		let side = if self.facing.x.abs() > 0.5 { Vec3::Z } else { Vec3::X };
		let half = side * 0.45 + Vec3::Y * 0.6 + self.facing.abs() * 0.15;
		Aabb::new(self.at + self.facing * 0.2 - half, self.at + self.facing * 0.2 + half)
	}
}

/// The wing corridor: runs x -52..-12, walls at z = -1.1 (north, faces +Z) and +1.1 (south, faces -Z).
/// Placed clear of the power boxes (x -30, -32, -34.5, -49.5, -30.5).
fn main_spots() -> Vec<Spot> {
	let north = |x: f32, floor: f32, kind, h: f32| Spot {
		kind,
		at: Vec3::new(x, floor * LEVEL + h, -1.05),
		facing: Vec3::Z,
		level: None,
		note: (kind == Kind::Lock).then(|| Vec3::new(x + 3.0, floor * LEVEL + 1.3, -1.05))
	};
	let south = |x: f32, floor: f32, kind, h: f32| Spot {
		kind,
		at: Vec3::new(x, floor * LEVEL + h, 1.05),
		facing: Vec3::NEG_Z,
		level: None,
		note: (kind == Kind::Lock).then(|| Vec3::new(x - 3.0, floor * LEVEL + 1.3, 1.05))
	};
	vec![
		north(-42.0, 1.0, Kind::Lock, 1.0),
		south(-26.0, 0.0, Kind::Wires, 1.4),
		north(-22.0, 2.0, Kind::Barricade, 1.0),
		south(-40.0, 3.0, Kind::Hide, 1.0),
		south(-20.0, 1.0, Kind::Vent, 0.7),
		north(-38.0, 2.0, Kind::Radio, 1.4),
	]
}

fn colour(kind: Kind) -> Color {
	match kind {
		Kind::Lock => Color::srgb(0.30, 0.22, 0.12),
		Kind::Wires => Color::srgb(0.30, 0.33, 0.30),
		Kind::Barricade => Color::srgb(0.34, 0.26, 0.16),
		Kind::Hide => Color::srgb(0.25, 0.30, 0.34),
		Kind::Vent => Color::srgb(0.38, 0.38, 0.36),
		Kind::Radio => Color::srgb(0.16, 0.17, 0.16)
	}
}

/// Body size (x wide, y tall, z deep) by kind.
fn size(kind: Kind) -> Vec3 {
	match kind {
		Kind::Lock => Vec3::new(0.9, 2.0, 0.12),
		Kind::Wires => Vec3::new(0.5, 0.7, 0.16),
		Kind::Barricade => Vec3::new(0.9, 2.0, 0.12),
		Kind::Hide => Vec3::new(0.8, 2.0, 0.4),
		Kind::Vent => Vec3::new(0.7, 0.5, 0.08),
		Kind::Radio => Vec3::new(0.42, 0.26, 0.2)
	}
}

/// Put one spot's prop into the world.
fn build_prop(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	i: usize,
	spot: &Spot,
	seed: u64
) {
	let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
	let bulb = meshes.add(Sphere::new(0.04));
	let body = mats.add(StandardMaterial {
		base_color: colour(spot.kind),
		perceptual_roughness: 0.6,
		metallic: 0.3,
		..default()
	});
	let lamp = mats.add(StandardMaterial {
		base_color: Color::srgb(0.9, 0.55, 0.05),
		emissive: LinearRgba::rgb(5.0, 2.4, 0.1),
		..default()
	});
	let sz = size(spot.kind);
	let rot = Quat::from_rotation_arc(Vec3::Z, spot.facing);
	let root = commands
		.spawn((
			EscapeProp(i),
			Transform::from_translation(spot.at).with_rotation(rot),
			Visibility::default(),
			Interactable {
				prompt: spot.kind.prompt().into(),
				bounds: spot.bounds(),
				// The use itself is handled by `use_spot` (it needs the E press and the spot index).
				action: Action::ToggleLight(Entity::PLACEHOLDER)
			}
		))
		.id();
	let body_e = commands
		.spawn((Mesh3d(cube.clone()), MeshMaterial3d(body), Transform::from_scale(sz)))
		.id();
	let bulb_e = commands
		.spawn((
			EscapeLamp(i),
			Mesh3d(bulb),
			MeshMaterial3d(lamp),
			Transform::from_xyz(sz.x * 0.38, sz.y * 0.42, sz.z * 0.55)
		))
		.id();
	let glow = commands
		.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.6, 0.15),
				intensity: 1_800.0,
				range: 2.5,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_xyz(sz.x * 0.38, sz.y * 0.42, 0.4)
		))
		.id();
	commands.entity(root).add_children(&[body_e, bulb_e, glow]);
	if let Some(n) = spot.note {
		let dir = spot.facing;
		let paper = mats.add(StandardMaterial {
			base_color: Color::srgb(0.75, 0.72, 0.6),
			..default()
		});
		let note_at = n;
		commands.spawn((
			Mesh3d(cube),
			MeshMaterial3d(paper),
			Transform::from_translation(note_at)
				.with_rotation(rot)
				.with_scale(Vec3::new(0.22, 0.3, 0.01)),
			Interactable {
				prompt: "Scrawled note".into(),
				bounds: Aabb::new(
					note_at + dir * 0.2 - Vec3::new(0.3, 0.3, 0.3) * (Vec3::ONE - dir.abs()) - dir.abs() * 0.15,
					note_at + dir * 0.2 + Vec3::new(0.3, 0.3, 0.3) * (Vec3::ONE - dir.abs()) + dir.abs() * 0.15
				),
				action: Action::Message(format!(
					"Scrawled on the wall in marker: {}",
					super::lock::Lock::new(seed).note()
				))
			}
		));
	}
}

/// Builds the wing corridor's props once the map is up.
pub(super) fn spawn_main(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	rooms: Res<RoomList>,
	title: Res<crate::title::Title>,
	existing: Query<(), With<EscapeProp>>,
	mut state: ResMut<EscapeState>
) {
	if rooms.0.is_empty() || title.on || !existing.is_empty() {
		return;
	}
	state.spots = main_spots();
	state.done = vec![false; state.spots.len()];
	state.jammed = vec![0.0; state.spots.len()];
	state.placed.clear();
	state.seed = super::systems::world_seed();
	state.active = None;
	let spots = state.spots.clone();
	for (i, s) in spots.iter().enumerate() {
		build_prop(
			&mut commands,
			&mut meshes,
			&mut mats,
			i,
			s,
			super::systems::spot_seed(state.seed, i)
		);
	}
}

/// Three spots on every backrooms level, the first time it is built.
pub(super) fn spawn_backrooms(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	world: Res<Backrooms>,
	mut state: ResMut<EscapeState>
) {
	if state.spots.is_empty() {
		return;
	}
	for id in 0..world.levels.len() {
		let Some(lv) = world.level(id) else { continue };
		if state.placed.contains(&id) {
			continue;
		}
		state.placed.push(id);
		let mut rng = Rng::new(lv.seed ^ 0xE5CA_9E00 ^ id as u64);
		let nodes = &lv.nav.graph.nodes;
		if nodes.is_empty() {
			continue;
		}
		let start = lv.arrival(0);
		let mut kinds = super::KINDS;
		for k in (1..kinds.len()).rev() {
			kinds.swap(k, rng.below(k + 1));
		}
		let mut picked: Vec<Vec3> = Vec::new();
		for kind in kinds.iter().take(3) {
			// A cell well away from the landing and from the other spots.
			let mut at = nodes[rng.below(nodes.len())];
			for _ in 0..60 {
				let c = nodes[rng.below(nodes.len())];
				if c.distance(start) > 14.0 && picked.iter().all(|p| p.distance(c) > 12.0) {
					at = c;
					break;
				}
			}
			picked.push(at);
			let facing = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z][rng.below(4)];
			let spot = Spot {
				kind: *kind,
				at: at + Vec3::Y * 1.0,
				facing,
				level: Some(id),
				note: (*kind == Kind::Lock).then(|| at + Vec3::Y * 1.3 + facing.cross(Vec3::Y) * 1.6)
			};
			let i = state.spots.len();
			let seed = super::systems::spot_seed(state.seed, i);
			build_prop(&mut commands, &mut meshes, &mut mats, i, &spot, seed);
			state.spots.push(spot);
			state.done.push(false);
			state.jammed.push(0.0);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_kind_has_a_spot_in_the_wing() {
		let s = main_spots();
		for k in super::super::KINDS {
			assert!(s.iter().any(|p| p.kind == k), "{k:?}");
		}
	}

	#[test]
	fn standing_places_face_the_prop_and_are_a_reach_away() {
		for s in main_spots() {
			let d = Vec2::new(s.at.x - s.stand().x, s.at.z - s.stand().z).length();
			assert!((1.0..2.0).contains(&d));
			assert!(s.bounds().min.y < s.at.y && s.bounds().max.y > s.at.y);
			// Yaw 0 looks toward -Z: the prop's facing is opposite to the look direction.
			let look = Vec3::new(-s.yaw().sin(), 0.0, -s.yaw().cos());
			assert!(look.dot(s.facing) < -0.99);
		}
	}

	#[test]
	fn the_lock_has_a_note_and_no_other_kind_does() {
		for s in main_spots() {
			assert_eq!(s.note.is_some(), s.kind == Kind::Lock);
		}
	}
}
