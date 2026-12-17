//! Error messages in plain English: what happened, where, and what to do. Pure text in, text out.

/// A problem with a map file, ready to show.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Problem {
	/// One or two sentences, no jargon.
	pub text: String,
	pub file: Option<String>,
	pub line: Option<usize>,
	/// Index path of the item (`items[2].children[0]` gives `[2, 0]`), when the checker named one.
	pub path: Vec<usize>
}

/// `items[2].children[0] Wall` gives `[2, 0]`.
fn item_path(part: &str) -> Vec<usize> {
	let mut out = Vec::new();
	let mut rest = part;
	while let Some(a) = rest.find('[') {
		let Some(b) = rest[a..].find(']') else { break };
		if let Ok(n) = rest[a + 1..a + b].parse::<usize>() {
			out.push(n);
		}
		rest = &rest[a + b + 1..];
	}
	out
}

/// `12:5` anywhere in a `file: 12:5: message` string: the line.
fn find_line(raw: &str) -> Option<usize> {
	for part in raw.split(": ") {
		if let Some((a, b)) = part.split_once(':') {
			if let (Ok(l), Ok(_)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
				return Some(l);
			}
		}
	}
	let at = raw.find("line ")?;
	raw[at + 5..]
		.chars()
		.take_while(|c| c.is_ascii_digit())
		.collect::<String>()
		.parse()
		.ok()
}

fn quoted(raw: &str) -> Option<String> {
	let a = raw.find('`')?;
	let b = raw[a + 1..].find('`')?;
	Some(raw[a + 1..a + 1 + b].to_string())
}

/// What a technical message means for someone who has never read a RON file.
pub fn plain(msg: &str) -> String {
	let m = msg.to_lowercase();
	let name = quoted(msg).map(|n| format!(" `{n}`")).unwrap_or_default();
	if m.contains("unknown material") {
		let n = msg.split('"').nth(1).unwrap_or("?");
		format!("an object uses the material \"{n}\", but no material has that name. Pick another one from the material list")
	} else if m.contains("unknown field") {
		format!("an object has a setting{name} that this kind of object does not have")
	} else if m.contains("missing field") {
		format!("an object is missing a setting it needs{name}")
	} else if m.contains("unknown variant") || m.contains("unknown item") {
		format!("a name{name} is not one the game knows (a kind of object or an option)")
	} else if m.contains("closing") || m.contains("unexpected end") || m.contains("eof") {
		"a closing bracket is missing, or there is one too many".into()
	} else if m.contains("opening") {
		"an opening bracket is missing".into()
	} else if m.contains("comma") {
		"a comma is missing or extra between two things".into()
	} else if m.contains("float") || m.contains("integer") || m.contains("number") {
		"a number was expected here but something else was found".into()
	} else if m.contains("string") || m.contains("quote") {
		"a piece of text is missing its closing quote mark".into()
	} else if m.contains("also defined") {
		"two things share one name, and every name may be used once".into()
	} else if m.contains("changed on disk") {
		"the file was changed by another program since you opened it".into()
	} else {
		format!("something in the file is not valid ({})", msg.trim())
	}
}

/// Turn a raw loader error (`file.ron: 12:5: message`) into a `Problem`.
pub fn explain(raw: &str) -> Problem {
	let file = raw
		.split(": ")
		.next()
		.filter(|f| f.ends_with(".ron"))
		.map(str::to_string);
	let line = find_line(raw);
	let path = raw
		.split(": ")
		.find(|p| p.starts_with("items[") || p.starts_with("prefabs"))
		.map(item_path)
		.unwrap_or_default();
	let msg = raw
		.split(": ")
		.filter(|p| {
			!p.ends_with(".ron")
				&& !p.starts_with("items[")
				&& !p
					.split_once(':')
					.is_some_and(|(a, b)| a.trim().parse::<usize>().is_ok() && b.trim().parse::<usize>().is_ok())
		})
		.collect::<Vec<_>>()
		.join(": ");
	let msg = if msg.is_empty() { raw.to_string() } else { msg };
	let place = match (&file, line) {
		(Some(f), Some(l)) => format!("Line {l} of {f}: "),
		(Some(f), None) => format!("In {f}: "),
		(None, Some(l)) => format!("Line {l}: "),
		(None, None) => String::new()
	};
	let place = if line.is_none() && !path.is_empty() {
		match &file {
			Some(f) => format!("In {f}, item number {}: ", path[0] + 1),
			None => format!("Item number {}: ", path[0] + 1)
		}
	} else {
		place
	};
	let mut text = format!("{place}{}.", plain(&msg));
	if let Some(c) = text.get(place.len()..place.len() + 1).map(str::to_uppercase) {
		text.replace_range(place.len()..place.len() + 1, &c);
	}
	Problem { text, file, line, path }
}

/// The dialog's text after a refused save.
pub fn save_refused(p: &Problem) -> String {
	format!(
		"Your changes were NOT saved, so the file on disk is still the way it was and nothing is lost.\n\n{}\n\nUndo \
		 the last change, or press \"Jump to the problem\" to see where it is.",
		p.text
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_ron_error_becomes_a_sentence_with_a_place() {
		let p = explain("test.ron: 12:5: Expected closing `)`");
		assert_eq!(p.file.as_deref(), Some("test.ron"));
		assert_eq!(p.line, Some(12));
		assert!(
			p.text.starts_with("Line 12 of test.ron: A closing bracket"),
			"{}",
			p.text
		);
		assert!(!p.text.contains("12:5"));
	}

	#[test]
	fn common_mistakes_have_plain_words() {
		assert!(plain("unknown field `colour`, expected one of").contains("`colour`"));
		assert!(plain("field `mat`: unknown material \"x\" (closest: y)").contains("\"x\""));
		assert!(plain("missing field `max`").contains("missing a setting"));
		assert!(plain("zzz").contains("not valid"));
	}

	#[test]
	fn the_checkers_item_path_is_kept() {
		let p = explain("r/b.ron: items[2].children[1] Wall: field `mat`: unknown material \"nope\" (closest: a)");
		assert_eq!(p.path, [2, 1]);
		assert_eq!(p.file.as_deref(), Some("r/b.ron"));
		assert!(
			p.text.contains("\"nope\"") && p.text.contains("In r/b.ron, item number 3"),
			"{}",
			p.text
		);
	}

	#[test]
	fn no_place_is_fine() {
		let p = explain("cannot read \"a.ron\"");
		assert_eq!(p.line, None);
		assert!(p.text.ends_with('.'));
	}

	#[test]
	fn the_refusal_says_nothing_was_lost() {
		let t = save_refused(&explain("a.ron: 3:1: missing field `at`"));
		assert!(t.contains("NOT saved") && t.contains("Line 3"));
	}
}
