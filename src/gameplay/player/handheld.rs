//! The camcorder-style handheld camera: bob, hand shake, breathing, lean and landing.

use super::{noise::hand_wobble, *};

#[derive(Default)]
pub(super) struct HandState {
	/// How much of the walking motion is on (eased, so stopping is not a snap).
	amp:        f32,
	t:          f32,
	/// How out of breath you are, 0..1.
	exertion:   f32,
	/// Where in the breath you are (radians), advanced by the current rate each frame.
	breath:     f32,
	/// Landing jolt: (intensity, time), a decaying bounce.
	land:       (f32, f32),
	/// Motion bob: its clock, how much of it is on, and the smoothed sideways key.
	bob_t:      f32,
	bob_w:      f32,
	wish_x:     f32,
	/// How much of the idle breath is on.
	breath_w:   f32,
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
pub(super) fn handheld(
	time: Res<Time>,
	p: Res<Player>,
	controls: Res<Controls>,
	guards: Query<&crate::guard::Guard>,
	mut cam: Query<&mut Transform, With<WorldCamera>>,
	mut s: Local<HandState>
) {
	let Ok(mut t) = cam.single_mut() else { return };
	let dt = time.delta_secs().min(0.05);
	if dt <= 0.0 {
		return;
	}
	s.t += dt;
	let tt = s.t;
	let speed = p.speed;
	let moving = (speed / WALK_SPEED).min(1.6);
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

	let (step_y, sway_x, step_pitch, step_roll) = motion_bob(&mut s, &p, dt, speed, hidden);

	// ---- the hand -----------------------------------------------------------------
	let shake = 1.0 + moving * 0.8 + s.exertion * 1.2 + fear * 1.6;
	let (hand_yaw, hand_pitch, hand_roll, hand_pos) = hand_wobble(tt, shake);

	let (breath_y, breath_x, breath_pitch, breath_yaw, breath_roll) = breathing(&mut s, &p, dt, speed, fear);

	let (prev_vy, right) = momentum(&mut s, &p, &controls, dt, hidden);

	let (land_y, land_pitch) = landing(&mut s, &p, dt, prev_vy);

	// ---- put it together ------------------------------------------------------------------
	let calm = if hidden { 0.4 } else { 1.0 };
	let pos = Vec3::Y * (step_y + breath_y * calm + land_y) + right * (sway_x + breath_x * calm) + hand_pos * calm;
	let yaw = hand_yaw * calm - s.lag.x * 0.35 + breath_yaw;
	let pitch = step_pitch + hand_pitch * calm + breath_pitch + s.lurch.0 - s.lag.y * 0.35 + land_pitch;
	let roll = step_roll + hand_roll * calm + s.roll + breath_roll;
	t.translation += pos;
	t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw + yaw, (p.pitch + pitch).clamp(-1.55, 1.55), roll);
}

/// Motion bob (the reference controller's): returns (step_y, sway_x, step_pitch, step_roll).
fn motion_bob(
	s: &mut HandState,
	p: &Player,
	dt: f32,
	speed: f32,
	hidden: bool
) -> (f32, f32, f32, f32) {
	// A figure-eight: up and down twice a stride, side to side once, tilting with it,
	// faster and bigger sprinting, bigger crouched, leaning toward the way you strafe.
	let walking = p.on_ground && !hidden && (speed > 0.15 || p.wish != Vec2::ZERO);
	s.bob_w += ((walking as i32 as f32) - s.bob_w) * (1.0 - (-6.0 * dt).exp());
	let (f0, y0, x0, f1, y1, x1) = if p.crouching {
		(6.0, 0.0054, 0.0027, 7.471, 0.0108, 0.0054)
	} else {
		(6.0, 0.004, 0.002, 7.471, 0.008, 0.004)
	};
	let sp = p.sprint;
	let (freq, amp_y, amp_x) = (f0 + (f1 - f0) * sp, y0 + (y1 - y0) * sp, x0 + (x1 - x0) * sp);
	let ratio = speed / WALK_SPEED;
	let factor = if speed > 0.15 {
		ratio.clamp(0.3, 1.3)
	} else {
		speed / 0.15 * 0.3
	};
	s.bob_t += freq * dt * factor;
	let wish = if p.wish.length_squared() > 1.0 {
		p.wish.normalize()
	} else {
		p.wish
	};
	s.wish_x += (wish.x - s.wish_x) * (1.0 - (-12.0 * dt).exp());
	let scale = s.bob_w * ratio.clamp(0.0, 1.0);
	let step_y = (s.bob_t * 2.0).sin() * amp_y * scale;
	let sway_x = ((s.bob_t).cos() * amp_x + s.wish_x * amp_x * 0.5) * scale;
	let step_pitch = ((s.bob_t * 2.0).sin() * amp_y * 1.5 * 100.0).to_radians() * scale;
	let step_roll = ((s.bob_t).cos() * amp_x * 100.0 - s.wish_x * amp_x * 4.5 * 100.0).to_radians() * scale;
	(step_y, sway_x, step_pitch, step_roll)
}

/// Breathing (the reference's idle breath, deeper when winded or scared).
fn breathing(
	s: &mut HandState,
	p: &Player,
	dt: f32,
	speed: f32,
	fear: f32
) -> (f32, f32, f32, f32, f32) {
	let still = p.on_ground && speed <= 0.15 && p.vel.y.abs() < 0.1;
	let rate_b = if still { 4.0 } else { 5.0 };
	s.breath_w += ((still as i32 as f32) - s.breath_w) * (1.0 - (-rate_b * dt).exp());
	let deep = 1.0 + s.exertion * 2.5 + fear * 1.5;
	s.breath = (s.breath + dt * 1.5 * (1.0 + s.exertion * 0.8 + fear * 0.5)) % (std::f32::consts::TAU * 2.0);
	let bw = s.breath_w.max(s.exertion * 0.6) * deep;
	let breath_y = s.breath.sin() * 0.013 * bw;
	let breath_x = (s.breath * 0.5).cos() * 0.011 * bw;
	let breath_pitch = (s.breath.sin() * 0.04 * bw).to_radians();
	let breath_yaw = ((s.breath * 0.5).cos() * 0.03 * bw).to_radians();
	let breath_roll = ((s.breath * 0.5).sin() * 0.05 * bw).to_radians();
	(breath_y, breath_x, breath_pitch, breath_yaw, breath_roll)
}

/// Momentum: lurch, lean into strafes and turns, and the picture trailing the mouse.
/// Returns (the vertical speed of last frame, your right vector).
fn momentum(
	s: &mut HandState,
	p: &Player,
	controls: &Controls,
	dt: f32,
	hidden: bool
) -> (f32, Vec3) {
	let (sy, cy) = p.yaw.sin_cos();
	let fwd = Vec3::new(-sy, 0.0, -cy);
	let right = Vec3::new(cy, 0.0, -sy);
	let accel = (p.vel - s.last_vel) / dt;
	let prev_vy = s.last_vel.y;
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
	// Strafe roll, Source style: proportional to sideways speed, capped.
	const ROLL_SPEED: f32 = 300.0;
	const ROLL_ANGLE: f32 = 37.2;
	let side = (strafe.abs() * ROLL_ANGLE / ROLL_SPEED).min(ROLL_ANGLE);
	let want_roll = -(side * strafe.signum()).to_radians() + turn.clamp(-6.0, 6.0) * 0.004;
	s.roll += (want_roll - s.roll) * (dt * ROLL_SPEED / 50.0).min(1.0);
	// The picture trails fast mouse moves a touch, then catches up.
	let d = if controls.locked {
		-p.look_delta * controls.sensitivity
	} else {
		Vec2::ZERO
	};
	s.lag += d;
	s.lag *= (-dt * 18.0).exp();
	s.lag = s.lag.clamp(Vec2::splat(-0.03), Vec2::splat(0.03));
	(prev_vy, right)
}

/// Landing: a jolt that bounces out, harder the faster you came down.
fn landing(
	s: &mut HandState,
	p: &Player,
	dt: f32,
	prev_vy: f32
) -> (f32, f32) {
	// A jolt that bounces out: harder the faster you came down.
	if p.on_ground && !s.was_ground {
		let impact = -prev_vy;
		if impact > 1.5 {
			s.land = ((impact * 0.015).clamp(0.0, 0.25), 0.0);
		}
	}
	s.was_ground = p.on_ground;
	let (mut land_y, mut land_pitch) = (0.0, 0.0);
	if s.land.0 > 0.001 {
		s.land.1 += dt * 9.0;
		let decay = (-s.land.1).exp();
		let wave = -(s.land.1 * 2.0).sin() * s.land.0 * decay;
		land_y = wave;
		land_pitch = (wave * 0.5 * 10.0).to_radians();
		if decay < 0.01 {
			s.land.0 = 0.0;
		}
	}
	(land_y, land_pitch)
}
