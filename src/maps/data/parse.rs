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
	let text = match super::consts::expand(source, file, &text) {
		Ok(t) => t,
		Err(msg) => {
			errors.push(MapError {
				file: file.into(),
				at: String::new(),
				msg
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

/// Where one item sits in its file's text, as byte offsets, for tools that edit the text in place
/// (the map editor). `span` covers `Wall(...)`, from the variant name to the closing paren.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemSpan {
	pub kind:     String,
	pub span:     std::ops::Range<usize>,
	/// 1-based line of the variant name.
	pub line:     usize,
	/// The items of a `Group`'s `items` or a `Node`'s `children`.
	pub children: Vec<ItemSpan>
}

/// Every item's span in one file, in the same order `parse_str` builds them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spans {
	pub items:       Vec<ItemSpan>,
	pub prefabs:     Vec<(String, Vec<ItemSpan>)>,
	/// Byte offset of the `]` that closes the top-level `items` list.
	pub items_close: Option<usize>
}

/// Find the items in a map file's text without interpreting them. Comments and strings are skipped.
/// An error means the text is not shaped like a map file (use `parse_str` for the real diagnosis).
pub fn scan_spans(text: &str) -> Result<Spans, String> {
	let mut sc = Scan {
		s: text.as_bytes(),
		i: 0
	};
	let mut out = Spans::default();
	if !sc.eat(b'(') {
		return Err("expected `(` at the start of the file".into());
	}
	while sc.peek() != Some(b')') {
		let key = sc.ident().ok_or("expected a field name")?.to_string();
		if !sc.eat(b':') {
			return Err(format!("expected `:` after `{key}`"));
		}
		match key.as_str() {
			"items" => {
				let (items, close) = sc.list(text)?;
				out.items = items;
				out.items_close = Some(close);
			}
			"prefabs" => {
				if !sc.eat(b'{') {
					return Err("expected `{` after `prefabs:`".into());
				}
				while sc.peek() != Some(b'}') {
					let name = sc.string()?;
					if !sc.eat(b':') {
						return Err("expected `:` after a prefab name".into());
					}
					out.prefabs.push((name, sc.list(text)?.0));
					sc.eat(b',');
				}
				sc.eat(b'}');
			}
			_ => {
				sc.skip_value()?;
			}
		}
		sc.eat(b',');
	}
	Ok(out)
}

/// The fields of one item's text (`Wall(min: .., max: ..)`) as (name, byte range of the value), the
/// range relative to `item`. Only the item's own fields, not those of nested values.
pub fn item_fields(item: &str) -> Vec<(String, std::ops::Range<usize>)> {
	let mut sc = Scan {
		s: item.as_bytes(),
		i: 0
	};
	let mut out = Vec::new();
	if sc.ident().is_none() || !sc.eat(b'(') {
		return out;
	}
	while sc.peek().is_some_and(|c| c != b')') {
		let Some(key) = sc.ident().map(str::to_string) else {
			break;
		};
		if !sc.eat(b':') {
			break;
		}
		sc.ws();
		let start = sc.i;
		let Ok(end) = sc.skip_value() else { break };
		out.push((key, start..end));
		sc.eat(b',');
	}
	out
}

struct Scan<'a> {
	s: &'a [u8],
	i: usize
}

impl Scan<'_> {
	fn ws(&mut self) {
		loop {
			while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
				self.i += 1;
			}
			if self.s[self.i..].starts_with(b"//") {
				while self.i < self.s.len() && self.s[self.i] != b'\n' {
					self.i += 1;
				}
			} else if self.s[self.i..].starts_with(b"/*") {
				self.i += 2;
				while self.i < self.s.len() && !self.s[self.i..].starts_with(b"*/") {
					self.i += 1;
				}
				self.i = (self.i + 2).min(self.s.len());
			} else {
				return;
			}
		}
	}

	fn peek(&mut self) -> Option<u8> {
		self.ws();
		self.s.get(self.i).copied()
	}

	fn eat(
		&mut self,
		c: u8
	) -> bool {
		if self.peek() == Some(c) {
			self.i += 1;
			true
		} else {
			false
		}
	}

	fn ident(&mut self) -> Option<&str> {
		self.ws();
		let start = self.i;
		while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_') {
			self.i += 1;
		}
		(self.i > start && !self.s[start].is_ascii_digit())
			.then(|| std::str::from_utf8(&self.s[start..self.i]).unwrap_or(""))
	}

	/// A `"string"`: its contents (escapes left as written).
	fn string(&mut self) -> Result<String, String> {
		if self.peek() != Some(b'"') {
			return Err("expected a string".into());
		}
		self.i += 1;
		let start = self.i;
		while self.i < self.s.len() && self.s[self.i] != b'"' {
			self.i += if self.s[self.i] == b'\\' { 2 } else { 1 };
		}
		if self.i >= self.s.len() {
			return Err("unterminated string".into());
		}
		let out = String::from_utf8_lossy(&self.s[start..self.i]).to_string();
		self.i += 1;
		Ok(out)
	}

	/// Past one value (up to the `,` or closing bracket that ends it). Returns where the value ends.
	fn skip_value(&mut self) -> Result<usize, String> {
		let mut depth = 0usize;
		let mut end = self.i;
		loop {
			let Some(c) = self.peek() else {
				return Err("unexpected end of file".into());
			};
			if depth == 0 && matches!(c, b',' | b')' | b']' | b'}') {
				return Ok(end);
			}
			match c {
				b'"' => {
					self.string()?;
				}
				b'(' | b'[' | b'{' => {
					depth += 1;
					self.i += 1;
				}
				b')' | b']' | b'}' => {
					depth -= 1;
					self.i += 1;
				}
				_ => self.i += 1
			}
			end = self.i;
		}
	}

	/// `[ Item(..), Item(..) ]`: the items and the offset of the `]`.
	fn list(
		&mut self,
		text: &str
	) -> Result<(Vec<ItemSpan>, usize), String> {
		if !self.eat(b'[') {
			return Err("expected `[`".into());
		}
		let mut items = Vec::new();
		while self.peek() != Some(b']') {
			items.push(self.item(text)?);
			self.eat(b',');
		}
		let close = self.i;
		self.i += 1;
		Ok((items, close))
	}

	fn item(
		&mut self,
		text: &str
	) -> Result<ItemSpan, String> {
		self.ws();
		let start = self.i;
		let kind = self.ident().ok_or("expected an item")?.to_string();
		if !self.eat(b'(') {
			return Err(format!("expected `(` after {kind}"));
		}
		let mut children = Vec::new();
		while self.peek() != Some(b')') {
			let key = self.ident().ok_or("expected a field name")?.to_string();
			if !self.eat(b':') {
				return Err(format!("expected `:` after `{key}`"));
			}
			if matches!(key.as_str(), "items" | "children") && self.peek() == Some(b'[') {
				children = self.list(text)?.0;
			} else {
				self.skip_value()?;
			}
			self.eat(b',');
		}
		self.i += 1;
		Ok(ItemSpan {
			kind,
			span: start..self.i,
			line: text.as_bytes()[..start].iter().filter(|&&b| b == b'\n').count() + 1,
			children
		})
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

	#[test]
	fn spans_find_every_item_and_skip_comments_and_strings() {
		let text = "( // (\n\tprefabs: { \"p\": [ Solid(min: (0,0,0), max: (1,1,1), mat: \"a)\") ] },\n\titems: [\n\t\tWall(min: (0, 0, 0), max: (1, 2, 3), mat: \"g\"), /* ] */\n\t\tGroup(items: [ Use(prefab: \"p\") ]),\n\t],\n)";
		let sp = scan_spans(text).unwrap();
		assert_eq!(sp.items.len(), 2);
		assert_eq!(
			&text[sp.items[0].span.clone()],
			"Wall(min: (0, 0, 0), max: (1, 2, 3), mat: \"g\")"
		);
		assert_eq!(sp.items[0].line, 4);
		assert_eq!(sp.items[1].children.len(), 1);
		assert_eq!(&text[sp.items[1].children[0].span.clone()], "Use(prefab: \"p\")");
		assert_eq!(sp.prefabs[0].0, "p");
		assert_eq!(sp.prefabs[0].1[0].kind, "Solid");
		assert_eq!(text.as_bytes()[sp.items_close.unwrap()], b']');
		// The same number of items the real parser makes.
		assert_eq!(parse_str("a", text).unwrap().items.len(), sp.items.len());
	}

	#[test]
	fn item_fields_give_value_ranges() {
		let item = "Wall(min: (0, 0, 0), max: (1, 2, 3) /* c */, mat: \"g\", name: \"a,b\")";
		let f = item_fields(item);
		let keys: Vec<_> = f.iter().map(|(k, _)| k.as_str()).collect();
		assert_eq!(keys, ["min", "max", "mat", "name"]);
		assert_eq!(&item[f[1].1.clone()], "(1, 2, 3)");
		assert_eq!(&item[f[3].1.clone()], "\"a,b\"");
	}

	#[test]
	fn scan_of_garbage_is_an_error_not_a_panic() {
		assert!(scan_spans("garbage").is_err());
		assert!(scan_spans("(items: [Wall(min: ").is_err());
		assert!(scan_spans("").is_err());
	}
}
