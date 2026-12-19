//! What the drive sounds like, all made here: the engine, the tyres on tarmac and on earth,
//! other cars going by, a horn, a crash, and the phone.

use std::f32::consts::TAU;

use bevy::{audio::Volume, prelude::*};

use super::{phone::Phone, traffic::Traffic, Journey};
use crate::{
	audio::{stereo, RATE},
	textures::Rng
};

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Hum {
	Engine,
	Road,
	Earth,
	Others
}

#[derive(Resource)]
pub struct Noises {
	loops: [(Hum, Handle<AudioSource>); 4],
	horn:  Handle<AudioSource>,
	crash: Handle<AudioSource>,
	ping:  Handle<AudioSource>
}

/// The engine's loop is made at this many turns a minute.
const IDLE: f32 = 1_800.0;

fn low(
	y: &mut f32,
	x: f32,
	hz: f32
) -> f32 {
	*y += (1.0 - (-TAU * hz / RATE as f32).exp()) * (x - *y);
	*y
}

/// Sixty turns of a tired four-cylinder.
fn engine() -> Vec<[f32; 2]> {
	let turns = 60.0;
	let n = (turns * 60.0 / IDLE * RATE as f32) as usize;
	let mut rng = Rng::new(51);
	// (Each bang a little different.)
	let bangs: Vec<f32> = (0..(turns * 2.0) as usize).map(|_| rng.range(0.82, 1.0)).collect();
	let (mut a, mut b) = (0.0, 0.0);
	let mut o = vec![[0.0f32; 2]; n];
	for pass in 0..2 {
		for (i, s) in o.iter_mut().enumerate() {
			let t = i as f32 / n as f32 * turns;
			let fire = t * 2.0;
			let k = fire.fract();
			let bang = bangs[fire as usize % bangs.len()];
			let thump = (-k * 5.0).exp() * (k * TAU * 1.5).sin() * bang;
			let hum = (t * TAU * 2.0).sin() * 0.35 + (t * TAU * 4.0).sin() * 0.16 + (t * TAU * 1.0).sin() * 0.14 + (t * TAU * 6.0).sin() * 0.06;
			let hiss = rng.range(-1.0, 1.0) * (0.008 + 0.03 * (-k * 7.0).exp());
			let x = thump * 0.8 + hum + hiss;
			let x = low(&mut a, x, 900.0);
			let y = low(&mut b, x, 420.0);
			if pass == 1 {
				*s = [y + 0.25 * x, y + 0.22 * x];
			}
		}
	}
	o
}

/// Rushing that goes round without a seam.
fn rush(
	seed: u64,
	hz: (f32, f32),
	lumps: f32
) -> Vec<[f32; 2]> {
	let (len, lap) = (RATE as usize * 5, RATE as usize);
	let mut rng = Rng::new(seed);
	let mut raw = vec![[0.0f32; 2]; len + lap];
	for ch in 0..2 {
		let (mut a, mut b, mut c, mut k) = (0.0, 0.0, 0.0, 0.0);
		for s in raw.iter_mut() {
			let x = rng.range(-1.0, 1.0);
			let y = low(&mut a, x, hz.1);
			let y = y - low(&mut b, y, hz.0);
			let deep = low(&mut c, x, 70.0) * 2.2;
			if rng.chance(0.0011) {
				k = rng.range(0.3, 1.0);
			}
			k *= 0.9972;
			s[ch] = y * (1.0 + lumps * k * 2.5) + deep * (0.5 + lumps * 0.6);
		}
	}
	(0..len)
		.map(|i| {
			if i < lap {
				let k = i as f32 / lap as f32;
				let (up, down) = (k.sqrt(), (1.0 - k).sqrt());
				[raw[i][0] * up + raw[len + i][0] * down, raw[i][1] * up + raw[len + i][1] * down]
			} else {
				raw[i]
			}
		})
		.collect()
}

fn horn() -> Vec<[f32; 2]> {
	let mut a = 0.0;
	(0..(RATE as f32 * 0.9) as usize)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let saw = |hz: f32| (1..9).map(|k| (t * TAU * hz * k as f32).sin() / k as f32).sum::<f32>();
			let env = (t / 0.015).min(1.0) * ((0.9 - t) / 0.12).clamp(0.0, 1.0);
			let x = low(&mut a, saw(415.0) + saw(349.0), 2300.0) * env;
			[x, x * 0.8]
		})
		.collect()
}

fn smash() -> Vec<[f32; 2]> {
	let mut rng = Rng::new(88);
	let parts: Vec<(f32, f32, f32)> = (0..26).map(|_| (rng.range(180.0, 3400.0), rng.range(4.0, 16.0), rng.range(0.1, 0.5))).collect();
	let tinkles: Vec<(f32, f32)> = (0..60).map(|_| (rng.range(0.06, 1.3), rng.range(2600.0, 8200.0))).collect();
	let (mut a, mut b) = (0.0, 0.0);
	(0..(RATE as f32 * 2.2) as usize)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let x = rng.range(-1.0, 1.0);
			let boom = low(&mut a, x, 160.0) * 9.0 * (-t * 9.0).exp();
			let crunch = low(&mut b, x, 2600.0) * 1.6 * ((-t * 15.0).exp() + 0.5 * (-((t - 0.16) * 22.0).powi(2)).exp());
			let metal: f32 = parts.iter().map(|(hz, d, g)| (t * TAU * hz).sin() * (-t * d).exp() * g).sum::<f32>() * 0.16;
			let glass: f32 = tinkles.iter().filter(|(s, _)| t > *s && t < s + 0.09).map(|(s, hz)| ((t - s) * TAU * hz).sin() * (-(t - s) * 60.0).exp()).sum::<f32>() * 0.16;
			let y = (boom + crunch + metal + glass).tanh();
			[y, y * 0.92 + 0.08 * glass]
		})
		.collect()
}

/// Two soft notes.
fn ping() -> Vec<[f32; 2]> {
	(0..(RATE as f32 * 0.8) as usize)
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let note = |from: f32, hz: f32| {
				let t = t - from;
				if t < 0.0 { 0.0 } else { ((t * TAU * hz).sin() + 0.3 * (t * TAU * hz * 2.0).sin()) * (-t * 9.0).exp() * (t / 0.004).min(1.0) }
			};
			let x = note(0.0, 1046.5) + note(0.12, 1568.0);
			[x, x]
		})
		.collect()
}

pub fn setup(
	mut commands: Commands,
	made: Option<Res<Noises>>,
	mut sources: ResMut<Assets<AudioSource>>
) {
	if made.is_some() {
		return;
	}
	let mut add = |s: Vec<[f32; 2]>| sources.add(AudioSource { bytes: stereo(&s) });
	commands.insert_resource(Noises {
		loops: [
			(Hum::Engine, add(engine())),
			(Hum::Road, add(rush(52, (45.0, 260.0), 0.0))),
			(Hum::Earth, add(rush(53, (40.0, 420.0), 1.0))),
			(Hum::Others, add(rush(54, (80.0, 600.0), 0.0)))
		],
		horn:  add(horn()),
		crash: add(smash()),
		ping:  add(ping())
	});
}

#[allow(clippy::too_many_arguments)]
pub fn play(
	mut commands: Commands,
	time: Res<Time>,
	j: Res<Journey>,
	title: Res<crate::title::Title>,
	settings: Res<crate::settings::Settings>,
	noises: Option<Res<Noises>>,
	mut phone: ResMut<Phone>,
	tr: Option<ResMut<Traffic>>,
	mut sinks: Query<(&Hum, Option<&mut AudioSink>)>,
	mut now: Local<[f32; 4]>,
	mut hit: Local<bool>
) {
	let Some(n) = noises else { return };
	if sinks.is_empty() {
		for (h, s) in &n.loops {
			commands.spawn((*h, AudioPlayer::new(s.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
		}
		return;
	}
	let loud = settings.effects * settings.master;
	let once = |commands: &mut Commands, s: &Handle<AudioSource>, v: f32| {
		commands.spawn((AudioPlayer::new(s.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v * loud))));
	};
	if std::mem::take(&mut phone.ping) && !title.on {
		once(&mut commands, &n.ping, 0.14);
	}
	let mut others = 0.0f32;
	if let Some(mut tr) = tr {
		if std::mem::take(&mut tr.horn) && !title.on {
			once(&mut commands, &n.horn, 0.12);
		}
		for b in &j.blocks {
			let d = b.at.distance(j.van.at);
			let rel = (b.vel - j.van.vel()).length();
			others = others.max((rel / 45.0).min(1.0) * (1.0 - d / 45.0).max(0.0).powi(2));
		}
	}
	let crashed = j.crash.is_some_and(|c| c.1 == "YOU CRASHED");
	if crashed && !*hit && !title.on {
		once(&mut commands, &n.crash, 0.4);
	}
	*hit = crashed;
	let going = !title.on && j.aboard && j.leg().is_some();
	let v = (j.van.speed() / 30.0).min(1.3);
	let want = if going {
		let dead = if crashed { 0.0 } else { 1.0 };
		[
			(0.035 + 0.04 * j.feet.go + 0.015 * v) * dead,
			// (Hardly there: it's the radio you're listening to.)
			if j.van.dirt { 0.002 } else { 0.02 * v.powf(1.3) },
			if j.van.dirt || !j.van.tarmac { 0.03 * (v * 3.0).min(1.0) } else { 0.0 },
			0.05 * others
		]
	} else {
		[0.0; 4]
	};
	let k = (time.delta_secs() * 7.0).min(1.0);
	for (n, w) in now.iter_mut().zip(want) {
		*n += (w - *n) * k;
	}
	for (h, sink) in &mut sinks {
		let Some(mut s) = sink else { continue };
		s.set_volume(Volume::Linear(now[*h as usize] * loud));
		s.set_speed(match h {
			Hum::Engine => (j.van.rpm / IDLE).clamp(0.4, 3.4),
			Hum::Road => 0.75 + 0.45 * v,
			Hum::Earth => 0.6 + 0.8 * v,
			Hum::Others => 1.0
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_loops_go_round_without_a_click() {
		for l in [engine(), rush(52, (90.0, 1100.0), 0.0), rush(53, (60.0, 1500.0), 1.0)] {
			let most = l.windows(2).map(|w| (w[0][0] - w[1][0]).abs()).fold(0.0, f32::max);
			assert!((l[0][0] - l[l.len() - 1][0]).abs() <= most * 1.05);
			assert!(l.iter().flatten().all(|x| x.is_finite()));
		}
	}
}
