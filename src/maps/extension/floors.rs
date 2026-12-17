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

/// Each room (and so each stretch of wall) gets its own surface.
fn room_wall_of(
	kit: &Kit,
	k: usize,
	x: f32,
	z: f32
) -> Mat {
	let wall_for = |seed: u32| {
		kit.walls[(tex::hash(seed as i32, 3, 7, 99) * kit.walls.len() as f32) as usize % kit.walls.len()].clone()
	};
	wall_for((k as u32) * 31 + ((x - WX0) / 20.0) as u32 * 5 + (z > 0.0) as u32 * 2 + if x > X0 { 17 } else { 0 })
}

/// Floor slabs of this storey and, on top, the roof and parapet.
pub(super) fn floor_slabs(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	f: &Floor
) {
	let Floor { k, y0, ground, .. } = *f;
	let (ox0, ox1, oz0, oz1) = (X0 - T, X1 + T, Z0 - T, Z1 + T);
	let wx = WX0 - T;
	// Floor of this storey (the hall's ground slab and its first upper slab are built by abandoned.rs).
	if ground {
		// With the way down to the basement cut through it at the corridor's west end.
		b.wall(Vec3::new(wx, -1.0, oz0), Vec3::new(STAIR_HOLE, 0.0, oz1), &kit.floor);
		b.wall(
			Vec3::new(STAIR_HOLE, -1.0, oz0),
			Vec3::new(STAIR_TOP, 0.0, -CORR + PART),
			&kit.floor
		);
		b.wall(
			Vec3::new(STAIR_HOLE, -1.0, CORR - PART),
			Vec3::new(STAIR_TOP, 0.0, oz1),
			&kit.floor
		);
		b.wall(Vec3::new(STAIR_TOP, -1.0, oz0), Vec3::new(ox0, 0.0, oz1), &kit.floor);
	} else {
		let stair_hole = Some((SX0, Z0, SX1, STRIP));
		slab(b, (wx, ox0), (oz0, SH_Z0), (y0 - ROOF, y0), stair_hole, &kit.floor);
		slab(
			b,
			(wx, ox0),
			(SH_Z0, oz1),
			(y0 - ROOF, y0),
			Some((SH_X0, SH_Z0, SH_X1, SH_Z1)),
			&kit.floor
		);
		if k >= 2 {
			// Hall block: the collapse narrows as it goes up.
			let s = ((k - 1) as f32 * 0.3).min(1.2);
			slab(
				b,
				(ox0, ox1),
				(oz0, oz1),
				(y0 - ROOF, y0),
				Some((-3.5 + s, 1.0 + s, 1.0 - s, 4.5 - s)),
				&kit.floor
			);
			rim_teeth(
				b,
				kit,
				rng,
				Vec2::new(-3.5 + s, 1.0 + s),
				Vec2::new(1.0 - s, 4.5 - s),
				y0 - ROOF / 2.0
			);
		}
	}
	if k == FLOORS - 1 {
		// Roof.
		let top = FLOORS as f32 * LEVEL;
		slab(b, (wx, ox0), (oz0, oz1), (top - ROOF, top), None, &kit.raw);
		let s = 1.2;
		slab(
			b,
			(ox0, ox1),
			(oz0, oz1),
			(top - ROOF, top),
			Some((-3.5 + s, 1.0 + s, 1.0 - s, 4.5 - s)),
			&kit.raw
		);
		rim_teeth(
			b,
			kit,
			rng,
			Vec2::new(-3.5 + s, 1.0 + s),
			Vec2::new(1.0 - s, 4.5 - s),
			top - ROOF / 2.0
		);
		// Parapet.
		for (min, max) in [
			(Vec3::new(wx, top, oz0), Vec3::new(ox1, top + 0.9, oz0 + 0.25)),
			(Vec3::new(wx, top, oz1 - 0.25), Vec3::new(ox1, top + 0.9, oz1)),
			(Vec3::new(wx, top, oz0), Vec3::new(wx + 0.25, top + 0.9, oz1)),
			(Vec3::new(ox1 - 0.25, top, oz0), Vec3::new(ox1, top + 0.9, oz1))
		] {
			b.wall(min, max, &kit.raw);
		}
	}
}

/// The wing's outer walls with their window holes: (south holes, north holes, west holes).
pub(super) fn wing_outer_walls(
	b: &mut Builder,
	kit: &Kit,
	f: &Floor
) -> (
	Vec<(f32, f32, f32, f32)>,
	Vec<(f32, f32, f32, f32)>,
	Vec<(f32, f32, f32, f32)>
) {
	let Floor {
		k,
		y0,
		y1,
		ground,
		sill,
		head,
		..
	} = *f;
	let (ox0, _, oz0, oz1) = (X0 - T, X1 + T, Z0 - T, Z1 + T);
	let wx = WX0 - T;
	let room_wall = |x: f32, z: f32| room_wall_of(kit, k, x, z);
	// Window centres along the long facades.
	let wing_windows: Vec<f32> = (0..10).map(|i| -50.0 + i as f32 * 4.0).collect();
	let win_half = 1.0;
	let mut wing_south: Vec<(f32, f32, f32, f32)> = wing_windows
		.iter()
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
	let inner_n = |u: f32| room_wall(u, -1.0);
	let inner_s = |u: f32| room_wall(u, 1.0);
	holed_wall(b, true, wx, ox0, (Z1, oz1), y0, y1, &wing_south, &|_| {
		kit.facade.clone()
	});
	holed_wall(b, true, wx, ox0, (Z1 - 0.02, Z1), y0, y1, &wing_south, &inner_s);
	holed_wall(b, true, wx, ox0, (oz0, Z0), y0, y1, &wing_north, &|_| {
		kit.facade.clone()
	});
	holed_wall(b, true, wx, ox0, (Z0, Z0 + 0.02), y0, y1, &wing_north, &inner_n);
	let west: Vec<(f32, f32, f32, f32)> = [-5.0, 0.0, 5.0]
		.iter()
		.map(|c| (c - win_half, c + win_half, sill, head))
		.collect();
	holed_wall(b, false, oz0, oz1, (wx, WX0), y0, y1, &west, &|_| kit.facade.clone());
	(wing_south, wing_north, west)
}

/// The hall block above the ground floor: outer walls, windows, columns and its dressing.
pub(super) fn hall_block(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext,
	f: &Floor
) {
	let Floor {
		k,
		y0,
		y1,
		ground,
		sill,
		head
	} = *f;
	let (ox0, ox1, oz0, oz1) = (X0 - T, X1 + T, Z0 - T, Z1 + T);
	let room_wall = |x: f32, z: f32| room_wall_of(kit, k, x, z);
	let hall_windows: Vec<f32> = (0..6).map(|i| -10.0 + i as f32 * 4.0).collect();
	let win_half = 1.0;
	if !ground {
		let hw: Vec<(f32, f32, f32, f32)> = hall_windows
			.iter()
			.map(|c| (c - win_half, c + win_half, sill, head))
			.collect();
		let hall_wall = room_wall(0.0, 0.0);
		holed_wall(b, true, ox0, ox1, (Z1, oz1), y0, y1, &hw, &|_| kit.facade.clone());
		holed_wall(b, true, X0, X1, (Z1 - 0.02, Z1), y0, y1, &hw, &|_| hall_wall.clone());
		holed_wall(b, true, ox0, ox1, (oz0, Z0), y0, y1, &hw, &|_| kit.facade.clone());
		holed_wall(b, true, X0, X1, (Z0, Z0 + 0.02), y0, y1, &hw, &|_| hall_wall.clone());
		let ew: Vec<(f32, f32, f32, f32)> = [-6.0, -2.0, 2.0, 6.0]
			.iter()
			.map(|c| (c - win_half, c + win_half, sill, head))
			.collect();
		holed_wall(b, false, oz0, oz1, (X1, ox1), y0, y1, &ew, &|_| kit.facade.clone());
		holed_wall(b, false, Z0, Z1, (X1 - 0.02, X1), y0, y1, &ew, &|_| hall_wall.clone());
		// Wall between the wing and the hall block, with a doorway on the corridor line.
		// On the first floor, also the lift's forced landing doors.
		let mut openings = vec![(-CORR, CORR, 0.0, DOOR_H)];
		openings.push((SH_DOOR.0, SH_DOOR.1, 0.0, 2.2));
		if k >= 2 {
			shut_lift_doors(b, kit, y0);
		}
		holed_wall(b, false, oz0, oz1, (ox0, X0), y0, y1, &openings, &|_| hall_wall.clone());
		for (c, wall) in [(&hw, Z1), (&hw, Z0)] {
			for h in c.iter() {
				window_fill(b, kit, rng, true, (h.0, h.1), wall, y0 + h.2, y0 + h.3, false);
			}
		}
		for h in &ew {
			window_fill(b, kit, rng, false, (h.0, h.1), X1, y0 + h.2, y0 + h.3, false);
		}
		// Columns.
		for cx in [-6.0f32, 6.0] {
			for cz in [-3.0f32, 5.5] {
				b.wall(
					Vec3::new(cx - 0.25, y0, cz - 0.25),
					Vec3::new(cx + 0.25, y1, cz + 0.25),
					&kit.raw
				);
			}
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
				// The chained front doors.
				let door = Aabb::new(Vec3::new(h.0, y0, oz0), Vec3::new(h.1, y0 + h.3, Z0));
				b.colliders.push(door);
				for (i, x) in [h.0 + 0.6, h.1 - 0.6].iter().enumerate() {
					b.piece(
						Vec3::new(*x, y0 + 1.4, oz0 + 0.1),
						Vec3::new(1.15, 2.8, 0.06),
						Quat::from_rotation_y(0.02 * i as f32),
						&kit.rust,
						Vec3::new(*x, 0.0, 0.0)
					);
				}
				b.rod(
					Vec3::new(h.0 + 0.9, y0 + 1.2, oz0 - 0.05),
					Vec3::new(h.1 - 0.9, y0 + 1.0, oz0 - 0.05),
					0.012,
					&kit.metal
				);
				b.rod(
					Vec3::new(h.0 + 0.9, y0 + 1.0, oz0 - 0.05),
					Vec3::new(h.1 - 0.9, y0 + 1.25, oz0 - 0.05),
					0.012,
					&kit.metal
				);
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

/// Corridor walls with their doors, vents, the lift shaft walls and the room dividers.
pub(super) fn wing_partitions(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	ext: &mut Ext,
	f: &Floor
) {
	let Floor { k, y0, y1, .. } = *f;
	let room_wall = |x: f32, z: f32| room_wall_of(kit, k, x, z);
	let door = |c: f32, w: f32| (c - w / 2.0, c + w / 2.0, 0.0, DOOR_H);
	// Corridor walls with doors into each room (and the stairwell).
	let vent_hole = |side: f32| -> Vec<(f32, f32, f32, f32)> {
		vent_spots(k)
			.iter()
			.filter(|v| v.1 == side)
			.map(|v| (v.0 - VENT_W, v.0 + VENT_W, 0.0, VENT_H))
			.collect()
	};
	let mut north_doors = vec![door(-42.0, 1.4), door(-25.0, 1.4), door(SMID, 1.6)];
	north_doors.extend(vent_hole(-1.0));
	holed_wall(
		b,
		true,
		WX0,
		X0 - T,
		(-CORR - PART, -CORR + PART),
		y0,
		y1,
		&north_doors,
		&|u| room_wall(u, -1.0)
	);
	let mut south_doors = vec![door(-42.0, 1.4), door(-22.0, 1.4)];
	south_doors.extend(vent_hole(1.0));
	for &(vx, side) in vent_spots(k) {
		ext.vents.push(vent(b, kit, rng, vx, side, y0));
	}
	holed_wall(
		b,
		true,
		WX0,
		X0 - T,
		(CORR - PART, CORR + PART),
		y0,
		y1,
		&south_doors,
		&|u| room_wall(u, 1.0)
	);
	// Shaft walls, through the slab to the next floor.
	b.wall(
		Vec3::new(SH_X0 - 0.2, y0, SH_Z0),
		Vec3::new(SH_X0, y0 + LEVEL, SH_Z1 + 0.2),
		&kit.raw
	);
	b.wall(
		Vec3::new(SH_X0 - 0.2, y0, SH_Z1),
		Vec3::new(SH_X1, y0 + LEVEL, SH_Z1 + 0.2),
		&kit.raw
	);
	if k == 0 {
		elevator(b, kit, rng);
		buried_stairs(b, kit, rng);
	}
	if k == 1 {
		landing_doors(b, kit, y0);
	}
	// Room dividers.
	holed_wall(
		b,
		false,
		Z0,
		-CORR - PART,
		(-32.0 - PART, -32.0 + PART),
		y0,
		y1,
		&[],
		&|_| room_wall(-33.0, -1.0)
	);
	holed_wall(
		b,
		false,
		CORR + PART,
		Z1,
		(-32.0 - PART, -32.0 + PART),
		y0,
		y1,
		&[],
		&|_| room_wall(-33.0, 1.0)
	);
	holed_wall(
		b,
		false,
		Z0,
		-CORR - PART,
		(SX0 - PART, SX0 + PART),
		y0,
		y1,
		&[],
		&|_| kit.raw.clone()
	);
}

/// The switchback stairs up to the next floor, and the guard's route up them.
pub(super) fn stairs_up(
	b: &mut Builder,
	kit: &Kit,
	ext: &mut Ext,
	f: &Floor,
	stair_nodes: &mut Vec<(usize, usize, usize)>
) {
	let Floor { k, y0, .. } = *f;
	if k + 1 < FLOORS {
		let steps = 12;
		let rise = LEVEL / 2.0 / steps as f32;
		let run = (STRIP - FLIGHT_END) / steps as f32;
		// A switchback: up the west half to a half landing, back up the east half.
		// Each step is a tread on a sloping concrete waist, open underneath, so the
		// flight above leaves full headroom over the one below.
		let waist = 0.24;
		let flights = k > 0;
		for i in 0..if flights { steps } else { 0 } {
			let top_a = y0 + rise * (i + 1) as f32;
			let za = STRIP - run * (i + 1) as f32;
			b.wall(
				Vec3::new(SX0 + PART, (top_a - rise - waist).max(y0), za),
				Vec3::new(SMID - 0.1, top_a, za + run),
				&kit.raw
			);
			let top_b = y0 + LEVEL / 2.0 + rise * (i + 1) as f32;
			let zb = FLIGHT_END + run * i as f32;
			b.wall(
				Vec3::new(SMID + 0.1, top_b - rise - waist, zb),
				Vec3::new(SX1, top_b, zb + run),
				&kit.raw
			);
		}
		if flights {
			// Half landing: a slab across the north end.
			b.wall(
				Vec3::new(SX0 + PART, y0 + LEVEL / 2.0 - 0.25, Z0),
				Vec3::new(SX1, y0 + LEVEL / 2.0, FLIGHT_END),
				&kit.raw
			);
			// Steel handrails either side of the spine wall, and along the outer walls.
			let rail = |b: &mut Builder, x: f32, y_a: f32, z_a: f32, y_b: f32, z_b: f32| {
				b.rod(
					Vec3::new(x, y_a + 0.92, z_a),
					Vec3::new(x, y_b + 0.92, z_b),
					0.022,
					&kit.metal
				);
				for t in [0.0, 0.5, 1.0] {
					let y = y_a + (y_b - y_a) * t;
					let z = z_a + (z_b - z_a) * t;
					b.rod(Vec3::new(x, y, z), Vec3::new(x, y + 0.92, z), 0.014, &kit.metal);
				}
			};
			rail(b, SMID - 0.16, y0, STRIP, y0 + LEVEL / 2.0, FLIGHT_END);
			rail(b, SMID + 0.16, y0 + LEVEL / 2.0, FLIGHT_END, y0 + LEVEL, STRIP);
			rail(b, SX0 + PART + 0.08, y0, STRIP, y0 + LEVEL / 2.0, FLIGHT_END);
			rail(b, SX1 - 0.08, y0 + LEVEL / 2.0, FLIGHT_END, y0 + LEVEL, STRIP);
			// A painted floor number on the landing wall.
			b.deco(
				Cuboid::new(0.5, 0.7, 0.02).into(),
				&kit.rust.handle,
				Transform::from_xyz(SMID, y0 + LEVEL / 2.0 + 1.5, Z0 + 0.02)
			);
		}
		// The spine wall between the two flights.
		b.wall(
			Vec3::new(SMID - 0.1, y0, FLIGHT_END),
			Vec3::new(SMID + 0.1, y0 + LEVEL - ROOF, STRIP),
			&kit.raw
		);
		// Guard route up the stairs.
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
	if !ground {
		hall_duct(b, kit, y1);
	} else {
		aircons(b, kit);
	}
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
		let pts = [
			(-10.5, 0.0),
			(-8.0, -4.0),
			(-1.0, -5.5),
			(4.0, -4.0),
			(8.5, 0.0),
			(8.0, 6.2),
			(-1.0, 6.4),
			(-8.0, 5.5)
		];
		let ids: Vec<usize> = pts.iter().map(|(x, z)| ext.node(Vec3::new(*x, y0, *z))).collect();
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
