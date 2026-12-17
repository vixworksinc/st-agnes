//! The drop ceiling: tiles, rails, fallen tiles, fixtures, ducts and cables.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{
	effects::Floating,
	logic::{
		grid_counts, in_collapse, COLLAPSE, COLLAPSE_R, DROP, FIXTURES, FLOOD_FLOOR, FLOOD_WATER, TD, TW, X0, X1, Z0,
		Z1
	},
	materials::Scene
};
use crate::{
	textures::{self as tex, Rng},
	world::Builder
};

/// The drop ceiling: tiles, missing, sagging or hanging. Returns the spots where tiles fell.
pub(super) fn ceiling_tiles(
	b: &mut Builder,
	mut rng: &mut Rng,
	scene: &Scene
) -> Vec<(f32, f32)> {
	let Scene { tile_ms, tile_mesh, .. } = scene;
	let fixtures = FIXTURES;
	let tw = TW;
	let td = TD;
	let (nx, nz) = grid_counts();
	// ========================================================================
	// Drop ceiling
	// ========================================================================
	let damage = |x: f32, z: f32, rng: &mut Rng| -> f32 {
		let d = Vec2::new(x, z).distance(COLLAPSE);
		let collapse = 1.0 - (d / (COLLAPSE_R * 1.9)).min(1.0);
		let room = if x > 5.0 && z < -1.0 {
			0.5
		} else if x < -6.0 && z < -2.0 {
			0.35
		} else {
			0.12
		};
		collapse * 1.2 + room + tex::fbm2(x / 48.0 + 0.5, z / 48.0 + 0.5, 4, 3, 5) * 0.35 + rng.f() * 0.35
	};
	let mut fallen_tiles = Vec::new();
	for ix in 0..nx {
		for iz in 0..nz {
			let cx = X0 + (ix as f32 + 0.5) * tw;
			let cz = (Z0 + (iz as f32 + 0.5) * td).min(Z1 - td / 2.0);
			if in_collapse(cx, cz) {
				continue;
			}
			if fixtures
				.iter()
				.any(|f| (f.x - cx).abs() < 0.3 && (f.y - cz).abs() < 0.6)
			{
				continue;
			}
			let dmg = damage(cx, cz, &mut rng);
			let stain = ((dmg - 0.2) * 2.5).clamp(0.0, 3.0) as usize;
			let m = &tile_ms[stain.min(3)];
			let c = Vec3::new(cx, DROP + 0.008, cz);
			if dmg > 0.95 {
				if rng.chance(0.45) {
					fallen_tiles.push((cx, cz));
				}
			} else if dmg > 0.82 {
				// Hanging from one long edge.
				let ang = rng.range(0.5, 1.4);
				let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
				let hinge = c + Vec3::X * side * 0.3;
				let rot = Quat::from_rotation_z(side * ang);
				let center = hinge + rot * Vec3::X * (-side * 0.3);
				b.inst(
					&tile_mesh,
					m,
					Transform::from_translation(center)
						.with_rotation(rot * Quat::from_rotation_x(rng.range(-0.08, 0.08)))
				);
			} else if dmg > 0.7 {
				// Sagging, soaked.
				b.inst(
					&tile_mesh,
					m,
					Transform::from_translation(c - Vec3::Y * rng.range(0.02, 0.07)).with_rotation(Quat::from_euler(
						EulerRot::XYZ,
						rng.range(-0.08, 0.08),
						0.0,
						rng.range(-0.1, 0.1)
					))
				);
			} else {
				b.inst(&tile_mesh, m, Transform::from_translation(c));
			}
		}
	}
	fallen_tiles
}

/// Grid rails; missing in the collapse, some dangling near it.
pub(super) fn ceiling_rails(
	mut b: &mut Builder,
	mut rng: &mut Rng,
	scene: &Scene
) {
	let Scene { grid_m, .. } = scene;
	let tw = TW;
	let td = TD;
	let (nx, nz) = grid_counts();
	// Grid rails; missing in the collapse, some dangling near it.
	let rail = |b: &mut Builder, rng: &mut Rng, a: Vec3, bb: Vec3| {
		let mid = (a + bb) * 0.5;
		let d = Vec2::new(mid.x, mid.z).distance(COLLAPSE);
		if d < COLLAPSE_R {
			return;
		}
		if d < COLLAPSE_R + 0.9 && rng.chance(0.5) {
			// Hangs down from its far end.
			let end = if Vec2::new(a.x, a.z).distance(COLLAPSE) > Vec2::new(bb.x, bb.z).distance(COLLAPSE) {
				a
			} else {
				bb
			};
			let other = if end == a { bb } else { a };
			let len = (other - end).length();
			let flat = (other - end).normalize();
			let tip = end + flat * len * 0.55 - Vec3::Y * len * rng.range(0.6, 0.8);
			b.rod(end, tip, 0.012, &grid_m);
			return;
		}
		b.rod(a, bb, 0.012, &grid_m);
	};
	for ix in 0..=nx {
		let x = X0 + ix as f32 * tw;
		for iz in 0..nz {
			let z0 = Z0 + iz as f32 * td;
			let z1 = (z0 + td).min(Z1);
			rail(&mut b, &mut rng, Vec3::new(x, DROP, z0), Vec3::new(x, DROP, z1));
		}
	}
	for iz in 0..=nz {
		let z = (Z0 + iz as f32 * td).min(Z1);
		for ix in 0..nx {
			let x0 = X0 + ix as f32 * tw;
			rail(&mut b, &mut rng, Vec3::new(x0, DROP, z), Vec3::new(x0 + tw, DROP, z));
		}
	}
}

/// Fallen tiles on the floor.
pub(super) fn ceiling_fallen(
	b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene,
	fallen_tiles: Vec<(f32, f32)>
) {
	let Scene { tile_ms, tile_mesh, .. } = scene;
	// Fallen tiles on the floor, mostly broken.
	for (cx, cz) in fallen_tiles {
		let floor_y = if cx > 5.0 && cz < -1.0 { FLOOD_FLOOR } else { 0.0 };
		let pieces = 1 + (rng.f() * 3.0) as usize;
		for _ in 0..pieces {
			let s = Vec3::new(rng.range(0.25, 0.59), 0.016, rng.range(0.3, 1.19)) / Vec3::new(0.59, 0.016, 1.19);
			let p = Vec3::new(cx + rng.range(-0.5, 0.5), floor_y + 0.012, cz + rng.range(-0.6, 0.6));
			let rot = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(rng.range(-0.15, 0.15));
			let m = tile_ms[2 + (rng.f() * 2.0) as usize].clone();
			if floor_y < 0.0 {
				// Waterlogged tiles float, just.
				let base = Vec3::new(p.x, FLOOD_WATER - 0.004, p.z);
				let e = b.inst(
					&tile_mesh,
					&m,
					Transform::from_translation(base).with_rotation(rot).with_scale(s)
				);
				b.commands.entity(e).insert(Floating {
					base,
					rot,
					phase: rng.range(0.0, TAU)
				});
			} else {
				b.inst(
					&tile_mesh,
					&m,
					Transform::from_translation(p).with_rotation(rot).with_scale(s)
				);
			}
		}
	}
	// The light fixtures are ceiling.ron.
}

/// Cables hanging above the grid.
pub(super) fn ceiling_ducts(
	b: &mut Builder,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene { cable_m, .. } = scene;
	// The duct, its hangers and the pipes are ceiling.ron, the burst pipe is back_room.ron. Cables hang at random.
	for _ in 0..12 {
		let x = rng.range(X0 + 1.0, X1 - 1.0);
		let z = rng.range(Z0 + 1.0, Z1 - 1.0);
		if in_collapse(x, z) && rng.chance(0.5) {
			continue;
		}
		let top = Vec3::new(x, DROP + 0.2, z);
		let drop = rng.range(0.6, 2.2);
		let end = top + Vec3::new(rng.range(-0.6, 0.6), -drop, rng.range(-0.6, 0.6));
		let pts: Vec<Vec3> = (0..=6)
			.map(|k| {
				let f = k as f32 / 6.0;
				top.lerp(end, f) + Vec3::new(0.0, -0.25 * (f * PI).sin(), 0.0)
			})
			.collect();
		b.polyline(&pts, 0.005, &cable_m);
	}
}
