//! The catalogue of things to read: data in `assets/readables/*.ron`, a loader and a
//! validator. Pure logic (no Bevy), tested. Every file is a RON list of `Readable`s;
//! `load_dir` merges them and refuses a catalogue with errors, saying which item and why.

use std::path::Path;

use serde::Deserialize;

use super::image_gen;

/// What it is: decides the paper, the typeface and the 3D object.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	Paper,
	Memo,
	Chart,
	Report,
	Note,
	Letter,
	Diary,
	Newspaper,
	Magazine,
	Book,
	Map,
	Photo,
	Polaroid,
	Poster,
	Xray,
	Evidence
}

impl Kind {
	/// Singular noun for prompts and the journal.
	pub fn noun(self) -> &'static str {
		match self {
			Kind::Paper => "paper",
			Kind::Memo => "memo",
			Kind::Chart => "chart",
			Kind::Report => "report",
			Kind::Note => "note",
			Kind::Letter => "letter",
			Kind::Diary => "diary page",
			Kind::Newspaper => "newspaper",
			Kind::Magazine => "magazine",
			Kind::Book => "book",
			Kind::Map => "map",
			Kind::Photo => "photograph",
			Kind::Polaroid => "polaroid",
			Kind::Poster => "poster",
			Kind::Xray => "X-ray",
			Kind::Evidence => "evidence photo"
		}
	}
	/// Printed matter: typeset, not typed or handwritten.
	pub fn printed(self) -> bool {
		matches!(self, Kind::Newspaper | Kind::Magazine | Kind::Poster)
	}
	pub fn handwritten(self) -> bool {
		matches!(self, Kind::Note | Kind::Diary | Kind::Letter)
	}
	/// Opens as a two-page spread.
	pub fn spread(self) -> bool {
		matches!(self, Kind::Book | Kind::Magazine)
	}
}

/// Where in a room it lies.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Surface {
	/// On the floor, a desk or a shelf, wherever there is room.
	#[default]
	Any,
	Floor,
	Desk,
	/// Pinned or taped to a wall.
	Wall
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Layout {
	/// Text only (or whatever is natural: a picture above its caption).
	#[default]
	Auto,
	/// The picture fills the page, the text is a caption.
	ImageFull,
	/// The picture sits below the text.
	ImageBelow
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Page {
	#[serde(default)]
	pub text:   String,
	#[serde(default)]
	pub image:  Option<String>,
	#[serde(default)]
	pub layout: Layout
}

#[derive(Deserialize, Clone, Debug)]
pub struct Readable {
	pub id:      String,
	pub kind:    Kind,
	pub title:   String,
	pub pages:   Vec<Page>,
	/// Where it can turn up: room names ("Ward C"), or "any", "upper", "ground",
	/// "basement", "outside:carpark", "outside:shed", "outside:front", "backrooms:N".
	pub at:      Vec<String>,
	#[serde(default)]
	pub surface: Surface,
	/// A faint glow of its own (a lit monitor's note).
	#[serde(default)]
	pub glow:    bool,
	/// Another readable this one points to (checked to exist).
	#[serde(default)]
	pub clue:    Option<String>,
	/// What you mutter the first time you read it.
	#[serde(default)]
	pub thought: Option<String>
}

impl Readable {
	/// The backrooms level this belongs to, if it is one of theirs.
	pub fn backrooms_level(&self) -> Option<usize> {
		self.at.iter().find_map(|t| t.strip_prefix("backrooms:")?.parse().ok())
	}
}

#[derive(Default, Debug, Clone)]
pub struct Catalogue {
	pub items: Vec<Readable>
}

impl Catalogue {
	pub fn find(
		&self,
		id: &str
	) -> Option<usize> {
		self.items.iter().position(|r| r.id == id)
	}
	pub fn backrooms(&self) -> impl Iterator<Item = (usize, &Readable)> {
		self.items
			.iter()
			.enumerate()
			.filter(|(_, r)| r.backrooms_level().is_some())
	}
}

/// Room names (without the " (floor N)" suffix) the map has.
pub const ROOMS: &[&str] = &[
	"Administration",
	"Archive",
	"Blood bank",
	"Board room",
	"Boiler room",
	"Chapel",
	"Consulting room",
	"Day room",
	"Delivery room",
	"Director's office",
	"Dormitory",
	"Isolation ward",
	"Laundry",
	"Linen store",
	"Maternity unit",
	"Maternity ward",
	"Matron's office",
	"Medical records",
	"MKULTRA room",
	"Morgue",
	"Nursery",
	"Nurses' station",
	"Operating theatre",
	"Outpatients",
	"Padded cells",
	"Pharmacy",
	"Psychiatric unit",
	"Psychiatric ward",
	"Reception",
	"Records room",
	"Recovery ward",
	"Session room",
	"Special care baby unit",
	"Staff quarters",
	"Surgery floor",
	"Treatment room",
	"X-ray room",
	"Waiting hall",
	"Ward B",
	"Ward C",
	"Ward D",
	"Security office",
	"Main hall",
	"Entrance",
	"Flooded back room"
];

pub const AREAS: &[&str] = &[
	"any",
	"upper",
	"ground",
	"basement",
	"outside:carpark",
	"outside:shed",
	"outside:front"
];

/// How many backrooms levels there are (see `gameplay::backrooms::levels`).
pub const BACKROOMS_LEVELS: usize = 5;

pub fn valid_tag(tag: &str) -> bool {
	if ROOMS.contains(&tag) || AREAS.contains(&tag) {
		return true;
	}
	tag.strip_prefix("backrooms:")
		.and_then(|n| n.parse::<usize>().ok())
		.is_some_and(|n| n < BACKROOMS_LEVELS)
}

/// Longest text one page may hold (it has to fit the page at a readable size).
pub const MAX_PAGE_CHARS: usize = 1100;

/// Every problem with the items, each naming the item.
pub fn validate(items: &[Readable]) -> Vec<String> {
	let mut errs = Vec::new();
	let mut seen = std::collections::HashSet::new();
	for r in items {
		let who = format!("readable '{}'", r.id);
		if r.id.is_empty() || r.id.contains(char::is_whitespace) {
			errs.push(format!("{who}: id must be non-empty and have no spaces"));
		}
		if !seen.insert(r.id.clone()) {
			errs.push(format!("{who}: duplicate id"));
		}
		if r.title.trim().is_empty() {
			errs.push(format!("{who}: empty title"));
		}
		if r.pages.is_empty() {
			errs.push(format!("{who}: no pages"));
		}
		for (i, p) in r.pages.iter().enumerate() {
			if p.text.trim().is_empty() && p.image.is_none() {
				errs.push(format!("{who}: page {} has neither text nor image", i + 1));
			}
			if p.text.chars().count() > MAX_PAGE_CHARS {
				errs.push(format!(
					"{who}: page {} is too long ({} chars)",
					i + 1,
					p.text.chars().count()
				));
			}
			if let Some(img) = &p.image {
				if !image_gen::is_known(img) {
					errs.push(format!("{who}: page {} uses unknown image '{img}'", i + 1));
				}
			}
			if p.layout != Layout::Auto && p.image.is_none() {
				errs.push(format!("{who}: page {} has an image layout but no image", i + 1));
			}
		}
		if matches!(
			r.kind,
			Kind::Photo | Kind::Polaroid | Kind::Xray | Kind::Evidence | Kind::Map
		) && r.pages.iter().all(|p| p.image.is_none())
		{
			errs.push(format!("{who}: a {} needs an image", r.kind.noun()));
		}
		if r.kind == Kind::Book && r.pages.len() < 3 {
			errs.push(format!("{who}: a book needs at least 3 pages"));
		}
		if r.at.is_empty() {
			errs.push(format!("{who}: no place ('at')"));
		}
		for t in &r.at {
			if !valid_tag(t) {
				errs.push(format!("{who}: unknown place '{t}'"));
			}
		}
		if r.backrooms_level().is_some() && r.at.iter().any(|t| !t.starts_with("backrooms:")) {
			errs.push(format!("{who}: mixes backrooms and main-map places"));
		}
	}
	let ids: std::collections::HashSet<&str> = items.iter().map(|r| r.id.as_str()).collect();
	for r in items {
		if let Some(c) = &r.clue {
			if !ids.contains(c.as_str()) {
				errs.push(format!("readable '{}': clue '{c}' does not exist", r.id));
			}
		}
	}
	errs
}

/// Parse one RON file's text.
pub fn parse(text: &str) -> Result<Vec<Readable>, String> {
	ron::from_str::<Vec<Readable>>(text).map_err(|e| e.to_string())
}

/// Load every `*.ron` in `dir` (sorted by name, so the order is the same everywhere),
/// then validate. All errors are returned together.
pub fn load_dir(dir: &Path) -> Result<Catalogue, Vec<String>> {
	let mut files: Vec<_> = std::fs::read_dir(dir)
		.map_err(|e| vec![format!("{}: {e}", dir.display())])?
		.filter_map(|e| e.ok())
		.map(|e| e.path())
		.filter(|p| p.extension().is_some_and(|x| x == "ron"))
		.collect();
	files.sort();
	let mut items = Vec::new();
	let mut errs = Vec::new();
	for f in files {
		match std::fs::read_to_string(&f)
			.map_err(|e| e.to_string())
			.and_then(|t| parse(&t))
		{
			Ok(mut v) => items.append(&mut v),
			Err(e) => errs.push(format!("{}: {e}", f.display()))
		}
	}
	errs.extend(validate(&items));
	if errs.is_empty() {
		Ok(Catalogue { items })
	} else {
		Err(errs)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn one(extra: &str) -> String {
		format!("[(id: \"a\", kind: Note, title: \"T\", pages: [(text: \"hi\")], at: [\"Ward C\"]{extra})]")
	}

	#[test]
	fn parses_a_minimal_item() {
		let v = parse(&one("")).unwrap();
		assert_eq!(v.len(), 1);
		assert_eq!(v[0].surface, Surface::Any);
		assert!(validate(&v).is_empty());
	}

	#[test]
	fn reports_bad_ron_clearly() {
		let e = parse("[(id: \"a\", kind: Nope)]").unwrap_err();
		assert!(!e.is_empty());
	}

	#[test]
	fn validator_catches_each_mistake() {
		let bad = |extra: &str| validate(&parse(&one(extra)).unwrap());
		assert!(bad(", clue: Some(\"ghost\")")
			.iter()
			.any(|e| e.contains("does not exist")));
		let mut v = parse(&one("")).unwrap();
		v[0].at = vec!["Narnia".into()];
		assert!(validate(&v).iter().any(|e| e.contains("unknown place")));
		v[0].at = vec!["Ward C".into()];
		v[0].pages[0].image = Some("nope".into());
		assert!(validate(&v).iter().any(|e| e.contains("unknown image")));
		v[0].pages[0].image = None;
		v[0].pages[0].text.clear();
		assert!(validate(&v).iter().any(|e| e.contains("neither")));
		let mut dup = parse(&one("")).unwrap();
		dup.push(dup[0].clone());
		assert!(validate(&dup).iter().any(|e| e.contains("duplicate")));
		let mut photo = parse(&one("")).unwrap();
		photo[0].kind = Kind::Photo;
		assert!(validate(&photo).iter().any(|e| e.contains("needs an image")));
	}

	#[test]
	fn tags() {
		assert!(valid_tag("Ward C") && valid_tag("backrooms:4") && valid_tag("outside:shed"));
		assert!(!valid_tag("backrooms:9") && !valid_tag("Lobby"));
	}

	fn shipped() -> Catalogue {
		let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/readables");
		match load_dir(&dir) {
			Ok(c) => c,
			Err(e) => panic!("catalogue errors:\n{}", e.join("\n"))
		}
	}

	#[test]
	fn the_shipped_catalogue_is_valid_and_big_enough() {
		let c = shipped();
		let back = c.backrooms().count();
		assert!(
			c.items.len() - back >= 60,
			"only {} main-map readables",
			c.items.len() - back
		);
		assert!(back >= 15, "only {back} backrooms readables");
		// Spread across kinds.
		for k in [
			Kind::Newspaper,
			Kind::Book,
			Kind::Photo,
			Kind::Poster,
			Kind::Xray,
			Kind::Map,
			Kind::Diary
		] {
			assert!(c.items.iter().any(|r| r.kind == k), "no {k:?}");
		}
		assert!(c
			.items
			.iter()
			.filter(|r| r.kind == Kind::Book)
			.all(|r| r.pages.len() >= 3));
	}

	#[test]
	fn every_room_and_outside_area_has_something() {
		let c = shipped();
		for tag in [
			"outside:carpark",
			"outside:shed",
			"Security office",
			"basement",
			"upper"
		] {
			assert!(
				c.items.iter().any(|r| r.at.iter().any(|t| t == tag)),
				"nothing at {tag}"
			);
		}
		for l in 0..BACKROOMS_LEVELS {
			assert!(
				c.items.iter().any(|r| r.backrooms_level() == Some(l)),
				"nothing in backrooms {l}"
			);
		}
	}
}
