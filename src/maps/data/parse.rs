//! Reading map files: RON text to `MapFile`, with every `Include` loaded and
//! cycles refused. Pure logic: files come through a `Source`, so tests use memory.

use std::{collections::BTreeMap, fmt, path::PathBuf};

use ron::extensions::Extensions;

use super::schema::{Item, MapFile};

/// A problem with a map file: which file, where in it, and what.
#[derive(Debug, Clone, PartialEq)]
pub struct MapError {
	pub file: String,
	/// `line:col` for syntax errors, an item path (`items[3] Wall "north"`) and field otherwise.
	pub at:   String,
	pub msg:  String
}

impl fmt::Display for MapError {
	fn fmt(
		&self,
		f: &mut fmt::Formatter<'_>
	) -> fmt::Result {
		if self.at.is_empty() {
			write!(f, "{}: {}", self.file, self.msg)
		} else {
			write!(f, "{}: {}: {}", self.file, self.at, self.msg)
		}
	}
}

/// Where map text comes from.
pub trait Source {
	fn read(
		&self,
		path: &str
	) -> Result<String, String>;
}

/// Files under a directory.
pub struct FsSource(pub PathBuf);

impl Source for FsSource {
	fn read(
		&self,
		path: &str
	) -> Result<String, String> {
		std::fs::read_to_string(self.0.join(path)).map_err(|e| e.to_string())
	}
}

/// Files in memory, for tests.
#[cfg(test)]
pub struct MemSource(pub std::collections::HashMap<String, String>);

#[cfg(test)]
impl Source for MemSource {
	fn read(
		&self,
		path: &str
	) -> Result<String, String> {
		self.0.get(path).cloned().ok_or_else(|| "file not found".to_string())
	}
}

/// A root file and everything it includes, by normalized path.
#[derive(Debug, Default)]
pub struct MapSet {
	pub root:  String,
	pub files: BTreeMap<String, MapFile>
}

/// `a/b/../c.ron` -> `a/c.ron` (leading `..` kept).
pub fn normalize(path: &str) -> String {
	let mut out: Vec<&str> = Vec::new();
	for part in path.split(['/', '\\']) {
		match part {
			"" | "." => {}
			".." => {
				if out.last().is_some_and(|l| *l != "..") {
					out.pop();
				} else {
					out.push("..");
				}
			}
			p => out.push(p)
		}
	}
	out.join("/")
}

/// The path of `file` as seen from the file `from` that includes it.
pub fn join(
	from: &str,
	file: &str
) -> String {
	match from.rsplit_once('/') {
		Some((dir, _)) => normalize(&format!("{dir}/{file}")),
		None => normalize(file)
	}
}

/// Parse one file's text.
pub fn parse_str(
	file: &str,
	text: &str
) -> Result<MapFile, MapError> {
	ron::Options::default()
		.with_default_extension(Extensions::IMPLICIT_SOME)
		.from_str::<MapFile>(text)
		.map_err(|e| MapError {
			file: file.into(),
			at:   format!("{}:{}", e.position.line, e.position.col),
			msg:  e.code.to_string()
		})
}

/// Load `root` and every file it includes (recursively). Syntax errors, missing
/// files and include cycles are all reported; loading goes on past the first.
pub fn load(
	source: &dyn Source,
	root: &str
) -> (MapSet, Vec<MapError>) {
	let root = normalize(root);
	let mut set = MapSet {
		root:  root.clone(),
		files: BTreeMap::new()
	};
	let mut errors = Vec::new();
	let mut stack = vec![root.clone()];
	visit(source, &root, &mut set, &mut errors, &mut stack, None);
	(set, errors)
}

fn visit(
	source: &dyn Source,
	file: &str,
	set: &mut MapSet,
	errors: &mut Vec<MapError>,
	stack: &mut Vec<String>,
	by: Option<(&str, String)>
) {
	if set.files.contains_key(file) {
		return;
	}
	let text = match source.read(file) {
		Ok(t) => t,
		Err(e) => {
			let (from, at) = by.unwrap_or_else(|| (file, String::new()));
			errors.push(MapError {
				file: from.into(),
				at,
				msg: format!("cannot read {file:?}: {e}")
			});
			return;
		}
	};
	let parsed = match parse_str(file, &text) {
		Ok(m) => m,
		Err(e) => {
			errors.push(e);
			return;
		}
	};
	let mut includes = Vec::new();
	collect_includes(&parsed.items, "items", &mut includes);
	for (_, items) in &parsed.prefabs {
		collect_includes(items, "prefabs", &mut includes);
	}
	set.files.insert(file.to_string(), parsed);
	for (path, rel) in includes {
		let target = join(file, &rel);
		if stack.contains(&target) {
			errors.push(MapError {
				file: file.into(),
				at:   path,
				msg:  format!("include cycle: {} -> {target}", stack.join(" -> "))
			});
			continue;
		}
		stack.push(target.clone());
		visit(source, &target, set, errors, stack, Some((file, path)));
		stack.pop();
	}
}

fn collect_includes(
	items: &[Item],
	prefix: &str,
	out: &mut Vec<(String, String)>
) {
	for (i, item) in items.iter().enumerate() {
		let path = describe(prefix, i, item);
		match item {
			Item::Include { file, .. } => out.push((path, file.clone())),
			Item::Group { items, .. } => collect_includes(items, &path, out),
			Item::Node { children, .. } => collect_includes(children, &path, out),
			_ => {}
		}
	}
}

/// `items[3] Wall "name"`: where an item is, for messages.
pub fn describe(
	prefix: &str,
	i: usize,
	item: &Item
) -> String {
	match item.name() {
		Some(n) => format!("{prefix}[{i}] {} {n:?}", item.kind()),
		None => format!("{prefix}[{i}] {}", item.kind())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn mem(files: &[(&str, &str)]) -> MemSource {
		MemSource(files.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect())
	}

	#[test]
	fn parses_a_small_map() {
		let m = parse_str(
			"a.ron",
			r#"(
				materials: { "g": (color: (0.5, 0.5, 0.5), rough: 0.9) },
				items: [ Wall(min: (0, 0, 0), max: (1, 2, 3), mat: "g", name: "w") ]
			)"#
		)
		.unwrap();
		assert_eq!(m.items.len(), 1);
		assert_eq!(m.items[0].name(), Some("w"));
	}

	#[test]
	fn syntax_error_names_file_and_line() {
		let e = parse_str(
			"rooms/a.ron",
			"(\n items: [\n  Wall(min: (0,0,0) max: (1,1,1), mat: \"g\")\n ]\n)"
		)
		.unwrap_err();
		assert_eq!(e.file, "rooms/a.ron");
		assert!(e.at.starts_with("3:"), "{e}");
	}

	#[test]
	fn unknown_field_is_named() {
		let e = parse_str(
			"a.ron",
			"(items: [Wall(min: (0,0,0), max: (1,1,1), mat: \"g\", colour: 3)])"
		)
		.unwrap_err();
		assert!(e.msg.contains("colour"), "{e}");
	}

	#[test]
	fn wrong_type_is_an_error_not_a_panic() {
		assert!(parse_str("a.ron", "(items: [Wall(min: \"x\", max: (1,1,1), mat: \"g\")])").is_err());
		assert!(parse_str("a.ron", "garbage").is_err());
		assert!(parse_str("a.ron", "").is_err());
	}

	#[test]
	fn includes_load_relative_to_the_including_file() {
		let src = mem(&[
			("main.ron", r#"(items: [Include(file: "rooms/a.ron")])"#),
			("rooms/a.ron", r#"(items: [Include(file: "../b.ron")])"#),
			("b.ron", "(items: [])")
		]);
		let (set, errs) = load(&src, "main.ron");
		assert!(errs.is_empty(), "{errs:?}");
		assert_eq!(set.files.len(), 3);
	}

	#[test]
	fn include_cycle_and_missing_file_are_reported() {
		let src = mem(&[
			(
				"a.ron",
				r#"(items: [Include(file: "b.ron"), Include(file: "gone.ron")])"#
			),
			("b.ron", r#"(items: [Include(file: "a.ron")])"#)
		]);
		let (_, errs) = load(&src, "a.ron");
		assert_eq!(errs.len(), 2, "{errs:?}");
		assert!(errs.iter().any(|e| e.msg.contains("cycle")));
		let gone = errs.iter().find(|e| e.msg.contains("gone.ron")).unwrap();
		assert_eq!(gone.file, "a.ron");
		assert_eq!(gone.at, "items[1] Include");
	}

	#[test]
	fn normalize_paths() {
		assert_eq!(normalize("a/./b/../c.ron"), "a/c.ron");
		assert_eq!(normalize("../x.ron"), "../x.ron");
		assert_eq!(join("rooms/a.ron", "../b.ron"), "b.ron");
		assert_eq!(join("a.ron", "rooms/b.ron"), "rooms/b.ron");
	}
}
