//! Mouse and keyboard text: button presses, typing into boxes, clicking in the 3D view.

use bevy::{
	input::{keyboard::KeyboardInput, ButtonState},
	prelude::*,
	window::PrimaryWindow
};

use super::{
	actions::Tool,
	edit, gizmo,
	gizmo_math::{snap_step, snap_to},
	state::{Cmd, FieldState, Modal},
	theme::Btn,
	tour::Event,
	typing::{edit_text, parse_number, TextEvent},
	Editor
};
use crate::player::WorldCamera;

/// A button was pressed: queue what it does.
pub fn buttons(
	q: Query<(&Interaction, &Btn), Changed<Interaction>>,
	mut ed: ResMut<Editor>
) {
	for (i, b) in &q {
		if *i != Interaction::Pressed {
			continue;
		}
		match &b.0 {
			Cmd::Field(f) => {
				if ed.field.as_ref().is_some_and(|s| s.field == *f && s.typing.is_some()) {
					continue;
				}
				ed.commit_field();
				let start = ed.field_value(*f).unwrap_or(0.0);
				ed.field = Some(FieldState {
					field: *f,
					start_x: ed.cursor.x,
					start,
					down: true,
					scrub: false,
					typing: None,
					fresh: false
				});
			}
			c => ed.cmds.push(c.clone())
		}
	}
}

impl Editor {
	/// Apply a number being typed.
	pub fn commit_field(&mut self) {
		let Some(f) = self.field.take() else { return };
		if f.scrub {
			self.end_group("Dragged a number");
		}
		if let Some(t) = f.typing {
			match parse_number(&t) {
				Some(v) => {
					if !self.set_field(f.field, v) {
						self.say("That value is not allowed there (sizes must stay above 1 cm).");
					}
				}
				None => self.say(format!("\"{t}\" is not a number. Type something like 2 or 1.5."))
			}
		}
	}
}

/// Keys typed into the open number field or the file-name box.
pub fn typing(
	mut events: MessageReader<KeyboardInput>,
	mut ed: ResMut<Editor>
) {
	for e in events.read() {
		if e.state != ButtonState::Pressed || !ed.typing() {
			continue;
		}
		if let Some(f) = ed.field.as_mut().filter(|f| f.typing.is_some()) {
			let mut buf = f.typing.clone().unwrap_or_default();
			if f.fresh
				&& !matches!(
					e.logical_key,
					bevy::input::keyboard::Key::Enter | bevy::input::keyboard::Key::Escape
				) {
				buf.clear();
				f.fresh = false;
			}
			match edit_text(&mut buf, &e.logical_key, true) {
				TextEvent::Commit => ed.commit_field(),
				TextEvent::Cancel => ed.field = None,
				TextEvent::None => f.typing = Some(buf)
			}
		} else if let Some(mut buf) = ed.name_input.clone() {
			match edit_text(&mut buf, &e.logical_key, false) {
				TextEvent::Commit => ed.cmds.push(Cmd::CreateMap),
				TextEvent::Cancel => ed.cmds.push(Cmd::Close),
				TextEvent::None => ed.name_input = Some(buf)
			}
		}
	}
}

/// Scrubbing a number by dragging sideways; clicking it starts typing.
pub fn fields(
	buttons: Res<ButtonInput<MouseButton>>,
	keys: Res<ButtonInput<KeyCode>>,
	over: Query<(&Interaction, &Btn)>,
	mut ed: ResMut<Editor>
) {
	let Some(mut f) = ed.field.clone() else { return };
	let fine = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
	if f.typing.is_some() {
		let on_field = over
			.iter()
			.any(|(i, b)| *i != Interaction::None && matches!(b.0, Cmd::Field(_)));
		if buttons.just_pressed(MouseButton::Left) && !on_field {
			ed.commit_field();
		}
		return;
	}
	if !f.down {
		return;
	}
	if buttons.pressed(MouseButton::Left) {
		let dx = (ed.cursor.x - f.start_x) / ed.ui_scale;
		if dx.abs() > 5.0 && !f.scrub {
			f.scrub = true;
			ed.begin_group();
		}
		if f.scrub {
			let step = snap_step(ed.grid, ed.snap, fine);
			let steps = (dx / 8.0).round();
			let v = snap_to(f.start, step) + steps * step;
			ed.set_field(f.field, v);
			ed.drag_label = Some(format!("{:.2} m", v));
		}
		ed.field = Some(f);
	} else if f.scrub {
		ed.field = Some(f);
		ed.commit_field();
		ed.drag_label = None;
	} else {
		let v = ed.field_value(f.field).unwrap_or(0.0);
		f.down = false;
		f.typing = Some(edit::fmt_num(v));
		f.fresh = true;
		ed.field = Some(f);
	}
}

/// Hover, click to select, grab handles, place things.
#[allow(clippy::too_many_arguments)]
pub fn pointer(
	windows: Query<&Window, With<PrimaryWindow>>,
	cams: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
	buttons: Res<ButtonInput<MouseButton>>,
	keys: Res<ButtonInput<KeyCode>>,
	ui: Query<&Interaction>,
	mut ed: ResMut<Editor>
) {
	ed.hover = None;
	ed.hover_handle = None;
	ed.over_ui = ui.iter().any(|i| *i != Interaction::None);
	if ed.placing.is_none() {
		ed.ghost = None;
	}
	if ed.walk.is_some() {
		return;
	}
	let fine = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
	let (Ok(w), Ok((cam, gt))) = (windows.single(), cams.single()) else {
		return;
	};
	let Some(cur) = w.cursor_position() else {
		if ed.drag.is_some() && !buttons.pressed(MouseButton::Left) {
			ed.drag_end();
		}
		return;
	};
	let Ok(ray) = cam.viewport_to_world(gt, cur) else {
		return;
	};
	let (ro, rd) = (ray.origin, *ray.direction);
	if ed.drag.is_some() {
		if ed.scripted {
			return; // a screenshot script holds the handle
		}
		if buttons.pressed(MouseButton::Left) {
			ed.drag_update(ro, rd, fine);
		} else {
			ed.drag_end();
		}
		return;
	}
	if ed.modal != Modal::None || ed.over_ui || buttons.pressed(MouseButton::Right) {
		return;
	}
	if ed.placing.is_some() && !ed.map_view {
		let step = snap_step(ed.grid, ed.snap, fine);
		let hit = ed.placing_spot(ro, rd, gt.translation());
		ed.ghost = Some(
			hit.map(|p| Vec3::new(snap_to(p.x, step), p.y, snap_to(p.z, step)))
				.unwrap_or(Vec3::ZERO)
		);
		ed.drag_label = ed
			.ghost
			.map(|g| format!("{:.1}, {:.1}, {:.1}  (snap {} m)", g.x, g.y, g.z, step));
		if buttons.just_pressed(MouseButton::Left) {
			if let Some(g) = ed.ghost {
				ed.place_at(g);
			}
		}
		return;
	}
	if !ed.map_view && ed.tool != Tool::Select {
		ed.hover_handle = gizmo::hit(&ed, cam, gt, cur);
	}
	let picked = super::select::pick(&ed.doc.prims, ro, rd);
	if buttons.just_pressed(MouseButton::Left) {
		if let Some(h) = ed.hover_handle {
			ed.drag_start(h, ro, rd);
		} else {
			ed.select(picked);
			if picked.is_some() {
				ed.tour_event(Event::Selected);
			}
		}
	} else {
		ed.hover = picked;
	}
}
