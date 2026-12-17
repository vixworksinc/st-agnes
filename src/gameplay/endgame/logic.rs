//! The endgame as pure logic (no Bevy ECS): the phases, what the objective says in each,
//! when the ground may give way, and what an officer does. Tested.

use bevy::math::{Vec2, Vec3};

/// How far through the endgame the run is. Only ever goes forward.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Phase {
	/// Before the last file: the building, the guard, and the easter-egg edge.
	#[default]
	Free,
	/// Every file photographed: the police are outside and the front is blocked.
	Police,
	/// The back door is open: run for the trees behind the building.
	Escape,
	/// The ground gave way: the backrooms are the last act.
	Backrooms,
	/// The green exit lifted you out: dawn, then the credits.
	Dawn
}

impl Phase {
	/// The part of this the whole team shares (`Shared::Endgame(n)`): 1 police, 2 back door.
	/// Falling and surfacing are each player's own.
	pub fn shared_step(self) -> u8 {
		match self {
			Phase::Free => 0,
			Phase::Police => 1,
			_ => 2
		}
	}

	/// The phase a teammate's shared step puts us in, never going backwards.
	pub fn with_shared(
		self,
		step: u8
	) -> Phase {
		let to = match step {
			0 => Phase::Free,
			1 => Phase::Police,
			_ => Phase::Escape
		};
		self.max(to)
	}
}

/// What the world says is true right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Inputs {
	/// Every file is on the phone.
	pub all_files:    bool,
	/// Seconds since the last file.
	pub since_files:  f32,
	pub door_open:    bool,
	/// The player is in the backrooms.
	pub in_backrooms: bool,
	/// The player came up out of the backrooms through the green exit.
	pub surfaced:     bool
}

/// Seconds between the last file and the first siren.
pub const ARRIVAL_DELAY: f32 = 7.0;

/// The next phase (several may pass in one step; it never goes back).
pub fn advance(
	p: Phase,
	i: &Inputs
) -> Phase {
	let mut p = p;
	if p == Phase::Free && i.all_files && i.since_files >= ARRIVAL_DELAY {
		p = Phase::Police;
	}
	if p == Phase::Police && i.door_open {
		p = Phase::Escape;
	}
	// Falling takes you to the backrooms from the escape (or, if it was the easter egg after
	// the police came, from the police phase too: the door is not required then).
	if p >= Phase::Police && p < Phase::Backrooms && i.in_backrooms {
		p = Phase::Backrooms;
	}
	if p == Phase::Backrooms && i.surfaced {
		p = Phase::Dawn;
	}
	p
}

/// What the ring at the edge of the woods does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
	/// Stand against it for a moment and the ground goes (the easter egg).
	Egg,
	/// It just holds you back (the police are on the way: the door comes first).
	Wall,
	/// The ground goes the moment you reach it.
	Now
}

pub fn edge_rule(p: Phase) -> Edge {
	match p {
		Phase::Police => Edge::Wall,
		Phase::Escape => Edge::Now,
		_ => Edge::Egg
	}
}

/// What the HUD says: (goal, detail). `secs` is how long the phase has run.
pub fn objective(
	p: Phase,
	secs: f32
) -> Option<(String, String)> {
	let s = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
	match p {
		Phase::Free | Phase::Dawn => None,
		Phase::Police => {
			if secs < 25.0 {
				s(
					"Escape the police.",
					"They're outside. The front is blocked. Keep out of sight."
				)
			} else {
				s(
					"Find the back door.",
					"A service door, somewhere on the east side. Look past the barrels in the south-east corner of the hall."
				)
			}
		}
		Phase::Escape => s(
			"RUN. Into the trees behind the building.",
			"Straight east. Don't stop. Don't look back."
		),
		Phase::Backrooms => {
			if secs < 40.0 {
				s("Find the way out.", "You fell. Follow the hum, find the green light.")
			} else {
				s(
					"Find the green exit.",
					"Level 0's exit leads up. Stairs, ladders and doors lead down: every way down has a way back."
				)
			}
		}
	}
}

/// The back door: the inside face of the hall's east wall, z range of the opening.
pub const BACK_DOOR_X: f32 = 12.0;
pub const BACK_DOOR_Z: (f32, f32) = (6.8, 7.8);

/// The middle of the doorway, on the floor.
pub fn back_door() -> Vec3 {
	Vec3::new(BACK_DOOR_X + 0.15, 0.0, (BACK_DOOR_Z.0 + BACK_DOOR_Z.1) * 0.5)
}

/// Where the officers stand before the chase, and how many (at most `OFFICERS`).
pub const OFFICERS: usize = 4;

/// Officers' posts: two by the cars in the car park (the spur's end, north), two pacing
/// the front of the building.
pub const POSTS: [Vec2; OFFICERS] = [
	Vec2::new(-4.5, -30.0),
	Vec2::new(3.0, -31.5),
	Vec2::new(-9.0, -14.0),
	Vec2::new(9.0, -14.0)
];

/// Where the two police cars sit and which way they face (yaw).
pub const CARS: [(Vec2, f32); 2] = [(Vec2::new(-7.5, -33.0), 0.15), (Vec2::new(1.5, -34.0), -0.1)];

/// What an officer does, from what he knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
	/// Stand or pace at his post, torch sweeping.
	Hold,
	/// Go after the player.
	Hunt,
	/// Close enough: arrest.
	Arrest
}

pub const ARREST_RADIUS: f32 = 1.15;
/// How far an officer notices a player in the open.
pub const SIGHT: f32 = 34.0;
/// A torch-lit player is seen from further off, in the light cone.
pub const TORCH_SIGHT: f32 = 46.0;
/// Officer speed (m/s): a little slower than the player's sprint (7.8), faster than walking (5.4).
pub const OFFICER_SPEED: f32 = 6.0;

/// `dist` to the player (m), whether he is in the open (outside the building), the phase.
pub fn decide(
	phase: Phase,
	dist: f32,
	outside: bool,
	hunting_already: bool
) -> Act {
	if phase < Phase::Police || phase >= Phase::Backrooms {
		return Act::Hold;
	}
	if dist < ARREST_RADIUS && outside {
		return Act::Arrest;
	}
	let range = if hunting_already { TORCH_SIGHT } else { SIGHT };
	if outside && dist < range {
		Act::Hunt
	} else {
		Act::Hold
	}
}

/// The megaphone, one line at a time.
pub const MEGAPHONE: [&str; 5] = [
	"THIS IS THE POLICE. THE BUILDING IS SURROUNDED.",
	"COME OUT WITH YOUR HANDS WHERE WE CAN SEE THEM.",
	"WE KNOW YOU ARE IN THERE. THE GUARD CALLED IT IN.",
	"THIS IS YOUR LAST WARNING.",
	"WE ARE COMING IN."
];

#[cfg(test)]
mod tests {
	use super::*;

	fn files(since: f32) -> Inputs {
		Inputs {
			all_files: true,
			since_files: since,
			..default()
		}
	}
	fn default() -> Inputs {
		Inputs::default()
	}

	#[test]
	fn nothing_happens_before_the_last_file() {
		assert_eq!(advance(Phase::Free, &default()), Phase::Free);
		assert_eq!(advance(Phase::Free, &files(0.0)), Phase::Free);
	}

	#[test]
	fn the_police_come_a_few_seconds_after_the_last_file() {
		assert_eq!(advance(Phase::Free, &files(ARRIVAL_DELAY - 0.1)), Phase::Free);
		assert_eq!(advance(Phase::Free, &files(ARRIVAL_DELAY)), Phase::Police);
	}

	#[test]
	fn the_story_runs_police_door_fall_dawn_in_order() {
		let mut p = Phase::Free;
		p = advance(p, &files(10.0));
		assert_eq!(p, Phase::Police);
		p = advance(
			p,
			&Inputs {
				door_open: true,
				..files(20.0)
			}
		);
		assert_eq!(p, Phase::Escape);
		p = advance(
			p,
			&Inputs {
				door_open: true,
				in_backrooms: true,
				..files(30.0)
			}
		);
		assert_eq!(p, Phase::Backrooms);
		p = advance(
			p,
			&Inputs {
				surfaced: true,
				in_backrooms: true,
				door_open: true,
				..files(99.0)
			}
		);
		assert_eq!(p, Phase::Dawn);
	}

	#[test]
	fn it_never_goes_backwards() {
		for p in [Phase::Police, Phase::Escape, Phase::Backrooms, Phase::Dawn] {
			assert!(advance(p, &default()) >= p);
		}
		// Surfacing only counts from the backrooms; the easter egg's exit does not end the game.
		assert_eq!(
			advance(
				Phase::Escape,
				&Inputs {
					surfaced: true,
					..default()
				}
			),
			Phase::Escape
		);
		assert_eq!(
			advance(
				Phase::Free,
				&Inputs {
					in_backrooms: true,
					surfaced: true,
					..default()
				}
			),
			Phase::Free,
			"the easter egg before the files stays an easter egg"
		);
	}

	#[test]
	fn the_story_path_does_not_need_the_edge_walk_but_the_edge_still_works() {
		assert_eq!(edge_rule(Phase::Free), Edge::Egg);
		assert_eq!(edge_rule(Phase::Police), Edge::Wall);
		assert_eq!(edge_rule(Phase::Escape), Edge::Now);
		// You can fall straight after the police came without opening the door only through
		// the (blocked) edge, so the door is the only way: the phase moves on by the door.
		assert_eq!(
			advance(
				Phase::Police,
				&Inputs {
					door_open: true,
					..default()
				}
			),
			Phase::Escape
		);
	}

	#[test]
	fn teammates_share_police_and_door_but_not_falling() {
		assert_eq!(Phase::Free.shared_step(), 0);
		assert_eq!(Phase::Police.shared_step(), 1);
		assert_eq!(Phase::Escape.shared_step(), 2);
		assert_eq!(Phase::Backrooms.shared_step(), 2);
		assert_eq!(Phase::Dawn.shared_step(), 2);
		assert_eq!(Phase::Free.with_shared(1), Phase::Police);
		assert_eq!(Phase::Free.with_shared(2), Phase::Escape);
		assert_eq!(Phase::Backrooms.with_shared(1), Phase::Backrooms, "never back");
	}

	#[test]
	fn every_phase_with_a_goal_has_text() {
		assert!(objective(Phase::Free, 0.0).is_none());
		assert!(objective(Phase::Dawn, 0.0).is_none());
		for p in [Phase::Police, Phase::Escape, Phase::Backrooms] {
			for t in [0.0, 100.0] {
				let (a, b) = objective(p, t).unwrap();
				assert!(!a.is_empty() && !b.is_empty());
			}
		}
		assert!(objective(Phase::Police, 0.0).unwrap().0.contains("Escape the police"));
		assert!(objective(Phase::Police, 100.0).unwrap().0.contains("back door"));
	}

	#[test]
	fn the_back_door_is_in_the_hall_east_wall_clear_of_the_front() {
		let d = back_door();
		assert!(d.x > 12.0 && d.x < 12.3 && d.z > 6.0 && d.z < 8.0);
		for p in POSTS {
			assert!(
				p.distance(Vec2::new(d.x, d.z)) > 20.0,
				"an officer stands by the back door"
			);
		}
		// The ring is 40 m from the building: straight east from the door.
		assert!((crate::outside::from_building(52.4, d.z) - 40.1).abs() < 0.5);
	}

	#[test]
	fn officers_hunt_in_the_open_only_and_arrest_on_contact() {
		use Act::*;
		assert_eq!(decide(Phase::Free, 3.0, true, false), Hold);
		assert_eq!(decide(Phase::Police, 20.0, true, false), Hunt);
		assert_eq!(
			decide(Phase::Police, 20.0, false, false),
			Hold,
			"they do not follow inside"
		);
		assert_eq!(decide(Phase::Police, 40.0, true, false), Hold);
		assert_eq!(
			decide(Phase::Police, 40.0, true, true),
			Hunt,
			"once on you they keep after you"
		);
		assert_eq!(decide(Phase::Escape, 0.8, true, true), Arrest);
		assert_eq!(decide(Phase::Escape, 0.8, false, true), Hold);
		assert_eq!(decide(Phase::Backrooms, 0.5, true, true), Hold);
	}

	#[test]
	fn the_player_can_outrun_them() {
		// Sprint beats officers; walking does not.
		assert!(OFFICER_SPEED < 5.4187 * 1.4335);
		assert!(OFFICER_SPEED > 5.4187);
	}

	#[test]
	fn the_scene_is_set_up_for_four_officers_and_two_cars() {
		assert_eq!(POSTS.len(), OFFICERS);
		assert!(OFFICERS <= 4);
		assert_eq!(CARS.len(), 2);
		assert!(!MEGAPHONE.is_empty());
	}
}
