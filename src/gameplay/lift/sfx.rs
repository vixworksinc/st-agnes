//! The lift's small sounds, synthesised: the arrival chime, the door motor and rattle,
//! the car's start and stop, and the cable hum that loops while it rides.

use std::{f32::consts::TAU, sync::Arc};

use bevy::prelude::*;

use super::music::RATE;
use crate::textures::Rng;

#[derive(Resource)]
pub struct LiftSounds {
	pub ding:  Handle<AudioSource>,
	pub doors: Handle<AudioSource>,
	pub start: Handle<AudioSource>,
	pub stop:  Handle<AudioSource>,
	pub hum:   Handle<AudioSource>,
	pub click: Handle<AudioSource>,
	pub buzz:  Handle<AudioSource>
}

pub fn to_wav(samples: &[f32]) -> Vec<u8> {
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
	for s in samples {
		b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
	}
	b
}

fn n(secs: f32) -> usize {
	(secs * RATE as f32) as usize
}

fn t(i: usize) -> f32 {
	i as f32 / RATE as f32
}

/// The two-tone chime of a car arriving: a bell on E6, then C6, each ringing out.
pub fn ding() -> Vec<f32> {
	let mut out = vec![0.0; n(1.9)];
	for (when, f, amp) in [(0.0, 1318.5, 0.6), (0.34, 1046.5, 0.55)] {
		let s0 = n(when);
		for i in 0..n(1.5) {
			let tt = t(i);
			let env = (1.0 - (-tt * 900.0).exp()) * (-tt * 3.2).exp();
			let v = (TAU * f * tt).sin()
				+ 0.35 * (TAU * f * 2.76 * tt).sin() * (-tt * 9.0).exp()
				+ 0.15 * (TAU * f * 5.4 * tt).sin() * (-tt * 20.0).exp();
			if s0 + i < out.len() {
				out[s0 + i] += v * env * amp;
			}
		}
	}
	out
}

/// Doors on a motor: a whine that rises and settles, a runner's rumble, a soft thump at the end.
pub fn doors() -> Vec<f32> {
	let mut rng = Rng::new(404);
	let len = 1.6;
	let mut lo = 0.0f32;
	(0..n(len + 0.3))
		.map(|i| {
			let tt = t(i);
			let k = (tt / len).min(1.0);
			let motor = (TAU * (95.0 + 60.0 * (k * std::f32::consts::PI).sin()) * tt).sin() * 0.25
				+ (TAU * (380.0 + 220.0 * (k * std::f32::consts::PI).sin()) * tt).sin() * 0.05;
			let w = rng.f() * 2.0 - 1.0;
			lo += (w - lo) * 0.08;
			let rumble = lo * 0.5 * (0.5 + 0.5 * (TAU * 7.0 * tt).sin());
			let env = if tt < len { (tt / 0.12).min(1.0) } else { 0.0 };
			let thump = if tt >= len - 0.02 {
				(-(tt - len + 0.02) * 40.0).exp() * (TAU * 70.0 * tt).sin() * 0.7
			} else {
				0.0
			};
			(motor + rumble) * env + thump
		})
		.collect()
}

/// The car pulling away: a clunk and the motor winding up.
pub fn start() -> Vec<f32> {
	(0..n(1.3))
		.map(|i| {
			let tt = t(i);
			let clunk = (-tt * 22.0).exp() * (TAU * 58.0 * tt).sin() * 0.8;
			let wind = (1.0 - (-tt * 3.0).exp()) * (TAU * (50.0 + 30.0 * tt) * tt).sin() * 0.3;
			clunk + wind
		})
		.collect()
}

/// The car settling at a floor: the motor dies away and it bumps.
pub fn stop() -> Vec<f32> {
	(0..n(1.2))
		.map(|i| {
			let tt = t(i);
			let wind = (-tt * 3.0).exp() * (TAU * (80.0 - 25.0 * tt) * tt).sin() * 0.3;
			let bump = if tt > 0.55 {
				(-(tt - 0.55) * 26.0).exp() * (TAU * 52.0 * tt).sin() * 0.8
			} else {
				0.0
			};
			wind + bump
		})
		.collect()
}

/// A loop (whole cycles, so it never clicks): motor hum, cable whine, a faint rattle.
pub fn hum() -> Vec<f32> {
	let len = n(2.0);
	let mut rng = Rng::new(77);
	let mut lo = 0.0f32;
	let noise: Vec<f32> = (0..len)
		.map(|_| {
			let w = rng.f() * 2.0 - 1.0;
			lo += (w - lo) * 0.03;
			lo
		})
		.collect();
	(0..len)
		.map(|i| {
			let tt = t(i);
			let loop_t = len as f32 / RATE as f32;
			let fade = ((i as f32) / 2000.0).min(((len - i) as f32) / 2000.0).min(1.0);
			let _ = loop_t;
			let v = 0.4 * (TAU * 56.0 * tt).sin()
				+ 0.2 * (TAU * 112.0 * tt).sin()
				+ 0.06 * (TAU * 840.0 * tt).sin()
				+ 0.5 * noise[i];
			v * (0.8 + 0.2 * (TAU * 1.0 * tt).sin()) * fade.max(0.0)
		})
		.collect()
}

/// A button: a dry click.
pub fn click() -> Vec<f32> {
	(0..n(0.12))
		.map(|i| {
			let tt = t(i);
			(-tt * 70.0).exp() * ((TAU * 1900.0 * tt).sin() * 0.5 + (TAU * 420.0 * tt).sin() * 0.4)
		})
		.collect()
}

/// A dead button: a low flat buzz.
pub fn buzz() -> Vec<f32> {
	(0..n(0.25))
		.map(|i| {
			let tt = t(i);
			let env = (-tt * 9.0).exp() * (tt * 400.0).min(1.0);
			env * ((TAU * 110.0 * tt).sin() * 0.4 + (TAU * 220.0 * tt).sin().signum() * 0.1)
		})
		.collect()
}

pub fn make(
	mut commands: Commands,
	mut sources: ResMut<Assets<AudioSource>>
) {
	let mut add = |s: Vec<f32>| {
		sources.add(AudioSource {
			bytes: Arc::from(to_wav(&s).as_slice())
		})
	};
	commands.insert_resource(LiftSounds {
		ding:  add(ding()),
		doors: add(doors()),
		start: add(start()),
		stop:  add(stop()),
		hum:   add(hum()),
		click: add(click()),
		buzz:  add(buzz())
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_sounds_are_finite_and_not_silent() {
		for (name, s) in [
			("ding", ding()),
			("doors", doors()),
			("start", start()),
			("stop", stop()),
			("hum", hum()),
			("click", click()),
			("buzz", buzz())
		] {
			assert!(s.iter().all(|v| v.is_finite() && v.abs() < 3.0), "{name}");
			assert!(s.iter().any(|v| v.abs() > 0.05), "{name} is silent");
		}
		assert!(to_wav(&click()).len() > 44);
	}
}
