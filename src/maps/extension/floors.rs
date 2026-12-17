//! The building one storey at a time: each function builds one part of floor `k`
//! (slabs, outer walls, windows, partitions, stairs, rooms, guard route).

use super::*;

/// Which storey is being built, and its heights.
#[derive(Clone, Copy)]
pub(super) struct Floor {
	pub k:      usize,
	pub y0:     f32,
	pub y1:     f32,
	pub ground: bool,
	pub sill:   f32,
	pub head:   f32
}

impl Floor {
	pub fn new(k: usize) -> Self {
		let y0 = k as f32 * LEVEL;
		let y1 = (k + 1) as f32 * LEVEL - ROOF;
		let ground = k == 0;
		let (sill, head) = if ground { (0.95, 3.3) } else { (1.0, 3.4) };
		Floor {
			k,
			y0,
			y1,
			ground,
			sill,
			head
		}
	}
}

/// The wing's window openings on this storey, (from, to, sill, head) along the wall:
/// (south wall, north wall, west wall). The wall boxes round them are data
/// (`assets/maps/extension/facades.ron`); keep the two in step.
pub(super) fn wing_window_holes(
	f: &Floor
) -> (
	Vec<(f32, f32, f32, f32)>,
	Vec<(f32, f32, f32, f32)>,
	Vec<(f32, f32, f32, f32)>
) {
	let Floor { ground, sill, head, .. } = *f;
	let win_half = 1.0;
	// Window centres along the long facades.
	let mut wing_south: Vec<(f32, f32, f32, f32)> = (0..10)
		.map(|i| -50.0 + i as f32 * 4.0)
		.map(|c| (c - win_half, c + win_half, sill, head))
		.collect();
	let mut wing_north = wing_south.clone();
	if ground {
		// The wing's own front doors, chained shut.
		wing_north.retain(|h| !(h.0 < -38.0 && h.1 > -42.0));
		wing_north.push((-41.2, -38.8, 0.0, 2.8));
		wing_south.sort_by(|a, b| a.0.total_cmp(&b.0));
	}
	// No windows into the stairwell: solid wall the whole way up.
	wing_north.retain(|h| h.1 < SX0 || h.0 > SX1);
	let west: Vec<(f32, f32, f32, f32)> = [-5.0f32, 0.0, 5.0]
		.iter()
		.map(|c| (c - win_half, c + win_half, sill, head))
		.collect();
	(wing_south, wing_north, west)
}

/// The hall block's window openings on floor `k`: (south and north, east).
pub(super) fn hall_window_holes(f: &Floor) -> (Vec<(f32, f32, f32, f32)>, Vec<(f32, f32, f32, f32)>) {
	let hw = (0..6)
		.map(|i| -10.0 + i as f32 * 4.0)
		.map(|c| (c - 1.0, c + 1.0, f.sill, f.head))
		.collect();
	let ew = [-6.0f32, -2.0, 2.0, 6.0]
		.iter()
		.map(|c| (c - 1.0, c + 1.0, f.sill, f.head))
		.collect();
	(hw, ew)
}

/// The hall block above the ground floor: windows, lift doors and its dressing.
pub(super) fn hall_block(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext,
	f: &Floor
) {
	let Floor { k, y0, y1, ground, .. } = *f;
	let (ox0, ox1, oz0, oz1) = (X0 - T, X1 + T, Z0 - T, Z1 + T);
	let _ = (ox0, ox1, oz0, oz1);
	if !ground {
		let (hw, ew) = hall_window_holes(f);
		if k >= 2 {
			shut_lift_doors(b, kit, ext, y0);
		}
		for (c, wall) in [(&hw, Z1), (&hw, Z0)] {
			for h in c.iter() {
				window_fill(b, kit, rng, true, (h.0, h.1), wall, y0 + h.2, y0 + h.3, false);
			}
		}
		for h in &ew {
			window_fill(b, kit, rng, false, (h.0, h.1), X1, y0 + h.2, y0 + h.3, false);
		}
		let name = ROOM_NAMES[k][0];
		let area = Aabb::new(Vec3::new(X0, y0 - 0.5, Z0), Vec3::new(X1, y1, Z1));
		ext.rooms.push((format!("{name} (floor {})", k + 1), area));
		dress_room(b, kit, rng, area, name, 0.0, true);
		ext.dust.push(Aabb::new(Vec3::new(X0, y0, Z0), Vec3::new(X1, y1, Z1)));
	}
}

/// Window fillings: glass, boards, or nothing. Ground-floor glass is breakable.
pub(super) fn window_fillings(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext,
	f: &Floor,
	wing_south: &[(f32, f32, f32, f32)],
	wing_north: &[(f32, f32, f32, f32)],
	west: &[(f32, f32, f32, f32)]
) {
	let Floor { y0, ground, .. } = *f;
	let (_, _, oz0, oz1) = (X0 - T, X1 + T, Z0 - T, Z1 + T);
	for (holes, wall_z) in [(wing_south, Z1), (wing_north, Z0)] {
		for h in holes.iter() {
			if h.2 < 0.01 {
				// The chained front doors: data, `assets/maps/extension/front_doors.ron`.
				continue;
			}
			if ground {
				let bounds = Aabb::new(
					Vec3::new(h.0, y0 + h.2, if wall_z > 0.0 { Z1 } else { oz0 }),
					Vec3::new(h.1, y0 + h.3, if wall_z > 0.0 { oz1 } else { Z0 })
				);
				let col = b.colliders.len();
				b.colliders.push(bounds);
				let z = if wall_z > 0.0 { oz1 - 0.06 } else { oz0 + 0.06 };
				let glass = b
					.commands
					.spawn((
						Mesh3d(b.meshes.add(Cuboid::new(h.1 - h.0, h.3 - h.2, 0.008))),
						MeshMaterial3d(kit.pane.clone()),
						Transform::from_xyz((h.0 + h.1) * 0.5, y0 + (h.2 + h.3) * 0.5, z),
						NotShadowCaster
					))
					.id();
				ext.panes.push((glass, col, bounds));
			} else {
				window_fill(b, kit, rng, true, (h.0, h.1), wall_z, y0 + h.2, y0 + h.3, false);
			}
		}
	}
	for h in west {
		window_fill(b, kit, rng, false, (h.0, h.1), WX0, y0 + h.2, y0 + h.3, ground);
	}
}

/// What the corridor walls, lift shaft and stairwell leave to Rust: the vents in the corridor
/// walls (their openings are data), the lift on the ground floor and the lift's landing doors.
/// The walls, dividers, stairs and handrails are `assets/maps/extension/floor_*.ron`.
pub(super) fn wing_partitions(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext,
	f: &Floor
) {
	let Floor { k, y0, .. } = *f;
	for &(vx, side) in vent_spots(k) {
		ext.vents.push(vent(b, kit, rng, vx, side, y0));
	}
	if k == 0 {
		elevator(b, kit, rng, ext);
		buried_stairs(b, kit, rng);
	}
	if k == 1 {
		landing_doors(b, kit, ext, y0);
	}
}

/// The guard's route up the stairs (the stairs themselves are data, `stairwell.ron`).
pub(super) fn stairs_up(
	ext: &mut Ext,
	f: &Floor,
	stair_nodes: &mut Vec<(usize, usize, usize)>
) {
	let Floor { k, y0, .. } = *f;
	if k + 1 < FLOORS {
		let bottom = ext.node(Vec3::new(SMID - 1.4, y0, STRIP + 0.4));
		let mid_a = ext.node(Vec3::new(SMID - 1.4, y0 + LEVEL / 2.0, (Z0 + FLIGHT_END) * 0.5));
		let mid_b = ext.node(Vec3::new(SMID + 1.4, y0 + LEVEL / 2.0, (Z0 + FLIGHT_END) * 0.5));
		let top = ext.node(Vec3::new(SMID + 1.4, y0 + LEVEL, STRIP + 0.4));
		if k > 0 {
			ext.link(bottom, mid_a);
			ext.link(mid_a, mid_b);
			ext.link(mid_b, top);
		}
		stair_nodes.push((k, bottom, top));
	}
}

/// The wing's four rooms, the corridor and its guard nodes, signs and services. Returns the corridor's east end node.
pub(super) fn wing_rooms(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext,
	f: &Floor,
	ground_west: &mut usize,
	corridor_ends: &mut Vec<(usize, usize, usize)>
) -> usize {
	let Floor { k, y0, y1, ground, .. } = *f;
	let wing_rooms = [
		(1, Vec3::new(WX0, y0, Z0), Vec3::new(-32.0, y1, -CORR), -42.0),
		(2, Vec3::new(-32.0, y0, Z0), Vec3::new(SX0, y1, -CORR), -25.0),
		(3, Vec3::new(WX0, y0, CORR), Vec3::new(-32.0, y1, Z1), -42.0),
		(4, Vec3::new(-32.0, y0, CORR), Vec3::new(X0 - T, y1, Z1), -22.0)
	];
	// (On the ground floor the west end is the stairs down: the corridor stops at their head.)
	let west_end = if ground { STAIR_TOP + 0.4 } else { -49.0 };
	let mut corridor: Vec<usize> = [west_end, -42.0, -32.0, -25.0, -22.0, SMID, -13.2]
		.iter()
		.map(|x| ext.node(Vec3::new(*x, y0, 0.0)))
		.collect();
	corridor.sort_by(|a, b| ext.nodes[*a].x.total_cmp(&ext.nodes[*b].x));
	for w in corridor.windows(2) {
		ext.link(w[0], w[1]);
	}
	let corridor_at = |ext: &Ext, x: f32| {
		*corridor
			.iter()
			.min_by(|a, b| (ext.nodes[**a].x - x).abs().total_cmp(&(ext.nodes[**b].x - x).abs()))
			.unwrap()
	};
	for (idx, min, max, door_x) in wing_rooms {
		let area = Aabb::new(min - Vec3::Y * 0.5, max);
		ext.rooms
			.push((format!("{} (floor {})", ROOM_NAMES[k][idx], k + 1), area));
		if !(k == 2 && idx == 2) {
			dress_room(b, kit, rng, area, ROOM_NAMES[k][idx], door_x, false);
		}
		ext.dust.push(Aabb::new(min, max));
		let inside_z = if min.z > 0.0 { 4.6 } else { -4.6 };
		let at_door = corridor_at(ext, door_x);
		let inner = ext.node(Vec3::new(door_x, y0, inside_z));
		let far = ext.node(Vec3::new(
			((min.x + max.x) * 0.5 + door_x) * 0.5 + 3.0,
			y0,
			inside_z * 1.2
		));
		ext.link(at_door, inner);
		ext.link(inner, far);
	}
	signage(b, kit, ext, k, y0, y1);
	if ground {
		*ground_west = corridor_at(ext, STAIR_TOP + 0.4);
	}
	let stair_door = corridor_at(ext, SMID);
	corridor_ends.push((k, stair_door, corridor[corridor.len() - 1]));
	ext.dust
		.push(Aabb::new(Vec3::new(WX0, y0, -CORR), Vec3::new(X0, y1, CORR)));
	corridor_services(b, kit, rng, y0, y1);
	corridor[corridor.len() - 1]
}

/// Hall block above the ground floor: a ring of nodes around the collapse; the ground floor just links the corridor.
pub(super) fn hall_ring(
	ext: &mut Ext,
	f: &Floor,
	corridor_end: usize
) {
	let Floor { y0, ground, .. } = *f;
	if !ground {
		let ids: Vec<usize> = HALL_RING.iter().map(|(x, z)| ext.node(Vec3::new(*x, y0, *z))).collect();
		for i in 0..ids.len() {
			ext.link(ids[i], ids[(i + 1) % ids.len()]);
		}
		let end = corridor_end;
		ext.link(end, ids[0]);
	} else {
		ext.hall_link = corridor_end;
	}
}

/// The signs on floor `k`: a plaque by every door, STAIRS over the stairwell
/// door (and the floor number inside it), a directory board at the east end, and
/// direction signs hung from the corridor ceiling.
pub(super) fn signage(
	b: &mut Builder,
	kit: &Kit,
	ext: &mut Ext,
	k: usize,
	y0: f32,
	y1: f32
) {
	let wall = CORR - PART - 0.022;
	for (idx, x, side) in DOORS {
		let mut s = Sign::new(
			&[&room_no(k, idx), ROOM_NAMES[k][idx]],
			Vec3::ZERO,
			Vec3::Z * -side,
			0.05,
			Style::Blue
		);
		s.at = Vec3::new(x + 0.85 + s.size().x * 0.5, y0 + 1.6, side * wall);
		ext.signs.push(s);
	}
	ext.signs.push(Sign::new(
		&["Stairs"],
		Vec3::new(SMID, y0 + 2.95, -wall),
		Vec3::Z,
		0.09,
		Style::Green
	));
	if k > 0 {
		ext.signs.push(Sign::new(
			&[&floor_name(k)],
			Vec3::new(SMID, y0 + 2.9, -(CORR + PART + 0.022)),
			Vec3::NEG_Z,
			0.14,
			Style::Green
		));
	}
	// The directory, on the wall between the stairwell door and the hall.
	let mut lines: Vec<String> = vec![format!("{} - {}", floor_name(k), DEPARTMENTS[k]), String::new()];
	lines.extend((1..5).map(|idx| format!("{}  {}", room_no(k, idx), ROOM_NAMES[k][idx])));
	if k == 0 {
		lines.push("B01  Morgue".into());
		lines.push("B02  Boiler room".into());
	}
	let refs: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
	ext.signs
		.push(Sign::new(&refs, Vec3::new(-13.35, y0 + 1.6, -wall), Vec3::Z, 0.036, Style::Blue).left());

	// Hanging direction signs: each face lists what's ahead of you (or right beside you).
	let mut places: Vec<(f32, f32, String)> = DOORS
		.iter()
		.map(|(idx, x, side)| (*x, *side, format!("{} {}", room_no(k, *idx), ROOM_NAMES[k][*idx])))
		.collect();
	places.push((SMID, -1.0, "Stairs".into()));
	places.push((-11.0, 0.0, HALLS[k].into()));
	if k == 0 {
		places.push((STAIR_TOP, 0.0, "Basement - Morgue".into()));
	}
	for xs in [-35.0f32, -19.5] {
		let face = |west: bool| -> Vec<String> {
			let mut ahead: Vec<&(f32, f32, String)> = places
				.iter()
				.filter(|p| if west { p.0 < xs } else { p.0 > xs })
				.collect();
			ahead.sort_by(|a, b| (a.0 - xs).abs().total_cmp(&(b.0 - xs).abs()));
			ahead
				.iter()
				.map(|(x, side, name)| {
					// Looking west your right hand is north; looking east, south.
					let right = if west { *side < 0.0 } else { *side > 0.0 };
					let arrow = if *side != 0.0 && (x - xs).abs() < 3.5 {
						if right {
							'>'
						} else {
							'<'
						}
					} else if name.starts_with("Basement") {
						'_'
					} else {
						'^'
					};
					format!("{arrow} {name}")
				})
				.collect()
		};
		let (w, e) = (face(true), face(false));
		let cols = w.iter().chain(e.iter()).map(|l| l.chars().count()).max().unwrap_or(4);
		let rows = w.len().max(e.len());
		let mut size = Vec2::ZERO;
		let (yc, zc) = (y0 + 2.85, -0.25);
		for (lines, dir) in [(w, 1.0f32), (e, -1.0)] {
			// Both faces padded to the same size, so they back onto each other.
			let mut padded = lines.clone();
			padded.resize(rows, String::new());
			let refs: Vec<&str> = padded.iter().map(|s| s.as_str()).collect();
			let s = Sign::new(
				&refs,
				Vec3::new(xs + dir * 0.02, yc, zc),
				Vec3::X * dir,
				0.07,
				Style::Blue
			)
			.left()
			.cols(cols);
			size = s.size();
			ext.signs.push(s);
		}
		for dz in [-1.0f32, 1.0] {
			let z = zc + dz * (size.x * 0.5 - 0.12);
			b.rod(
				Vec3::new(xs, yc + size.y * 0.5, z),
				Vec3::new(xs, y1, z),
				0.008,
				&kit.metal
			);
		}
	}
	if k == 0 {
		// Over the head of the stairs down.
		let s = Sign::new(
			&["_ Basement", "B01 Morgue", "B02 Boiler room"],
			Vec3::new(STAIR_TOP - 0.3, y0 + 2.9, -0.25),
			Vec3::X,
			0.08,
			Style::Green
		)
		.left();
		let size = s.size();
		ext.signs.push(s);
		for dz in [-1.0f32, 1.0] {
			let z = -0.25 + dz * (size.x * 0.5 - 0.12);
			b.rod(
				Vec3::new(STAIR_TOP - 0.31, y0 + 2.9 + size.y * 0.5, z),
				Vec3::new(STAIR_TOP - 0.31, y1, z),
				0.008,
				&kit.metal
			);
		}
	}
}
