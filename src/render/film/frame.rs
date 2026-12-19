//! The picture is a camcorder's: 4:3, the way VHS was shot, centred in the screen with
//! black either side (still fullscreen). The world and the hand/HUD cameras are cut down
//! to that area; a camera behind them paints the rest of the window black.

use bevy::{
	prelude::*,
	render::camera::Viewport,
	window::PrimaryWindow
};

use crate::{gameplay::viewmodel::VmCamera, player::WorldCamera};

/// Width over height of the picture (4:3, like the tape).
pub const ASPECT: f32 = 4.0 / 3.0;

#[derive(Component)]
pub(super) struct Bars;

/// The black either side: clears the whole window, draws nothing.
pub(super) fn bars(mut commands: Commands) {
	commands.spawn((
		Bars,
		Camera2d,
		Camera {
			order: -1,
			clear_color: ClearColorConfig::Custom(Color::BLACK),
			..default()
		},
		bevy::render::view::RenderLayers::none()
	));
}

/// Keep the cameras on the 4:3 area in the middle of the window, whatever its size.
pub(super) fn frame(
	window: Query<&Window, With<PrimaryWindow>>,
	mut cams: Query<&mut Camera, Or<(With<WorldCamera>, With<VmCamera>)>>
) {
	let Ok(w) = window.single() else { return };
	let (ww, wh) = (w.physical_width(), w.physical_height());
	if ww == 0 || wh == 0 {
		return;
	}
	let (pw, ph) = if ww as f32 / wh as f32 > ASPECT {
		(((wh as f32) * ASPECT).round() as u32, wh)
	} else {
		(ww, ((ww as f32) / ASPECT).round() as u32)
	};
	let want = Viewport {
		physical_position: UVec2::new((ww - pw) / 2, (wh - ph) / 2),
		physical_size: UVec2::new(pw, ph),
		..default()
	};
	for mut c in &mut cams {
		let same = c.viewport.as_ref().is_some_and(|v| v.physical_position == want.physical_position && v.physical_size == want.physical_size);
		if !same {
			c.viewport = Some(want.clone());
		}
	}
}
