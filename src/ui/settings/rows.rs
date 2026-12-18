use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Row {
	Display,
	Vsync,
	MotionBlur,
	DepthOfField,
	Fov,
	Sensitivity,
	Master,
	Music,
	Effects,
	Footage,
	Voice,
	Acoustics,
	VoiceReverb,
	Graphics,
	Camera,
	Grain,
	Chromatic,
	Gamma,
	Brightness,
	Foveal,
	Parallax,
	AutoHop,
	VhsIntensity,
	ReduceFlashing,
	Mic,
	Speakers,
	NoiseSuppression,
	MicVolume
}

/// The settings page's tabs, in order.
pub(super) const TABS: [&str; 5] = ["Display", "Graphics", "Camera", "Audio", "Controls"];

/// Every row, with its label and the tab it is on (an index into `TABS`).
pub(super) const ROWS: [(Row, &str, usize); 28] = [
	// Display: the window and the picture's levels.
	(Row::Display, "Display", 0),
	(Row::Vsync, "VSync", 0),
	(Row::Fov, "Field of view", 0),
	(Row::Gamma, "Display gamma", 0),
	(Row::Brightness, "Brightness calibration", 0),
	// Graphics: quality and the costly effects.
	(Row::Graphics, "Graphics quality", 1),
	(Row::Parallax, "Surface depth", 1),
	(Row::MotionBlur, "Motion blur", 1),
	(Row::DepthOfField, "Depth of field", 1),
	// Camera: the camcorder look.
	(Row::Camera, "Camera style", 2),
	(Row::Footage, "Camcorder effects", 2),
	(Row::VhsIntensity, "VHS intensity", 2),
	(Row::Grain, "Film grain", 2),
	(Row::Chromatic, "Lens colour fringing", 2),
	(Row::Foveal, "Night-vision blind spot", 2),
	(Row::ReduceFlashing, "Reduce flashing", 2),
	// Audio.
	(Row::Master, "Master volume", 3),
	(Row::Music, "Music volume", 3),
	(Row::Effects, "Effects volume", 3),
	(Row::Voice, "Voice chat volume", 3),
	(Row::Acoustics, "Acoustics", 3),
	(Row::VoiceReverb, "Voice reverb", 3),
	(Row::Mic, "Microphone", 3),
	(Row::MicVolume, "Microphone volume", 3),
	(Row::Speakers, "Voice chat output", 3),
	(Row::NoiseSuppression, "Noise suppression", 3),
	// Controls.
	(Row::Sensitivity, "Mouse sensitivity", 4),
	(Row::AutoHop, "Auto hop", 4)
];

pub(super) fn value_of(
	s: &Settings,
	r: Row
) -> String {
	let pct = |v: f32| format!("{:.0}%", v * 100.0);
	match r {
		Row::Display => if s.fullscreen { "Fullscreen" } else { "Windowed" }.into(),
		Row::Vsync => if s.vsync { "On" } else { "Off" }.into(),
		Row::MotionBlur => BLUR[s.motion_blur as usize].into(),
		Row::DepthOfField => if s.depth_of_field { "On" } else { "Off" }.into(),
		Row::Fov => format!("{:.0}°", s.fov),
		Row::Sensitivity => format!("{:.1}", s.sensitivity / 0.0022 * 5.0),
		Row::Master => pct(s.master),
		Row::Music => pct(s.music),
		Row::Effects => pct(s.effects),
		Row::Footage => if s.footage { "On" } else { "Off" }.into(),
		Row::Voice => pct(s.voice),
		Row::Acoustics => crate::audio::acoustics::Mode::NAMES[s.acoustics.min(2) as usize].into(),
		Row::VoiceReverb => if s.voice_reverb { "On" } else { "Off" }.into(),
		Row::Graphics => QUALITY[s.graphics as usize].into(),
		Row::VhsIntensity => pct(s.vhs_intensity / 2.0),
		Row::AutoHop => if s.auto_hop { "On" } else { "Off" }.into(),
		Row::Parallax => crate::parallax::ParallaxQuality::NAMES[s.parallax.min(3) as usize].into(),
		Row::Camera => if s.cs_camera { "CS" } else { "Camcorder" }.into(),
		Row::Grain => pct(s.grain),
		Row::Chromatic => pct(s.chromatic),
		Row::Gamma => crate::film::GammaMode::from_index(s.gamma).label().into(),
		Row::Brightness => pct(s.brightness),
		Row::Foveal => if s.foveal { "On" } else { "Off" }.into(),
		Row::ReduceFlashing => if s.reduce_flashing { "On" } else { "Off" }.into(),
		Row::Mic => device_label(&s.mic_device),
		Row::Speakers => device_label(&s.speaker_device),
		Row::NoiseSuppression => ["Off", "Low", "High"][s.noise_suppression.min(2) as usize].into(),
		Row::MicVolume => pct(s.mic_volume)
	}
}

pub(super) fn adjust(
	s: &mut Settings,
	r: Row,
	d: i32
) {
	let df = d as f32;
	let step = |v: f32, by: f32| ((v + by * df) * 100.0).round() / 100.0;
	match r {
		Row::Display => s.fullscreen = !s.fullscreen,
		Row::Vsync => s.vsync = !s.vsync,
		Row::MotionBlur => s.motion_blur = (s.motion_blur as i32 + d).rem_euclid(4) as u8,
		Row::DepthOfField => s.depth_of_field = !s.depth_of_field,
		Row::Fov => s.fov = (s.fov + 5.0 * df).clamp(60.0, 100.0),
		Row::Sensitivity => s.sensitivity = (s.sensitivity * if d > 0 { 1.0 / 0.88 } else { 0.88 }).clamp(0.0003, 0.01),
		Row::Master => s.master = step(s.master, 0.1).clamp(0.0, 1.0),
		Row::Music => s.music = step(s.music, 0.1).clamp(0.0, 1.0),
		Row::Effects => s.effects = step(s.effects, 0.1).clamp(0.0, 1.0),
		Row::Footage => s.footage = !s.footage,
		Row::Voice => s.voice = step(s.voice, 0.1).clamp(0.0, 1.0),
		Row::Acoustics => s.acoustics = (s.acoustics as i32 + d).clamp(0, 2) as u8,
		Row::VoiceReverb => s.voice_reverb = !s.voice_reverb,
		Row::Camera => s.cs_camera = !s.cs_camera,
		Row::Grain => s.grain = step(s.grain, 0.1).clamp(0.0, 2.0),
		Row::Chromatic => s.chromatic = step(s.chromatic, 0.25).clamp(0.0, 3.0),
		Row::Gamma => s.gamma = (s.gamma as i32 + d).rem_euclid(3) as u8,
		Row::Brightness => s.brightness = step(s.brightness, 0.05).clamp(0.5, 1.8),
		Row::Foveal => s.foveal = !s.foveal,
		Row::ReduceFlashing => s.reduce_flashing = !s.reduce_flashing,
		Row::VhsIntensity => s.vhs_intensity = step(s.vhs_intensity, 0.1).clamp(0.0, 2.0),
		Row::AutoHop => s.auto_hop = !s.auto_hop,
		Row::Parallax => s.parallax = (s.parallax as i32 + d).clamp(0, 3) as u8,
		Row::Graphics => s.graphics = (s.graphics as i32 + d).clamp(0, 3) as u8,
		Row::Mic => s.mic_device = next_device(&crate::voice::devices(true), &s.mic_device, d),
		Row::Speakers => s.speaker_device = next_device(&crate::voice::devices(false), &s.speaker_device, d),
		Row::NoiseSuppression => s.noise_suppression = (s.noise_suppression as i32 + d).clamp(0, 2) as u8,
		Row::MicVolume => s.mic_volume = step(s.mic_volume, 0.1).clamp(0.0, 2.0)
	}
}

/// A device setting as shown: its name, or the system default.
fn device_label(name: &str) -> String {
	if name.is_empty() {
		"System default".into()
	} else if name.chars().count() > 28 {
		format!("{}...", name.chars().take(26).collect::<String>())
	} else {
		name.into()
	}
}

/// The next device along (the system default first), wrapping round.
fn next_device(
	list: &[String],
	cur: &str,
	d: i32
) -> String {
	let mut all = vec![String::new()];
	all.extend(list.iter().cloned());
	let i = all.iter().position(|n| n == cur).unwrap_or(0) as i32;
	all[(i + d).rem_euclid(all.len() as i32) as usize].clone()
}

/// How a numeric row becomes a slider. To add one: give the `Row` an entry here
/// (range, step, ticks and how it reads/writes `Settings`).
pub(super) struct SliderDef {
	pub min:   f32,
	pub max:   f32,
	/// 0 = continuous.
	pub step:  f32,
	pub log:   bool,
	/// One label per step, shown under the track (empty: none).
	pub ticks: &'static [&'static str],
	pub get:   fn(&Settings) -> f32,
	pub set:   fn(&mut Settings, f32)
}

pub(super) fn slider_def(r: Row) -> Option<SliderDef> {
	let pct = |get: fn(&Settings) -> f32, set: fn(&mut Settings, f32)| SliderDef {
		min: 0.0,
		max: 1.0,
		step: 0.01,
		log: false,
		ticks: &[],
		get,
		set
	};
	Some(match r {
		Row::Fov => SliderDef {
			min:   60.0,
			max:   100.0,
			step:  1.0,
			log:   false,
			ticks: &[],
			get:   |s| s.fov,
			set:   |s, v| s.fov = v
		},
		Row::Sensitivity => SliderDef {
			min:   0.0003,
			max:   0.01,
			step:  0.0,
			log:   true,
			ticks: &[],
			get:   |s| s.sensitivity,
			set:   |s, v| s.sensitivity = v
		},
		Row::VhsIntensity => SliderDef {
			min:   0.0,
			max:   2.0,
			step:  0.05,
			log:   false,
			ticks: &[],
			get:   |s| s.vhs_intensity,
			set:   |s, v| s.vhs_intensity = v
		},
		Row::Master => pct(|s| s.master, |s, v| s.master = v),
		Row::Music => pct(|s| s.music, |s, v| s.music = v),
		Row::Effects => pct(|s| s.effects, |s, v| s.effects = v),
		Row::Voice => pct(|s| s.voice, |s, v| s.voice = v),
		Row::MotionBlur => SliderDef {
			min:   0.0,
			max:   3.0,
			step:  1.0,
			log:   false,
			ticks: &BLUR,
			get:   |s| s.motion_blur as f32,
			set:   |s, v| s.motion_blur = v as u8
		},
		Row::Acoustics => SliderDef {
			min:   0.0,
			max:   2.0,
			step:  1.0,
			log:   false,
			ticks: &crate::audio::acoustics::Mode::NAMES,
			get:   |s| s.acoustics as f32,
			set:   |s, v| s.acoustics = v as u8
		},
		Row::Graphics => SliderDef {
			min:   0.0,
			max:   3.0,
			step:  1.0,
			log:   false,
			ticks: &QUALITY,
			get:   |s| s.graphics as f32,
			set:   |s, v| s.graphics = v as u8
		},
		_ => return None
	})
}
