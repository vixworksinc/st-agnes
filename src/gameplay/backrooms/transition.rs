//! The look of a transition, as pure logic (no Bevy): phases, easing curves, timings.
//!
//! Every trip (the fall through the ground, the stairs and ladders between levels,
//! the climb out to the surface) runs on one clock `t` (seconds since it began) and
//! has two halves around the moment the player is moved (the "swap"):
//!
//! * before the swap (`pre`): *lead* (the camera starts to tilt, the picture tears, the
//!   sound warps), *travel* (a long continuous fall or climb, the old world receding
//!   into fog and a closing vignette) and *hold* (black, waiting for the destination to
//!   be built; the build is hidden here).
//! * after the swap (`post`, clock `u` since the swap): *land* (a dull impact, the camera
//!   shakes) and *open* (the eyes open slowly, fog and glitch settle, the hum comes up).
//!
//! `pre` and `post` return a `Look`: every knob the systems in `fx` turn, from 0 to 1
//! (angles in radians, offsets in metres).

use std::f32::consts::PI;

/// What kind of trip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
	/// The ground gives way at the edge of the woods.
	Edge,
	/// Stairs, ladders, cracks and doors between levels.
	Descend,
	/// The way out: light rises, the muffled world opens up.
	Rise
}

/// Seconds of each part.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
	pub lead:   f32,
	pub travel: f32,
	/// The least time held in black (so a fast build never pops).
	pub hold:   f32,
	pub land:   f32,
	pub open:   f32
}

pub const fn timing(kind: Kind) -> Timing {
	match kind {
		Kind::Edge => Timing {
			lead:   1.1,
			travel: 3.4,
			hold:   0.5,
			land:   0.7,
			open:   3.2
		},
		Kind::Descend => Timing {
			lead:   0.5,
			travel: 1.9,
			hold:   0.3,
			land:   0.3,
			open:   1.8
		},
		Kind::Rise => Timing {
			lead:   0.6,
			travel: 2.0,
			hold:   0.4,
			land:   0.2,
			open:   2.6
		}
	}
}

/// Everything a transition does to the picture and the sound at one instant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
	/// Camera roll (rad).
	pub tilt:   f32,
	/// How far the camera has dropped (m, positive down; negative rises).
	pub sink:   f32,
	/// Camera shake amplitude (m).
	pub shake:  f32,
	/// How black the screen is.
	pub veil:   f32,
	/// How much of the veil is white light instead of black (the way out).
	pub glare:  f32,
	/// How shut the eyelids are (the slow eye-open after landing).
	pub lids:   f32,
	/// Extra fog on top of the level's own, 0 to 1.
	pub fog:    f32,
	/// Tape interference.
	pub glitch: f32,
	/// Wind rushing past, 0 to 1.
	pub wind:   f32,
	/// Heartbeat loudness, 0 to 1.
	pub heart:  f32,
	/// Playback speed of the sound (1 normal, lower = warped down).
	pub speed:  f32,
	/// Loudness of the level's own hum while this goes on (muffled early, opening up after).
	pub hum:    f32
}

/// Smoothstep of `x` between `a` and `b`.
pub fn ramp(
	x: f32,
	a: f32,
	b: f32
) -> f32 {
	let t = ((x - a) / (b - a).max(1e-4)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

/// Starts slowly (quadratic).
pub fn ease_in(t: f32) -> f32 {
	let t = t.clamp(0.0, 1.0);
	t * t
}

/// Ends slowly (the opposite).
pub fn ease_out(t: f32) -> f32 {
	let t = t.clamp(0.0, 1.0);
	1.0 - (1.0 - t) * (1.0 - t)
}

/// Slow, fast, slow.
pub fn ease_in_out(t: f32) -> f32 {
	let t = t.clamp(0.0, 1.0);
	if t < 0.5 {
		4.0 * t * t * t
	} else {
		1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
	}
}

/// The earliest time the swap may happen.
pub fn swap_time(kind: Kind) -> f32 {
	let t = timing(kind);
	t.lead + t.travel + t.hold
}

/// Seconds after the swap that the player may move again (the eyes are half open).
pub fn move_after(kind: Kind) -> f32 {
	let t = timing(kind);
	t.land + t.open * 0.55
}

/// Seconds after the swap that it is all over.
pub fn total_after(kind: Kind) -> f32 {
	let t = timing(kind);
	t.land + t.open
}

/// The look before the swap, `t` seconds in.
pub fn pre(
	kind: Kind,
	t: f32
) -> Look {
	let m = timing(kind);
	let lead = (t / m.lead).clamp(0.0, 1.0);
	let travel = ((t - m.lead) / m.travel).clamp(0.0, 1.0);
	// 0 at the start, 1 once the travel is over: the whole run up to black.
	let run = ((t) / (m.lead + m.travel)).clamp(0.0, 1.0);
	let (tilt_max, sink_max) = match kind {
		Kind::Edge => (0.5, 2.4),
		Kind::Descend => (0.14, 0.9),
		Kind::Rise => (-0.1, -0.9)
	};
	// The tilt eases in during the lead and keeps leaning through the travel.
	let tilt = tilt_max * (ease_in(lead) * 0.5 + ease_in_out(travel) * 0.5);
	// The drop starts after the camera has begun to lean, then accelerates.
	let sink = sink_max * ease_in(((t - m.lead * 0.4) / (m.lead * 0.6 + m.travel)).clamp(0.0, 1.0));
	let (veil_from, glare_max) = match kind {
		Kind::Rise => (0.15, 1.0),
		_ => (0.25, 0.0)
	};
	let veil = ramp(run, veil_from, 1.0);
	Look {
		tilt,
		sink,
		shake: 0.012 * ease_in(travel) + 0.01 * lead,
		veil,
		glare: glare_max * ramp(run, 0.1, 0.9),
		lids: 0.0,
		fog: ease_in(run),
		glitch: 0.2 + 0.7 * ease_in(run),
		wind: match kind {
			Kind::Edge => ramp(t, m.lead * 0.5, m.lead + m.travel * 0.5),
			_ => 0.5 * ramp(t, 0.0, m.lead + m.travel)
		},
		heart: ramp(t, m.lead * 0.3, m.lead + m.travel),
		// The sound warps down as the fall deepens.
		speed: 1.0 - 0.38 * ease_in(run),
		hum: 1.0 - 0.8 * ramp(run, 0.0, 0.8)
	}
}

/// The look after the swap, `u` seconds in.
pub fn post(
	kind: Kind,
	u: f32
) -> Look {
	let m = timing(kind);
	let open = ((u - m.land * 0.6) / m.open).clamp(0.0, 1.0);
	let settle = ramp(u, 0.0, m.land + m.open);
	let hit = (-u * 5.5).exp();
	let amp = match kind {
		Kind::Edge => 0.2,
		Kind::Descend => 0.05,
		Kind::Rise => 0.03
	};
	// Eyelids: shut, a flutter, then open (never opening past the first sliver early).
	let lids = (1.0 - ease_in_out(open) + 0.14 * (open * PI * 3.0).sin() * (1.0 - open)).clamp(0.0, 1.0);
	let lids = if open <= 0.0 { 1.0 } else { lids };
	Look {
		tilt: match kind {
			Kind::Edge => 0.5,
			Kind::Descend => 0.14,
			Kind::Rise => -0.1
		} * (1.0 - ease_out(ramp(u, 0.0, m.land + m.open * 0.8))),
		sink: 0.0,
		shake: amp * hit * (1.0 + (u * 61.0).sin() * 0.3),
		// The veil melts quickly; the eyelids do the slow opening.
		veil: 1.0 - ramp(u, 0.0, m.land * 0.9 + 0.15),
		glare: match kind {
			Kind::Rise => 1.0 - ramp(u, 0.0, m.land + m.open),
			_ => 0.0
		},
		lids,
		fog: 1.0 - ease_out(ramp(u, m.land * 0.5, m.land + m.open)),
		glitch: 1.0 * (-u * 3.0).exp(),
		wind: (1.0 - ramp(u, 0.0, 0.5)) * 0.6,
		heart: match kind {
			Kind::Edge => 1.0,
			_ => 0.5
		} * (1.0 - ramp(u, m.land * 0.5, m.land + m.open)),
		speed: 0.62 + 0.38 * ease_out(ramp(u, 0.0, m.land + m.open * 0.8)),
		hum: 0.2 + 0.8 * ease_in_out(settle)
	}
}

/// Whichever half applies: `swapped` is the time of the swap, if it happened.
pub fn look(
	kind: Kind,
	t: f32,
	swapped: Option<f32>
) -> Look {
	match swapped {
		None => pre(kind, t),
		Some(s) => post(kind, (t - s).max(0.0))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const KINDS: [Kind; 3] = [Kind::Edge, Kind::Descend, Kind::Rise];

	#[test]
	fn easings_are_zero_to_one_and_monotonic() {
		for f in [ease_in, ease_out, ease_in_out, |t| ramp(t, 0.2, 0.9)] {
			assert!(f(-1.0).abs() < 1e-6 && (f(2.0) - 1.0).abs() < 1e-6);
			let mut last = 0.0;
			for i in 0..=100 {
				let v = f(i as f32 / 100.0);
				assert!(v >= last - 1e-6);
				last = v;
			}
		}
	}

	#[test]
	fn it_starts_clear_and_ends_clear() {
		for k in KINDS {
			let a = pre(k, 0.0);
			assert!(
				a.veil < 0.02 && a.tilt.abs() < 0.02 && a.sink.abs() < 0.02 && a.lids == 0.0,
				"{k:?}"
			);
			assert!((a.speed - 1.0).abs() < 0.01 && a.hum > 0.95);
			let z = post(k, total_after(k));
			assert!(
				z.veil < 0.01 && z.lids < 0.02 && z.tilt.abs() < 0.02 && z.fog < 0.02,
				"{k:?}"
			);
			assert!(z.hum > 0.95 && z.speed > 0.98 && z.glare < 0.02);
		}
	}

	#[test]
	fn it_is_black_at_the_swap_so_nothing_pops() {
		for k in KINDS {
			let before = pre(k, swap_time(k));
			assert!(before.veil > 0.99, "{k:?} veil {}", before.veil);
			let after = post(k, 0.0);
			assert!(after.veil > 0.99 && after.lids > 0.99, "{k:?}");
			// Fog is thick on both sides.
			assert!(before.fog > 0.99 && after.fog > 0.9);
		}
	}

	#[test]
	fn no_look_value_jumps_between_frames() {
		for k in KINDS {
			let dt = 1.0 / 30.0;
			let mut last = pre(k, 0.0);
			let mut t = dt;
			while t < swap_time(k) {
				let l = pre(k, t);
				assert!((l.veil - last.veil).abs() < 0.2, "{k:?} veil at {t}");
				assert!((l.tilt - last.tilt).abs() < 0.1, "{k:?} tilt at {t}");
				assert!((l.sink - last.sink).abs() < 0.25, "{k:?} sink at {t}");
				assert!((l.speed - last.speed).abs() < 0.1, "{k:?} speed at {t}");
				last = l;
				t += dt;
			}
			let mut u = 0.0;
			let mut last = post(k, 0.0);
			while u < total_after(k) {
				u += dt;
				let l = post(k, u);
				assert!((l.veil - last.veil).abs() < 0.5, "{k:?} post veil at {u}");
				assert!((l.lids - last.lids).abs() < 0.2, "{k:?} lids at {u}");
				assert!((l.tilt - last.tilt).abs() < 0.1, "{k:?} post tilt at {u}");
				assert!((l.hum - last.hum).abs() < 0.1, "{k:?} hum at {u}");
				last = l;
			}
		}
	}

	#[test]
	fn the_fall_is_long_and_the_eyes_open_slowly() {
		let e = timing(Kind::Edge);
		assert!(e.lead + e.travel > 4.0, "the edge fall is a long fall");
		assert!(e.open > 2.5, "slow eye-open");
		// Mid-open the eyes are partly open, not a cut.
		let mid = post(Kind::Edge, e.land + e.open * 0.5);
		assert!(mid.lids > 0.05 && mid.lids < 0.95, "lids {}", mid.lids);
	}

	#[test]
	fn the_wind_and_heart_build_up_and_the_sound_warps_down() {
		let a = pre(Kind::Edge, 0.3);
		let b = pre(Kind::Edge, 3.0);
		assert!(b.wind > a.wind && b.heart > a.heart && b.speed < a.speed);
		assert!(b.hum < a.hum, "the old world's hum drops away");
	}

	#[test]
	fn the_way_out_rises_into_white_and_the_others_do_not() {
		assert!(pre(Kind::Rise, 2.0).glare > 0.5);
		assert!(pre(Kind::Rise, 2.0).sink < 0.0, "rising, not sinking");
		assert_eq!(pre(Kind::Descend, 2.0).glare, 0.0);
		assert!(pre(Kind::Descend, 2.0).sink > 0.0);
	}

	#[test]
	fn control_returns_before_it_ends_and_after_the_impact() {
		for k in KINDS {
			assert!(move_after(k) > timing(k).land && move_after(k) < total_after(k));
		}
	}

	#[test]
	fn the_impact_shakes_then_dies_away() {
		let s0 = post(Kind::Edge, 0.0).shake;
		let s1 = post(Kind::Edge, 1.5).shake;
		assert!(s0 > 0.1 && s1 < s0 * 0.1);
		assert_eq!(look(Kind::Edge, 1.0, None), pre(Kind::Edge, 1.0));
		assert_eq!(look(Kind::Edge, 5.0, Some(4.0)), post(Kind::Edge, 1.0));
	}
}
