//! Things the editor can add, and the starting file for a new map. Pure text generation.

use bevy::math::Vec3;

use super::edit::{fmt_num, fmt_v3};

/// Every model under assets/models (a folder with `<name>.gltf` in it), sorted by name.
pub fn list_models() -> Vec<String> {
	let dir = crate::maps::data::maps_dir().parent().map(|p| p.join("models")).unwrap_or_default();
	let mut out: Vec<String> = std::fs::read_dir(&dir)
		.map(|rd| {
			rd.flatten()
				.filter(|e| e.path().join(format!("{}.gltf", e.file_name().to_string_lossy())).exists())
				.map(|e| e.file_name().to_string_lossy().to_string())
				.collect()
		})
		.unwrap_or_default();
	out.sort_by_key(|m| m.to_lowercase());
	out
}

/// A model's folder name as words: "metal_office_desk" -> "Metal office desk".
pub fn pretty_model(m: &str) -> String {
	let words = m.replace('_', " ");
	let words = words.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ').to_string();
	let mut c = words.chars();
	match c.next() {
		Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
		None => m.to_string()
	}
}

/// One entry of the Add menu.
pub struct Placeable {
	pub label: &'static str,
	pub tip:   &'static str,
	/// The size of the see-through preview.
	pub size:  Vec3,
	/// RON text for the item with its corner/base at the position, in the given material.
	pub make:  fn(Vec3, &str) -> String
}

fn v(
	x: f32,
	y: f32,
	z: f32
) -> Vec3 {
	Vec3::new(x, y, z)
}

fn wall(
	at: Vec3,
	m: &str
) -> String {
	format!(
		"Wall(min: {}, max: {}, mat: \"{m}\")",
		fmt_v3(at),
		fmt_v3(at + v(2.0, 2.5, 0.2))
	)
}

fn floor(
	at: Vec3,
	m: &str
) -> String {
	format!(
		"Solid(min: {}, max: {}, mat: \"{m}\")",
		fmt_v3(at + v(0.0, -0.2, 0.0)),
		fmt_v3(at + v(4.0, 0.0, 4.0))
	)
}

fn opening(
	at: Vec3,
	m: &str,
	bottom: f32,
	top: f32
) -> String {
	format!(
		"HoledWall(along: X, u: ({}, {}), w: ({}, {}), y: ({}, {}), mat: \"{m}\", holes: [(u: ({}, {}), bottom: {}, top: {})])",
		fmt_num(at.x),
		fmt_num(at.x + 3.0),
		fmt_num(at.z),
		fmt_num(at.z + 0.2),
		fmt_num(at.y),
		fmt_num(at.y + 2.6),
		fmt_num(at.x + 1.0),
		fmt_num(at.x + 2.0),
		fmt_num(bottom),
		fmt_num(top)
	)
}

fn door(
	at: Vec3,
	m: &str
) -> String {
	opening(at, m, 0.0, 2.1)
}

fn window(
	at: Vec3,
	m: &str
) -> String {
	opening(at, m, 0.9, 2.1)
}

fn column(
	at: Vec3,
	m: &str
) -> String {
	format!(
		"Solid(min: {}, max: {}, mat: \"{m}\")",
		fmt_v3(at),
		fmt_v3(at + v(0.4, 2.8, 0.4))
	)
}

fn crate_box(
	at: Vec3,
	m: &str
) -> String {
	format!(
		"Solid(min: {}, max: {}, mat: \"{m}\")",
		fmt_v3(at),
		fmt_v3(at + v(0.8, 0.8, 0.8))
	)
}

fn stairs(
	at: Vec3,
	m: &str
) -> String {
	format!(
		"Stairs(min: {}, max: {}, dir: Z, count: 8, mat: \"{m}\")",
		fmt_v3(at),
		fmt_v3(at + v(1.2, 1.6, 3.0))
	)
}

fn prop(
	at: Vec3,
	_: &str
) -> String {
	format!("Prop(model: \"wooden_crate_01\", at: {}, yaw: 0)", fmt_v3(at))
}

fn light(
	at: Vec3,
	_: &str
) -> String {
	format!(
		"Point(at: {}, color: (1.0, 0.9, 0.75), intensity: 300000, range: 12)",
		fmt_v3(at + v(0.0, 2.4, 0.0))
	)
}

fn decal(
	at: Vec3,
	m: &str
) -> String {
	format!(
		"Deco(shape: Quad(1, 1), at: {}, rot: (0, 0, 0), mat: \"{m}\")",
		fmt_v3(at + v(0.0, 1.2, 0.0))
	)
}

fn table(
	at: Vec3,
	m: &str
) -> String {
	let p = |dx: f32, dz: f32| (at + v(dx, 0.0, dz), at + v(dx + 0.08, 0.7, dz + 0.08));
	let legs: Vec<String> = [(0.0, 0.0), (1.12, 0.0), (0.0, 0.62), (1.12, 0.62)]
		.iter()
		.map(|(dx, dz)| {
			let (a, b) = p(*dx, *dz);
			format!("Solid(min: {}, max: {}, mat: \"{m}\")", fmt_v3(a), fmt_v3(b))
		})
		.collect();
	format!(
		"Group(items: [\n\t\t\t{},\n\t\t\tSolid(min: {}, max: {}, mat: \"{m}\"),\n\t\t])",
		legs.join(",\n\t\t\t"),
		fmt_v3(at + v(0.0, 0.7, 0.0)),
		fmt_v3(at + v(1.2, 0.76, 0.7))
	)
}

fn room(
	at: Vec3,
	m: &str
) -> String {
	let (x, y, z) = (at.x, at.y, at.z);
	let b = |a: Vec3, c: Vec3| format!("Wall(min: {}, max: {}, mat: \"{m}\")", fmt_v3(a), fmt_v3(c));
	format!(
		"Group(items: [\n\t\t\tSolid(min: {}, max: {}, mat: \"{m}\"),\n\t\t\t{},\n\t\t\t{},\n\t\t\t{},\n\t\t\t{},\n\t\t])",
		fmt_v3(v(x, y - 0.2, z)),
		fmt_v3(v(x + 4.0, y, z + 4.0)),
		b(v(x, y, z), v(x + 4.0, y + 2.6, z + 0.2)),
		b(v(x, y, z + 3.8), v(x + 4.0, y + 2.6, z + 4.0)),
		b(v(x, y, z + 0.2), v(x + 0.2, y + 2.6, z + 3.8)),
		b(v(x + 3.8, y, z + 0.2), v(x + 4.0, y + 2.6, z + 3.8))
	)
}

fn lamp_post(
	at: Vec3,
	m: &str
) -> String {
	format!(
		"Group(items: [\n\t\t\tSolid(min: {}, max: {}, mat: \"{m}\"),\n\t\t\tPoint(at: {}, color: (1.0, 0.8, 0.5), intensity: 250000, range: 12),\n\t\t])",
		fmt_v3(at + v(-0.05, 0.0, -0.05)),
		fmt_v3(at + v(0.05, 3.6, 0.05)),
		fmt_v3(at + v(0.0, 3.8, 0.0))
	)
}

/// The basic pieces.
pub const PALETTE: &[Placeable] = &[
	Placeable {
		label: "Wall",
		tip:   "A straight wall, 2 m long. Resize it afterwards.",
		size:  Vec3::new(2.0, 2.5, 0.2),
		make:  wall
	},
	Placeable {
		label: "Floor",
		tip:   "A flat floor slab, 4 by 4 m.",
		size:  Vec3::new(4.0, 0.2, 4.0),
		make:  floor
	},
	Placeable {
		label: "Door frame",
		tip:   "A wall piece 3 m wide with a door-sized gap.",
		size:  Vec3::new(3.0, 2.6, 0.2),
		make:  door
	},
	Placeable {
		label: "Window",
		tip:   "A wall piece 3 m wide with a window gap.",
		size:  Vec3::new(3.0, 2.6, 0.2),
		make:  window
	},
	Placeable {
		label: "Column",
		tip:   "A square pillar, 2.8 m tall.",
		size:  Vec3::new(0.4, 2.8, 0.4),
		make:  column
	},
	Placeable {
		label: "Stairs",
		tip:   "Eight steps rising towards the south (+z).",
		size:  Vec3::new(1.2, 1.6, 3.0),
		make:  stairs
	},
	Placeable {
		label: "Prop",
		tip:   "A scanned object from the models folder (starts as a wooden crate; the model name can be changed in Advanced).",
		size:  Vec3::new(0.8, 0.8, 0.8),
		make:  prop
	},
	Placeable {
		label: "Light",
		tip:   "A light bulb that lights the area around it, 2.4 m up.",
		size:  Vec3::new(0.3, 0.3, 0.3),
		make:  light
	},
	Placeable {
		label: "Decal",
		tip:   "A flat square picture or stain (1 by 1 m) in the air to put on a wall.",
		size:  Vec3::new(1.0, 1.0, 0.05),
		make:  decal
	}
];

/// Ready-made groups.
pub const PREFABS: &[Placeable] = &[
	Placeable {
		label: "Small room",
		tip:   "A 4 by 4 m room: floor and four walls (cut a door with a Door frame).",
		size:  Vec3::new(4.0, 2.6, 4.0),
		make:  room
	},
	Placeable {
		label: "Table",
		tip:   "A table with four legs, 1.2 by 0.7 m.",
		size:  Vec3::new(1.2, 0.76, 0.7),
		make:  table
	},
	Placeable {
		label: "Crate",
		tip:   "A plain box, 0.8 m each way.",
		size:  Vec3::new(0.8, 0.8, 0.8),
		make:  crate_box
	},
	Placeable {
		label: "Lamp post",
		tip:   "A thin post with a warm light on top.",
		size:  Vec3::new(0.2, 3.8, 0.2),
		make:  lamp_post
	}
];

/// A new map: a 10 by 10 m room, lit, with a floor and four walls, the player at the middle.
pub fn new_map(title: &str) -> String {
	format!(
		"// {title}: a new map made in the map editor. The format is described in docs/maps.md.\n(\n\tspawn: (pos: (0, 0, 0), \
		 yaw: 0),\n\tmaterials: {{\n\t\t\"floor\": (color: (0.32, 0.32, 0.35), rough: 0.9),\n\t\t\"wall\": (color: (0.72, \
		 0.7, 0.66), rough: 0.85),\n\t}},\n\titems: [\n\t\t// Floor\n\t\tSolid(min: (-5, -0.2, -5), max: (5, 0, 5), mat: \
		 \"floor\"),\n\t\t// Four walls\n\t\tWall(min: (-5, 0, -5), max: (5, 2.8, -4.8), mat: \"wall\"),\n\t\tWall(min: \
		 (-5, 0, 4.8), max: (5, 2.8, 5), mat: \"wall\"),\n\t\tWall(min: (-5, 0, -4.8), max: (-4.8, 2.8, 4.8), mat: \
		 \"wall\"),\n\t\tWall(min: (4.8, 0, -4.8), max: (5, 2.8, 4.8), mat: \"wall\"),\n\t\t// A light\n\t\tPoint(at: (0, \
		 2.4, 0), color: (1.0, 0.9, 0.75), intensity: 300000, range: 14),\n\t],\n)\n"
	)
}

/// A file name the user typed, made safe: letters, digits, `_` and `-`, ending in `.ron`.
pub fn map_file_name(typed: &str) -> Option<String> {
	let stem = typed.trim().trim_end_matches(".ron");
	let s: String = stem
		.chars()
		.map(|c| {
			if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
				c
			} else if c == ' ' {
				'_'
			} else {
				'\0'
			}
		})
		.filter(|c| *c != '\0')
		.collect::<String>()
		.to_lowercase();
	(!s.is_empty()).then(|| format!("{s}.ron"))
}

#[cfg(test)]
mod tests {
	use std::collections::HashSet;

	use super::*;
	use crate::maps::data::{
		parse::{load, MemSource},
		validate::validate
	};

	fn check(text: &str) {
		let src = MemSource(std::collections::HashMap::from([(
			"m.ron".to_string(),
			text.to_string()
		)]));
		let (set, errs) = load(&src, "m.ron");
		assert!(errs.is_empty(), "{errs:?}\n{text}");
		let errs = validate(&set, &HashSet::new());
		assert!(errs.is_empty(), "{errs:?}\n{text}");
	}

	#[test]
	fn the_new_map_template_is_a_valid_map() {
		check(&new_map("test"));
		assert!(new_map("x").contains("Wall(") && new_map("x").matches("Wall(").count() == 4);
	}

	#[test]
	fn everything_in_the_add_menu_makes_a_valid_item() {
		for p in PALETTE.iter().chain(PREFABS) {
			let item = (p.make)(Vec3::new(1.0, 0.0, -2.5), "floor");
			check(&format!(
				"(materials: {{\"floor\": (color: (1, 1, 1))}}, items: [\n\t\t{item},\n\t])"
			));
			assert!(p.tip.len() > 10, "{}", p.label);
		}
	}

	#[test]
	fn file_names_are_made_safe() {
		assert_eq!(map_file_name("My Map!").as_deref(), Some("my_map.ron"));
		assert_eq!(map_file_name("../../etc").as_deref(), Some("etc.ron"));
		assert_eq!(map_file_name("a.ron").as_deref(), Some("a.ron"));
		assert_eq!(map_file_name("  ?? "), None);
	}
}
