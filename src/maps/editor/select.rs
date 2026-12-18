//! What can be selected: every item of the map, placed in the world. The text of each file is
//! scanned for item spans (`parse::scan_spans`), then walked the way the builder walks it, so a
//! prefab used three times gives three instances of the same source item. Picking is a ray
//! against each instance's world box.

use std::{collections::BTreeMap, ops::Range};

use bevy::math::Vec3;

use super::edit::{numbers_in, parse_r2, parse_v3};
use crate::maps::data::{
	build::Xf,
	parse::{item_fields, join, ItemSpan, Spans},
	schema::Mirror
};

/// Where an item's text lives: the file, the list it is in (`items` or `prefabs:name`) and the
/// index path through nested `items`/`children`. Stable while the text of that item changes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemKey {
	pub file: String,
	pub list: String,
	pub path: Vec<usize>
}

/// One instance of an item in the world.
#[derive(Clone, Debug)]
pub struct Prim {
	pub key:       ItemKey,
	pub span:      Range<usize>,
	pub kind:      String,
	pub line:      usize,
	/// Placement of the item's parent (local coordinates to world).
	pub xf:        Xf,
	pub parent:    Option<usize>,
	/// World box (min, max), if the item has any extent or position.
	pub bounds:    Option<(Vec3, Vec3)>,
	/// Group, Node, Use, Include: holds other items, not picked by clicking.
	pub container: bool,
	/// A name to draw in the map view.
	pub label:     Option<String>,
	/// Whether this is the first instance of its key (the others are copies from `repeat` or reuse).
	pub first:     bool
}

/// One file scanned twice: its text as written (what edits cut into) and with the named numbers
/// filled in (what has values to read). The two have the same items in the same places.
#[derive(Clone, Debug, Default)]
pub struct FileScan {
	pub raw: Spans,
	pub ex:  Spans
}

pub type Scans = BTreeMap<String, Result<FileScan, String>>;

struct Ctx<'a> {
	/// The files with named numbers filled in.
	texts:   &'a BTreeMap<String, String>,
	scans:   &'a Scans,
	prefabs: BTreeMap<String, (String, &'a [ItemSpan], &'a [ItemSpan])>,
	out:     Vec<Prim>
}

const MAX_PRIMS: usize = 20_000;
const MAX_DEPTH: u32 = 8;

/// Every item reachable from `root`, instanced. `texts` are the files with named numbers filled in.
pub fn build_prims(
	root: &str,
	texts: &BTreeMap<String, String>,
	scans: &Scans
) -> Vec<Prim> {
	let mut ctx = Ctx {
		texts,
		scans,
		prefabs: BTreeMap::new(),
		out: Vec::new()
	};
	for (file, sp) in scans {
		if let Ok(sp) = sp {
			for ((name, raw), (_, ex)) in sp.raw.prefabs.iter().zip(&sp.ex.prefabs) {
				ctx.prefabs
					.insert(name.clone(), (file.clone(), raw.as_slice(), ex.as_slice()));
			}
		}
	}
	if let Some(Ok(sp)) = scans.get(root) {
		walk(
			&mut ctx,
			root,
			"items",
			&sp.raw.items,
			&sp.ex.items,
			&[],
			Xf::ID,
			None,
			0
		);
	}
	// Items nobody instantiates (an unused prefab) still show up, once, untransformed.
	let seen: std::collections::HashSet<ItemKey> = ctx.out.iter().map(|p| p.key.clone()).collect();
	for (file, sp) in scans {
		let Ok(sp) = sp else { continue };
		for ((name, raw), (_, ex)) in sp.raw.prefabs.iter().zip(&sp.ex.prefabs) {
			let list = format!("prefabs:{name}");
			if !raw.iter().enumerate().any(|(i, _)| {
				seen.contains(&ItemKey {
					file: file.clone(),
					list: list.clone(),
					path: vec![i]
				})
			}) {
				walk(&mut ctx, file, &list, raw, ex, &[], Xf::ID, None, MAX_DEPTH - 1);
			}
		}
	}
	for i in 0..ctx.out.len() {
		let k = ctx.out[i].key.clone();
		ctx.out[i].first = !ctx.out[..i].iter().any(|p| p.key == k);
	}
	ctx.out
}

#[allow(clippy::too_many_arguments)]
fn walk(
	ctx: &mut Ctx,
	file: &str,
	list: &str,
	items: &[ItemSpan],
	ex_items: &[ItemSpan],
	base: &[usize],
	xf: Xf,
	parent: Option<usize>,
	depth: u32
) {
	let Some(text) = ctx.texts.get(file) else { return };
	for (i, (it, ex)) in items.iter().zip(ex_items).enumerate() {
		if ctx.out.len() >= MAX_PRIMS {
			return;
		}
		let Some(item) = text.get(ex.span.clone()) else {
			continue;
		};
		let fields: Vec<(String, &str)> = item_fields(item).into_iter().map(|(k, r)| (k, &item[r])).collect();
		let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| *v);
		let mut path = base.to_vec();
		path.push(i);
		let container = matches!(it.kind.as_str(), "Group" | "Node" | "Use" | "Include");
		let bounds = local_bounds(&it.kind, &fields).map(|(lo, hi)| world_box(&xf, lo, hi));
		let label = get("name")
			.map(|n| n.trim().trim_matches('"').to_string())
			.or_else(|| get("prefab").map(|n| n.trim().trim_matches('"').to_string()))
			.or_else(|| {
				get("file").map(|n| {
					let n = n.trim().trim_matches('"');
					n.rsplit('/').next().unwrap_or(n).trim_end_matches(".ron").to_string()
				})
			});
		let idx = ctx.out.len();
		ctx.out.push(Prim {
			key: ItemKey {
				file: file.into(),
				list: list.into(),
				path: path.clone()
			},
			span: it.span.clone(),
			kind: it.kind.clone(),
			line: it.line,
			xf,
			parent,
			bounds,
			container,
			label,
			first: true
		});
		if !container || depth >= MAX_DEPTH {
			continue;
		}
		let at = get("at").and_then(parse_v3).unwrap_or(Vec3::ZERO);
		let yaw = if it.kind == "Node" {
			get("rot").and_then(parse_v3).map(|r| r.y).unwrap_or(0.0)
		} else {
			get("yaw").and_then(|y| y.trim().parse().ok()).unwrap_or(0.0)
		};
		let mirror = match get("mirror").map(str::trim) {
			Some("X") => Mirror::X,
			Some("Z") => Mirror::Z,
			Some("XZ") => Mirror::XZ,
			_ => Mirror::None
		};
		let (count, step) = get("repeat")
			.map(|r| {
				let whole = format!("R{r}");
				let f = item_fields(&whole);
				let v = |k: &str| {
					f.iter()
						.find(|(n, _)| n == k)
						.map(|(_, rg)| whole[rg.clone()].to_string())
				};
				(
					v("count").and_then(|c| c.trim().parse::<u32>().ok()).unwrap_or(1),
					v("step").and_then(|s| parse_v3(&s)).unwrap_or(Vec3::ZERO)
				)
			})
			.unwrap_or((1, Vec3::ZERO));
		let place = Xf::place(at, yaw, mirror);
		for k in 0..count.min(64) {
			let here = xf.then(place).then(Xf::place(step * k as f32, 0.0, Mirror::None));
			match it.kind.as_str() {
				"Group" | "Node" => walk(
					ctx,
					file,
					list,
					&it.children,
					&ex.children,
					&path,
					here,
					Some(idx),
					depth + 1
				),
				"Use" => {
					let name = get("prefab").map(|p| p.trim().trim_matches('"')).unwrap_or("");
					if let Some((pf, raw, ex)) = ctx.prefabs.get(name).map(|(f, r, e)| (f.clone(), *r, *e)) {
						walk(
							ctx,
							&pf,
							&format!("prefabs:{name}"),
							raw,
							ex,
							&[],
							here,
							Some(idx),
							depth + 1
						);
					}
				}
				_ => {
					let target = join(file, get("file").map(|f| f.trim().trim_matches('"')).unwrap_or(""));
					if let Some(Ok(sp)) = ctx.scans.get(&target) {
						let (raw, ex) = (sp.raw.items.clone(), sp.ex.items.clone());
						walk(ctx, &target, "items", &raw, &ex, &[], here, Some(idx), depth + 1);
					}
				}
			}
		}
	}
}

fn world_box(
	xf: &Xf,
	lo: Vec3,
	hi: Vec3
) -> (Vec3, Vec3) {
	let mut mn = Vec3::splat(f32::MAX);
	let mut mx = Vec3::splat(f32::MIN);
	for i in 0..8 {
		let c = Vec3::new(
			if i & 1 == 0 { lo.x } else { hi.x },
			if i & 2 == 0 { lo.y } else { hi.y },
			if i & 4 == 0 { lo.z } else { hi.z }
		);
		let p = xf.point(c);
		mn = mn.min(p);
		mx = mx.max(p);
	}
	(mn, mx)
}

/// The item's box in its own coordinates, from whatever fields the kind has. Unknown kinds fall back
/// to `min`/`max`, then to a small marker at `at`, so they can still be seen and picked.
fn local_bounds(
	kind: &str,
	f: &[(String, &str)]
) -> Option<(Vec3, Vec3)> {
	let get = |k: &str| f.iter().find(|(n, _)| n == k).map(|(_, v)| *v);
	let v3 = |k: &str| get(k).and_then(parse_v3);
	let num = |k: &str| get(k).and_then(|v| v.trim().parse::<f32>().ok());
	let marker = |at: Vec3, h: f32| Some((at - Vec3::splat(h), at + Vec3::splat(h)));
	if let (Some(a), Some(b)) = (v3("min"), v3("max")) {
		return Some((a.min(b), a.max(b)));
	}
	match kind {
		"Slab" => {
			let (x, y, z) = (
				get("x").and_then(parse_r2)?,
				get("y").and_then(parse_r2)?,
				get("z").and_then(parse_r2)?
			);
			Some((Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1)))
		}
		"HoledWall" => {
			let (u, w, y) = (
				get("u").and_then(parse_r2)?,
				get("w").and_then(parse_r2)?,
				get("y").and_then(parse_r2)?
			);
			if get("along").map(str::trim) == Some("Z") {
				Some((Vec3::new(w.0, y.0, u.0), Vec3::new(w.1, y.1, u.1)))
			} else {
				Some((Vec3::new(u.0, y.0, w.0), Vec3::new(u.1, y.1, w.1)))
			}
		}
		"Slope" => {
			let x = get("x").and_then(parse_r2)?;
			let (zl, zh, yl, yh) = (num("z_low")?, num("z_high")?, num("y_low")?, num("y_high")?);
			Some((
				Vec3::new(x.0, yl.min(yh), zl.min(zh)),
				Vec3::new(x.1, yl.max(yh), zl.max(zh))
			))
		}
		"Rod" => {
			let (a, b, r) = (v3("a")?, v3("b")?, num("radius").unwrap_or(0.05));
			Some((a.min(b) - Vec3::splat(r), a.max(b) + Vec3::splat(r)))
		}
		"Polyline" => {
			let pts: Vec<Vec3> = get("pts")?
				.split(')')
				.filter_map(|p| parse_v3(p.trim().trim_start_matches([',', '[']).trim()))
				.collect();
			let r = num("radius").unwrap_or(0.05);
			let lo = pts.iter().copied().reduce(Vec3::min)?;
			let hi = pts.iter().copied().reduce(Vec3::max)?;
			Some((lo - Vec3::splat(r), hi + Vec3::splat(r)))
		}
		"Piece" => {
			let (at, size) = (v3("at")?, v3("size")?);
			Some((at - size * 0.5, at + size * 0.5))
		}
		"Deco" => {
			let at = v3("at")?;
			let n = numbers_in(get("shape").unwrap_or(""));
			let size = match (get("shape").unwrap_or("").trim_start(), n.as_slice()) {
				(s, [x, y, z]) if s.starts_with("Cuboid") => Vec3::new(*x, *y, *z),
				(s, [r, ..]) if s.starts_with("Sphere") || s.starts_with("UvSphere") => Vec3::splat(r * 2.0),
				(s, [r, h]) if s.starts_with("Cylinder") => Vec3::new(r * 2.0, *h, r * 2.0),
				(_, [a, b, c]) => Vec3::new(*a, *c, *b),
				_ => Vec3::splat(0.5)
			};
			Some((at - size * 0.5, at + size * 0.5))
		}
		"Prop" => {
			let at = v3("at")?;
			let hit = get("collider").map(|c| numbers_in(c)).filter(|n| n.len() == 3);
			Some(match hit {
				Some(n) => (at + Vec3::new(-n[0], 0.0, -n[1]), at + Vec3::new(n[0], n[2], n[1])),
				None => (at + Vec3::new(-0.4, 0.0, -0.4), at + Vec3::new(0.4, 0.8, 0.4))
			})
		}
		"Point" | "Spot" => marker(v3("at")?, 0.15),
		_ => marker(v3("at").or_else(|| v3("a"))?, 0.25)
	}
}

/// Distance along the ray to a box, 0 if the origin is inside it.
pub fn ray_aabb(
	origin: Vec3,
	dir: Vec3,
	min: Vec3,
	max: Vec3
) -> Option<f32> {
	let (mut t0, mut t1) = (0.0f32, f32::MAX);
	for a in 0..3 {
		if dir[a].abs() < 1e-8 {
			if origin[a] < min[a] || origin[a] > max[a] {
				return None;
			}
		} else {
			let (mut a0, mut a1) = ((min[a] - origin[a]) / dir[a], (max[a] - origin[a]) / dir[a]);
			if a0 > a1 {
				std::mem::swap(&mut a0, &mut a1);
			}
			t0 = t0.max(a0);
			t1 = t1.min(a1);
			if t0 > t1 {
				return None;
			}
		}
	}
	Some(t0)
}

/// The nearest pickable instance along a ray; among equally near, the smallest.
pub fn pick(
	prims: &[Prim],
	origin: Vec3,
	dir: Vec3
) -> Option<usize> {
	// Something you can see wins over an invisible collider or a mark around it (a door's
	// collision box is bigger than the door, so the ray meets it first).
	pick_where(prims, origin, dir, |p| !matches!(p.kind.as_str(), "Invisible" | "Mark"))
		.or_else(|| pick_where(prims, origin, dir, |_| true))
}

fn pick_where(
	prims: &[Prim],
	origin: Vec3,
	dir: Vec3,
	ok: impl Fn(&Prim) -> bool
) -> Option<usize> {
	let mut best: Option<(f32, f32, usize)> = None;
	for (i, p) in prims.iter().enumerate() {
		let Some((lo, hi)) = p.bounds else { continue };
		if p.container || !ok(p) {
			continue;
		}
		let Some(t) = ray_aabb(origin, dir, lo, hi) else {
			continue;
		};
		let vol = (hi - lo).element_product();
		if best.is_none_or(|(bt, bv, _)| t < bt - 1e-3 || (t < bt + 1e-3 && vol < bv)) {
			best = Some((t, vol, i));
		}
	}
	best.map(|b| b.2)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::maps::data::parse::scan_spans;

	fn index(files: &[(&str, &str)]) -> (BTreeMap<String, String>, Scans) {
		let texts: BTreeMap<String, String> = files.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
		let scans = texts
			.iter()
			.map(|(k, v)| (k.clone(), scan_spans(v).map(|s| FileScan { raw: s.clone(), ex: s })))
			.collect();
		(texts, scans)
	}

	#[test]
	fn ray_hits_and_misses() {
		let (lo, hi) = (Vec3::ZERO, Vec3::ONE);
		assert_eq!(ray_aabb(Vec3::new(-2.0, 0.5, 0.5), Vec3::X, lo, hi), Some(2.0));
		assert_eq!(ray_aabb(Vec3::new(-2.0, 1.5, 0.5), Vec3::X, lo, hi), None);
		assert_eq!(ray_aabb(Vec3::new(0.5, 0.5, 0.5), Vec3::X, lo, hi), Some(0.0));
		assert_eq!(ray_aabb(Vec3::new(2.0, 0.5, 0.5), Vec3::X, lo, hi), None);
		assert_eq!(ray_aabb(Vec3::new(0.5, -3.0, 0.5), Vec3::Y, lo, hi), Some(3.0));
	}

	#[test]
	fn prefab_uses_and_groups_become_instances() {
		let (t, s) = index(&[(
			"a.ron",
			r#"(
				prefabs: { "post": [ Solid(min: (0, 0, 0), max: (1, 2, 1), mat: "m") ] },
				items: [
					Use(prefab: "post", at: (10, 0, 0)),
					Group(at: (0, 0, 5), yaw: 90, repeat: (count: 2, step: (3, 0, 0)), items: [
						Wall(min: (0, 0, 0), max: (2, 3, 1), mat: "m"),
					]),
					Mystery(at: (1, 2, 3)),
				],
			)"#
		)]);
		let prims = build_prims("a.ron", &t, &s);
		let post: Vec<_> = prims.iter().filter(|p| p.kind == "Solid").collect();
		assert_eq!(post.len(), 1);
		assert_eq!(
			post[0].bounds,
			Some((Vec3::new(10.0, 0.0, 0.0), Vec3::new(11.0, 2.0, 1.0)))
		);
		assert_eq!(post[0].key.list, "prefabs:post");
		let walls: Vec<_> = prims.iter().filter(|p| p.kind == "Wall").collect();
		assert_eq!(walls.len(), 2);
		// Yaw 90 turns +X into -Z: the 2 m length runs along z; the step (3,0,0) runs along -z too.
		let (lo, hi) = walls[0].bounds.unwrap();
		assert!((lo - Vec3::new(0.0, 0.0, 3.0)).length() < 1e-4, "{lo:?}");
		assert!((hi - Vec3::new(1.0, 3.0, 5.0)).length() < 1e-4, "{hi:?}");
		assert!(walls[0].first && !walls[1].first);
		assert_eq!(walls[0].key, walls[1].key);
		// Unknown kinds still appear, as a marker.
		let m = prims.iter().find(|p| p.kind == "Mystery").unwrap();
		assert!(m.bounds.is_some() && !m.container);
	}

	#[test]
	fn includes_walk_into_other_files() {
		let (t, s) = index(&[
			(
				"m.ron",
				r#"(items: [Include(file: "r/a.ron", at: (5, 0, 0), name: "ward")])"#
			),
			(
				"r/a.ron",
				r#"(items: [Solid(min: (0, 0, 0), max: (1, 1, 1), mat: "m")])"#
			)
		]);
		let prims = build_prims("m.ron", &t, &s);
		assert_eq!(prims.len(), 2);
		assert_eq!(prims[1].key.file, "r/a.ron");
		assert_eq!(prims[1].parent, Some(0));
		assert_eq!(prims[1].bounds.unwrap().0, Vec3::new(5.0, 0.0, 0.0));
		assert_eq!(prims[0].label.as_deref(), Some("ward"));
	}

	#[test]
	fn picking_takes_the_nearest_then_the_smallest() {
		let (t, s) = index(&[(
			"a.ron",
			r#"(items: [
				Solid(min: (0, 0, 0), max: (10, 1, 10), mat: "m"),
				Solid(min: (4, 1, 4), max: (5, 2, 5), mat: "m"),
				Group(items: []),
			])"#
		)]);
		let prims = build_prims("a.ron", &t, &s);
		// From above, the crate is hit before the floor.
		assert_eq!(pick(&prims, Vec3::new(4.5, 10.0, 4.5), Vec3::NEG_Y), Some(1));
		assert_eq!(pick(&prims, Vec3::new(8.0, 10.0, 8.0), Vec3::NEG_Y), Some(0));
		assert_eq!(pick(&prims, Vec3::new(20.0, 10.0, 8.0), Vec3::NEG_Y), None);
	}
}
