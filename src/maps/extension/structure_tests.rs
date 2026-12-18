//! The data version of the building's structure (`assets/maps/extension/**`) against
//! `golden/structure.txt`, the dump of what the Rust code built before it moved to data.
//!
//! Colliders are compared as volumes (the same space is solid), because the data splits
//! wall boxes at different places than the Rust did. Rods and painted numbers are compared
//! one by one.

use bevy::prelude::*;

use super::*;
use crate::maps::data::testutil::*;

/// A kit of plain materials, each its own colour so a dump says which was used.
pub(super) fn test_kit(
	mats: &mut Assets<StandardMaterial>,
	assets: &AssetServer
) -> Kit {
	let mut n = 0.0f32;
	let mut mat = |tile: f32| {
		n += 1.0;
		Mat {
			handle: mats.add(StandardMaterial {
				base_color: Color::srgb((n * 0.07) % 1.0, (n * 0.13) % 1.0, (n * 0.29) % 1.0),
				..default()
			}),
			tile
		}
	};
	let walls: Vec<Mat> = (0..14).map(|_| mat(2.0)).collect();
	let h = |mats: &mut Assets<StandardMaterial>, r: f32, g: f32, bl: f32| {
		mats.add(StandardMaterial {
			base_color: Color::srgb(r, g, bl),
			..default()
		})
	};
	let (raw, facade, floor, wood, rust) = (mat(2.0), mat(3.0), mat(2.0), mat(1.0), mat(1.5));
	let (floor2, ceiling, duct, grate, lift) = (mat(2.0), mat(2.0), mat(1.4), mat(1.2), mat(1.8));
	Kit {
		walls,
		raw,
		facade,
		floor,
		wood,
		rust,
		rebar: h(mats, 0.5, 0.2, 0.1),
		rubble: h(mats, 0.4, 0.4, 0.4),
		glass: h(mats, 0.6, 0.7, 0.8),
		pane: h(mats, 0.6, 0.7, 0.9),
		paper: vec![],
		stains: vec![],
		moulds: vec![],
		tags: vec![],
		rocks: vec![],
		paper_mesh: Handle::default(),
		metal: h(mats, 0.9, 0.1, 0.9),
		fabric: h(mats, 0.3, 0.3, 0.6),
		floor2,
		ceiling,
		floors: vec![],
		duct,
		grate,
		lift,
		props: Props::load(assets)
	}
}

/// The text a build is compared by: every collider with volume, every rod and painted number.
pub(super) fn structure_dump(app: &mut App) -> String {
	let dump = dump(app);
	let metal = "color=(0.900 0.100 0.900";
	let mut lines: Vec<String> = dump
		.lines()
		.filter(|l| {
			if let Some(rest) = l.strip_prefix("collider ") {
				let t: Vec<f32> = rest
					.split(|c: char| c.is_whitespace() || c == '(' || c == ')')
					.filter_map(|s| s.parse().ok())
					.collect();
				// "i minx miny minz maxx maxy maxz": drop boxes with no volume.
				t.len() == 7 && (0..3).all(|a| t[4 + a] - t[1 + a] > 1e-3)
			} else {
				l.contains(metal)
			}
		})
		.map(|l| {
			// Drop the collider index: order does not matter.
			match l.strip_prefix("collider ") {
				Some(r) => format!("collider {}", r.split_once(' ').map(|x| x.1).unwrap_or("")),
				None => l.to_string()
			}
		})
		.collect();
	lines.sort();
	lines.join("\n") + "\n"
}

/// Parse the `collider` lines of a dump into boxes.
fn boxes(text: &str) -> Vec<(Vec3, Vec3)> {
	text.lines()
		.filter_map(|l| l.strip_prefix("collider "))
		.map(|l| {
			let t: Vec<f32> = l
				.split(|c: char| c.is_whitespace() || c == '(' || c == ')')
				.filter_map(|s| s.parse().ok())
				.collect();
			(Vec3::new(t[0], t[1], t[2]), Vec3::new(t[3], t[4], t[5]))
		})
		.collect()
}

/// Is the same space solid in both? Cut space at every box edge of either set and compare cells.
pub(super) fn same_volume(
	a: &[(Vec3, Vec3)],
	b: &[(Vec3, Vec3)]
) -> Result<(), String> {
	let cuts = |axis: usize| -> Vec<f32> {
		let mut v: Vec<f32> = a.iter().chain(b).flat_map(|(lo, hi)| [lo[axis], hi[axis]]).collect();
		v.sort_by(f32::total_cmp);
		v.dedup_by(|x, y| (*x - *y).abs() < 0.0015);
		v
	};
	let (xs, ys, zs) = (cuts(0), cuts(1), cuts(2));
	let inside = |set: &[(Vec3, Vec3)], p: Vec3| {
		set.iter()
			.any(|(lo, hi)| p.cmpgt(*lo + 0.0007).all() && p.cmplt(*hi - 0.0007).all())
	};
	let mut bad = Vec::new();
	for xw in xs.windows(2) {
		for yw in ys.windows(2) {
			for zw in zs.windows(2) {
				let p = Vec3::new(xw[0] + xw[1], yw[0] + yw[1], zw[0] + zw[1]) * 0.5;
				if (xw[1] - xw[0]).min(yw[1] - yw[0]).min(zw[1] - zw[0]) < 0.003 {
					continue;
				}
				// Narrow the candidate boxes first: cheap for the few boxes near a cell.
				let (ia, ib) = (inside(a, p), inside(b, p));
				if ia != ib {
					bad.push(format!(
						"{} at ({:.2} {:.2} {:.2}) size ({:.2} {:.2} {:.2})",
						if ia { "only in the original" } else { "only in the data" },
						p.x,
						p.y,
						p.z,
						xw[1] - xw[0],
						yw[1] - yw[0],
						zw[1] - zw[0]
					));
				}
			}
		}
	}
	if bad.is_empty() {
		Ok(())
	} else {
		Err(format!(
			"{} cells differ, first: {:?}",
			bad.len(),
			&bad[..bad.len().min(8)]
		))
	}
}

#[test]
fn the_shell_is_what_the_rust_code_built() {
	let mut app = test_app();
	let lib = app
		.world_mut()
		.resource_scope(|world, mut mats: Mut<Assets<StandardMaterial>>| {
			structure::host_lib(&test_kit(&mut mats, world.resource::<AssetServer>()))
		});
	structure::build_now(app.world_mut(), lib);
	let got = structure_dump(&mut app);
	let want = include_str!("golden/structure.txt");
	// The vents' ducts are data too now (`vents.ron`), but the golden of the shell predates them:
	// `full_tests` covers them. Leave them out here.
	let in_a_vent = |(lo, hi): &(Vec3, Vec3)| {
		(1..FLOORS).any(|k| {
			vent_spots(k).iter().any(|(vx, side)| {
				let y0 = k as f32 * LEVEL;
				let (z0, z1) = (side * (CORR + PART), side * (CORR + PART + 1.5));
				lo.x >= vx - VENT_W - 0.06
					&& hi.x <= vx + VENT_W + 0.06
					&& lo.y >= y0 - 0.01
					&& hi.y <= y0 + VENT_H + 0.06
					&& lo.z >= z0.min(z1) - 0.01
					&& hi.z <= z0.max(z1) + 0.01
			})
		})
	};
	let mut got_boxes: Vec<_> = boxes(&got).into_iter().filter(|b| !in_a_vent(b)).collect();
	let mut want_boxes = boxes(want);
	// The stairs go up through the roof now (`severed`): the top of their well isn't compared.
	let top = FLOORS as f32 * LEVEL;
	let well = (Vec3::new(-18.5, top - LEVEL - 0.01, -8.3), Vec3::new(-12.3, top + 0.01, -1.2));
	got_boxes.push(well);
	want_boxes.push(well);
	if let Err(e) = same_volume(&got_boxes, &want_boxes) {
		panic!("solid space differs from the original: {e}");
	}
	// Rods (the handrails) one by one.
	let rods = |t: &str| {
		t.lines()
			.filter(|l| !l.starts_with("collider"))
			// The vents' steel frames (data now, in the corridor walls' plane z = +-1.09).
			.filter(|l| {
				let z = l
					.split("t=(")
					.nth(1)
					.and_then(|t| t.split_whitespace().nth(2))
					.and_then(|z| z.trim_end_matches(')').parse::<f32>().ok());
				!z.is_some_and(|z| (z.abs() - 1.09).abs() < 0.005)
			})
			// The flight above the top floor, up through the roof (see `well` above).
			.filter(|l| {
				let y = l
					.split("t=(")
					.nth(1)
					.and_then(|t| t.split_whitespace().nth(1))
					.and_then(|y| y.parse::<f32>().ok());
				!y.is_some_and(|y| y > (FLOORS - 1) as f32 * LEVEL + 0.3)
			})
			.collect::<Vec<_>>()
			.join("\n")
			+ "\n"
	};
	if let Err(e) = same(&rods(&got), &rods(want)) {
		panic!("handrails differ from the original: {e}");
	}
}
