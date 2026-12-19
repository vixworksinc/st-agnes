//! `--story-test` with STORY_FLOW=1: the whole story gone through once, start to end, by
//! pressing the keys you'd press. (The drives are cut short, and the finding's taken as done.)
//! STORY_NET=host or join: the same with a friend along, on the one machine.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::{drive, roads, store, Journey, Stage};
use crate::{
	player::Player,
	story::{Outcome, Story}
};

pub fn asked() -> bool {
	super::trial::asked() && std::env::var("STORY_FLOW").is_ok()
}

#[derive(Default)]
pub struct Flow {
	stage: Option<Stage>,
	t:     f32,
	all:   f32,
	step:  usize,
	shot:  usize,
	e:     bool,
	press: f32,
	net:   bool,
	far:   f32
}

#[allow(clippy::too_many_arguments)]
pub fn flow(
	mut commands: Commands,
	time: Res<Time>,
	mut j: ResMut<Journey>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut win: Query<&mut Window>,
	basket: Res<store::Basket>,
	look: Res<crate::customize::Look>,
	(torch, beam): (Option<Res<crate::viewmodel::FlashlightState>>, Query<(&InheritedVisibility, &SpotLight), With<crate::viewmodel::Flashlight>>),
	eg: Res<crate::endgame::Endgame>,
	map: Res<crate::world::MapChoice>,
	(menu, mut net): (Res<crate::settings::Menu>, ResMut<crate::net::Net>),
	mut f: Local<Flow>,
	mut exit: MessageWriter<AppExit>
) {
	for mut w in &mut win {
		if !w.title.starts_with("TEST") {
			w.title = "TEST RUN - plays itself, closes itself".into();
		}
	}
	controls.locked = true;
	// (STORY_FROM: only from there, as far as the next building.)
	let only: Option<usize> = std::env::var("STORY_FROM").ok().and_then(|s| s.parse().ok());
	if let (Some(n), None) = (only, f.stage) {
		j.begin(super::STAGES[n]);
		f.stage = Some(j.stage);
	}
	if let (Some(n), true) = (only, f.t > 3.0) {
		if j.stage as usize >= n + 2 {
			exit.write(AppExit::Success);
			return;
		}
	}
	story.intro_done = true;
	story.intro_t = story.intro_t.max(10.0);
	if menu.restart {
		return;
	}
	let dt = time.delta_secs().min(0.1);
	let part = std::env::var("STORY_NET").unwrap_or_default();
	if !part.is_empty() && !f.net {
		f.net = true;
		let r = if part == "host" { net.host("Host").map(|_| ()) } else { net.join("Guest", "127.0.0.1") };
		info!("flow: {part}: {r:?}");
	}
	if part == "host" && net.remotes.is_empty() {
		f.t += dt;
		if f.t > 120.0 {
			error!("flow: nobody came");
			exit.write(AppExit::Success);
		}
		return;
	}
	f.all += dt;
	f.t += dt;
	if f.e {
		keys.release(KeyCode::KeyE);
		f.e = false;
	}
	if f.stage != Some(j.stage) {
		info!("flow {:.0}s: {:?} on {:?}, in the van {}, got {:?}, wearing {:?}", f.all, j.stage, *map, j.aboard, basket.got, look.0.clothing[0].style);
		if j.stage.level() != *map {
			error!("flow: the wrong level's up");
		}
		*f = Flow { stage: Some(j.stage), all: f.all, shot: f.shot, net: f.net, ..default() };
	}
	let who = if part == "join" { "g" } else { "f" };
	let mut snap = |f: &mut Flow| {
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/{who}{}.png", f.shot)));
		info!("flow: picture {} of {:?}, torch {:?}, beam {:?}", f.shot, f.stage, torch.as_ref().map(|t| t.on), beam.iter().map(|b| (b.0.get(), b.1.intensity)).collect::<Vec<_>>());
		f.shot += 1;
	};
	let press = |keys: &mut ButtonInput<KeyCode>, f: &mut Flow| {
		keys.press(KeyCode::KeyE);
		f.e = true;
	};
	let t = f.t;
	if part == "join" {
		// Along for the ride: stays by the van, takes one thing off the list, and watches.
		let host = net.remotes.iter().find(|r| r.id == 1).map(|r| r.st.pos);
		if let (Some(h), true) = (host, j.aboard) {
			// (The host's eyes are where the van is, to them.)
			f.far = f.far.max(if t > 3.0 { h.distance(j.local(j.van.at, j.van.y)) } else { 0.0 });
		}
		if !j.aboard {
			player.pos = j.local(j.van.at + drive::ahead(j.van.yaw - FRAC_PI_2) * 2.0, 0.02);
			player.vel = Vec3::ZERO;
		}
		if f.step == 0 && t > 3.5 {
			snap(&mut f);
			f.step = 1;
			info!("flow: guest {} in seat {}, {:.1} m from the host's van at most, {} cars about", net.my_id, j.seat, f.far, j.blocks.len());
		}
		if (net.ready && net.remotes.is_empty() && f.all > 20.0) || f.all > 300.0 || story.outcome == Outcome::Escaped {
			info!("flow: guest's done at {:?}, {} others", j.stage, net.remotes.len());
			exit.write(AppExit::Success);
		}
		return;
	}
	f.press += dt;
	if f.all > 280.0 || (t > 70.0 && j.stage != Stage::Hospital) {
		error!("flow: stuck at {:?}, step {}, there {}, at {:?}", j.stage, f.step, j.there, player.pos);
		exit.write(AppExit::Success);
		return;
	}
	if let Some(l) = j.leg() {
		j.pilot = true;
		match f.step {
			0 if t > 5.0 => {
				snap(&mut f);
				f.step = 1;
			}
			1 if t > 5.5 => {
				// (Not there yet: there's no getting out.)
				press(&mut keys, &mut f);
				f.step = 2;
			}
			2 if t > 6.0 => {
				if !j.aboard {
					error!("flow: got out on the road");
				}
				j.s = l.len() - 70.0;
				let s = j.s;
				let was = j.van.yaw;
				j.van.put(&roads::at(&l.pts, s), 7.0);
				player.yaw += j.van.yaw - was;
				f.step = 3;
			}
			3 if j.there => {
				snap(&mut f);
				f.step = 4;
				f.t = 0.0;
			}
			4 if t > 0.5 => {
				press(&mut keys, &mut f);
				f.step = 5;
			}
			_ => {}
		}
		return;
	}
	let van = j.local(j.van.at + drive::ahead(j.van.yaw + FRAC_PI_2) * 1.9, 0.02);
	if j.stage == Stage::Store {
		if t < 1.0 {
			return;
		}
		// Each thing on the list: stood in front of it, looking at it.
		let (i, on) = (f.step / 2, f.step % 2);
		if i < store::LIST.len() {
			let at = store::LIST[i].2;
			let side = if at.x.abs() < 3.0 { -at.x.signum() } else { at.x.signum() };
			let stand = j.local(roads::STORE + Vec2::new(at.x + side * 1.1, at.z), 0.02);
			let d = j.local(roads::STORE + Vec2::new(at.x, at.z), at.y + 0.12) - (stand + Vec3::Y * 1.62);
			player.pos = stand;
			player.vel = Vec3::ZERO;
			player.yaw = (-d.x).atan2(-d.z);
			player.pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
			let due = 1.5 + i as f32 * 1.6;
			if on == 0 && t > due + 1.0 {
				snap(&mut f);
				f.step += 1;
			} else if on == 1 && t > due + 1.3 {
				press(&mut keys, &mut f);
				f.step += 1;
			}
			return;
		}
		match f.step - store::LIST.len() * 2 {
			0 if t > 11.0 => {
				if !basket.done() {
					error!("flow: something wasn't picked up: {:?}", basket.got);
				}
				player.pos = van;
				player.yaw = PI * 0.2;
				player.pitch = 0.0;
				f.step += 1;
			}
			1 if t > 13.0 => {
				snap(&mut f);
				f.step += 1;
			}
			2 if t > 13.5 && f.press > 1.0 => {
				player.pos = van;
				press(&mut keys, &mut f);
				f.press = 0.0;
			}
			_ => {}
		}
		return;
	}
	let (a, _) = crate::story::building();
	let last = j.stage == Stage::Hospital;
	match f.step {
		0 if t > 2.0 => {
			snap(&mut f);
			player.pos = Vec3::new(1.5, 0.02, a.y + 1.8);
			player.vel = Vec3::ZERO;
			f.step = 1;
		}
		1 if t > 2.6 => {
			player.pos = Vec3::new(1.5, 0.02, a.y - 0.7);
			f.step = 2;
		}
		2 if t > 2.9 => {
			let out = crate::outside::from_building(player.pos.x, player.pos.z);
			if out > 0.0 {
				error!("flow: walked out of {:?} before it was done", j.stage);
			} else {
				info!("flow: locked in at {:?}", j.stage);
			}
			super::FORCE.store(true, std::sync::atomic::Ordering::Relaxed);
			f.step = 3;
		}
		3 if t > 4.0 && !last => {
			snap(&mut f);
			if eg.phase != crate::endgame::Phase::Free {
				error!("flow: the police came to {:?}", j.stage);
			}
			player.pos = van;
			f.step = 4;
		}
		4 if t > 5.0 && !last => {
			snap(&mut f);
			super::FORCE.store(true, std::sync::atomic::Ordering::Relaxed);
			f.step = 5;
		}
		5 if t > 5.5 && !last && f.press > 1.0 => {
			player.pos = van;
			press(&mut keys, &mut f);
			f.press = 0.0;
		}
		3 if last && eg.phase != crate::endgame::Phase::Free => {
			info!("flow: the police are at the hospital after {t:.0}s");
			player.pos = Vec3::new(1.2, 0.02, -13.2);
			f.t = 0.0;
			f.step = 4;
		}
		4 if last && t > 6.0 => {
			snap(&mut f);
			f.step = 5;
		}
		5 if last && story.outcome == Outcome::Escaped => {
			info!("flow: the ending's played, {t:.0}s");
			f.t = 0.0;
			f.step = 6;
		}
		6 if last && t > 4.0 => {
			snap(&mut f);
			f.step = 7;
		}
		7 if last && t > 5.0 => {
			info!("flow over: all the way through in {:.0}s", f.all);
			exit.write(AppExit::Success);
		}
		_ => {}
	}
}
