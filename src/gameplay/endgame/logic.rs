//! The endgame as pure logic (no Bevy ECS): when the police come, what the objective says,
//! and what the edge of the woods does. Tested.

use bevy::math::Vec3;

/// How far through the endgame the run is. Only ever goes forward.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Phase {
	/// Before the last file: the building, the guard, and the easter-egg edge.
	#[default]
	Free,
	/// Every file photographed: the police are outside, and there's no way past them.
	Police
}

impl Phase {
	/// The part of this the whole team shares (`Shared::Endgame(n)`).
	pub fn shared_step(self) -> u8 {
		self as u8
	}

	/// The phase a teammate's shared step puts us in, never going backwards.
	pub fn with_shared(
		self,
		step: u8
	) -> Phase {
		self.max(if step == 0 { Phase::Free } else { Phase::Police })
	}
}

/// Seconds between the last file and the first siren, and the same at the school.
pub const ARRIVAL_DELAY: f32 = 7.0;
pub const SCHOOL_DELAY: f32 = 2.0;

/// The next phase: `since` is how long everything's been found (none: it hasn't).
pub fn advance(
	p: Phase,
	since: Option<f32>,
	school: bool
) -> Phase {
	let delay = if school { SCHOOL_DELAY } else { ARRIVAL_DELAY };
	p.max(if since.is_some_and(|s| s >= delay) { Phase::Police } else { Phase::Free })
}

/// Whether the ring at the edge of the woods may give way under you (the easter egg). Not
/// with the police here: it just holds you back.
pub fn edge_gives(p: Phase) -> bool {
	p == Phase::Free
}

/// What the HUD says: (goal, detail).
pub fn objective(
	p: Phase,
	school: bool
) -> Option<(String, String)> {
	let (a, b) = match (p, school) {
		(Phase::Free, _) => return None,
		(_, false) => (
			"The police are here.",
			"They're all round the building. Go out to them, round the front."
		),
		(_, true) => ("The police are here.", "It's over. Go out to them, through the front doors.")
	};
	Some((a.to_string(), b.to_string()))
}

/// The service door (chained): the inside face of the hall's east wall, z range of the opening.
pub const BACK_DOOR_X: f32 = 12.0;
pub const BACK_DOOR_Z: (f32, f32) = (6.8, 7.8);

/// The middle of the doorway, on the floor.
pub fn back_door() -> Vec3 {
	Vec3::new(BACK_DOOR_X + 0.15, 0.0, (BACK_DOOR_Z.0 + BACK_DOOR_Z.1) * 0.5)
}

/// The megaphone, one line at a time.
pub const MEGAPHONE: [&str; 4] = [
	"THIS IS THE POLICE. THE BUILDING IS SURROUNDED.",
	"COME OUT WITH YOUR HANDS WHERE WE CAN SEE THEM.",
	"WE KNOW YOU ARE IN THERE. THE GUARD CALLED IT IN.",
	"THIS IS YOUR LAST WARNING."
];

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_police_come_a_few_seconds_after_the_last_file_and_stay() {
		for (school, delay) in [(false, ARRIVAL_DELAY), (true, SCHOOL_DELAY)] {
			assert_eq!(advance(Phase::Free, None, school), Phase::Free);
			assert_eq!(advance(Phase::Free, Some(delay - 0.1), school), Phase::Free);
			assert_eq!(advance(Phase::Free, Some(delay), school), Phase::Police);
			assert_eq!(advance(Phase::Police, None, school), Phase::Police, "never back");
		}
	}

	#[test]
	fn teammates_share_the_police() {
		assert_eq!(Phase::Free.shared_step(), 0);
		assert_eq!(Phase::Police.shared_step(), 1);
		assert_eq!(Phase::Free.with_shared(1), Phase::Police);
		// (2 was the back door, in older versions.)
		assert_eq!(Phase::Free.with_shared(2), Phase::Police);
		assert_eq!(Phase::Police.with_shared(0), Phase::Police, "never back");
	}

	#[test]
	fn nobody_gets_away_into_the_woods_once_they_are_here() {
		assert!(edge_gives(Phase::Free) && !edge_gives(Phase::Police));
		for school in [false, true] {
			assert!(objective(Phase::Free, school).is_none());
			assert!(objective(Phase::Police, school).unwrap().1.contains("Go out to them"));
		}
	}

	#[test]
	fn the_back_door_is_in_the_hall_east_wall() {
		let d = back_door();
		assert!(d.x > 12.0 && d.x < 12.3 && d.z > 6.0 && d.z < 8.0);
	}
}
