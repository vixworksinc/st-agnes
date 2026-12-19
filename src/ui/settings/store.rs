use super::*;

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
	pub fullscreen:      bool,
	pub vsync:           bool,
	/// 0 off .. 3 high.
	pub motion_blur:     u8,
	pub depth_of_field:  bool,
	pub fov:             f32,
	pub sensitivity:     f32,
	pub master:          f32,
	pub music:           f32,
	pub effects:         f32,
	/// Other players' voices (nearby and on the radio).
	pub voice:           f32,
	/// 0 off, 1 simple, 2 traced: walls, doorways and rooms shape what you hear (`audio::acoustics`).
	pub acoustics:       u8,
	/// Rooms ring and echo on other players' voices.
	pub voice_reverb:    bool,
	/// 0 low .. 3 ultra: shadows, ambient occlusion, reflections, volumetric fog.
	pub graphics:        u8,
	/// Counter-Strike camera (bob, roll, landing) or the original camcorder one.
	pub cs_camera:       bool,
	/// The camcorder look: grain, scanlines, the viewfinder display.
	pub footage:         bool,
	/// Film grain, as a multiple of the camera's own (0 off).
	pub grain:           f32,
	/// Lens colour fringing, as a multiple of the camera's own (0 off).
	pub chromatic:       f32,
	/// Display gamma: 0 sRGB, 1 power 2.2, 2 power 2.4.
	pub gamma:           u8,
	/// Brightness calibration, 1 neutral.
	pub brightness:      f32,
	/// Night vision's blind spot in the middle of the view (accessibility: off).
	pub foveal:          bool,
	/// 0 off .. 3 high: parallax mapping depth and cost (`render::parallax`).
	pub parallax:        u8,
	/// Holding jump hops again the moment you land.
	pub auto_hop:        bool,
	/// How hard the VHS look is on, as a multiple of the base strength (0 off).
	pub vhs_intensity:   f32,
	/// Calms the trip and the party's strobes (a few slow pulses, never a fast flash).
	pub reduce_flashing: bool,
	/// Voice chat devices by name (empty: the system default).
	pub mic_device:      String,
	pub speaker_device:  String,
	/// Voice chat noise suppression: 0 off, 1 low, 2 high.
	pub noise_suppression: u8,
	/// Your microphone's level, on top of the automatic gain (1 as it comes).
	pub mic_volume:      f32
}

impl Default for Settings {
	fn default() -> Self {
		Settings {
			fullscreen:      true,
			vsync:           true,
			motion_blur:     2,
			depth_of_field:  true,
			fov:             75.0,
			sensitivity:     0.00088,
			master:          1.0,
			music:           0.5,
			effects:         1.0,
			voice:           1.0,
			acoustics:       2,
			voice_reverb:    true,
			graphics:        3,
			cs_camera:       true,
			footage:         true,
			grain:           0.0,
			chromatic:       0.0,
			gamma:           0,
			brightness:      0.95,
			foveal:          false,
			parallax:        3,
			auto_hop:        true,
			vhs_intensity:   0.2,
			reduce_flashing: true,
			mic_device:      String::new(),
			speaker_device:  String::new(),
			noise_suppression: 0,
			mic_volume:      1.0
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
		// Settings saved before the VHS look was made everyone's default get it once, at 10%
		// (as the menu shows it); after that, whatever each player picks stays.
		let mut vhs_reset = false;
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
				"acoustics" => s.acoustics = v.parse().unwrap_or(s.acoustics).min(2),
				"voice_reverb" => s.voice_reverb = b,
				"cs_camera" => s.cs_camera = b,
				"grain" => s.grain = f.unwrap_or(s.grain).clamp(0.0, 2.0),
				"chromatic" => s.chromatic = f.unwrap_or(s.chromatic).clamp(0.0, 3.0),
				"gamma" => s.gamma = v.parse().unwrap_or(s.gamma).min(2),
				"brightness" => s.brightness = f.unwrap_or(s.brightness).clamp(0.5, 1.8),
				"foveal" => s.foveal = b,
				"vhs_intensity" => s.vhs_intensity = f.unwrap_or(s.vhs_intensity).clamp(0.0, 2.0),
				"auto_hop" => s.auto_hop = b,
				"reduce_flashing" => s.reduce_flashing = b,
				"parallax" => s.parallax = v.parse().unwrap_or(s.parallax).min(3),
				"graphics" => s.graphics = v.parse().unwrap_or(s.graphics).min(3),
				"mic_device" => s.mic_device = v.to_string(),
				"speaker_device" => s.speaker_device = v.to_string(),
				"mic_volume" => s.mic_volume = f.unwrap_or(s.mic_volume).clamp(0.0, 2.0),
				"noise_suppression" => s.noise_suppression = v.parse().unwrap_or(s.noise_suppression).min(2),
				"vhs_reset" => vhs_reset = true,
				_ => {}
			}
		}
		if !vhs_reset {
			s.footage = true;
			s.vhs_intensity = 0.2;
			s.save();
		}
		s
	}

	pub(super) fn save(&self) {
		let Some(p) = Self::path() else { return };
		if let Some(dir) = p.parent() {
			let _ = std::fs::create_dir_all(dir);
		}
		let text = format!(
            "fullscreen={}\nvsync={}\nmotion_blur={}\ndepth_of_field={}\nfov={}\nsensitivity={}\nmaster={}\nmusic={}\neffects={}\nfootage={}\nvoice={}\ngraphics={}\ncs_camera={}\ngrain={}\nchromatic={}\ngamma={}\nbrightness={}\nfoveal={}\nparallax={}\nauto_hop={}\nvhs_intensity={}\nreduce_flashing={}\nacoustics={}\nvoice_reverb={}\nmic_device={}\nspeaker_device={}\nnoise_suppression={}\nmic_volume={}\nvhs_reset=1\n",
            self.fullscreen, self.vsync, self.motion_blur, self.depth_of_field, self.fov, self.sensitivity, self.master, self.music, self.effects, self.footage, self.voice, self.graphics, self.cs_camera, self.grain, self.chromatic, self.gamma, self.brightness, self.foveal, self.parallax, self.auto_hop, self.vhs_intensity, self.reduce_flashing, self.acoustics, self.voice_reverb, self.mic_device, self.speaker_device, self.noise_suppression, self.mic_volume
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
