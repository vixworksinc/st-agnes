//! The layouts: seeded, deterministic grids for every level of the backrooms. Pure
//! logic (no Bevy), so it is cheap to test and identical on every machine.
//!
//! Five styles share this core:
//! * `Yellow` (level 0): BSP rooms of several kinds (open pillared halls, plain rooms,
//!   hedge-maze warrens, closets) joined sibling-to-sibling (so everything is
//!   connected), then extra loops, long straight corridors and dead ends cut through.
//! * `Garage` (level 1): one huge open hall on a pillar grid, broken up by bay walls
//!   and stair cores.
//! * `Tunnels` (level 2): a drunkard's walk smoothed by a cellular-automaton pass.
//! * `Pools` (level 3): rooms and wide corridors, mostly big pillared halls.
//! * `Offices` (level 4): rooms and corridors filled with cubicle rows, plus one
//!   walled-off safe room.
//!
//! Whatever the style, unreachable pockets are filled in, then four marked points are
//! chosen far apart (the arrival, the exit and two more); `levels` says what is at each.

use std::collections::VecDeque;

use crate::textures::Rng;

/// Grid size in cells and the cell edge in metres.
pub const W: usize = 80;
pub const H: usize = 80;
pub const CELL: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
	Solid,
	Floor,
	/// A free-standing column in an open hall.
	Pillar,
	/// A cubicle partition.
	Block,
	/// A desk with a dead monitor.
	Desk
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
	Yellow,
	Garage,
	Tunnels,
	Pools,
	Offices
}

impl Style {
	pub const ALL: [Style; 5] = [
		Style::Yellow,
		Style::Garage,
		Style::Tunnels,
		Style::Pools,
		Style::Offices
	];

	/// Ceiling height (m).
	pub fn ceil(self) -> f32 {
		match self {
			Style::Yellow => 4.2,
			Style::Garage => 4.8,
			Style::Tunnels => 3.2,
			Style::Pools => 5.2,
			Style::Offices => 3.8
		}
	}

	fn tag(self) -> u64 {
		match self {
			Style::Yellow => 0,
			s => (s as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
		}
	}
}

/// How the BSP styles roll their rooms (fractions of rooms) and cut their corridors.
#[derive(Clone, Copy)]
struct Params {
	hall:   f32,
	warren: f32,
	closet: f32,
	wide:   f32,
	loops:  usize,
	long:   usize,
	dead:   usize
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoomKind {
	Hall,
	Plain,
	Warren,
	Closet
}

#[derive(Clone, Copy, Debug)]
pub struct Room {
	pub x:    usize,
	pub y:    usize,
	pub w:    usize,
	pub h:    usize,
	pub kind: RoomKind
}

impl Room {
	/// A cell that is always floor, used to join the room to the rest.
	pub fn anchor(&self) -> (usize, usize) {
		match self.kind {
			RoomKind::Warren => (self.x + 2 * ((self.w + 1) / 4), self.y + 2 * ((self.h + 1) / 4)),
			_ => (self.x + self.w / 2, self.y + self.h / 2)
		}
	}
}

pub struct Maze {
	pub tiles: Vec<Tile>,
	pub rooms: Vec<Room>,
	/// The marked way on (slot 1).
	pub exit:  (usize, usize),
	/// The default landing (the middle of the map; slot 0).
	pub spawn: (usize, usize),
	/// Two more marked points (slots 2 and 3), far from the others.
	pub extra: [(usize, usize); 2],
	/// The middle of the safe room, if the level has one.
	pub safe:  Option<(usize, usize)>,
	pub seed:  u64,
	pub style: Style,
	par:       Params
}

#[derive(Clone, Copy)]
struct Rect {
	x: usize,
	y: usize,
	w: usize,
	h: usize
}

const MIN_LEAF: usize = 8;
const MAX_LEAF: usize = 18;

impl Maze {
	/// The yellow maze of level 0.
	#[cfg(test)]
	pub fn generate(seed: u64) -> Self {
		Self::generate_style(Style::Yellow, seed)
	}

	pub fn generate_style(
		style: Style,
		seed: u64
	) -> Self {
		let mut rng = Rng::new(seed ^ 0xBAC0_0F5 ^ style.tag());
		let mut m = Maze {
			tiles: vec![Tile::Solid; W * H],
			rooms: Vec::new(),
			exit: (0, 0),
			spawn: (0, 0),
			extra: [(0, 0); 2],
			safe: None,
			seed,
			style,
			par: Params {
				hall:   0.0,
				warren: 0.0,
				closet: 0.0,
				wide:   0.0,
				loops:  0,
				long:   0,
				dead:   0
			}
		};
		match style {
			Style::Yellow => m.bsp(
				&mut rng,
				Params {
					hall:   0.2,
					warren: 0.25,
					closet: 0.1,
					wide:   0.25,
					loops:  4,
					long:   6,
					dead:   30
				}
			),
			Style::Pools => m.bsp(
				&mut rng,
				Params {
					hall:   0.5,
					warren: 0.0,
					closet: 0.05,
					wide:   0.6,
					loops:  6,
					long:   2,
					dead:   4
				}
			),
			Style::Offices => {
				m.bsp(
					&mut rng,
					Params {
						hall:   0.0,
						warren: 0.0,
						closet: 0.08,
						wide:   0.3,
						loops:  5,
						long:   3,
						dead:   6
					}
				);
				m.cubicles();
			}
			Style::Garage => m.garage(&mut rng),
			Style::Tunnels => m.tunnels(&mut rng)
		}
		m.prune();
		m.mark_points();
		if style == Style::Offices {
			m.safe_room(&mut rng);
			m.prune();
		}
		m
	}

	/// One drawn by hand (`real`): which cells are open, and the marked points by slot.
	pub fn drawn(
		open: &[bool],
		points: [(usize, usize); 4],
		seed: u64
	) -> Self {
		Maze {
			tiles: open.iter().map(|o| if *o { Tile::Floor } else { Tile::Solid }).collect(),
			rooms: Vec::new(),
			spawn: points[0],
			exit: points[1],
			extra: [points[2], points[3]],
			safe: None,
			seed,
			style: Style::Yellow,
			par: Params {
				hall:   0.0,
				warren: 0.0,
				closet: 0.0,
				wide:   0.0,
				loops:  0,
				long:   0,
				dead:   0
			}
		}
	}

	/// The four marked points by slot: arrival, exit, two more.
	pub fn point(
		&self,
		slot: usize
	) -> (usize, usize) {
		match slot {
			0 => self.spawn,
			1 => self.exit,
			n => self.extra[(n - 2).min(1)]
		}
	}

	pub fn points(&self) -> [(usize, usize); 4] {
		[self.spawn, self.exit, self.extra[0], self.extra[1]]
	}

	/// Whether a cell is inside the safe room (or its doorway step).
	pub fn in_safe(
		&self,
		x: i32,
		y: i32
	) -> bool {
		self.safe
			.is_some_and(|(sx, sy)| (x - sx as i32).abs() <= 1 && (y - sy as i32).abs() <= 1)
	}

	/// The longest run of floor cells along +X: its first cell and length (for views).
	pub fn longest_run(&self) -> ((usize, usize), usize) {
		let mut best = ((self.spawn.0, self.spawn.1), 0);
		for y in 0..H {
			let mut start = 0;
			for x in 0..=W {
				if x == W || !self.is_floor(x as i32, y as i32) {
					if x - start > best.1 {
						best = ((start, y), x - start);
					}
					start = x + 1;
				}
			}
		}
		best
	}

	/// BSP rooms joined sibling to sibling, loops, long corridors and blind alleys.
	fn bsp(
		&mut self,
		rng: &mut Rng,
		p: Params
	) {
		self.par = p;
		let mut joins = Vec::new();
		self.split(
			rng,
			Rect {
				x: 1,
				y: 1,
				w: W - 2,
				h: H - 2
			},
			&mut joins
		);
		for (a, b) in joins {
			let wide = rng.chance(p.wide);
			self.corridor(rng, self.rooms[a].anchor(), self.rooms[b].anchor(), wide);
		}
		self.extra_loops(rng);
		self.long_corridors(rng);
		self.dead_ends(rng);
		self.pillars();
	}

	/// One big open hall on a pillar grid, cut up by bay walls and stair cores.
	fn garage(
		&mut self,
		rng: &mut Rng
	) {
		self.carve_rect(1, 1, W - 2, H - 2);
		for y in 1..H - 1 {
			for x in 1..W - 1 {
				if x % 3 == 1 && y % 3 == 1 {
					self.tiles[y * W + x] = Tile::Pillar;
				}
			}
		}
		for _ in 0..34 {
			let len = 3 + rng.below(8);
			let (x, y) = (2 + rng.below(W - 4), 2 + rng.below(H - 4));
			let horizontal = rng.chance(0.5);
			for i in 0..len {
				let (cx, cy) = if horizontal { (x + i, y) } else { (x, y + i) };
				self.solid(cx, cy);
			}
		}
		for _ in 0..9 {
			let (w, h) = (3 + rng.below(3), 3 + rng.below(2));
			let (x, y) = (3 + rng.below(W - 10), 3 + rng.below(H - 10));
			for j in y..y + h {
				for i in x..x + w {
					self.solid(i, j);
				}
			}
		}
	}

	/// A drunkard's walk that now and then jumps back to a branch, then a smoothing pass.
	fn tunnels(
		&mut self,
		rng: &mut Rng
	) {
		let mut pos = (W / 2, H / 2);
		let mut dir = (1i32, 0i32);
		let mut floor = vec![pos];
		let dirs = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
		for _ in 0..20_000 {
			if floor.len() >= 1500 {
				break;
			}
			if self.tiles[pos.1 * W + pos.0] != Tile::Floor {
				self.set(pos.0, pos.1);
				floor.push(pos);
			}
			if rng.chance(0.2) {
				dir = dirs[rng.below(4)];
			}
			if rng.chance(0.012) {
				pos = floor[rng.below(floor.len())];
				continue;
			}
			let (nx, ny) = (pos.0 as i32 + dir.0, pos.1 as i32 + dir.1);
			if nx < 3 || ny < 3 || nx > W as i32 - 4 || ny > H as i32 - 4 {
				dir = dirs[rng.below(4)];
			} else {
				pos = (nx as usize, ny as usize);
			}
		}
		// Smooth: fill in nooks (walls with five open neighbours or more).
		let fill: Vec<(usize, usize)> = (3..H - 3)
			.flat_map(|y| (3..W - 3).map(move |x| (x, y)))
			.filter(|(x, y)| {
				self.tiles[y * W + x] == Tile::Solid
					&& (-1i32..=1)
						.flat_map(|dy| (-1i32..=1).map(move |dx| (dx, dy)))
						.filter(|d| *d != (0, 0) && self.is_floor(*x as i32 + d.0, *y as i32 + d.1))
						.count()
						>= 5
			})
			.collect();
		for (x, y) in fill {
			self.set(x, y);
		}
	}

	/// Rows of cubicle partitions and desks in the big plain rooms.
	fn cubicles(&mut self) {
		let anchors: Vec<(usize, usize)> = self.rooms.iter().map(|r| r.anchor()).collect();
		for r in self
			.rooms
			.clone()
			.iter()
			.filter(|r| r.kind == RoomKind::Plain && r.w >= 8 && r.h >= 8)
		{
			for y in r.y + 1..r.y + r.h - 1 {
				for x in r.x + 1..r.x + r.w - 1 {
					let (rx, ry) = (x - r.x, y - r.y);
					let at = (y * W) + x;
					if anchors.contains(&(x, y)) || self.tiles[at] != Tile::Floor {
						continue;
					}
					if ry % 4 == 2 && rx % 3 != 0 {
						self.tiles[at] = Tile::Block;
					} else if ry % 4 == 3 && rx % 3 == 1 {
						self.tiles[at] = Tile::Desk;
					}
				}
			}
		}
	}

	fn solid(
		&mut self,
		x: usize,
		y: usize
	) {
		if x >= 1 && y >= 1 && x < W - 1 && y < H - 1 {
			self.tiles[y * W + x] = Tile::Solid;
		}
	}

	/// Fill in every open pocket that cannot be walked to from the biggest one.
	fn prune(&mut self) {
		let mut comp = vec![usize::MAX; W * H];
		let mut sizes: Vec<usize> = Vec::new();
		for start in 0..W * H {
			if self.tiles[start] != Tile::Floor || comp[start] != usize::MAX {
				continue;
			}
			let id = sizes.len();
			let mut n = 0;
			let mut q = VecDeque::from([(start % W, start / W)]);
			comp[start] = id;
			while let Some((x, y)) = q.pop_front() {
				n += 1;
				for (nx, ny) in neighbours(x, y) {
					if self.tiles[ny * W + nx] == Tile::Floor && comp[ny * W + nx] == usize::MAX {
						comp[ny * W + nx] = id;
						q.push_back((nx, ny));
					}
				}
			}
			sizes.push(n);
		}
		let best = (0..sizes.len()).max_by_key(|i| sizes[*i]).unwrap_or(0);
		for i in 0..W * H {
			if self.tiles[i] == Tile::Floor && comp[i] != best {
				self.tiles[i] = Tile::Solid;
			}
		}
	}

	/// A walled 3x3-cell (9 m) room, far from the marked points, with a corridor to the rest.
	fn safe_room(
		&mut self,
		rng: &mut Rng
	) {
		let far = |m: &Maze, c: (usize, usize)| m.points().iter().all(|p| p.0.abs_diff(c.0) + p.1.abs_diff(c.1) >= 14);
		let mut chosen = None;
		for attempt in 0..400 {
			let (x, y) = (4 + rng.below(W - 11), 4 + rng.below(H - 11));
			let walled =
				attempt > 300 || (y - 1..y + 4).all(|j| (x - 1..x + 4).all(|i| self.tiles[j * W + i] == Tile::Solid));
			if walled && far(self, (x + 1, y + 1)) {
				chosen = Some((x, y));
				break;
			}
		}
		let (x, y) = chosen.unwrap_or((W / 2 - 2, 4));
		let in_room = |i: usize, j: usize| i >= x && i < x + 3 && j >= y && j < y + 3;
		// The closest open cell outside the room.
		let c = (x + 1, y + 1);
		let target = (0..W * H)
			.map(|i| (i % W, i / W))
			.filter(|(i, j)| self.tiles[j * W + i] == Tile::Floor && !in_room(*i, *j))
			.min_by_key(|(i, j)| i.abs_diff(c.0) + j.abs_diff(c.1));
		self.carve_rect(x, y, 3, 3);
		if let Some(t) = target {
			self.line(c, t, 1);
		}
		self.safe = Some(c);
	}

	pub fn at(
		&self,
		x: usize,
		y: usize
	) -> Tile {
		self.tiles[y * W + x]
	}

	pub fn is_floor(
		&self,
		x: i32,
		y: i32
	) -> bool {
		x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H && self.at(x as usize, y as usize) == Tile::Floor
	}

	pub fn floor_count(&self) -> usize {
		self.tiles.iter().filter(|t| **t == Tile::Floor).count()
	}

	/// Walking distance in cells from `from` to every floor cell (usize::MAX if unreachable).
	pub fn distances(
		&self,
		from: (usize, usize)
	) -> Vec<usize> {
		let mut d = vec![usize::MAX; W * H];
		let mut q = VecDeque::from([from]);
		d[from.1 * W + from.0] = 0;
		while let Some((x, y)) = q.pop_front() {
			for (nx, ny) in neighbours(x, y) {
				if self.is_floor(nx as i32, ny as i32) && d[ny * W + nx] == usize::MAX {
					d[ny * W + nx] = d[y * W + x] + 1;
					q.push_back((nx, ny));
				}
			}
		}
		d
	}

	/// Every floor cell can be walked to from the spawn, and the exit too.
	pub fn connected(&self) -> bool {
		let d = self.distances(self.spawn);
		let all = (0..W * H).all(|i| self.tiles[i] != Tile::Floor || d[i] != usize::MAX);
		all && d[self.exit.1 * W + self.exit.0] != usize::MAX
	}

	/// Whether a straight line between two points (in cell units) stays on floor.
	pub fn line_clear(
		&self,
		a: (f32, f32),
		b: (f32, f32)
	) -> bool {
		let (dx, dz) = (b.0 - a.0, b.1 - a.1);
		let steps = ((dx.abs().max(dz.abs())) * 3.0).ceil().max(1.0) as usize;
		(0..=steps).all(|i| {
			let t = i as f32 / steps as f32;
			self.is_floor((a.0 + dx * t).floor() as i32, (a.1 + dz * t).floor() as i32)
		})
	}

	/// The longest straight stretch of one-wide corridor: its first cell, direction and length.
	pub fn longest_corridor(&self) -> ((usize, usize), (i32, i32), usize) {
		let walled = |x: i32, y: i32, d: (i32, i32)| {
			self.is_floor(x, y) && !self.is_floor(x + d.1, y + d.0) && !self.is_floor(x - d.1, y - d.0)
		};
		let mut best = ((0, 0), (1, 0), 0);
		for y in 0..H as i32 {
			for x in 0..W as i32 {
				for d in [(1, 0), (0, 1)] {
					if walled(x - d.0, y - d.1, d) {
						continue;
					}
					let len = (0..).take_while(|i| walled(x + d.0 * i, y + d.1 * i, d)).count();
					if len > best.2 {
						best = ((x as usize, y as usize), d, len);
					}
				}
			}
		}
		best
	}

	/// The biggest open room (a hall if there is one).
	pub fn biggest_room(&self) -> Room {
		let (x, y) = self.spawn;
		let fallback = Room {
			x:    x.saturating_sub(2),
			y:    y.saturating_sub(2),
			w:    5,
			h:    5,
			kind: RoomKind::Plain
		};
		self.rooms
			.iter()
			.filter(|r| r.kind != RoomKind::Warren)
			.max_by_key(|r| r.w * r.h)
			.copied()
			.unwrap_or(fallback)
	}

	fn set(
		&mut self,
		x: usize,
		y: usize
	) {
		if x >= 1 && y >= 1 && x < W - 1 && y < H - 1 {
			self.tiles[y * W + x] = Tile::Floor;
		}
	}

	fn carve_rect(
		&mut self,
		x: usize,
		y: usize,
		w: usize,
		h: usize
	) {
		for j in y..y + h {
			for i in x..x + w {
				self.set(i, j);
			}
		}
	}

	/// Split a rectangle; returns the room indices in it. Sibling groups are joined.
	fn split(
		&mut self,
		rng: &mut Rng,
		r: Rect,
		joins: &mut Vec<(usize, usize)>
	) -> Vec<usize> {
		let too_big = r.w > MAX_LEAF || r.h > MAX_LEAF;
		let can = r.w >= MIN_LEAF * 2 || r.h >= MIN_LEAF * 2;
		if can && (too_big || rng.chance(0.55)) {
			let horizontal = if r.w >= MIN_LEAF * 2 && r.h >= MIN_LEAF * 2 {
				r.h > r.w || (r.h == r.w && rng.chance(0.5))
			} else {
				r.h >= MIN_LEAF * 2
			};
			let (a, b) = if horizontal {
				let cut = MIN_LEAF + rng.below(r.h - MIN_LEAF * 2 + 1);
				(
					Rect { h: cut, ..r },
					Rect {
						y: r.y + cut,
						h: r.h - cut,
						..r
					}
				)
			} else {
				let cut = MIN_LEAF + rng.below(r.w - MIN_LEAF * 2 + 1);
				(
					Rect { w: cut, ..r },
					Rect {
						x: r.x + cut,
						w: r.w - cut,
						..r
					}
				)
			};
			let ra = self.split(rng, a, joins);
			let rb = self.split(rng, b, joins);
			joins.push((ra[rng.below(ra.len())], rb[rng.below(rb.len())]));
			return [ra, rb].concat();
		}
		let id = self.make_room(rng, r);
		vec![id]
	}

	fn make_room(
		&mut self,
		rng: &mut Rng,
		r: Rect
	) -> usize {
		let roll = rng.f();
		let p = self.par;
		let kind = if roll < p.hall && r.w >= 9 && r.h >= 9 {
			RoomKind::Hall
		} else if p.warren > 0.0 && roll < p.hall + p.warren {
			RoomKind::Warren
		} else if roll >= p.hall + p.warren && roll < p.hall + p.warren + p.closet {
			RoomKind::Closet
		} else {
			RoomKind::Plain
		};
		let pad = |rng: &mut Rng, max: usize| 1 + rng.below(max.max(1));
		let room = match kind {
			RoomKind::Hall => Room {
				x: r.x + 1,
				y: r.y + 1,
				w: r.w - 2,
				h: r.h - 2,
				kind
			},
			RoomKind::Warren => Room {
				x: r.x + 1,
				y: r.y + 1,
				w: (r.w - 2) | 1,
				h: (r.h - 2) | 1,
				kind
			},
			RoomKind::Closet => Room {
				x: r.x + 2 + rng.below(r.w - 6),
				y: r.y + 2 + rng.below(r.h - 6),
				w: 3,
				h: 3,
				kind
			},
			RoomKind::Plain => {
				let (px, py) = (pad(rng, 3), pad(rng, 3));
				Room {
					x: r.x + px,
					y: r.y + py,
					w: r.w - px - pad(rng, 2) - 1,
					h: r.h - py - pad(rng, 2) - 1,
					kind
				}
			}
		};
		let room = Room {
			w: room.w.min(W - 2 - room.x),
			h: room.h.min(H - 2 - room.y),
			..room
		};
		match kind {
			RoomKind::Warren => self.carve_warren(rng, room),
			_ => self.carve_rect(room.x, room.y, room.w, room.h)
		}
		self.rooms.push(room);
		self.rooms.len() - 1
	}

	/// Recursive-backtracker maze on every second cell.
	fn carve_warren(
		&mut self,
		rng: &mut Rng,
		r: Room
	) {
		let (nw, nh) = ((r.w + 1) / 2, (r.h + 1) / 2);
		let mut seen = vec![false; nw * nh];
		let mut stack = vec![(nw / 2, nh / 2)];
		seen[(nh / 2) * nw + nw / 2] = true;
		self.set(r.x + 2 * (nw / 2), r.y + 2 * (nh / 2));
		while let Some(&(cx, cy)) = stack.last() {
			let mut opts = Vec::new();
			for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
				let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
				if nx >= 0
					&& ny >= 0
					&& (nx as usize) < nw
					&& (ny as usize) < nh
					&& !seen[ny as usize * nw + nx as usize]
				{
					opts.push((nx as usize, ny as usize));
				}
			}
			if opts.is_empty() {
				stack.pop();
				continue;
			}
			let (nx, ny) = opts[rng.below(opts.len())];
			seen[ny * nw + nx] = true;
			self.set(r.x + 2 * nx, r.y + 2 * ny);
			self.set(r.x + cx + nx, r.y + cy + ny);
			stack.push((nx, ny));
		}
	}

	/// An L-shaped corridor, one or two cells wide.
	fn corridor(
		&mut self,
		rng: &mut Rng,
		a: (usize, usize),
		b: (usize, usize),
		wide: bool
	) {
		let w = if wide { 2 } else { 1 };
		let (cx, cy) = if rng.chance(0.5) { (b.0, a.1) } else { (a.0, b.1) };
		let (cx, cy) = (cx.clamp(1, W - 2), cy.clamp(1, H - 2));
		self.line(a, (cx, cy), w);
		self.line((cx, cy), b, w);
	}

	fn line(
		&mut self,
		a: (usize, usize),
		b: (usize, usize),
		w: usize
	) {
		for x in a.0.min(b.0)..=a.0.max(b.0) {
			self.carve_rect(x, a.1, 1, w);
		}
		for y in a.1.min(b.1)..=a.1.max(b.1) {
			self.carve_rect(b.0, y, w, 1);
		}
	}

	/// Join random pairs of nearby rooms again so there are loops.
	fn extra_loops(
		&mut self,
		rng: &mut Rng
	) {
		for _ in 0..(self.rooms.len() / 3 + self.par.loops) {
			let a = rng.below(self.rooms.len());
			let (ax, ay) = self.rooms[a].anchor();
			let near: Vec<usize> = (0..self.rooms.len())
				.filter(|b| {
					let (bx, by) = self.rooms[*b].anchor();
					*b != a && ax.abs_diff(bx) + ay.abs_diff(by) < 40
				})
				.collect();
			if near.is_empty() {
				continue;
			}
			let b = near[rng.below(near.len())];
			let (to, wide) = (self.rooms[b].anchor(), rng.chance(0.2));
			self.corridor(rng, (ax, ay), to, wide);
		}
	}

	/// A few very long straight corridors that cut across everything.
	fn long_corridors(
		&mut self,
		rng: &mut Rng
	) {
		for _ in 0..self.par.long {
			let len = 28 + rng.below(30);
			let (x, y) = (2 + rng.below(W - 4), 2 + rng.below(H - 4));
			if rng.chance(0.5) {
				self.carve_rect(x.saturating_sub(len / 2).max(1), y, len.min(W - 2), 1);
			} else {
				self.carve_rect(x, y.saturating_sub(len / 2).max(1), 1, len.min(H - 2));
			}
		}
	}

	/// Short blind alleys off existing floor.
	fn dead_ends(
		&mut self,
		rng: &mut Rng
	) {
		for _ in 0..self.par.dead {
			let (x, y) = (2 + rng.below(W - 4), 2 + rng.below(H - 4));
			if !self.is_floor(x as i32, y as i32) {
				continue;
			}
			let (dx, dy) = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)][rng.below(4)];
			let n = 3 + rng.below(6);
			let (mut cx, mut cy) = (x as i32, y as i32);
			for _ in 0..n {
				cx += dx;
				cy += dy;
				if cx < 2 || cy < 2 || cx > W as i32 - 3 || cy > H as i32 - 3 {
					break;
				}
				self.set(cx as usize, cy as usize);
			}
		}
	}

	/// Columns in halls, only where all eight neighbours are open (never blocks a way).
	fn pillars(&mut self) {
		let anchors: Vec<(usize, usize)> = self.rooms.iter().map(|r| r.anchor()).collect();
		for r in self.rooms.clone().iter().filter(|r| r.kind == RoomKind::Hall) {
			for y in r.y..r.y + r.h {
				for x in r.x..r.x + r.w {
					if (x - r.x) % 3 == 1 && (y - r.y) % 3 == 1 && !anchors.contains(&(x, y)) && self.ring_open(x, y) {
						self.tiles[y * W + x] = Tile::Pillar;
					}
				}
			}
		}
	}

	fn ring_open(
		&self,
		x: usize,
		y: usize
	) -> bool {
		(-1i32..=1)
			.flat_map(|dy| (-1i32..=1).map(move |dx| (dx, dy)))
			.filter(|d| *d != (0, 0))
			.all(|(dx, dy)| self.is_floor(x as i32 + dx, y as i32 + dy))
	}

	/// The landing in the middle, then the exit and two more points, each as far as it
	/// can be from the ones before (rooms' anchors if there are rooms, else any floor).
	fn mark_points(&mut self) {
		let mut cands: Vec<(usize, usize)> = self
			.rooms
			.iter()
			.filter(|r| r.kind != RoomKind::Hall)
			.map(|r| r.anchor())
			.filter(|c| self.is_floor(c.0 as i32, c.1 as i32))
			.collect();
		let mid = (W as i32 / 2, H as i32 / 2);
		let all: Vec<(usize, usize)> = (0..W * H)
			.map(|i| (i % W, i / W))
			.filter(|c| self.is_floor(c.0 as i32, c.1 as i32))
			.collect();
		if cands.len() < 4 {
			cands = all.iter().copied().filter(|c| (c.0 + c.1) % 2 == 0).collect();
		}
		let near = |c: &(usize, usize)| (c.0 as i32 - mid.0).abs() + (c.1 as i32 - mid.1).abs();
		self.spawn = cands.iter().copied().min_by_key(near).unwrap_or(all[0]);
		let mut dists = vec![self.distances(self.spawn)];
		let mut pts = vec![self.spawn];
		for _ in 0..3 {
			let score = |c: &(usize, usize)| {
				dists
					.iter()
					.map(|d| match d[c.1 * W + c.0] {
						usize::MAX => 0,
						v => v
					})
					.min()
					.unwrap_or(0)
			};
			let p = cands.iter().copied().max_by_key(score).unwrap_or(self.spawn);
			dists.push(self.distances(p));
			pts.push(p);
		}
		self.exit = pts[1];
		self.extra = [pts[2], pts[3]];
		// Each point is a proper little room of its own.
		for p in pts {
			self.carve_rect(p.0.saturating_sub(1), p.1.saturating_sub(1), 3, 3);
		}
	}
}

pub fn neighbours(
	x: usize,
	y: usize
) -> impl Iterator<Item = (usize, usize)> {
	[(1i32, 0i32), (-1, 0), (0, 1), (0, -1)]
		.into_iter()
		.filter_map(move |(dx, dy)| {
			let (nx, ny) = (x as i32 + dx, y as i32 + dy);
			(nx >= 0 && ny >= 0 && (nx as usize) < W && (ny as usize) < H).then_some((nx as usize, ny as usize))
		})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn connected_for_many_seeds() {
		for seed in 0..40 {
			let m = Maze::generate(seed);
			assert!(m.connected(), "seed {seed} has an unreachable cell");
			assert!(m.is_floor(m.spawn.0 as i32, m.spawn.1 as i32));
			assert!(m.is_floor(m.exit.0 as i32, m.exit.1 as i32));
		}
	}

	#[test]
	fn deterministic_per_seed() {
		let (a, b, c) = (Maze::generate(7), Maze::generate(7), Maze::generate(8));
		assert_eq!(a.tiles, b.tiles);
		assert_eq!((a.exit, a.spawn), (b.exit, b.spawn));
		assert_ne!(a.tiles, c.tiles);
	}

	#[test]
	fn has_variety_and_reasonable_size() {
		let m = Maze::generate(1234);
		let kinds = |k| m.rooms.iter().any(|r| r.kind == k);
		assert!(kinds(RoomKind::Warren) && kinds(RoomKind::Plain));
		assert!(m.floor_count() > W * H / 6, "too empty: {}", m.floor_count());
		assert!(m.floor_count() < W * H * 3 / 4, "too open");
		assert!(m.tiles.iter().any(|t| *t == Tile::Pillar) || !kinds(RoomKind::Hall));
	}

	#[test]
	fn has_a_long_corridor_and_a_big_room() {
		let m = Maze::generate(1234);
		assert!(
			m.longest_corridor().2 >= 10,
			"longest corridor {}",
			m.longest_corridor().2
		);
		assert!(m.biggest_room().w * m.biggest_room().h >= 49);
	}

	#[test]
	fn border_stays_solid() {
		let m = Maze::generate(5);
		for i in 0..W {
			assert_eq!(m.at(i, 0), Tile::Solid);
			assert_eq!(m.at(i, H - 1), Tile::Solid);
		}
		for j in 0..H {
			assert_eq!(m.at(0, j), Tile::Solid);
			assert_eq!(m.at(W - 1, j), Tile::Solid);
		}
	}

	#[test]
	fn exit_is_far_from_spawn() {
		let m = Maze::generate(99);
		let d = m.distances(m.spawn);
		assert!(d[m.exit.1 * W + m.exit.0] > 25);
	}

	#[test]
	fn line_of_sight_blocked_by_walls() {
		let m = Maze::generate(3);
		let (x, y) = m.spawn;
		assert!(m.line_clear((x as f32 + 0.5, y as f32 + 0.5), (x as f32 + 0.6, y as f32 + 0.5)));
		assert!(!m.line_clear((x as f32 + 0.5, y as f32 + 0.5), (0.5, 0.5)));
	}

	#[test]
	fn every_style_connects_entrance_to_exit_and_every_point() {
		for style in Style::ALL {
			for seed in 0..14 {
				let m = Maze::generate_style(style, seed);
				assert!(m.connected(), "{style:?} seed {seed} has an unreachable cell");
				let d = m.distances(m.spawn);
				for (i, p) in m.points().iter().enumerate() {
					assert!(
						m.is_floor(p.0 as i32, p.1 as i32),
						"{style:?} {seed}: point {i} not floor"
					);
					assert_ne!(d[p.1 * W + p.0], usize::MAX, "{style:?} {seed}: point {i} unreachable");
				}
				for i in 0..4 {
					for j in i + 1..4 {
						assert_ne!(
							m.points()[i],
							m.points()[j],
							"{style:?} {seed}: points {i},{j} coincide"
						);
					}
				}
				assert!(d[m.exit.1 * W + m.exit.0] > 20, "{style:?} {seed}: exit too near");
				assert!(
					m.floor_count() > 400,
					"{style:?} {seed}: only {} floor cells",
					m.floor_count()
				);
			}
		}
	}

	#[test]
	fn every_style_is_deterministic_and_seed_dependent() {
		for style in Style::ALL {
			let (a, b, c) = (
				Maze::generate_style(style, 5),
				Maze::generate_style(style, 5),
				Maze::generate_style(style, 6)
			);
			assert_eq!(a.tiles, b.tiles, "{style:?}");
			assert_eq!((a.spawn, a.exit, a.extra, a.safe), (b.spawn, b.exit, b.extra, b.safe));
			assert_ne!(a.tiles, c.tiles, "{style:?}");
		}
		assert_ne!(
			Maze::generate_style(Style::Garage, 5).tiles,
			Maze::generate_style(Style::Tunnels, 5).tiles
		);
	}

	#[test]
	fn styles_have_their_own_character() {
		let count = |m: &Maze, t: Tile| m.tiles.iter().filter(|x| **x == t).count();
		let g = Maze::generate_style(Style::Garage, 3);
		assert!(count(&g, Tile::Pillar) > 100, "garage needs its pillar grid");
		assert!(g.floor_count() > W * H / 2, "garage should be open");
		let t = Maze::generate_style(Style::Tunnels, 3);
		assert!(t.floor_count() < W * H / 3 && count(&t, Tile::Pillar) == 0);
		let o = Maze::generate_style(Style::Offices, 3);
		assert!(
			count(&o, Tile::Block) > 10 && count(&o, Tile::Desk) > 5,
			"offices need cubicles"
		);
		let p = Maze::generate_style(Style::Pools, 3);
		assert!(p.rooms.iter().any(|r| r.kind == RoomKind::Hall));
		assert!(!p.rooms.iter().any(|r| r.kind == RoomKind::Warren));
	}

	#[test]
	fn only_the_offices_have_a_safe_room_and_it_is_walled_and_reachable() {
		for seed in 0..10 {
			for style in Style::ALL {
				let m = Maze::generate_style(style, seed);
				assert_eq!(m.safe.is_some(), style == Style::Offices, "{style:?} {seed}");
			}
			let m = Maze::generate_style(Style::Offices, seed);
			let (sx, sy) = m.safe.unwrap();
			let d = m.distances(m.spawn);
			assert_ne!(d[sy * W + sx], usize::MAX, "safe room cut off (seed {seed})");
			assert!(m.is_floor(sx as i32, sy as i32));
			assert!(m.points().iter().all(|p| !m.in_safe(p.0 as i32, p.1 as i32)));
		}
	}

	#[test]
	fn longest_run_is_clear_floor() {
		for style in Style::ALL {
			let m = Maze::generate_style(style, 8);
			let ((x, y), n) = m.longest_run();
			assert!(n >= 5, "{style:?} run {n}");
			assert!((0..n).all(|i| m.is_floor((x + i) as i32, y as i32)));
		}
	}
}
