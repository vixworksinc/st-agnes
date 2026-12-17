//! Checking a loaded `MapSet` before anything is built: numbers, names, references.
//! Reports every problem it finds, each with file, item path and field. Never panics.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::{
	parse::{describe, join, MapError, MapSet},
	schema::*
};

/// Story actions a map may name (see `story_action` in build.rs).
pub const STORY_ACTIONS: &[&str] = &["OpenShed", "TakeAxe", "TryDoor", "BackDoor"];
/// Built-in textures a material may name.
pub const TEXTURES: &[&str] = &["grid"];
/// Most copies a `repeat` may make (a typo like 1e6 would hang the game).
pub const MAX_REPEAT: u32 = 10_000;

struct Check<'a> {
	errors:  Vec<MapError>,
	file:    String,
	host:    &'a HashSet<String>,
	mats:    BTreeSet<String>,
	prefabs: BTreeSet<String>,
	lights:  BTreeSet<String>,
	toggles: Vec<(String, String, String)>
}

impl Check<'_> {
	fn err(
		&mut self,
		at: &str,
		msg: String
	) {
		self.errors.push(MapError {
			file: self.file.clone(),
			at: at.into(),
			msg
		});
	}

	fn num(
		&mut self,
		at: &str,
		field: &str,
		v: f32
	) {
		if !v.is_finite() {
			self.err(at, format!("field `{field}` is not a finite number"));
		}
	}

	fn v3(
		&mut self,
		at: &str,
		field: &str,
		v: V3
	) {
		for (k, c) in [v.0, v.1, v.2].into_iter().enumerate() {
			if !c.is_finite() {
				self.err(at, format!("field `{field}` component {k} is not a finite number"));
			}
		}
	}

	fn range(
		&mut self,
		at: &str,
		field: &str,
		r: R2
	) {
		self.num(at, field, r.0);
		self.num(at, field, r.1);
	}

	fn mat(
		&mut self,
		at: &str,
		m: &str
	) {
		if !self.mats.contains(m) && !self.host.contains(m) {
			let mut near: Vec<&str> = self
				.mats
				.iter()
				.map(String::as_str)
				.chain(self.host.iter().map(String::as_str))
				.collect();
			near.sort_by_key(|n| edit_distance(n, m));
			near.truncate(3);
			self.err(
				at,
				format!("field `mat`: unknown material {m:?} (closest: {})", near.join(", "))
			);
		}
	}

	fn repeat(
		&mut self,
		at: &str,
		r: &Option<Repeat>
	) {
		if let Some(r) = r {
			if r.count == 0 || r.count > MAX_REPEAT {
				self.err(
					at,
					format!("field `repeat.count` is {} (must be 1..={MAX_REPEAT})", r.count)
				);
			}
			self.v3(at, "repeat.step", r.step);
		}
	}

	fn interact(
		&mut self,
		at: &str,
		i: &InteractDef
	) {
		self.v3(at, "interact.size", i.size);
		if let Some(p) = i.at {
			self.v3(at, "interact.at", p);
		}
		match &i.action {
			ActionDef::Story(s) if !STORY_ACTIONS.contains(&s.as_str()) => self.err(
				at,
				format!(
					"field `interact.action`: unknown story action {s:?} (known: {})",
					STORY_ACTIONS.join(", ")
				)
			),
			ActionDef::ToggleLight(l) => self.toggles.push((self.file.clone(), at.into(), l.clone())),
			_ => {}
		}
	}

	fn items(
		&mut self,
		prefix: &str,
		items: &[Item],
		in_node: bool
	) {
		for (i, item) in items.iter().enumerate() {
			let at = describe(prefix, i, item);
			if in_node && item.collides() {
				self.err(
					&at,
					"colliders are not allowed inside a Node (its children use local coordinates)".into()
				);
			}
			self.item(&at, item);
		}
	}

	fn item(
		&mut self,
		at: &str,
		item: &Item
	) {
		match item {
			Item::Solid { min, max, mat, .. } | Item::Wall { min, max, mat, .. } => {
				self.v3(at, "min", *min);
				self.v3(at, "max", *max);
				self.mat(at, mat);
			}
			Item::Invisible { min, max, .. } => {
				self.v3(at, "min", *min);
				self.v3(at, "max", *max);
			}
			Item::Slope {
				x,
				z_low,
				z_high,
				y_low,
				y_high
			} => {
				self.range(at, "x", *x);
				for (n, v) in [
					("z_low", z_low),
					("z_high", z_high),
					("y_low", y_low),
					("y_high", y_high)
				] {
					self.num(at, n, *v);
				}
			}
			Item::Stairs {
				min, max, count, mat, ..
			} => {
				self.v3(at, "min", *min);
				self.v3(at, "max", *max);
				if *count == 0 || *count > 1000 {
					self.err(at, format!("field `count` is {count} (must be 1..=1000)"));
				}
				self.mat(at, mat);
			}
			Item::HoledWall {
				u, w, y, holes, mat, ..
			} => {
				self.range(at, "u", *u);
				self.range(at, "w", *w);
				self.range(at, "y", *y);
				for (k, h) in holes.iter().enumerate() {
					self.range(at, &format!("holes[{k}].u"), h.u);
					self.num(at, &format!("holes[{k}].bottom"), h.bottom);
					self.num(at, &format!("holes[{k}].top"), h.top);
					if h.u.0 >= h.u.1 || h.bottom >= h.top {
						self.err(at, format!("field `holes[{k}]` is empty or inside out"));
					}
					if h.u.0 < u.0.min(u.1) || h.u.1 > u.0.max(u.1) {
						self.err(at, format!("field `holes[{k}].u` lies outside the wall's `u` range"));
					}
				}
				for a in 0..holes.len() {
					for b in a + 1..holes.len() {
						if holes[a].u.0 < holes[b].u.1 && holes[b].u.0 < holes[a].u.1 {
							self.err(at, format!("fields `holes[{a}]` and `holes[{b}]` overlap"));
						}
					}
				}
				self.mat(at, mat);
			}
			Item::SplitWall { min, max, neg, pos, .. } => {
				self.v3(at, "min", *min);
				self.v3(at, "max", *max);
				self.mat(at, neg);
				self.mat(at, pos);
			}
			Item::Slab { x, z, y, hole, mat } => {
				self.range(at, "x", *x);
				self.range(at, "z", *z);
				self.range(at, "y", *y);
				if let Some((a, b, c, d)) = hole {
					for v in [a, b, c, d] {
						self.num(at, "hole", *v);
					}
					if *a < x.0.min(x.1) || *c > x.0.max(x.1) || *b < z.0.min(z.1) || *d > z.0.max(z.1) {
						self.err(at, "field `hole` lies outside the slab".into());
					}
				}
				self.mat(at, mat);
			}
			Item::Piece {
				at: p,
				size,
				rot,
				mat,
				uv,
				..
			} => {
				self.v3(at, "at", *p);
				self.v3(at, "size", *size);
				self.v3(at, "rot", *rot);
				self.v3(at, "uv", *uv);
				self.mat(at, mat);
			}
			Item::Deco {
				shape,
				at: p,
				rot,
				scale,
				mat,
				interact,
				..
			} => {
				self.v3(at, "at", *p);
				self.v3(at, "rot", *rot);
				match shape {
					Shape::Cuboid(s) => self.v3(at, "shape", *s),
					Shape::Sphere(r) => self.num(at, "shape", *r),
					Shape::UvSphere(r, a, b) => {
						self.num(at, "shape", *r);
						if *a < 3 || *b < 2 {
							self.err(at, "field `shape`: sphere segments must be at least (3, 2)".into());
						}
					}
					Shape::Cylinder(r, h) => {
						self.num(at, "shape", *r);
						self.num(at, "shape", *h);
					}
					Shape::Prism(r, h, sides) => {
						self.num(at, "shape", *r);
						self.num(at, "shape", *h);
						if *sides < 3 {
							self.err(at, "field `shape`: a prism needs at least 3 sides".into());
						}
					}
					Shape::Quad(w, h) => {
						self.num(at, "shape", *w);
						self.num(at, "shape", *h);
					}
					Shape::Disc(r, segments) => {
						self.num(at, "shape", *r);
						if *segments < 3 {
							self.err(at, "field `shape`: a disc needs at least 3 segments".into());
						}
					}
					Shape::Triangle(a, b, c) => {
						for p in [a, b, c] {
							self.v3(at, "shape", *p);
						}
					}
					Shape::Gable { w, d, rise } => {
						for v in [w, d, rise] {
							self.num(at, "shape", *v);
						}
					}
				}
				self.v3(at, "scale", *scale);
				self.mat(at, mat);
				if let Some(i) = interact {
					self.interact(at, i);
				}
			}
			Item::Rod { a, b, radius, mat } => {
				self.v3(at, "a", *a);
				self.v3(at, "b", *b);
				self.num(at, "radius", *radius);
				self.mat(at, mat);
			}
			Item::Polyline { pts, radius, mat } => {
				for p in pts {
					self.v3(at, "pts", *p);
				}
				if pts.len() < 2 {
					self.err(at, "field `pts` needs at least two points".into());
				}
				self.num(at, "radius", *radius);
				self.mat(at, mat);
			}
			Item::Prop {
				model,
				at: p,
				yaw,
				scale,
				collider,
				push,
				..
			} => {
				self.v3(at, "at", *p);
				self.num(at, "yaw", *yaw);
				self.num(at, "scale", *scale);
				if model.trim().is_empty() {
					self.err(at, "field `model` is empty".into());
				}
				for b in [collider, push].into_iter().flatten() {
					self.num(at, "collider", b.height);
					self.num(at, "collider", b.half.0);
					self.num(at, "collider", b.half.1);
				}
			}
			Item::Text {
				text,
				at: p,
				px,
				depth,
				mat,
				skip,
				tilt
			} => {
				self.v3(at, "at", *p);
				self.num(at, "px", *px);
				self.num(at, "depth", *depth);
				if text.is_empty() {
					self.err(at, "field `text` is empty".into());
				}
				let n = text.chars().count() as u32;
				for i in skip.iter().chain(tilt.keys()) {
					if *i >= n {
						self.err(
							at,
							format!("field `skip`/`tilt`: letter {i} is past the end of {text:?}")
						);
					}
				}
				for d in tilt.values() {
					self.num(at, "tilt", *d);
				}
				self.mat(at, mat);
			}
			Item::Part {
				model,
				at: p,
				rot,
				scale,
				..
			} => {
				self.v3(at, "at", *p);
				self.v3(at, "rot", *rot);
				self.num(at, "scale", *scale);
				if model.trim().is_empty() {
					self.err(at, "field `model` is empty".into());
				}
			}
			Item::Mark { tag, at: p, yaw, size } => {
				self.v3(at, "at", *p);
				self.v3(at, "size", *size);
				self.num(at, "yaw", *yaw);
				if tag.trim().is_empty() {
					self.err(at, "field `tag` is empty".into());
				}
			}
			Item::Point {
				name,
				at: p,
				color,
				intensity,
				range,
				..
			} => {
				self.v3(at, "at", *p);
				self.v3(at, "color", *color);
				self.num(at, "intensity", *intensity);
				self.num(at, "range", *range);
				if let Some(n) = name {
					self.lights.insert(n.clone());
				}
			}
			Item::Spot {
				name,
				at: p,
				look_at,
				color,
				intensity,
				range,
				inner,
				outer,
				..
			} => {
				self.v3(at, "at", *p);
				self.v3(at, "look_at", *look_at);
				self.v3(at, "color", *color);
				for (n, v) in [
					("intensity", intensity),
					("range", range),
					("inner", inner),
					("outer", outer)
				] {
					self.num(at, n, *v);
				}
				if inner > outer {
					self.err(at, "field `inner` is wider than `outer`".into());
				}
				if let Some(n) = name {
					self.lights.insert(n.clone());
				}
			}
			Item::Node {
				at: p,
				rot,
				interact,
				children,
				..
			} => {
				self.v3(at, "at", *p);
				self.v3(at, "rot", *rot);
				if let Some(i) = interact {
					self.interact(at, i);
				}
				self.items(at, children, true);
			}
			Item::Group {
				at: p,
				yaw,
				repeat,
				items,
				..
			} => {
				self.v3(at, "at", *p);
				self.num(at, "yaw", *yaw);
				self.repeat(at, repeat);
				self.items(at, items, false);
			}
			Item::Use {
				prefab,
				at: p,
				yaw,
				repeat,
				..
			} => {
				self.v3(at, "at", *p);
				self.num(at, "yaw", *yaw);
				self.repeat(at, repeat);
				if !self.prefabs.contains(prefab) {
					let mut near: Vec<&String> = self.prefabs.iter().collect();
					near.sort_by_key(|n| edit_distance(n, prefab));
					near.truncate(3);
					self.err(
						at,
						format!(
							"field `prefab`: unknown prefab {prefab:?} (closest: {})",
							near.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
						)
					);
				}
			}
			Item::Include { at: p, yaw, repeat, .. } => {
				self.v3(at, "at", *p);
				self.num(at, "yaw", *yaw);
				self.repeat(at, repeat);
			}
		}
	}
}

/// Every check. `host_mats` are the material keys the game supplies (a story map's scanned surfaces).
pub fn validate(
	set: &MapSet,
	host_mats: &HashSet<String>
) -> Vec<MapError> {
	let mut c = Check {
		errors:  Vec::new(),
		file:    String::new(),
		host:    host_mats,
		mats:    BTreeSet::new(),
		prefabs: BTreeSet::new(),
		lights:  BTreeSet::new(),
		toggles: Vec::new()
	};
	// Names are shared by the whole map: collect them first, noting duplicates.
	let mut owner: BTreeMap<(&str, &str), &str> = BTreeMap::new();
	for (file, m) in &set.files {
		for name in m.materials.keys() {
			if let Some(prev) = owner.insert(("material", name), file) {
				c.file = file.clone();
				c.err("materials", format!("material {name:?} is also defined in {prev}"));
			}
			c.mats.insert(name.clone());
		}
		for name in m.prefabs.keys() {
			if let Some(prev) = owner.insert(("prefab", name), file) {
				c.file = file.clone();
				c.err("prefabs", format!("prefab {name:?} is also defined in {prev}"));
			}
			c.prefabs.insert(name.clone());
		}
	}
	for (file, m) in &set.files {
		c.file = file.clone();
		for (name, def) in &m.materials {
			let at = format!("materials[{name:?}]");
			c.v3(&at, "color", def.color);
			for (n, v) in [
				("alpha", def.alpha),
				("rough", def.rough),
				("metallic", def.metallic),
				("tile", def.tile)
			] {
				c.num(&at, n, v);
			}
			if def.tile <= 0.0 {
				c.err(&at, "field `tile` must be positive".into());
			}
			if let Some(e) = def.emissive {
				c.v3(&at, "emissive", e);
			}
			if let Some(base) = &def.base {
				if !c.host.contains(base) {
					c.err(
						&at,
						format!(
							"field `base`: {base:?} is not a material the game supplies (closest: {})",
							{
								let mut near: Vec<&str> = c.host.iter().map(String::as_str).collect();
								near.sort_by_key(|n| edit_distance(n, base));
								near.truncate(3);
								near.join(", ")
							}
						)
					);
				}
			}
			if let Some(t) = &def.texture {
				if !TEXTURES.contains(&t.as_str()) {
					c.err(
						&at,
						format!(
							"field `texture`: unknown built-in texture {t:?} (known: {})",
							TEXTURES.join(", ")
						)
					);
				}
			}
		}
		for (name, items) in &m.prefabs {
			c.items(&format!("prefabs[{name:?}]"), items, false);
		}
		c.items("items", &m.items, false);
		if let Some(s) = &m.spawn {
			c.v3("spawn", "pos", s.pos);
			c.num("spawn", "yaw", s.yaw);
		}
		if let Some(e) = &m.environment {
			if let Some(f) = &e.fog {
				c.num("environment.fog", "start", f.start);
				c.num("environment.fog", "end", f.end);
			}
			if let Some(s) = &e.sun {
				c.v3("environment.sun", "at", s.at);
				c.num("environment.sun", "illuminance", s.illuminance);
			}
		}
	}
	for (file, at, target) in std::mem::take(&mut c.toggles) {
		if !c.lights.contains(&target) {
			c.file = file;
			c.err(
				&at,
				format!("field `interact.action`: ToggleLight names {target:?}, but no light has that name")
			);
		}
	}
	prefab_cycles(set, &mut c);
	include_targets(set, &mut c);
	c.errors
}

/// A prefab that (through `Use`) contains itself would expand forever.
fn prefab_cycles(
	set: &MapSet,
	c: &mut Check
) {
	let mut uses: BTreeMap<&str, (&str, Vec<&str>)> = BTreeMap::new();
	for (file, m) in &set.files {
		for (name, items) in &m.prefabs {
			let mut v = Vec::new();
			fn walk<'a>(
				items: &'a [Item],
				out: &mut Vec<&'a str>
			) {
				for i in items {
					match i {
						Item::Use { prefab, .. } => out.push(prefab),
						Item::Group { items, .. } => walk(items, out),
						_ => {}
					}
				}
			}
			walk(items, &mut v);
			uses.insert(name, (file, v));
		}
	}
	for start in uses.keys().copied() {
		let mut stack = vec![start];
		let mut seen = HashSet::new();
		while let Some(p) = stack.pop() {
			let Some((_, next)) = uses.get(p) else { continue };
			for n in next {
				if *n == start {
					c.file = uses[start].0.to_string();
					c.err(
						&format!("prefabs[{start:?}]"),
						format!("prefab {start:?} uses itself (through {p:?})")
					);
					return;
				}
				if seen.insert(*n) {
					stack.push(n);
				}
			}
		}
	}
}

/// Every `Include` target has to be one of the loaded files (it is, unless loading failed).
fn include_targets(
	set: &MapSet,
	c: &mut Check
) {
	for (file, m) in &set.files {
		fn walk(
			set: &MapSet,
			c: &mut Check,
			file: &str,
			prefix: &str,
			items: &[Item]
		) {
			for (i, item) in items.iter().enumerate() {
				let at = describe(prefix, i, item);
				match item {
					Item::Include { file: f, .. } if !set.files.contains_key(&join(file, f)) => {
						c.file = file.into();
						c.err(&at, format!("field `file`: {f:?} was not loaded"));
					}
					Item::Group { items, .. } => walk(set, c, file, &at, items),
					Item::Node { children, .. } => walk(set, c, file, &at, children),
					_ => {}
				}
			}
		}
		walk(set, c, file, "items", &m.items);
	}
}

/// Classic edit distance, for "did you mean" lists.
fn edit_distance(
	a: &str,
	b: &str
) -> usize {
	let b: Vec<char> = b.chars().collect();
	let mut row: Vec<usize> = (0..=b.len()).collect();
	for (i, ca) in a.chars().enumerate() {
		let mut prev = row[0];
		row[0] = i + 1;
		for (j, cb) in b.iter().enumerate() {
			let cur = row[j + 1];
			row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
			prev = cur;
		}
	}
	row[b.len()]
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::maps::data::parse::{load, MemSource};

	fn check(files: &[(&str, &str)]) -> Vec<MapError> {
		let src = MemSource(files.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect());
		let (set, mut errs) = load(&src, files[0].0);
		errs.extend(validate(&set, &["stone".to_string()].into_iter().collect()));
		errs
	}

	const MAT: &str = r#"materials: { "grey": (color: (0.5, 0.5, 0.5)) },"#;

	#[test]
	fn a_good_map_has_no_errors() {
		let e = check(&[(
			"a.ron",
			&format!(
				r#"({MAT} prefabs: {{"p": [Wall(min:(0,0,0), max:(1,1,1), mat:"stone")]}}, items: [Use(prefab:"p"), Wall(min:(0,0,0), max:(1,1,1), mat:"grey")])"#
			)
		)]);
		assert!(e.is_empty(), "{e:?}");
	}

	#[test]
	fn unknown_material_names_item_and_field() {
		let e = check(&[(
			"a.ron",
			&format!(r#"({MAT} items: [Solid(min:(0,0,0), max:(1,1,1), mat:"gray", name:"floor")])"#)
		)]);
		assert_eq!(e.len(), 1);
		assert_eq!(e[0].file, "a.ron");
		assert_eq!(e[0].at, "items[0] Solid \"floor\"");
		assert!(
			e[0].msg.contains("`mat`") && e[0].msg.contains("\"gray\"") && e[0].msg.contains("grey"),
			"{}",
			e[0]
		);
	}

	#[test]
	fn unknown_prefab_and_self_referencing_prefab() {
		let e = check(&[(
			"a.ron",
			r#"(prefabs: {"p": [Use(prefab: "p")]}, items: [Use(prefab: "q")])"#
		)]);
		assert!(e.iter().any(|e| e.msg.contains("unknown prefab \"q\"")), "{e:?}");
		assert!(e.iter().any(|e| e.msg.contains("uses itself")), "{e:?}");
	}

	#[test]
	fn non_finite_numbers_and_bad_counts() {
		let e = check(&[(
			"a.ron",
			&format!(
				r#"({MAT} items: [Wall(min:(0,0,0), max:(inf,1,1), mat:"grey"), Group(repeat:(count: 0, step:(1,0,0)), items: [])])"#
			)
		)]);
		assert!(
			e.iter().any(|e| e.at == "items[0] Wall" && e.msg.contains("`max`")),
			"{e:?}"
		);
		assert!(e.iter().any(|e| e.msg.contains("repeat.count")), "{e:?}");
	}

	#[test]
	fn holes_must_fit_and_not_overlap() {
		let e = check(&[(
			"a.ron",
			&format!(
				r#"({MAT} items: [HoledWall(along: X, u:(0,10), w:(0,0.2), y:(0,3), mat:"grey",
				holes:[(u:(1,3), bottom:0, top:2.1), (u:(2,4), bottom:0, top:2.1), (u:(9,11), bottom:0, top:2)])])"#
			)
		)]);
		assert!(e.iter().any(|e| e.msg.contains("overlap")), "{e:?}");
		assert!(e.iter().any(|e| e.msg.contains("outside the wall")), "{e:?}");
	}

	#[test]
	fn interact_names_are_checked() {
		let e = check(&[(
			"a.ron",
			&format!(
				r#"({MAT} items: [Deco(shape: Cuboid((1,1,1)), at:(0,0,0), mat:"grey",
				interact: (prompt: "x", size:(1,1,1), action: ToggleLight("lamp"))),
				Deco(shape: Cuboid((1,1,1)), at:(0,0,0), mat:"grey", interact: (prompt: "x", size:(1,1,1), action: Story("Nope")))])"#
			)
		)]);
		assert!(e.iter().any(|e| e.msg.contains("no light has that name")), "{e:?}");
		assert!(e.iter().any(|e| e.msg.contains("unknown story action")), "{e:?}");
	}

	#[test]
	fn duplicate_names_across_files_and_collider_in_node() {
		let e = check(&[
			(
				"a.ron",
				&format!(
					r#"({MAT} items: [Include(file:"b.ron"), Node(name:"n", at:(0,0,0), children:[Invisible(min:(0,0,0), max:(1,1,1))])])"#
				)
			),
			("b.ron", r#"(materials: {"grey": (color:(1,1,1))})"#)
		]);
		assert!(
			e.iter()
				.any(|e| e.file == "b.ron" && e.msg.contains("also defined in a.ron")),
			"{e:?}"
		);
		assert!(e.iter().any(|e| e.msg.contains("not allowed inside a Node")), "{e:?}");
	}

	#[test]
	fn errors_from_included_files_name_that_file() {
		let e = check(&[
			("a.ron", r#"(items: [Include(file: "r/b.ron")])"#),
			(
				"r/b.ron",
				r#"(items: [Rod(a:(0,0,0), b:(0,1,0), radius: 0.1, mat: "nope")])"#
			)
		]);
		assert_eq!(e.len(), 1);
		assert_eq!(e[0].file, "r/b.ron");
		assert_eq!(e[0].at, "items[0] Rod");
	}
}
