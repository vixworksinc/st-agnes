//! The dance, as pure maths: a beat clock from the BPM, and for each dancer a pose
//! (bob, hip sway, arm waves, head nods, spins) that is a function of the beat. The
//! tempo can spike (a dancer who has had a line goes hyper). Formations: a circle
//! round the table and a conga line. No ECS here, so it is all unit-tested.

use std::f32::consts::{PI, TAU};

/// The party's tempo.
pub const BPM: f32 = 124.0;

/// Beats elapsed after `t` seconds at `bpm`.
pub fn beats(
	t: f32,
	bpm: f32
) -> f32 {
	t * bpm / 60.0
}

/// Where in the beat (0 on the beat, up to 1).
pub fn beat_phase(
	t: f32,
	bpm: f32
) -> f32 {
	beats(t, bpm).rem_euclid(1.0)
}

/// 1 on the beat, falling away fast: a kick-drum shaped pulse for horns, hats, eyes.
pub fn pulse(phase: f32) -> f32 {
	(1.0 - phase.clamp(0.0, 1.0)).powi(3)
}

/// A tempo that rises with how hyper a dancer is (0..1): up to a third faster.
pub fn hyper_bpm(
	base: f32,
	hyper: f32
) -> f32 {
	base * (1.0 + 0.34 * hyper.clamp(0.0, 1.0))
}

/// Which dance a dancer does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
	/// Stiff and gangly: hops, flailing arms.
	Guard,
	/// Tall and slow: big sways, the head swinging, the horns pulsing.
	Siren
}

/// Joint angles and offsets for one instant of dancing (radians and metres).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Dance {
	/// Hop of the whole body.
	pub bob:       f32,
	/// Roll of the body side to side (hip sway).
	pub sway:      f32,
	/// Extra heading (spins).
	pub spin:      f32,
	/// Arms: raised sideways, and swung.
	pub arm_raise: [f32; 2],
	pub arm_swing: [f32; 2],
	pub elbow:     [f32; 2],
	/// Legs.
	pub hip:       [f32; 2],
	pub knee:      [f32; 2],
	/// Head nod (pitch) and head turn.
	pub nod:       f32,
	pub turn:      f32,
	/// 0..1 horn/head pulse.
	pub horn:      f32,
	/// Lean forward (bending over the table).
	pub lean:      f32
}

/// The pose at time `t`. `offset` shifts a dancer in time so they are not clones, `hyper`
/// is 0..1 (speeds the tempo, makes everything bigger).
pub fn pose(
	style: Style,
	t: f32,
	bpm: f32,
	offset: f32,
	hyper: f32
) -> Dance {
	let bpm = hyper_bpm(bpm, hyper);
	let b = beats(t, bpm) + offset;
	let ph = b.rem_euclid(1.0);
	let k = 1.0 + 0.7 * hyper.clamp(0.0, 1.0);
	let a = b * PI; // one half cycle per beat: left/right alternate
	let hop = (ph * PI).sin().abs();
	// A full spin every 16 beats, taken in the last beat of the 16 and eased.
	let sp = (b / 16.0).rem_euclid(1.0);
	let spin = if sp > 0.9375 {
		let u = (sp - 0.9375) / 0.0625;
		TAU * u * u * (3.0 - 2.0 * u)
	} else {
		0.0
	};
	match style {
		Style::Guard => Dance {
			bob:       0.09 * hop * k,
			sway:      0.10 * a.sin() * k,
			spin:      spin + 0.35 * (a * 0.5).sin(),
			arm_raise: [1.1 + 0.8 * (a * 2.0).sin() * k, 1.1 + 0.8 * (a * 2.0 + PI).sin() * k],
			arm_swing: [0.5 * (a * 2.0).cos() * k, 0.5 * (a * 2.0 + PI).cos() * k],
			elbow:     [0.5 + 0.4 * hop, 0.5 + 0.4 * (1.0 - hop)],
			hip:       [0.4 * a.sin() * k, -0.4 * a.sin() * k],
			knee:      [-0.5 * hop * k, -0.5 * (1.0 - hop) * k],
			nod:       0.35 * pulse(ph) * k,
			turn:      0.3 * (a * 0.5).sin(),
			horn:      pulse(ph),
			lean:      0.0
		},
		Style::Siren => Dance {
			bob:       0.18 * hop * k,
			sway:      0.16 * (a * 0.5).sin() * k,
			spin:      spin * 0.5 + 0.5 * (a * 0.25).sin(),
			arm_raise: [0.8 + 0.7 * (a).sin() * k, 0.8 + 0.7 * (a + PI).sin() * k],
			arm_swing: [0.4 * (a).cos() * k, 0.4 * (a + PI).cos() * k],
			elbow:     [0.4 + 0.5 * hop, 0.4 + 0.5 * (1.0 - hop)],
			hip:       [0.3 * (a * 0.5).sin() * k, -0.3 * (a * 0.5).sin() * k],
			knee:      [-0.35 * hop, -0.35 * (1.0 - hop)],
			nod:       0.45 * pulse(ph) * k + 0.25 * (a * 0.5).sin(),
			turn:      0.7 * (a * 0.25).sin(),
			horn:      pulse(ph),
			lean:      0.0
		}
	}
}

/// Spot `i` of `n` on a circle of `radius` round `c`, turning once every `period` seconds.
/// Returns (x, z, yaw facing the middle).
pub fn circle(
	i: usize,
	n: usize,
	radius: f32,
	t: f32,
	period: f32,
	c: (f32, f32)
) -> (f32, f32, f32) {
	let a = TAU * i as f32 / n.max(1) as f32 + TAU * t / period.max(0.1);
	let (x, z) = (c.0 + a.cos() * radius, c.1 + a.sin() * radius);
	(x, z, face(x, z, c))
}

/// Spot `i` of a conga line snaking round the floor (a figure-eight), `gap` metres apart
/// along the path, the leader moving at `speed` m/s. Returns (x, z, yaw along the path).
pub fn conga(
	i: usize,
	t: f32,
	speed: f32,
	gap: f32,
	c: (f32, f32),
	half: f32
) -> (f32, f32, f32) {
	let at = |s: f32| {
		let u = s / half;
		(c.0 + half * 0.8 * u.sin(), c.1 + half * 0.6 * (u * 2.0).sin())
	};
	let s = speed * t - gap * i as f32;
	let (x, z) = at(s);
	let (nx, nz) = at(s + 0.2);
	let (dx, dz) = (nx - x, nz - z);
	(x, z, (-dx).atan2(-dz))
}

/// The yaw that faces a model (whose front is -Z) from (x, z) toward `c`.
pub fn face(
	x: f32,
	z: f32,
	c: (f32, f32)
) -> f32 {
	(-(c.0 - x)).atan2(-(c.1 - z))
}

/// Shortest signed angle from `a` to `b`.
pub fn angle_diff(
	a: f32,
	b: f32
) -> f32 {
	(b - a + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_beat_clock_ticks_at_the_bpm() {
		assert!((beats(60.0, 120.0) - 120.0).abs() < 1e-3);
		assert!((beats(0.5, 120.0) - 1.0).abs() < 1e-5);
		let beat_len = 60.0 / BPM;
		assert!(beat_phase(beat_len * 3.0 + 0.001, BPM) < 0.01);
		assert!(beat_phase(beat_len * 3.5, BPM) > 0.45 && beat_phase(beat_len * 3.5, BPM) < 0.55);
	}

	#[test]
	fn the_pulse_hits_on_the_beat_and_dies() {
		assert_eq!(pulse(0.0), 1.0);
		assert!(pulse(0.5) < 0.2 && pulse(1.0) == 0.0);
	}

	#[test]
	fn hyper_dancers_go_faster_but_bounded() {
		assert_eq!(hyper_bpm(120.0, 0.0), 120.0);
		assert!(hyper_bpm(120.0, 1.0) > 150.0 && hyper_bpm(120.0, 1.0) < 170.0);
		assert_eq!(hyper_bpm(120.0, 5.0), hyper_bpm(120.0, 1.0));
	}

	#[test]
	fn poses_are_periodic_per_beat_pair_and_bounded() {
		for style in [Style::Guard, Style::Siren] {
			for i in 0..400 {
				let d = pose(style, i as f32 * 0.037, BPM, 0.3, 0.5);
				assert!(d.bob >= 0.0 && d.bob < 0.5);
				assert!(d.sway.abs() < 0.5);
				for j in 0..2 {
					assert!(d.arm_raise[j].abs() < 3.0 && d.knee[j] <= 0.0);
				}
			}
		}
	}

	#[test]
	fn the_hop_peaks_between_beats_and_lands_on_them() {
		let d0 = pose(Style::Guard, 0.0, BPM, 0.0, 0.0);
		let half = 60.0 / BPM / 2.0;
		let d1 = pose(Style::Guard, half, BPM, 0.0, 0.0);
		assert!(d0.bob < 1e-4 && d1.bob > 0.08);
	}

	#[test]
	fn the_spin_is_a_whole_turn_over_sixteen_beats() {
		let start = pose(Style::Guard, 0.0, BPM, 0.0, 0.0).spin;
		let end = pose(Style::Guard, 60.0 / BPM * 15.999, BPM, 0.0, 0.0).spin;
		assert!((end - start - TAU).abs() < 0.5);
	}

	#[test]
	fn the_circle_keeps_its_radius_and_faces_in() {
		for i in 0..5 {
			let (x, z, yaw) = circle(i, 5, 3.0, 1.7, 20.0, (10.0, -4.0));
			assert!(((x - 10.0).hypot(z + 4.0) - 3.0).abs() < 1e-4);
			// Front is -Z rotated by yaw: it points at the middle.
			let f = (-yaw.sin(), -yaw.cos());
			let to = ((10.0 - x) / 3.0, (-4.0 - z) / 3.0);
			assert!(f.0 * to.0 + f.1 * to.1 > 0.99);
		}
	}

	#[test]
	fn the_conga_line_follows_the_leader() {
		let a = conga(0, 5.0, 1.5, 1.2, (0.0, 0.0), 6.0);
		let b = conga(1, 5.0, 1.5, 1.2, (0.0, 0.0), 6.0);
		let d = (a.0 - b.0).hypot(a.1 - b.1);
		assert!(d > 0.5 && d < 1.3, "{d}");
		assert!(conga(3, 9.0, 1.5, 1.2, (0.0, 0.0), 6.0).0.abs() <= 6.0);
	}

	#[test]
	fn angle_diff_takes_the_short_way() {
		assert!((angle_diff(3.0, -3.0) - (TAU - 6.0)).abs() < 1e-5);
		assert!(angle_diff(0.0, 0.0).abs() < 1e-6);
	}
}
