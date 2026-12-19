//! The editor's look: one dark theme, the game's fonts, and the pieces every panel is built from.

use crate::ui::button::Button;
use bevy::{prelude::*, window::PrimaryWindow};

use super::{state::Cmd, Editor};
use crate::ui::hud::Face;

pub const PANEL: Color = Color::srgba(0.075, 0.08, 0.10, 0.95);
pub const PANEL_EDGE: Color = Color::srgb(0.2, 0.22, 0.27);
pub const BTN: Color = Color::srgb(0.15, 0.165, 0.2);
pub const BTN_HOVER: Color = Color::srgb(0.24, 0.27, 0.34);
pub const BTN_PRESS: Color = Color::srgb(0.12, 0.34, 0.55);
pub const BTN_ACTIVE: Color = Color::srgb(0.14, 0.36, 0.58);
pub const BTN_OFF: Color = Color::srgb(0.1, 0.105, 0.125);
pub const ACCENT: Color = Color::srgb(1.0, 0.78, 0.2);
pub const TEXT: Color = Color::srgb(0.92, 0.93, 0.95);
pub const DIM: Color = Color::srgb(0.6, 0.64, 0.7);
pub const OFF_TEXT: Color = Color::srgb(0.38, 0.4, 0.45);
pub const GOOD: Color = Color::srgb(0.45, 0.85, 0.5);
pub const BAD: Color = Color::srgb(1.0, 0.45, 0.4);
pub const DANGER: Color = Color::srgb(0.62, 0.2, 0.18);
pub const SCRIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);

pub const BODY: f32 = 15.0;
pub const SMALL: f32 = 12.0;
pub const HEAD: f32 = 26.0;

#[derive(Component)]
pub struct EditorUi;

/// A button: what it does when clicked.
#[derive(Component, Clone)]
pub struct Btn(pub Cmd);

/// What a rebuilt-on-change part of the screen was last built from.
#[derive(Component, Default)]
pub struct Sig(pub String);

/// Hover explanation shown after a short pause.
#[derive(Component, Clone)]
pub struct Tip(pub String);

/// How a button looks in its states.
#[derive(Component, Clone, Copy)]
pub struct Look {
	pub base:  Color,
	pub hover: Color,
	pub press: Color
}

impl Look {
	pub const NORMAL: Look = Look {
		base:  BTN,
		hover: BTN_HOVER,
		press: BTN_PRESS
	};
	pub const DANGER: Look = Look {
		base:  DANGER,
		hover: Color::srgb(0.78, 0.26, 0.22),
		press: Color::srgb(0.9, 0.3, 0.25)
	};
}

/// Keep the interface readable from 1280x720 up to 4K: scale it with the window height.
pub fn scale(
	windows: Query<&Window, With<PrimaryWindow>>,
	mut ui: ResMut<UiScale>,
	mut ed: ResMut<Editor>
) {
	let Ok(w) = windows.single() else { return };
	let s = ((w.height() / 720.0 * 4.0).round() / 4.0).clamp(1.0, 3.0);
	if (ui.0 - s).abs() > 1e-3 {
		ui.0 = s;
	}
	ed.ui_scale = s;
	ed.cursor = w.cursor_position().unwrap_or(Vec2::splat(-1.0));
}

pub fn text(
	s: impl Into<String>,
	size: f32,
	color: Color
) -> impl Bundle {
	(
		Text::new(s),
		TextFont {
			font_size: FontSize::Px(size),
			..default()
		},
		TextColor(color)
	)
}

pub fn heading(
	s: impl Into<String>,
	size: f32,
	color: Color
) -> impl Bundle {
	(text(s, size, color), Face::Display)
}

/// A panel node that stops the mouse reaching the 3D view behind it.
pub fn panel(node: Node) -> impl Bundle {
	(
		node,
		BackgroundColor(PANEL),
		BorderColor::all(PANEL_EDGE),
		Interaction::None,
		FocusPolicy::Block
	)
}

use bevy::ui::FocusPolicy;

/// A button with a label and an optional small second line.
pub fn button(
	p: &mut ChildSpawnerCommands,
	cmd: Cmd,
	label: &str,
	hint: &str,
	tip: &str,
	look: Look,
	min_w: f32
) -> Entity {
	p.spawn((
		Button::default(),
		Btn(cmd.clone()),
		Tip(tip.into()),
		look,
		Node {
			border_radius: BorderRadius::all(Val::Px(5.0)),
			min_width: Val::Px(min_w),
			padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
			flex_direction: FlexDirection::Column,
			align_items: AlignItems::Center,
			justify_content: JustifyContent::Center,
			border: UiRect::all(Val::Px(1.0)),
			..default()
		},
		BackgroundColor(look.base),
		BorderColor::all(PANEL_EDGE)
	))
	.with_children(|b| {
		b.spawn((text(label, BODY, TEXT), BtnLabel(cmd.clone())));
		if !hint.is_empty() {
			b.spawn((text(hint, 10.5, DIM), BtnHint(cmd)));
		}
	})
	.id()
}

/// The label and the small second line of a button, so they can be updated.
#[derive(Component)]
pub struct BtnLabel(pub Cmd);
#[derive(Component)]
pub struct BtnHint(pub Cmd);

/// Colour every button by its state.
pub fn button_look(
	ed: Res<Editor>,
	mut q: Query<(
		&Interaction,
		&Btn,
		&Look,
		&mut BackgroundColor,
		&mut BorderColor,
		&Children
	)>,
	mut texts: Query<&mut TextColor>
) {
	for (i, b, look, mut bg, mut border, kids) in &mut q {
		let (enabled, active) = match &b.0 {
			Cmd::Act(a) => ed.state_of(*a),
			_ => (true, false)
		};
		let hot = match &ed.tour.current().and_then(|s| s.point) {
			Some(a) => b.0 == Cmd::Act(*a),
			None => false
		};
		let c = match (*i, enabled, active) {
			(_, false, _) => BTN_OFF,
			(Interaction::Pressed, _, _) => look.press,
			(Interaction::Hovered, _, _) => look.hover,
			(_, _, true) => BTN_ACTIVE,
			_ => look.base
		};
		if bg.0 != c {
			bg.0 = c;
		}
		let typing = matches!(&b.0, Cmd::Field(f) if ed.field.as_ref().is_some_and(|s| s.field == *f && (s.typing.is_some() || s.scrub)));
		let e = if typing {
			ACCENT
		} else if hot {
			let t = (std::time::SystemTime::now()
				.duration_since(std::time::UNIX_EPOCH)
				.map(|d| d.as_secs_f32())
				.unwrap_or(0.0)
				* 5.0)
				.sin()
				* 0.5
				+ 0.5;
			ACCENT.mix(&Color::srgb(1.0, 1.0, 1.0), t * 0.5)
		} else if active && enabled {
			Color::srgb(0.4, 0.62, 0.9)
		} else {
			PANEL_EDGE
		};
		if border.top != e {
			border.set_all(e);
		}
		let tc = if enabled { TEXT } else { OFF_TEXT };
		for k in kids.iter() {
			if let Ok(mut t) = texts.get_mut(k) {
				if t.0 != tc && t.0 != DIM {
					t.0 = tc;
				}
			}
		}
	}
}
