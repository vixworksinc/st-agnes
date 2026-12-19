//! `--story-test`: somebody who knows the way drives, and it's photographed.
//! STORY="stage,metres,seconds,seat" picks where it starts; STORY_LOOK="yaw,pitch;..." where it looks.

use bevy::prelude::*;

use super::{roads, Journey, Stage, STAGES};
use crate::player::Player;

pub fn asked() -> bool {
	std::env::args().any(|a| a == "--story-test")
}

fn numbers(
	key: &str,
	or: &str
) -> Vec<Vec<f32>> {
	std::env::var(key)
		.unwrap_or(or.into())
		.split(';')
		.map(|p| p.split(',').filter_map(|n| n.trim().parse().ok()).collect())
		.collect()
}

#[derive(Default)]
pub struct Run {
	begun:  bool,
	t:      f32,
	shot:   usize,
	frames: u32,
	worst:  f32,
	hits:   u32,
	tap:    f32
}

#[allow(clippy::too_many_arguments)]
pub fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut j: ResMut<Journey>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<crate::story::Story>,
	all: Query<()>,
	things: Query<(Entity, Has<super::scene::VanBody>), With<super::land::Country>>,
	cam: Query<Entity, With<crate::player::WorldCamera>>,
	mut phone: ResMut<super::phone::Phone>,
	(mut keys, mut win): (ResMut<ButtonInput<KeyCode>>, Query<&mut Window>),
	mut r: Local<Run>,
	mut exit: MessageWriter<AppExit>
) {
	controls.locked = true;
	for mut w in &mut win {
		if !w.title.starts_with("TEST") {
			w.title = "TEST RUN - drives itself, closes itself".into();
		}
	}
	story.intro_done = true;
	story.intro_t = 10.0;
	let off = std::env::var("STORY_OFF").unwrap_or_default();
	for (e, van) in &things {
		if (van && off.contains("van")) || (!van && off.contains("land")) {
			commands.entity(e).insert(Visibility::Hidden);
		}
	}
	if let Ok(c) = cam.single() {
		if off.contains("bloom") {
			commands.entity(c).remove::<bevy::post_process::bloom::Bloom>();
		}
	}
	if let Ok(v) = std::env::var("STORY_PHONE") {
		phone.up = if v == "map" { super::phone::Up::Map } else { super::phone::Up::Texts };
	}
	let a = numbers("STORY", "0,0,20,0").remove(0);
	let looks = numbers("STORY_LOOK", "0,-0.05");
	if !r.begun {
		r.begun = true;
		let stage = STAGES[a[0] as usize];
		j.begin(stage);
		j.pilot = std::env::var("STORY_KEYS").is_err();
		j.seat = a.get(3).copied().unwrap_or(0.0) as usize;
		if let Some(l) = j.leg() {
			let s = a[1];
			j.s = s;
			let v = l.limit_at(s) * 0.9;
			j.van.put(&roads::at(&l.pts, s), if s > 0.0 || stage == Stage::DriveStore { v } else { 0.0 });
		}
		if matches!(stage, Stage::Mall | Stage::School | Stage::Hospital) {
			let l = &roads::net().legs[stage as usize / 2];
			j.van.put(l.pts.last().unwrap(), 0.0);
		}
		if stage == Stage::Store {
			j.van.put(&roads::net().legs[1].pts[0], 0.0);
		}
		return;
	}
	let dt = time.delta_secs();
	r.t += dt;
	// The same driver, but with nothing except the keys you'd press yourself.
	if !j.pilot {
		if let Some(l) = j.leg() {
			let f = super::drive::pilot(&j.van, l, j.s, j.lead);
			r.tap = (r.tap + dt * 9.0).fract();
			for (k, on) in [
				(KeyCode::KeyW, f.go > 0.15),
				(KeyCode::KeyS, f.stop > 0.15 && j.van.u > 0.5),
				(KeyCode::KeyD, f.steer > 0.03 && f.steer > r.tap),
				(KeyCode::KeyA, f.steer < -0.03 && -f.steer > r.tap)
			] {
				if on {
					keys.press(k);
				} else {
					keys.release(k);
				}
			}
		}
	}
	if r.t > 4.0 {
		r.frames += 1;
		r.worst = r.worst.max(dt);
	}
	if j.crash.is_some_and(|c| c.0 < 0.05) {
		r.hits += 1;
		info!("story-test: crash at {:.0} m, {}", j.s, j.van.at);
	}
	let look = &looks[r.shot.min(looks.len() - 1)];
	// On foot: stood where it's told (from the store's front), not walking.
	if !j.aboard {
		if let (true, Some(z)) = (j.stage == Stage::Store, look.get(3)) {
			player.pos = j.local(roads::STORE + Vec2::new(look[2], *z), 0.01);
			player.vel = Vec3::ZERO;
		}
	}
	player.yaw = if j.aboard { j.van.yaw } else { std::f32::consts::PI } + look[0];
	player.pitch = look[1];
	let secs = a[2];
	let n = looks.len().max(1);
	// (A few seconds for everything to arrive, then evenly spaced.)
	let due = 4.0 + (secs - 4.0) * (r.shot as f32 + 1.0) / n as f32;
	if r.shot < n && r.t > due - 0.3 {
		info!("story-test {}: {:?} {:.0} m, {:.0} mph, gear {}, {} entities", r.shot, j.stage, j.s, j.van.u * 2.237, j.van.gear + 1, all.iter().len());
		let name = std::env::var("STORY_NAME").unwrap_or("story".into());
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/{name}{}.png", r.shot)));
		r.shot += 1;
	}
	if r.t > secs + 1.0 {
		info!("story-test over: {:.0} fps, worst {:.0} ms, {} crashes, at {:.0} m", r.frames as f32 / (r.t - 4.0), r.worst * 1000.0, r.hits, j.s);
		exit.write(AppExit::Success);
	}
}
