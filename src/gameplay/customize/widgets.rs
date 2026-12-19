//! The customiser's building blocks: buttons, labelled rows and the colour picker,
//! each tagged with a component the screen's systems read.

use crate::ui::button::Button;
use bevy::prelude::*;

use super::{
	camera::Focus,
	layout::{Control, Tab},
	schema::{Hue, *}
};
use crate::{
	hud::{Face, DIM, TEXT},
	ui::slider::{self, Slider}
};

pub const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.9);
pub const BTN: Color = Color::srgba(1.0, 1.0, 1.0, 0.07);
pub const BTN_ON: Color = Color::srgba(0.93, 0.78, 0.5, 0.35);

#[derive(Component)]
pub struct TabBtn(pub Tab);
#[derive(Component)]
pub struct ParamSlider(pub Param);
#[derive(Component)]
pub struct ParamValue(pub Param);
#[derive(Component)]
pub struct PickBtn(pub Choice, pub i32);
#[derive(Component)]
pub struct PickValue(pub Choice);
#[derive(Component)]
pub struct HueBtn(pub Hue);
#[derive(Component)]
pub struct Swatch(pub Rgb);
#[derive(Component)]
pub struct RgbSlider(pub usize);
#[derive(Component)]
pub struct HueTitle;
#[derive(Component)]
pub struct StatusLine;
#[derive(Component)]
pub struct PresetName;
#[derive(Component)]
pub struct SwatchRow;
/// The camera looks here while the pointer is over this control.
#[derive(Component)]
pub struct FocusOn(pub Focus);
/// The rows of the open tab.
#[derive(Component)]
pub struct PanelBody;
/// The 3D preview.
#[derive(Component)]
pub struct PreviewPane;

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Action {
	Randomize,
	Reset,
	SavePreset,
	LoadPreset,
	PresetPrev,
	PresetNext,
	Done
}

pub const GENERAL: [Rgb; 16] = [
	[0.05, 0.05, 0.06],
	[0.2, 0.2, 0.22],
	[0.5, 0.5, 0.52],
	[0.9, 0.9, 0.88],
	[0.55, 0.12, 0.1],
	[0.85, 0.3, 0.12],
	[0.9, 0.78, 0.2],
	[0.3, 0.45, 0.2],
	[0.12, 0.3, 0.2],
	[0.15, 0.35, 0.6],
	[0.1, 0.15, 0.35],
	[0.45, 0.2, 0.55],
	[0.45, 0.3, 0.18],
	[0.7, 0.55, 0.35],
	[0.9, 0.5, 0.6],
	[0.15, 0.55, 0.55]
];

pub fn color(c: Rgb) -> Color {
	Color::srgb(c[0], c[1], c[2])
}

pub fn text(
	p: &mut ChildSpawnerCommands,
	s: &str,
	size: f32,
	c: Color,
	w: f32
) {
	p.spawn((
		Text::new(s),
		TextFont {
			font_size: FontSize::Px(size),
			..default()
		},
		Face::Semibold,
		TextColor(c),
		Node {
			width: if w > 0.0 { Val::Px(w) } else { Val::Auto },
			..default()
		}
	));
}

pub fn button<'a>(
	p: &'a mut ChildSpawnerCommands,
	label: &str,
	w: f32,
	h: f32,
	tag: impl Bundle
) -> EntityCommands<'a> {
	let mut e = p.spawn((
		Button::default(),
		tag,
		Node {
			border_radius: BorderRadius::all(Val::Px(3.0)),
			width: Val::Px(w),
			height: Val::Px(h),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		},
		BackgroundColor(BTN)
	));
	e.with_children(|b| {
		b.spawn((
			Text::new(label),
			TextFont {
				font_size: FontSize::Px(14.0),
				..default()
			},
			Face::Semibold,
			TextColor(TEXT)
		));
	});
	e
}

fn row<'a>(p: &'a mut ChildSpawnerCommands<'_>) -> EntityCommands<'a> {
	p.spawn(Node {
		align_items: AlignItems::Center,
		column_gap: Val::Px(8.0),
		height: Val::Px(27.0),
		..default()
	})
}

/// One row of the open tab.
pub fn control_row(
	p: &mut ChildSpawnerCommands,
	ctl: Control,
	look: &Appearance
) {
	let focus = ctl.focus().unwrap_or(Focus::Full);
	row(p).with_children(|r| match ctl {
		Control::Slider(param) => {
			let i = param.info();
			text(r, i.label, 14.0, DIM, 150.0);
			let mut s = Slider::new(i.min, i.max, 0.0, false);
			s.value = look.get(param);
			slider::spawn_slider(r, s, 170.0, &[]).insert((ParamSlider(param), FocusOn(focus)));
			r.spawn((
				ParamValue(param),
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(14.0),
					..default()
				},
				Face::Semibold,
				TextColor(TEXT)
			));
		}
		Control::Pick(c) => {
			text(r, c.label(), 14.0, DIM, 150.0);
			button(r, "<", 26.0, 22.0, (PickBtn(c, -1), FocusOn(focus)));
			r.spawn((
				PickValue(c),
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(14.0),
					..default()
				},
				Face::Semibold,
				TextColor(TEXT),
				TextLayout::justify(Justify::Center),
				Node {
					width: Val::Px(118.0),
					justify_content: JustifyContent::Center,
					..default()
				}
			));
			button(r, ">", 26.0, 22.0, (PickBtn(c, 1), FocusOn(focus)));
		}
		Control::Color(h, label) => {
			text(r, label, 14.0, DIM, 150.0);
			r.spawn((
				Button::default(),
				HueBtn(h),
				FocusOn(focus),
				Node {
					border_radius: BorderRadius::all(Val::Px(3.0)),
					width: Val::Px(170.0),
					height: Val::Px(20.0),
					border: UiRect::all(Val::Px(2.0)),
					..default()
				},
				BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.3)),
				BackgroundColor(color(look.hue(h)))
			));
		}
	});
}

/// The colour picker: a row of swatches and three RGB sliders for the active colour.
pub fn picker(p: &mut ChildSpawnerCommands) {
	p.spawn((
		HueTitle,
		Text::new("COLOUR"),
		TextFont {
			font_size: FontSize::Px(13.0),
			..default()
		},
		Face::Semibold,
		TextColor(DIM),
		Node {
			margin: UiRect::top(Val::Px(6.0)),
			..default()
		}
	));
	p.spawn((
		SwatchRow,
		Node {
			flex_wrap: FlexWrap::Wrap,
			column_gap: Val::Px(4.0),
			row_gap: Val::Px(4.0),
			width: Val::Px(440.0),
			..default()
		}
	));
	for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
		row(p).with_children(|r| {
			text(r, name, 14.0, DIM, 18.0);
			let mut s = Slider::new(0.0, 1.0, 0.0, false);
			s.value = 0.5;
			slider::spawn_slider(r, s, 300.0, &[]).insert(RgbSlider(i));
		});
	}
}

/// Fills the swatch row for the active colour (skin tones for skin).
pub fn fill_swatches(
	p: &mut ChildSpawnerCommands,
	hue: Hue
) {
	let colours: &[Rgb] = if hue == Hue::Skin { &SKIN_TONES } else { &GENERAL };
	for c in colours {
		p.spawn((
			Button::default(),
			Swatch(*c),
			Node {
				border_radius: BorderRadius::all(Val::Px(3.0)),
				width: Val::Px(24.0),
				height: Val::Px(20.0),
				..default()
			},
			BackgroundColor(color(*c))
		));
	}
}
