//! The arithmetic behind dragging gizmos: closest points between a mouse ray and an axis, snapping,
//! screen-space hit tests, and turning by angle. No Bevy world, all unit-tested.

use bevy::math::{Vec2, Vec3};

/// The snap step: the grid, a fifth of it while Shift is held ("fine"), nothing when snapping is off
/// (then 1 cm, so numbers stay tidy).
pub fn snap_step(
	grid: f32,
	snap: bool,
	fine: bool
) -> f32 {
	match (snap, fine) {
		(true, false) => grid,
		(true, true) => (grid / 5.0).max(0.01),
		(false, false) => 0.01,
		(false, true) => 0.01
	}
}

pub fn snap_to(
	v: f32,
	step: f32
) -> f32 {
	if step <= 0.0 {
		v
	} else {
		(v / step).round() * step
	}
}

/// Where along the line `axis_o + s * axis_d` the mouse ray `ray_o + t * ray_d` passes closest.
pub fn line_param(
	axis_o: Vec3,
	axis_d: Vec3,
	ray_o: Vec3,
	ray_d: Vec3
) -> Option<f32> {
	let w0 = axis_o - ray_o;
	let (a, b, c) = (axis_d.dot(axis_d), axis_d.dot(ray_d), ray_d.dot(ray_d));
	let (d, e) = (axis_d.dot(w0), ray_d.dot(w0));
	let den = a * c - b * b;
	if den.abs() < 1e-6 * a * c {
		return None; // looking along the axis: no way to tell
	}
	Some((b * e - c * d) / den)
}

/// Where a ray meets the horizontal plane `y`.
pub fn ray_plane_y(
	origin: Vec3,
	dir: Vec3,
	y: f32
) -> Option<Vec3> {
	if dir.y.abs() < 1e-6 {
		return None;
	}
	let t = (y - origin.y) / dir.y;
	(t > 0.0).then(|| origin + dir * t)
}

/// Distance from `p` to the segment `a`-`b` (screen pixels).
pub fn seg_dist(
	p: Vec2,
	a: Vec2,
	b: Vec2
) -> f32 {
	let ab = b - a;
	let t = if ab.length_squared() < 1e-9 {
		0.0
	} else {
		((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
	};
	p.distance(a + ab * t)
}

/// Counter-clockwise angle (degrees, seen from above) of `p` round `centre` in the ground plane.
pub fn angle_deg(
	centre: Vec3,
	p: Vec3
) -> f32 {
	(-(p.z - centre.z)).atan2(p.x - centre.x).to_degrees()
}

/// The shortest signed difference between two angles.
pub fn angle_diff(
	from: f32,
	to: f32
) -> f32 {
	(to - from + 540.0).rem_euclid(360.0) - 180.0
}

/// Follows a turning mouse: remembers the total turn so far across the +-180 wrap.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
	last:      f32,
	pub total: f32
}

impl Turn {
	pub fn start(angle: f32) -> Self {
		Turn {
			last:  angle,
			total: 0.0
		}
	}

	pub fn update(
		&mut self,
		angle: f32
	) -> f32 {
		self.total += angle_diff(self.last, angle);
		self.last = angle;
		self.total
	}
}

/// Round a turn to `step` degrees (15, or 5 when fine).
pub fn turn_step(fine: bool) -> f32 {
	if fine {
		5.0
	} else {
		15.0
	}
}

/// How far to move so the dragged edge at `start + delta` lands on the grid, as a delta from `start`.
pub fn snapped_delta(
	start: f32,
	delta: f32,
	step: f32
) -> f32 {
	snap_to(start + delta, step) - start
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_snap_step_follows_shift_and_the_toggle() {
		assert_eq!(snap_step(0.5, true, false), 0.5);
		assert!((snap_step(0.5, true, true) - 0.1).abs() < 1e-6);
		assert_eq!(snap_step(0.05, true, true), 0.01);
		assert_eq!(snap_step(0.5, false, false), 0.01);
		assert_eq!(snap_to(1.26, 0.5), 1.5);
		assert!((snapped_delta(0.2, 0.6, 0.5) - 0.8).abs() < 1e-6);
	}

	#[test]
	fn a_ray_across_the_axis_reads_its_position() {
		// Axis along x through the origin; a ray from above pointing straight down at x = 3.
		let s = line_param(Vec3::ZERO, Vec3::X, Vec3::new(3.0, 5.0, 0.5), Vec3::NEG_Y).unwrap();
		assert!((s - 3.0).abs() < 1e-5);
		// A ray parallel to the axis tells nothing.
		assert!(line_param(Vec3::ZERO, Vec3::X, Vec3::new(0.0, 1.0, 1.0), Vec3::X).is_none());
	}

	#[test]
	fn the_ground_hit() {
		let p = ray_plane_y(Vec3::new(0.0, 4.0, 0.0), Vec3::new(1.0, -1.0, 0.0).normalize(), 0.0).unwrap();
		assert!((p.x - 4.0).abs() < 1e-4);
		assert!(ray_plane_y(Vec3::new(0.0, 4.0, 0.0), Vec3::Y, 0.0).is_none());
	}

	#[test]
	fn distance_to_a_segment() {
		let (a, b) = (Vec2::ZERO, Vec2::new(10.0, 0.0));
		assert_eq!(seg_dist(Vec2::new(5.0, 3.0), a, b), 3.0);
		assert_eq!(seg_dist(Vec2::new(-4.0, 3.0), a, b), 5.0);
	}

	#[test]
	fn turning_is_counter_clockwise_and_survives_the_wrap() {
		let c = Vec3::ZERO;
		assert!((angle_deg(c, Vec3::X) - 0.0).abs() < 1e-4);
		assert!((angle_deg(c, Vec3::NEG_Z) - 90.0).abs() < 1e-4);
		let mut t = Turn::start(170.0);
		t.update(-170.0);
		assert!((t.total - 20.0).abs() < 1e-3);
		t.update(-150.0);
		assert!((t.total - 40.0).abs() < 1e-3);
	}
}
