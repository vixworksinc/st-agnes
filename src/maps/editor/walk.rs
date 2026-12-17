//! Walk mode: drop the player into the map to test it, then come back to editing.

use bevy::{
	prelude::*,
	window::{CursorGrabMode, PrimaryWindow}
};

use super::{gizmo_math::ray_plane_y, state::WalkSave, Editor};
use crate::player::Player;

pub fn apply(
	mut ed: ResMut<Editor>,
	mut player: ResMut<Player>,
	mut windows: Query<&mut Window, With<PrimaryWindow>>
) {
	let Some(want) = ed.want_walk.take() else { return };
	let Ok(mut w) = windows.single_mut() else { return };
	if want && ed.walk.is_none() {
		ed.walk = Some(WalkSave {
			cam_pos:  ed.cam_pos,
			yaw:      ed.yaw,
			pitch:    ed.pitch,
			map_view: ed.map_view
		});
		let fwd = Quat::from_euler(EulerRot::YXZ, ed.yaw, ed.pitch, 0.0) * Vec3::NEG_Z;
		let spot = if ed.map_view {
			Vec3::new(ed.focus.x, 0.0, ed.focus.y)
		} else {
			ray_plane_y(ed.cam_pos, fwd, 0.0)
				.filter(|p| p.distance(ed.cam_pos) < 30.0)
				.unwrap_or(Vec3::new(ed.cam_pos.x, 0.0, ed.cam_pos.z))
		};
		player.pos = spot + Vec3::Y * 0.1;
		player.vel = Vec3::ZERO;
		player.yaw = ed.yaw;
		player.pitch = 0.0;
		ed.map_view = false;
		ed.modal = super::state::Modal::None;
		ed.placing = None;
		w.cursor_options.grab_mode = CursorGrabMode::Locked;
		w.cursor_options.visible = false;
		ed.say("Walking around your map. Esc or F4 goes back to editing.");
	} else if !want {
		if let Some(s) = ed.walk.take() {
			ed.cam_pos = s.cam_pos;
			ed.yaw = s.yaw;
			ed.pitch = s.pitch;
			ed.map_view = s.map_view;
		}
		w.cursor_options.grab_mode = CursorGrabMode::None;
		w.cursor_options.visible = true;
		ed.say("Back to editing.");
	}
}
