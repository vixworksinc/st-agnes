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

/// Something that brings the power back (now just the generator).
pub struct BoxSpec {
	/// What it's called on screen.
	pub name:   &'static str,
	/// The middle of the machine, half a metre off the floor (world metres).
	pub at:     Vec3,
	/// The side you work it from, horizontal.
	pub facing: Vec3,
	pub kind:   Kind,
	/// Difficulty tier 0..=3 (see the arrays in logic.rs).
	pub tier:   usize,
	/// Ceiling fittings that come on with it.
	pub lights: &'static [Vec3]
}

// Wing corridor: runs x -52..-12 at z = 0; strip lights 4.2 m above each floor.
// LEVEL is the floor-to-floor height (4.95).
const L: f32 = LEVEL;

/// The one generator: in the basement's boiler room, down the stairs from the ground
/// corridor's west end. Starting it brings the whole building back (lights, the lift,
/// the security panel).
pub const BOXES: [BoxSpec; 1] = [BoxSpec {
	name:   "GENERATOR",
	at:     Vec3::new(-33.0, -4.2 + 0.5, 5.0),
	facing: Vec3::NEG_X,
	kind:   Kind::Crank,
	tier:   1,
	lights: &[
		// the basement
		Vec3::new(-37.0, -1.35, 4.5),
		Vec3::new(-42.0, -1.35, 4.5),
		Vec3::new(-47.0, -1.35, 4.5),
		// the ground floor and floors 1-3 of the wing corridor
		Vec3::new(-41.0, 4.2, 0.0),
		Vec3::new(-34.5, 4.2, 0.0),
		Vec3::new(-28.0, 4.2, 0.0),
		Vec3::new(-37.0, L + 4.2, 0.0),
		Vec3::new(-30.0, L + 4.2, 0.0),
		Vec3::new(-23.0, L + 4.2, 0.0),
		Vec3::new(-49.0, 2.0 * L + 4.2, 0.0),
		Vec3::new(-43.0, 2.0 * L + 4.2, 0.0),
		Vec3::new(-37.0, 2.0 * L + 4.2, 0.0),
		Vec3::new(-37.0, 3.0 * L + 4.2, 0.0),
		Vec3::new(-30.5, 3.0 * L + 4.2, 0.0),
		Vec3::new(-23.0, 3.0 * L + 4.2, 0.0)
	]
}];

impl BoxSpec {
	/// Feet of the player standing in front of it, about a metre and a half off.
	pub fn stand(&self) -> Vec3 {
		// A hair above the slab: float error must never leave the feet inside it.
		let y = self.at.y - 0.5 + 0.02;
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

/// Builds the generator once the map is up (and again after a restart wipes it).
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	assets: Res<AssetServer>,
	rooms: Res<RoomList>,
	title: Res<crate::title::Title>,
	existing: Query<(), With<PowerBox>>,
	mut power: ResMut<PowerState>
) {
	if rooms.0.is_empty() || title.on || !existing.is_empty() {
		return;
	}
	power.reset(BOXES.len());
	let bulb = meshes.add(Sphere::new(0.04));
	let model: Handle<WorldAsset> = assets.load(
		GltfAssetLabel::Scene(0).from_asset("models/portable_generator/portable_generator.gltf")
	);
	for (i, spec) in BOXES.iter().enumerate() {
		// The model's front faces +Z; turn it to face where you stand.
		let rot = Quat::from_rotation_arc(Vec3::Z, spec.facing);
		let floor = spec.at - Vec3::Y * 0.5;
		// Dull red until it runs: the lamp is the generator's own material.
		let lamp = mats.add(StandardMaterial {
			base_color: Color::srgb(0.5, 0.05, 0.04),
			emissive: LinearRgba::rgb(4.0, 0.1, 0.05),
			..default()
		});
		power.lamps.push(lamp.clone());
		let half = Vec3::new(0.6, 0.5, 0.6);
		let reach = spec.facing * 0.3;
		let bounds = Aabb::new(spec.at + reach - half, spec.at + reach + half);
		let root = commands
			.spawn((
				PowerBox(i),
				Transform::from_translation(floor).with_rotation(rot),
				Visibility::default(),
				Interactable {
					prompt: "Generator: start it".into(),
					bounds,
					action: Action::Story(StoryAction::Power(i))
				}
			))
			.id();
		let body = commands.spawn((WorldAssetRoot(model.clone()), Transform::IDENTITY)).id();
		let light = commands
			.spawn((Mesh3d(bulb.clone()), MeshMaterial3d(lamp), Transform::from_xyz(0.0, 0.75, 0.2)))
			.id();
		// A weak red glow from the dead lamp, so it can be found in the dark.
		let glow = commands
			.spawn((
				RedGlow(i),
				PointLight {
					color: Color::srgb(1.0, 0.1, 0.05),
					intensity: 2_500.0,
					range: 3.0,
					shadow_maps_enabled: false,
					..default()
				},
				Transform::from_xyz(0.0, 0.85, 0.5)
			))
			.id();
		commands.entity(root).add_children(&[body, light, glow]);
	}
}
