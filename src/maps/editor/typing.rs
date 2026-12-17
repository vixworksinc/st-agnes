//! Typing into number fields and the file-name box: which keys do what. Pure.

use bevy::input::keyboard::Key;

#[derive(Debug, PartialEq, Eq)]
pub enum TextEvent {
	None,
	Commit,
	Cancel
}

/// Apply one key press to `buf`. `numeric` only lets digits, `.` and `-` in (a comma counts as a dot);
/// otherwise letters, digits, `_`, `-` and spaces.
pub fn edit_text(
	buf: &mut String,
	key: &Key,
	numeric: bool
) -> TextEvent {
	match key {
		Key::Enter => return TextEvent::Commit,
		Key::Escape => return TextEvent::Cancel,
		Key::Backspace => {
			buf.pop();
		}
		Key::Space if !numeric && buf.len() < 40 => buf.push(' '),
		Key::Character(s) => {
			for c in s.chars() {
				let ok = if numeric {
					c.is_ascii_digit() || c == '.' || c == ',' || c == '-'
				} else {
					c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' '
				};
				if ok && buf.len() < 40 {
					buf.push(if c == ',' { '.' } else { c });
				}
			}
		}
		_ => {}
	}
	TextEvent::None
}

/// A typed number: `1.5`, `-0.25`, `3`. Anything else (or something absurd) is refused.
pub fn parse_number(s: &str) -> Option<f32> {
	let v: f32 = s.trim().replace(',', ".").parse().ok()?;
	(v.is_finite() && v.abs() < 100_000.0).then_some(v)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn press(
		buf: &mut String,
		k: Key,
		numeric: bool
	) -> TextEvent {
		edit_text(buf, &k, numeric)
	}

	#[test]
	fn numbers_only_take_number_keys() {
		let mut b = String::new();
		for c in ["1", ",", "5", "x", "-"] {
			press(&mut b, Key::Character(c.into()), true);
		}
		assert_eq!(b, "1.5-");
		press(&mut b, Key::Backspace, true);
		assert_eq!(b, "1.5");
		assert_eq!(press(&mut b, Key::Enter, true), TextEvent::Commit);
		assert_eq!(press(&mut b, Key::Escape, true), TextEvent::Cancel);
	}

	#[test]
	fn names_take_letters_and_spaces() {
		let mut b = String::new();
		for k in [
			Key::Character("a".into()),
			Key::Space,
			Key::Character("B".into()),
			Key::Character("/".into())
		] {
			press(&mut b, k, false);
		}
		assert_eq!(b, "a B");
	}

	#[test]
	fn parsing_refuses_nonsense() {
		assert_eq!(parse_number(" 2,5 "), Some(2.5));
		assert_eq!(parse_number("-"), None);
		assert_eq!(parse_number("1e30"), None);
		assert_eq!(parse_number("nan"), None);
	}
}
