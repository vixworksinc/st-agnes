//! Acted moves, baked from video by a script: the guard dazed (`stun.bin`), the guard
//! killing (`kill.bin`) and somebody dying (`death.bin`). 30 frames a second, every number
//! an i16 in -1..1. Only joint angles: no picture of anyone is in them.

use bevy::prelude::*;

pub const FPS: f32 = 30.0;

static STUN: &[u8] = include_bytes!("clips/stun.bin");
static KILL: &[u8] = include_bytes!("clips/kill.bin");
static DEATH: &[u8] = include_bytes!("clips/death.bin");

/// Numbers to a frame: the guard's moves, and the death.
const GUARD: usize = 33;
const DYING: usize = 42;

fn value(
	clip: &[u8],
	i: usize
) -> f32 {
	i16::from_le_bytes([clip[i * 2], clip[i * 2 + 1]]) as f32 / 32767.0
}

/// The frame at `t` seconds (held at the ends), between its neighbours.
fn sample<const N: usize>(
	clip: &[u8],
	t: f32,
	quats: &[usize]
) -> [f32; N] {
	let n = clip.len() / (2 * N);
	let x = (t * FPS).clamp(0.0, (n - 1) as f32);
	let (a, k) = (x as usize, x.fract());
	let b = (a + 1).min(n - 1);
	let mut flip = [1.0f32; N];
	for &q in quats {
		let dot: f32 = (q..q + 4).map(|i| value(clip, a * N + i) * value(clip, b * N + i)).sum();
		if dot < 0.0 {
			flip[q..q + 4].fill(-1.0);
		}
	}
	std::array::from_fn(|i| {
		let (u, v) = (value(clip, a * N + i), value(clip, b * N + i) * flip[i]);
		u + (v - u) * k
	})
}

fn quat(
	v: &[f32],
	i: usize
) -> Quat {
	Quat::from_xyzw(v[i], v[i + 1], v[i + 2], v[i + 3]).normalize()
}

fn dir(
	v: &[f32],
	i: usize
) -> Vec3 {
	Vec3::new(v[i], v[i + 1], v[i + 2]).normalize_or(Vec3::NEG_Y)
}

/// A move of the guard's that takes over from his walk.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Act {
	#[default]
	None,
	/// Thrown off, or blinded: arms flung out, then doubled over holding his head.
	/// Seconds into the clip.
	Stun(f32),
	/// Both hands on the baton, driving it into somebody. Seconds into the clip.
	Kill(f32)
}

/// His upper body and how far his hips sink (metres).
#[derive(Clone, Copy, Debug)]
pub struct Upper {
	pub drop:     f32,
	pub pelvis:   Quat,
	pub spine:    Quat,
	pub neck:     Quat,
	pub head:     Quat,
	pub shoulder: [Quat; 2],
	pub elbow:    [Quat; 2]
}

impl Upper {
	pub fn mix(
		&self,
		o: &Upper,
		k: f32
	) -> Upper {
		Upper {
			drop:     self.drop + (o.drop - self.drop) * k,
			pelvis:   self.pelvis.slerp(o.pelvis, k),
			spine:    self.spine.slerp(o.spine, k),
			neck:     self.neck.slerp(o.neck, k),
			head:     self.head.slerp(o.head, k),
			shoulder: std::array::from_fn(|i| self.shoulder[i].slerp(o.shoulder[i], k)),
			elbow:    std::array::from_fn(|i| self.elbow[i].slerp(o.elbow[i], k))
		}
	}
}

impl Act {
	pub fn upper(self) -> Option<Upper> {
		let (clip, t) = match self {
			Act::None => return None,
			Act::Stun(t) => (STUN, t),
			Act::Kill(t) => (KILL, t)
		};
		let v = sample::<GUARD>(clip, t, &[1, 5, 9, 13, 17, 21, 25, 29]);
		Some(Upper {
			drop:     v[0],
			pelvis:   quat(&v, 1),
			spine:    quat(&v, 5),
			neck:     quat(&v, 9),
			head:     quat(&v, 13),
			shoulder: [quat(&v, 17), quat(&v, 25)],
			elbow:    [quat(&v, 21), quat(&v, 29)]
		})
	}

	/// For the wire: what, and how far in.
	pub fn code(self) -> (u8, f32) {
		match self {
			Act::None => (0, 0.0),
			Act::Stun(t) => (1, t),
			Act::Kill(t) => (2, t)
		}
	}

	pub fn from_code(
		code: u8,
		t: f32
	) -> Act {
		match code {
			1 if t.is_finite() => Act::Stun(t),
			2 if t.is_finite() => Act::Kill(t),
			_ => Act::None
		}
	}
}

/// Where in the stun he is, `since` it began and with `left` seconds to go: the middle
/// goes round for as long as it lasts, and he always gets to shake it off at the end.
pub fn stun_at(
	since: f32,
	left: f32
) -> f32 {
	const SHAKE_OFF: f32 = 4.95;
	const OUT: f32 = 0.85;
	let round = if since < 4.8 { since } else { 1.8 + (since - 4.8) % 3.0 };
	if left < OUT {
		(SHAKE_OFF + OUT - left).max(round.min(SHAKE_OFF))
	} else {
		round.min(SHAKE_OFF)
	}
}

/// Seconds from the first blow to lying still.
pub const DEATH_SECS: f32 = 4.4;

/// Somebody dying, facing -Z from their feet at the origin, for a body of standard size.
#[derive(Clone, Copy, Debug)]
pub struct Dying {
	/// The hips.
	pub root:  Vec3,
	pub torso: Quat,
	pub head:  Quat,
	/// Left, right.
	pub foot:  [Quat; 2],
	pub upper: [Vec3; 2],
	pub fore:  [Vec3; 2],
	pub thigh: [Vec3; 2],
	pub shin:  [Vec3; 2]
}

pub fn dying(t: f32) -> Dying {
	let v = sample::<DYING>(DEATH, t, &[2, 6, 10, 14]);
	Dying {
		root:  Vec3::new(0.0, v[1] * 4.0, v[0] * 4.0),
		torso: quat(&v, 2),
		head:  quat(&v, 6),
		foot:  [quat(&v, 10), quat(&v, 14)],
		upper: [dir(&v, 18), dir(&v, 24)],
		fore:  [dir(&v, 21), dir(&v, 27)],
		thigh: [dir(&v, 30), dir(&v, 36)],
		shin:  [dir(&v, 33), dir(&v, 39)]
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_clips_are_whole_and_smooth() {
		for (clip, n) in [(STUN, GUARD), (KILL, GUARD), (DEATH, DYING)] {
			assert_eq!(clip.len() % (2 * n), 0);
			assert!(clip.len() / (2 * n) > 120);
		}
		for make in [Act::Stun as fn(f32) -> Act, Act::Kill] {
			let mut last = make(0.0).upper().unwrap();
			for i in 1..700 {
				let u = make(i as f32 / 120.0).upper().unwrap();
				for (a, b) in [(last.spine, u.spine), (last.head, u.head), (last.shoulder[0], u.shoulder[0]), (last.shoulder[1], u.shoulder[1])] {
					assert!(b.is_normalized() && a.angle_between(b) < 0.25, "jump at frame {i}: {}", a.angle_between(b));
				}
				last = u;
			}
		}
	}

	#[test]
	fn the_dying_end_up_flat_on_the_floor_and_stay_there() {
		let stand = dying(0.0);
		assert!(stand.root.y > 0.85 && (stand.torso * Vec3::Y).y > 0.9);
		let end = dying(5.0);
		assert!(end.root.y < 0.25 && (end.torso * Vec3::Y).y.abs() < 0.2, "{end:?}");
		assert!((end.torso * Vec3::Y).z < -0.9, "on their front, the way they were facing");
		assert!(dying(DEATH_SECS).root.distance(end.root) < 0.05);
		for i in 0..1200 {
			let d = dying(i as f32 / 240.0);
			for (s, sx) in [(0, -1.0), (1, 1.0)] {
				let knee = d.root + d.torso * Vec3::new(sx * 0.1, 0.0, 0.0) + d.thigh[s] * 0.45;
				let ankle = knee + d.shin[s] * 0.46;
				assert!(knee.y > 0.0 && ankle.y > 0.0, "through the floor at {i}: {knee} {ankle}");
			}
		}
	}

	#[test]
	fn a_stun_of_any_length_ends_by_shaking_it_off() {
		for len in [2.6f32, 4.0, 10.0, 60.0] {
			let mut t = 0.0;
			while t < len {
				let c = stun_at(t, len - t);
				assert!((0.0..=5.85).contains(&c));
				t += 0.05;
			}
			assert!(stun_at(len, 0.0) > 5.7);
		}
	}
}
