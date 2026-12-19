//! Turning the maze into geometry: one mesh per material per 10x10-cell chunk (a few
//! hundred draw calls at most, culled by distance), merged row colliders, ceiling
//! panels, and a small pool of real lights that follows you.
//!
//! Built from quads rather than the `Builder`'s boxes: a hidden face would never be
//! seen, and a maze this size would otherwise be tens of thousands of boxes.

use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, prelude::*, mesh::Indices, mesh::PrimitiveTopology, camera::visibility::VisibilityRange};

use super::{
	gen::{Style, Tile, CELL, H, W},
	levels::{self, Kind},
	materials::{self, Looks, CEIL_TILE, FLICKERS, FLOOR_TILE, WALL_TILE},
	Backrooms, Level
};
use crate::{player::Player, textures::hash, world::Aabb};

const CHUNK: usize = 10;
const PILLAR: f32 = 1.0;
const TRIM_H: f32 = 0.14;
/// Chunks further than this (m) are not drawn: the haze has swallowed them anyway.
const DRAW_RANGE: f32 = 80.0;
/// Cubicle partitions and desks.
const PARTITION_H: f32 = 1.5;
const DESK_H: f32 = 0.75;
/// How far the water of the flooded halls stands above the tiles.
const WATER: f32 = 0.12;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PanelKind {
	Lit,
	Dead,
	Flicker(usize)
}

#[derive(Clone, Copy)]
pub struct Panel {
	pub pos:  Vec3,
	pub kind: PanelKind
}

#[derive(Component)]
pub struct InBackrooms;

#[derive(Default)]
struct MeshBuf {
	pos: Vec<[f32; 3]>,
	nor: Vec<[f32; 3]>,
	uv:  Vec<[f32; 2]>,
	tan: Vec<[f32; 4]>,
	idx: Vec<u32>
}

impl MeshBuf {
	/// A quad `o, o+u, o+u+v, o+v` facing `u x v`; texture axes `ax` (U) and `ay` (V).
	fn quad(
		&mut self,
		o: Vec3,
		u: Vec3,
		v: Vec3,
		ax: Vec3,
		ay: Vec3,
		tile: f32
	) {
		let n = u.cross(v).normalize();
		let base = self.pos.len() as u32;
		for p in [o, o + u, o + u + v, o + v] {
			self.pos.push(p.to_array());
			self.nor.push(n.to_array());
			self.uv.push([p.dot(ax) / tile, p.dot(ay) / tile]);
			self.tan.push([ax.x, ax.y, ax.z, 1.0]);
		}
		self.idx
			.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
	}

	/// A box (no underside): four sides and the top.
	fn cuboid(
		&mut self,
		min: Vec3,
		max: Vec3
	) {
		let d = max - min;
		self.quad(
			Vec3::new(max.x, min.y, min.z),
			Vec3::Y * d.y,
			Vec3::Z * d.z,
			Vec3::Z,
			Vec3::NEG_Y,
			1.0
		);
		self.quad(min, Vec3::Z * d.z, Vec3::Y * d.y, Vec3::Z, Vec3::NEG_Y, 1.0);
		self.quad(
			Vec3::new(min.x, min.y, max.z),
			Vec3::X * d.x,
			Vec3::Y * d.y,
			Vec3::X,
			Vec3::NEG_Y,
			1.0
		);
		self.quad(min, Vec3::Y * d.y, Vec3::X * d.x, Vec3::X, Vec3::NEG_Y, 1.0);
		self.quad(
			Vec3::new(min.x, max.y, min.z),
			Vec3::Z * d.z,
			Vec3::X * d.x,
			Vec3::X,
			Vec3::Z,
			1.0
		);
	}

	fn is_empty(&self) -> bool {
		self.idx.is_empty()
	}

	fn mesh(self) -> Mesh {
		Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
			.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
			.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
			.with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tan)
			.with_inserted_indices(Indices::U32(self.idx))
	}
}

/// Region-local position of a cell's corner (x, z in cells).
fn corner(
	x: f32,
	z: f32
) -> Vec3 {
	Vec3::new(x * CELL, 0.0, z * CELL)
}

/// The quad of a wall face on the edge of cell (x, y) toward direction `d`, lifted by `off`.
fn wall_face(
	buf: &mut MeshBuf,
	x: usize,
	y: usize,
	d: (i32, i32),
	h: f32,
	off: f32,
	tile: f32
) {
	let (fx, fy) = (x as f32, y as f32);
	let up = Vec3::Y * h;
	let down = Vec3::NEG_Y;
	match d {
		(1, 0) => buf.quad(
			corner(fx + 1.0, fy) + Vec3::X * off,
			up,
			Vec3::Z * CELL,
			Vec3::Z,
			down,
			tile
		),
		(-1, 0) => buf.quad(corner(fx, fy) - Vec3::X * off, Vec3::Z * CELL, up, Vec3::Z, down, tile),
		(0, 1) => buf.quad(
			corner(fx, fy + 1.0) + Vec3::Z * off,
			Vec3::X * CELL,
			up,
			Vec3::X,
			down,
			tile
		),
		_ => buf.quad(corner(fx, fy) - Vec3::Z * off, up, Vec3::X * CELL, Vec3::X, down, tile)
	}
}

#[derive(Default)]
struct Chunk {
	wall:    MeshBuf,
	trim:    MeshBuf,
	floor:   MeshBuf,
	ceiling: MeshBuf,
	water:   MeshBuf,
	pipe:    MeshBuf,
	block:   MeshBuf,
	desk:    MeshBuf,
	screen:  MeshBuf,
	panels:  [MeshBuf; 2 + FLICKERS]
}

fn panel_kind(
	x: usize,
	y: usize,
	seed: u64,
	mood: &materials::Mood
) -> PanelKind {
	let h = hash(x as i32, y as i32, 5, seed as u32);
	if h < mood.dead {
		PanelKind::Dead
	} else if h < mood.dead + mood.flicker {
		PanelKind::Flicker(((h * 1000.0) as usize) % FLICKERS)
	} else {
		PanelKind::Lit
	}
}

fn panel_slot(k: PanelKind) -> usize {
	match k {
		PanelKind::Lit => 0,
		PanelKind::Dead => 1,
		PanelKind::Flicker(i) => 2 + i
	}
}

/// The level as chunks of quads, plus the panel list. Pushes the colliders too.
pub fn build(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	colliders: &mut Vec<Aabb>,
	lv: &Level,
	looks: &Looks
) -> Vec<Panel> {
	let maze = &lv.maze;
	let (ceil, style) = (lv.ceil(), maze.style);
	let mood = materials::mood(style);
	let chunks_x = W.div_ceil(CHUNK);
	let mut chunks: Vec<Chunk> = (0..chunks_x * H.div_ceil(CHUNK)).map(|_| Chunk::default()).collect();
	let mut panels = Vec::new();
	for y in 0..H {
		for x in 0..W {
			let c = &mut chunks[(y / CHUNK) * chunks_x + x / CHUNK];
			if x % CHUNK == 0 && y % CHUNK == 0 {
				slabs(c, x, y, ceil, style);
			}
			let mid = Vec3::new((x as f32 + 0.5) * CELL, 0.0, (y as f32 + 0.5) * CELL);
			match maze.at(x, y) {
				Tile::Solid => walls_of_solid(c, lv, x, y),
				Tile::Pillar => pillar(c, colliders, lv.origin, mid, ceil),
				Tile::Block => partition(c, colliders, lv.origin, mid),
				Tile::Desk => desk(c, colliders, lv.origin, mid, hash(x as i32, y as i32, 2, 8) < 0.5),
				Tile::Floor => {}
			}
			if maze.at(x, y) == Tile::Floor && (x + y) % mood.every == 0 && !maze.in_safe(x as i32, y as i32) {
				let kind = panel_kind(x, y, maze.seed, &mood);
				ceiling_panel(c, x, y, kind, ceil);
				panels.push(Panel {
					pos: lv.origin + Vec3::new((x as f32 + 0.5) * CELL, ceil - 0.1, (y as f32 + 0.5) * CELL),
					kind
				});
			}
		}
	}
	for c in chunks {
		spawn_chunk(commands, meshes, looks, lv.origin, c);
	}
	solid_colliders(colliders, lv);
	portals(commands, meshes, lv, looks);
	if let Some(c) = maze.safe {
		safe_room(commands, meshes, lv, looks, c);
	}
	panels
}

fn walls_of_solid(
	c: &mut Chunk,
	lv: &Level,
	x: usize,
	y: usize
) {
	let (maze, ceil) = (&lv.maze, lv.ceil());
	for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
		let (nx, ny) = (x as i32 + d.0, y as i32 + d.1);
		if maze.is_floor(nx, ny) {
			wall_face(&mut c.wall, x, y, d, ceil, 0.0, WALL_TILE);
			// The skirting stands proud of the wall: offset, so it never fights with it.
			wall_face(&mut c.trim, x, y, d, TRIM_H, 0.02, 1.0);
			if maze.style == Style::Tunnels {
				pipe_run(c, maze.seed, x, y, d);
			}
		}
	}
}

/// Long pipes along some rows and columns of the tunnel walls (the same on every face of
/// a row, so they run on unbroken).
fn pipe_run(
	c: &mut Chunk,
	seed: u64,
	x: usize,
	y: usize,
	d: (i32, i32)
) {
	let along_x = d.1 != 0;
	let line = if along_x { y } else { x } as i32;
	let h = hash(line, d.0 * 2 + d.1, 12, seed as u32);
	if h > 0.6 {
		return;
	}
	let r = 0.09;
	let height = [0.45, 1.25, 1.8][(h * 100.0) as usize % 3];
	let (fx, fy) = (x as f32 * CELL, y as f32 * CELL);
	let (lo, hi) = match d {
		(1, 0) => (
			Vec3::new(fx + CELL, height - r, fy),
			Vec3::new(fx + CELL + 2.0 * r, height + r, fy + CELL)
		),
		(-1, 0) => (
			Vec3::new(fx - 2.0 * r, height - r, fy),
			Vec3::new(fx, height + r, fy + CELL)
		),
		(0, 1) => (
			Vec3::new(fx, height - r, fy + CELL),
			Vec3::new(fx + CELL, height + r, fy + CELL + 2.0 * r)
		),
		_ => (
			Vec3::new(fx, height - r, fy - 2.0 * r),
			Vec3::new(fx + CELL, height + r, fy)
		)
	};
	c.pipe.cuboid(lo, hi);
}

/// The floor and ceiling of a chunk are one quad each (and the water over the floor).
fn slabs(
	c: &mut Chunk,
	x: usize,
	y: usize,
	ceil: f32,
	style: Style
) {
	let (w, h) = (CHUNK.min(W - x) as f32 * CELL, CHUNK.min(H - y) as f32 * CELL);
	let o = corner(x as f32, y as f32);
	c.floor.quad(o, Vec3::Z * h, Vec3::X * w, Vec3::X, Vec3::Z, FLOOR_TILE);
	c.ceiling.quad(
		o + Vec3::Y * ceil,
		Vec3::X * w,
		Vec3::Z * h,
		Vec3::X,
		Vec3::Z,
		CEIL_TILE
	);
	if style == Style::Pools {
		c.water
			.quad(o + Vec3::Y * WATER, Vec3::Z * h, Vec3::X * w, Vec3::X, Vec3::Z, 3.0);
	}
}

fn pillar(
	c: &mut Chunk,
	colliders: &mut Vec<Aabb>,
	origin: Vec3,
	mid: Vec3,
	ceil: f32
) {
	let h = PILLAR * 0.5;
	let half = Vec3::new(h, 0.0, h);
	c.wall.cuboid(mid - half, mid + half + Vec3::Y * ceil);
	colliders.push(Aabb::new(
		origin + mid + Vec3::new(-h, -0.5, -h),
		origin + mid + Vec3::new(h, ceil, h)
	));
}

/// A cubicle partition: a thin panel along X.
fn partition(
	c: &mut Chunk,
	colliders: &mut Vec<Aabb>,
	origin: Vec3,
	mid: Vec3
) {
	let half = Vec3::new(CELL * 0.5, 0.0, 0.06);
	c.block.cuboid(mid - half, mid + half + Vec3::Y * PARTITION_H);
	colliders.push(Aabb::new(
		origin + mid - half - Vec3::Y * 0.5,
		origin + mid + half + Vec3::Y * PARTITION_H
	));
}

/// A desk with a dead monitor on it, a keyboard-width of clutter.
fn desk(
	c: &mut Chunk,
	colliders: &mut Vec<Aabb>,
	origin: Vec3,
	mid: Vec3,
	left: bool
) {
	let half = Vec3::new(0.8, 0.0, 0.4);
	c.desk.cuboid(mid - half, mid + half + Vec3::Y * DESK_H);
	let mx = if left { -0.35 } else { 0.35 };
	let top = mid + Vec3::new(mx, DESK_H, -0.12);
	c.screen
		.cuboid(top + Vec3::new(-0.26, 0.1, -0.03), top + Vec3::new(0.26, 0.46, 0.03));
	c.screen
		.cuboid(top + Vec3::new(-0.06, 0.0, -0.06), top + Vec3::new(0.06, 0.1, 0.06));
	colliders.push(Aabb::new(
		origin + mid - half - Vec3::Y * 0.5,
		origin + mid + half + Vec3::Y * DESK_H
	));
}

fn ceiling_panel(
	c: &mut Chunk,
	x: usize,
	y: usize,
	kind: PanelKind,
	ceil: f32
) {
	let mid = Vec3::new((x as f32 + 0.5) * CELL, ceil - 0.03, (y as f32 + 0.5) * CELL);
	let along_x = hash(x as i32, y as i32, 9, 3) < 0.5;
	let (a, b) = if along_x { (1.2, 0.6) } else { (0.6, 1.2) };
	c.panels[panel_slot(kind)].quad(
		mid + Vec3::new(-a * 0.5, 0.0, -b * 0.5),
		Vec3::X * a,
		Vec3::Z * b,
		Vec3::X,
		Vec3::Z,
		1.0
	);
}

fn spawn_chunk(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	looks: &Looks,
	origin: Vec3,
	c: Chunk
) {
	let [lit, dead, f0, f1, f2, f3] = c.panels;
	let parts: [(MeshBuf, Handle<StandardMaterial>, bool); 14] = [
		(c.wall, looks.wall.clone(), true),
		(c.trim, looks.trim.clone(), false),
		(c.floor, looks.floor.clone(), false),
		(c.ceiling, looks.ceiling.clone(), false),
		(c.water, looks.water.clone(), false),
		(c.pipe, looks.pipe.clone(), true),
		(c.block, looks.block.clone(), true),
		(c.desk, looks.desk.clone(), true),
		(c.screen, looks.screen.clone(), false),
		(lit, looks.lit.clone(), false),
		(dead, looks.dead.clone(), false),
		(f0, looks.flicker[0].clone(), false),
		(f1, looks.flicker[1].clone(), false),
		(f2, looks.flicker[2].clone(), false)
	];
	let extra = (f3, looks.flicker[3].clone(), false);
	for (buf, mat, casts) in parts.into_iter().chain([extra]) {
		if buf.is_empty() {
			continue;
		}
		let mut e = commands.spawn((
			Mesh3d(meshes.add(buf.mesh())),
			MeshMaterial3d(mat),
			Transform::from_translation(origin),
			InBackrooms,
			VisibilityRange {
				start_margin: 0.0..0.0,
				end_margin:   DRAW_RANGE..DRAW_RANGE,
				use_aabb:     true
			}
		));
		if !casts {
			e.insert(NotShadowCaster);
		}
	}
}

/// Solid cells that touch open floor, merged along rows, plus the floor and ceiling slabs.
fn solid_colliders(
	cols: &mut Vec<Aabb>,
	lv: &Level
) {
	let (maze, origin, ceil) = (&lv.maze, lv.origin, lv.ceil());
	let exposed = |x: usize, y: usize| {
		maze.at(x, y) == Tile::Solid
			&& (-1i32..=1).any(|dy| (-1i32..=1).any(|dx| maze.is_floor(x as i32 + dx, y as i32 + dy)))
	};
	for y in 0..H {
		let mut start = None;
		for x in 0..=W {
			let on = x < W && exposed(x, y);
			match (on, start) {
				(true, None) => start = Some(x),
				(false, Some(s)) => {
					cols.push(Aabb::new(
						origin + Vec3::new(s as f32 * CELL, -0.5, y as f32 * CELL),
						origin + Vec3::new(x as f32 * CELL, ceil + 0.5, (y + 1) as f32 * CELL)
					));
					start = None;
				}
				_ => {}
			}
		}
	}
	let (w, d) = (W as f32 * CELL, H as f32 * CELL);
	cols.push(Aabb::new(
		origin + Vec3::new(-5.0, -3.0, -5.0),
		origin + Vec3::new(w + 5.0, 0.0, d + 5.0)
	));
	cols.push(Aabb::new(
		origin + Vec3::new(-5.0, ceil, -5.0),
		origin + Vec3::new(w + 5.0, ceil + 2.0, d + 5.0)
	));
}

// ---- the ways between levels ------------------------------------------------------

/// The way out: a green sign over the middle of the last room, and a green glow.
#[derive(Component)]
pub struct ExitLight;

/// A box of the given material at a position (centre) with a size.
fn bx(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mat: &Handle<StandardMaterial>,
	pos: Vec3,
	size: Vec3
) {
	commands.spawn((
		Mesh3d(meshes.add(Cuboid::from_size(size))),
		MeshMaterial3d(mat.clone()),
		Transform::from_translation(pos),
		NotShadowCaster,
		InBackrooms
	));
}

/// Where a marker's light sits, its colour and strength.
fn marker_light(kind: Kind) -> (Color, f32) {
	match kind {
		Kind::Exit => (Color::srgb(0.3, 1.0, 0.45), 90_000.0),
		Kind::StairsDown => (Color::srgb(1.0, 0.55, 0.2), 60_000.0),
		Kind::StairsUp => (Color::srgb(0.9, 0.95, 1.0), 60_000.0),
		Kind::Door => (Color::srgb(0.85, 0.95, 1.0), 80_000.0),
		Kind::Crack => (Color::srgb(0.7, 0.85, 1.0), 110_000.0),
		Kind::Ladder => (Color::srgb(1.0, 0.8, 0.4), 40_000.0),
		Kind::Drain => (Color::srgb(0.4, 0.9, 1.0), 70_000.0)
	}
}

/// The modelled rooms have doors of their own for two of the ways on: the one out gets its
/// green light, the one down needs nothing.
pub fn markers(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	lv: &Level,
	looks: &Looks
) {
	portals(commands, meshes, lv, looks);
}

/// Build every transition of a level at its marked point.
fn portals(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	lv: &Level,
	looks: &Looks
) {
	let ceil = lv.ceil();
	for k in levels::links(lv.id) {
		// (Under the school there's only the one way on: up.)
		if lv.plan.is_some() && crate::world::pages() && k.slot != 1 {
			continue;
		}
		let mid = lv.point_pos(k.slot);
		match k.kind {
			_ if lv.plan.is_some() && k.slot == 2 => {}
			Kind::Exit => {
				bx(
					commands,
					meshes,
					&looks.exit,
					mid + Vec3::Y * (ceil - 0.06),
					Vec3::new(1.4, 0.04, 0.5)
				);
			}
			Kind::StairsDown => {
				// A black stairwell mouth in the floor, with a rail and a lamp.
				bx(
					commands,
					meshes,
					&looks.screen,
					mid + Vec3::Y * 0.02,
					Vec3::new(1.8, 0.03, 2.6)
				);
				for i in 0..4 {
					let f = i as f32;
					bx(
						commands,
						meshes,
						&looks.pipe,
						mid + Vec3::new(-0.8 + f * 0.53, 0.5, 1.3),
						Vec3::new(0.06, 1.0, 0.06)
					);
				}
				bx(
					commands,
					meshes,
					&looks.pipe,
					mid + Vec3::new(0.0, 1.0, 1.3),
					Vec3::new(1.8, 0.06, 0.06)
				);
				bx(
					commands,
					meshes,
					&looks.lamp,
					mid + Vec3::Y * (ceil - 0.1),
					Vec3::new(0.5, 0.08, 0.5)
				);
			}
			Kind::StairsUp => {
				for i in 0..5 {
					let f = i as f32;
					bx(
						commands,
						meshes,
						&looks.desk,
						mid + Vec3::new(0.0, 0.2 + f * 0.2, -1.0 + f * 0.4),
						Vec3::new(1.6, 0.4 + f * 0.4, 0.4)
					);
				}
				bx(
					commands,
					meshes,
					&looks.lamp,
					mid + Vec3::Y * (ceil - 0.1),
					Vec3::new(0.5, 0.08, 0.5)
				);
			}
			Kind::Door => {
				// One door in a frame, standing in the open, light leaking round it.
				bx(
					commands,
					meshes,
					&looks.trim,
					mid + Vec3::new(0.0, 1.05, 0.0),
					Vec3::new(1.2, 2.1, 0.1)
				);
				bx(
					commands,
					meshes,
					&looks.glow,
					mid + Vec3::new(0.0, 1.0, 0.07),
					Vec3::new(0.95, 1.95, 0.02)
				);
				bx(
					commands,
					meshes,
					&looks.desk,
					mid + Vec3::new(0.0, 1.0, -0.07),
					Vec3::new(0.9, 2.0, 0.05)
				);
			}
			Kind::Crack => {
				for i in 0..5 {
					let f = i as f32;
					let (dx, ta) = (((f * 2.3).sin() * 0.12), (f * 1.7).sin() * 0.25);
					commands.spawn((
						Mesh3d(meshes.add(Cuboid::new(0.05, 0.62, 0.05))),
						MeshMaterial3d(looks.glow.clone()),
						Transform::from_translation(mid + Vec3::new(dx, 0.35 + f * 0.5, 0.0))
							.with_rotation(Quat::from_rotation_z(ta)),
						NotShadowCaster,
						InBackrooms
					));
				}
			}
			Kind::Ladder => {
				for sx in [-0.25, 0.25] {
					bx(
						commands,
						meshes,
						&looks.pipe,
						mid + Vec3::new(sx, ceil * 0.5, 0.0),
						Vec3::new(0.05, ceil, 0.05)
					);
				}
				for i in 0..8 {
					bx(
						commands,
						meshes,
						&looks.pipe,
						mid + Vec3::new(0.0, 0.3 + i as f32 * (ceil - 0.4) / 8.0, 0.0),
						Vec3::new(0.5, 0.03, 0.03)
					);
				}
			}
			Kind::Drain => {
				bx(
					commands,
					meshes,
					&looks.screen,
					mid + Vec3::Y * 0.03,
					Vec3::new(1.4, 0.03, 1.4)
				);
				for i in 0..5 {
					bx(
						commands,
						meshes,
						&looks.glow,
						mid + Vec3::new(-0.5 + i as f32 * 0.25, 0.05, 0.0),
						Vec3::new(0.04, 0.02, 1.3)
					);
				}
			}
		}
		let (color, intensity) = marker_light(k.kind);
		commands.spawn((
			PointLight {
				color,
				intensity,
				range: 9.0,
				..default()
			},
			Transform::from_translation(mid + Vec3::Y * (ceil - 0.5)),
			ExitLight,
			InBackrooms
		));
	}
}

/// The one lit, quiet room: a lamp, a bench and a radio on a crate.
fn safe_room(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	lv: &Level,
	looks: &Looks,
	c: (usize, usize)
) {
	let mid = lv.cell_pos(c.0, c.1);
	let ceil = lv.ceil();
	bx(
		commands,
		meshes,
		&looks.desk,
		mid + Vec3::new(-1.0, 0.42, 1.5),
		Vec3::new(1.7, 0.07, 0.5)
	);
	for sx in [-1.7, -0.3] {
		bx(
			commands,
			meshes,
			&looks.pipe,
			mid + Vec3::new(sx, 0.2, 1.5),
			Vec3::new(0.06, 0.4, 0.4)
		);
	}
	bx(
		commands,
		meshes,
		&looks.desk,
		mid + Vec3::new(1.5, 0.3, -1.4),
		Vec3::new(0.7, 0.6, 0.6)
	);
	bx(
		commands,
		meshes,
		&looks.block,
		mid + Vec3::new(1.5, 0.72, -1.4),
		Vec3::new(0.4, 0.24, 0.16)
	);
	bx(
		commands,
		meshes,
		&looks.lamp,
		mid + Vec3::new(1.62, 0.74, -1.31),
		Vec3::new(0.08, 0.08, 0.02)
	);
	bx(
		commands,
		meshes,
		&looks.lamp,
		mid + Vec3::Y * (ceil - 0.06),
		Vec3::new(1.2, 0.05, 1.2)
	);
	commands.spawn((
		PointLight {
			color: Color::srgb(1.0, 0.82, 0.5),
			intensity: 320_000.0,
			range: 11.0,
			shadow_maps_enabled: true,
			..default()
		},
		Transform::from_translation(mid + Vec3::Y * (ceil - 0.3)),
		InBackrooms
	));
}

// ---- the light pool ------------------------------------------------------------

/// Lights in the pool: the nearest few panels get a real light, two of them shadowed.
const POOL: usize = 8;
const SHADOWED: usize = 2;
const LIGHT_RANGE: f32 = 26.0;

#[derive(Component)]
pub struct PoolLight(usize);

pub fn spawn_pool(commands: &mut Commands) {
	for i in 0..POOL {
		commands.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.93, 0.7),
				intensity: 0.0,
				range: 18.0,
				..default()
			},
			Transform::from_translation(levels::BASE),
			PoolLight(i),
			InBackrooms
		));
	}
}

/// Move the pool to the panels nearest the player and flicker them with their panels.
pub fn drive_pool(
	time: Res<Time>,
	player: Res<Player>,
	world: Res<Backrooms>,
	mut lights: Query<(&PoolLight, &mut PointLight, &mut Transform)>
) {
	let level = world.at(player.pos);
	let mood = level.map(|l| materials::mood(l.maze.style));
	let mut near: Vec<(f32, &Panel)> = match level {
		Some(l) => l
			.panels
			.iter()
			.filter(|p| p.kind != PanelKind::Dead)
			.map(|p| (p.pos.distance(player.pos), p))
			.filter(|(d, _)| *d < LIGHT_RANGE)
			.collect(),
		None => Vec::new()
	};
	near.sort_by(|a, b| a.0.total_cmp(&b.0));
	for (slot, mut light, mut t) in &mut lights {
		let (Some((d, p)), Some(m)) = (near.get(slot.0), mood) else {
			light.intensity = 0.0;
			light.shadow_maps_enabled = false;
			continue;
		};
		t.translation = p.pos;
		let level = match p.kind {
			PanelKind::Flicker(i) => materials::flicker(time.elapsed_secs(), i),
			_ => 1.0
		};
		// Fades in and out with distance so a swap never pops.
		let fade = ((LIGHT_RANGE - d) / 8.0).clamp(0.0, 1.0);
		light.color = m.light;
		light.range = m.light_range;
		light.intensity = m.light_power * crate::render::darkness::BACKROOMS_PANEL_DIM * level * fade;
		light.shadow_maps_enabled = slot.0 < SHADOWED;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn quad_faces_its_normal() {
		let mut b = MeshBuf::default();
		b.quad(Vec3::ZERO, Vec3::Y, Vec3::Z, Vec3::Z, Vec3::NEG_Y, 1.0);
		assert!(b.nor.iter().all(|n| Vec3::from(*n).dot(Vec3::X) > 0.99));
		assert_eq!(b.idx.len(), 6);
	}

	#[test]
	fn cuboid_faces_point_outward() {
		let mut b = MeshBuf::default();
		let (lo, hi) = (Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 1.0, 2.0));
		b.cuboid(lo, hi);
		let mid = (lo + hi) * 0.5;
		for (p, n) in b.pos.chunks(4).zip(b.nor.chunks(4)) {
			let face = (Vec3::from(p[0]) + Vec3::from(p[2])) * 0.5;
			assert!((face - mid).dot(Vec3::from(n[0])) > 0.0, "face at {face} points inward");
		}
		assert_eq!(b.idx.len(), 30);
	}

	#[test]
	fn colliders_cover_every_wall_that_touches_floor_on_every_level() {
		for id in 0..levels::LEVELS {
			let lv = Level::new(id, 2);
			let maze = &lv.maze;
			let mut cols = Vec::new();
			solid_colliders(&mut cols, &lv);
			for y in 1..H - 1 {
				for x in 1..W - 1 {
					if maze.at(x, y) == Tile::Solid && maze.is_floor(x as i32 + 1, y as i32) {
						let p = lv.origin + Vec3::new((x as f32 + 0.5) * CELL, 1.0, (y as f32 + 0.5) * CELL);
						assert!(
							cols.iter().any(|c| c.contains(p)),
							"level {id}: wall {x},{y} has no collider"
						);
					}
				}
			}
			// Standing at every marked point, nothing overlaps the player.
			for slot in 0..4 {
				let s = lv.point_pos(slot) + Vec3::Y * 0.9;
				assert!(!cols.iter().any(|c| c.contains(s)), "level {id} slot {slot}");
			}
		}
	}

	#[test]
	fn arrival_is_floor_beside_the_marker_and_outside_its_trigger() {
		for id in 0..levels::LEVELS {
			let lv = Level::new(id, 6);
			for slot in 0..4 {
				let a = lv.arrival(slot);
				let (cx, cy) = lv.to_cell(a);
				assert!(lv.maze.is_floor(cx.floor() as i32, cy.floor() as i32));
				assert!(a.distance(lv.point_pos(slot)) > 1.5);
			}
		}
	}

	#[test]
	fn every_style_has_enough_lamps() {
		for style in Style::ALL {
			let m = materials::mood(style);
			assert!(m.every >= 1 && m.dead + m.flicker < 1.0);
		}
	}
}
