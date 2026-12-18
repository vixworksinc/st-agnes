//! What it sounds like up there, synthesised: the hum of the lights with four soft notes
//! going round over it, the clunk of each bank coming on, twenty chairs going back at once,
//! and a great many feet.

use std::f32::consts::TAU;

use bevy::audio::Volume;

use super::*;
use crate::slender::audio::{secs, wav, RATE};

pub struct Sounds {
	hum:    Handle<AudioSource>,
	clunk:  Handle<AudioSource>,
	chairs: Handle<AudioSource>,
	feet:   Handle<AudioSource>
}

impl Sounds {
	pub fn new(sources: &mut Assets<AudioSource>) -> Self {
		Sounds {
			hum:    sources.add(wav(&hum())),
			clunk:  sources.add(wav(&clunk())),
			chairs: sources.add(wav(&chairs())),
			feet:   sources.add(wav(&feet()))
		}
	}
}

#[derive(Component)]
pub(super) struct Loop {
	feet: bool
}

/// Keep the two loops at the right loudness, and play the rest as it happens.
#[allow(clippy::too_many_arguments)]
pub(super) fn play(
	mut commands: Commands,
	time: Res<Time>,
	floor: Res<Floor>,
	player: Res<Player>,
	settings: Res<crate::settings::Settings>,
	people: Query<&crowd::Person>,
	mut loops: Query<(&Loop, &mut AudioSink)>,
	all: Query<(), With<Loop>>,
	mut last: Local<(f32, Option<Stage>)>,
	mut level: Local<(f32, f32)>
) {
	let up = player.pos.y > TOP - LEVEL * 0.6 && crate::story::inside_building(player.pos);
	let gain = settings.effects * settings.master;
	if all.is_empty() {
		if !up {
			return;
		}
		for (feet, h) in [(false, &floor.sounds.hum), (true, &floor.sounds.feet)] {
			commands.spawn((
				Loop { feet },
				AudioPlayer::new(h.clone()),
				PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))
			));
		}
	}
	let near = people.iter().map(|p| p.pos.distance(player.pos)).fold(99.0, f32::min);
	let hum = if up && matches!(floor.stage, Stage::Dark | Stage::Seen) { 1.0 } else { 0.0 };
	let feet = if floor.stage == Stage::Chase { (1.4 - near / 16.0).clamp(0.0, 1.0) } else { 0.0 };
	let ease = |x: &mut f32, to: f32, rate: f32| *x += (to - *x) * (1.0 - (-time.delta_secs() * rate).exp());
	ease(&mut level.0, hum, if floor.stage == Stage::Dark { 1.2 } else { 20.0 });
	ease(&mut level.1, feet, 8.0);
	for (l, mut sink) in &mut loops {
		sink.set_volume(Volume::Linear(gain * if l.feet { level.1 * 0.8 } else { level.0 * 0.4 }));
	}
	let mut once = |h: &Handle<AudioSource>, v: f32| {
		commands.spawn((
			AudioPlayer::new(h.clone()),
			PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain * v))
		));
	};
	let (before, t) = (if last.1 == Some(floor.stage) { last.0 } else { -1.0 }, floor.t);
	let at = |x: f32| before < x && t >= x;
	if up && floor.stage == Stage::Seen {
		for i in 0..floor.room.len() {
			if at(i as f32 * BANK) {
				once(&floor.sounds.clunk, 0.75);
			}
		}
		if at(STARE) {
			once(&floor.sounds.chairs, 0.9);
		}
	}
	if floor.stage == Stage::Gone && before < 0.0 && player.pos.y > TOP - LEVEL * 1.5 {
		once(&floor.sounds.clunk, 0.9);
	}
	*last = (t, Some(floor.stage));
}

/// Mains hum, whole cycles long, and a slow, sweet, slightly wrong little tune.
fn hum() -> Vec<f32> {
	let n = secs(12.0);
	let mut out = vec![0.0f32; n];
	for (i, x) in out.iter_mut().enumerate() {
		let t = i as f32 / RATE as f32;
		*x = 0.07 * (TAU * 120.0 * t).sin() + 0.03 * (TAU * 240.0 * t).sin() + 0.012 * (TAU * 1920.0 * t).sin();
	}
	// An electric piano, two notes at a time.
	let notes = [
		(0.0, 293.66),
		(0.0, 440.0),
		(1.5, 349.23),
		(3.0, 311.13),
		(3.0, 466.16),
		(6.0, 293.66),
		(6.0, 440.0),
		(7.5, 369.99),
		(9.0, 277.18),
		(9.0, 415.3)
	];
	for (at, hz) in notes {
		let from = secs(at);
		for i in 0..secs(4.0) {
			let t = i as f32 / RATE as f32;
			let env = (1.0 - (-t * 260.0).exp()) * (-t * 1.5).exp() * (1.0 - t / 4.0);
			let bell = (TAU * hz * t + 0.9 * (-t * 5.0).exp() * (TAU * hz * 2.0 * t).sin()).sin();
			// (It goes round the end, so the loop has no seam.)
			out[(from + i) % n] += 0.13 * env * bell;
		}
	}
	out
}

fn clunk() -> Vec<f32> {
	let mut rng = Rng::new(5);
	(0..secs(0.5))
		.map(|i| {
			let t = i as f32 / RATE as f32;
			let thud = (TAU * (62.0 + 90.0 * (-t * 40.0).exp()) * t).sin() * (-t * 16.0).exp();
			let snap = (rng.f() * 2.0 - 1.0) * (-t * 130.0).exp();
			let ring = (TAU * 120.0 * t).sin() * (-t * 7.0).exp() * 0.15;
			thud * 0.75 + snap * 0.5 + ring
		})
		.collect()
}

/// Twenty chairs pushed back, not quite together.
fn chairs() -> Vec<f32> {
	let mut rng = Rng::new(9);
	let n = secs(1.5);
	let mut out = vec![0.0f32; n];
	for _ in 0..20 {
		let from = secs(rng.range(0.0, 0.5));
		let long = rng.range(0.35, 0.7);
		let hz = rng.range(170.0, 420.0);
		let mut low = 0.0f32;
		for i in 0..secs(long).min(n - from) {
			let t = i as f32 / RATE as f32;
			low += ((rng.f() * 2.0 - 1.0) - low) * 0.25;
			// Catching and slipping on the floor.
			let stick = ((TAU * hz * t).sin() * 3.0).tanh() * (0.5 + 0.5 * (TAU * 23.0 * t).sin());
			out[from + i] += (low * 0.7 + stick * 0.16) * (std::f32::consts::PI * t / long).sin() * 0.16;
		}
	}
	out
}

/// Feet, dozens of them, on carpet and then stairs; loops.
fn feet() -> Vec<f32> {
	let mut rng = Rng::new(13);
	let n = secs(3.0);
	let mut out = vec![0.0f32; n];
	for _ in 0..150 {
		let from = secs(rng.range(0.0, 3.0));
		let hz = rng.range(55.0, 95.0);
		let loud = rng.range(0.08, 0.3);
		let mut low = 0.0f32;
		for i in 0..secs(0.14) {
			let t = i as f32 / RATE as f32;
			low += ((rng.f() * 2.0 - 1.0) - low) * 0.12;
			let x = (TAU * hz * t).sin() * (-t * 34.0).exp() + low * 1.2 * (-t * 45.0).exp();
			out[(from + i) % n] += x * loud;
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn everything_is_audible_and_nothing_clips() {
		for (name, s) in [("hum", hum()), ("clunk", clunk()), ("chairs", chairs()), ("feet", feet())] {
			let peak = s.iter().fold(0.0f32, |a, x| a.max(x.abs()));
			assert!((0.1..1.35).contains(&peak), "{name}: {peak}");
		}
	}

	#[test]
	fn the_loops_have_no_click_in_them() {
		for s in [hum(), feet()] {
			assert!((s[0] - s[s.len() - 1]).abs() < 0.12);
		}
	}
}
