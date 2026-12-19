//! `--endgame-test`: the hospital's ending, one screenshot per beat in `shots/endgame/`: the
//! police lights in the hall, the officers out the front, the stand-off to its end (shoving at
//! it all the while), and the credits.

use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{logic::Phase, standoff, Endgame};
use crate::{
	player::Player,
	story::{Outcome, Story}
};

/// When each picture's taken: in the hall, out the front, and into the stand-off.
const PICTURES: [(usize, f32, &str); 13] = [
	(0, 3.5, "1_lights_in_hall"),
	(1, 2.5, "2_officers"),
	(2, 3.0, "3_stopped"),
	(2, 9.5, "4_orders"),
	(2, 20.6, "5_hands_going_up"),
	(2, 22.4, "6_hands_up"),
	(2, 25.6, "7_from_behind"),
	(2, standoff::SHOT + 0.03, "7a_shot"),
	(2, standoff::SHOT + 0.13, "7b_shot"),
	(2, standoff::SHOT + 0.45, "7c_knees"),
	(2, standoff::SHOT + 0.9, "7d_last"),
	(3, 5.0, "8_credits"),
	(3, 9.0, "9_credits")
];

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	mut eg: ResMut<Endgame>,
	mut exit: MessageWriter<AppExit>,
	mut st: Local<(usize, f32)>
) {
	let (step, was) = *st;
	let now = was + time.delta_secs();
	st.1 = now;
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	story.been_inside = true;
	eg.testing = true;
	let _ = std::fs::create_dir_all("shots/endgame");
	for (_, _, name) in PICTURES.iter().filter(|(s, t, _)| *s == step && was < *t && now >= *t) {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(format!("shots/endgame/{name}.png")));
	}
	let next = match step {
		0 => {
			player.pos = Vec3::new(2.0, 0.0, 2.0);
			player.yaw = std::f32::consts::PI;
			if eg.phase == Phase::Free {
				st.1 = 0.0;
			}
			now > 4.0 && eg.phase == Phase::Police
		}
		1 => {
			// (Not so near that they stop you.)
			player.pos = Vec3::new(-6.5, 0.0, -10.0);
			let d = standoff::CENTRE - Vec2::new(-6.5, -10.0);
			player.yaw = (-d.x).atan2(-d.y);
			player.pitch = 0.0;
			now > 3.0
		}
		2 => {
			if eg.held.is_none() {
				player.pos = Vec3::new(2.5, 0.03, -12.6);
				st.1 = 0.0;
			} else if now > 3.0 {
				player.vel = Vec3::new(6.0, 0.0, 6.0);
			}
			story.outcome != Outcome::Playing
		}
		_ => {
			player.vel = Vec3::new(6.0, 0.0, 6.0);
			if now > 10.0 {
				exit.write(AppExit::Success);
			}
			false
		}
	};
	if next {
		let off = Vec2::new(player.pos.x, player.pos.z).distance(standoff::SPOT);
		info!("endgame-test: step {step} done in {now:.1} s, {:?}, {off:.2} m from the spot", story.outcome);
		*st = (step + 1, 0.0);
	}
}
