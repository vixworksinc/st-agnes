//! Pure inverse-kinematics maths for the body: a two-bone solver (legs and arms),
//! foot planting on uneven ground, a clamped head look-at and hip height. No ECS.

use bevy::math::{Quat, Vec3};

/// Knee/elbow position for a two-bone limb from `root` to `target`, bending toward
/// `bend`. Returns (middle joint, end effector); the end is pulled in when the
/// target is out of reach, so bone lengths are always kept.
pub fn two_bone(
	root: Vec3,
	target: Vec3,
	a: f32,
	b: f32,
	bend: Vec3
) -> (Vec3, Vec3) {
	let to = target - root;
	let lo = (a - b).abs() + 0.002;
	let d = to.length().clamp(lo.min(a + b - 0.003), (a + b - 0.002).max(0.01));
	let dir = to.normalize_or(Vec3::NEG_Y);
	let end = root + dir * d;
	let x = (a * a - b * b + d * d) / (2.0 * d);
	let h = (a * a - x * x).max(0.0).sqrt();
	let side = (bend - dir * bend.dot(dir)).normalize_or(Vec3::Z);
	(root + dir * x + side * h, end)
}

/// Where a planted foot's ankle goes: on the ground under `want` (found by `ground`,
/// which gives the surface height at a point, or None for no surface), never below
/// it, and lifted by `lift` while stepping. Falls back to `fallback_y` over a void.
pub fn plant_foot(
	want: Vec3,
	ankle_height: f32,
	lift: f32,
	fallback_y: f32,
	ground: &dyn Fn(Vec3) -> Option<f32>
) -> Vec3 {
	let y = ground(want).unwrap_or(fallback_y);
	Vec3::new(want.x, y + ankle_height + lift.max(0.0), want.z)
}

/// Tilts the foot to the slope under it: `ahead` and `behind` ground heights `span`
/// apart give a pitch (radians, nose up positive), clamped to 35 degrees.
pub fn foot_pitch(
	ahead: f32,
	behind: f32,
	span: f32
) -> f32 {
	if span <= 0.0 {
		return 0.0;
	}
	((ahead - behind) / span).atan().clamp(-0.61, 0.61)
}

/// The yaw and pitch (radians) a head turns to look at `target`, limited to
/// `max_yaw`/`max_pitch` from the body's own `body_yaw`. Yaw 0 looks along -Z.
pub fn look_at_clamped(
	head: Vec3,
	target: Vec3,
	body_yaw: f32,
	max_yaw: f32,
	max_pitch: f32
) -> (f32, f32) {
	let d = target - head;
	if d.length_squared() < 1e-8 {
		return (body_yaw, 0.0);
	}
	let yaw = (-d.x).atan2(-d.z);
	let pitch = d.y.atan2(d.x.hypot(d.z));
	let rel = wrap(yaw - body_yaw).clamp(-max_yaw, max_yaw);
	(body_yaw + rel, pitch.clamp(-max_pitch, max_pitch))
}

pub fn wrap(a: f32) -> f32 {
	let t = std::f32::consts::TAU;
	let a = a.rem_euclid(t);
	if a > std::f32::consts::PI {
		a - t
	} else {
		a
	}
}

/// Rotation for a (yaw, pitch) pair.
pub fn look_rotation(
	yaw: f32,
	pitch: f32
) -> Quat {
	Quat::from_euler(bevy::math::EulerRot::YXZ, yaw, pitch, 0.0)
}

/// Hip height above the feet: standing it is a touch under the full leg, crouching
/// folds it down to `crouch_frac` of that. `crouch` is 0..1.
pub fn hip_height(
	thigh: f32,
	shin: f32,
	ankle: f32,
	crouch: f32
) -> f32 {
	let stand = (thigh + shin) * 0.985 + ankle;
	let low = (thigh + shin) * 0.62 + ankle;
	stand + (low - stand) * crouch.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn two_bone_keeps_lengths() {
		let root = Vec3::new(0.0, 1.0, 0.0);
		for t in [
			Vec3::new(0.1, 0.4, 0.2),
			Vec3::new(0.0, 0.0, 0.0),
			Vec3::new(0.3, 0.9, -0.2)
		] {
			let (mid, end) = two_bone(root, t, 0.45, 0.46, Vec3::NEG_Z);
			assert!((root.distance(mid) - 0.45).abs() < 1e-3);
			assert!((mid.distance(end) - 0.46).abs() < 1e-3);
		}
	}

	#[test]
	fn two_bone_out_of_reach_stretches_toward_target() {
		let root = Vec3::ZERO;
		let (_, end) = two_bone(root, Vec3::new(0.0, -5.0, 0.0), 0.4, 0.4, Vec3::Z);
		assert!(end.y < -0.79 && end.y > -0.8);
		assert!(end.x.abs() < 1e-4);
	}

	#[test]
	fn knee_bends_toward_the_hint() {
		let (knee, _) = two_bone(
			Vec3::new(0.0, 1.0, 0.0),
			Vec3::new(0.0, 0.2, 0.1),
			0.45,
			0.46,
			Vec3::NEG_Z
		);
		assert!(knee.z < 0.0);
		let (knee, _) = two_bone(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.2, 0.1), 0.45, 0.46, Vec3::Z);
		assert!(knee.z > 0.0);
	}

	#[test]
	fn degenerate_inputs_stay_finite() {
		let (m, e) = two_bone(Vec3::ZERO, Vec3::ZERO, 0.4, 0.4, Vec3::ZERO);
		assert!(m.is_finite() && e.is_finite());
		let (m, e) = two_bone(Vec3::ZERO, Vec3::X, 0.0, 0.0, Vec3::Y);
		assert!(m.is_finite() && e.is_finite());
	}

	#[test]
	fn foot_plants_on_stairs_and_flat() {
		let step = |p: Vec3| Some(if p.z < 0.0 { 0.3 } else { 0.0 });
		let on_step = plant_foot(Vec3::new(0.1, 5.0, -0.2), 0.045, 0.0, 0.0, &step);
		assert!((on_step.y - 0.345).abs() < 1e-5);
		let below = plant_foot(Vec3::new(0.1, 5.0, 0.2), 0.045, -1.0, 0.0, &step);
		assert!((below.y - 0.045).abs() < 1e-5, "negative lift never sinks the foot");
		let void = plant_foot(Vec3::ZERO, 0.05, 0.0, 2.0, &|_| None);
		assert!((void.y - 2.05).abs() < 1e-5);
	}

	#[test]
	fn foot_pitch_follows_slope_and_clamps() {
		assert_eq!(foot_pitch(0.0, 0.0, 0.2), 0.0);
		assert!(foot_pitch(0.1, 0.0, 0.2) > 0.0);
		assert!(foot_pitch(0.0, 0.1, 0.2) < 0.0);
		assert!(foot_pitch(9.0, 0.0, 0.2) <= 0.61);
		assert_eq!(foot_pitch(1.0, 0.0, 0.0), 0.0);
	}

	#[test]
	fn look_at_is_clamped_to_the_neck() {
		let head = Vec3::new(0.0, 1.7, 0.0);
		let (yaw, pitch) = look_at_clamped(head, Vec3::new(0.0, 1.7, -3.0), 0.0, 1.0, 0.8);
		assert!(yaw.abs() < 1e-5 && pitch.abs() < 1e-5);
		// Directly behind: can only turn as far as the limit.
		let (yaw, _) = look_at_clamped(head, Vec3::new(0.0, 1.7, 3.0), 0.0, 1.2, 0.8);
		assert!((yaw.abs() - 1.2).abs() < 1e-5);
		// Far above: pitch limited.
		let (_, pitch) = look_at_clamped(head, Vec3::new(0.0, 9.0, -0.1), 0.0, 1.0, 0.5);
		assert!((pitch - 0.5).abs() < 1e-5);
		// A target to the left (-X) gives positive yaw (left turn).
		let (yaw, _) = look_at_clamped(head, Vec3::new(-2.0, 1.7, -2.0), 0.0, 1.5, 0.8);
		assert!((yaw - std::f32::consts::FRAC_PI_4).abs() < 1e-4);
		let (y, p) = look_at_clamped(head, head, 0.3, 1.0, 1.0);
		assert_eq!((y, p), (0.3, 0.0));
	}

	#[test]
	fn look_rotation_faces_the_target() {
		let q = look_rotation(0.7, 0.2);
		let f = q * Vec3::NEG_Z;
		let (yaw, pitch) = look_at_clamped(Vec3::ZERO, f, 0.0, 3.0, 1.5);
		assert!((yaw - 0.7).abs() < 1e-4 && (pitch - 0.2).abs() < 1e-4);
	}

	#[test]
	fn wrap_stays_in_pi() {
		for a in [-10.0f32, -3.5, 0.0, 3.5, 7.0, 100.0] {
			let w = wrap(a);
			assert!(w.abs() <= std::f32::consts::PI + 1e-5);
			assert!(
				((w - a) / std::f32::consts::TAU).fract().abs() < 1e-3
					|| ((w - a) / std::f32::consts::TAU).fract().abs() > 0.999
			);
		}
	}

	#[test]
	fn hips_follow_leg_length_and_crouch() {
		let tall = hip_height(0.5, 0.5, 0.05, 0.0);
		let short = hip_height(0.4, 0.4, 0.05, 0.0);
		assert!(tall > short);
		assert!(hip_height(0.45, 0.46, 0.05, 1.0) < hip_height(0.45, 0.46, 0.05, 0.0));
		assert!(hip_height(0.45, 0.46, 0.05, 0.0) < 0.45 + 0.46 + 0.06);
		assert_eq!(hip_height(0.4, 0.4, 0.0, 5.0), hip_height(0.4, 0.4, 0.0, 1.0));
	}
}
