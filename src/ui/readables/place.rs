//! Where the readables lie. `plan` is pure and seeded: given the catalogue, the
//! rooms and a view of the world's colliders it returns where each item goes, the
//! same for everyone who uses the same seed (co-op). Items go on floors, desk tops
//! and shelves found among the colliders, and pinned to walls found by casting a
//! ray at the room's edge. Nothing here highlights anything.

use bevy::prelude::*;

use super::{
	catalogue::{valid_tag, Catalogue, Surface},
	image_gen::{seed_of, Rnd}
};
use crate::world::Aabb;

/// What the planner needs to know about the world (the colliders, in the game).
pub trait World {
	/// Whether a box hits anything solid.
	fn blocked(
		&self,
		probe: &Aabb
	) -> bool;
	/// Tops of table-like solids inside `area` (a box you could set a paper on).
	fn desk_tops(
		&self,
		area: &Aabb,
		floor_y: f32
	) -> Vec<Aabb>;
	/// Distance along a ray to the nearest solid, within `max`.
	fn ray(
		&self,
		origin: Vec3,
		dir: Vec3,
		max: f32
	) -> Option<f32>;
}

impl World for [Aabb] {
	fn blocked(
		&self,
		probe: &Aabb
	) -> bool {
		self.iter().any(|c| c.intersects(probe))
	}

	fn desk_tops(
		&self,
		area: &Aabb,
		floor_y: f32
	) -> Vec<Aabb> {
		self.iter()
			.filter(|c| {
				let top = c.max.y - floor_y;
				let (sx, sz) = (c.max.x - c.min.x, c.max.z - c.min.z);
				(0.55..1.15).contains(&top)
					&& c.max.y - c.min.y > 0.4
					&& sx > 0.35
					&& sz > 0.35
					&& sx < 3.2
					&& sz < 3.2
					&& c.min.x > area.min.x - 0.01
					&& c.max.x < area.max.x + 0.01
					&& c.min.z > area.min.z - 0.01
					&& c.max.z < area.max.z + 0.01
					&& c.min.y < floor_y + 0.6
			})
			.cloned()
			.collect()
	}

	fn ray(
		&self,
		origin: Vec3,
		dir: Vec3,
		max: f32
	) -> Option<f32> {
		self.iter()
			.filter_map(|c| c.ray(origin, dir))
			.filter(|d| *d <= max)
			.min_by(|a, b| a.total_cmp(b))
	}
}

/// A named area outside the building: (tag, where).
pub const OUTSIDE: &[(&str, [f32; 6])] = &[
	// min x, min z, max x, max z, floor y, height
	("outside:carpark", [-43.0, -33.0, 23.0, -10.0, 0.0, 3.0]),
	("outside:shed", [-23.0, 25.2, -21.0, 26.8, 0.0, 2.4]),
	("outside:front", [-8.0, -14.0, 8.0, -9.4, 0.0, 3.0])
];

/// Where one item goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
	/// Index in the catalogue.
	pub index:   usize,
	pub pos:     Vec3,
	/// Yaw about Y (flat items) or the heading of the wall's normal (pinned items).
	pub yaw:     f32,
	/// Resolved: Floor, Desk or Wall.
	pub surface: Surface,
	pub room:    String,
	/// The floor of the room it is in.
	pub floor_y: f32
}

impl Placement {
	/// The wall's outward normal for a pinned item.
	pub fn normal(&self) -> Vec3 {
		Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
	}
}

/// A room as the planner sees it.
#[derive(Clone, Debug)]
pub struct Room {
	pub name:    String,
	pub area:    Aabb,
	pub floor_y: f32
}

/// The name without its " (floor 2)" or " (basement)" suffix.
pub fn base_name(name: &str) -> &str {
	name.split(" (").next().unwrap_or(name)
}

pub fn floor_of(
	name: &str,
	area: &Aabb
) -> f32 {
	if name.ends_with("(basement)") {
		area.min.y + 0.5
	} else if (-1.05..=-0.95).contains(&area.min.y) {
		0.0
	} else {
		area.min.y + 0.5
	}
}

/// The rooms of the game's `RoomList`, plus the grounds.
pub fn rooms_from(list: &[(String, Aabb)]) -> Vec<Room> {
	let mut rooms: Vec<Room> = list
		.iter()
		.filter(|(n, _)| !n.is_empty() && n != "Roof collapse")
		.map(|(n, a)| Room {
			name:    n.clone(),
			area:    *a,
			floor_y: floor_of(n, a)
		})
		.collect();
	for (tag, [x0, z0, x1, z1, y, h]) in OUTSIDE {
		rooms.push(Room {
			name:    (*tag).into(),
			area:    Aabb::new(Vec3::new(*x0, *y - 0.5, *z0), Vec3::new(*x1, *y + *h, *z1)),
			floor_y: *y
		});
	}
	rooms
}

/// Which rooms an item may be in.
fn candidates<'a>(
	tags: &[String],
	rooms: &'a [Room]
) -> Vec<&'a Room> {
	let mut out: Vec<&Room> = Vec::new();
	for t in tags {
		for r in rooms {
			let outside = r.name.starts_with("outside:");
			let hit = match t.as_str() {
				"any" => !outside,
				"upper" => !outside && r.floor_y > 2.0,
				"ground" => !outside && (-0.5..2.0).contains(&r.floor_y),
				"basement" => r.name.ends_with("(basement)"),
				t if t.starts_with("outside:") => r.name == t,
				t => base_name(&r.name) == t
			};
			if hit && !out.iter().any(|o| o.name == r.name && o.area.min == r.area.min) {
				out.push(r);
			}
		}
	}
	out
}

fn rand_in(
	a: &Aabb,
	rnd: &mut Rnd,
	margin: f32
) -> Vec2 {
	let (mx, mz) = (
		margin.min((a.max.x - a.min.x) * 0.4),
		margin.min((a.max.z - a.min.z) * 0.4)
	);
	Vec2::new(
		rnd.range(a.min.x + mx, a.max.x - mx),
		rnd.range(a.min.z + mz, a.max.z - mz)
	)
}

fn floor_spot(
	w: &(impl World + ?Sized),
	room: &Room,
	rnd: &mut Rnd
) -> Option<Vec3> {
	for _ in 0..40 {
		let p = rand_in(&room.area, rnd, 0.7);
		let probe = Aabb::new(
			Vec3::new(p.x - 0.22, room.floor_y + 0.03, p.y - 0.22),
			Vec3::new(p.x + 0.22, room.floor_y + 0.2, p.y + 0.22)
		);
		if !w.blocked(&probe) {
			return Some(Vec3::new(p.x, room.floor_y + 0.012, p.y));
		}
	}
	None
}

fn desk_spot(
	w: &(impl World + ?Sized),
	room: &Room,
	rnd: &mut Rnd,
	taken: &[Vec3]
) -> Option<Vec3> {
	let tops = w.desk_tops(&room.area, room.floor_y);
	if tops.is_empty() {
		return None;
	}
	for _ in 0..30 {
		let t = &tops[(rnd.f() * tops.len() as f32) as usize % tops.len()];
		let p = Vec2::new(
			rnd.range(t.min.x + 0.12, (t.max.x - 0.12).max(t.min.x + 0.13)),
			rnd.range(t.min.z + 0.12, (t.max.z - 0.12).max(t.min.z + 0.13))
		);
		let at = Vec3::new(p.x, t.max.y + 0.006, p.y);
		if taken
			.iter()
			.all(|o| (o.x - at.x).abs() > 0.3 || (o.z - at.z).abs() > 0.3 || (o.y - at.y).abs() > 0.2)
		{
			return Some(at);
		}
	}
	None
}

fn wall_spot(
	w: &(impl World + ?Sized),
	room: &Room,
	rnd: &mut Rnd
) -> Option<(Vec3, f32)> {
	for _ in 0..60 {
		let p = rand_in(&room.area, rnd, 0.8);
		let y = room.floor_y + rnd.range(1.25, 1.75);
		let o = Vec3::new(p.x, y, p.y);
		// Not inside something.
		if w.blocked(&Aabb::from_center_size(o, Vec3::splat(0.1))) {
			continue;
		}
		let dirs = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];
		let start = (rnd.f() * 4.0) as usize % 4;
		for k in 0..4 {
			let d = dirs[(start + k) % 4];
			let Some(dist) = w.ray(o, d, 4.0) else { continue };
			if dist < 0.6 {
				continue;
			}
			let hit = o + d * (dist - 0.012);
			// Must still be in the room's box, and have room to hang (no solid between).
			if !room.area.contains(Vec3::new(hit.x, o.y, hit.z)) && dist > 3.0 {
				continue;
			}
			// The normal faces into the room: opposite the ray.
			let n = -d;
			return Some((hit, n.x.atan2(n.z)));
		}
	}
	None
}

/// Place every item of the main map. `world` is the colliders; `seed` is shared.
pub fn plan(
	cat: &Catalogue,
	rooms: &[Room],
	world: &(impl World + ?Sized),
	seed: u64
) -> Vec<Placement> {
	let mut out: Vec<Placement> = Vec::new();
	let mut load: std::collections::HashMap<(String, i32), u32> = Default::default();
	for (index, r) in cat.items.iter().enumerate() {
		if r.backrooms_level().is_some() {
			continue;
		}
		let mut rnd = Rnd::new(seed ^ seed_of(&r.id));
		let mut cands = candidates(&r.at, rooms);
		if cands.is_empty() {
			cands = candidates(&["any".to_string()], rooms);
		}
		if cands.is_empty() {
			continue;
		}
		// Least-used room first (spread them out), then at random among ties.
		let key = |room: &Room| (room.name.clone(), (room.area.min.y * 10.0) as i32);
		let least = cands
			.iter()
			.map(|c| load.get(&key(c)).copied().unwrap_or(0))
			.min()
			.unwrap_or(0);
		let pool: Vec<&Room> = cands
			.iter()
			.copied()
			.filter(|c| load.get(&key(c)).copied().unwrap_or(0) == least)
			.collect();
		let mut order: Vec<&Room> = Vec::new();
		let mut rest = pool.clone();
		while !rest.is_empty() {
			let i = (rnd.f() * rest.len() as f32) as usize % rest.len();
			order.push(rest.swap_remove(i));
		}
		order.extend(
			cands
				.iter()
				.copied()
				.filter(|c| !pool.iter().any(|p| std::ptr::eq(*p, *c)))
		);
		let taken: Vec<Vec3> = out.iter().map(|p| p.pos).collect();
		'rooms: for room in order {
			let want = match r.surface {
				Surface::Any => {
					if rnd.f() < 0.45 {
						Surface::Desk
					} else {
						Surface::Floor
					}
				}
				s => s
			};
			let tries: &[Surface] = match want {
				Surface::Wall => &[Surface::Wall, Surface::Desk, Surface::Floor],
				Surface::Desk => &[Surface::Desk, Surface::Floor],
				_ => &[Surface::Floor, Surface::Desk]
			};
			for s in tries {
				let got = match s {
					Surface::Wall => wall_spot(world, room, &mut rnd).map(|(p, yaw)| (p, yaw, Surface::Wall)),
					Surface::Desk => desk_spot(world, room, &mut rnd, &taken)
						.map(|p| (p, rnd.range(0.0, std::f32::consts::TAU), Surface::Desk)),
					_ => floor_spot(world, room, &mut rnd)
						.filter(|p| {
							taken.iter().all(|o| {
								(o.x - p.x).abs() > 0.35 || (o.z - p.z).abs() > 0.35 || (o.y - p.y).abs() > 0.3
							})
						})
						.map(|p| (p, rnd.range(0.0, std::f32::consts::TAU), Surface::Floor))
				};
				if let Some((pos, yaw, surface)) = got {
					*load.entry(key(room)).or_insert(0) += 1;
					out.push(Placement {
						index,
						pos,
						yaw,
						surface,
						room: room.name.clone(),
						floor_y: room.floor_y
					});
					break 'rooms;
				}
			}
		}
	}
	out
}

/// Place the backrooms items of level `level` on its floor cells (`cells` are the
/// cell centres on the floor, in the order the maze lists them).
pub fn plan_backrooms(
	cat: &Catalogue,
	level: usize,
	cells: &[Vec3],
	seed: u64
) -> Vec<Placement> {
	let mut out = Vec::new();
	if cells.is_empty() {
		return out;
	}
	let mut used: Vec<usize> = Vec::new();
	for (index, r) in cat.items.iter().enumerate() {
		if !r
			.at
			.iter()
			.any(|t| t.strip_prefix("backrooms:").and_then(|n| n.parse::<usize>().ok()) == Some(level))
		{
			continue;
		}
		let mut rnd = Rnd::new(seed ^ seed_of(&r.id) ^ (level as u64 + 1) * 0x9d);
		let mut pick = (rnd.f() * cells.len() as f32) as usize % cells.len();
		for _ in 0..cells.len().min(64) {
			if !used.contains(&pick) {
				break;
			}
			pick = (pick + 17) % cells.len();
		}
		used.push(pick);
		let c = cells[pick];
		out.push(Placement {
			index,
			pos: Vec3::new(c.x + rnd.range(-0.9, 0.9), c.y + 0.012, c.z + rnd.range(-0.9, 0.9)),
			yaw: rnd.range(0.0, std::f32::consts::TAU),
			surface: Surface::Floor,
			room: format!("backrooms:{level}"),
			floor_y: c.y
		});
	}
	out
}

pub fn known_tag(t: &str) -> bool {
	valid_tag(t)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ui::readables::catalogue::{self, Readable};

	/// A flat 20x20 room with a desk and a wall of solids around it.
	struct Fake(Vec<Aabb>);
	impl World for Fake {
		fn blocked(
			&self,
			p: &Aabb
		) -> bool {
			self.0.as_slice().blocked(p)
		}
		fn desk_tops(
			&self,
			a: &Aabb,
			f: f32
		) -> Vec<Aabb> {
			self.0.as_slice().desk_tops(a, f)
		}
		fn ray(
			&self,
			o: Vec3,
			d: Vec3,
			m: f32
		) -> Option<f32> {
			self.0.as_slice().ray(o, d, m)
		}
	}

	fn world() -> (Fake, Vec<Room>) {
		let mut s = Vec::new();
		// Walls.
		for (a, b) in [
			(Vec3::new(-10.0, 0.0, -10.5), Vec3::new(10.0, 3.0, -10.0)),
			(Vec3::new(-10.0, 0.0, 10.0), Vec3::new(10.0, 3.0, 10.5)),
			(Vec3::new(-10.5, 0.0, -10.0), Vec3::new(-10.0, 3.0, 10.0)),
			(Vec3::new(10.0, 0.0, -10.0), Vec3::new(10.5, 3.0, 10.0))
		] {
			s.push(Aabb::new(a, b));
		}
		// A desk.
		s.push(Aabb::new(Vec3::new(2.0, 0.0, 2.0), Vec3::new(3.5, 0.8, 3.0)));
		let rooms = vec![
			Room {
				name:    "Ward C (floor 2)".into(),
				area:    Aabb::new(Vec3::new(-10.0, -0.5, -10.0), Vec3::new(10.0, 3.0, 10.0)),
				floor_y: 0.0
			},
			Room {
				name:    "Pharmacy (floor 1)".into(),
				area:    Aabb::new(Vec3::new(-10.0, -0.5, -10.0), Vec3::new(10.0, 3.0, 10.0)),
				floor_y: 0.0
			},
		];
		(Fake(s), rooms)
	}

	fn cat() -> Catalogue {
		let mk = |id: &str, at: &str, surface: Surface| Readable {
			id: id.into(),
			kind: catalogue::Kind::Note,
			title: "t".into(),
			pages: vec![catalogue::Page {
				text: "x".into(),
				..Default::default()
			}],
			at: vec![at.into()],
			surface,
			glow: false,
			clue: None,
			thought: None
		};
		Catalogue {
			items: vec![
				mk("a", "Ward C", Surface::Wall),
				mk("b", "Ward C", Surface::Desk),
				mk("c", "Pharmacy", Surface::Floor),
				mk("d", "any", Surface::Any),
				mk("e", "Nowhere", Surface::Floor),
			]
		}
	}

	#[test]
	fn same_seed_same_plan_and_other_seeds_differ() {
		let (w, rooms) = world();
		let c = cat();
		let a = plan(&c, &rooms, &w, 7);
		let b = plan(&c, &rooms, &w, 7);
		assert_eq!(a, b);
		assert!(a.len() >= 4);
		assert_ne!(a, plan(&c, &rooms, &w, 8));
	}

	#[test]
	fn items_go_where_they_say() {
		let (w, rooms) = world();
		let p = plan(&cat(), &rooms, &w, 3);
		assert_eq!(base_name(&p[0].room), "Ward C");
		assert_eq!(p[0].surface, Surface::Wall);
		// Pinned flush against one of the walls, facing in.
		let n = p[0].normal();
		assert!((n.x.abs() + n.z.abs() - 1.0).abs() < 1e-3);
		let near_wall = (p[0].pos.x.abs() - 10.0).abs() < 0.05 || (p[0].pos.z.abs() - 10.0).abs() < 0.05;
		assert!(near_wall, "{:?}", p[0].pos);
		// The desk item sits on the desk top.
		assert_eq!(p[1].surface, Surface::Desk);
		assert!((p[1].pos.y - 0.806).abs() < 1e-3);
		assert!((2.0..=3.5).contains(&p[1].pos.x) && (2.0..=3.0).contains(&p[1].pos.z));
		assert_eq!(base_name(&p[2].room), "Pharmacy");
	}

	#[test]
	fn floor_items_never_sit_inside_solids() {
		let (w, rooms) = world();
		for seed in 0..20 {
			for p in plan(&cat(), &rooms, &w, seed) {
				if p.surface == Surface::Floor {
					let probe = Aabb::from_center_size(p.pos + Vec3::Y * 0.1, Vec3::new(0.4, 0.14, 0.4));
					assert!(!w.blocked(&probe), "seed {seed}: {:?}", p.pos);
				}
			}
		}
	}

	#[test]
	fn unknown_rooms_fall_back_to_any() {
		let (w, rooms) = world();
		let p = plan(&cat(), &rooms, &w, 1);
		assert!(p.iter().any(|p| p.index == 4));
	}

	#[test]
	fn backrooms_items_land_on_cells_deterministically() {
		let mut c = cat();
		c.items[0].at = vec!["backrooms:2".into()];
		c.items[1].at = vec!["backrooms:2".into()];
		let cells: Vec<Vec3> = (0..30).map(|i| Vec3::new(i as f32 * 3.0, 0.0, 5.0)).collect();
		let a = plan_backrooms(&c, 2, &cells, 9);
		assert_eq!(a, plan_backrooms(&c, 2, &cells, 9));
		assert_eq!(a.len(), 2);
		assert!(plan_backrooms(&c, 1, &cells, 9).is_empty());
		assert_ne!(a[0].pos, a[1].pos);
	}

	#[test]
	fn floors_are_found_from_room_boxes() {
		let a = Aabb::new(Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, 4.0, 1.0));
		assert_eq!(floor_of("Entrance", &a), 0.0);
		let b = Aabb::new(Vec3::new(0.0, 4.45, 0.0), Vec3::new(1.0, 9.0, 1.0));
		assert!((floor_of("Ward B (floor 1)", &b) - 4.95).abs() < 1e-4);
	}
}
