//! Voice: proximity chat and the radio.
//!
//! Your microphone is always open in multiplayer (press M to mute). Anyone
//! within about 25 m hears you, quieter with distance and through floors, and
//! so does the guard if you're loud. Hold V to talk on the radio: everyone else
//! with their radio switched on hears you wherever they are, crackly. The radio
//! (B to switch on or off) runs for about four minutes on its battery.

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
	story::Noise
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
		.add_systems(Update, (start, send, play, radio_keys, radio_ui, code_ui).chain());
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
		// Per speaker: a sink, samples waiting to go in, when the last packet came, and the volume.
		struct Voice {
			key:  u16,
			ch:   u16,
			sink: rodio::Sink,
			wait: Vec<f32>,
			last: std::time::Instant,
			vol:  f32
		}
		let mut voices: Vec<Voice> = Vec::new();
		// Packets arrive unevenly over the network: hold 80 ms back before starting
		// (or restarting after a gap) so a late packet doesn't leave a hole.
		const PREROLL: usize = RATE as usize * 80 / 1000;
		while live() {
			let got = out_rx.recv_timeout(std::time::Duration::from_millis(10));
			if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = got {
				return;
			}
			if let Ok((key, samples, vol, ch)) = got {
				let i = match voices.iter().position(|v| v.key == key) {
					Some(i) => i,
					None => {
						let Ok(sink) = rodio::Sink::try_new(&handle) else {
							continue;
						};
						voices.push(Voice {
							key,
							ch,
							sink,
							wait: Vec::new(),
							last: std::time::Instant::now(),
							vol
						});
						voices.len() - 1
					}
				};
				let v = &mut voices[i];
				v.wait.extend(samples);
				v.last = std::time::Instant::now();
				v.vol = v.vol + (vol - v.vol) * 0.3;
			}
			for v in voices.iter_mut() {
				let playing = !v.sink.empty();
				let stale = v.last.elapsed().as_millis() > 120;
				// Far behind: drop the backlog rather than lag.
				if v.sink.len() > 12 {
					v.sink.clear();
					v.sink.play();
				}
				if !v.wait.is_empty() && (playing || v.wait.len() >= PREROLL * v.ch as usize || stale) {
					v.sink.set_volume(v.vol);
					v.sink.append(rodio::buffer::SamplesBuffer::new(
						v.ch,
						RATE,
						std::mem::take(&mut v.wait)
					));
				}
			}
		}
	});
	*AUDIO.lock().unwrap() = Some(Audio {
		mic:     mic_rx,
		out:     out_tx,
		pending: Vec::new()
	});
}

/// Send what the microphone picked up: nearby always (unless muted), on the radio while V is held.
fn send(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<crate::Controls>,
	mut net: ResMut<Net>,
	player: Res<Player>,
	mut radio: ResMut<Radio>,
	mut noise: EventWriter<Noise>,
	mut loud_t: Local<f32>,
	mut hold: Local<f32>,
	mut clean: Local<Denoise>,
	settings: Res<crate::settings::Settings>
) {
	radio.talking += time.delta_secs();
	*loud_t -= time.delta_secs();
	let mut guard = AUDIO.lock().unwrap();
	let Some(a) = guard.as_mut() else { return };
	while let Ok(f) = a.mic.try_recv() {
		a.pending.extend(f);
	}
	let tx_radio = controls.locked && keys.pressed(KeyCode::KeyV) && radio.on && radio.battery > 0.0;
	while a.pending.len() >= FRAME {
		let mut frame: Vec<i16> = a.pending.drain(..FRAME).collect();
		let level = settings.noise_suppression.min(2);
		let open_at = clean.process(&mut frame, level);
		let rms = (frame.iter().map(|s| (*s as f32 / 32768.0).powi(2)).sum::<f32>() / FRAME as f32).sqrt();
		// Voice activation: only send when there's something to hear.
		// Keep the mic open for a moment after the last loud frame, so quiet
		// syllables and word endings aren't clipped out of the middle of a sentence.
		if rms > open_at {
			*hold = 0.45;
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
	mut events: EventReader<VoiceIn>,
	player: Res<Player>,
	mut radio: ResMut<Radio>,
	mut rng: Local<u32>,
	settings: Res<crate::settings::Settings>,
	mut rooms: Local<std::collections::HashMap<u8, Reverb>>,
	mut vox: Local<std::collections::HashMap<u8, Vox>>,
	mut ac: Option<ResMut<crate::audio::acoustics::Acoustics>>,
	cam: Query<&GlobalTransform, With<crate::player::WorldCamera>>
) {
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
			if heard.contains(id) || st.ring <= 0.0 || now - st.last < 0.03 {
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
				font_size: 26.0,
				..default()
			},
			crate::hud::Face::Osd,
			TextColor(Color::srgb(0.95, 0.9, 0.7)),
			TextLayout::new_with_justify(JustifyText::Right),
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
	title: Res<crate::title::Title>
) {
	if !net.ready || title.on {
		return;
	}
	let Ok((mut t, mut c)) = text.single_mut() else {
		commands.spawn((
			RadioText,
			Text::new(""),
			TextFont {
				font_size: 16.0,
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
	let mic = if radio.muted {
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

/// 16 kHz samples in, packed 8 kHz 4-bit codes out.
pub fn encode(frame: &[i16]) -> Vec<u8> {
	// A little gain first so quiet speech still uses the top levels.
	let half: Vec<u8> = frame
		.chunks(2)
		.map(|c| code((c.iter().map(|s| *s as f32).sum::<f32>() / c.len() as f32 / 32768.0 * 2.0).clamp(-1.0, 1.0)))
		.collect();
	half.chunks(2)
		.map(|p| p[0] | p.get(1).copied().unwrap_or(0) << 4)
		.collect()
}

/// Packed codes in, 16 kHz samples out (each 8 kHz sample stretched to two).
pub fn decode(bytes: &[u8]) -> Vec<i16> {
	let mut eight = Vec::with_capacity(bytes.len() * 2);
	for b in bytes {
		eight.push(level(b & 15) * 0.5);
		eight.push(level(b >> 4) * 0.5);
	}
	let mut out = Vec::with_capacity(eight.len() * 2);
	for i in 0..eight.len() {
		let next = eight.get(i + 1).copied().unwrap_or(eight[i]);
		out.push((eight[i] * 32000.0) as i16);
		out.push(((eight[i] + next) * 0.5 * 32000.0) as i16);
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
