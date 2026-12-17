//! Where the power boxes are, and building them.
//!
//! The placements are plain constants in `BOXES` (world coordinates, metres) so
//! they can move into the map's data files later. Each is the point on the wall
//! surface where the middle of the box sits, and the way the wall faces.

use bevy::prelude::*;

use super::{
	logic::{Kind, TIERS},
	PowerBox, PowerState, RedGlow
};
use crate::{
	interact::{Action, Interactable},
	maps::extension::LEVEL,
	story::{RoomList, StoryAction},
	world::Aabb
};

/// One power box.
pub struct BoxSpec {
	/// What the panel's plate says.
	pub name:   &'static str,
	/// Where on the wall the middle of the box is (world metres).
	pub at:     Vec3,
	/// Which way the wall faces (into the room or corridor), horizontal.
	pub facing: Vec3,
	pub kind:   Kind,
	/// Difficulty tier 0..=3 (see the arrays in logic.rs).
	pub tier:   usize,
	/// Ceiling fittings that come on with this box: the strip lights of its stretch.
	pub lights: [Vec3; 3]
}

// Wing corridor: runs x -52..-12, its walls at z = -1.1 (north) and +1.1 (south).
// Box height 1.5 m above each floor. LEVEL is the floor-to-floor height (4.95).
pub const BOXES: [BoxSpec; 5] = [
	// Floor 1, the first one you'll reach: the corridor's north wall, past the
	// stairwell and clear of the west-end camera's view (it ends at x = -34.7).
	BoxSpec {
		name:   "F1-A",
		at:     Vec3::new(-30.0, LEVEL + 1.5, -1.1),
		facing: Vec3::Z,
		kind:   Kind::Sequence,
		tier:   0,
		lights: [
			Vec3::new(-37.0, LEVEL + 4.2, 0.0),
			Vec3::new(-30.0, LEVEL + 4.2, 0.0),
			Vec3::new(-23.0, LEVEL + 4.2, 0.0)
		]
	},
	// Basement: the boiler room's east wall. Down the stairs from the ground
	// corridor's west end, a dead end under the whole wing.
	BoxSpec {
		name:   "B-1",
		at:     Vec3::new(-32.0, -4.2 + 1.5, 5.0),
		facing: Vec3::NEG_X,
		kind:   Kind::Wires,
		tier:   1,
		lights: [
			Vec3::new(-37.0, -1.35, 4.5),
			Vec3::new(-42.0, -1.35, 4.5),
			Vec3::new(-47.0, -1.35, 4.5)
		]
	},
	// Ground floor: the wing corridor's south wall, midway. The guard never comes
	// down here, so it's the longest puzzle (the crank), and you're a long way
	// from the lift and the window with the minutes ticking.
	BoxSpec {
		name:   "G-1",
		at:     Vec3::new(-34.5, 1.5, 1.1),
		facing: Vec3::NEG_Z,
		kind:   Kind::Crank,
		tier:   2,
		lights: [
			Vec3::new(-41.0, 4.2, 0.0),
			Vec3::new(-34.5, 4.2, 0.0),
			Vec3::new(-28.0, 4.2, 0.0)
		]
	},
	// Floor 2: the far west dead end of the corridor, thirty-seven metres from
	// the stairs, with only the way back for an exit. Out of the east-end
	// camera's view (it reaches x = -29.6).
	BoxSpec {
		name:   "F2-C",
		at:     Vec3::new(-49.5, 2.0 * LEVEL + 1.5, 1.1),
		facing: Vec3::NEG_Z,
		kind:   Kind::Tuning,
		tier:   2,
		lights: [
			Vec3::new(-49.0, 2.0 * LEVEL + 4.2, 0.0),
			Vec3::new(-43.0, 2.0 * LEVEL + 4.2, 0.0),
			Vec3::new(-37.0, 2.0 * LEVEL + 4.2, 0.0)
		]
	},
	// Floor 3: the corridor's south wall by the stairwell end, where he walks
	// the loop that links the stairs and the hall. Hardest sequence.
	BoxSpec {
		name:   "F3-D",
		at:     Vec3::new(-30.5, 3.0 * LEVEL + 1.5, 1.1),
		facing: Vec3::NEG_Z,
		kind:   Kind::Sequence,
		tier:   3,
		lights: [
			Vec3::new(-37.0, 3.0 * LEVEL + 4.2, 0.0),
			Vec3::new(-30.5, 3.0 * LEVEL + 4.2, 0.0),
			Vec3::new(-23.0, 3.0 * LEVEL + 4.2, 0.0)
		]
	}
];

impl BoxSpec {
	/// Feet of the player standing in front of it, about a metre and a half off.
	pub fn stand(&self) -> Vec3 {
		// A hair above the slab: float error must never leave the feet inside it.
		let y = self.at.y - 1.5 + 0.02;
		let p = self.at + self.facing * 1.5;
		Vec3::new(p.x, y, p.z)
	}

	/// The camera yaw that faces the box from `stand()`.
	pub fn yaw(&self) -> f32 {
		self.facing.x.atan2(self.facing.z)
	}
}

pub fn tier_of(i: usize) -> usize {
	BOXES[i].tier.min(TIERS - 1)
}

/// Builds the boxes once the map is up (and again after a restart wipes them).
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	rooms: Res<RoomList>,
	title: Res<crate::title::Title>,
	existing: Query<(), With<PowerBox>>,
	mut power: ResMut<PowerState>
) {
	if rooms.0.is_empty() || title.on || !existing.is_empty() {
		return;
	}
	power.reset(BOXES.len());
	let body = mats.add(StandardMaterial {
		base_color: Color::srgb(0.30, 0.34, 0.31),
		metallic: 0.5,
		perceptual_roughness: 0.55,
		..default()
	});
	let door = mats.add(StandardMaterial {
		base_color: Color::srgb(0.40, 0.43, 0.38),
		metallic: 0.4,
		perceptual_roughness: 0.6,
		..default()
	});
	let toggle = mats.add(StandardMaterial {
		base_color: Color::srgb(0.08, 0.08, 0.09),
		perceptual_roughness: 0.4,
		..default()
	});
	let plate = mats.add(StandardMaterial {
		base_color: Color::srgb(0.75, 0.70, 0.45),
		perceptual_roughness: 0.7,
		..default()
	});
	let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
	let bulb = meshes.add(Sphere::new(0.045));
	for (i, spec) in BOXES.iter().enumerate() {
		let rot = Quat::from_rotation_arc(Vec3::Z, spec.facing);
		let centre = spec.at + spec.facing * 0.09;
		// Dull red until it's on: the lamp is the box's own material.
		let lamp = mats.add(StandardMaterial {
			base_color: Color::srgb(0.5, 0.05, 0.04),
			emissive: LinearRgba::rgb(4.0, 0.1, 0.05),
			..default()
		});
		power.lamps.push(lamp.clone());
		// The prompt's box: the cabinet plus a hand's reach in front of it.
		let side = if spec.facing.x.abs() > 0.5 { Vec3::Z } else { Vec3::X };
		let half = side * 0.34 + Vec3::Y * 0.44 + spec.facing.abs() * 0.1;
		let reach = spec.facing * 0.2;
		let bounds = Aabb::new(centre + reach - half, centre + reach + half);
		let root = commands
			.spawn((
				PowerBox(i),
				Transform::from_translation(centre).with_rotation(rot),
				Visibility::default(),
				Interactable {
					prompt: format!("Power box {}: restore power", spec.name),
					bounds,
					action: Action::Story(StoryAction::Power(i))
				}
			))
			.id();
		let part = |commands: &mut Commands, mesh: Handle<Mesh>, mat: Handle<StandardMaterial>, t: Transform| {
			let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), t)).id();
			commands.entity(root).add_child(e);
		};
		part(
			&mut commands,
			cube.clone(),
			body.clone(),
			Transform::from_scale(Vec3::new(0.66, 0.86, 0.18))
		);
		part(
			&mut commands,
			cube.clone(),
			door.clone(),
			Transform::from_xyz(0.0, 0.0, 0.095).with_scale(Vec3::new(0.58, 0.78, 0.03))
		);
		// Two rows of breaker toggles.
		for row in 0..2 {
			for col in 0..4 {
				part(
					&mut commands,
					cube.clone(),
					toggle.clone(),
					Transform::from_xyz(-0.195 + col as f32 * 0.13, -0.05 - row as f32 * 0.16, 0.12)
						.with_scale(Vec3::new(0.06, 0.1, 0.04))
				);
			}
		}
		part(
			&mut commands,
			cube.clone(),
			plate.clone(),
			Transform::from_xyz(0.0, 0.27, 0.115).with_scale(Vec3::new(0.34, 0.07, 0.01))
		);
		part(&mut commands, bulb.clone(), lamp, Transform::from_xyz(0.22, 0.31, 0.12));
		// A weak red glow from the dead lamp, so the box can be found in the dark.
		let glow = commands
			.spawn((
				RedGlow(i),
				PointLight {
					color: Color::srgb(1.0, 0.1, 0.05),
					intensity: 2_500.0,
					range: 3.0,
					shadows_enabled: false,
					..default()
				},
				Transform::from_xyz(0.2, 0.3, 0.4)
			))
			.id();
		commands.entity(root).add_child(glow);
	}
}
