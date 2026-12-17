//! `--endgame-test`: fast-forward the whole endgame, one screenshot per beat in
//! `shots/endgame/`: the police arrive, the car park, the back door shut and open, the run
//! to the trees, the long fall (lean, mid-fall, impact, eyes opening), the backrooms landing,
//! the climb out of the green exit, the dawn and the credits.

use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{logic::Phase, Endgame};
use crate::{
	backrooms::{
		self,
		spawn::{Fall, Presence},
		Backrooms
	},
	player::Player,
	story::{Outcome, Story, StoryAction}
};

#[derive(Default)]
pub(super) struct State {
	/// Which beat we are on.
	step:  usize,
	/// When (on the clock) the beat started.
	since: f32,
	/// Shots taken within a beat (bit mask).
	shots: u32,
	/// Frames the player has stood in the hall.
	seen:  u32
}

fn shot(
	commands: &mut Commands,
	name: &str
) {
	info!("endgame-test: shot {name}");
	commands
		.spawn(Screenshot::primary_window())
		.observe(save_to_disk(format!("shots/endgame/{name}.png")));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	mut eg: ResMut<Endgame>,
	pres: Res<Presence>,
	world: Res<Backrooms>,
	mut actions: EventWriter<StoryAction>,
	mut exit: EventWriter<AppExit>,
	mut st: Local<State>
) {
	let _ = std::fs::create_dir_all("shots/endgame");
	let t = time.elapsed_secs();
	let dt = time.delta_secs().min(0.05);
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	story.been_inside = true;
	eg.testing = true;
	if t > 170.0 {
		error!("endgame-test: timed out in step {} (phase {:?})", st.step, eg.phase);
		exit.write(AppExit::Success);
		return;
	}
	let since = t - st.since;
	let mut next = false;
	let mut at = |mask: u32, when: f32, name: &str, commands: &mut Commands, st: &mut State| {
		if since >= when && st.shots & mask == 0 {
			st.shots |= mask;
			shot(commands, name);
		}
	};
	match st.step {
		// The building settles; the files are "done" and the police arrive.
		0 => {
			player.pos = Vec3::new(2.0, 0.0, 2.0);
			player.yaw = std::f32::consts::PI;
			player.pitch = 0.05;
			if t > 5.0 && eg.phase == Phase::Police {
				st.seen += 1;
				at(1, 2.6, "01_police_lights_in_hall", &mut commands, &mut st);
				next = since > 3.2 && st.seen > 60;
			} else {
				st.since = t;
			}
		}
		1 => {
			player.pos = Vec3::new(-1.0, 0.0, -17.0);
			player.yaw = 0.0;
			player.pitch = 0.02;
			at(1, 1.5, "02_car_park_officers", &mut commands, &mut st);
			next = since > 2.2;
		}
		2 => {
			// Behind the barrels: the sign and the door, shut.
			player.pos = Vec3::new(9.4, 0.0, 6.2);
			player.yaw = -std::f32::consts::FRAC_PI_2 + 0.12;
			player.pitch = 0.08;
			at(1, 1.2, "03_back_door_marker", &mut commands, &mut st);
			next = since > 1.8;
		}
		3 => {
			player.pos = Vec3::new(10.6, 0.0, 7.3);
			player.yaw = -std::f32::consts::FRAC_PI_2;
			player.pitch = 0.0;
			if since > 0.8 && st.shots & 1 == 0 {
				actions.write(StoryAction::BackDoor);
			}
			at(1, 0.9, "04_back_door_opened", &mut commands, &mut st);
			next = since > 1.6 && eg.phase == Phase::Escape;
		}
		4 => {
			// Out through the door and east, as fast as a sprint, officers after you.
			let x = (12.0 + since * 8.0).min(52.0);
			player.pos = Vec3::new(x, 0.0, 7.3);
			player.yaw = -std::f32::consts::FRAC_PI_2;
			player.pitch = 0.0;
			if since > 0.5 {
				at(1, 0.6, "05_out_the_back", &mut commands, &mut st);
			}
			if let Some(Fall::Down(f)) = pres.fall {
				at(2, 0.0, "06_fall_start", &mut commands, &mut st);
				if f > 0.7 {
					at(4, 0.0, "07_fall_lean", &mut commands, &mut st);
				}
				if f > 2.2 {
					at(8, 0.0, "08_fall_deep", &mut commands, &mut st);
				}
				if f > 3.6 && pres.swap_at.is_none() {
					at(16, 0.0, "09_fall_black", &mut commands, &mut st);
				}
				if let Some(s) = pres.swap_at {
					if f > s + 0.25 {
						at(32, 0.0, "10_impact", &mut commands, &mut st);
					}
					if f > s + 1.7 {
						at(64, 0.0, "11_eyes_opening", &mut commands, &mut st);
					}
				}
			} else if st.shots & 2 != 0 && backrooms::inside(player.pos) {
				// The fall is over: we are in level 0.
				next = true;
			}
		}
		5 => {
			// The last act: settle, then walk into the green exit.
			if since > 2.5 && st.shots & 1 == 0 {
				st.shots |= 1;
				shot(&mut commands, "12_backrooms_landing");
			}
			if since > 4.0 {
				if let Some(lv) = world.level(0) {
					let p = lv.point_pos(1);
					player.pos = p + Vec3::new(0.5, 0.05, 0.0);
					player.vel = Vec3::ZERO;
					if st.shots & 2 == 0 && player.pos.distance(p) < 2.0 {
						st.shots |= 2;
						shot(&mut commands, "13_green_exit");
					}
				}
			}
			if let Some(Fall::Up(f)) = pres.fall {
				if f > 1.4 {
					at(4, 0.0, "14_climbing_out", &mut commands, &mut st);
				}
				next = eg.phase == Phase::Dawn || pres.swap_at.is_some() && f > 4.0;
			}
		}
		6 => {
			if eg.phase == Phase::Dawn {
				if eg.dawn_t > 1.0 {
					at(1, 0.0, "15_dawn_rising", &mut commands, &mut st);
				}
				if eg.dawn_t > 6.0 {
					at(2, 0.0, "16_dawn", &mut commands, &mut st);
				}
			}
			if story.outcome == Outcome::Escaped && story.ended > 5.0 {
				at(4, 0.0, "17_credits", &mut commands, &mut st);
				next = story.ended > 6.0;
			}
		}
		_ => {
			info!("endgame-test: done (phase {:?}, outcome {:?})", eg.phase, story.outcome);
			exit.write(AppExit::Success);
		}
	}
	let _ = dt;
	if next {
		st.step += 1;
		st.since = t;
		st.shots = 0;
		info!("endgame-test: step {} at {:.1}s, phase {:?}", st.step, t, eg.phase);
	}
}
