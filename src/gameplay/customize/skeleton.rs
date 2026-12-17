//! The skeleton's measurements: bone lengths, widths and head shape worked out from
//! an `Appearance`. The posing code (`body::solve`) reads these instead of constants;
//! `Dims::default()` is the original 1.75 m body.

use bevy::math::Vec3;

use super::{ik, schema::*};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
	/// Overall scale against the 1.75 m standard.
	pub scale:         f32,
	pub thigh:         f32,
	pub shin:          f32,
	pub upper_arm:     f32,
	pub forearm:       f32,
	pub hip_half:      f32,
	pub shoulder_half: f32,
	/// Capsule radii.
	pub thigh_r:       f32,
	pub shin_r:        f32,
	pub upper_arm_r:   f32,
	pub forearm_r:     f32,
	pub neck_r:        f32,
	/// Eye to hips, metres.
	pub torso_len:     f32,
	/// Neck length multiplier.
	pub neck:          f32,
	/// Torso cross-section scale (x = across, z = front to back).
	pub torso_xz:      (f32, f32),
	pub pelvis_x:      f32,
	pub head:          Vec3,
	pub hand:          f32,
	pub foot:          f32
}

impl Default for Dims {
	fn default() -> Self {
		Dims::from(&Appearance::default())
	}
}

impl From<&Appearance> for Dims {
	fn from(a: &Appearance) -> Self {
		let b = &a.body;
		let f = &a.face;
		let s = b.height;
		let girth = b.build.sqrt();
		Dims {
			scale:         s,
			thigh:         0.45 * s * b.legs,
			shin:          0.46 * s * b.legs,
			upper_arm:     0.3 * s * b.arms,
			forearm:       0.28 * s * b.arms,
			hip_half:      0.1 * s * b.hips * (0.8 + 0.2 * girth),
			shoulder_half: 0.19 * s * b.shoulders * (0.85 + 0.15 * girth),
			thigh_r:       0.075 * girth * (0.9 + 0.1 * b.hips),
			shin_r:        0.055 * girth,
			upper_arm_r:   0.05 * girth,
			forearm_r:     0.042 * girth,
			neck_r:        0.055 * girth,
			torso_len:     0.68 * s * b.torso,
			neck:          b.neck,
			torso_xz:      (b.shoulders.max(b.hips * 0.9) * girth, girth),
			pelvis_x:      b.hips * girth,
			head:          Vec3::new(0.85 * f.head_width, 1.12 * f.head_length, 1.05) * b.head,
			hand:          b.hands * s.sqrt(),
			foot:          b.feet * s.sqrt()
		}
	}
}

impl Dims {
	/// Hip height standing still (crouch 0) or folded (1).
	pub fn hips(
		&self,
		crouch: f32
	) -> f32 {
		ik::hip_height(self.thigh, self.shin, 0.05, crouch)
	}

	/// Eye height above the feet of a figure standing in its own right (the preview).
	pub fn eye_height(&self) -> f32 {
		self.hips(0.0) + self.torso_len
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn default_is_the_original_body() {
		let d = Dims::default();
		assert!((d.thigh - 0.45).abs() < 1e-6 && (d.shin - 0.46).abs() < 1e-6);
		assert!((d.shoulder_half - 0.19).abs() < 1e-6 && (d.hip_half - 0.1).abs() < 1e-6);
		assert!((d.torso_len - 0.68).abs() < 1e-6);
		assert!((d.head - Vec3::new(0.85, 1.12, 1.05)).length() < 1e-6);
		assert!((d.eye_height() - 1.63).abs() < 0.05);
	}

	#[test]
	fn sliders_move_the_right_bones() {
		let mut a = Appearance::default();
		let base = Dims::from(&a);
		a.set(Param::Legs, 1.2);
		let d = Dims::from(&a);
		assert!(d.thigh > base.thigh && d.upper_arm == base.upper_arm);
		a.set(Param::Legs, 1.0);
		a.set(Param::Arms, 1.2);
		assert!(Dims::from(&a).forearm > base.forearm);
		a.set(Param::Arms, 1.0);
		a.set(Param::Build, 1.4);
		let fat = Dims::from(&a);
		assert!(fat.thigh_r > base.thigh_r && fat.torso_xz.0 > base.torso_xz.0);
		a.set(Param::Build, 1.0);
		a.set(Param::Height, 1.15);
		assert!(Dims::from(&a).eye_height() > base.eye_height());
	}

	#[test]
	fn every_extreme_stays_finite_and_positive() {
		for p in Param::all() {
			for v in [p.info().min, p.info().max] {
				let mut a = Appearance::default();
				a.set(p, v);
				let d = Dims::from(&a);
				let all = [
					d.thigh,
					d.shin,
					d.upper_arm,
					d.forearm,
					d.hip_half,
					d.shoulder_half,
					d.torso_len,
					d.hand,
					d.foot,
					d.head.x,
					d.head.y
				];
				assert!(all.iter().all(|x| x.is_finite() && *x > 0.0), "{p:?} {v}");
			}
		}
	}
}
