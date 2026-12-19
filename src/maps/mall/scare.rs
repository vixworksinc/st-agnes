//! Going up an escalator the first time: a step gives way under you. You don't go through,
//! but it's close: the shriek of metal, the lurch, looking down into the hole, and then
//! you say what anyone would. The step stays broken (a pit a hand deep) for the rest of it.

use bevy::prelude::*;

use super::{
	plan::{LANES, RIDES, STEP_W},
	Tapes
};
use crate::{
	maps::extension::LEVEL,
	player::Player,
	story::{Outcome, Story, Subtitles},
	world::{Aabb, Colliders}
};

/// How long each part takes: the lurch, looking down at it, getting your footing back.
const LOOK: f32 = 0.25;
const HOLD: f32 = 2.0;
const BACK: f32 = 0.7;

#[derive(Default)]
pub(super) struct Scare {
	done:  bool,
	/// Seconds since it gave way, and where you were looking.
	at:    Option<(f32, f32)>
}

#[allow(clippy::too_many_arguments)]
pub(super) fn escalator(
	mut commands: Commands,
	time: Res<Time>,
	assets: Res<AssetServer>,
	settings: Res<crate::settings::Settings>,
	story: Res<Story>,
	tapes: Res<Tapes>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut subs: ResMut<Subtitles>,
	mut cols: ResMut<Colliders>,
	(mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
	mut s: Local<Scare>
) {
	// A new mall (a restart): it can happen again.
	if tapes.is_added() {
		*s = Scare::default();
	}
	if let Some((t, pitch)) = s.at.as_mut() {
		*t += time.delta_secs();
		let t = *t;
		let down = -0.85;
		player.pitch = if t < LOOK {
			*pitch + (down - *pitch) * (t / LOOK)
		} else if t < LOOK + HOLD {
			down
		} else {
			let k = ((t - LOOK - HOLD) / BACK).min(1.0);
			down + (*pitch - down) * (k * k * (3.0 - 2.0 * k))
		};
		if t > LOOK + HOLD + BACK || story.outcome != Outcome::Playing {
			controls.frozen = story.outcome != Outcome::Playing;
			s.at = None;
		}
		return;
	}
	if s.done || story.outcome != Outcome::Playing || controls.frozen || player.hide.is_some() {
		return;
	}
	let p = player.pos;
	for (from, to, f) in RIDES {
		let y0 = f as f32 * LEVEL;
		let d = (to - from).signum();
		let k = (p.x - from) / (to - from);
		let lane = LANES.iter().find(|z| (p.z - **z).abs() < STEP_W);
		let going_up = player.vel.x * d > 0.3;
		if !(0.3..0.62).contains(&k) || lane.is_none() || p.y - y0 < 0.8 || !going_up {
			continue;
		}
		let z = *lane.unwrap();
		const K: usize = 24;
		let run = (to - from) / K as f32;
		// The step in front of you.
		let i = ((k * K as f32) as usize + 1).min(K - 2);
		let (a, b) = (from + run * i as f32, from + run * (i + 1) as f32);
		let h = y0 + LEVEL / K as f32 * (i + 1) as f32;
		let (lo, hi) = (a.min(b), a.max(b));
		// Gone: a pit a hand deep where the tread was.
		for c in cols.0.iter_mut() {
			if (c.min.x - lo).abs() < 0.02 && (c.max.x - hi).abs() < 0.02 && (c.max.y - h).abs() < 0.02 && (c.min.z - (z - STEP_W)).abs() < 0.02 {
				*c = Aabb::new(c.min, Vec3::new(c.max.x, h - 0.28, c.max.z));
			}
		}
		let dark = mats.add(StandardMaterial {
			base_color: Color::srgb(0.01, 0.01, 0.012),
			perceptual_roughness: 1.0,
			..default()
		});
		let steel = mats.add(StandardMaterial {
			base_color: Color::srgb(0.42, 0.42, 0.43),
			metallic: 1.0,
			perceptual_roughness: 0.45,
			..default()
		});
		commands.spawn((
			Mesh3d(meshes.add(Cuboid::new(hi - lo - 0.01, 0.3, STEP_W * 2.0 - 0.01))),
			MeshMaterial3d(dark),
			Transform::from_xyz((lo + hi) * 0.5, h - 0.148, z)
		));
		// The tread, hanging in by one edge.
		commands.spawn((
			Mesh3d(meshes.add(Cuboid::new(hi - lo, 0.012, STEP_W * 2.0 - 0.06))),
			MeshMaterial3d(steel),
			Transform::from_xyz((lo + hi) * 0.5, h - 0.14, z).with_rotation(Quat::from_rotation_x(0.55) * Quat::from_rotation_z(0.35 * d))
		));
		// The shriek of it going.
		commands.spawn((
			AudioPlayer::new(assets.load("audio/sfx/lift_doors_pried.wav")),
			PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(1.2 * settings.effects))
		));
		// The lurch.
		player.step_offset = -0.45;
		player.land_impact = 1.0;
		player.vel = Vec3::ZERO;
		controls.frozen = true;
		subs.say("Whoa-!", 1.6);
		subs.say("...Jesus. This whole place is falling apart.", 3.0);
		subs.say("That was way too close. Watch your step.", 3.0);
		s.done = true;
		s.at = Some((0.0, player.pitch));
		info!("mall: a step gave way under the player");
		return;
	}
}
