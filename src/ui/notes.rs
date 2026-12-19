//! What's new: a card over the title the first time the game's started after an update. A
//! click anywhere or any key and it's gone, and it doesn't come back until the next one.

use crate::ui::button::Button;
use bevy::prelude::*;

use crate::{hud::Face, title::Title};

/// Change this (and `NEWS`) with every update worth telling about.
const EDITION: &str = "2026-12-19 story radio";
const NEWS: [(&str, &str); 10] = [
	("STORY MODE", "You're hired by text. Drive the van to the store, the mall, the school and the hospital."),
	("THE VAN'S RADIO", "Three songs, mixed together as you drive, in a different order every time."),
	("NEW MAP: WINTERGROVE MALL", "Three floors of shops, eight tapes, three guards on shift."),
	("SNEAK PAST THEM", "They only know what they see and hear. Crouch and stay behind them."),
	("THE TALL MAN", "He walks the school on his rounds now, and steps through the walls."),
	("NEW MAP: HOLLOWAY HIGH", "Eight pages and one tall man. Pick it on the main menu."),
	("HIDE IN LOCKERS", "Get in before he sees you and he can't find you."),
	("NEW ENDINGS", "The police come for you on every map. It doesn't go how you'd hope."),
	("THE STORM", "Black clouds, pouring rain and lightning a long way off."),
	("FIXED", "The firecracker sign is gone, and so is the freezing between maps.")
];

#[derive(Component)]
struct Card;

pub struct NotesPlugin;

impl Plugin for NotesPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Update, notes.run_if(crate::world::haunted));
	}
}

/// Beside the game, like the player's name: the last edition they've seen.
fn seen_file() -> std::path::PathBuf {
	std::env::current_exe()
		.ok()
		.and_then(|p| p.parent().map(|d| d.join("notes_seen.txt")))
		.unwrap_or_else(|| "notes_seen.txt".into())
}

fn seen(file: Option<&str>) -> bool {
	file.is_some_and(|s| s.trim() == EDITION)
}

fn notes(
	mut commands: Commands,
	time: Res<Time>,
	title: Res<Title>,
	card: Query<(Entity, &Interaction), With<Card>>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut done: Local<Option<bool>>
) {
	let over = done.get_or_insert_with(|| seen(std::fs::read_to_string(seen_file()).ok().as_deref()));
	if *over {
		return;
	}
	let Ok((e, press)) = card.single() else {
		if title.on {
			spawn(&mut commands);
		}
		return;
	};
	// (The title's own pictures: one with the card up, the rest without.)
	if time.elapsed_secs() > 15.0 && std::env::args().any(|a| a == "--title-shot") {
		keys.press(KeyCode::Space);
	}
	if *press == Interaction::Pressed || keys.get_just_pressed().next().is_some() || !title.on {
		*over = true;
		keys.clear_just_pressed(KeyCode::Escape);
		commands.entity(e).despawn();
		if let Err(e) = std::fs::write(seen_file(), EDITION) {
			warn!("couldn't note that the news has been read: {e}");
		}
	}
}

fn spawn(commands: &mut Commands) {
	let words = |text: &str, size: f32, face: Face, ink: Color| {
		(
			Text::new(text),
			TextFont {
				font_size: FontSize::Px(size),
				..default()
			},
			face,
			TextColor(ink)
		)
	};
	let red = Color::srgb(0.78, 0.07, 0.05);
	let dim = Color::srgba(0.86, 0.88, 0.9, 0.72);
	commands
		.spawn((
			Card,
			Button::default(),
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::Center,
				..default()
			},
			BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.72)),
			// (Over the menu, under the loading screen.)
			GlobalZIndex(130)
		))
		.with_children(|p| {
			p.spawn((
				Node {
					width: Val::Px(600.0),
					max_width: Val::Percent(92.0),
					flex_direction: FlexDirection::Column,
					padding: UiRect::axes(Val::Px(30.0), Val::Px(24.0)),
					row_gap: Val::Px(11.0),
					border: UiRect::top(Val::Px(3.0)),
					..default()
				},
				BorderColor::all(red),
				BackgroundColor(Color::srgba(0.02, 0.022, 0.026, 0.97)),
				bevy::ui::FocusPolicy::Pass
			))
			.with_children(|c| {
				c.spawn(words("WHAT'S NEW", 40.0, Face::Display, Color::WHITE));
				for (head, what) in NEWS {
					c.spawn(Node {
						flex_direction: FlexDirection::Column,
						..default()
					})
					.with_children(|l| {
						l.spawn(words(head, 19.0, Face::Caption, Color::srgb(0.95, 0.62, 0.55)));
						l.spawn(words(what, 15.0, Face::Osd, dim));
					});
				}
				c.spawn(words("Click anywhere or press any key to close", 15.0, Face::Osd, Color::WHITE));
			});
		});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_news_is_only_news_once() {
		assert!(!seen(None) && !seen(Some("")) && !seen(Some("an older one")));
		assert!(seen(Some(EDITION)) && seen(Some(&format!("{EDITION}\r\n"))));
	}
}
