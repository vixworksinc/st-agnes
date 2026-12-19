//! The storm's sound, all made here: rain pouring (out in it, and drumming on the roof from
//! inside, one fading into the other), and thunder a few seconds after the lightning.

use std::{f32::consts::TAU, sync::Arc};

use super::*;
use crate::render::storm::{strike, Storm};

/// How loud: the rain goes by the music setting, like the rest of what's always there, and sits
/// well under the music and your own footsteps. (It's all hiss: a little goes a long way.)
const OUT: f32 = 0.016;
const IN: f32 = 0.008;
const THUNDER: f32 = 0.3;

#[derive(Resource)]
pub(super) struct Weather {
	out:     Handle<AudioSource>,
	roof:    Handle<AudioSource>,
	thunder: Vec<Handle<AudioSource>>,
	shot:    Handle<AudioSource>
}

/// The rain playing: out in the open, or heard through the roof.
#[derive(Component)]
pub(super) struct RainSound {
	outside: bool
}

pub(super) fn setup_weather(
	mut commands: Commands,
	made: Option<Res<Weather>>,
	mut sources: ResMut<Assets<AudioSource>>
) {
	if made.is_some() {
		return;
	}
	let mut rng = Rng::new(4411);
	let mut add = |s: Vec<[f32; 2]>| sources.add(AudioSource { bytes: stereo(&s) });
	let mut w = Weather {
		out:     add(rain(&mut rng, false)),
		roof:    add(rain(&mut rng, true)),
		thunder: (0..3).map(|_| add(thunder(&mut rng))).collect(),
		shot:    Handle::default()
	};
	// (A recording.)
	w.shot = sources.add(AudioSource { bytes: super::from_disk("audio/sfx/gunshot.wav") });
	commands.insert_resource(w);
}

/// How much of each you hear: out in it, and through the roof.
fn wanted(
	p: Vec3,
	title: bool
) -> [f32; 2] {
	if title || crate::gameplay::backrooms::inside(p) {
		[0.0, 0.0]
	} else if p.y < -0.5 {
		[0.0, 0.3]
	} else if crate::story::inside_building(p) || p.y > 1.0 {
		// None of the hiss: only the weight of it, through the roof and the walls.
		[0.0, 1.0]
	} else {
		[1.0, 0.0]
	}
}

/// Both rains always going, the one you'd hear faded up.
#[allow(clippy::too_many_arguments)]
pub(super) fn rain_sound(
	mut commands: Commands,
	time: Res<Time<Real>>,
	weather: Option<Res<Weather>>,
	player: Res<Player>,
	title: Res<crate::title::Title>,
	settings: Res<crate::settings::Settings>,
	duck: Res<MusicDuck>,
	mut sinks: Query<(&RainSound, Option<&mut AudioSink>)>,
	mut level: Local<[f32; 2]>
) {
	let Some(w) = weather else { return };
	if sinks.is_empty() {
		*level = [0.0; 2];
		for (outside, h) in [(true, &w.out), (false, &w.roof)] {
			commands.spawn((
				AudioPlayer::new(h.clone()),
				PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
				RainSound { outside }
			));
		}
		return;
	}
	let want = if crate::journey::dry() && !title.on {
		[0.0, 0.0]
	} else if crate::journey::away() && player.seat.is_some() && !title.on {
		// In the van: only the weight of it, on the roof.
		[0.0, 0.7]
	} else {
		wanted(player.pos, title.on)
	};
	if title.on {
		*level = want;
	}
	let step = time.delta_secs().min(0.1) / 1.2;
	for (l, w) in level.iter_mut().zip(want) {
		*l += (w - *l).clamp(-step, step);
	}
	for (r, sink) in &mut sinks {
		let Some(mut s) = sink else { continue };
		let (l, v) = if r.outside { (level[0], OUT) } else { (level[1], IN) };
		// (It goes down with the music when the credits come up, but not away.)
		s.set_volume(Volume::Linear(l * v * settings.master * settings.music * 2.0 * (0.35 + 0.65 * duck.0)));
	}
}

/// The thunder, when it gets here.
pub(super) fn thunder_sound(
	mut commands: Commands,
	storm: Res<Storm>,
	weather: Option<Res<Weather>>,
	player: Res<Player>,
	title: Res<crate::title::Title>,
	settings: Res<crate::settings::Settings>,
	mut last: Local<Option<i32>>
) {
	let Some(w) = weather else { return };
	let s = strike(storm.t);
	if storm.t < s.at + s.delay || *last == Some(s.n) {
		return;
	}
	*last = Some(s.n);
	if title.on || crate::gameplay::backrooms::inside(player.pos) {
		return;
	}
	let inside = crate::story::inside_building(player.pos);
	// Further off, quieter.
	let v = THUNDER * (1.15 - s.delay * 0.1) * if inside { 0.35 } else { 1.0 };
	commands.spawn((
		AudioPlayer::new(w.thunder[s.n.rem_euclid(w.thunder.len() as i32) as usize].clone()),
		PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v * settings.effects))
	));
}

/// The officer's pistol, at the very end.
pub(super) fn shot_sound(
	mut commands: Commands,
	weather: Option<Res<Weather>>,
	shot: Res<crate::blood::Shot>,
	settings: Res<crate::settings::Settings>,
	mut was: Local<bool>
) {
	let now = shot.0.is_some();
	if let (Some(w), true, false) = (weather, now, *was) {
		commands.spawn((
			AudioPlayer::new(w.shot.clone()),
			PlaybackSettings::DESPAWN.with_volume(Volume::Linear(1.6 * settings.effects))
		));
	}
	*was = now;
}

/// `MUTE=1`: not a sound (for the test runs).
pub(super) fn mute(
	mut flat: Query<&mut AudioSink, Added<AudioSink>>,
	mut placed: Query<&mut SpatialAudioSink, Added<SpatialAudioSink>>
) {
	flat.iter_mut().for_each(|mut s| s.mute());
	placed.iter_mut().for_each(|mut s| s.mute());
}

pub(crate) fn stereo(samples: &[[f32; 2]]) -> Arc<[u8]> {
	let data = samples.len() as u32 * 4;
	let mut b = Vec::with_capacity(44 + data as usize);
	b.extend_from_slice(b"RIFF");
	b.extend_from_slice(&(36 + data).to_le_bytes());
	b.extend_from_slice(b"WAVEfmt ");
	b.extend_from_slice(&16u32.to_le_bytes());
	b.extend_from_slice(&1u16.to_le_bytes());
	b.extend_from_slice(&2u16.to_le_bytes());
	b.extend_from_slice(&RATE.to_le_bytes());
	b.extend_from_slice(&(RATE * 4).to_le_bytes());
	b.extend_from_slice(&4u16.to_le_bytes());
	b.extend_from_slice(&16u16.to_le_bytes());
	b.extend_from_slice(b"data");
	b.extend_from_slice(&data.to_le_bytes());
	let peak = samples.iter().flatten().fold(1e-6f32, |m, s| m.max(s.abs()));
	for s in samples.iter().flatten() {
		b.extend_from_slice(&((s / peak * 0.9 * 32767.0) as i16).to_le_bytes());
	}
	b.into()
}

/// One-pole low-pass.
fn low(
	y: &mut f32,
	x: f32,
	hz: f32
) -> f32 {
	*y += (1.0 - (-TAU * hz / RATE as f32).exp()) * (x - *y);
	*y
}

/// Nine seconds of rain that goes round without a seam.
fn rain(
	rng: &mut Rng,
	roof: bool
) -> Vec<[f32; 2]> {
	let (len, lap) = (RATE as usize * 9, RATE as usize);
	let mut o = vec![[0.0f32; 2]; len + lap];
	for ch in 0..2 {
		let (mut a, mut b, mut c, mut d) = (0.0, 0.0, 0.0, 0.0);
		let (off, hz) = (rng.range(0.0, 6.0), if roof { 130.0 } else { 3_600.0 });
		for (i, s) in o.iter_mut().enumerate() {
			let t = i as f32 / RATE as f32;
			let x = rng.range(-1.0, 1.0);
			// The hiss of it, and the weight underneath; heavier and lighter as it blows.
			let swell = 1.0 + 0.12 * (t * TAU / 4.5 + off).sin() + 0.07 * (t * TAU / 1.8 + off * 2.0).sin();
			let top = low(&mut a, x, hz);
			let hiss = if roof { low(&mut b, top, hz) * 2.0 } else { top - low(&mut b, top, 500.0) };
			let deep = low(&mut d, x, 160.0);
			let body = low(&mut c, deep, if roof { 110.0 } else { 260.0 });
			s[ch] = (hiss * if roof { 0.8 } else { 0.5 } + body * if roof { 2.2 } else { 1.4 }) * swell;
		}
	}
	// Single drops, near by: ticks on the ground, or knocks on the roof.
	for _ in 0..if roof { 0 } else { 1_700 } {
		let at = rng.below(o.len() - 3_000);
		let (f, amp, pan) = if roof {
			(rng.range(180.0, 620.0), rng.range(0.02, 0.17), rng.f())
		} else {
			(rng.range(1_800.0, 5_200.0), rng.range(0.02, 0.2), rng.f())
		};
		let fade = if roof { 0.012 } else { 0.0025 };
		for k in 0..2_400 {
			let t = k as f32 / RATE as f32;
			let v = (t * f * TAU).sin() * (-t / fade).exp() * amp;
			o[at + k][0] += v * (1.0 - pan);
			o[at + k][1] += v * pan;
		}
	}
	// The end runs into the beginning.
	for i in 0..lap {
		let k = i as f32 / lap as f32;
		for ch in 0..2 {
			o[i][ch] = o[i][ch] * k.sqrt() + o[len + i][ch] * (1.0 - k).sqrt();
		}
	}
	o.truncate(len);
	o
}

/// Distant thunder: a low roll that comes in waves and dies away.
fn thunder(rng: &mut Rng) -> Vec<[f32; 2]> {
	let secs = 9.5;
	let mut o = vec![[0.0f32; 2]; (secs * RATE as f32) as usize];
	let rolls: Vec<(f32, f32, f32)> = (0..9)
		.map(|i| {
			let at = if i == 0 { 0.15 } else { rng.range(0.3, 6.0) };
			(at, rng.range(0.35, 1.2), rng.range(0.4, 1.0) * (-at / 3.4).exp())
		})
		.collect();
	for ch in 0..2 {
		let (mut a, mut b, mut c, mut d) = (0.0, 0.0, 0.0, 0.0);
		for (i, s) in o.iter_mut().enumerate() {
			let t = i as f32 / RATE as f32;
			let env: f32 = rolls
				.iter()
				.filter(|r| t > r.0)
				.map(|r| ((t - r.0) / 0.14).min(1.0) * (-(t - r.0) / r.1).exp() * r.2)
				.sum();
			let x = rng.range(-1.0, 1.0);
			// Duller as it goes.
			let hz = 60.0 + 200.0 * (-t / 2.2).exp();
			let y = low(&mut a, x, hz);
			let y = low(&mut b, y, hz * 1.3);
			let sub = low(&mut d, x, 45.0);
			let deep = low(&mut c, sub, 50.0);
			s[ch] = (y + deep * 1.6) * env * ((secs - t) / 2.0).clamp(0.0, 1.0);
		}
	}
	o
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_rain_goes_round_without_a_click() {
		for roof in [false, true] {
			let r = rain(&mut Rng::new(1), roof);
			let step = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs();
			let most = r.windows(2).map(|w| step(w[0], w[1])).fold(0.0, f32::max);
			assert!(step(r[r.len() - 1], r[0]) <= most);
			assert!(r.iter().flatten().all(|s| s.is_finite()));
		}
	}

	#[test]
	fn no_rain_on_the_menu_and_no_hiss_indoors() {
		let (out, hall) = (Vec3::new(0.0, 0.0, -30.0), Vec3::new(0.0, 0.0, 0.0));
		assert_eq!(wanted(out, true), [0.0, 0.0]);
		assert_eq!(wanted(out, false), [1.0, 0.0]);
		assert_eq!(wanted(hall, false), [0.0, 1.0]);
	}

	#[test]
	fn it_stays_well_under_the_music() {
		// (The music's about 0.1 loud, played at 0.5.)
		let r = rain(&mut Rng::new(1), false);
		let peak = r.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
		let rms = (r.iter().flatten().map(|s| s * s).sum::<f32>() / (r.len() * 2) as f32).sqrt() / peak * 0.9;
		assert!(rms * OUT < 0.1 * 0.5 * 0.12, "{rms}");
	}

	#[test]
	fn the_thunder_dies_away() {
		let t = thunder(&mut Rng::new(2));
		let loud = |a: usize, b: usize| t[a..b].iter().map(|s| s[0] * s[0]).sum::<f32>();
		let n = t.len();
		assert!(loud(0, n / 3) > 8.0 * loud(n * 2 / 3, n));
	}
}
