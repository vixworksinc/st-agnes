//! Shoving someone over (Q, up close, facing them). They go down like a dropped coat:
//! tipped over their feet the way they were pushed, a bounce as they hit the floor, a
//! second lying there, then back up. If there's a wall in the way they fall against it.
//!
//! Everyone sees the same fall: the shove is one event naming who was pushed and which way,
//! and every machine tips that player's body itself (`tilt`, used by the remote avatars).
//! The one who was pushed sees it through their own eyes: their camera is tipped over their
//! feet with the body, so they go down with it, and the thump on the floor is theirs to
//! send (so it is heard once, by everyone, and by the guard).

use std::{collections::HashMap, sync::Mutex};

use bevy::prelude::*;

use crate::{
	player::{Player, WorldCamera},
	story::{Noise, Outcome, Story},
	world::Colliders
};

/// The kind of event a shove travels as: where = the way they were pushed, value = their id.
pub const EV_SHOVE: u8 = 4;
/// How near and how squarely in front they have to be.
const REACH: f32 = 1.5;
const AIM: f32 = 0.55;
/// Between shoves, so nobody can be held on the floor.
const COOLDOWN: f32 = 2.6;

/// Going over, the bounce, on the floor, getting up.
const FALL: f32 = 0.5;
const BOUNCE: f32 = 0.16;
const DOWN: f32 = 1.0;
const UP: f32 = 0.8;
const TOTAL: f32 = FALL + BOUNCE + DOWN + UP;
/// Flat out (just short of, so a face isn't in the floor).
const FLAT: f32 = 1.45;

#[derive(Clone, Copy, Debug)]
struct Fall {
	t:    f32,
	/// Which way they're going over (flat, unit).
	dir:  Vec3,
	/// How far over they can go before something stops them.
	most: f32
}

impl Fall {
	/// How far over they are at this moment, in radians from upright.
	fn angle(&self) -> f32 {
		let t = self.t;
		let a = if t < FALL {
			let k = t / FALL;
			k * k
		} else if t < FALL + BOUNCE {
			1.0 - 0.07 * (std::f32::consts::PI * (t - FALL) / BOUNCE).sin()
		} else if t < FALL + BOUNCE + DOWN {
			1.0
		} else {
			let k = ((t - FALL - BOUNCE - DOWN) / UP).min(1.0);
			1.0 - k * k * (3.0 - 2.0 * k)
		};
		a * self.most
	}

	fn turn(&self) -> Quat {
		Quat::from_axis_angle(Vec3::Y.cross(self.dir).normalize_or(Vec3::X), self.angle())
	}
}

/// Who's going over right now (by id), for whoever draws them.
static FALLING: Mutex<Vec<(u8, Fall)>> = Mutex::new(Vec::new());

/// The tip to give player `id`'s body this frame (about their feet), if they're on their way
/// down, on the floor, or getting up.
pub fn tilt(id: u8) -> Option<Quat> {
	FALLING.lock().unwrap().iter().find(|(i, _)| *i == id).map(|(_, f)| f.turn())
}

/// Turn a posed body (parts placed in the world) over its feet.
pub fn tip(
	parts: &mut [(crate::body::Part, Transform)],
	feet: Vec3,
	turn: Quat
) {
	for (_, t) in parts.iter_mut() {
		t.translation = feet + turn * (t.translation - feet);
		t.rotation = turn * t.rotation;
	}
}

/// How far over a body this tall can go, from these feet that way, before a wall stops it.
fn room(
	cols: &[crate::world::Aabb],
	feet: Vec3,
	dir: Vec3,
	tall: f32
) -> f32 {
	let axis = Vec3::Y.cross(dir).normalize_or(Vec3::X);
	let steps = 24;
	let mut ok = 0.0;
	for i in 1..=steps {
		let a = FLAT * i as f32 / steps as f32;
		let q = Quat::from_axis_angle(axis, a);
		let hit = [0.55, 0.8, 1.0].iter().any(|k| {
			let p = feet + q * (Vec3::Y * tall * k);
			// (The floor under them doesn't count: only what stands up out of it.)
			p.y > feet.y + 0.12 && cols.iter().any(|c| c.contains(p) && c.max.y > feet.y + 0.3)
		});
		if hit {
			break;
		}
		ok = a;
	}
	ok.max(0.25)
}

#[derive(Default)]
pub(crate) struct Mine {
	/// Our own fall, if we're the one going over.
	fall:    Option<Fall>,
	/// We froze the controls for it (so we give them back).
	froze:   bool,
	landed:  bool,
	cool:    f32,
	tested:  bool
}

fn testing() -> bool {
	std::env::args().any(|a| a == "--shove-shot")
}

/// `--shove-shot`: pictures through the eyes of someone being shoved over.
fn film(
	mut commands: Commands,
	time: Res<Time>,
	mut exit: EventWriter<AppExit>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut beam: Query<&mut Visibility, With<crate::gameplay::viewmodel::Flashlight>>,
	mut taken: Local<usize>
) {
	controls.locked = true;
	for mut v in &mut beam {
		*v = Visibility::Inherited;
	}
	// Down the wing corridor, the light on.
	if time.elapsed_secs() < 5.0 {
		player.set_spawn(Vec3::new(-30.0, crate::maps::extension::LEVEL, 0.0), std::f32::consts::FRAC_PI_2);
		player.pitch = -0.1;
	}
	let marks = [6.2, 6.4, 6.6, 7.2, 7.9, 8.3, 8.6, 9.2];
	let t = time.elapsed_secs();
	if *taken < marks.len() && t > marks[*taken] {
		std::fs::create_dir_all("shots").ok();
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/shove_{}.png", *taken)));
		*taken += 1;
	}
	if t > 9.8 {
		exit.write(AppExit::Success);
	}
}

#[allow(clippy::too_many_arguments)]
fn shove(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	net: Option<Res<crate::net::Net>>,
	cols: Option<Res<Colliders>>,
	story: Res<Story>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut noise: EventWriter<Noise>,
	mut me: Local<Mine>
) {
	let dt = time.delta_secs().min(0.05);
	let my_id = crate::net::MY_ID.load(std::sync::atomic::Ordering::Relaxed);
	let boxes = cols.as_deref().map(|c| c.0.as_slice()).unwrap_or(&[]);
	me.cool -= dt;
	// Everyone else's falls run on; finished ones are let go.
	{
		let mut all = FALLING.lock().unwrap();
		for (_, f) in all.iter_mut() {
			f.t += dt;
		}
		all.retain(|(_, f)| f.t < TOTAL);
	}
	let start = |id: u8, dir: Vec3, feet: Vec3, tall: f32| {
		let f = Fall { t: 0.0, dir, most: room(boxes, feet, dir, tall) };
		let mut all = FALLING.lock().unwrap();
		all.retain(|(i, _)| *i != id);
		all.push((id, f));
		f
	};
	// Shoves from the others: us, or someone else we can see.
	let mut came = crate::net::take_events(EV_SHOVE);
	// `--shove-shot`: shoved from behind a few seconds in, filmed going down.
	if testing() && !me.tested && time.elapsed_secs() > 6.0 {
		me.tested = true;
		let fwd = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
		came.push((fwd, my_id as f32));
	}
	for (dir, v) in came {
		let id = v.round() as u8;
		let dir = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
		if id == my_id {
			let can = story.outcome == Outcome::Playing && player.hide.is_none() && story.struggle.is_none() && me.fall.is_none();
			if can {
				let f = start(id, dir, player.pos, player.height);
				me.fall = Some(f);
				me.landed = false;
				if !controls.frozen {
					controls.frozen = true;
					me.froze = true;
				}
				player.vel = Vec3::ZERO;
			}
		} else if let Some(x) = net.as_ref().and_then(|n| n.remotes.iter().find(|r| r.id == id)) {
			start(id, dir, x.shown, x.st.height.max(1.2));
		}
	}
	// Our own fall.
	if let Some(mut f) = me.fall {
		f.t += dt;
		me.fall = Some(f);
		// A little push along the floor as we go, unless something's there.
		if f.t < FALL * 0.6 {
			let step = f.dir * 1.1 * dt;
			let to = player.pos + step;
			if !boxes.iter().any(|c| c.contains(to + Vec3::Y * 0.5) || c.contains(to + Vec3::Y * 1.2)) {
				player.pos = to;
			}
		}
		if !me.landed && f.t >= FALL {
			me.landed = true;
			// Thump: the scuffle-on-the-floor noise (heard here, sent to everyone, and the
			// guard can hear it too).
			noise.write(Noise(player.pos, 31.5));
		}
		if f.t >= TOTAL || story.outcome != Outcome::Playing {
			me.fall = None;
			if me.froze {
				controls.frozen = story.outcome != Outcome::Playing;
				me.froze = false;
			}
		}
		return;
	}
	// Shoving someone: Q, up close, facing them.
	let active = controls.locked && !controls.frozen && controls.held.is_none() && player.hide.is_none();
	if !active || me.cool > 0.0 || !keys.just_pressed(KeyCode::KeyQ) || story.outcome != Outcome::Playing {
		return;
	}
	let Some(net) = net else { return };
	let fwd = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
	let eye = player.pos;
	let target = net
		.remotes
		.iter()
		.filter(|r| !r.st.caught && !r.st.hidden)
		.filter_map(|r| {
			let d = r.shown - eye;
			let flat = Vec3::new(d.x, 0.0, d.z);
			let dist = flat.length();
			(dist < REACH && d.y.abs() < 1.0 && flat.normalize_or_zero().dot(fwd) > AIM).then_some((r, dist))
		})
		.min_by(|a, b| a.1.total_cmp(&b.1));
	let Some((r, _)) = target else { return };
	me.cool = COOLDOWN;
	let dir = Vec3::new(r.shown.x - eye.x, 0.0, r.shown.z - eye.z).normalize_or(fwd);
	// (Pushed straight away, not quite the way they're stood from us: it's your shove.)
	let dir = (dir + fwd).normalize_or(fwd);
	crate::net::share(EV_SHOVE, dir, r.id as f32);
	start(r.id, dir, r.shown, r.st.height.max(1.2));
}

/// The one going over sees it from their own eyes: the camera is tipped over their feet.
fn eyes(
	player: Res<Player>,
	mut cam: Query<&mut Transform, With<WorldCamera>>
) {
	let my_id = crate::net::MY_ID.load(std::sync::atomic::Ordering::Relaxed);
	let Some(turn) = tilt(my_id) else { return };
	let Ok(mut c) = cam.single_mut() else { return };
	let feet = player.pos;
	c.translation = feet + turn * (c.translation - feet);
	c.rotation = turn * c.rotation;
}

pub struct ShovePlugin;

impl Plugin for ShovePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		if testing() {
			app.add_systems(Update, film);
		}
		app.add_systems(Update, shove).add_systems(
			PostUpdate,
			eyes.before(bevy::transform::TransformSystem::TransformPropagate)
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn they_go_over_stay_down_a_second_and_get_back_up() {
		let mut f = Fall { t: 0.0, dir: Vec3::X, most: FLAT };
		assert!(f.angle().abs() < 1e-4);
		f.t = FALL;
		assert!((f.angle() - FLAT).abs() < 1e-3);
		for s in [0.1, 0.5, 0.95] {
			f.t = FALL + BOUNCE + DOWN * s;
			assert!((f.angle() - FLAT).abs() < 1e-3, "down at {s}");
		}
		f.t = TOTAL;
		assert!(f.angle().abs() < 1e-3);
		// The head goes the way they were pushed.
		f.t = FALL + BOUNCE + 0.5;
		let head = f.turn() * Vec3::Y;
		assert!(head.x > 0.9 && head.y < 0.2, "{head}");
	}

	#[test]
	fn a_wall_stops_them_part_way() {
		let wall = crate::world::Aabb::new(Vec3::new(0.9, 0.0, -2.0), Vec3::new(1.2, 3.0, 2.0));
		let a = room(&[wall], Vec3::ZERO, Vec3::X, 1.75);
		assert!(a > 0.3 && a < 0.7, "{a}");
		assert!((room(&[], Vec3::ZERO, Vec3::X, 1.75) - FLAT).abs() < 1e-3);
	}
}
