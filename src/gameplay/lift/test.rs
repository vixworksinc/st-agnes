//! `--lift-test`: stand in the first floor lobby (the lowest the working car serves), call the lift, step in, ride to the top
//! floor and back, and save a screenshot at each stop to `shots/lift/*.png`. Then shut
//! yourself in and check the doors open again by themselves. Quits when done.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{geom::*, logic::Phase, LiftState};
use crate::{
	guard::Guard,
	maps::extension::LEVEL,
	player::Player,
	story::{Story, StoryAction},
	Controls
};

#[derive(Default)]
pub(super) struct Bot {
	step: usize,
	t:    f32,
	shot: bool
}

fn shoot(
	commands: &mut Commands,
	name: &str
) {
	commands
		.spawn(Screenshot::primary_window())
		.observe(save_to_disk(format!("shots/lift/{name}.png")));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut state: ResMut<LiftState>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut guards: Query<&mut Guard>,
	mut events: MessageWriter<StoryAction>,
	mut bot: Local<Bot>,
	mut exit: MessageWriter<AppExit>
) {
	let _ = std::fs::create_dir_all("shots/lift");
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	for mut g in &mut guards {
		g.stun = 5.0;
		g.pos = Vec3::new(5.0, 0.0, -4.0);
	}
	if state.built.is_none() || time.elapsed_secs() < 6.0 {
		return;
	}
	bot.t += time.delta_secs();
	let t = bot.t;
	let face = |p: &mut Player, yaw: f32, pitch: f32| {
		p.yaw = yaw;
		p.pitch = pitch;
		p.vel = Vec3::ZERO;
	};
	let lobby = |p: &mut Player, floor: usize| {
		p.pos = Vec3::new(-9.2, floor_y(floor) + 0.02, 2.6);
		p.vel = Vec3::ZERO;
	};
	// Take one shot per step, once the picture has settled.
	let snap = |bot: &mut Bot, commands: &mut Commands, name: &str, after: f32| -> bool {
		if !bot.shot && t > after {
			shoot(commands, name);
			bot.shot = true;
		}
		bot.shot && t > after + 0.4
	};
	let mut next = false;
	match bot.step {
		0 => {
			lobby(&mut player, 1);
			face(&mut player, std::f32::consts::FRAC_PI_2, 0.0);
			next = snap(&mut bot, &mut commands, "1_lobby_closed", 1.2);
		}
		1 => {
			if t < 0.05 {
				events.write(StoryAction::Lift(1));
			}
			lobby(&mut player, 1);
			face(&mut player, std::f32::consts::FRAC_PI_2, 0.0);
			next = state.car.phase == Phase::Open && snap(&mut bot, &mut commands, "2_lobby_open", 0.0);
		}
		2 => {
			player.pos = Vec3::new(-13.7, LEVEL + 0.082, 2.2);
			face(&mut player, -std::f32::consts::FRAC_PI_2, 0.12);
			next = snap(&mut bot, &mut commands, "3_car_open", 0.6);
		}
		3 => {
			player.pos = Vec3::new(-13.0, LEVEL + 0.082, 3.3);
			face(&mut player, std::f32::consts::PI, 0.1);
			if t > 0.3 && t < 0.4 {
				events.write(StoryAction::Lift(7));
			}
			next = state.car.moving() && snap(&mut bot, &mut commands, "4_car_panel", 0.5);
		}
		4 => {
			face(&mut player, -std::f32::consts::FRAC_PI_2, 0.0);
			if std::env::var("LIFTDBG").is_ok() { info!("lift-dbg: t {t:.2} car {:.3} player {:.3} vel {:.2} ground {}", state.car.pos * LEVEL, player.pos.y, player.vel.y, player.on_ground); }
			next = state.car.progress() > 0.5 && snap(&mut bot, &mut commands, "5_riding", 0.0);
			if t > 40.0 {
				error!("lift-test: FAIL the ride never got half way");
				exit.write(AppExit::Success);
			}
		}
		5 => {
			face(&mut player, -std::f32::consts::FRAC_PI_2, 0.0);
			let ok = state.car.at == 7 && state.car.passable();
			if ok && !bot.shot {
				let dy = player.pos.y - (7.0 * LEVEL + 0.082);
				info!(
					"lift-test: arrived on floor {} with y {:.3} (off by {dy:.3}) inside {}",
					state.car.at,
					player.pos.y,
					in_cab(player.pos, 7.0 * LEVEL)
				);
				if dy.abs() > 0.05 {
					error!("lift-test: FAIL the player is not on the car floor");
				}
			}
			next = ok && snap(&mut bot, &mut commands, "6_arrived_in_car", 0.4);
		}
		6 => {
			// Step out through the doorway: walk out and check nothing stops you.
			let k = (t / 1.5).min(1.0);
			player.pos = Vec3::new(-13.0 + 3.4 * k, 7.0 * LEVEL + 0.082, 2.6);
			face(&mut player, -std::f32::consts::FRAC_PI_2, 0.0);
			next = t > 1.7;
		}
		7 => {
			lobby(&mut player, 7);
			face(&mut player, std::f32::consts::FRAC_PI_2, 0.0);
			next = snap(&mut bot, &mut commands, "7_lobby_top", 0.7);
		}
		8 => {
			// Call it back down from here.
			if t < 0.05 {
				events.write(StoryAction::Lift(7));
			}
			lobby(&mut player, 7);
			face(&mut player, std::f32::consts::FRAC_PI_2, 0.0);
			if t > 6.0 {
				events.write(StoryAction::Lift(7));
			}
			next = t > 7.0;
		}
		9 => {
			// Shut in on purpose: the doors must open again by themselves after ten seconds.
			state.car.park(1, 0.0);
			player.pos = Vec3::new(-13.7, LEVEL + 0.082, 2.2);
			face(&mut player, -std::f32::consts::FRAC_PI_2, 0.0);
			next = t > 0.1;
			bot.shot = false;
		}
		10 => {
			player.pos = Vec3::new(-13.7, LEVEL + 0.082, 2.2);
			face(&mut player, -std::f32::consts::FRAC_PI_2, 0.0);
			if t > 9.0 {
				let opened = state.car.passable() || state.car.phase == Phase::Opening;
				info!("lift-test: shut in for 9 s, doors opening: {opened} (must be false)");
			}
			if state.car.phase == Phase::Opening || state.car.passable() {
				info!("lift-test: the failsafe opened the doors after {t:.1} s");
				if !(9.5..13.0).contains(&t) {
					error!("lift-test: FAIL the failsafe took {t:.1} s");
				}
				next = true;
			}
			if t > 20.0 {
				error!("lift-test: FAIL still shut in after 20 s");
				next = true;
			}
		}
		11 => {
			player.pos = Vec3::new(-13.7, LEVEL + 0.082, 2.2);
			face(&mut player, -std::f32::consts::FRAC_PI_2, 0.0);
			next = snap(&mut bot, &mut commands, "8_failsafe_open", 2.0);
		}
		_ => {
			exit.write(AppExit::Success);
		}
	}
	if next {
		bot.step += 1;
		bot.t = 0.0;
		bot.shot = false;
		info!("lift-test: step {}", bot.step);
	}
}
