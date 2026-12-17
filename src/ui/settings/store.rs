use super::*;

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
	pub fullscreen:     bool,
	pub vsync:          bool,
	/// 0 off .. 3 high.
	pub motion_blur:    u8,
	pub depth_of_field: bool,
	pub fov:            f32,
	pub sensitivity:    f32,
	pub master:         f32,
	pub music:          f32,
	pub effects:        f32,
	/// Other players' voices (nearby and on the radio).
	pub voice:          f32,
	/// 0 low .. 3 ultra: shadows, ambient occlusion, reflections, volumetric fog.
	pub graphics:       u8,
	/// Counter-Strike camera (bob, roll, landing) or the original camcorder one.
	pub cs_camera:      bool,
	/// The camcorder look: grain, scanlines, the viewfinder display.
	pub footage:        bool
}

impl Default for Settings {
	fn default() -> Self {
		Settings {
			fullscreen:     true,
			vsync:          true,
			motion_blur:    2,
			depth_of_field: true,
			fov:            75.0,
			sensitivity:    0.0022,
			master:         1.0,
			music:          0.5,
			effects:        1.0,
			voice:          1.0,
			graphics:       3,
			cs_camera:      true,
			footage:        true
		}
	}
}

impl Settings {
	fn path() -> Option<std::path::PathBuf> {
		std::env::var_os("APPDATA").map(|d| std::path::Path::new(&d).join("StAgnes").join("settings.txt"))
	}

	pub fn load() -> Self {
		let mut s = Settings::default();
		let Some(text) = Self::path().and_then(|p| std::fs::read_to_string(p).ok()) else {
			return s;
		};
		for line in text.lines() {
			let Some((k, v)) = line.split_once('=') else { continue };
			let (k, v) = (k.trim(), v.trim());
			let f = v.parse::<f32>().ok();
			let b = v == "true";
			match k {
				"fullscreen" => s.fullscreen = b,
				"vsync" => s.vsync = b,
				"motion_blur" => s.motion_blur = v.parse().unwrap_or(s.motion_blur).min(3),
				"depth_of_field" => s.depth_of_field = b,
				"fov" => s.fov = f.unwrap_or(s.fov).clamp(60.0, 100.0),
				"sensitivity" => s.sensitivity = f.unwrap_or(s.sensitivity).clamp(0.0003, 0.01),
				"master" => s.master = f.unwrap_or(s.master).clamp(0.0, 1.0),
				"music" => s.music = f.unwrap_or(s.music).clamp(0.0, 1.0),
				"effects" => s.effects = f.unwrap_or(s.effects).clamp(0.0, 1.0),
				"footage" => s.footage = b,
				"voice" => s.voice = f.unwrap_or(s.voice).clamp(0.0, 1.0),
				"cs_camera" => s.cs_camera = b,
				"graphics" => s.graphics = v.parse().unwrap_or(s.graphics).min(3),
				_ => {}
			}
		}
		s
	}

	pub(super) fn save(&self) {
		let Some(p) = Self::path() else { return };
		if let Some(dir) = p.parent() {
			let _ = std::fs::create_dir_all(dir);
		}
		let text = format!(
            "fullscreen={}\nvsync={}\nmotion_blur={}\ndepth_of_field={}\nfov={}\nsensitivity={}\nmaster={}\nmusic={}\neffects={}\nfootage={}\nvoice={}\ngraphics={}\ncs_camera={}\n",
            self.fullscreen, self.vsync, self.motion_blur, self.depth_of_field, self.fov, self.sensitivity, self.master, self.music, self.effects, self.footage, self.voice, self.graphics, self.cs_camera
        );
		let _ = std::fs::write(p, text);
	}

	pub fn window_mode(&self) -> WindowMode {
		if self.fullscreen {
			WindowMode::BorderlessFullscreen(MonitorSelection::Current)
		} else {
			WindowMode::Windowed
		}
	}

	pub fn present_mode(&self) -> PresentMode {
		if self.vsync && !std::env::args().any(|a| a == "--fps") {
			PresentMode::AutoVsync
		} else {
			PresentMode::AutoNoVsync
		}
	}
}
