//! The yellow rooms as modelled: `assets/models/backrooms_vr` (map.gltf, its light painted
//! into its textures) in place of the generated level 0. `plan.txt`, worked out from the
//! model, has what the game needs to know of it: the grid the wardens walk (`row`), what you
//! bump into (`box`), the ceiling lamps (`lamp`) and the four marked points. Without the files
//! level 0 is generated as it used to be.

use bevy::prelude::*;

use super::{
	build::{InBackrooms, Panel, PanelKind},
	gen::{Maze, H, W}
};
use crate::world::Aabb;

pub const SCENE: &str = "models/backrooms_vr/map.gltf";
/// Its ceiling (metres).
pub const CEIL: f32 = 2.64;
/// Wardens down there: it's a tenth of the size of the maze it replaces.
pub const GUARDS: usize = 3;
/// The model's floor is this far under its zero.
const FLOOR: f32 = -0.12;

#[derive(Clone, Debug)]
pub struct Plan {
	/// Metres a cell.
	pub cell:   f32,
	/// Where the grid's corner is in the model (x, z).
	pub corner: Vec2,
	pub points: [(usize, usize); 4],
	pub open:   Vec<bool>,
	pub boxes:  Vec<Aabb>,
	pub lamps:  Vec<Vec3>
}

pub fn parse(text: &str) -> Option<Plan> {
	let mut p = Plan {
		cell:   0.0,
		corner: Vec2::ZERO,
		points: [(0, 0); 4],
		open:   Vec::new(),
		boxes:  Vec::new(),
		lamps:  Vec::new()
	};
	for line in text.lines() {
		let Some((what, rest)) = line.split_once(' ') else { continue };
		if what == "row" {
			p.open.extend(rest.trim().chars().map(|c| c == '.'));
			continue;
		}
		let n: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
		match (what, n.len()) {
			("cell", 1) => p.cell = n[0],
			("origin", 2) => p.corner = Vec2::new(n[0], n[1]),
			("points", 8) => p.points = std::array::from_fn(|i| (n[i * 2] as usize, n[i * 2 + 1] as usize)),
			("box", 6) => p.boxes.push(Aabb::new(Vec3::new(n[0], n[1], n[2]), Vec3::new(n[3], n[4], n[5]))),
			("lamp", 3) => p.lamps.push(Vec3::new(n[0], n[1], n[2])),
			_ => return None
		}
	}
	let fine = p.open.len() == W * H && p.cell > 0.1 && p.points.iter().all(|(x, y)| *x < W && *y < H && p.open[y * W + x]);
	fine.then_some(p)
}

pub fn load() -> Option<Plan> {
	let dir = crate::photo::assets_dir().join("models/backrooms_vr");
	if !dir.join("map.gltf").exists() {
		return None;
	}
	let plan = parse(&std::fs::read_to_string(dir.join("plan.txt")).ok()?);
	if plan.is_none() {
		warn!("backrooms: backrooms_vr/plan.txt makes no sense; generating the yellow rooms instead");
	}
	plan
}

impl Plan {
	pub fn maze(
		&self,
		seed: u64
	) -> Maze {
		Maze::drawn(&self.open, self.points, seed)
	}

	/// Put the model there, and everything solid in it.
	pub fn build(
		&self,
		commands: &mut Commands,
		colliders: &mut Vec<Aabb>,
		scene: Handle<WorldAsset>,
		origin: Vec3
	) -> Vec<Panel> {
		commands.spawn((
			WorldAssetRoot(scene),
			Transform::from_translation(origin - Vec3::new(self.corner.x, FLOOR, self.corner.y)),
			InBackrooms
		));
		colliders.extend(self.boxes.iter().map(|b| Aabb::new(b.min + origin, b.max + origin)));
		let size = Vec3::new(W as f32, 0.0, H as f32) * self.cell;
		colliders.push(Aabb::new(origin + Vec3::new(-5.0, -3.0, -5.0), origin + size + Vec3::new(5.0, 0.0, 5.0)));
		colliders.push(Aabb::new(
			origin + Vec3::new(-5.0, CEIL, -5.0),
			origin + size + Vec3::new(5.0, CEIL + 2.0, 5.0)
		));
		self.lamps
			.iter()
			.map(|l| Panel {
				pos:  origin + *l,
				kind: PanelKind::Lit
			})
			.collect()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_plan_fits_the_model_and_every_room_can_be_reached() {
		let Some(p) = load() else { return };
		let m = p.maze(1);
		assert!(m.connected());
		assert!(m.floor_count() > 700, "{}", m.floor_count());
		let d = m.distances(m.spawn);
		assert!(m.points().iter().all(|(x, y)| d[y * W + x] != usize::MAX));
		// Nobody is put down inside a wall or a chair.
		for i in (0..W * H).filter(|i| p.open[*i]) {
			let at = Vec3::new(((i % W) as f32 + 0.5) * p.cell, 0.5, ((i / W) as f32 + 0.5) * p.cell);
			assert!(!p.boxes.iter().any(|b| b.contains(at)), "cell {} {}", i % W, i / W);
		}
	}
}
