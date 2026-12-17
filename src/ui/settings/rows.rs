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
	Graphics,
	Camera
}

pub(super) const ROWS: [(Row, &str); 13] = [
	(Row::Footage, "Camcorder effects"),
	(Row::Camera, "Camera style"),
	(Row::Graphics, "Graphics quality"),
	(Row::Display, "Display"),
	(Row::Vsync, "VSync"),
	(Row::MotionBlur, "Motion blur"),
	(Row::DepthOfField, "Depth of field"),
	(Row::Fov, "Field of view"),
	(Row::Sensitivity, "Mouse sensitivity"),
	(Row::Master, "Master volume"),
	(Row::Music, "Music volume"),
	(Row::Effects, "Effects volume"),
	(Row::Voice, "Voice chat volume")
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
		Row::Graphics => QUALITY[s.graphics as usize].into(),
		Row::Camera => if s.cs_camera { "CS" } else { "Camcorder" }.into()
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
		Row::Camera => s.cs_camera = !s.cs_camera,
		Row::Graphics => s.graphics = (s.graphics as i32 + d).clamp(0, 3) as u8
	}
}
