//! The back door (the way out of the endgame): hooking it to the story and marking it.
//!
//! The door itself is data: `assets/maps/abandoned/east_wall.ron` cuts a doorway into the hall's
//! east wall at z 6.8 to 7.8 (2.2 m high) and hangs a steel leaf off its north hinge
//! (`Node(name: "back_door")`, with `Invisible(name: "back_door")` as the collider). It is in the
//! south-east corner of the hall, past the barrels, 25 m from the front where the police stand
//! (`endgame::logic::POSTS`). Coordinates: the doorway's middle is (12.15, 0, 7.3), it opens onto
//! the rear yard and the trees to the east; the edge of the woods is 40 m from there, due east.
//!
//! Rust adds what data cannot: the `BackDoor` resource (hinge entity and collider index) and the
//! signs that make it findable.

use bevy::prelude::*;

use crate::{
	endgame::{logic, BackDoor},
	maps::{
		data::Built,
		signs::{self, Sign, Style}
	},
	world::Builder
};

/// The signs: one on the door's inner face, one further up the hall pointing the way (an arrow
/// painted on a plank). Returned so the caller can see where they are.
pub fn markers() -> Vec<Sign> {
	let d = logic::back_door();
	vec![
		Sign::new(
			&["SERVICE", "DELIVERIES"],
			Vec3::new(logic::BACK_DOOR_X - 0.04, 2.55, d.z),
			Vec3::NEG_X,
			0.075,
			Style::Red
		),
		// Pointing along the wall, toward the door (south, seen facing east: right).
		Sign::new(
			&["SERVICE >"],
			Vec3::new(logic::BACK_DOOR_X - 0.04, 1.7, d.z - 2.8),
			Vec3::NEG_X,
			0.07,
			Style::White
		),
	]
}

/// Register the door's hooks and put the signs up.
pub(super) fn hook(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	built: &Built
) {
	if let Some((hinge, col)) = built
		.entities
		.get("back_door")
		.copied()
		.zip(built.colliders.get("back_door").copied())
	{
		b.commands.insert_resource(BackDoor { hinge, col });
	} else {
		warn!("back door: east_wall.ron has no `back_door` hinge and collider");
	}
	signs::spawn(b.commands, b.meshes, mats, images, &markers());
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_signs_are_on_the_inner_face_of_the_east_wall_by_the_door() {
		let door = logic::back_door();
		for s in markers() {
			assert!(s.at.x < logic::BACK_DOOR_X && s.at.x > logic::BACK_DOOR_X - 0.1);
			assert!(s.at.y > 1.0 && s.at.y < 3.2);
			assert!((s.at.z - door.z).abs() < 4.0);
			assert_eq!(s.facing, Vec3::NEG_X);
		}
	}
}
