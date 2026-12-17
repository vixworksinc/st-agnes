//! The original camcorder camera (Settings: Camera style).

use super::{noise::hand_wobble, *};

/// Walking speed the camcorder camera was tuned for.
const CLASSIC_WALK: f32 = 4.2;

pub(super) fn cs_camera(settings: Res<crate::settings::Settings>) -> bool {
	settings.cs_camera
}

#[derive(Default)]
pub(super) struct ClassicHand {
	/// How much of the walking motion is on (eased, so stopping is not a snap).
	amp:        f32,
	t:          f32,
	/// How out of breath you are, 0..1.
	exertion:   f32,
	/// Where in the breath you are (radians), advanced by the current rate each frame.
	breath:     f32,
	/// Landing dip: a damped spring (offset, velocity).
	land:       (f32, f32),
	/// Pitch lag from speeding up / slowing down (offset, velocity).
	lurch:      (f32, f32),
	/// Turn lag: yaw and pitch the view trails behind the mouse by.
	lag:        Vec2,
	last_vel:   Vec3,
	was_ground: bool,
	roll:       f32
}

/// The view as if you were holding the camera: a dip on every footfall and
/// your weight rolling from foot to foot, a hand that never quite holds still,
/// breathing that gets heavier after a sprint, leaning into turns and strafes,
/// a lurch when you set off or pull up, a spring-damped dip on landing, and
/// the picture trailing a touch behind fast mouse moves.
pub(super) fn handheld_classic(
	time: Res<Time>,
	p: Res<Player>,
	controls: Res<Controls>,
	guards: Query<&crate::guard::Guard>,
	mut cam: Query<&mut Transform, With<WorldCamera>>,
	mut s: Local<ClassicHand>
) {
	let Ok(mut t) = cam.single_mut() else { return };
	let dt = time.delta_secs().min(0.05);
	if dt <= 0.0 {
		return;
	}
	s.t += dt;
	let tt = s.t;
	let speed = p.speed;
	let moving = (speed / CLASSIC_WALK).min(1.6);
	let hidden = p.hide.is_some();

	// Exertion: builds while sprinting, eases off slowly.
	let target = if p.sprinting && speed > 1.0 { 1.0 } else { 0.0 };
	s.exertion += (target - s.exertion) * dt * if target > s.exertion { 0.35 } else { 0.12 };
	// Being chased: the hands shake.
	let fear = if guards
		.single()
		.is_ok_and(|g| g.sees && matches!(g.mode, crate::guard::Mode::Chase | crate::guard::Mode::Tackle(_)))
	{
		1.0
	} else {
		0.0
	};

	let (step_y, sway_x, step_roll, step_pitch) = footsteps(&mut s, &p, dt, moving, hidden);

	// ---- the hand -----------------------------------------------------------------
	let shake = 1.0 + moving * 0.8 + s.exertion * 1.2 + fear * 1.6;
	let (hand_yaw, hand_pitch, hand_roll, hand_pos) = hand_wobble(tt, shake);

	let (breath_y, breath_pitch) = breathing(&mut s, dt, fear);

	let right = momentum(&mut s, &p, &controls, dt, hidden);

	landing(&mut s, &p, dt);

	// ---- put it together ------------------------------------------------------------------
	let calm = if hidden { 0.4 } else { 1.0 };
	let pos = Vec3::Y * (step_y + breath_y * calm + s.land.0) + right * sway_x + hand_pos * calm;
	let yaw = hand_yaw * calm - s.lag.x * 0.35;
	let pitch = step_pitch + hand_pitch * calm + breath_pitch + s.lurch.0 - s.lag.y * 0.35 + s.land.0 * 0.4;
	let roll = step_roll + hand_roll * calm + s.roll;
	t.translation += pos;
	t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw + yaw, (p.pitch + pitch).clamp(-1.55, 1.55), roll);
}

/// Footsteps: returns (step_y, sway_x, step_roll, step_pitch).
fn footsteps(
	s: &mut ClassicHand,
	p: &Player,
	dt: f32,
	moving: f32,
	hidden: bool
) -> (f32, f32, f32, f32) {
	// bob_time advances by pi per step (the footstep sounds are on the same clock).
	let ph = p.bob_time;
	let gait = if p.crouching {
		0.55
	} else if p.sprinting {
		1.45
	} else {
		1.0
	};
	let want = if p.on_ground && !hidden { moving.min(1.0) } else { 0.0 };
	s.amp += (want - s.amp) * (dt * 5.0).min(1.0);
	let on = s.amp;
	// A soft dip as the weight lands on each foot and a rise over it: smooth,
	// small, the way a head actually moves (the eyes keep the view steady).
	let lift = ph.sin().powi(2);
	let step_y = (lift - 0.5) * 0.014 * gait * on;
	// Weight shifting foot to foot, barely.
	let sway_x = ph.sin() * 0.006 * gait * on;
	let step_roll = ph.sin() * 0.0025 * gait * on;
	let step_pitch = (0.5 - lift) * 0.0025 * gait * on;
	(step_y, sway_x, step_roll, step_pitch)
}

fn breathing(
	s: &mut ClassicHand,
	dt: f32,
	fear: f32
) -> (f32, f32) {
	let rate = 0.22 + s.exertion * 0.45 + fear * 0.2;
	let depth = 0.006 + s.exertion * 0.016 + fear * 0.005;
	// (Integrated, not time x rate: with the rate changing, that sped up wildly
	// the longer you'd been playing and set the camera shaking.)
	s.breath = (s.breath + dt * rate * std::f32::consts::TAU) % std::f32::consts::TAU;
	let breath = s.breath.sin();
	let breath_y = breath * depth;
	let breath_pitch = breath * depth * 0.35;
	(breath_y, breath_pitch)
}

/// Momentum: lurch, lean into strafes and turns, and the picture trailing the mouse.
/// Returns your right vector.
fn momentum(
	s: &mut ClassicHand,
	p: &Player,
	controls: &Controls,
	dt: f32,
	hidden: bool
) -> Vec3 {
	let (sy, cy) = p.yaw.sin_cos();
	let fwd = Vec3::new(-sy, 0.0, -cy);
	let right = Vec3::new(cy, 0.0, -sy);
	let accel = (p.vel - s.last_vel) / dt;
	s.last_vel = p.vel;
	// Setting off pitches you forward a little, pulling up rocks you back.
	let push = if p.on_ground && !hidden {
		-accel.dot(fwd).clamp(-40.0, 40.0) * 0.00035
	} else {
		0.0
	};
	s.lurch.1 += (push * 60.0 - s.lurch.0 * 90.0 - s.lurch.1 * 14.0) * dt;
	s.lurch.0 += s.lurch.1 * dt;
	// Lean into strafes and turns.
	let strafe = p.vel.dot(right);
	let turn = if controls.locked {
		-p.look_delta.x * controls.sensitivity / dt
	} else {
		0.0
	};
	let want_roll = -strafe * 0.006 + turn.clamp(-6.0, 6.0) * 0.004;
	s.roll += (want_roll - s.roll) * (dt * 6.0).min(1.0);
	// The picture trails fast mouse moves a touch, then catches up.
	let d = if controls.locked {
		-p.look_delta * controls.sensitivity
	} else {
		Vec2::ZERO
	};
	s.lag += d;
	s.lag *= (-dt * 18.0).exp();
	s.lag = s.lag.clamp(Vec2::splat(-0.03), Vec2::splat(0.03));
	right
}

fn landing(
	s: &mut ClassicHand,
	p: &Player,
	dt: f32
) {
	if p.on_ground && !s.was_ground {
		let hit = (-s.last_vel.y).max(0.0);
		let fall = (p.vel.y.min(0.0)).abs().max(hit);
		s.land.1 -= (fall * 0.06).min(0.5) + 0.05;
	}
	s.was_ground = p.on_ground;
	s.land.1 += (-s.land.0 * 160.0 - s.land.1 * 16.0) * dt;
	s.land.0 += s.land.1 * dt;
	s.land.0 = s.land.0.clamp(-0.18, 0.06);
}
