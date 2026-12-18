//! The night-shift... well, afternoon-shift security guard.
//!
//! He walks the building on his own along a graph of waypoints (every floor,
//! up and down the stairs), torch in hand. The torch dies every minute or so,
//! and he walks back to the security office for fresh batteries. Loud noises
//! (a window breaking, a camera shutter close by) bring him over to look.
//!
//! He sees in a wide cone (peripheral vision included), much further with his
//! torch on. Stay in his sight for three seconds and he calls the police.

use std::{collections::VecDeque, f32::consts::PI};

use bevy::{pbr::VolumetricLight, prelude::*};

use crate::{
	characters::{Joint, JointKind},
	player::{Player, WorldCamera},
	story::{Detection, Noise, Outcome, Story, DETECT_LIMIT},
	textures::Rng,
	world::{Aabb, Colliders, MapChoice}
};

mod ambush;
pub mod dread;
mod dread_fx;
mod nav;
mod orders;
mod spawn;
mod think;
mod vision;
mod walk;

use ambush::ambush;
use nav::wrap;
pub use nav::NavGraph;
use orders::orders;
pub use orders::{Order, ORDERS};
use spawn::spawn_guard;
use think::think;
use vision::vision;
use walk::walk;

pub struct GuardPlugin;

/// The guard stops dead while the game is paused (the cursor is free), so he
/// can't walk up and take you down behind the pause menu. Not when hosting a game
/// with others in it: they're still playing (and he leaves the paused host be).
fn live(
	controls: Res<crate::Controls>,
	net: Res<crate::net::Net>
) -> bool {
	controls.locked
		|| (crate::net::is_host() && !net.remotes.is_empty())
		|| std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test")
}

impl Plugin for GuardPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<dread_fx::Dread>()
			.add_event::<dread_fx::DreadCue>()
			.add_systems(Startup, dread_fx::setup)
			.add_systems(
				Update,
				(
					dread_fx::sense,
					dread_fx::layers,
					dread_fx::cues,
					dread_fx::figure,
					dread_fx::follow_steps
				)
					.chain()
					.run_if(resource_equals(MapChoice::Abandoned))
			)
			.add_systems(
				PostUpdate,
				(dread_fx::tilt, dread_fx::torch)
					.before(bevy::transform::TransformSystem::TransformPropagate)
					.run_if(resource_equals(MapChoice::Abandoned))
			)
			.add_systems(
				Update,
				(
					spawn_guard,
					(ambush, think, walk, vision)
						.chain()
						.run_if(live)
						.run_if(crate::net::not_client),
					orders.run_if(crate::net::not_client),
					animate
				)
					.run_if(resource_equals(MapChoice::Abandoned))
			);
	}
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
	Patrol,
	/// Standing still, looking around.
	Pause(f32),
	/// Torch is dead: heading back to the office.
	ToOffice,
	/// Swapping the batteries.
	Changing(f32),
	/// Walking to a noise or where he last saw you.
	Investigate,
	/// Searching the spot.
	Search(f32),
	/// You're in sight: he stops and stares.
	Watching,
	/// He's seen you: running you down.
	Chase,
	/// Lunging at you (seconds since).
	Tackle(f32)
}

#[derive(Component)]
pub struct Guard {
	pub pos:         Vec3,
	pub yaw:         f32,
	pub mode:        Mode,
	at:              usize,
	path:            VecDeque<usize>,
	battery:         f32,
	pub light_on:    bool,
	stride:          f32,
	look:            f32,
	last_seen:       Option<Vec3>,
	/// Your velocity when he last saw you (to guess where you ran).
	last_vel:        Vec3,
	lost_for:        f32,
	/// Seconds left of being on edge after an alarm: faster, sharper, searching.
	hunt:            f32,
	/// Dazed after you threw him off: he stands there for this long.
	pub stun:        f32,
	/// Whether he can see you this frame.
	pub sees:        bool,
	sweep:           f32,
	stride_speed:    f32,
	/// Where he (and his torch) are looking: his heading plus the sweep.
	look_yaw:        f32,
	/// Seconds left of keeping to the upper floors (unless something draws him down).
	calm:            f32,
	rng:             Rng,
	/// The ambush after the last file: running you down along your own path.
	pub ambush:      bool,
	/// Mod menu: stood still where he is / sees no one.
	pub held:        bool,
	/// Pinning you in a struggle (struggle.rs moves him): he doesn't walk meanwhile.
	/// Hanging head-first through the lift car's roof hatch (lift/stuck.rs).
	pub hang:        bool,
	pub pinning:     bool,
	pub blind:       bool,
	/// Where you went since (and how fast you were going there).
	trail:           VecDeque<(Vec3, f32)>,
	/// Whether the first time you came up to floor 1 has been dealt with.
	checked_arrival: bool,
	/// Where he's seen or heard you before, and how fresh it is (1 down to 0 over
	/// a few minutes): on his rounds he goes back to look.
	memory:          Vec<(Vec3, f32)>,
	/// Rooms just searched, so a hunt moves on instead of going round in circles.
	searched:        VecDeque<usize>,
	/// After giving up on you: when he'll quietly come back to check, and where.
	recheck:         Option<(f32, Vec3)>
}

impl Guard {
	/// Note a place you were (merging with one he already remembers nearby).
	fn remember(
		&mut self,
		p: Vec3
	) {
		if let Some(m) = self.memory.iter_mut().find(|(q, _)| q.distance(p) < 6.0) {
			m.0 = m.0.lerp(p, 0.3);
			m.1 = 1.0;
		} else {
			if self.memory.len() >= 8 {
				let weakest = self
					.memory
					.iter()
					.enumerate()
					.min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
					.map(|(i, _)| i)
					.unwrap_or(0);
				self.memory.swap_remove(weakest);
			}
			self.memory.push((p, 1.0));
		}
	}
}

#[derive(Component)]
struct GuardTorch;

const WALK: f32 = 1.35;
const HURRY: f32 = 2.4;
/// Flat out after you: slower than your sprint, quicker than your walk.
const RUN: f32 = 5.4;
const EYE: f32 = 1.98;
/// A set of batteries lasts a minute.
const BATTERY: (f32, f32) = (60.0, 60.0);
/// How long he keeps to the upper floors at the start.
const UPSTAIRS_FOR: f32 = 60.0;
/// The ambush: just under your sprint, so stopping (or fumbling a ladder) is fatal.
const AMBUSH_RUN: f32 = 6.3;
const HALF_FOV: f32 = 1.05; // 60 degrees each side: peripheral vision included

/// Walk cycle: hips and shoulders swing in opposition, knees bend on the
/// swing-through, elbows a little; the torch arm stays up.
fn animate(
	guards: Query<&Guard>,
	mut joints: Query<(&Joint, &mut Transform), Without<crate::backrooms::StalkerJoint>>
) {
	let Ok(g) = guards.single() else { return };
	let m = (g.stride_speed / WALK).clamp(0.0, 1.8);
	let s = g.stride;
	for (j, mut t) in &mut joints {
		let p = s + j.phase;
		let a = match j.kind {
			JointKind::Hip => p.sin() * 0.42 * m,
			JointKind::Knee => -((p + 1.3).sin().max(0.0) * 0.85 * m + 0.04),
			JointKind::Shoulder => p.sin() * 0.32 * m,
			JointKind::Elbow => 0.12 + (p.sin() * 0.5 + 0.5) * 0.25 * m,
			JointKind::Held => 0.0
		};
		t.rotation = Quat::from_rotation_x(a) * j.rest;
	}
}
