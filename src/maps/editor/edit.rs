//! Editing as pure text functions: an item's text in, the edited item's text out. Nothing here
//! knows about Bevy's world, so it is all unit-tested. Every edit is a targeted replacement of
//! one value inside the item's span, so comments and layout around it survive.

use std::{collections::BTreeMap, ops::Range};

use bevy::math::Vec3;

use crate::maps::data::parse::item_fields;

/// Round to a multiple of `grid` (`grid <= 0` leaves the value alone).
pub fn snap(
	v: f32,
	grid: f32
) -> f32 {
	if grid <= 0.0 {
		v
	} else {
		(v / grid).round() * grid
	}
}

/// `2`, `-0.5`, `1.25`: at most four decimals, no trailing zeros, never `-0`.
pub fn fmt_num(v: f32) -> String {
	let s = format!("{v:.4}");
	let s = s.trim_end_matches('0').trim_end_matches('.');
	if s == "-0" || s.is_empty() {
		"0".into()
	} else {
		s.into()
	}
}

pub fn fmt_v3(v: Vec3) -> String {
	format!("({}, {}, {})", fmt_num(v.x), fmt_num(v.y), fmt_num(v.z))
}

fn nums(s: &str) -> Option<Vec<f32>> {
	let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
	inner.split(',').map(|p| p.trim().parse::<f32>().ok()).collect()
}

/// `(1, 2.5, -3)`.
pub fn parse_v3(s: &str) -> Option<Vec3> {
	match nums(s)?.as_slice() {
		[x, y, z] => Some(Vec3::new(*x, *y, *z)),
		_ => None
	}
}

/// `(a, b)`.
pub fn parse_r2(s: &str) -> Option<(f32, f32)> {
	match nums(s)?.as_slice() {
		[a, b] => Some((*a, *b)),
		_ => None
	}
}

/// The parts of a tuple as written: `(1, $LEVEL, $(A + 1))` gives `["1", "$LEVEL", "$(A + 1)"]`.
pub fn toks(s: &str) -> Option<Vec<String>> {
	let inner = s.trim().strip_prefix('(')?.strip_suffix(')')?;
	let (mut out, mut depth, mut cur) = (Vec::new(), 0i32, String::new());
	for c in inner.chars() {
		match c {
			'(' => depth += 1,
			')' => depth -= 1,
			',' if depth == 0 => {
				out.push(std::mem::take(&mut cur).trim().to_string());
				continue;
			}
			_ => {}
		}
		cur.push(c);
	}
	if !cur.trim().is_empty() {
		out.push(cur.trim().to_string());
	}
	(depth == 0 && out.iter().all(|t| !t.is_empty())).then_some(out)
}

/// A number as written plus `d`: plain numbers are added, `$NAME` and `$(expr)` (named numbers, see
/// consts.rs) become `$(expr + d)` so the name survives.
pub fn add_tok(
	t: &str,
	d: f32
) -> Option<String> {
	if d == 0.0 {
		return Some(t.to_string());
	}
	if let Ok(v) = t.parse::<f32>() {
		return Some(fmt_num(v + d));
	}
	let sign = if d < 0.0 { "-" } else { "+" };
	let inner = match (t.strip_prefix("$("), t.strip_prefix('$')) {
		(Some(e), _) => e.strip_suffix(')')?,
		(None, Some(name)) if !name.is_empty() => name,
		_ => return None
	};
	Some(format!("$({inner} {sign} {})", fmt_num(d.abs())))
}

/// A tuple with each part moved by the matching `d`.
pub fn shift(
	s: &str,
	d: &[f32]
) -> Option<String> {
	let t = toks(s)?;
	if t.len() != d.len() {
		return None;
	}
	let parts: Option<Vec<String>> = t.iter().zip(d).map(|(t, d)| add_tok(t, *d)).collect();
	Some(format!("({})", parts?.join(", ")))
}

/// Every number in `s`, in order (`Cylinder(0.3, 2)` gives `[0.3, 2]`).
pub fn numbers_in(s: &str) -> Vec<f32> {
	s.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e'))
		.filter_map(|p| p.parse::<f32>().ok())
		.collect()
}

/// Replace `range` of `text`.
pub fn splice(
	text: &str,
	range: Range<usize>,
	new: &str
) -> String {
	format!("{}{new}{}", &text[..range.start], &text[range.end..])
}

/// The value text of a field of an item.
pub fn field<'a>(
	item: &'a str,
	key: &str
) -> Option<&'a str> {
	item_fields(item)
		.into_iter()
		.find(|(k, _)| k == key)
		.map(|(_, r)| &item[r])
}

/// Set a field, in place if it exists, else appended after the last field.
pub fn set_field(
	item: &str,
	key: &str,
	value: &str
) -> String {
	let fields = item_fields(item);
	if let Some((_, r)) = fields.iter().find(|(k, _)| k == key) {
		return splice(item, r.clone(), value);
	}
	match fields.last() {
		Some((_, r)) => splice(item, r.end..r.end, &format!(", {key}: {value}")),
		None => match item.find('(') {
			Some(p) => splice(item, p + 1..p + 1, &format!("{key}: {value}")),
			None => item.to_string()
		}
	}
}

/// Apply several replacements (non-overlapping ranges) to `item`.
fn apply(
	item: &str,
	mut reps: Vec<(Range<usize>, String)>
) -> String {
	reps.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
	let mut out = item.to_string();
	for (r, s) in reps {
		out = splice(&out, r, &s);
	}
	out
}

/// The corner of an item that snapping holds to the grid: `min`, else `at`, else `a`.
pub fn anchor(item: &str) -> Option<Vec3> {
	["min", "at", "a"]
		.iter()
		.find_map(|k| field(item, k).and_then(parse_v3))
}

/// A move `d` from `from`, bent so the result lands on the grid on every axis that moves.
pub fn snap_delta(
	from: Vec3,
	d: Vec3,
	grid: f32
) -> Vec3 {
	let mut out = d;
	for a in 0..3 {
		if d[a] != 0.0 {
			out[a] = snap(from[a] + d[a], grid) - from[a];
		}
	}
	out
}

/// Move an item by `d` (in the item's own coordinates). `None` when the kind has nothing to move,
/// or a value is written in a way that cannot be shifted.
pub fn nudge(
	item: &str,
	d: Vec3
) -> Option<String> {
	let fields = item_fields(item);
	let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, r)| r.clone());
	let mut reps: Vec<(Range<usize>, String)> = Vec::new();
	let kind = item.split('(').next().unwrap_or("").trim();
	for key in ["min", "max", "at", "a", "b", "look_at"] {
		if let Some(r) = get(key) {
			reps.push((r.clone(), shift(&item[r], &[d.x, d.y, d.z])?));
		}
	}
	if let Some(r) = get("pts") {
		let inner = item[r.clone()].trim().strip_prefix('[')?.strip_suffix(']')?;
		let pts: Option<Vec<String>> = inner
			.split(')')
			.map(|p| p.trim().trim_start_matches(',').trim())
			.filter(|p| !p.is_empty())
			.map(|p| shift(&format!("{p})"), &[d.x, d.y, d.z]))
			.collect();
		reps.push((r, format!("[{}]", pts?.join(", "))));
	}
	// Ranges: Slab (x, z, y, hole), Slope, HoledWall (u/w follow `along`).
	let along_x = field(item, "along").map(|a| a.trim() == "X").unwrap_or(true);
	if matches!(kind, "Slab" | "Slope" | "HoledWall") {
		for (key, amount) in [
			("x", d.x),
			("z", d.z),
			("y", d.y),
			("u", if along_x { d.x } else { d.z }),
			("w", if along_x { d.z } else { d.x })
		] {
			if let Some(r) = get(key) {
				reps.push((r.clone(), shift(&item[r], &[amount, amount])?));
			}
		}
	}
	if kind == "Slope" {
		for (key, amount) in [("z_low", d.z), ("z_high", d.z), ("y_low", d.y), ("y_high", d.y)] {
			if let Some(r) = get(key) {
				reps.push((r.clone(), add_tok(item[r].trim(), amount)?));
			}
		}
	}
	if let Some(r) = get("hole") {
		reps.push((r.clone(), shift(&item[r], &[d.x, d.z, d.x, d.z])?));
	}
	(!reps.is_empty() && d != Vec3::ZERO).then(|| apply(item, reps))
}

/// Grow (or shrink, `amount < 0`) along local axis `axis` (0 x, 1 y, 2 z): the max side if
/// `grow_max`, else the min side. Boxes, `Piece` sizes and slab ranges; lights change `range`, props `scale`.
pub fn resize(
	item: &str,
	axis: usize,
	grow_max: bool,
	amount: f32
) -> Option<String> {
	let fields = item_fields(item);
	let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, r)| r.clone());
	let kind = item.split('(').next().unwrap_or("").trim();
	let grown = |t: &str, grow_max: bool| -> Option<String> {
		let mut p = toks(t)?;
		p[axis] = add_tok(&p[axis], if grow_max { amount } else { -amount })?;
		Some(format!("({})", p.join(", ")))
	};
	let thick = |lo: &str, hi: &str| -> bool {
		match (
			toks(lo).and_then(|t| t[axis].parse::<f32>().ok()),
			toks(hi).and_then(|t| t[axis].parse::<f32>().ok())
		) {
			(Some(a), Some(b)) => b - a >= 0.01,
			_ => true
		}
	};
	if let (Some(rmin), Some(rmax)) = (get("min"), get("max")) {
		let (lo, hi) = (item[rmin.clone()].trim(), item[rmax.clone()].trim());
		let (nlo, nhi) = if grow_max {
			(lo.to_string(), grown(hi, true)?)
		} else {
			(grown(lo, false)?, hi.to_string())
		};
		return thick(&nlo, &nhi).then(|| apply(item, vec![(rmin, nlo), (rmax, nhi)]));
	}
	if let Some(r) = get("size") {
		let n = grown(&item[r.clone()], true)?;
		return thick("(0,0,0)", &n).then(|| apply(item, vec![(r, n)]));
	}
	if matches!(kind, "Slab" | "HoledWall") {
		let along_x = field(item, "along").map(|a| a.trim() == "X").unwrap_or(true);
		let key = match (kind, axis, along_x) {
			("Slab", a, _) => ["x", "y", "z"][a],
			(_, 1, _) => "y",
			(_, 0, true) | (_, 2, false) => "u",
			_ => "w"
		};
		let r = get(key)?;
		let mut p = toks(&item[r.clone()])?;
		let i = if grow_max { 1 } else { 0 };
		p[i] = add_tok(&p[i], if grow_max { amount } else { -amount })?;
		let ok = match (p[0].parse::<f32>(), p[1].parse::<f32>()) {
			(Ok(a), Ok(b)) => b - a >= 0.01,
			_ => true
		};
		return ok.then(|| apply(item, vec![(r, format!("({})", p.join(", ")))]));
	}
	if matches!(kind, "Point" | "Spot") {
		let r = get("range")?;
		let v: f32 = item[r.clone()].trim().parse().ok()?;
		return Some(apply(item, vec![(r, fmt_num((v + amount * 4.0).max(0.5)))]));
	}
	if kind == "Prop" {
		let r = get("scale");
		let v: f32 = r
			.as_ref()
			.map(|r| item[r.clone()].trim().parse().ok())
			.unwrap_or(Some(1.0))?;
		let n = fmt_num((v + amount * 0.25).max(0.05));
		return Some(match r {
			Some(r) => apply(item, vec![(r, n)]),
			None => set_field(item, "scale", &n)
		});
	}
	None
}

/// Turn a quarter (`dir` = 1 or -1): `yaw` for props and placements, `rot.y` for pieces and decos,
/// a box about its own centre (swapping its x and z extents).
#[cfg(test)]
pub fn rotate(
	item: &str,
	dir: i32
) -> Option<String> {
	rotate_deg(item, 90.0 * dir as f32)
}

/// Which way an item faces, in degrees: its `yaw`, or `rot.y` for pieces, decos and nodes.
pub fn yaw_of(item: &str) -> Option<f32> {
	if !turns_freely(item) {
		return None;
	}
	if let Some(y) = field(item, "yaw") {
		return y.trim().parse().ok();
	}
	Some(field(item, "rot").and_then(parse_v3).map(|r| r.y).unwrap_or(0.0))
}

/// Does this item turn by any angle (a `yaw` or `rot`), rather than only in quarters (a box)?
pub fn turns_freely(item: &str) -> bool {
	let kind = item.split('(').next().unwrap_or("").trim();
	matches!(kind, "Prop" | "Group" | "Use" | "Include" | "Piece" | "Deco" | "Node") || field(item, "yaw").is_some()
}

/// Turn by `deg` degrees (positive is counter-clockwise seen from above). Boxes only turn in
/// multiples of 90.
pub fn rotate_deg(
	item: &str,
	deg: f32
) -> Option<String> {
	let fields = item_fields(item);
	let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, r)| r.clone());
	let kind = item.split('(').next().unwrap_or("").trim();
	let turn = |y: f32| {
		let v = (y + deg).rem_euclid(360.0);
		fmt_num(if v > 180.0 { v - 360.0 } else { v })
	};
	if matches!(kind, "Prop" | "Group" | "Use" | "Include") || get("yaw").is_some() {
		let y = match get("yaw") {
			Some(r) => item[r].trim().parse().ok()?,
			None => 0.0
		};
		return Some(set_field(item, "yaw", &turn(y)));
	}
	if matches!(kind, "Piece" | "Deco" | "Node") {
		let mut rot = match get("rot") {
			Some(r) => parse_v3(&item[r])?,
			None => Vec3::ZERO
		};
		rot.y = turn(rot.y).parse().ok()?;
		return Some(set_field(item, "rot", &fmt_v3(rot)));
	}
	if let (Some(rmin), Some(rmax)) = (get("min"), get("max")) {
		if (deg / 90.0).fract().abs() > 1e-3 {
			return None;
		}
		let (lo, hi) = (parse_v3(&item[rmin.clone()])?, parse_v3(&item[rmax.clone()])?);
		let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
		let h = if ((deg / 90.0).round() as i64).rem_euclid(2) == 1 {
			Vec3::new(h.z, h.y, h.x)
		} else {
			h
		};
		return Some(apply(item, vec![(rmin, fmt_v3(c - h)), (rmax, fmt_v3(c + h))]));
	}
	None
}

/// The material name an item uses.
pub fn material(item: &str) -> Option<String> {
	field(item, "mat").map(|m| m.trim().trim_matches('"').to_string())
}

pub fn set_material(
	item: &str,
	name: &str
) -> Option<String> {
	field(item, "mat")?;
	Some(set_field(item, "mat", &format!("\"{name}\"")))
}

/// A new wall: 2 m long (x), 2.5 m high, 0.2 m thick, its south-west-bottom corner at `at`.
#[cfg(test)]
pub fn new_wall(
	at: Vec3,
	mat: &str
) -> String {
	format!(
		"Wall(min: {}, max: {}, mat: \"{mat}\")",
		fmt_v3(at),
		fmt_v3(at + Vec3::new(2.0, 2.5, 0.2))
	)
}

/// The leading whitespace of the line holding byte `pos`.
fn indent_at(
	text: &str,
	pos: usize
) -> &str {
	let start = text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
	let line = &text[start..];
	&line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// Where to cut to delete the item at `span`: its trailing comma too, and the whole line if it
/// holds nothing else.
pub fn delete_range(
	text: &str,
	span: Range<usize>
) -> Range<usize> {
	let line_start = text[..span.start].rfind('\n').map(|i| i + 1).unwrap_or(0);
	let line_end = text[span.end..].find('\n').map(|i| span.end + i).unwrap_or(text.len());
	let mut e = span.end;
	let after = text[e..line_end].trim_start_matches([' ', '\t']);
	e = line_end - after.len();
	let had_comma = after.starts_with(',');
	if had_comma {
		e += 1;
	}
	let rest = text[e..line_end].trim();
	let alone = text[line_start..span.start].trim().is_empty() && (rest.is_empty() || rest.starts_with("//"));
	if alone {
		line_start..(line_end + 1).min(text.len())
	} else {
		span.start..(e + text[e..line_end].len() - text[e..line_end].trim_start().len())
	}
}

/// (position, text) to insert so `new` becomes the next item after the one at `span`.
pub fn insert_after(
	text: &str,
	span: Range<usize>,
	new: &str
) -> (usize, String) {
	let indent = indent_at(text, span.start);
	let line_end = text[span.end..].find('\n').map(|i| span.end + i).unwrap_or(text.len());
	let after = text[span.end..line_end].trim_start_matches([' ', '\t']);
	if let Some(rest) = after.strip_prefix(',') {
		let comma = line_end - rest.len() - 1;
		let rest = rest.trim();
		if rest.is_empty() || rest.starts_with("//") {
			(line_end, format!("\n{indent}{new},"))
		} else {
			(comma + 1, format!("\n{indent}{new},"))
		}
	} else {
		(span.end, format!(",\n{indent}{new}"))
	}
}

/// Insert `new` as the last item of the list closed by the `]` at `close`.
pub fn insert_last(
	text: &str,
	close: usize,
	new: &str
) -> (usize, String) {
	let line_start = text[..close].rfind('\n').map(|i| i + 1).unwrap_or(0);
	if text[line_start..close].trim().is_empty() {
		let indent = &text[line_start..close];
		(line_start, format!("{indent}\t{new},\n"))
	} else {
		(close, format!("{new}, "))
	}
}

/// One recorded change to a file: `old` became `new` at byte `at`.
#[derive(Debug, Clone, PartialEq)]
pub struct Rec {
	pub file: String,
	pub at:   usize,
	pub old:  String,
	pub new:  String
}

/// The smallest replacement that turns `before` into `after`.
pub fn diff(
	file: &str,
	before: &str,
	after: &str
) -> Rec {
	let mut p = before.bytes().zip(after.bytes()).take_while(|(a, b)| a == b).count();
	while !before.is_char_boundary(p) || !after.is_char_boundary(p) {
		p -= 1;
	}
	let max = before.len().min(after.len()) - p;
	let mut s = before
		.bytes()
		.rev()
		.zip(after.bytes().rev())
		.take(max)
		.take_while(|(a, b)| a == b)
		.count();
	while !before.is_char_boundary(before.len() - s) || !after.is_char_boundary(after.len() - s) {
		s -= 1;
	}
	Rec {
		file: file.into(),
		at:   p,
		old:  before[p..before.len() - s].into(),
		new:  after[p..after.len() - s].into()
	}
}

/// Undo and redo stacks of `Rec`s.
#[derive(Debug, Default)]
pub struct History {
	done:   Vec<Rec>,
	undone: Vec<Rec>
}

impl History {
	pub fn record(
		&mut self,
		rec: Rec
	) {
		if rec.old != rec.new {
			self.done.push(rec);
			self.undone.clear();
		}
	}

	pub fn undo(
		&mut self,
		texts: &mut BTreeMap<String, String>
	) -> Option<String> {
		let r = self.done.pop()?;
		let t = texts.get_mut(&r.file)?;
		*t = splice(t, r.at..r.at + r.new.len(), &r.old);
		let f = r.file.clone();
		self.undone.push(r);
		Some(f)
	}

	pub fn redo(
		&mut self,
		texts: &mut BTreeMap<String, String>
	) -> Option<String> {
		let r = self.undone.pop()?;
		let t = texts.get_mut(&r.file)?;
		*t = splice(t, r.at..r.at + r.old.len(), &r.new);
		let f = r.file.clone();
		self.done.push(r);
		Some(f)
	}

	/// Forget the newest records until `n` are left (they stay applied in the text): used to fold
	/// a drag's many small edits into one step.
	pub fn truncate_done(
		&mut self,
		n: usize
	) {
		self.done.truncate(n);
	}

	pub fn depth(&self) -> (usize, usize) {
		(self.done.len(), self.undone.len())
	}

	pub fn clear(&mut self) {
		self.done.clear();
		self.undone.clear();
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const WALL: &str = "Wall(min: (0, 0, 0), max: (2, 3, 0.2), mat: \"g\", name: \"n\")";

	#[test]
	fn snapping() {
		assert_eq!(snap(1.26, 0.5), 1.5);
		assert_eq!(snap(-0.26, 0.5), -0.5);
		assert_eq!(snap(1.26, 0.0), 1.26);
	}

	#[test]
	fn numbers_print_short() {
		assert_eq!(fmt_num(2.0), "2");
		assert_eq!(fmt_num(-0.5), "-0.5");
		assert_eq!(fmt_num(-0.00001), "0");
		assert_eq!(fmt_num(1.23456), "1.2346");
		assert_eq!(fmt_v3(Vec3::new(1.0, 0.25, -3.0)), "(1, 0.25, -3)");
		assert_eq!(parse_v3(" (1, 2.5, -3) "), Some(Vec3::new(1.0, 2.5, -3.0)));
		assert_eq!(parse_v3("(1, 2)"), None);
		assert_eq!(numbers_in("Cylinder(0.3, -2)"), [0.3, -2.0]);
	}

	#[test]
	fn snapped_moves_land_on_the_grid() {
		assert_eq!(
			snap_delta(Vec3::new(0.3, 0.0, 1.0), Vec3::new(0.5, 0.0, 0.0), 0.5),
			Vec3::new(0.7, 0.0, 0.0)
		);
		assert_eq!(snap_delta(Vec3::ZERO, Vec3::Y, 0.0), Vec3::Y);
		assert_eq!(anchor(WALL), Some(Vec3::ZERO));
		assert_eq!(anchor("Point(at: (1, 2, 3))"), Some(Vec3::new(1.0, 2.0, 3.0)));
	}

	#[test]
	fn nudge_changes_only_the_numbers() {
		let n = nudge(WALL, Vec3::new(1.0, 0.0, -0.5)).unwrap();
		assert_eq!(n, "Wall(min: (1, 0, -0.5), max: (3, 3, -0.3), mat: \"g\", name: \"n\")");
		assert_eq!(nudge(WALL, Vec3::ZERO), None);
		assert_eq!(nudge("Mystery(colour: 3)", Vec3::X), None);
	}

	#[test]
	fn nudge_handles_at_ranges_and_lists() {
		assert_eq!(
			nudge("Point(at: (1, 2, 3), color: (1, 1, 1), intensity: 5)", Vec3::Y).unwrap(),
			"Point(at: (1, 3, 3), color: (1, 1, 1), intensity: 5)"
		);
		assert_eq!(
			nudge(
				"Slab(x: (0, 4), z: (0, 4), y: (0, 0.2), hole: (1, 1, 2, 2), mat: \"a\")",
				Vec3::new(1.0, 0.0, 2.0)
			)
			.unwrap(),
			"Slab(x: (1, 5), z: (2, 6), y: (0, 0.2), hole: (2, 3, 3, 4), mat: \"a\")"
		);
		assert_eq!(
			nudge(
				"HoledWall(along: Z, u: (0, 6), w: (0, 0.2), y: (0, 3), holes: [], mat: \"a\")",
				Vec3::X
			)
			.unwrap(),
			"HoledWall(along: Z, u: (0, 6), w: (1, 1.2), y: (0, 3), holes: [], mat: \"a\")"
		);
		assert_eq!(
			nudge(
				"Polyline(pts: [(0, 0, 0), (1, 0, 0)], radius: 0.1, mat: \"a\")",
				Vec3::Y
			)
			.unwrap(),
			"Polyline(pts: [(0, 1, 0), (1, 1, 0)], radius: 0.1, mat: \"a\")"
		);
	}

	#[test]
	fn named_numbers_survive_edits() {
		let w = "Wall(min: (0, $LEVEL, 0), max: (1, $(LEVEL * 2), 3), mat: \"g\")";
		assert_eq!(
			nudge(w, Vec3::new(1.0, -0.5, 0.0)).unwrap(),
			"Wall(min: (1, $(LEVEL - 0.5), 0), max: (2, $(LEVEL * 2 - 0.5), 3), mat: \"g\")"
		);
		assert_eq!(
			resize(w, 1, true, 1.0).unwrap(),
			"Wall(min: (0, $LEVEL, 0), max: (1, $(LEVEL * 2 + 1), 3), mat: \"g\")"
		);
		assert_eq!(rotate(w, 1), None);
		assert_eq!(toks("(1, $(A + (2 * 3)), x)").unwrap(), ["1", "$(A + (2 * 3))", "x"]);
		assert_eq!(add_tok("junk", 1.0), None);
	}

	#[test]
	fn resize_grows_the_chosen_side() {
		assert_eq!(
			resize(WALL, 0, true, 0.5).unwrap(),
			"Wall(min: (0, 0, 0), max: (2.5, 3, 0.2), mat: \"g\", name: \"n\")"
		);
		assert_eq!(
			resize(WALL, 1, false, 1.0).unwrap(),
			"Wall(min: (0, -1, 0), max: (2, 3, 0.2), mat: \"g\", name: \"n\")"
		);
		assert_eq!(resize(WALL, 0, true, -5.0), None);
		assert_eq!(
			resize("Piece(at: (0, 1, 0), size: (1, 1, 1), mat: \"a\")", 2, true, 0.5).unwrap(),
			"Piece(at: (0, 1, 0), size: (1, 1, 1.5), mat: \"a\")"
		);
		assert_eq!(
			resize("Prop(model: \"bed\", at: (0, 0, 0))", 0, true, 1.0).unwrap(),
			"Prop(model: \"bed\", at: (0, 0, 0), scale: 1.25)"
		);
	}

	#[test]
	fn rotate_picks_the_right_field() {
		assert_eq!(
			rotate("Prop(model: \"bed\", at: (0, 0, 0))", 1).unwrap(),
			"Prop(model: \"bed\", at: (0, 0, 0), yaw: 90)"
		);
		assert_eq!(
			rotate("Use(prefab: \"p\", yaw: 270)", 1).unwrap(),
			"Use(prefab: \"p\", yaw: 0)"
		);
		assert_eq!(
			rotate("Use(prefab: \"p\", yaw: 0)", -1).unwrap(),
			"Use(prefab: \"p\", yaw: -90)"
		);
		assert_eq!(
			rotate("Piece(at: (0, 0, 0), size: (1, 1, 1), mat: \"a\")", 1).unwrap(),
			"Piece(at: (0, 0, 0), size: (1, 1, 1), mat: \"a\", rot: (0, 90, 0))"
		);
		assert_eq!(
			rotate("Wall(min: (0, 0, 0), max: (4, 3, 2), mat: \"g\")", 1).unwrap(),
			"Wall(min: (1, 0, -1), max: (3, 3, 3), mat: \"g\")"
		);
	}

	#[test]
	fn material_get_and_set() {
		assert_eq!(material(WALL).as_deref(), Some("g"));
		assert!(set_material(WALL, "brick").unwrap().contains("mat: \"brick\""));
		assert_eq!(set_material("Point(at: (0, 0, 0))", "x"), None);
	}

	#[test]
	fn set_field_appends_or_replaces() {
		assert_eq!(
			set_field("Use(prefab: \"p\")", "yaw", "90"),
			"Use(prefab: \"p\", yaw: 90)"
		);
		assert_eq!(
			set_field("Use(prefab: \"p\", yaw: 1)", "yaw", "90"),
			"Use(prefab: \"p\", yaw: 90)"
		);
		assert_eq!(set_field("Group()", "yaw", "90"), "Group(yaw: 90)");
	}

	#[test]
	fn delete_takes_the_line_and_comma() {
		let t = "[\n\tA(1),\n\tB(2), // note\n\tC(3),\n]";
		let b = t.find("B(2)").unwrap();
		let r = delete_range(t, b..b + 4);
		assert_eq!(splice(t, r, ""), "[\n\tA(1),\n\tC(3),\n]");
		let t = "[A(1), B(2), C(3)]";
		let b = t.find("B(2)").unwrap();
		assert_eq!(splice(t, delete_range(t, b..b + 4), ""), "[A(1), C(3)]");
		let t = "[A(1), B(2)]";
		let b = t.find("B(2)").unwrap();
		assert_eq!(splice(t, delete_range(t, b..b + 4), ""), "[A(1), ]");
	}

	#[test]
	fn insert_after_keeps_commas_and_indent() {
		let t = "[\n\tA(1), // a\n\tB(2)\n]";
		let a = t.find("A(1)").unwrap();
		let (p, s) = insert_after(t, a..a + 4, "N(0)");
		assert_eq!(splice(t, p..p, &s), "[\n\tA(1), // a\n\tN(0),\n\tB(2)\n]");
		let b = t.find("B(2)").unwrap();
		let (p, s) = insert_after(t, b..b + 4, "N(0)");
		assert_eq!(splice(t, p..p, &s), "[\n\tA(1), // a\n\tB(2),\n\tN(0)\n]");
		let (p, s) = insert_last("[\n\tA(1),\n]", 9, "N(0)");
		assert_eq!(splice("[\n\tA(1),\n]", p..p, &s), "[\n\tA(1),\n\tN(0),\n]");
	}

	#[test]
	fn history_undoes_and_redoes_across_files() {
		let mut texts: BTreeMap<String, String> = BTreeMap::new();
		texts.insert("a".into(), "one two three".into());
		texts.insert("b".into(), "xyz".into());
		let mut h = History::default();
		let before = texts["a"].clone();
		texts.insert("a".into(), "one 2 three".into());
		h.record(diff("a", &before, &texts["a"]));
		let before = texts["b"].clone();
		texts.insert("b".into(), "xyzzy".into());
		h.record(diff("b", &before, &texts["b"]));
		assert_eq!(h.undo(&mut texts).as_deref(), Some("b"));
		assert_eq!(texts["b"], "xyz");
		assert_eq!(h.undo(&mut texts).as_deref(), Some("a"));
		assert_eq!(texts["a"], "one two three");
		assert_eq!(h.undo(&mut texts), None);
		h.redo(&mut texts);
		assert_eq!(texts["a"], "one 2 three");
		// A new edit drops the redo stack.
		h.record(diff("a", "q", "r"));
		assert_eq!(h.depth().1, 0);
	}

	#[test]
	fn diff_is_minimal_and_char_safe() {
		let r = diff("f", "a(1, 2) // é", "a(1, 3) // é");
		assert_eq!((r.old.as_str(), r.new.as_str()), ("2", "3"));
		let r = diff("f", "é", "è");
		assert_eq!(splice("é", r.at..r.at + r.old.len(), &r.new), "è");
		assert_eq!(diff("f", "same", "same").old, "");
	}
}
