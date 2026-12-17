use std::{f32::consts::TAU, sync::Arc};

use super::{Sfx, RATE};
use crate::textures::Rng;

pub(super) fn wav(samples: &[f32]) -> Arc<[u8]> {
	let data = samples.len() as u32 * 2;
	let mut b = Vec::with_capacity(44 + data as usize);
	b.extend_from_slice(b"RIFF");
	b.extend_from_slice(&(36 + data).to_le_bytes());
	b.extend_from_slice(b"WAVEfmt ");
	b.extend_from_slice(&16u32.to_le_bytes());
	b.extend_from_slice(&1u16.to_le_bytes());
	b.extend_from_slice(&1u16.to_le_bytes());
	b.extend_from_slice(&RATE.to_le_bytes());
	b.extend_from_slice(&(RATE * 2).to_le_bytes());
	b.extend_from_slice(&2u16.to_le_bytes());
	b.extend_from_slice(&16u16.to_le_bytes());
	b.extend_from_slice(b"data");
	b.extend_from_slice(&data.to_le_bytes());
	let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
	let gain = 0.9 / peak;
	for s in samples {
		b.extend_from_slice(&(((s * gain).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
	}
	b.into()
}

/// One-pole low-pass coefficient for a cutoff in Hz.
fn lp(fc: f32) -> f32 {
	1.0 - (-TAU * fc / RATE as f32).exp()
}

struct Filt {
	y: f32,
	a: f32
}
impl Filt {
	fn new(fc: f32) -> Self {
		Filt { y: 0.0, a: lp(fc) }
	}
	fn low(
		&mut self,
		x: f32
	) -> f32 {
		self.y += self.a * (x - self.y);
		self.y
	}
	fn high(
		&mut self,
		x: f32
	) -> f32 {
		x - self.low(x)
	}
}

fn buf(secs: f32) -> Vec<f32> {
	vec![0.0; (secs * RATE as f32) as usize]
}

/// A decaying noise hit at `t0`, shaped by low/high cutoffs.
fn hit(
	out: &mut [f32],
	seed: u64,
	t0: f32,
	len: f32,
	decay: f32,
	lo: f32,
	hi: f32,
	amp: f32
) {
	let rng = &mut Rng::new(seed);
	let (mut l, mut h) = (Filt::new(hi), Filt::new(lo));
	let s0 = (t0 * RATE as f32) as usize;
	let n = (len * RATE as f32) as usize;
	for i in 0..n {
		if s0 + i >= out.len() {
			break;
		}
		let t = i as f32 / RATE as f32;
		let attack = (t / 0.002).min(1.0);
		let x = rng.f() * 2.0 - 1.0;
		out[s0 + i] += h.high(l.low(x)) * amp * attack * (-t / decay).exp();
	}
}

/// A decaying sine (a thump or a ring) at `t0`, its pitch sliding by `slide`.
fn tone(
	out: &mut [f32],
	t0: f32,
	len: f32,
	decay: f32,
	freq: f32,
	slide: f32,
	amp: f32
) {
	let s0 = (t0 * RATE as f32) as usize;
	let n = (len * RATE as f32) as usize;
	let mut ph = 0.0f32;
	for i in 0..n {
		if s0 + i >= out.len() {
			break;
		}
		let t = i as f32 / RATE as f32;
		let f = freq * (1.0 + slide * (-t / decay).exp() - slide);
		ph += TAU * f / RATE as f32;
		let attack = (t / 0.003).min(1.0);
		out[s0 + i] += ph.sin() * amp * attack * (-t / decay).exp();
	}
}
pub(super) fn synth(
	s: Sfx,
	rng: &mut Rng
) -> Vec<f32> {
	match s {
		Sfx::StepConcrete => step_concrete(rng),
		Sfx::StepGrass => step_grass(rng),
		Sfx::BootStep => boot_step(rng),
		Sfx::Land => land(rng),
		Sfx::Glass => glass(rng),
		Sfx::Bang => bang(rng),
		Sfx::Shutter => shutter(rng),
		Sfx::Drawer => drawer(rng),
		Sfx::Paper => paper(rng),
		Sfx::Creak => creak(rng),
		Sfx::Clank => clank(rng),
		Sfx::Chain => chain(rng),
		Sfx::Click => click(rng),
		Sfx::Beep => beep(rng),
		Sfx::Thud => thud(rng),
		Sfx::Siren => siren(rng),
		Sfx::Chirp => chirp(rng),
		Sfx::Burst => burst(rng),
		Sfx::Hiss => hiss(rng),
		Sfx::Zap => zap(rng),
		Sfx::Smash => smash(rng),
		Sfx::Radio => radio(rng)
	}
}

fn step_concrete(rng: &mut Rng) -> Vec<f32> {
	// A soft, muffled sole on concrete: mostly low thud, a faint scuff.
	let mut o = buf(0.25);
	tone(&mut o, 0.0, 0.15, 0.035, rng.range(70.0, 90.0), 0.0, 0.6);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.12, 0.025, 120.0, 900.0, 0.5);
	hit(
		&mut o,
		rng.below(1 << 30) as u64,
		rng.range(0.03, 0.06),
		0.1,
		0.03,
		600.0,
		2200.0,
		0.06
	);
	o
}

fn step_grass(rng: &mut Rng) -> Vec<f32> {
	// A gentle swish of grass and a soft press into the soil.
	let mut o = buf(0.3);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.25, 0.07, 500.0, 2500.0, 0.35);
	hit(&mut o, rng.below(1 << 30) as u64, 0.04, 0.2, 0.05, 1500.0, 4000.0, 0.08);
	tone(&mut o, 0.0, 0.12, 0.035, 65.0, 0.0, 0.5);
	o
}

fn boot_step(rng: &mut Rng) -> Vec<f32> {
	// A heavy man in work boots: a deep thump you feel, then the heel and sole.
	let mut o = buf(0.4);
	tone(&mut o, 0.0, 0.22, 0.05, rng.range(48.0, 60.0), 0.35, 1.0);
	tone(&mut o, 0.0, 0.15, 0.04, rng.range(85.0, 110.0), 0.25, 0.6);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.07, 0.012, 300.0, 3000.0, 1.1);
	// The heel, then the sole.
	hit(
		&mut o,
		rng.below(1 << 30) as u64,
		rng.range(0.05, 0.08),
		0.06,
		0.012,
		600.0,
		4500.0,
		0.6
	);
	o
}

fn land(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(0.5);
	tone(&mut o, 0.0, 0.35, 0.08, 55.0, 0.5, 1.0);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.3, 0.05, 150.0, 2500.0, 0.8);
	o
}

fn glass(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(1.6);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.4, 0.08, 800.0, 12000.0, 1.0);
	tone(&mut o, 0.0, 0.2, 0.05, 90.0, 0.3, 0.6);
	// Shards: lots of little high pings, tumbling down.
	for _ in 0..70 {
		let t = rng.f().powi(2) * 1.2;
		tone(
			&mut o,
			t,
			0.25,
			rng.range(0.02, 0.09),
			rng.range(2500.0, 7500.0),
			0.0,
			rng.range(0.05, 0.25)
		);
	}
	for _ in 0..25 {
		hit(
			&mut o,
			rng.below(1 << 30) as u64,
			rng.range(0.1, 1.3),
			0.05,
			0.01,
			2000.0,
			12000.0,
			0.3
		);
	}
	o
}

fn bang(rng: &mut Rng) -> Vec<f32> {
	// A string of cracks, each with a boomy tail, and an echo off the walls.
	let mut o = buf(2.6);
	let mut t = 0.0;
	for k in 0..rng.range(5.0, 8.0) as usize {
		let a = if k == 0 { 1.0 } else { rng.range(0.5, 0.9) };
		hit(&mut o, rng.below(1 << 30) as u64, t, 0.3, 0.025, 100.0, 9000.0, a);
		tone(&mut o, t, 0.3, 0.06, rng.range(60.0, 90.0), 0.6, a * 0.6);
		t += rng.range(0.06, 0.22);
	}
	let dry = o.clone();
	for (delay, g) in [(0.11, 0.35), (0.27, 0.22), (0.45, 0.12)] {
		let d = (delay * RATE as f32) as usize;
		let mut f = Filt::new(1800.0);
		for i in d..o.len() {
			o[i] += f.low(dry[i - d]) * g;
		}
	}
	o
}

fn shutter(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(0.2);
	hit(
		&mut o,
		rng.below(1 << 30) as u64,
		0.0,
		0.03,
		0.004,
		1500.0,
		12000.0,
		1.0
	);
	hit(
		&mut o,
		rng.below(1 << 30) as u64,
		0.07,
		0.03,
		0.005,
		1200.0,
		10000.0,
		0.7
	);
	tone(&mut o, 0.0, 0.05, 0.01, 3200.0, 0.0, 0.15);
	o
}

fn drawer(rng: &mut Rng) -> Vec<f32> {
	// Steel runners: a rough metallic slide, then the stop.
	let mut o = buf(0.9);
	let mut lo = Filt::new(2600.0);
	let mut hi = Filt::new(900.0);
	let n = (0.55 * RATE as f32) as usize;
	let mut wobble = 0.0f32;
	for (i, s) in o.iter_mut().enumerate().take(n) {
		let t = i as f32 / RATE as f32;
		wobble += (rng.f() - 0.5) * 0.02;
		wobble *= 0.999;
		let grind = 0.5 + 0.5 * (TAU * 38.0 * t + wobble * 40.0).sin().abs();
		let env = (t / 0.05).min(1.0) * (1.0 - t / 0.55);
		*s += hi.high(lo.low(rng.f() * 2.0 - 1.0)) * grind * env * 0.6;
	}
	hit(&mut o, rng.below(1 << 30) as u64, 0.55, 0.2, 0.03, 200.0, 3000.0, 0.9);
	for f in [420.0, 1130.0, 2270.0] {
		tone(&mut o, 0.55, 0.3, 0.08, f, 0.0, 0.18);
	}
	o
}

fn paper(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(0.6);
	for _ in 0..14 {
		hit(
			&mut o,
			rng.below(1 << 30) as u64,
			rng.range(0.0, 0.45),
			0.08,
			rng.range(0.01, 0.03),
			2500.0,
			11000.0,
			rng.range(0.3, 0.8)
		);
	}
	o
}

fn creak(rng: &mut Rng) -> Vec<f32> {
	// Rusty hinge: stick-slip pulses of a resonant tone, the pitch wandering.
	let mut o = buf(1.6);
	let n = (1.1 * RATE as f32) as usize;
	let mut ph = 0.0f32;
	let mut res = Filt::new(1400.0);
	for (i, s) in o.iter_mut().enumerate().take(n) {
		let t = i as f32 / RATE as f32;
		let f = 190.0 + 70.0 * (t * 3.1).sin() + 40.0 * (t * 7.7).sin();
		ph += f / RATE as f32;
		let pulse = if ph.fract() < 0.12 { 1.0 } else { -0.15 };
		let env = (t / 0.08).min(1.0) * (1.0 - t / 1.1).max(0.0);
		*s += res.low(pulse) * env;
	}
	hit(&mut o, rng.below(1 << 30) as u64, 1.12, 0.3, 0.05, 120.0, 2500.0, 0.9);
	tone(&mut o, 1.12, 0.4, 0.1, 70.0, 0.0, 0.5);
	o
}

fn clank(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(0.5);
	let base = rng.range(380.0, 520.0);
	for (m, a) in [(1.0f32, 0.5), (2.76, 0.3), (5.4, 0.18), (8.9, 0.08)] {
		tone(&mut o, 0.0, 0.5, 0.12 / m.sqrt(), base * m, 0.0, a);
	}
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.03, 0.005, 800.0, 8000.0, 0.5);
	o
}

fn chain(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(1.4);
	for _ in 0..16 {
		let t = rng.range(0.0, 0.8);
		let base = rng.range(1200.0, 2600.0);
		tone(&mut o, t, 0.15, 0.03, base, 0.0, 0.35);
		tone(&mut o, t, 0.15, 0.02, base * 2.3, 0.0, 0.15);
		hit(&mut o, rng.below(1 << 30) as u64, t, 0.02, 0.004, 1500.0, 9000.0, 0.3);
	}
	// The roll-up door shuddering in its frame.
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 1.0, 0.2, 60.0, 900.0, 0.7);
	tone(&mut o, 0.0, 0.8, 0.2, 48.0, 0.0, 0.5);
	o
}

fn click(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(0.08);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.02, 0.003, 1000.0, 9000.0, 1.0);
	hit(
		&mut o,
		rng.below(1 << 30) as u64,
		0.025,
		0.02,
		0.003,
		1500.0,
		9000.0,
		0.5
	);
	o
}

fn beep(_rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(0.4);
	for t in [0.0, 0.16] {
		let s0 = (t * RATE as f32) as usize;
		for i in 0..(0.09 * RATE as f32) as usize {
			let x = i as f32 / RATE as f32;
			o[s0 + i] += if (TAU * 1900.0 * x).sin() > 0.0 { 0.3 } else { -0.3 };
		}
	}
	o
}

fn thud(rng: &mut Rng) -> Vec<f32> {
	// A huge, dull impact: sheet steel giving way, the car ringing, then settling.
	let mut o = buf(3.2);
	tone(&mut o, 0.0, 1.6, 0.35, 38.0, 0.8, 1.3);
	tone(&mut o, 0.0, 0.9, 0.18, 70.0, 0.5, 0.9);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.6, 0.09, 60.0, 1800.0, 1.6);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.25, 0.03, 900.0, 7000.0, 0.7);
	// The car ringing like a struck bin, and the cables slapping.
	for (f, a) in [(183.0, 0.18), (247.0, 0.12), (391.0, 0.08)] {
		tone(&mut o, 0.01, 2.4, 0.7, f, 0.02, a);
	}
	for k in 0..5 {
		let t = 0.35 + k as f32 * rng.range(0.12, 0.3);
		hit(
			&mut o,
			rng.below(1 << 30) as u64,
			t,
			0.2,
			0.04,
			300.0,
			4000.0,
			0.25 / (1.0 + k as f32)
		);
	}
	o
}

fn siren(_rng: &mut Rng) -> Vec<f32> {
	// A wailing siren a way off: a sweeping tone, a little muffled.
	let mut o = buf(9.0);
	let mut ph = 0.0f32;
	let mut lp = 0.0f32;
	for (i, v) in o.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		let f = 950.0 + 420.0 * (t * TAU / 4.5).sin();
		ph += TAU * f / RATE as f32;
		let x = ph.sin() + 0.35 * (ph * 2.0).sin() + 0.15 * (ph * 3.0).sin();
		lp += (x - lp) * 0.25;
		let env = (t / 1.5).min(1.0) * ((9.0 - t) / 1.5).clamp(0.0, 1.0);
		*v = lp * 0.28 * env;
	}
	o
}

fn chirp(rng: &mut Rng) -> Vec<f32> {
	// Squelch, a two-note chirp, squelch tail.
	let mut o = buf(0.45);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.05, 0.03, 900.0, 5000.0, 0.35);
	let (a, b) = if rng.chance(0.5) {
		(1250.0, 1650.0)
	} else {
		(1650.0, 1250.0)
	};
	for (t, f) in [(0.05, a), (0.13, b)] {
		let s0 = (t * RATE as f32) as usize;
		let n = (0.07 * RATE as f32) as usize;
		for i in 0..n {
			let x = i as f32 / RATE as f32;
			let env = (i as f32 / 60.0).min(1.0) * (1.0 - i as f32 / n as f32).powf(0.3);
			o[s0 + i] += (TAU * f * x).sin() * 0.22 * env;
		}
	}
	hit(&mut o, rng.below(1 << 30) as u64, 0.22, 0.12, 0.08, 900.0, 5000.0, 0.25);
	o
}

fn burst(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(4.5);
	// The bang of the joint going.
	tone(&mut o, 0.0, 0.4, 0.08, 55.0, 0.5, 1.0);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.2, 0.05, 60.0, 3000.0, 1.0);
	// Then the steam: a loud broad roar that slowly eases.
	hit(&mut o, rng.below(1 << 30) as u64, 0.02, 4.4, 2.5, 1500.0, 12000.0, 0.9);
	hit(&mut o, rng.below(1 << 30) as u64, 0.02, 4.4, 2.0, 300.0, 2500.0, 0.5);
	o
}

fn hiss(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(5.2);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 5.2, 6.0, 1500.0, 11000.0, 0.6);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 5.2, 6.0, 400.0, 2000.0, 0.3);
	o
}

fn zap(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(0.25);
	// The tube striking: a crackle and a short mains buzz.
	hit(
		&mut o,
		rng.below(1 << 30) as u64,
		0.0,
		0.05,
		0.012,
		2000.0,
		12000.0,
		0.5
	);
	for h in 1..5 {
		tone(&mut o, 0.0, 0.22, 0.12, 100.0 * h as f32, 0.0, 0.2 / h as f32);
	}
	o
}

fn smash(rng: &mut Rng) -> Vec<f32> {
	let mut o = buf(2.6);
	// The axe: a dull thump into the frame.
	tone(&mut o, 0.0, 0.3, 0.06, 62.0, 0.6, 1.0);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.12, 0.03, 80.0, 1400.0, 0.9);
	// The pane giving way: a bright, ragged crash.
	hit(
		&mut o,
		rng.below(1 << 30) as u64,
		0.012,
		0.6,
		0.11,
		1500.0,
		14000.0,
		1.0
	);
	hit(&mut o, rng.below(1 << 30) as u64, 0.03, 0.4, 0.06, 3000.0, 16000.0, 0.7);
	for _ in 0..14 {
		// Big pieces cracking off.
		let t = rng.range(0.0, 0.18);
		tone(
			&mut o,
			t,
			0.35,
			rng.range(0.05, 0.14),
			rng.range(1800.0, 4200.0),
			0.0,
			rng.range(0.15, 0.35)
		);
	}
	// Shards raining down and tinkling as they land, thinning out.
	for _ in 0..140 {
		let t = 0.12 + rng.f().powf(1.8) * 1.9;
		tone(
			&mut o,
			t,
			0.3,
			rng.range(0.015, 0.08),
			rng.range(2600.0, 9000.0),
			0.0,
			rng.range(0.03, 0.18) * (1.0 - t / 2.2)
		);
		if rng.chance(0.5) {
			hit(
				&mut o,
				rng.below(1 << 30) as u64,
				t,
				0.03,
				0.006,
				2500.0,
				14000.0,
				rng.range(0.05, 0.2)
			);
		}
	}
	// Bigger chunks hitting the floor.
	for _ in 0..6 {
		let t = rng.range(0.35, 0.9);
		hit(
			&mut o,
			rng.below(1 << 30) as u64,
			t,
			0.08,
			0.02,
			600.0,
			9000.0,
			rng.range(0.3, 0.5)
		);
		tone(&mut o, t, 0.2, 0.05, rng.range(1200.0, 2500.0), 0.0, 0.2);
	}
	o
}

fn radio(rng: &mut Rng) -> Vec<f32> {
	// Squelch, a burst of garbled voice-band static, squelch.
	let mut o = buf(1.1);
	hit(&mut o, rng.below(1 << 30) as u64, 0.0, 0.08, 0.04, 400.0, 6000.0, 0.8);
	let mut lo = Filt::new(2800.0);
	let mut hi = Filt::new(500.0);
	for i in (0.1 * RATE as f32) as usize..(0.85 * RATE as f32) as usize {
		let t = i as f32 / RATE as f32;
		let syllable = (0.5 + 0.5 * (t * 23.0).sin() * (t * 7.3).sin()).max(0.0);
		o[i] += hi.high(lo.low(rng.f() * 2.0 - 1.0)) * syllable * 0.7;
	}
	hit(&mut o, rng.below(1 << 30) as u64, 0.87, 0.12, 0.05, 400.0, 6000.0, 0.8);
	o
}
