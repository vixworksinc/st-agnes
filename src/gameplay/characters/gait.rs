//! How the guard moves: the captured strides in `mocap` for everything above the hips,
//! and legs worked out from the ground up, so a planted foot stays where it was planted
//! whatever his speed. Driven by how far the body really moved since the last frame, so
//! it needs nothing from his mind and looks the same on a co-op guest's screen.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{
	clips::{Act, Upper},
	mocap::{CHANNELS, FRAMES, LURCH, PROWL},
	Joint, JointKind
};

/// Leg bones, and how high the hips and ankles sit when he stands straight (metres).
pub const THIGH: f32 = 0.505;
pub const SHIN: f32 = 0.47;
pub const HIP: f32 = 1.06;
pub const ANKLE: f32 = HIP - THIGH - SHIN;
const HIP_OUT: f32 = 0.075;

/// What he's doing, beyond walking.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Mood {
	#[default]
	Normal,
	/// Hunting round a room: the head goes everywhere.
	Searching,
	/// Thrown off: slumped.
	Dazed,
	/// Something else poses him (pinning you): straight, joints at rest.
	Still
}

#[derive(Component, Default)]
pub struct Gait {
	last:   Option<Vec3>,
	/// Metres per second, smoothed.
	pub v:  f32,
	/// Where he is in his stride (turns).
	phase:  f32,
	t:      f32,
	still:  f32,
	dazed:  f32,
	search: f32,
	/// Seconds to the next twitch of the head, and the twitch itself (radians).
	next:   f32,
	twitch: Vec3,
	act:    Acting
}

/// A move taking over from the walk, and fading in and out of it.
#[derive(Default)]
struct Acting {
	on:    Act,
	/// How much of the walk is gone.
	k:     f32,
	now:   Option<Upper>,
	/// What he was doing before the last cut, and how far past it we are.
	was:   Option<Upper>,
	since: f32,
	dazed: f32
}

/// Every joint's turn for one instant.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
	pub pelvis_at: Vec3,
	pub pelvis:    Quat,
	pub spine:     Quat,
	pub neck:      Quat,
	pub head:      Quat,
	pub hip:       [Quat; 2],
	pub knee:      [Quat; 2],
	pub ankle:     [Quat; 2],
	pub shoulder:  [Quat; 2],
	pub elbow:     [Quat; 2],
	/// Extra turn of the arm that holds the torch.
	pub held:      Quat,
	/// How much of this is an acted move, and both arms in it.
	pub act:       f32,
	pub arm:       [[Quat; 2]; 2],
	/// 1 = leave every joint at rest.
	pub still:     f32
}

fn smooth(
	a: f32,
	b: f32,
	x: f32
) -> f32 {
	let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
	k * k * (3.0 - 2.0 * k)
}

fn sample(
	clip: &[[f32; CHANNELS]; FRAMES],
	phase: f32
) -> [f32; CHANNELS] {
	let x = phase.rem_euclid(1.0) * FRAMES as f32;
	let (i, k) = (x as usize % FRAMES, x.fract());
	std::array::from_fn(|c| clip[i][c] + (clip[(i + 1) % FRAMES][c] - clip[i][c]) * k)
}

/// Metres covered by one whole stride (two steps) at a speed.
pub fn stride_len(v: f32) -> f32 {
	if v < 2.4 {
		0.75 + 0.42 * v
	} else {
		1.758 + (v - 2.4) * 0.36
	}
}

/// The share of a stride each foot spends on the ground.
fn planted(v: f32) -> f32 {
	0.66 - 0.31 * smooth(1.2, 5.2, v)
}

/// One ankle: how far ahead of the hips (+ forward), how high, and the foot's tilt
/// (negative: heel up).
fn foot(
	u: f32,
	v: f32,
	drag: f32
) -> (f32, f32, f32) {
	let u = u.rem_euclid(1.0);
	let s = planted(v);
	let half = stride_len(v) * s * 0.5;
	let run = smooth(2.0, 4.5, v);
	let toe_off = -0.55 - 0.25 * run;
	let strike = 0.2 * (1.0 - drag);
	// The heel peels up at the end: the ankle rises about the ball of the foot.
	let rise = |pitch: f32| 0.13 * (-pitch).max(0.0).sin();
	if u < s {
		let k = u / s;
		let pitch = strike * (1.0 - smooth(0.0, 0.18, k)) + toe_off * smooth(0.65, 1.0, k);
		(half * (1.0 - 2.0 * k), rise(pitch), pitch)
	} else {
		let k = (u - s) / (1.0 - s);
		let e = smooth(0.0, 1.0, k);
		let pitch = toe_off + (strike - toe_off) * smooth(0.1, 0.95, k);
		let lift = (0.07 + 0.2 * run) * (1.0 - 0.65 * drag);
		(half * (2.0 * e - 1.0), rise(pitch) + (k * PI).sin() * lift, pitch)
	}
}

/// How far into its step each foot is at a point of the stride (left, right). At 0 the
/// left foot swings past the right; the right comes late: he limps.
fn feet(
	phase: f32,
	v: f32
) -> [f32; 2] {
	let mid = planted(v) * 0.5 + 0.5;
	let late = 0.05 * (1.0 - smooth(2.0, 4.0, v));
	[phase + mid, phase + mid + 0.5 - late]
}

/// Thigh and knee turns (about X) and the thigh's roll to put an ankle at `to`, from
/// the hip.
fn leg(to: Vec3) -> (f32, f32, f32) {
	let l = to.length().clamp(0.25, THIGH + SHIN - 0.002);
	let dir = to.normalize_or(Vec3::NEG_Y);
	let roll = dir.x.atan2(-dir.y);
	let swing = (-dir.z).atan2(Vec2::new(dir.x, dir.y).length());
	let cos = |a: f32, b: f32, c: f32| ((a * a + b * b - c * c) / (2.0 * a * b)).clamp(-1.0, 1.0).acos();
	(roll, swing + cos(THIGH, l, SHIN), cos(THIGH, SHIN, l) - PI)
}

/// A cheap repeatable 0..1 from a time slot.
fn hash(n: f32) -> f32 {
	((n * 12.9898).sin() * 43_758.547).rem_euclid(1.0)
}

impl Gait {
	/// He is at `pos` now.
	pub fn step(
		&mut self,
		pos: Vec3,
		dt: f32,
		mood: Mood
	) {
		let moved = self.last.map_or(Vec3::ZERO, |l| pos - l);
		self.last = Some(pos);
		if dt <= 0.0 {
			return;
		}
		let mut d = Vec2::new(moved.x, moved.z).length();
		// Put somewhere else, not walked there.
		if d > 0.15 + 9.0 * dt || mood == Mood::Still {
			d = 0.0;
		}
		self.v += (d / dt - self.v) * (1.0 - (-dt * 9.0).exp());
		// By distance, not time: the planted foot holds its spot.
		self.phase = (self.phase + d / stride_len(self.v)).rem_euclid(1.0);
		self.t += dt;
		let ease = |x: &mut f32, on: bool, rate: f32| *x += (f32::from(on) - *x) * (1.0 - (-dt * rate).exp());
		ease(&mut self.still, mood == Mood::Still, 12.0);
		ease(&mut self.dazed, mood == Mood::Dazed, 4.0);
		ease(&mut self.search, mood == Mood::Searching, 3.0);
		// Every few seconds the head snaps somewhere, then creeps back.
		self.next -= dt;
		if self.next <= 0.0 {
			let r = |k: f32| hash(self.t * 7.3 + k) * 2.0 - 1.0;
			self.twitch = Vec3::new(r(1.0) * 0.16, r(2.0) * 0.5, r(3.0) * 0.4);
			self.next = 1.6 + hash(self.t + 9.0) * 4.5;
			if hash(self.t + 4.0) < 0.45 {
				// Often two or three in a row.
				self.next = 0.12;
			}
		}
		self.twitch *= (-dt * 1.4).exp();
	}

	/// Walk in step with somebody else's legs: the left foot is furthest forward when
	/// `turns` is 0.
	pub fn in_step(
		&mut self,
		turns: f32
	) {
		self.phase = (turns + 0.5 - planted(self.v) * 0.5).rem_euclid(1.0);
	}

	/// Seconds dazed so far (counted here for those with no mind to count it).
	pub fn dazed_for(
		&mut self,
		dt: f32
	) -> f32 {
		self.act.dazed += dt;
		self.act.dazed
	}

	pub fn undazed(&mut self) {
		self.act.dazed = 0.0;
	}

	/// What he's acting out, if anything (after `step`).
	pub fn act(
		&mut self,
		act: Act,
		dt: f32
	) {
		let a = &mut self.act;
		let cut = match (a.on, act) {
			(Act::Stun(p), Act::Stun(n)) | (Act::Kill(p), Act::Kill(n)) => !(-0.1..0.4).contains(&(n - p)),
			(Act::None, _) | (_, Act::None) => false,
			_ => true
		};
		if cut {
			a.was = a.now;
			a.since = 0.0;
		}
		a.since += dt;
		a.on = act;
		if let Some(to) = act.upper() {
			let k = smooth(0.0, 0.3, a.since);
			a.now = Some(match &a.was {
				Some(w) if k < 1.0 => w.mix(&to, k),
				_ => to
			});
		}
		let on = act != Act::None;
		a.k = (a.k + if on { dt / 0.16 } else { -dt / 0.35 }).clamp(0.0, 1.0);
	}

	/// Every joint now. `look`: how far off his heading he's looking (radians, + left).
	pub fn pose(
		&self,
		look: f32
	) -> Pose {
		let v = self.v;
		let walk = smooth(0.06, 0.6, v);
		let chase = smooth(2.2, 4.2, v);
		// Standing, the same walk goes on in slow motion in his shoulders.
		let (a, b) = (sample(&PROWL, self.phase), sample(&LURCH, self.phase));
		let idle = sample(&PROWL, self.t / 7.5);
		let c: [f32; CHANNELS] = std::array::from_fn(|i| {
			let m = a[i] + (b[i] - a[i]) * chase;
			(idle[i] + (m - idle[i]) * walk).to_radians()
		});
		let [lean, roll, twist, pyaw, proll, hroll, hyaw, nod, lp, lr, le, rp, rr, _] = c;
		let dazed = self.dazed;

		// Hips: low on bent knees, rising over each planted foot, swaying onto it, and
		// surging with each step.
		let half = stride_len(v) * planted(v) * 0.5;
		let reach = THIGH + SHIN - 0.03;
		let crouch = (THIGH + SHIN - (reach * reach - half * half).sqrt()) * walk + 0.035;
		let turn = self.phase * TAU;
		let breath = (self.t * 1.7).sin();
		let pelvis_at = Vec3::new(
			(0.045 * turn.cos() * (1.0 - 0.5 * chase)) * walk + 0.02 * (self.t * 0.6).sin() * (1.0 - walk),
			-crouch + 0.022 * ((2.0 * turn).cos() - 1.0) * 0.5 * walk - 0.05 * dazed,
			-0.02 * (2.0 * turn + 0.9).sin() * walk
		);
		let pelvis = Quat::from_rotation_y((pyaw * 0.3).clamp(-0.22, 0.22)) * Quat::from_rotation_z(proll * 0.5);

		let mut hip = [Quat::IDENTITY; 2];
		let mut knee = hip;
		let mut ankle = hip;
		let u = feet(self.phase, v);
		for i in 0..2 {
			let side = if i == 0 { -1.0 } else { 1.0 };
			let drag = if i == 1 { 1.0 - chase } else { 0.0 };
			let (z, y, tilt) = foot(u[i], v, drag);
			// Standing: one foot a little ahead of the other.
			let at = Vec3::new(
				side * (0.085 - 0.02 * walk),
				ANKLE - HIP + y * walk,
				-(z * walk + side * -0.07 * (1.0 - walk))
			);
			let from = pelvis_at + pelvis * Vec3::new(side * HIP_OUT, 0.0, 0.0);
			let (r, thigh, k) = leg(pelvis.inverse() * (at - from));
			hip[i] = Quat::from_rotation_z(r) * Quat::from_rotation_x(thigh);
			knee[i] = Quat::from_rotation_x(k);
			ankle[i] = Quat::from_rotation_x(tilt * walk - thigh - k);
		}

		let lean = lean * 1.1 + 0.24 * chase + 0.4 * dazed + 0.012 * breath;
		let roll = (roll * 1.15).clamp(-0.5, 0.5);
		let spine = Quat::from_rotation_y(twist * 0.8 - pyaw * 0.2)
			* Quat::from_rotation_z(roll)
			* Quat::from_rotation_x(-lean);
		// The head hangs over to one side whatever the shoulders do, and looks up from
		// under the stoop at whatever he's after.
		let tw = self.twitch * (1.0 - 0.6 * chase);
		let hunt = self.search * (self.t * 1.9).sin() * 0.55;
		let tip = (hroll * 1.15 - roll).clamp(-0.75, 0.75) + tw.z;
		let up = lean * 0.75 + nod * 0.5 + tw.x - 0.9 * dazed;
		let yaw = (look + hunt + hyaw * 0.5 + tw.y - twist * 0.5).clamp(-1.1, 1.1);
		let neck = Quat::from_rotation_z(tip * 0.4) * Quat::from_rotation_x(up * 0.3);
		let head =
			Quat::from_rotation_y(yaw) * Quat::from_rotation_z(tip * 0.6) * Quat::from_rotation_x(up * 0.7);

		// Running you down, the free arm comes up for you.
		let grab = chase * 0.95;
		let limp = 1.0 - dazed;
		let shoulder = [
			Quat::from_rotation_z((lr * 1.1 - roll) * limp) * Quat::from_rotation_x((lp + grab) * limp + lean),
			Quat::from_rotation_z((rr * 1.1 - roll) * limp) * Quat::from_rotation_x(rp * limp + lean)
		];
		let elbow = [Quat::from_rotation_x(0.1 + (le + grab * 0.4) * limp), Quat::from_rotation_x(0.2)];
		let held = Quat::from_rotation_z(-roll * 0.7) * Quat::from_rotation_x(lean + rp * 0.25 - 0.3 * dazed);
		let mut pose = Pose {
			pelvis_at,
			pelvis,
			spine,
			neck,
			head,
			hip,
			knee,
			ankle,
			shoulder,
			elbow,
			held,
			act: 0.0,
			arm: [[Quat::IDENTITY; 2]; 2],
			still: self.still
		};
		if let (Some(u), true) = (&self.act.now, self.act.k > 0.0) {
			pose.take_over(u, smooth(0.0, 1.0, self.act.k));
		}
		pose
	}
}

impl Pose {
	/// An acted move over the walk: his feet planted apart, the legs giving as the hips sink.
	fn take_over(
		&mut self,
		u: &Upper,
		k: f32
	) {
		let at = Vec3::new(0.0, -0.02 - u.drop, 0.0);
		for i in 0..2 {
			let side = if i == 0 { -1.0 } else { 1.0 };
			let foot = Vec3::new(side * 0.15, ANKLE - HIP, side * 0.1);
			let from = at + u.pelvis * Vec3::new(side * HIP_OUT, 0.0, 0.0);
			let (r, thigh, knee) = leg(u.pelvis.inverse() * (foot - from));
			self.hip[i] = self.hip[i].slerp(Quat::from_rotation_z(r) * Quat::from_rotation_x(thigh), k);
			self.knee[i] = self.knee[i].slerp(Quat::from_rotation_x(knee), k);
			self.ankle[i] = self.ankle[i].slerp(Quat::from_rotation_x(-thigh - knee), k);
		}
		self.pelvis_at = self.pelvis_at.lerp(at, k);
		self.pelvis = self.pelvis.slerp(u.pelvis, k);
		self.spine = self.spine.slerp(u.spine, k);
		self.neck = self.neck.slerp(u.neck, k);
		self.head = self.head.slerp(u.head, k);
		self.shoulder[0] = self.shoulder[0].slerp(u.shoulder[0], k);
		self.elbow[0] = self.elbow[0].slerp(u.elbow[0], k);
		self.act = k;
		self.arm = [u.shoulder, u.elbow];
	}

	/// Where both hands are in an acted move (left, right), from his feet.
	pub fn hands(&self) -> [Vec3; 2] {
		std::array::from_fn(|i| {
			let side = if i == 0 { -1.0 } else { 1.0 };
			let fore = self.arm[1][i] * Vec3::new(0.0, -0.43, 0.0);
			let arm = self.arm[0][i] * (Vec3::new(0.0, -0.375, 0.0) + fore);
			let shoulder = Vec3::new(side * 0.17, 1.57 - 1.02, -0.045);
			Vec3::Y * HIP
				+ self.pelvis_at + self.pelvis * (Vec3::Y * (1.02 - HIP) + self.spine * (shoulder + arm))
		})
	}
}

/// Put one of his joints where the pose wants it.
pub fn apply(
	p: &Pose,
	j: &Joint,
	t: &mut Transform
) {
	let i = usize::from(j.right);
	let want = match j.kind {
		JointKind::Pelvis => {
			t.translation = Vec3::Y * HIP + p.pelvis_at * (1.0 - p.still);
			p.pelvis
		}
		JointKind::Spine => p.spine,
		JointKind::Neck => p.neck,
		JointKind::Head => p.head,
		JointKind::Hip => p.hip[i],
		JointKind::Knee => p.knee[i],
		JointKind::Ankle => p.ankle[i],
		JointKind::Shoulder => p.shoulder[i],
		JointKind::Elbow => p.elbow[i],
		JointKind::Held => (p.held * j.rest).slerp(p.arm[0][i], p.act),
		JointKind::Grip => j.rest.slerp(p.arm[1][i], p.act)
	};
	t.rotation = want.slerp(j.rest, p.still);
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Where an ankle ends up, from the joints' turns alone.
	fn ankle_at(
		p: &Pose,
		i: usize
	) -> Vec3 {
		let side = if i == 0 { -1.0 } else { 1.0 };
		let shin = p.knee[i] * Vec3::new(0.0, -SHIN, 0.0);
		Vec3::Y * HIP
			+ p.pelvis_at
			+ p.pelvis * (Vec3::new(side * HIP_OUT, 0.0, 0.0) + p.hip[i] * (Vec3::new(0.0, -THIGH, 0.0) + shin))
	}

	#[test]
	fn a_planted_foot_neither_slides_nor_sinks() {
		for v in [0.7f32, 1.35, 2.4, 5.4, 6.3] {
			let mut g = Gait::default();
			let dt = 1.0 / 120.0;
			let mut z = 0.0;
			let mut last: [Option<Vec3>; 2] = [None; 2];
			let mut held = 0;
			for n in 0..1200 {
				z -= v * dt;
				g.step(Vec3::new(0.0, 0.0, z), dt, Mood::Normal);
				if n < 240 {
					continue;
				}
				let p = g.pose(0.0);
				for i in 0..2 {
					let a = ankle_at(&p, i);
					assert!(a.y > ANKLE - 0.02, "{v}: foot {i} under the floor, {a}");
					let u = feet(g.phase, g.v)[i].rem_euclid(1.0);
					let on = u > 0.03 && u < planted(g.v) * 0.6;
					let world = a + Vec3::Z * z;
					if on {
						assert!(a.y < ANKLE + 0.04, "{v}: foot {i} floats, {a}");
						if let Some(l) = last[i] {
							let slip = (world.z - l.z).abs() / (v * dt);
							assert!(slip < 0.12, "{v}: foot {i} slides at {slip:.2} of his speed");
							held += 1;
						}
					}
					last[i] = on.then_some(world);
				}
			}
			assert!(held > 100);
		}
	}

	#[test]
	fn poses_are_whole_and_never_jump() {
		let mut g = Gait::default();
		let (dt, mut z, mut v) = (1.0 / 120.0, 0.0, 0.0f32);
		let mut last: Option<Pose> = None;
		for n in 0..6000 {
			let want = [0.0, 1.35, 5.4, 0.0, 2.4][n / 1200];
			v += (want - v) * 0.05;
			z -= v * dt;
			g.step(Vec3::new(0.0, 0.0, z), dt, Mood::Normal);
			let p = g.pose(0.0);
			for q in [p.pelvis, p.spine, p.neck, p.hip[0], p.hip[1], p.knee[0], p.knee[1], p.shoulder[0], p.elbow[0]] {
				assert!(q.is_finite() && q.is_normalized());
			}
			if let Some(l) = last {
				for i in 0..2 {
					assert!(l.hip[i].angle_between(p.hip[i]) < 0.2, "hip {i} jumps at {n}");
					assert!(l.knee[i].angle_between(p.knee[i]) < 0.3, "knee {i} jumps at {n}");
				}
				assert!(l.spine.angle_between(p.spine) < 0.08, "back jumps at {n}");
			}
			last = Some(p);
		}
	}

	#[test]
	fn being_moved_is_not_walking() {
		let mut g = Gait::default();
		g.step(Vec3::ZERO, 0.016, Mood::Normal);
		g.step(Vec3::X * 50.0, 0.016, Mood::Normal);
		assert!(g.v < 0.01);
	}
}
