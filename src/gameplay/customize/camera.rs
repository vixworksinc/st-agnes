//! The customizer's camera: which part of the body each control looks at, how close
//! and how wide, and the critically damped easing that moves the camera there.
//! Pure maths (plus a ray test for clicking a body part); no ECS.

use bevy::math::{Quat, Vec3};

/// A part of the body the camera can frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Focus {
	Full,
	Head,
	Eyes,
	Nose,
	Mouth,
	Ears,
	Hair,
	Torso,
	Hands,
	Legs,
	Feet,
	Back
}

/// Where the camera wants to be: the point looked at, how far, and the vertical FOV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
	pub target:   Vec3,
	pub distance: f32,
	pub fov:      f32
}

/// The camera shot for a focus on a body `scale` times the 1.75 m standard.
/// The figure stands with its feet at the origin, facing -Z.
pub fn shot_for(
	focus: Focus,
	scale: f32
) -> Shot {
	let s = scale.clamp(0.5, 2.0);
	let (y, dist, fov) = match focus {
		Focus::Full => (0.9, 4.3, 38.0),
		Focus::Head | Focus::Hair => (1.66, 1.05, 30.0),
		Focus::Eyes => (1.69, 0.62, 28.0),
		Focus::Nose => (1.64, 0.55, 28.0),
		Focus::Mouth => (1.59, 0.58, 28.0),
		Focus::Ears => (1.67, 0.8, 28.0),
		Focus::Torso => (1.25, 2.1, 34.0),
		Focus::Hands => (0.95, 1.2, 30.0),
		Focus::Legs => (0.55, 2.4, 34.0),
		Focus::Feet => (0.12, 1.3, 32.0),
		Focus::Back => (1.2, 2.3, 34.0)
	};
	Shot {
		target: Vec3::new(0.0, y * s, 0.0),
		distance: dist * s.max(0.8),
		fov
	}
}

/// Where the joints of the posed figure are, for aiming at the real thing.
#[derive(Clone, Copy, Debug)]
pub struct Joints {
	pub head:  Vec3,
	pub chest: Vec3,
	pub hips:  Vec3,
	pub hands: [Vec3; 2],
	pub feet:  [Vec3; 2]
}

/// The point to look at for a focus on this posed figure; `scale` sizes the small
/// offsets (eyes above the head's centre, the nose in front of it).
pub fn anchor_for(
	focus: Focus,
	j: &Joints,
	scale: f32
) -> Vec3 {
	let s = scale.clamp(0.5, 2.0);
	let hands = (j.hands[0] + j.hands[1]) * 0.5;
	let feet = (j.feet[0] + j.feet[1]) * 0.5;
	match focus {
		Focus::Full => (j.head + feet) * 0.5,
		Focus::Head => j.head,
		Focus::Hair => j.head + Vec3::Y * 0.05 * s,
		Focus::Eyes => j.head + Vec3::Y * 0.012 * s,
		Focus::Nose => j.head - Vec3::Y * 0.015 * s,
		Focus::Mouth => j.head - Vec3::Y * 0.045 * s,
		Focus::Ears => j.head,
		Focus::Torso | Focus::Back => (j.chest + j.hips) * 0.5 + Vec3::Y * 0.1 * s,
		Focus::Hands => hands,
		Focus::Legs => (j.hips + feet) * 0.5,
		Focus::Feet => feet + Vec3::Y * 0.05 * s
	}
}

/// Yaw offset (radians) a focus prefers: the back view turns round.
pub fn preferred_yaw(focus: Focus) -> Option<f32> {
	match focus {
		Focus::Back => Some(std::f32::consts::PI),
		Focus::Full | Focus::Torso | Focus::Legs => None,
		_ => Some(0.0)
	}
}

/// Unity-style critically damped smoothing of `current` toward `goal`; `vel` carries
/// between calls. Settles without overshoot in about `smooth_time` seconds.
pub fn damp(
	current: f32,
	goal: f32,
	vel: &mut f32,
	smooth_time: f32,
	dt: f32
) -> f32 {
	let st = smooth_time.max(1e-4);
	let w = 2.0 / st;
	let x = w * dt;
	let e = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
	let change = current - goal;
	let temp = (*vel + w * change) * dt;
	*vel = (*vel - w * temp) * e;
	let mut out = goal + (change + temp) * e;
	// Never overshoot the goal.
	if (current < goal && out > goal) || (current > goal && out < goal) {
		out = goal;
		*vel = 0.0;
	}
	out
}

pub fn damp_vec(
	current: Vec3,
	goal: Vec3,
	vel: &mut Vec3,
	smooth_time: f32,
	dt: f32
) -> Vec3 {
	Vec3::new(
		damp(current.x, goal.x, &mut vel.x, smooth_time, dt),
		damp(current.y, goal.y, &mut vel.y, smooth_time, dt),
		damp(current.z, goal.z, &mut vel.z, smooth_time, dt)
	)
}

pub const PITCH_LIMIT: (f32, f32) = (-0.5, 0.9);
pub const ZOOM_LIMIT: (f32, f32) = (0.55, 1.7);
pub const IDLE_SPIN: f32 = 0.35;
/// Seconds without input before the turntable starts again.
pub const IDLE_AFTER: f32 = 3.0;

/// The orbiting camera: eased toward its shot, plus the user's orbit and zoom.
#[derive(Clone, Copy, Debug)]
pub struct Rig {
	pub target:   Vec3,
	pub distance: f32,
	pub fov:      f32,
	pub yaw:      f32,
	pub pitch:    f32,
	/// The user's scroll zoom, a multiple of the shot's distance.
	pub zoom:     f32,
	pub idle:     f32,
	v_target:     Vec3,
	v_dist:       f32,
	v_fov:        f32,
	v_yaw:        f32
}

impl Default for Rig {
	fn default() -> Self {
		let s = shot_for(Focus::Full, 1.0);
		Rig {
			target:   s.target,
			distance: s.distance,
			fov:      s.fov,
			yaw:      0.4,
			pitch:    0.05,
			zoom:     1.0,
			idle:     0.0,
			v_target: Vec3::ZERO,
			v_dist:   0.0,
			v_fov:    0.0,
			v_yaw:    0.0
		}
	}
}

impl Rig {
	/// Advance by `dt`, easing toward `shot`. `pref_yaw` is a facing to settle on
	/// when idle (instead of spinning), or None to keep turning.
	pub fn update(
		&mut self,
		shot: Shot,
		pref_yaw: Option<f32>,
		dt: f32
	) {
		let dt = dt.clamp(0.0, 0.1);
		self.target = damp_vec(self.target, shot.target, &mut self.v_target, 0.28, dt);
		self.distance = damp(self.distance, shot.distance, &mut self.v_dist, 0.3, dt);
		self.fov = damp(self.fov, shot.fov, &mut self.v_fov, 0.3, dt);
		self.idle += dt;
		if self.idle > IDLE_AFTER {
			match pref_yaw {
				// Ease to face the focused part, then hold.
				Some(p) => {
					let goal = self.yaw + crate::customize::ik::wrap(p - self.yaw);
					self.yaw = damp(self.yaw, goal, &mut self.v_yaw, 0.45, dt);
				}
				None => self.yaw += IDLE_SPIN * dt
			}
		}
		self.zoom = self.zoom.clamp(ZOOM_LIMIT.0, ZOOM_LIMIT.1);
	}

	/// Mouse-drag orbit by `(dx, dy)` radians; clamps the pitch.
	pub fn orbit(
		&mut self,
		dx: f32,
		dy: f32
	) {
		self.yaw += dx;
		self.pitch = (self.pitch + dy).clamp(PITCH_LIMIT.0, PITCH_LIMIT.1);
		self.idle = 0.0;
	}

	/// Scroll zoom: positive `steps` zoom in.
	pub fn scroll(
		&mut self,
		steps: f32
	) {
		self.zoom = (self.zoom * (1.0 - 0.1 * steps)).clamp(ZOOM_LIMIT.0, ZOOM_LIMIT.1);
		self.idle = 0.0;
	}

	/// Eye position and rotation looking at the target.
	pub fn eye(&self) -> (Vec3, Quat) {
		let rot = Quat::from_euler(
			bevy::math::EulerRot::YXZ,
			self.yaw + std::f32::consts::PI,
			-self.pitch,
			0.0
		);
		// The figure faces -Z: a camera at yaw 0 sits in front of it, at -Z looking back.
		let back = rot * Vec3::Z;
		let eye = self.target + back * self.distance * self.zoom;
		(eye, rot)
	}
}

/// A sphere on the body that can be clicked.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
	pub centre: Vec3,
	pub radius: f32,
	pub focus:  Focus
}

/// The nearest region along a ray, if any.
pub fn pick(
	origin: Vec3,
	dir: Vec3,
	regions: &[Hit]
) -> Option<Focus> {
	let dir = dir.normalize_or_zero();
	regions
		.iter()
		.filter_map(|h| {
			let oc = origin - h.centre;
			let b = oc.dot(dir);
			let c = oc.length_squared() - h.radius * h.radius;
			let disc = b * b - c;
			(disc >= 0.0)
				.then(|| -b - disc.sqrt())
				.filter(|t| *t > 0.0)
				.map(|t| (t, h.focus))
		})
		.min_by(|a, b| a.0.total_cmp(&b.0))
		.map(|(_, f)| f)
}

/// Clickable regions for a standing body of `scale`.
pub fn regions(scale: f32) -> Vec<Hit> {
	let s = scale;
	let h = |y: f32, x: f32, r: f32, focus| Hit {
		centre: Vec3::new(x * s, y * s, 0.0),
		radius: r * s,
		focus
	};
	vec![
		h(1.66, 0.0, 0.13, Focus::Head),
		h(1.28, 0.0, 0.2, Focus::Torso),
		h(1.0, 0.0, 0.17, Focus::Torso),
		h(0.95, 0.26, 0.1, Focus::Hands),
		h(0.95, -0.26, 0.1, Focus::Hands),
		h(1.1, 0.24, 0.12, Focus::Torso),
		h(1.1, -0.24, 0.12, Focus::Torso),
		h(0.7, 0.1, 0.16, Focus::Legs),
		h(0.7, -0.1, 0.16, Focus::Legs),
		h(0.35, 0.1, 0.14, Focus::Legs),
		h(0.35, -0.1, 0.14, Focus::Legs),
		h(0.07, 0.1, 0.12, Focus::Feet),
		h(0.07, -0.1, 0.12, Focus::Feet),
	]
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn closer_shots_for_smaller_parts() {
		let full = shot_for(Focus::Full, 1.0);
		let head = shot_for(Focus::Head, 1.0);
		let nose = shot_for(Focus::Nose, 1.0);
		assert!(nose.distance < head.distance && head.distance < full.distance);
		assert!(head.target.y > full.target.y);
		assert!(shot_for(Focus::Feet, 1.0).target.y < full.target.y);
		assert!(nose.fov <= full.fov);
	}

	#[test]
	fn shots_scale_with_the_body() {
		let a = shot_for(Focus::Head, 1.0);
		let b = shot_for(Focus::Head, 1.15);
		assert!(b.target.y > a.target.y && b.distance > a.distance);
		let silly = shot_for(Focus::Head, 99.0);
		assert!(silly.target.is_finite() && silly.distance < 10.0);
	}

	#[test]
	fn anchors_follow_the_joints() {
		let j = Joints {
			head:  Vec3::new(0.0, 1.65, 0.0),
			chest: Vec3::new(0.0, 1.3, 0.0),
			hips:  Vec3::new(0.0, 0.95, 0.0),
			hands: [Vec3::new(-0.3, 0.9, 0.0), Vec3::new(0.3, 1.3, -0.3)],
			feet:  [Vec3::new(-0.1, 0.05, 0.0), Vec3::new(0.1, 0.05, 0.0)]
		};
		assert_eq!(anchor_for(Focus::Head, &j, 1.0), j.head);
		assert!(anchor_for(Focus::Nose, &j, 1.0).y < j.head.y);
		assert!(anchor_for(Focus::Hair, &j, 1.0).y > j.head.y);
		assert!(anchor_for(Focus::Hands, &j, 1.0).distance(Vec3::new(0.0, 1.1, -0.15)) < 1e-5);
		assert!(anchor_for(Focus::Feet, &j, 1.0).y < 0.2);
		let legs = anchor_for(Focus::Legs, &j, 1.0);
		assert!(legs.y > 0.3 && legs.y < 0.7);
		let full = anchor_for(Focus::Full, &j, 1.0);
		assert!(full.y > 0.7 && full.y < 1.1);
		assert!(anchor_for(Focus::Torso, &j, 99.0).is_finite());
	}

	#[test]
	fn damping_converges_without_overshoot() {
		let (mut x, mut v) = (0.0f32, 0.0f32);
		let mut prev = x;
		for _ in 0..240 {
			x = damp(x, 1.0, &mut v, 0.3, 1.0 / 60.0);
			assert!(x <= 1.0 + 1e-6 && x >= prev - 1e-6, "monotone, no overshoot");
			prev = x;
		}
		assert!((x - 1.0).abs() < 1e-3);
	}

	#[test]
	fn damping_is_frame_rate_tolerant() {
		let run = |dt: f32| {
			let (mut x, mut v) = (0.0f32, 0.0f32);
			for _ in 0..(0.6 / dt) as usize {
				x = damp(x, 1.0, &mut v, 0.3, dt);
			}
			x
		};
		assert!((run(1.0 / 30.0) - run(1.0 / 144.0)).abs() < 0.08);
		let (mut x, mut v) = (0.0, 0.0);
		assert_eq!(damp(x, 0.0, &mut v, 0.3, 0.0), 0.0);
		x = damp(1.0, 1.0, &mut v, 0.0, 0.016);
		assert!(x.is_finite());
	}

	#[test]
	fn rig_eases_to_the_shot_and_clamps_input() {
		let mut rig = Rig::default();
		let goal = shot_for(Focus::Nose, 1.0);
		for _ in 0..180 {
			rig.update(goal, Some(0.0), 1.0 / 60.0);
		}
		assert!(rig.target.distance(goal.target) < 0.01);
		assert!((rig.distance - goal.distance).abs() < 0.01);
		rig.orbit(0.2, 99.0);
		assert_eq!(rig.pitch, PITCH_LIMIT.1);
		rig.orbit(0.0, -99.0);
		assert_eq!(rig.pitch, PITCH_LIMIT.0);
		for _ in 0..100 {
			rig.scroll(5.0);
		}
		assert_eq!(rig.zoom, ZOOM_LIMIT.0);
		for _ in 0..100 {
			rig.scroll(-5.0);
		}
		assert_eq!(rig.zoom, ZOOM_LIMIT.1);
	}

	#[test]
	fn idle_turntable_spins_only_when_idle() {
		let mut rig = Rig::default();
		let shot = shot_for(Focus::Full, 1.0);
		let y0 = rig.yaw;
		rig.update(shot, None, 1.0);
		assert_eq!(rig.yaw, y0, "just touched: no spin yet");
		for _ in 0..200 {
			rig.update(shot, None, 0.05);
		}
		assert!(rig.yaw > y0 + 1.0);
		rig.orbit(0.1, 0.0);
		let y = rig.yaw;
		rig.update(shot, None, 0.05);
		assert_eq!(rig.yaw, y);
	}

	#[test]
	fn idle_settles_on_the_preferred_facing() {
		let mut rig = Rig::default();
		rig.yaw = 5.0;
		let shot = shot_for(Focus::Head, 1.0);
		for _ in 0..400 {
			rig.update(shot, Some(0.0), 0.05);
		}
		assert!(ik_wrap(rig.yaw).abs() < 0.02);
	}

	fn ik_wrap(a: f32) -> f32 {
		crate::customize::ik::wrap(a)
	}

	#[test]
	fn camera_looks_at_the_target_from_the_front() {
		let rig = Rig::default();
		let (eye, rot) = rig.eye();
		let fwd = rot * Vec3::NEG_Z;
		let to_target = (rig.target - eye).normalize();
		assert!(fwd.dot(to_target) > 0.99, "{fwd} vs {to_target}");
		let mut r2 = rig;
		r2.yaw = 0.0;
		r2.pitch = 0.0;
		assert!(r2.eye().0.z < 0.0, "yaw 0 is in front of a figure facing -Z");
	}

	#[test]
	fn clicking_picks_the_nearest_region() {
		let r = regions(1.0);
		let from_front = Vec3::new(0.0, 1.66, 4.0);
		assert_eq!(pick(from_front, Vec3::NEG_Z, &r), Some(Focus::Head));
		assert_eq!(pick(Vec3::new(0.1, 0.07, 4.0), Vec3::NEG_Z, &r), Some(Focus::Feet));
		assert_eq!(pick(Vec3::new(0.26, 0.95, 4.0), Vec3::NEG_Z, &r), Some(Focus::Hands));
		assert_eq!(pick(Vec3::new(3.0, 1.0, 4.0), Vec3::NEG_Z, &r), None);
		assert_eq!(pick(from_front, Vec3::ZERO, &r), None);
	}
}
