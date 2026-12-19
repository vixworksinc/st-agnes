//! First-person player: feet position + yaw/pitch, axis-aligned box collision
//! against the world's colliders, with step-up for stairs and ramps.

use bevy::{post_process::dof::DepthOfField, post_process::dof::DepthOfFieldMode, anti_alias::taa::TemporalAntiAliasing, input::mouse::AccumulatedMouseMotion, pbr::ScreenSpaceAmbientOcclusion, pbr::ScreenSpaceAmbientOcclusionQualityLevel, light::ShadowFilteringMethod, prelude::*, camera::PerspectiveProjection};

use crate::{
	world::{Aabb, Colliders, Ladders},
	Controls
};

// Counter-Strike style movement (Source rules, in metres): ground friction with a stop
// speed, acceleration toward the wished speed, air acceleration capped so you can
// strafe and redirect but not gain speed in a straight line, bunny-hops kept in check
// on landing, a sprint that ramps up, ducking that takes a moment on the ground and is
// instant in the air (crouch-jumps), and edge friction so you don't slide off ledges.
/// Ground speed walking; sprinting and ducking scale it.
const WALK_SPEED: f32 = 5.4187;
const GROUND_ACCEL: f32 = 10.0;
const GROUND_FRICTION: f32 = 5.0;
const STOP_SPEED: f32 = 2.54;
const AIR_MAX_SPEED: f32 = 0.762;
const AIR_ACCEL: f32 = 10.0;
const GRAVITY: f32 = 20.32;
const MAX_FALL: f32 = 250.0;
const JUMP_SPEED: f32 = 6.81;
const CROUCH_JUMP: f32 = 0.871;
/// You can still jump this long after walking off an edge.
const COYOTE: f32 = 5.0 / 64.0;
const SPRINT_FWD: f32 = 1.4335;
const SPRINT_BACK: f32 = 1.2437;
const CROUCH_SPRINT_FWD: f32 = 0.6541;
const CROUCH_SPRINT_BACK: f32 = 0.5576;
const SPRINT_UP: f32 = 0.2;
const SPRINT_DOWN: f32 = 0.15;
const DUCK_MULT: f32 = 0.433;
const DUCK_TIME: f32 = 0.2;
const EDGE_FRICTION: f32 = 50.0;
const EDGE_LOOK: (f32, f32, f32) = (0.03, 0.30, 1.5);
const EDGE_DOWN: f32 = 0.45;
const RADIUS: f32 = 0.3;
const STAND_HEIGHT: f32 = 1.75;
const CROUCH_HEIGHT: f32 = 1.1;
const EYE_BELOW_TOP: f32 = 0.12;
const STEP_HEIGHT: f32 = 0.45;
const LADDER_SPEED: f32 = 1.6;
pub const SPAWN: Vec3 = Vec3::new(0.0, 0.0, 8.0);
pub const FOV_DEGREES: f32 = 75.0;

mod camera;
mod classic;
mod collide;
mod handheld;
mod movement;
mod noise;

pub use camera::spawn_camera;
use camera::{autofocus, third_person, tp_shot};
use classic::{cs_camera, handheld_classic};
pub use collide::WORLD_LIMIT;
use handheld::handheld;
pub use movement::movement;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Player>()
			.add_systems(Startup, spawn_camera)
			.add_systems(Update, movement::fall_hint)
			.add_systems(
				Update,
				(
					look,
					movement,
					(handheld.run_if(cs_camera), handheld_classic.run_if(not(cs_camera))),
					third_person
				)
					.chain()
			)
			.add_systems(Update, tp_shot.run_if(|| std::env::args().any(|a| a == "--tp-shot")))
			.add_systems(
				PostUpdate,
				autofocus.after(bevy::transform::TransformSystems::Propagate)
			);
	}
}

/// The camera that sees the world (render layer 0).
#[derive(Component)]
pub struct WorldCamera;

#[derive(Resource)]
pub struct Player {
	pub pos:          Vec3, // feet
	pub vel:          Vec3,
	pub yaw:          f32,
	pub pitch:        f32,
	pub height:       f32,
	pub on_ground:    bool,
	pub crouching:    bool,
	pub sprinting:    bool,
	/// 0..1, set on a hard landing; the viewmodel reads and decays it.
	pub land_impact:  f32,
	/// Horizontal speed, for head and hand bob.
	pub speed:        f32,
	pub bob_time:     f32,
	/// This frame's mouse movement, for hand sway.
	pub look_delta:   Vec2,
	pub spawn:        Vec3,
	pub spawn_yaw:    f32,
	/// Tucked into a vent: no moving, the view from inside the duct.
	pub hide:         Option<Hide>,
	/// Strapped into the van (`journey`).
	pub seat:         Option<Seat>,
	/// 0..1: how far into a sprint (it ramps up and down).
	pub sprint:       f32,
	/// 0..1: how far down into a crouch.
	pub duck:         f32,
	/// Seconds since last on the ground.
	pub air_time:     f32,
	/// Jumped since last on the ground (no coyote jump after a jump).
	pub jumped:       bool,
	/// Camera offset that smooths out stair steps.
	pub step_offset:  f32,
	/// Over-the-shoulder view (F5).
	pub third_person: bool,
	/// This frame's movement keys (x strafe, y forward), for the camera bob.
	pub wish:         Vec2
}

/// Where your eyes are in the van, and how it's standing.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
	pub eye:  Vec3,
	pub turn: Quat,
	pub yaw:  f32
}

#[derive(Clone, Copy, Debug)]
pub struct Hide {
	pub vent: usize,
	pub eye:  Vec3,
	pub yaw:  f32,
	/// The guard watched you crawl in.
	pub seen: bool
}

impl Player {
	/// Put the player at a map's start point, facing `yaw` (0 = toward -Z).
	pub fn set_spawn(
		&mut self,
		pos: Vec3,
		yaw: f32
	) {
		self.spawn = pos;
		self.spawn_yaw = yaw;
		self.pos = pos;
		self.yaw = yaw;
		self.vel = Vec3::ZERO;
	}
}

impl Default for Player {
	fn default() -> Self {
		Self {
			pos:          SPAWN,
			vel:          Vec3::ZERO,
			yaw:          0.0,
			pitch:        0.0,
			height:       STAND_HEIGHT,
			on_ground:    false,
			crouching:    false,
			sprinting:    false,
			land_impact:  0.0,
			speed:        0.0,
			bob_time:     0.0,
			look_delta:   Vec2::ZERO,
			spawn:        SPAWN,
			spawn_yaw:    0.0,
			hide:         None,
			seat:         None,
			sprint:       0.0,
			duck:         0.0,
			air_time:     0.0,
			jumped:       false,
			step_offset:  0.0,
			third_person: false,
			wish:         Vec2::ZERO
		}
	}
}
pub fn look(
	time: Res<Time>,
	motion: Res<AccumulatedMouseMotion>,
	controls: Res<Controls>,
	mut p: ResMut<Player>
) {
	if !controls.locked || controls.frozen {
		p.look_delta = Vec2::ZERO;
		return;
	}
	let d = motion.delta;
	p.look_delta = d;
	p.yaw -= d.x * controls.sensitivity;
	p.pitch -= d.y * controls.sensitivity;
	let lim = std::f32::consts::FRAC_PI_2 - 0.01;
	p.pitch = p.pitch.clamp(-lim, lim);
	if let Some(s) = p.seat {
		// (As far round as a neck goes.)
		p.yaw = s.yaw + (p.yaw - s.yaw).clamp(-2.5, 2.5);
		p.pitch = p.pitch.clamp(-1.1, 0.9);
	}
	if let Some(h) = p.hide {
		// Inside the duct: you can only look out, not round.
		let off = (p.yaw - h.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
		p.yaw = h.yaw + off.clamp(-0.55, 0.55);
		p.pitch = p.pitch.clamp(-0.35, 0.3);
	}
	if let Some(yaw) = controls.gaze {
		// Turned to it quickly, and then no looking away.
		let off = (p.yaw - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
		let over = (off.abs() - 0.45).max(0.0) * (-time.delta_secs().min(0.05) * 7.0).exp();
		p.yaw = yaw + off.clamp(-0.45, 0.45) + over * off.signum();
		p.pitch = p.pitch.clamp(-0.35, 0.25);
	}
}
