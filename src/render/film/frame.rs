//! The picture is a camcorder's: nearly square like VHS (a little wider than its 4:3),
//! centred with black either side, still fullscreen. The bars are two black panels at the
//! back of the HUD, so the HUD itself stays the whole screen at its usual size. (The view
//! up and down is the same, so what's left between them is exactly a 3:2 camera's picture.)

use bevy::{prelude::*, window::PrimaryWindow};

/// Width over height of the picture.
pub const ASPECT: f32 = 1.5;

#[derive(Component)]
pub(super) struct Bar;

pub(super) fn bars(mut commands: Commands) {
	for left in [true, false] {
		commands.spawn((
			Bar,
			Node {
				position_type: PositionType::Absolute,
				top: Val::Px(0.0),
				bottom: Val::Px(0.0),
				left: if left { Val::Px(0.0) } else { Val::Auto },
				right: if left { Val::Auto } else { Val::Px(0.0) },
				width: Val::Px(0.0),
				..default()
			},
			BackgroundColor(Color::BLACK),
			// Behind every other piece of the HUD and the menus.
			GlobalZIndex(i32::MIN + 1)
		));
	}
}

/// As wide as it takes to leave the picture its shape, whatever the window.
pub(super) fn frame(
	window: Query<&Window, With<PrimaryWindow>>,
	mut bars: Query<&mut Node, With<Bar>>
) {
	let Ok(w) = window.single() else { return };
	let side = ((w.width() - w.height() * ASPECT) * 0.5).max(0.0);
	for mut n in &mut bars {
		if n.width != Val::Px(side) {
			n.width = Val::Px(side);
		}
	}
}
