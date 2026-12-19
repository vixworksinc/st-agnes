//! Saving the character next to settings.txt (%APPDATA%\StAgnes), plus named presets
//! in a `looks` folder beside it.

use std::path::PathBuf;

use super::{
	schema::Appearance,
	validate::{clean_name, parse, to_text}
};

/// The StAgnes folder, found the same way settings.txt's is.
pub fn dir() -> Option<PathBuf> {
	std::env::var_os("APPDATA").map(|d| std::path::Path::new(&d).join("StAgnes"))
}

fn current_file() -> Option<PathBuf> {
	dir().map(|d| d.join("character.ron"))
}

fn presets_dir() -> Option<PathBuf> {
	dir().map(|d| d.join("looks"))
}

/// The saved character, or the stock one when there is none or it is unreadable.
pub fn load() -> Appearance {
	current_file()
		.and_then(|p| std::fs::read_to_string(p).ok())
		.and_then(|t| parse(&t).ok())
		.unwrap_or_default()
}

pub fn save(a: &Appearance) {
	// (What the story's put you in isn't yours to keep.)
	if crate::journey::share::costume() {
		return;
	}
	let Some(p) = current_file() else { return };
	write(&p, a);
}

fn write(
	p: &std::path::Path,
	a: &Appearance
) {
	if let Some(d) = p.parent() {
		let _ = std::fs::create_dir_all(d);
	}
	let _ = std::fs::write(p, to_text(a));
}

/// A file name made only of letters, digits, space, dash and underscore.
pub fn file_stem(name: &str) -> String {
	clean_name(name)
		.chars()
		.map(|c| {
			if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
				c
			} else {
				'_'
			}
		})
		.collect::<String>()
		.trim()
		.to_string()
}

/// Saves a named preset; returns the name used.
pub fn save_preset(
	name: &str,
	a: &Appearance
) -> Option<String> {
	let stem = file_stem(name);
	if stem.is_empty() {
		return None;
	}
	let p = presets_dir()?.join(format!("{stem}.ron"));
	let mut a = a.clone();
	a.name = stem.clone();
	write(&p, &a);
	Some(stem)
}

/// Saved preset names, sorted.
pub fn list_presets() -> Vec<String> {
	let Some(d) = presets_dir() else { return Vec::new() };
	let mut v: Vec<String> = std::fs::read_dir(d)
		.into_iter()
		.flatten()
		.flatten()
		.filter_map(|e| {
			let p = e.path();
			(p.extension()? == "ron").then(|| p.file_stem()?.to_str().map(String::from))?
		})
		.collect();
	v.sort();
	v.truncate(64);
	v
}

pub fn load_preset(name: &str) -> Option<Appearance> {
	let p = presets_dir()?.join(format!("{}.ron", file_stem(name)));
	parse(&std::fs::read_to_string(p).ok()?).ok()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn file_names_are_safe() {
		assert_eq!(file_stem("../../etc/passwd"), "______etc_passwd");
		assert_eq!(file_stem("  My Look-1 "), "My Look-1");
		assert_eq!(file_stem(""), "");
	}

	#[test]
	fn write_and_read_back() {
		let d = std::env::temp_dir().join(format!("stagnes-look-{}", std::process::id()));
		let p = d.join("x.ron");
		let mut a = super::super::presets::random(5);
		a.name = "Test".into();
		write(&p, &a);
		let back = parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
		assert_eq!(back, a);
		let _ = std::fs::remove_dir_all(d);
	}
}
