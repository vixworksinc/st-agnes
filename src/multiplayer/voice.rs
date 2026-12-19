//! Voice: proximity chat and the radio.
//!
//! Your microphone is always open in multiplayer (press M to mute). Anyone
//! within about 25 m hears you, quieter with distance and through floors, and
//! so does the guard if you're loud. Hold V to talk on the radio: everyone else
//! with their radio switched on hears you wherever they are, crackly. The radio
//! (B to switch on or off) runs for about four minutes on its battery.
//!
//! The dead don't talk: your microphone closes when you die, and nobody plays (or
//! passes on) the voice of someone who has. Whoever you can hear right now is named
//! beside a little speaker, bottom right.

use std::sync::{
	mpsc::{channel, Receiver, Sender},
	Mutex
};

use bevy::prelude::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::{
	audio::acoustics::reverb::{ChannelFx, FxParams},
	net::{Net, VoiceIn, VOICE},
	player::Player,
	story::{Noise, Outcome, Story}
};

/// 16 kHz mono, 20 ms frames (sent at 8 kHz, 4 bits a sample: 32 kbps).
const RATE: u32 = 16_000;
const FRAME: usize = 320;
/// Seconds of radio battery.
pub const RADIO_LIFE: f32 = 240.0;
const PROX_RANGE: f32 = 25.0;

pub struct VoicePlugin;

impl Plugin for VoicePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.insert_resource(Radio {
			on:      false,
			battery: RADIO_LIFE,
			muted:   false,
			talking: 0.0,
			heard:   0.0
		})
		.init_resource::<Talking>()
		.add_systems(Update, (start, send, play, radio_keys, radio_ui, talkers_ui, code_ui).chain());
	}
}

#[derive(Resource)]
pub struct Radio {
	pub on:      bool,
	pub battery: f32,
	pub muted:   bool,
	/// Seconds since we last sent speech (for the HUD's mic light).
	pub talking: f32,
	/// Seconds since we last heard someone on the radio.
	pub heard:   f32
}

/// Who we can hear: their id, and seconds since the last of it.
#[derive(Resource, Default)]
pub struct Talking(Vec<(u8, f32)>);

/// How long a name stays up after the last word.
const LINGER: f32 = 0.3;

impl Talking {
	fn hear(
		&mut self,
		id: u8
	) {
		match self.0.iter_mut().find(|x| x.0 == id) {
			Some(x) => x.1 = 0.0,
			None => self.0.push((id, 0.0))
		}
	}

	/// Time passes; the quiet and the dead drop out.
	fn tick(
		&mut self,
		dt: f32,
		dead: impl Fn(u8) -> bool
	) {
		for x in &mut self.0 {
			x.1 += dt;
		}
		self.0.retain(|x| x.1 < LINGER && !dead(x.0));
	}
}

struct Audio {
	mic:     Receiver<Vec<i16>>,
	/// (speaker key, samples, volume, channels): interleaved when stereo.
	out:     Sender<(u16, Vec<f32>, f32, u16)>,
	/// Mic samples not yet sent.
	pending: Vec<i16>
}

static AUDIO: Mutex<Option<Audio>> = Mutex::new(None);
/// Bumped when the devices change: the old mic and speaker threads see it and stop.
static GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The names of the microphones (`input`) or speakers on this machine.
pub fn devices(input: bool) -> Vec<String> {
	let host = cpal::default_host();
	let list = if input {
		host.input_devices().map(|d| d.collect::<Vec<_>>())
	} else {
		host.output_devices().map(|d| d.collect::<Vec<_>>())
	};
	let mut names: Vec<String> = list.unwrap_or_default().iter().filter_map(|d| d.name().ok()).collect();
	names.dedup();
	names
}

/// The device with this name, or the default (no name, or it's gone).
fn pick(
	input: bool,
	name: &str
) -> Option<cpal::Device> {
	let host = cpal::default_host();
	if !name.is_empty() {
		let list = if input { host.input_devices() } else { host.output_devices() };
		if let Some(d) = list.ok().and_then(|mut l| l.find(|d| d.name().is_ok_and(|n| n == name))) {
			return Some(d);
		}
		warn!("voice: {name:?} isn't there; using the default");
	}
	if input {
		host.default_input_device()
	} else {
		host.default_output_device()
	}
}

/// Open the microphone and the speakers once multiplayer starts, and again on the
/// chosen ones whenever they're changed in the settings.
fn start(
	net: Res<Net>,
	settings: Res<crate::settings::Settings>,
	mut done: Local<Option<(String, String)>>
) {
	let want = (settings.mic_device.clone(), settings.speaker_device.clone());
	if !net.ready || done.as_ref() == Some(&want) {
		return;
	}
	*done = Some(want.clone());
	let gen = GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
	let live = move || GEN.load(std::sync::atomic::Ordering::SeqCst) == gen;
	let (mic_name, out_name) = want;
	info!("voice: mic {mic_name:?}, speakers {out_name:?} (empty: default)");
	let (mic_tx, mic_rx) = channel::<Vec<i16>>();
	let (out_tx, out_rx) = channel::<(u16, Vec<f32>, f32, u16)>();
	// The microphone: whatever the device gives, down to 16 kHz mono.
	std::thread::spawn(move || {
		let Some(dev) = pick(true, &mic_name) else {
			warn!("voice: no microphone");
			return;
		};
		let Ok(cfg) = dev.default_input_config() else { return };
		let ch = cfg.channels() as usize;
		let step = cfg.sample_rate().0 as f32 / RATE as f32;
		let mut acc = 0.0f32;
		let (mut sum, mut count) = (0.0f32, 0.0f32);
		let mut buf: Vec<i16> = Vec::new();
		let mut feed = move |mono: &mut dyn Iterator<Item = f32>| {
			for s in mono {
				acc += 1.0;
				sum += s;
				count += 1.0;
				if acc >= step {
					acc -= step;
					let avg = sum / count;
					sum = 0.0;
					count = 0.0;
					buf.push((avg.clamp(-1.0, 1.0) * 32000.0) as i16);
					if buf.len() >= FRAME {
						let _ = mic_tx.send(std::mem::take(&mut buf));
					}
				}
			}
		};
		let err = |e| warn!("voice: mic error {e}");
		let stream = match cfg.sample_format() {
			cpal::SampleFormat::F32 => dev.build_input_stream(
				&cfg.into(),
				move |d: &[f32], _| feed(&mut d.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32)),
				err,
				None
			),
			cpal::SampleFormat::I16 => dev.build_input_stream(
				&cfg.into(),
				move |d: &[i16], _| {
					feed(
						&mut d
							.chunks(ch)
							.map(|c| c.iter().map(|v| *v as f32 / 32768.0).sum::<f32>() / ch as f32)
					)
				},
				err,
				None
			),
			cpal::SampleFormat::U16 => dev.build_input_stream(
				&cfg.into(),
				move |d: &[u16], _| {
					feed(
						&mut d
							.chunks(ch)
							.map(|c| c.iter().map(|v| (*v as f32 - 32768.0) / 32768.0).sum::<f32>() / ch as f32)
					)
				},
				err,
				None
			),
			_ => return
		};
		let Ok(stream) = stream else {
			warn!("voice: couldn't open the microphone");
			return;
		};
		let _ = stream.play();
		while live() {
			std::thread::park_timeout(std::time::Duration::from_millis(250));
		}
	});
	// The speakers: one queue per person and channel, its loudness set per packet.
	std::thread::spawn(move || {
		let opened = match pick(false, &out_name) {
			Some(d) => rodio::OutputStream::try_from_device(&d),
			None => rodio::OutputStream::try_default()
		};
		let Ok((_stream, handle)) = opened else {
			warn!("voice: no speakers");
			return;
		};
		// Per speaker: one endless stream fed from a jitter buffer. Packets arrive
		// unevenly; the stream plays steadily from the buffer, waits (silent) to refill
		// after it runs dry, and skips ahead if it falls far behind. No gaps between
		// packets, no queue being cleared mid-word.
		let mut voices: Vec<(u16, std::sync::Arc<Mutex<Jitter>>)> = Vec::new();
		while live() {
			let got = out_rx.recv_timeout(std::time::Duration::from_millis(50));
			let (key, samples, vol, ch) = match got {
				Ok(p) => p,
				Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
				Err(_) => continue
			};
			let j = match voices.iter().find(|v| v.0 == key) {
				Some(v) => v.1.clone(),
				None => {
					let j = std::sync::Arc::new(Mutex::new(Jitter::new(vol)));
					if handle.play_raw(JitterSource { buf: j.clone(), ch, frame_pos: 0, vol: vol }).is_err() {
						continue;
					}
					voices.push((key, j.clone()));
					j
				}
			};
			let mut j = j.lock().unwrap();
			j.vol = vol;
			j.push(&samples, ch as usize);
		}
	});
	*AUDIO.lock().unwrap() = Some(Audio {
		mic:     mic_rx,
		out:     out_tx,
		pending: Vec::new()
	});
}

/// One speaker's incoming samples, played out steadily.
struct Jitter {
	q:       std::collections::VecDeque<f32>,
	/// Refilling after running dry: silent until the buffer holds enough again.
	filling: bool,
	vol:     f32
}

/// Hold this much back before playing (and after running dry), and skip ahead past this.
const JITTER_START: f32 = 0.12;
const JITTER_MAX: f32 = 0.40;

impl Jitter {
	fn new(vol: f32) -> Self {
		Jitter { q: std::collections::VecDeque::new(), filling: true, vol }
	}

	fn push(
		&mut self,
		samples: &[f32],
		ch: usize
	) {
		self.q.extend(samples.iter().copied());
		let max = (JITTER_MAX * RATE as f32) as usize * ch;
		if self.q.len() > max {
			// Fallen behind: drop the oldest down to the start level (whole frames, so
			// stereo stays in step).
			let keep = (JITTER_START * RATE as f32) as usize * ch;
			let drop = (self.q.len() - keep) / ch * ch;
			self.q.drain(..drop);
		}
		if self.filling && self.q.len() >= (JITTER_START * RATE as f32) as usize * ch {
			self.filling = false;
		}
	}
}

struct JitterSource {
	buf:       std::sync::Arc<Mutex<Jitter>>,
	ch:        u16,
	frame_pos: usize,
	vol:       f32
}

impl Iterator for JitterSource {
	type Item = f32;

	fn next(&mut self) -> Option<f32> {
		let mut j = self.buf.lock().unwrap();
		// Volume eases per sample (no zipper noise when someone walks off).
		self.vol += (j.vol - self.vol) * 0.0005;
		let ch = self.ch as usize;
		if self.frame_pos == 0 && (j.filling || j.q.len() < ch) {
			j.filling = true;
			return Some(0.0);
		}
		if j.filling {
			return Some(0.0);
		}
		self.frame_pos = (self.frame_pos + 1) % ch;
		Some(j.q.pop_front().unwrap_or(0.0) * self.vol)
	}
}

impl rodio::Source for JitterSource {
	fn current_frame_len(&self) -> Option<usize> {
		None
	}

	fn channels(&self) -> u16 {
		self.ch
	}

	fn sample_rate(&self) -> u32 {
		RATE
	}

	fn total_duration(&self) -> Option<std::time::Duration> {
		None
	}
}

/// Send what the microphone picked up: nearby always (unless muted), on the radio while V is held.
fn send(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<crate::Controls>,
	mut net: ResMut<Net>,
	player: Res<Player>,
	mut radio: ResMut<Radio>,
	mut noise: MessageWriter<Noise>,
	mut loud_t: Local<f32>,
	mut hold: Local<f32>,
	mut clean: Local<Denoise>,
	mut agc: Local<Agc>,
	settings: Res<crate::settings::Settings>,
	story: Res<Story>
) {
	radio.talking += time.delta_secs();
	*loud_t -= time.delta_secs();
	let mut guard = AUDIO.lock().unwrap();
	let Some(a) = guard.as_mut() else { return };
	while let Ok(f) = a.mic.try_recv() {
		a.pending.extend(f);
	}
	if matches!(story.outcome, Outcome::Caught(_)) {
		// (Emptied, so nothing said while dead comes out in the next life.)
		a.pending.clear();
		*hold = 0.0;
		return;
	}
	let tx_radio = controls.locked && keys.pressed(KeyCode::KeyV) && radio.on && radio.battery > 0.0;
	while a.pending.len() >= FRAME {
		let mut frame: Vec<i16> = a.pending.drain(..FRAME).collect();
		let level = settings.noise_suppression.min(2);
		let open_at = clean.process(&mut frame, level);
		agc.process(&mut frame);
		if (settings.mic_volume - 1.0).abs() > 0.001 {
			for s in frame.iter_mut() {
				*s = (*s as f32 * settings.mic_volume).clamp(-32767.0, 32767.0) as i16;
			}
		}
		let rms = (frame.iter().map(|s| (*s as f32 / 32768.0).powi(2)).sum::<f32>() / FRAME as f32).sqrt();
		// Voice activation: only send when there's something to hear.
		// Keep the mic open for a moment after the last loud frame, so quiet
		// syllables and word endings aren't clipped out of the middle of a sentence.
		if rms > open_at {
			*hold = 0.7;
		}
		*hold -= FRAME as f32 / RATE as f32;
		let speaking = *hold > 0.0;
		let prox = speaking && !radio.muted;
		if !(prox || tx_radio) {
			continue;
		}
		let chan = prox as u8 | (tx_radio as u8) << 1;
		let mut p = vec![VOICE, net.my_id, chan];
		for v in [player.pos.x, player.pos.y, player.pos.z] {
			p.extend_from_slice(&v.to_le_bytes());
		}
		p.extend(encode(&frame));
		net.broadcast(&p);
		radio.talking = 0.0;
		// Shouting carries: the guard hears it.
		if prox && rms > 0.06 && *loud_t <= 0.0 {
			*loud_t = 0.8;
			noise.write(Noise(player.pos, 8.0));
		}
	}
}

/// Noise suppression on the microphone, before it's sent. It learns the room's steady
/// noise (fans, hum, hiss) from the quiet between words, takes out the rumble below the
/// voice, and pushes down anything not clearly above that noise; on High it also takes
/// the hiss off the top. Returns the level a frame must reach to open the mic.
#[derive(Default)]
pub struct Denoise {
	/// The noise floor (RMS), learnt.
	floor: f32,
	/// The gain now (eased, so it never clicks).
	gain:  f32,
	/// Filter states: high-pass (x, y) and low-pass.
	hp:    (f32, f32),
	lp:    f32
}

impl Denoise {
	pub fn process(
		&mut self,
		frame: &mut [i16],
		level: u8
	) -> f32 {
		if level == 0 {
			return 0.01;
		}
		let mut x: Vec<f32> = frame.iter().map(|s| *s as f32 / 32768.0).collect();
		// High-pass at ~100 Hz: rumble, desk thumps and mains hum.
		let a = 1.0 / (1.0 + std::f32::consts::TAU * 100.0 / RATE as f32);
		for s in x.iter_mut() {
			let y = a * (self.hp.1 + *s - self.hp.0);
			self.hp = (*s, y);
			*s = y;
		}
		// High: a low-pass at ~3.8 kHz takes the hiss off the top (speech is clear below it).
		if level >= 2 {
			let k = 1.0 - (-std::f32::consts::TAU * 3800.0 / RATE as f32).exp();
			for s in x.iter_mut() {
				self.lp += (*s - self.lp) * k;
				*s = self.lp;
			}
		}
		let rms = (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
		// The floor follows the quietest frames: down quickly, up slowly (a couple of
		// seconds), so talking doesn't raise it but a fan switched on is learnt.
		if self.floor <= 0.0 {
			self.floor = rms.max(0.0005);
		} else if rms < self.floor {
			self.floor += (rms - self.floor) * 0.3;
		} else {
			self.floor += (rms - self.floor) * 0.004;
		}
		self.floor = self.floor.clamp(0.0005, 0.08);
		// How far above the noise a voice has to be, and what's left of anything below.
		let (over, keep) = if level >= 2 { (4.0, 0.0) } else { (2.5, 0.25) };
		let open = self.floor * over;
		let want = if rms >= open {
			1.0
		} else {
			let t = ((rms - self.floor) / (open - self.floor).max(1e-6)).clamp(0.0, 1.0);
			keep + (1.0 - keep) * t * t
		};
		// Opens fast (a word's start), closes gently (its tail).
		let step = if want > self.gain { 0.6 } else { 0.15 };
		let g0 = self.gain;
		self.gain += (want - self.gain) * step;
		let n = x.len() as f32;
		for (i, (s, out)) in x.iter().zip(frame.iter_mut()).enumerate() {
			let g = g0 + (self.gain - g0) * (i as f32 / n);
			*out = (s * g * 32768.0).clamp(-32767.0, 32767.0) as i16;
		}
		open.max(0.01) * self.gain.max(0.3)
	}
}

/// Automatic gain on the microphone: brings speech up to a steady level whatever the mic,
/// slowly (so a shout isn't pumped up, and a pause isn't boosted into hiss).
pub struct Agc {
	gain: f32
}

impl Default for Agc {
	fn default() -> Self {
		Agc { gain: 2.0 }
	}
}

impl Agc {
	/// How loud speech should arrive (RMS), and the most it will boost.
	const TARGET: f32 = 0.14;
	const MAX: f32 = 4.0;

	pub fn process(
		&mut self,
		frame: &mut [i16]
	) {
		let rms = (frame.iter().map(|s| (*s as f32 / 32768.0).powi(2)).sum::<f32>() / frame.len() as f32).sqrt();
		// Only speech moves it (the quiet between words leaves it where it is).
		if rms > 0.004 {
			let want = (Self::TARGET / rms).clamp(0.5, Self::MAX);
			let k = if want < self.gain { 0.25 } else { 0.03 };
			self.gain += (want - self.gain) * k;
		}
		let g0 = self.gain;
		for s in frame.iter_mut() {
			// Soft-limited, so a peak rounds off rather than cracking.
			let x = *s as f32 / 32768.0 * g0;
			*s = ((x / (1.0 + x.abs() * 0.3)).clamp(-1.0, 1.0) * 32767.0) as i16;
		}
	}
}

/// What one remote speaker's voice goes through when acoustics are on.
struct Vox {
	fx:     ChannelFx,
	/// Next time to look at the scene again (seconds).
	next:   f32,
	gain:   f32,
	dir:    Vec3,
	target: Vec3,
	vol:    f32,
	last:   f32,
	ring:   f32
}

impl Vox {
	fn new() -> Self {
		Vox {
			fx:     ChannelFx::new(RATE as f32, FxParams::default()),
			next:   0.0,
			gain:   1.0,
			dir:    Vec3::Z,
			target: Vec3::Z,
			vol:    0.0,
			last:   -10.0,
			ring:   0.0
		}
	}
}

/// Mono samples to interleaved stereo, panned toward `pan` (-1 left .. 1 right).
fn panned(
	mono: &[f32],
	pan: f32
) -> Vec<f32> {
	let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
	let (l, r) = (a.cos(), a.sin());
	mono.iter().flat_map(|x| [x * l, x * r]).collect()
}

/// Play what came in: by distance for nearby talk, crackly and flat for the radio.
///
/// With acoustics on (settings), nearby talk also goes through the traced scene:
/// walls muffle and quieten it, a doorway turns it toward the opening, and the
/// rooms (theirs and yours) ring and echo on it; with them off it is exactly as before.
#[allow(clippy::too_many_arguments)]
fn play(
	time: Res<Time>,
	mut events: MessageReader<VoiceIn>,
	player: Res<Player>,
	mut radio: ResMut<Radio>,
	mut rng: Local<u32>,
	settings: Res<crate::settings::Settings>,
	mut rooms: Local<std::collections::HashMap<u8, Reverb>>,
	mut vox: Local<std::collections::HashMap<u8, Vox>>,
	mut ac: Option<ResMut<crate::audio::acoustics::Acoustics>>,
	cam: Query<&GlobalTransform, With<crate::player::WorldCamera>>,
	(net, mut talking): (Res<Net>, ResMut<Talking>)
) {
	let dead = |id: u8| net.dead(id);
	talking.tick(time.delta_secs(), dead);
	let gain = settings.voice * settings.master;
	let now = time.elapsed_secs();
	let dt = time.delta_secs();
	let guard = AUDIO.lock().unwrap();
	let Some(a) = guard.as_ref() else {
		events.clear();
		return;
	};
	let acoustic = ac.as_ref().is_some_and(|a| a.on());
	let traced = ac
		.as_ref()
		.is_some_and(|a| a.mode == crate::audio::acoustics::Mode::Traced);
	let right = cam.single().map(|t| t.right().as_vec3()).unwrap_or(Vec3::X);
	let ear = player.pos + Vec3::Y * 1.6;
	let mut heard: Vec<u8> = Vec::new();
	for v in events.read() {
		if dead(v.id) {
			continue;
		}
		let d = v.pos.distance(player.pos);
		let floors = ((v.pos.y - player.pos.y).abs() / crate::maps::extension::LEVEL).round();
		let curve = (1.0 - ((d - 3.0) / (PROX_RANGE - 3.0)).clamp(0.0, 1.0)).powf(1.5);
		// (Acoustics on: the floors in the way are walls to the tracer, not a flat factor.)
		let near = if v.chan & 1 != 0 {
			curve * if acoustic { 1.0 } else { 0.35f32.powf(floors) }
		} else {
			0.0
		};
		let on_radio = v.chan & 2 != 0 && radio.on && radio.battery > 0.0;
		if near > 0.01 || on_radio {
			talking.hear(v.id);
		}
		if near > 0.01 && acoustic {
			let ac = ac.as_mut().unwrap();
			let st = vox.entry(v.id).or_insert_with(Vox::new);
			if now >= st.next {
				st.next = now + 0.2;
				let src = v.pos + Vec3::Y * 1.6;
				let fx = ac.evaluate(src, ear, 9.0);
				let mut p = FxParams {
					gain: 1.0,
					cutoff_hz: fx.cutoff_hz.min(7000.0),
					..Default::default()
				};
				if traced && ac.voice_reverb {
					let room = ac.room_for(src);
					crate::audio::acoustics::systems::room_into(&mut p, &room, fx.path_len, 1.0);
				}
				st.gain = fx.gain;
				st.target = fx.dir;
				st.fx.set_target(p);
			}
			let smooth = 1.0 - (-dt / 0.2).exp();
			st.dir = (st.dir + (st.target - st.dir) * smooth).normalize_or(st.target);
			let s: Vec<f32> = v
				.samples
				.iter()
				.map(|x| {
					let mut y = *x as f32 / 32768.0;
					if !traced {
						// Simple: the old room colour, plus the walls.
						let inside = crate::outside::from_building(v.pos.x, v.pos.z) <= 0.0 || v.pos.y > 1.0;
						let far = ((d - 2.0) / (PROX_RANGE - 2.0)).clamp(0.0, 1.0);
						let (wet, size) = if inside {
							(0.22 + far * 0.45 + floors.min(2.0) * 0.1, 0.84)
						} else {
							(0.06 + far * 0.1, 0.55)
						};
						y = rooms.entry(v.id).or_insert_with(Reverb::new).process(y, wet, size);
					}
					st.fx.process(y).clamp(-1.0, 1.0)
				})
				.collect();
			st.vol = near * st.gain * 1.6 * gain;
			st.last = now;
			st.ring = 2.5;
			heard.push(v.id);
			let pan = st.dir.dot(right);
			let _ = a.out.send((512 + v.id as u16, panned(&s, pan), st.vol, 2));
		} else if near > 0.01 {
			// The room they're in: the concrete halls ring, outside there's hardly anything
			// to bounce off. The further away, the more of what reaches you is the room.
			let inside = crate::outside::from_building(v.pos.x, v.pos.z) <= 0.0 || v.pos.y > 1.0;
			let far = ((d - 2.0) / (PROX_RANGE - 2.0)).clamp(0.0, 1.0);
			let (wet, size) = if inside {
				(0.22 + far * 0.45 + floors.min(2.0) * 0.1, 0.84)
			} else {
				(0.06 + far * 0.1, 0.55)
			};
			let room = rooms.entry(v.id).or_insert_with(Reverb::new);
			let s: Vec<f32> = v
				.samples
				.iter()
				.map(|x| room.process(*x as f32 / 32768.0, wet, size))
				.collect();
			let _ = a.out.send((v.id as u16 * 2, s, near * 1.6 * gain, 1));
		}
		if on_radio {
			radio.heard = 0.0;
			// Band-limited and crushed, with hiss.
			let mut last = 0.0f32;
			let s: Vec<f32> = v
				.samples
				.iter()
				.map(|x| {
					*rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
					let hiss = ((*rng >> 9) as f32 / 8388608.0 - 0.5) * 0.05;
					let y = *x as f32 / 32768.0;
					let hp = y - last * 0.85;
					last = y;
					((hp * 2.2).clamp(-0.6, 0.6) + hiss).clamp(-1.0, 1.0)
				})
				.collect();
			let _ = a.out.send((v.id as u16 * 2 + 1, s, 0.9 * gain, 1));
		}
	}
	// Let the room ring out after someone stops talking: feed it silence for a while.
	if acoustic {
		for (id, st) in vox.iter_mut() {
			if dead(*id) {
				st.ring = 0.0;
			}
			if heard.contains(id) || st.ring <= 0.0 || now - st.last < 0.35 {
				continue;
			}
			st.ring -= dt;
			if st.fx.level < 2e-4 {
				st.ring = 0.0;
				continue;
			}
			let n = ((dt * RATE as f32) as usize).min(RATE as usize / 4);
			let s: Vec<f32> = (0..n).map(|_| st.fx.process(0.0).clamp(-1.0, 1.0)).collect();
			let pan = st.dir.dot(right);
			let _ = a.out.send((512 + *id as u16, panned(&s, pan), st.vol, 2));
		}
	}
}

fn radio_keys(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<crate::Controls>,
	net: Res<Net>,
	mut radio: ResMut<Radio>,
	mut subs: ResMut<crate::story::Subtitles>
) {
	radio.heard += time.delta_secs();
	if !net.ready {
		return;
	}
	if controls.locked && keys.just_pressed(KeyCode::KeyB) {
		if radio.battery <= 0.0 {
			subs.say("Radio's dead.", 1.6);
		} else {
			radio.on = !radio.on;
		}
	}
	if controls.locked && keys.just_pressed(KeyCode::KeyM) {
		radio.muted = !radio.muted;
	}
	if radio.on {
		radio.battery = (radio.battery - time.delta_secs()).max(0.0);
		if radio.battery <= 0.0 {
			radio.on = false;
			subs.say("...and the radio's dead.", 2.0);
		}
	}
}

#[derive(Component)]
struct RadioText;

#[derive(Component)]
struct CodeText;

/// The host's game code, top right, for their friends to type in.
fn code_ui(
	mut commands: Commands,
	net: Res<Net>,
	title: Res<crate::title::Title>,
	shown: Query<(), With<CodeText>>
) {
	let Some(code) = net.code.as_ref().filter(|_| crate::net::is_host() && !title.on) else {
		return;
	};
	if shown.is_empty() {
		commands.spawn((
			CodeText,
			Text::new(format!("GAME CODE\n{code}")),
			TextFont {
				font_size: FontSize::Px(26.0),
				..default()
			},
			crate::hud::Face::Osd,
			TextColor(Color::srgb(0.95, 0.9, 0.7)),
			TextLayout::justify(Justify::Right),
			Node {
				position_type: PositionType::Absolute,
				right: Val::Percent(4.8),
				top: Val::Percent(5.0),
				..default()
			}
		));
	}
}

fn radio_ui(
	mut commands: Commands,
	net: Res<Net>,
	radio: Res<Radio>,
	mut text: Query<(&mut Text, &mut TextColor), With<RadioText>>,
	title: Res<crate::title::Title>,
	story: Res<Story>
) {
	if !net.ready || title.on {
		return;
	}
	let Ok((mut t, mut c)) = text.single_mut() else {
		commands.spawn((
			RadioText,
			Text::new(""),
			TextFont {
				font_size: FontSize::Px(16.0),
				..default()
			},
			crate::hud::Face::Osd,
			TextColor(Color::WHITE),
			Node {
				position_type: PositionType::Absolute,
				right: Val::Percent(4.8),
				bottom: Val::Percent(8.6),
				..default()
			}
		));
		return;
	};
	let secs = radio.battery.ceil() as u32;
	let mic = if matches!(story.outcome, Outcome::Caught(_)) {
		"MIC OFF"
	} else if radio.muted {
		"MIC OFF [M]"
	} else if radio.talking < 0.25 {
		"MIC ●"
	} else {
		"MIC"
	};
	let state = if radio.battery <= 0.0 {
		"RADIO DEAD".to_string()
	} else if radio.on {
		format!(
			"RADIO ON  {}:{:02}  [V] TALK  [B] OFF{}",
			secs / 60,
			secs % 60,
			if radio.heard < 0.3 { "  ((RX))" } else { "" }
		)
	} else {
		format!("RADIO OFF  {}:{:02}  [B] ON", secs / 60, secs % 60)
	};
	let s = format!("{mic}    {state}");
	if t.0 != s {
		t.0 = s;
	}
	c.0 = if radio.on {
		Color::srgb(0.7, 1.0, 0.7)
	} else {
		Color::srgba(0.85, 0.85, 0.8, 0.8)
	};
}

#[derive(Component)]
struct Talkers;

/// A 16x16 speaker with two sound waves, white on nothing.
fn speaker_icon() -> Image {
	use bevy::{asset::RenderAssetUsages, render::render_resource::Extent3d, render::render_resource::TextureDimension, render::render_resource::TextureFormat};
	const N: u32 = 64;
	let mut px = Vec::with_capacity((N * N * 4) as usize);
	for y in 0..N {
		for x in 0..N {
			let (x, y) = ((x as f32 + 0.5) / N as f32, ((y as f32 + 0.5) / N as f32 - 0.5).abs());
			let body = (0.06..0.24).contains(&x) && y < 0.14;
			let cone = (0.2..0.46).contains(&x) && y < 0.14 + (x - 0.2) * 0.9;
			let r = ((x - 0.46).powi(2) + y * y).sqrt();
			let wave = x > 0.5 && y < (x - 0.46) * 1.1 && ((r - 0.22).abs() < 0.045 || (r - 0.42).abs() < 0.045);
			px.extend([255, 255, 255, if body || cone || wave { 255 } else { 0 }]);
		}
	}
	Image::new(
		Extent3d {
			width:                 N,
			height:                N,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		px,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::RENDER_WORLD
	)
}

/// Who's talking: a small speaker and a name each, just above the radio line.
fn talkers_ui(
	mut commands: Commands,
	net: Res<Net>,
	talking: Res<Talking>,
	title: Res<crate::title::Title>,
	mut images: ResMut<Assets<Image>>,
	mut icon: Local<Option<Handle<Image>>>,
	mut shown: Local<Vec<String>>,
	ui: Query<Entity, With<Talkers>>
) {
	let names: Vec<String> = if title.on || !net.ready {
		Vec::new()
	} else {
		// (In the order of the players, so names don't swap places.)
		net.remotes
			.iter()
			.filter(|r| talking.0.iter().any(|x| x.0 == r.id))
			.map(|r| r.name.clone())
			.collect()
	};
	if names == *shown && ui.is_empty() == names.is_empty() {
		return;
	}
	for e in &ui {
		commands.entity(e).despawn();
	}
	*shown = names;
	if shown.is_empty() {
		return;
	}
	let icon = icon.get_or_insert_with(|| images.add(speaker_icon())).clone();
	let tint = Color::srgba(0.9, 0.9, 0.84, 0.75);
	commands
		.spawn((
			Talkers,
			Node {
				position_type: PositionType::Absolute,
				right: Val::Percent(4.8),
				bottom: Val::Percent(12.0),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::FlexEnd,
				row_gap: Val::Px(2.0),
				..default()
			}
		))
		.with_children(|col| {
			for n in shown.iter() {
				col.spawn(Node {
					align_items: AlignItems::Center,
					column_gap: Val::Px(6.0),
					..default()
				})
				.with_children(|row| {
					row.spawn((
						ImageNode::new(icon.clone()).with_color(tint),
						Node {
							width: Val::Px(14.0),
							height: Val::Px(14.0),
							..default()
						}
					));
					row.spawn((
						Text::new(n.clone()),
						TextFont {
							font_size: FontSize::Px(16.0),
							..default()
						},
						crate::hud::Face::Osd,
						TextColor(tint)
					));
				});
			}
		});
}

// ---- the codec: 32 kbps ------------------------------------------------------------
// Down to 8 kHz and 4 bits a sample (a sign and a 3-bit log level, like a very cheap
// telephone line): 160 samples in 80 bytes per 20 ms frame. Crunchy on purpose.

const LEVELS: [f32; 8] = [
	0.0,
	1.0 / 127.0,
	3.0 / 127.0,
	7.0 / 127.0,
	15.0 / 127.0,
	31.0 / 127.0,
	63.0 / 127.0,
	1.0
];

fn code(x: f32) -> u8 {
	let a = x.abs();
	let m = (0..8)
		.min_by(|i, j| (LEVELS[*i] - a).abs().total_cmp(&(LEVELS[*j] - a).abs()))
		.unwrap_or(0) as u8;
	m | if x < 0.0 { 8 } else { 0 }
}

fn level(c: u8) -> f32 {
	let v = LEVELS[(c & 7) as usize];
	if c & 8 != 0 {
		-v
	} else {
		v
	}
}

const IMA_STEPS: [i32; 89] = [
	7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
	118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
	1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
	6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
	32767
];
const IMA_INDEX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

/// One IMA ADPCM step: the 4-bit code back to a sample, moving the predictor and step.
fn ima_step(
	code: u8,
	pred: &mut i32,
	index: &mut i32
) {
	let step = IMA_STEPS[*index as usize];
	let mut diff = step >> 3;
	if code & 4 != 0 {
		diff += step;
	}
	if code & 2 != 0 {
		diff += step >> 1;
	}
	if code & 1 != 0 {
		diff += step >> 2;
	}
	*pred = if code & 8 != 0 { *pred - diff } else { *pred + diff }.clamp(-32768, 32767);
	*index = (*index + IMA_INDEX[code as usize]).clamp(0, 88);
}

/// 16 kHz samples in, IMA ADPCM out: full rate at 4 bits a sample (64 kbps). Each packet
/// starts from its own predictor and step, so a lost one doesn't garble the next.
pub fn encode(frame: &[i16]) -> Vec<u8> {
	let first = frame.first().copied().unwrap_or(0) as i32;
	// The step to start from: about the size of the frame's first changes.
	let swing = frame.windows(2).take(8).map(|w| (w[1] as i32 - w[0] as i32).abs()).max().unwrap_or(0);
	let mut index = IMA_STEPS.iter().position(|s| *s >= swing).unwrap_or(88) as i32;
	let mut pred = first;
	let mut out = Vec::with_capacity(3 + frame.len() / 2);
	out.extend_from_slice(&(first as i16).to_le_bytes());
	out.push(index as u8);
	let mut low: Option<u8> = None;
	for s in frame {
		let step = IMA_STEPS[index as usize];
		let mut diff = *s as i32 - pred;
		let mut code = 0u8;
		if diff < 0 {
			code = 8;
			diff = -diff;
		}
		if diff >= step {
			code |= 4;
			diff -= step;
		}
		if diff >= step >> 1 {
			code |= 2;
			diff -= step >> 1;
		}
		if diff >= step >> 2 {
			code |= 1;
		}
		ima_step(code, &mut pred, &mut index);
		match low.take() {
			None => low = Some(code),
			Some(l) => out.push(l | code << 4)
		}
	}
	if let Some(l) = low {
		out.push(l);
	}
	out
}

/// IMA ADPCM in (as `encode` packs it), 16 kHz samples out.
pub fn decode(bytes: &[u8]) -> Vec<i16> {
	if bytes.len() < 3 {
		return Vec::new();
	}
	let mut pred = i16::from_le_bytes([bytes[0], bytes[1]]) as i32;
	let mut index = (bytes[2] as i32).clamp(0, 88);
	let mut out = Vec::with_capacity((bytes.len() - 3) * 2);
	for b in &bytes[3..] {
		for code in [b & 15, b >> 4] {
			ima_step(code, &mut pred, &mut index);
			out.push(pred as i16);
		}
	}
	out
}

// ---- reverb ----------------------------------------------------------------------
// Freeverb's layout scaled to 16 kHz: four damped feedback combs in parallel for the
// tail, two allpasses in series to smear it, and a short pre-delay before it starts.

struct Comb {
	buf:   Vec<f32>,
	i:     usize,
	store: f32
}

impl Comb {
	fn new(n: usize) -> Self {
		Comb {
			buf:   vec![0.0; n],
			i:     0,
			store: 0.0
		}
	}
	fn tick(
		&mut self,
		x: f32,
		feedback: f32,
		damp: f32
	) -> f32 {
		let y = self.buf[self.i];
		self.store = y * (1.0 - damp) + self.store * damp;
		self.buf[self.i] = x + self.store * feedback;
		self.i = (self.i + 1) % self.buf.len();
		y
	}
}

struct Allpass {
	buf: Vec<f32>,
	i:   usize
}

impl Allpass {
	fn tick(
		&mut self,
		x: f32
	) -> f32 {
		let b = self.buf[self.i];
		let y = b - x;
		self.buf[self.i] = x + b * 0.5;
		self.i = (self.i + 1) % self.buf.len();
		y
	}
}

pub struct Reverb {
	pre:    Vec<f32>,
	pi:     usize,
	combs:  Vec<Comb>,
	passes: Vec<Allpass>
}

impl Reverb {
	fn new() -> Self {
		Reverb {
			pre:    vec![0.0; 16 * 18],
			pi:     0,
			combs:  [405, 431, 463, 492].into_iter().map(Comb::new).collect(),
			passes: [202, 160]
				.into_iter()
				.map(|n| Allpass {
					buf: vec![0.0; n],
					i:   0
				})
				.collect()
		}
	}
	/// One sample: the dry voice plus `wet` of the room; `size` is how long it rings.
	fn process(
		&mut self,
		x: f32,
		wet: f32,
		size: f32
	) -> f32 {
		let delayed = self.pre[self.pi];
		self.pre[self.pi] = x;
		self.pi = (self.pi + 1) % self.pre.len();
		let input = delayed * 0.3;
		let mut tail: f32 = self.combs.iter_mut().map(|c| c.tick(input, size, 0.35)).sum();
		for a in &mut self.passes {
			tail = a.tick(tail);
		}
		(x * (1.0 - wet * 0.5) + tail * wet).clamp(-1.0, 1.0)
	}
}

#[cfg(test)]
mod denoise_tests {
	use super::*;

	fn frame(
		t0: usize,
		hum: f32,
		voice: f32,
		seed: &mut u32
	) -> Vec<i16> {
		(0..FRAME)
			.map(|i| {
				*seed ^= *seed << 13;
				*seed ^= *seed >> 17;
				*seed ^= *seed << 5;
				let n = (*seed as f32 / u32::MAX as f32 - 0.5) * 2.0 * hum;
				let t = (t0 + i) as f32 / RATE as f32;
				let v = voice * (std::f32::consts::TAU * 220.0 * t).sin();
				((n + v) * 32767.0) as i16
			})
			.collect()
	}

	fn rms(f: &[i16]) -> f32 {
		(f.iter().map(|s| (*s as f32 / 32768.0).powi(2)).sum::<f32>() / f.len() as f32).sqrt()
	}

	#[test]
	fn names_go_when_they_stop_talking_or_die() {
		let mut t = Talking::default();
		t.hear(1);
		t.hear(2);
		t.hear(1);
		assert_eq!(t.0.len(), 2);
		t.tick(0.1, |id| id == 2);
		assert_eq!(t.0.iter().map(|x| x.0).collect::<Vec<_>>(), [1]);
		t.tick(LINGER, |_| false);
		assert!(t.0.is_empty());
	}

	#[test]
	fn steady_noise_is_pushed_down_and_a_voice_comes_through() {
		for level in [1u8, 2] {
			let mut d = Denoise::default();
			let mut seed = 0x1234_5678;
			let mut t = 0;
			// Two seconds of a fan: learnt, then pushed down.
			let mut quiet = 1.0;
			for _ in 0..100 {
				let mut f = frame(t, 0.03, 0.0, &mut seed);
				t += FRAME;
				let open = d.process(&mut f, level);
				quiet = rms(&f);
				assert!(open > 0.0);
			}
			// Someone speaks over it.
			let mut loud = 0.0;
			for _ in 0..10 {
				let mut f = frame(t, 0.03, 0.3, &mut seed);
				t += FRAME;
				d.process(&mut f, level);
				loud = rms(&f);
			}
			println!("level {level}: noise left {quiet:.4}, voice {loud:.3}");
			assert!(quiet < 0.03 * 0.3, "level {level}: the fan still comes through at {quiet}");
			assert!(loud > 0.15, "level {level}: the voice was cut to {loud}");
		}
	}
}

#[cfg(test)]
mod codec_tests {
	use std::f32::consts::TAU;

	use super::*;

	#[test]
	fn speech_survives_the_codec() {
		// A voice-like signal: a few harmonics with a moving pitch, at speaking level.
		let frame: Vec<i16> = (0..FRAME)
			.map(|i| {
				let t = i as f32 / RATE as f32;
				let f = 180.0 + 40.0 * (t * 9.0).sin();
				let v = 0.25 * (TAU * f * t).sin() + 0.12 * (TAU * 2.0 * f * t).sin() + 0.06 * (TAU * 5.0 * f * t).sin();
				(v * 32767.0) as i16
			})
			.collect();
		let bytes = encode(&frame);
		let back = decode(&bytes);
		assert_eq!(back.len(), frame.len());
		let err = frame.iter().zip(&back).map(|(a, b)| ((*a as f32 - *b as f32) / 32768.0).powi(2)).sum::<f32>();
		let sig = frame.iter().map(|a| (*a as f32 / 32768.0).powi(2)).sum::<f32>();
		let snr = 10.0 * (sig / err.max(1e-12)).log10();
		println!("{} bytes a frame, SNR {snr:.1} dB", bytes.len());
		assert!(snr > 20.0, "SNR {snr}");
		assert!(bytes.len() <= 3 + FRAME / 2);
	}
}
