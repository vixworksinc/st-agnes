//! The property panel: what the selection is, in plain words, with number fields and a material
//! picker. The raw file text only shows under "Advanced".

use crate::ui::button::Button;
use bevy::prelude::*;

use super::{
	actions::Action,
	chrome::PanelRoot,
	edit,
	ops::friendly_kind,
	state::{Cmd, Field},
	theme::*,
	Editor
};
use crate::maps::data::parse::item_fields;

#[derive(Component)]
pub struct FieldValue(pub Field);
#[derive(Component)]
pub struct AdvText;
#[derive(Component)]
pub struct SwatchBox;
#[derive(Component)]
pub struct MatName;

fn signature(ed: &Editor) -> String {
	match ed.sel_idx() {
		None => format!("none|{}|{}", ed.doc.root, ed.doc.errors.len()),
		Some(i) => format!(
			"{:?}|{}|{}|{}|{}|{}",
			ed.sel,
			ed.advanced,
			ed.has_size(i),
			ed.sel_material().is_some(),
			ed.item_text(i).is_some_and(|t| edit::rotate_deg(t, 90.0).is_some()),
			ed.doc.prims.iter().filter(|p| p.key == ed.doc.prims[i].key).count()
		)
	}
}

fn section(
	p: &mut ChildSpawnerCommands,
	title: &str
) {
	p.spawn(text(title, SMALL + 1.0, DIM));
}

fn field_box(
	p: &mut ChildSpawnerCommands,
	f: Field
) {
	p.spawn(Node {
		flex_direction: FlexDirection::Column,
		flex_grow: 1.0,
		flex_basis: Val::Px(0.0),
		row_gap: Val::Px(2.0),
		..default()
	})
	.with_children(|c| {
		c.spawn(text(f.label().replace(" above floor", ""), SMALL, DIM));
		c.spawn((
			Button::default(),
			Btn(Cmd::Field(f)),
			Tip(format!("{}\n{}", f.label(), f.tip())),
			Look {
				base:  Color::srgb(0.07, 0.075, 0.09),
				hover: Color::srgb(0.12, 0.13, 0.17),
				press: Color::srgb(0.1, 0.2, 0.32)
			},
			Node {
				border_radius: BorderRadius::all(Val::Px(4.0)),
				height: Val::Px(30.0),
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				border: UiRect::all(Val::Px(1.0)),
				..default()
			},
			BackgroundColor(Color::srgb(0.07, 0.075, 0.09)),
			BorderColor::all(PANEL_EDGE)
		))
		.with_child((FieldValue(f), text("", BODY + 1.0, TEXT)));
	});
}

fn row(
	p: &mut ChildSpawnerCommands,
	f: impl FnOnce(&mut ChildSpawnerCommands)
) {
	p.spawn(Node {
		column_gap: Val::Px(6.0),
		width: Val::Percent(100.0),
		..default()
	})
	.with_children(f);
}

pub fn sync(
	mut commands: Commands,
	ed: Res<Editor>,
	mut root: Query<(Entity, &mut Sig), With<PanelRoot>>,
	mut values: Query<(&FieldValue, &mut Text), (Without<AdvText>, Without<MatName>)>,
	mut adv: Query<&mut Text, (With<AdvText>, Without<FieldValue>, Without<MatName>)>,
	mut swatch: Query<&mut BackgroundColor, With<SwatchBox>>,
	mut mat_name: Query<&mut Text, (With<MatName>, Without<AdvText>, Without<FieldValue>)>
) {
	let Ok((root, mut sig)) = root.single_mut() else { return };
	let want = signature(&ed);
	if sig.0 != want {
		sig.0 = want;
		commands.entity(root).despawn_related::<Children>();
		commands.entity(root).with_children(|p| build(p, &ed));
		return; // the new texts are filled in next frame
	}
	for (f, mut t) in &mut values {
		let s = match &ed.field {
			Some(s) if s.field == f.0 && s.typing.is_some() => {
				format!("{}|", s.typing.clone().unwrap_or_default())
			}
			_ => ed.field_value(f.0).map(edit::fmt_num).unwrap_or_else(|| "-".into())
		};
		if t.0 != s {
			t.0 = s;
		}
	}
	if let Some(i) = ed.sel_idx() {
		let s = advanced_text(&ed, i);
		for mut t in &mut adv {
			if t.0 != s {
				t.0 = s.clone();
			}
		}
		if let Some(m) = ed.sel_material() {
			for mut t in &mut mat_name {
				if t.0 != m {
					t.0 = m.clone();
				}
			}
			let c = ed
				.doc
				.mat_colors
				.get(&m)
				.map(|c| Color::srgb(c[0], c[1], c[2]))
				.unwrap_or(Color::srgb(0.5, 0.5, 0.5));
			for mut b in &mut swatch {
				if b.0 != c {
					b.0 = c;
				}
			}
		}
	}
}

fn advanced_text(
	ed: &Editor,
	i: usize
) -> String {
	let p = &ed.doc.prims[i];
	let mut s = format!("{} at {}:{}\n", p.kind, p.key.file, p.line);
	if let Some(item) = ed.item_text(i) {
		for (k, r) in item_fields(item) {
			let v: String = item[r].split_whitespace().collect::<Vec<_>>().join(" ");
			let v = if v.chars().count() > 34 {
				format!("{}...", v.chars().take(34).collect::<String>())
			} else {
				v
			};
			s += &format!("{k}: {v}\n");
		}
	}
	s += "\nThis is read-only. Edit the .ron file in a text editor to change other settings; the editor keeps your comments.";
	s
}

fn build(
	p: &mut ChildSpawnerCommands,
	ed: &Editor
) {
	let Some(i) = ed.sel_idx() else {
		p.spawn(heading("Nothing selected", HEAD, TEXT));
		p.spawn(text(
			"Click any object in the 3D view to select it. Click empty space to deselect.",
			BODY,
			DIM
		));
		p.spawn(text(
			format!(
				"{}\n{} objects in {} file(s)",
				ed.doc.root,
				ed.doc.prims.iter().filter(|p| p.first).count(),
				ed.doc.texts.len()
			),
			BODY,
			DIM
		));
		if !ed.doc.errors.is_empty() {
			p.spawn(text(
				format!(
					"{} problem(s) in this map. Open Advanced in a text editor, or press Reload.",
					ed.doc.errors.len()
				),
				BODY,
				BAD
			));
		}
		row(p, |r| {
			super::chrome::act_button(r, Action::Add);
			super::chrome::act_button(r, Action::Open);
		});
		return;
	};
	let pr = &ed.doc.prims[i];
	p.spawn(heading(friendly_kind(&pr.kind), HEAD, TEXT));
	let mut sub = format!("{} line {}", pr.key.file, pr.line);
	if let Some(l) = &pr.label {
		sub = format!("\"{l}\"  {sub}");
	}
	p.spawn(text(sub, SMALL, DIM));
	let copies = ed.doc.prims.iter().filter(|q| q.key == pr.key).count();
	if copies > 1 {
		p.spawn(text(
			format!("This is one of {copies} copies of the same object. Changing it changes all of them."),
			SMALL + 1.0,
			ACCENT
		));
	}
	if ed.item_text(i).is_some_and(|t| edit::nudge(t, Vec3::X).is_none()) {
		p.spawn(text(
			"This object has no position to change. You can still delete it.",
			BODY,
			DIM
		));
	} else {
		section(p, "Position (metres)");
		row(p, |r| {
			for a in 0..3 {
				field_box(r, Field::Pos(a));
			}
		});
	}
	if ed.has_size(i) {
		section(p, "Size (metres)");
		row(p, |r| {
			for a in 0..3 {
				field_box(r, Field::Size(a));
			}
		});
	}
	if ed.item_text(i).is_some_and(|t| edit::yaw_of(t).is_some()) {
		section(p, "Angle");
		row(p, |r| field_box(r, Field::Angle));
	}
	if ed.item_text(i).is_some_and(|t| edit::rotate_deg(t, 90.0).is_some()) {
		section(p, "Turn");
		row(p, |r| {
			super::chrome::act_button(r, Action::TurnLeft);
			super::chrome::act_button(r, Action::TurnRight);
		});
	}
	if ed.sel_material().is_some() {
		section(p, "Material (what it looks like)");
		p.spawn((
			Button::default(),
			Btn(Cmd::OpenMaterials),
			Tip(
				"Material\nClick to see every material in this map as a coloured swatch with its name, and pick one."
					.into()
			),
			Look::NORMAL,
			Node {
				border_radius: BorderRadius::all(Val::Px(5.0)),
				width: Val::Percent(100.0),
				padding: UiRect::all(Val::Px(6.0)),
				column_gap: Val::Px(10.0),
				align_items: AlignItems::Center,
				border: UiRect::all(Val::Px(1.0)),
				..default()
			},
			BackgroundColor(BTN),
			BorderColor::all(PANEL_EDGE)
		))
		.with_children(|b| {
			b.spawn((
				SwatchBox,
				Node {
					width: Val::Px(34.0),
					height: Val::Px(26.0),
					border: UiRect::all(Val::Px(1.0)),
					..default()
				},
				BackgroundColor(Color::srgb(0.5, 0.5, 0.5)),
				BorderColor::all(Color::WHITE)
			));
			b.spawn((MatName, text("", BODY, TEXT)));
			b.spawn(text("Change...", SMALL, DIM));
		});
	}
	section(p, "This object");
	row(p, |r| {
		super::chrome::act_button(r, Action::Duplicate);
		super::chrome::act_button(r, Action::Delete);
		super::chrome::act_button(r, Action::Focus);
	});
	p.spawn((
		Button::default(),
		Btn(Cmd::ToggleAdvanced),
		Tip("Advanced\nShow the object's settings exactly as they are written in the map file (read-only).".into()),
		Look::NORMAL,
		Node {
			border_radius: BorderRadius::all(Val::Px(4.0)),
			padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
			..default()
		},
		BackgroundColor(BTN)
	))
	.with_child(text(
		if ed.advanced { "Advanced (hide)" } else { "Advanced..." },
		SMALL + 1.0,
		DIM
	));
	if ed.advanced {
		p.spawn((AdvText, text("", SMALL, DIM)));
	}
}
