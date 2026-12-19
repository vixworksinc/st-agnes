//! Driving the van: an engine, a gearbox, four tyres that only hold so much, and the weight
//! moving about on them. And what there is to hit.

use bevy::prelude::*;

use super::{
	roads::{net, Leg, Pt},
	Journey
};

const MASS: f32 = 1_750.0;
const TURN: f32 = 2_900.0;
/// The axles, ahead of and behind the middle of the weight.
const AHEAD: f32 = 1.34;
const BEHIND: f32 = 1.48;
const TALL: f32 = 0.66;
const WHEEL: f32 = 0.325;
const G: f32 = 9.81;
const GEARS: [f32; 4] = [2.80, 1.53, 1.0, 0.71];
const FINAL: f32 = 4.0;
const IDLE: f32 = 780.0;
const REDLINE: f32 = 5_700.0;
/// Hitting something faster than this (m/s) is a crash.
const HARD: f32 = 6.0;

/// What the pedals and the wheel are doing. (-1 left to 1 right.)
#[derive(Clone, Copy, Default, Debug)]
pub struct Feet {
	pub go:    f32,
	pub stop:  f32,
	pub steer: f32,
	pub hand:  bool
}

#[derive(Clone, Debug)]
pub struct Van {
	/// On the map: the middle of its wheelbase, on the ground.
	pub at:     Vec2,
	pub y:      f32,
	pub yaw:    f32,
	/// Its speed ahead and to its right, and how fast it's turning (left is more).
	pub u:      f32,
	pub v:      f32,
	pub spin:   f32,
	/// The front wheels (right is more), and how hard the pedals are down.
	pub steer:  f32,
	pub go:     f32,
	pub stop:   f32,
	pub gear:   usize,
	pub back:   bool,
	pub rpm:    f32,
	shift:      f32,
	/// How it's leaning on its springs, and how fast that's changing.
	pub pitch:  Vec2,
	pub roll:   Vec2,
	/// The hill it's on.
	pub grade:  f32,
	pub heave:  Vec2,
	pub rolled: f32,
	/// How much the tyres are sliding (0..1), and is it on tarmac?
	pub slide:  f32,
	pub tarmac: bool,
	pub dirt:   bool,
	accel:      Vec2
}

impl Default for Van {
	fn default() -> Self {
		Van {
			at:     Vec2::ZERO,
			y:      0.0,
			yaw:    0.0,
			u:      0.0,
			v:      0.0,
			spin:   0.0,
			steer:  0.0,
			go:     0.0,
			stop:   0.0,
			gear:   0,
			back:   false,
			rpm:    IDLE,
			shift:  0.0,
			pitch:  Vec2::ZERO,
			roll:   Vec2::ZERO,
			grade:  0.0,
			heave:  Vec2::ZERO,
			rolled: 0.0,
			slide:  0.0,
			tarmac: true,
			dirt:   false,
			accel:  Vec2::ZERO
		}
	}
}

/// The way something facing `yaw` points, on the map.
pub fn ahead(yaw: f32) -> Vec2 {
	Vec2::new(-yaw.sin(), -yaw.cos())
}

pub fn yaw_of(t: Vec2) -> f32 {
	(-t.x).atan2(-t.y)
}

fn right(yaw: f32) -> Vec2 {
	let f = ahead(yaw);
	Vec2::new(-f.y, f.x)
}

/// The engine's pull (N m) flat out.
fn torque(rpm: f32) -> f32 {
	let x = (rpm - 3_900.0) / 3_900.0;
	(228.0 * (1.0 - 0.62 * x * x)).max(0.0) * if rpm > REDLINE { 0.0 } else { 1.0 }
}

impl Van {
	pub fn put(
		&mut self,
		p: &Pt,
		speed: f32
	) {
		*self = Van {
			at: p.flat(),
			y: p.p.y,
			yaw: yaw_of(p.t),
			u: speed,
			gear: match speed {
				s if s > 24.0 => 3,
				s if s > 15.0 => 2,
				s if s > 8.0 => 1,
				_ => 0
			},
			..default()
		};
	}

	pub fn speed(&self) -> f32 {
		Vec2::new(self.u, self.v).length()
	}

	/// The way it's going, on the map.
	pub fn vel(&self) -> Vec2 {
		ahead(self.yaw) * self.u + right(self.yaw) * self.v
	}

	pub fn turn(&self) -> Quat {
		Quat::from_euler(EulerRot::YXZ, self.yaw, self.grade + self.pitch.x, -self.roll.x)
	}

	/// One moment of it.
	pub fn step(
		&mut self,
		feet: Feet,
		wet: f32,
		dt: f32
	) {
		// (The first frame of all takes no time.)
		if dt < 1e-6 {
			return;
		}
		// ---- feet and hands: neither's instant.
		let ease = |now: f32, to: f32, rate: f32| now + (to - now).clamp(-rate * dt, rate * dt);
		self.go = ease(self.go, feet.go, if feet.go > self.go { 2.6 } else { 6.0 });
		self.stop = ease(self.stop, feet.stop, if feet.stop > self.stop { 3.4 } else { 8.0 });
		// The faster you're going the less you'd dare turn it: up to what the tyres would hold.
		let most = ((AHEAD + BEHIND) * 8.2 / (self.u * self.u).max(1.0)).atan().min(0.60) + 0.012;
		let to = feet.steer.clamp(-1.0, 1.0) * most;
		let rate = if to.abs() < self.steer.abs() || to * self.steer < 0.0 { 1.5 } else { 0.95 };
		self.steer = ease(self.steer, to, rate * (1.0 - 0.45 * (self.u / 40.0).clamp(0.0, 1.0)));

		// ---- forwards or back: stopped with the brake held, it goes into reverse.
		let grip = if self.dirt { 0.70 - 0.12 * wet } else if self.tarmac { 1.02 - 0.22 * wet } else { 0.52 - 0.08 * wet };
		let dir = if self.back { -1.0 } else { 1.0 };
		let along = self.u * dir;

		// ---- engine and gearbox
		let ratio = if self.back { 2.9 } else { GEARS[self.gear] } * FINAL;
		let wheel_rpm = along.max(0.0) / WHEEL * ratio * 9.549;
		let want = wheel_rpm.max(IDLE + 1_500.0 * self.go * (1.0 - along / 9.0).clamp(0.0, 1.0));
		self.rpm += (want - self.rpm) * (dt * 14.0).min(1.0);
		self.shift = (self.shift - dt).max(0.0);
		if !self.back && self.shift <= 0.0 {
			let high = 2_300.0 + 2_900.0 * self.go;
			let low = 1_250.0 + 1_500.0 * self.go;
			if wheel_rpm > high && self.gear + 1 < GEARS.len() {
				self.gear += 1;
				self.shift = 0.45;
			} else if self.gear > 0 && wheel_rpm < low && wheel_rpm * GEARS[self.gear - 1] / GEARS[self.gear] < 4_900.0 {
				self.gear -= 1;
				self.shift = 0.45;
			}
		}
		let cut = if self.shift > 0.25 { 0.25 } else { 1.0 };
		// (The converter gives it more as it pulls away.)
		let pull = torque(self.rpm) * self.go * cut * (1.0 + 0.75 * (1.0 - along / 8.0).clamp(0.0, 1.0)) * ratio * 0.86 / WHEEL;
		// It creeps in gear with your feet off.
		let creep = if self.go < 0.02 && self.stop < 0.05 { (1.6 - along).clamp(0.0, 1.0) * 1_000.0 } else { 0.0 };
		let coast = if self.go < 0.05 && along > 2.0 { (wheel_rpm / 5_000.0) * 46.0 * ratio / WHEEL } else { 0.0 };

		// ---- the weight on each axle
		let long = AHEAD + BEHIND;
		let shift = MASS * self.accel.x * TALL / long;
		let front = (MASS * G * BEHIND / long - shift).max(1_500.0);
		let rear = (MASS * G * AHEAD / long + shift).max(1_500.0);

		let drive = (pull + creep - coast) * dir;
		let brake = self.stop * 1.05 * MASS * G;
		let (mut bf, mut br) = (brake * 0.64, brake * 0.36);
		// (Anti-lock: never more than the tyres have.)
		bf = bf.min(front * grip * 0.97);
		br = br.min(rear * grip * 0.97);
		if feet.hand {
			br = rear * grip * 1.0;
		}
		let drag = 0.5 * 1.22 * 0.36 * 2.7 * self.u * self.u.abs();
		let roll = MASS * G * if self.dirt { 0.032 } else if self.tarmac { 0.014 } else { 0.085 };
		let hill = MASS * G * self.grade.sin();
		let sign = if self.u.abs() > 0.02 { self.u.signum() } else { 0.0 };

		// ---- sideways: how far each end's tyres are off the way they're going
		let quick = smooth(1.2, 4.0, self.u.abs());
		let safe = self.u.abs().max(2.0);
		// (v and the turn are to the right and the left.)
		let turning = -self.spin;
		let af = ((self.v + AHEAD * turning) / safe).atan() - self.steer * self.u.signum();
		let ar = ((self.v - BEHIND * turning) / safe).atan();
		let hold = |a: f32, load: f32, used: f32| {
			let left = (1.0 - (used / (load * grip)).clamp(-0.98, 0.98).powi(2)).sqrt();
			-load * grip * left * (1.45 * (8.2 * a).atan()).sin()
		};
		let fy = hold(af, front, bf);
		let ry = hold(ar, rear, drive.abs().min(rear * grip) + br) * if feet.hand && self.u.abs() > 4.0 { 0.45 } else { 1.0 };
		let over = ((af.abs().max(ar.abs()) - 0.12) / 0.2).clamp(0.0, 1.0) * quick;
		let locked = if feet.hand && self.u.abs() > 3.0 { 0.8 } else { 0.0 };
		self.slide += (over.max(locked) - self.slide) * (dt * 12.0).min(1.0);

		let drive = drive.clamp(-rear * grip, rear * grip);
		let fx = drive - drag - hill - sign * roll - fy * self.steer.sin() * 0.6;
		let brakes = bf + br;
		let mut u = self.u + (fx / MASS - turning * -self.v * 1.0) * dt;
		// (Brakes stop it: they don't push it back.)
		let slow = brakes / MASS * dt;
		u = if u.abs() <= slow { 0.0 } else { u - u.signum() * slow };
		if self.u != 0.0 && u * self.u < 0.0 && self.go < 0.02 && creep == 0.0 {
			u = 0.0;
		}
		let ax = (u - self.u) / dt;
		let ay = (fy * self.steer.cos() + ry) / MASS;
		let mut v = self.v + (ay - self.u * turning) * dt;
		let mut turning = turning + (fy * self.steer.cos() * AHEAD - ry * BEHIND) / TURN * dt;
		// At a walk the wheels simply lead it round.
		let led = u * self.steer.tan() / long;
		turning = led + (turning - led) * quick_mix(quick, dt);
		v = (led * BEHIND) * (1.0 - quick) + v * quick;
		self.u = u;
		self.v = v;
		self.spin = -turning;
		self.yaw += self.spin * dt;
		self.at += self.vel() * dt;
		self.rolled += self.u * dt / WHEEL;
		self.accel = Vec2::new(ax.clamp(-12.0, 12.0), ay.clamp(-12.0, 12.0));

		// ---- on its springs
		let spring = |s: &mut Vec2, to: f32, k: f32, c: f32| {
			s.y += ((to - s.x) * k - s.y * c) * dt;
			s.x += s.y * dt;
		};
		spring(&mut self.pitch, self.accel.x * 0.0052, 62.0, 8.5);
		spring(&mut self.roll, -self.accel.y * 0.0085, 55.0, 7.5);
		// The road's own unevenness: worse on grass.
		let s = self.rolled * WHEEL;
		let rough = if self.dirt { 0.013 } else if self.tarmac { 0.0022 } else { 0.016 };
		let bump = ((s * 1.9).sin() + (s * 3.7 + 1.0).sin() * 0.7 + (s * 0.61).sin() * 1.3) * rough * (self.u.abs() / 12.0).min(1.0);
		spring(&mut self.heave, bump, 260.0, 14.0);
		if !self.tarmac || self.dirt {
			self.roll.y += (s * 2.3).sin() * 0.5 * dt * (self.u.abs() / 8.0).min(1.5);
		}
	}

	/// Which way to go, from the keys.
	pub fn shifter(
		&mut self,
		forward: bool,
		backward: bool
	) -> (f32, f32) {
		if self.back {
			if forward && self.u.abs() < 0.8 {
				self.back = false;
				self.gear = 0;
			}
			(backward as u8 as f32 * 0.6, forward as u8 as f32)
		} else {
			if backward && !forward && self.u < 0.35 {
				self.back = true;
			}
			(forward as u8 as f32, backward as u8 as f32)
		}
	}

	/// Stand it on the ground, and keep it out of what's solid. How hard it hit, if it did.
	pub fn ground(
		&mut self,
		extra: &[Block]
	) -> Option<f32> {
		let n = net();
		let f = ahead(self.yaw);
		let y = |p: Vec2| n.ground(p, self.y).y;
		let (a, b) = (y(self.at + f * 1.4), y(self.at - f * 1.4));
		self.y += ((a + b) * 0.5 - self.y).clamp(-0.4, 0.4);
		self.grade = ((a - b) / 2.8).atan();
		let g = n.ground(self.at, self.y);
		self.tarmac = g.tarmac;
		self.dirt = g.dirt;
		let mut hit: Option<f32> = None;
		for c in corners(self.at, self.yaw, 2.36, 2.34, 0.9) {
			let free = n.ground(c, self.y).free;
			if free >= 0.0 {
				continue;
			}
			// Back the way that's clear.
			let e = 0.3;
			let g = |p: Vec2| n.ground(p, self.y).free;
			let out = Vec2::new(g(c + Vec2::X * e) - g(c - Vec2::X * e), g(c + Vec2::Y * e) - g(c - Vec2::Y * e)).normalize_or(f * -self.u.signum());
			self.shove(out, (-free).min(0.6), &mut hit);
		}
		for b in extra {
			for (p, r) in circles(self.at, self.yaw) {
				let d = p - b.nearest(p);
				let len = d.length();
				if len < r {
					let out = if len > 0.01 { d / len } else { (self.at - b.at).normalize_or(Vec2::X) };
					// (What it hits may be moving.)
					let rel = self.vel() - b.vel;
					let into = -rel.dot(out);
					self.at += out * (r - len);
					if into > 0.0 {
						hit = Some(hit.unwrap_or(0.0).max(into));
						let vel = self.vel() + out * into * 1.1;
						self.u = vel.dot(ahead(self.yaw));
						self.v = vel.dot(right(self.yaw));
					}
				}
			}
		}
		hit
	}

	fn shove(
		&mut self,
		out: Vec2,
		by: f32,
		hit: &mut Option<f32>
	) {
		self.at += out * by;
		let into = -self.vel().dot(out);
		if into > 0.0 {
			*hit = Some(hit.unwrap_or(0.0).max(into));
			// Scrapes along it.
			let vel = (self.vel() + out * into * 1.12) * 0.985;
			self.u = vel.dot(ahead(self.yaw));
			self.v = vel.dot(right(self.yaw));
			self.spin *= 0.6;
		}
	}
}

/// Was that a crash, or a scrape?
pub fn crash(hit: f32) -> bool {
	hit > HARD
}

fn smooth(
	a: f32,
	b: f32,
	x: f32
) -> f32 {
	let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

fn quick_mix(
	quick: f32,
	dt: f32
) -> f32 {
	// Entirely its own at speed; at a walk it follows the wheels within a tenth of a second.
	1.0 - (1.0 - quick) * (dt * 30.0).min(1.0)
}

fn corners(
	at: Vec2,
	yaw: f32,
	front: f32,
	back: f32,
	half: f32
) -> [Vec2; 6] {
	let (f, r) = (ahead(yaw), right(yaw));
	[
		at + f * front - r * half,
		at + f * front + r * half,
		at - f * back - r * half,
		at - f * back + r * half,
		at - r * half,
		at + r * half
	]
}

/// The van as three rounds, for hitting cars.
fn circles(
	at: Vec2,
	yaw: f32
) -> [(Vec2, f32); 3] {
	let f = ahead(yaw);
	[(at + f * 1.45, 0.93), (at, 0.93), (at - f * 1.45, 0.93)]
}

/// Something solid by or on the road: a box, turned.
#[derive(Clone, Copy, Debug)]
pub struct Block {
	pub at:   Vec2,
	pub yaw:  f32,
	/// Half its width, and how far it goes ahead and behind.
	pub half: f32,
	pub long: (f32, f32),
	pub vel:  Vec2
}

impl Block {
	/// Something that stays where it is, square to the map: from, to.
	pub fn still(
		a: Vec2,
		b: Vec2
	) -> Self {
		let h = (b - a) * 0.5;
		Block { at: a + h, yaw: 0.0, half: h.x, long: (h.y, h.y), vel: Vec2::ZERO }
	}

	fn nearest(
		&self,
		p: Vec2
	) -> Vec2 {
		let (f, r) = (ahead(self.yaw), right(self.yaw));
		let d = p - self.at;
		self.at + f * d.dot(f).clamp(-self.long.1, self.long.0) + r * d.dot(r).clamp(-self.half, self.half)
	}
}

/// Somebody who knows the way: for trying the road out.
pub fn pilot(
	van: &Van,
	leg: &Leg,
	s: f32,
	lead: Option<(f32, f32)>
) -> Feet {
	let look = 3.6 + van.u.max(0.0) * 0.55;
	let to = super::roads::at(&leg.pts, s + look).flat() - van.at;
	let (f, r) = (ahead(van.yaw), right(van.yaw));
	let angle = to.dot(r).atan2(to.dot(f));
	let wheel = (2.0 * (AHEAD + BEHIND) * angle.sin() / to.length().max(2.0)).atan();
	// As fast as the next hundred and fifty metres allow.
	let mut want = leg.limit_at(s);
	let mut d = 0.0;
	while d < 150.0 {
		let (a, b) = (super::roads::at(&leg.pts, s + d), super::roads::at(&leg.pts, s + d + 8.0));
		let bend = a.t.angle_to(b.t).abs() / 8.0;
		let v = (2.2 / bend.max(1e-4)).sqrt().min(leg.limit_at(s + d));
		want = want.min((v * v + 2.0 * 2.6 * d).sqrt());
		d += 4.0;
	}
	want = want.min((2.0 * 2.2 * (leg.len() - s - 0.6).max(0.0)).sqrt());
	if let Some((gap, speed)) = lead {
		let room = (gap - 4.0 - van.u * 1.2).max(0.0);
		want = want.min((speed * speed + 2.0 * 3.0 * room).sqrt());
	}
	let most = ((AHEAD + BEHIND) * 8.2 / (van.u * van.u).max(1.0)).atan().min(0.60) + 0.012;
	let e = want - van.u;
	Feet {
		go:    (e * 0.5 + 0.12).clamp(0.0, 1.0) * (e > -0.4) as u8 as f32,
		stop:  (-e * 0.45 - 0.1).clamp(0.0, 1.0) + if leg.len() - s < 0.8 { 0.6 } else { 0.0 },
		steer: (wheel / most).clamp(-1.0, 1.0),
		hand:  false
	}
}

/// Where the van is in the world as it's laid out now.
pub fn local(
	j: &Journey,
	p: Vec2
) -> Vec2 {
	p - j.here.at()
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::journey::roads::Net;

	fn run(
		van: &mut Van,
		feet: Feet,
		secs: f32
	) {
		for _ in 0..(secs * 240.0) as usize {
			van.step(feet, 0.0, 1.0 / 240.0);
		}
	}

	#[test]
	fn it_goes_and_stops_like_a_loaded_van() {
		let mut v = Van::default();
		let go = Feet { go: 1.0, ..default() };
		let mut t = 0.0;
		while v.u < 26.8 && t < 40.0 {
			run(&mut v, go, 0.1);
			t += 0.1;
		}
		assert!((8.0..17.0).contains(&t), "0-60 in {t:.1} s");
		run(&mut v, go, 60.0);
		assert!((40.0..58.0).contains(&v.u), "flat out: {:.0} m/s", v.u);
		v.u = 26.8;
		let from = v.at;
		let mut t = 0.0;
		while v.u > 0.1 && t < 20.0 {
			run(&mut v, Feet { stop: 1.0, ..default() }, 0.05);
			t += 0.05;
		}
		let d = v.at.distance(from);
		assert!((32.0..60.0).contains(&d), "60-0 in {d:.0} m");
	}

	#[test]
	fn it_steers_the_way_you_turn_it_and_doesnt_spin() {
		for speed in [4.0f32, 12.0, 28.0] {
			let mut v = Van { u: speed, ..default() };
			run(&mut v, Feet { steer: 1.0, go: 0.3, ..default() }, 2.0);
			// Facing -z, right is +x: a turn to the right is yaw going down.
			assert!(v.yaw < -0.1, "{speed}: yaw {:.2}", v.yaw);
			assert!(v.at.x > 0.2, "{speed}: went to {}", v.at);
			assert!((v.v / v.u.max(1.0)).abs() < 0.35, "{speed}: sliding {:.1} of {:.1}", v.v, v.u);
			run(&mut v, Feet { go: 0.2, ..default() }, 2.5);
			assert!(v.spin.abs() < 0.06, "{speed}: still turning {:.2}", v.spin);
		}
	}

	#[test]
	fn no_time_at_all_does_nothing_to_it() {
		let mut v = Van { u: 20.0, ..default() };
		v.step(Feet { go: 1.0, ..default() }, 0.0, 0.0);
		v.step(Feet { go: 1.0, ..default() }, 0.0, 0.004);
		assert!(v.turn().is_finite() && v.at.is_finite());
	}

	#[test]
	fn it_sits_still_and_backs_up() {
		let mut v = Van::default();
		run(&mut v, Feet { stop: 0.6, ..default() }, 3.0);
		assert!(v.at.length() < 0.05 && v.u.abs() < 0.01);
		let (go, stop) = v.shifter(false, true);
		let _ = (go, stop);
		let (go, stop) = v.shifter(false, true);
		run(&mut v, Feet { go, stop, ..default() }, 2.0);
		assert!(v.u < -1.0 && v.at.y > 1.0, "{} {}", v.u, v.at);
	}

	#[test]
	fn somebody_who_knows_the_way_gets_there_every_time() {
		let n: &Net = net();
		for (i, leg) in n.legs.iter().enumerate() {
			let mut v = Van::default();
			v.put(&leg.pts[0], if i == 0 { 24.0 } else { 0.0 });
			let (mut s, mut t, mut worst) = (0.0f32, 0.0f32, 0.0f32);
			while s < leg.len() - 1.2 && t < 400.0 {
				let feet = pilot(&v, leg, s, None);
				for _ in 0..4 {
					v.step(feet, 0.3, 1.0 / 240.0);
				}
				let hit = v.ground(&[]);
				assert!(hit.is_none(), "leg {i}: hit something at {s:.0} m, {} ({:.1} m/s)", v.at, v.u);
				let (a, d) = leg.nearest(v.at, Some(s));
				s = a;
				worst = worst.max(d);
				t += 1.0 / 60.0;
			}
			println!("leg {i}: {:.0} m in {t:.0} s, {worst:.1} m off at worst", leg.len());
			assert!(t < 399.0, "leg {i}: stuck at {s:.0} of {:.0} m, {}", leg.len(), v.at);
			assert!(worst < 1.9, "leg {i}: {worst:.1} m off the line");
		}
	}
}
