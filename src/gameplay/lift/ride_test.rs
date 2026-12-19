//! `--ride-test host` / `--ride-test NAME`: two copies on this machine in one car. Everyone
//! steps in on floor 1; a guest presses 6 and all ride up; the host presses 2 and all
//! ride down; then the host dies, and a guest rides on to 5. Each copy logs how far
//! its own feet, and everyone else's, ever were from the floor of its car.

use bevy::prelude::*;

use super::{geom::*, logic::Phase, LiftState, LEVEL};
use crate::{
	guard::Guard,
	net::Net,
	player::Player,
	story::{Outcome, Story, StoryAction},
	Controls
};

fn who() -> Option<String> {
	std::env::args().skip_while(|a| a != "--ride-test").nth(1)
}

pub(super) fn testing() -> bool {
	std::env::args().any(|a| a == "--ride-test")
}

/// Floor by floor: where each ride ends.
const RIDES: [usize; 4] = [1, 6, 2, 5];
/// Copies in the test.
const COPIES: usize = 2;

#[derive(Default)]
pub(super) struct Bot {
	started: bool,
	leg:     usize,
	/// Seconds standing at this leg's stop.
	wait:    f32,
	pressed: bool,
	me:      f32,
	others:  f32,
	fails:   usize,
	/// Seconds since this leg began, and to the next line in the log.
	leg_t:   f32,
	log_in:  f32
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut net: ResMut<Net>,
	state: Res<LiftState>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut guards: Query<&mut Guard>,
	mut events: MessageWriter<StoryAction>,
	mut b: Local<Bot>,
	mut exit: MessageWriter<AppExit>
) {
	let name = who().unwrap_or_else(|| "host".into());
	let host = name == "host";
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	for mut g in &mut guards {
		g.stun = 5.0;
		g.pos = Vec3::new(5.0, 0.0, -4.0);
	}
	if !b.started && t > if host { 2.0 } else { 4.0 } {
		b.started = true;
		let r = if host {
			net.host("host").map(|_| ())
		} else {
			net.join(&name, "127.0.0.1")
		};
		info!("ride-test: {name} starts {r:?}");
	}
	b.leg_t += time.delta_secs();
	b.log_in -= time.delta_secs();
	if b.log_in <= 0.0 {
		b.log_in = 4.0;
		info!(
			"ride-test: {name} leg {} t {t:.0}: car {:?} at {} ({:.2}) door {:.2} queue {:?}; me {:.2?}, others {:.2?}, {:?}",
			b.leg,
			state.car.phase,
			state.car.at,
			state.car.pos,
			state.car.door,
			state.car.queue,
			player.pos,
			net.remotes.iter().map(|r| r.st.pos).collect::<Vec<_>>(),
			story.outcome
		);
	}
	if b.leg_t > if b.leg == 0 { 45.0 } else { 25.0 } {
		error!("ride-test: {name} FAIL timed out on leg {}", b.leg);
		exit.write(AppExit::Success);
		return;
	}
	if state.built.is_none() || net.remotes.len() + 1 < COPIES && b.leg == 0 {
		return;
	}
	let car_y = state.car.pos * LEVEL;
	let leg = b.leg;
	let at_stop = state.car.at == RIDES[leg] && state.car.phase == Phase::Open;
	let aboard = b.leg > 0 || b.wait != 0.0;
	if !aboard {
		// Wait on floor 1 for the car, then step in, each to their own spot.
		let spot = net.my_id.min(3) as f32 - 2.0;
		player.vel = Vec3::ZERO;
		player.pos = Vec3::new(-9.2, LEVEL + 0.082, 2.6 + spot * 0.5);
		if host && !b.pressed && t > 8.0 {
			b.pressed = true;
			events.write(StoryAction::Lift(1));
		}
		if at_stop {
			b.wait = 0.01;
			b.pressed = false;
			player.pos = Vec3::new(-13.2 + spot * 0.35, LEVEL + 0.082, 2.6 + spot * 0.6);
			player.yaw = spot * 1.2;
		}
		return;
	}
	// Nobody is put anywhere from here on: the car has to carry them.
	if state.car.moving() {
		b.me = b.me.max((player.pos.y - car_y).abs());
		for r in &net.remotes {
			b.others = b.others.max((r.shown.y - car_y).abs());
		}
		if (0.45..0.5).contains(&state.car.progress()) && leg == 0 && b.wait >= 0.0 && b.pressed {
			b.wait = -1.0;
			let _ = std::fs::create_dir_all("shots/lift");
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/lift/ride_{name}.png")));
		}
		b.pressed = true;
		return;
	}
	// Arrived at the next stop?
	if leg + 1 < RIDES.len() && state.car.at == RIDES[leg + 1] && state.car.phase == Phase::Open {
		let in_car = in_cab(player.pos, car_y);
		let all = net.remotes.iter().all(|r| in_cab(r.shown, car_y));
		let ok = in_car && all && b.me < 0.3 && b.others < 0.3 && net.remotes.len() + 1 == COPIES;
		info!(
			"ride-test: {name} at floor {}: {} (I'm in {in_car}, the {} others in {all}; most off the floor: me {:.2} m, them {:.2} m)",
			state.car.at,
			if ok { "ok" } else { "FAIL" },
			net.remotes.len(),
			b.me,
			b.others
		);
		b.fails += usize::from(!ok);
		(b.leg, b.wait, b.pressed, b.me, b.others, b.leg_t) = (leg + 1, 0.0, false, 0.0, 0.0, 0.0);
		return;
	}
	b.wait += time.delta_secs();
	if leg + 1 == RIDES.len() {
		// (Wait for the slowest to see it too.)
		if b.wait > 3.0 {
			info!("ride-test: {name} done, {} failed", b.fails);
			exit.write(AppExit::Success);
		}
		return;
	}
	if leg == 2 && host && b.wait > 0.5 && story.outcome == Outcome::Playing {
		story.outcome = Outcome::Caught("ride test".into());
		info!("ride-test: the host is dead");
	}
	// Who presses: a guest, the host, a guest.
	let mine = if leg == 1 { host } else { net.my_id == 2 };
	if mine && !b.pressed && b.wait > 2.0 {
		b.pressed = true;
		info!("ride-test: {name} presses {}", RIDES[leg + 1]);
		events.write(StoryAction::Lift(RIDES[leg + 1] as u8));
	}
}
