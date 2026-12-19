//! The journal: everything you have found, reachable from the pause menu, to read
//! again. Local to you (co-op teammates have their own).

use crate::ui::button::Button;
use bevy::{prelude::*, ui::FocusPolicy};

use super::{reader::Reader, Journal, Library};
use crate::{
	hud::{Face, DIM, TEXT},
	Controls
};

const PER_PAGE: usize = 12;
const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.9);

#[derive(Component)]
pub struct JournalRoot;
#[derive(Component)]
pub struct JournalList;
#[derive(Component)]
pub struct JournalRow(usize);
#[derive(Component, Clone, Copy)]
pub enum JournalClick {
	Prev,
	Next,
	Close
}

pub fn spawn_root(mut commands: Commands) {
	commands
		.spawn((
			JournalRoot,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::Center,
				padding: UiRect::left(Val::Percent(9.0)),
				row_gap: Val::Px(8.0),
				display: Display::None,
				..default()
			},
			BackgroundColor(Color::srgba(0.02, 0.02, 0.02, 0.95)),
			FocusPolicy::Block,
			GlobalZIndex(30)
		))
		.with_children(|p| {
			p.spawn((
				Text::new("JOURNAL"),
				TextFont {
					font_size: FontSize::Px(40.0),
					..default()
				},
				Face::Display,
				TextColor(TEXT)
			));
			p.spawn((
				Node {
					width: Val::Px(40.0),
					height: Val::Px(2.0),
					margin: UiRect::bottom(Val::Px(14.0)),
					..default()
				},
				BackgroundColor(ACCENT)
			));
			p.spawn((
				JournalList,
				Node {
					flex_direction: FlexDirection::Column,
					row_gap: Val::Px(4.0),
					width: Val::Px(620.0),
					..default()
				}
			));
			p.spawn(Node {
				margin: UiRect::top(Val::Px(16.0)),
				column_gap: Val::Px(10.0),
				..default()
			})
			.with_children(|r| {
				for (label, click) in [
					("<", JournalClick::Prev),
					(">", JournalClick::Next),
					("Back", JournalClick::Close)
				] {
					button(
						r,
						label,
						click,
						if matches!(click, JournalClick::Close) {
							130.0
						} else {
							44.0
						}
					);
				}
			});
		});
}

fn button(
	p: &mut ChildSpawnerCommands,
	label: &str,
	click: JournalClick,
	width: f32
) {
	p.spawn((
		Button::default(),
		click,
		Node {
			border_radius: BorderRadius::all(Val::Px(3.0)),
			width: Val::Px(width),
			height: Val::Px(34.0),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		},
		BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06))
	))
	.with_child((
		Text::new(label),
		TextFont {
			font_size: FontSize::Px(16.0),
			..default()
		},
		Face::Semibold,
		TextColor(TEXT)
	));
}

/// Clicks on rows and buttons, and Esc.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn input(
	mut journal: ResMut<Journal>,
	mut reader: ResMut<Reader>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	rows: Query<(&Interaction, &JournalRow), Changed<Interaction>>,
	mut buttons: Query<(&Interaction, &JournalClick, &mut BackgroundColor), Changed<Interaction>>
) {
	if !journal.open {
		return;
	}
	if controls.locked {
		journal.open = false;
		return;
	}
	for (i, JournalRow(idx)) in &rows {
		if *i == Interaction::Pressed && reader.open.is_none() {
			reader.pending = Some(*idx);
		}
	}
	let pages = journal.found.len().div_ceil(PER_PAGE).max(1);
	for (i, click, mut bg) in &mut buttons {
		bg.0 = match i {
			Interaction::Pressed => Color::srgba(0.93, 0.78, 0.5, 0.35),
			Interaction::Hovered => Color::srgba(1.0, 1.0, 1.0, 0.14),
			Interaction::None => Color::srgba(1.0, 1.0, 1.0, 0.06)
		};
		if *i != Interaction::Pressed {
			continue;
		}
		match click {
			JournalClick::Prev => journal.page = journal.page.saturating_sub(1),
			JournalClick::Next => journal.page = (journal.page + 1).min(pages - 1),
			JournalClick::Close => journal.open = false
		}
	}
	if keys.just_pressed(KeyCode::Escape) && reader.open.is_none() {
		journal.open = false;
	}
}

/// Show the screen and keep its list current.
pub fn show(
	mut commands: Commands,
	journal: Res<Journal>,
	lib: Res<Library>,
	reader: Res<Reader>,
	mut root: Query<&mut Node, With<JournalRoot>>,
	list: Query<(Entity, Option<&Children>), With<JournalList>>,
	mut last: Local<(usize, usize, bool)>
) {
	let want = journal.open;
	if let Ok(mut n) = root.single_mut() {
		let d = if want { Display::Flex } else { Display::None };
		if n.display != d {
			n.display = d;
		}
	}
	let key = (journal.found.len(), journal.page, want);
	if !want || *last == key {
		*last = key;
		return;
	}
	*last = key;
	let _ = &reader;
	let Ok((list, kids)) = list.single() else { return };
	for k in kids.into_iter().flatten() {
		commands.entity(*k).despawn();
	}
	commands.entity(list).with_children(|p| {
		p.spawn((
			Text::new(format!("{} found", journal.found.len())),
			TextFont {
				font_size: FontSize::Px(14.0),
				..default()
			},
			Face::Italic,
			TextColor(DIM)
		));
		if journal.found.is_empty() {
			p.spawn((
				Text::new("Nothing yet. Papers, books and photographs you read are kept here."),
				TextFont {
					font_size: FontSize::Px(16.0),
					..default()
				},
				TextColor(DIM)
			));
		}
		for idx in journal.found.iter().skip(journal.page * PER_PAGE).take(PER_PAGE) {
			let Some(r) = lib.0.items.get(*idx) else { continue };
			p.spawn((
				Button::default(),
				JournalRow(*idx),
				Node {
					width: Val::Percent(100.0),
					height: Val::Px(28.0),
					padding: UiRect::horizontal(Val::Px(10.0)),
					align_items: AlignItems::Center,
					column_gap: Val::Px(14.0),
					..default()
				},
				BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05))
			))
			.with_children(|row| {
				row.spawn((
					Text::new(r.kind.noun().to_uppercase()),
					TextFont {
						font_size: FontSize::Px(12.0),
						..default()
					},
					Face::Osd,
					TextColor(ACCENT),
					Node {
						width: Val::Px(110.0),
						..default()
					}
				));
				row.spawn((
					Text::new(r.title.replace("{name}", "you")),
					TextFont {
						font_size: FontSize::Px(16.0),
						..default()
					},
					TextColor(TEXT)
				));
			});
		}
	});
}
