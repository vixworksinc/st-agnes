//! `--party-test`: eat a mushroom patch (screenshots of the patch and the trip), then take the
//! mirror ball and watch the party (the disco ball room with the dancers, the table, Siren
//! Head), through to the credits' end and the wake-up. Saves `shots/party_*.png`, then quits.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{
	dance, logic,
	spawn::{PATCHES, STAGE},
	systems::Dancer,
	Flow, Party
};
use crate::{player::Player, story::Story, Controls};

fn shot(
	commands: &mut Commands,
	name: &str
) {
	let _ = std::fs::create_dir_all("shots");
	commands
		.spawn(Screenshot::primary_window())
		.observe(save_to_disk(format!("shots/party_{name}.png")));
	info!("party-test: shot {name}");
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	mut party: ResMut<Party>,
	mut dancers: Query<&mut Dancer>,
	mut exit: MessageWriter<AppExit>,
	mut done: Local<u32>,
	mut home: Local<Option<Vec3>>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	let at = |player: &mut Player, p: Vec3, look: Vec3| {
		player.pos = p;
		player.vel = Vec3::ZERO;
		let d = look - (p + Vec3::Y * 1.6);
		player.yaw = (-d.x).atan2(-d.z);
		player.pitch = (d.y / d.xz().length().max(0.01)).atan();
	};
	// The mushroom patch, from a step away.
	let patch = PATCHES[0].0;
	let step = |n: u32, secs: f32, done: &mut u32| t >= secs && *done == n;
	if t < 6.0 {
		at(&mut player, patch + Vec3::new(1.4, 0.0, 1.2), patch + Vec3::Y * 0.2);
		*home = Some(player.pos);
	}
	if step(0, 5.0, &mut done) {
		shot(&mut commands, "patch");
		*done += 1;
	}
	if step(1, 6.0, &mut done) {
		party.trip.begin();
		*done += 1;
	}
	if (6.0..=26.0).contains(&t) {
		// Look round the clearing while it comes on.
		at(
			&mut player,
			patch + Vec3::new(1.4, 0.0, 1.2),
			patch + Vec3::new(-6.0 + (t - 6.0).sin() * 2.0, 1.6, -9.0)
		);
	}
	if step(2, 17.0, &mut done) {
		shot(&mut commands, "trip_onset");
		*done += 1;
	}
	if step(3, 26.0, &mut done) {
		shot(&mut commands, "trip_peak");
		info!(
			"party-test: trip level {} phase {:?}",
			party.trip.level(),
			party.trip.phase
		);
		party.trip.end();
		*done += 1;
	}
	// The party: take the mirror ball.
	if step(4, 29.5, &mut done) {
		info!("party-test: trip after end {}", party.trip.level());
		party.duration = 36.0;
		party.flow = Flow::GoingOut(0.0);
		party.t = 0.0;
		*done += 1;
	}
	if party.flow == Flow::Dancing {
		let c = STAGE;
		match party.t {
			x if x < 12.0 => at(&mut player, c + Vec3::new(0.0, 0.0, 7.0), c + Vec3::new(0.0, 3.2, -2.0)),
			x if x < 21.0 => at(&mut player, c + Vec3::new(-1.0, 0.0, 4.4), c + Vec3::new(0.0, 0.6, 0.0)),
			_ => at(
				&mut player,
				c + Vec3::new(-5.0, 0.0, 6.5),
				c + Vec3::new(1.0, 2.4, -1.0)
			)
		}
		if *done == 5 && party.t > 7.0 {
			shot(&mut commands, "room");
			*done += 1;
		}
		if *done == 6 && party.t > 9.5 {
			// Make it happen now: the guard takes a line.
			for mut d in &mut dancers {
				if d.slot == 0 && d.snort.is_none() {
					d.snort = Some(0.0);
				}
			}
			*done += 1;
		}
		if *done == 7 && party.t > 12.0 {
			// Wait until the line is being taken.
			if dancers.iter().any(|d| d.snort.is_some_and(|s| s > 1.7 && s < 2.8)) || party.t > 14.0 {
				shot(&mut commands, "table");
				*done += 1;
			}
		}
		if *done == 8 && party.t > 24.0 {
			shot(&mut commands, "wide");
			info!(
				"party-test: beat {:.1} hyper {:?}",
				dance::beats(party.clock, dance::BPM),
				dancers.iter().map(|d| d.hyper).collect::<Vec<_>>()
			);
			*done += 1;
		}
	}
	if *done == 9 && matches!(party.flow, Flow::Waking(_)) {
		let ok = home.is_some_and(|h| (h - player.pos).length() < 0.5);
		info!(
			"party-test: woke at {:?} (expected {:?}) ok={ok} trip {}",
			player.pos,
			*home,
			party.trip.level()
		);
		let _ = logic::ONSET;
		*done += 1;
		shot(&mut commands, "woke");
	}
	if *done == 10 && party.flow == Flow::Idle {
		*done += 1;
	}
	if *done == 11 {
		*done += 1;
	}
	if *done == 12 && t > 0.0 && party.flow == Flow::Idle {
		exit.write(AppExit::Success);
	}
}
