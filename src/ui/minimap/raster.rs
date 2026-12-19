use bevy::prelude::*;

use crate::{
	guard::Guard,
	maps::extension::{CONTROL_ROOM, LEVEL},
	player::Player,
	security::{Security, Vents},
	world::Colliders
};

/// The area drawn: the building and a strip round it.
pub(super) const X0: f32 = -54.0;
pub(super) const Z0: f32 = -10.0;
pub(super) const W_M: f32 = 68.0;
pub(super) const H_M: f32 = 43.0;
/// Pixels per metre.
pub(super) const PPM: f32 = 6.0;
pub(super) const W: usize = (W_M * PPM) as usize;
pub(super) const H: usize = (H_M * PPM) as usize;

/// How much of it there is to see: the mall goes back twice as far as the others.
pub(super) fn shown() -> usize {
	if crate::world::mall() { H } else { (20.0 * PPM) as usize }
}

/// Per floor: the plan's pixels and which of them are walls (for cones).
#[derive(Default)]
pub(super) struct Plans {
	pub colliders: usize,
	pub floors:    Vec<(Vec<[u8; 4]>, Vec<bool>)>
}

/// World x/z to pixel.
pub(super) fn px(
	x: f32,
	z: f32
) -> (i32, i32) {
	(((x - X0) * PPM) as i32, ((z - Z0) * PPM) as i32)
}

pub(super) fn floor_of(y: f32) -> usize {
	(((y + 1.0) / LEVEL).floor().max(0.0) as usize).min(crate::maps::extension::FLOORS - 1)
}

pub(super) fn build_plans(cols: &Colliders) -> Vec<(Vec<[u8; 4]>, Vec<bool>)> {
	let (ba, bb) = crate::story::building();
	(0..crate::maps::extension::FLOORS)
		.map(|k| {
			let mut pix = vec![[0u8, 0, 0, 150]; W * H];
			let mut wall = vec![false; W * H];
			// The building's floor.
			let (x0, z0) = px(ba.x, ba.y);
			let (x1, z1) = px(bb.x, bb.y);
			for z in z0.max(0)..z1.min(H as i32) {
				for x in x0.max(0)..x1.min(W as i32) {
					pix[z as usize * W + x as usize] = [34, 36, 34, 190];
				}
			}
			let h = k as f32 * LEVEL + 1.0;
			for c in &cols.0 {
				if c.min.y > h || c.max.y < h {
					continue;
				}
				let size = c.max - c.min;
				if size.x > 90.0 || size.z > 90.0 {
					continue;
				}
				let (colour, solid) = if size.x < 0.6 && size.z < 0.6 && size.y > 4.0 {
					([40, 70, 44, 230], false) // a tree
				} else if size.y >= 2.0 {
					([222, 226, 214, 245], true)
				} else {
					([105, 108, 100, 220], false) // furniture, rubble
				};
				if k > 0 && !crate::story::inside_building((c.min + c.max) * 0.5) {
					continue;
				}
				let (ax, az) = px(c.min.x, c.min.z);
				let (bx, bz) = px(c.max.x, c.max.z);
				for z in az.max(0)..=bz.min(H as i32 - 1) {
					for x in ax.max(0)..=bx.min(W as i32 - 1) {
						let i = z as usize * W + x as usize;
						pix[i] = colour;
						wall[i] |= solid;
					}
				}
			}
			(pix, wall)
		})
		.collect()
}

pub(super) fn blend(
	p: &mut [u8; 4],
	c: [f32; 3],
	a: f32
) {
	for i in 0..3 {
		p[i] = (p[i] as f32 * (1.0 - a) + c[i] * a) as u8;
	}
	p[3] = p[3].max((a * 255.0) as u8);
}

/// The security office, outlined on its floor.
pub(super) fn paint_office(pix: &mut Vec<[u8; 4]>) {
	let (ax, az) = px(CONTROL_ROOM.min.x + 0.3, CONTROL_ROOM.min.z + 0.3);
	let (bx, bz) = px(CONTROL_ROOM.max.x - 0.3, CONTROL_ROOM.max.z - 0.3);
	for x in ax..=bx {
		for z in [az, bz] {
			if (x / 3) % 2 == 0 {
				blend(&mut pix[z as usize * W + x as usize], [110.0, 255.0, 130.0], 0.9);
			}
		}
	}
	for z in az..=bz {
		for x in [ax, bx] {
			if (z / 3) % 2 == 0 {
				blend(&mut pix[z as usize * W + x as usize], [110.0, 255.0, 130.0], 0.9);
			}
		}
	}
}

/// Vents: little cyan slots in the corridor walls.
pub(super) fn paint_vents(
	pix: &mut Vec<[u8; 4]>,
	vents: &Vents,
	k: usize
) {
	for v in &vents.0 {
		if floor_of(v.mouth.y) != k {
			continue;
		}
		let (ax, az) = px(v.bounds.min.x, v.bounds.min.z.min(v.bounds.max.z) - 0.1);
		let (bx, bz) = px(v.bounds.max.x, v.bounds.max.z.max(v.bounds.min.z) + 0.1);
		for z in az..=bz {
			for x in ax..=bx {
				if x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H {
					blend(&mut pix[z as usize * W + x as usize], [90.0, 220.0, 255.0], 0.95);
				}
			}
		}
	}
}

/// Cameras and what they can see.
pub(super) fn paint_cameras(
	pix: &mut Vec<[u8; 4]>,
	wall: &[bool],
	sec: &Security,
	k: usize
) {
	for c in sec.cams.iter().filter(|c| c.floor == k) {
		let (cx, cz) = px(c.pos.x, c.pos.z);
		if sec.powered {
			let r = (c.range * PPM) as i32;
			let fwd = Vec2::new(-c.yaw.sin(), -c.yaw.cos());
			let hot = c.tripped > 0.0 || c.meter > 0.02;
			let colour = if hot { [255.0, 60.0, 40.0] } else { [255.0, 120.0, 90.0] };
			let alpha = if c.tripped > 0.0 {
				0.5
			} else if hot {
				0.4
			} else {
				0.26
			};
			for dz in -r..=r {
				for dx in -r..=r {
					let d2 = dx * dx + dz * dz;
					if d2 > r * r || d2 < 4 {
						continue;
					}
					let dir = Vec2::new(dx as f32, dz as f32);
					let len = dir.length();
					if (dir / len).dot(fwd) < c.half_fov.cos() {
						continue;
					}
					let (x, z) = (cx + dx, cz + dz);
					if x < 0 || z < 0 || x as usize >= W || z as usize >= H {
						continue;
					}
					// Walls cut the cone off.
					let steps = len as i32;
					let blocked = (2..steps).any(|s| {
						let t = s as f32 / len;
						let (sx, sz) = (cx + (dx as f32 * t) as i32, cz + (dz as f32 * t) as i32);
						sx >= 0
							&& sz >= 0
							&& (sx as usize) < W
							&& (sz as usize) < H
							&& wall[sz as usize * W + sx as usize]
					});
					if blocked {
						continue;
					}
					let fade = 1.0 - (len / r as f32) * 0.6;
					blend(&mut pix[z as usize * W + x as usize], colour, alpha * fade);
				}
			}
		}
		for dz in -2..=2 {
			for dx in -2..=2 {
				let (x, z) = (cx + dx, cz + dz);
				if x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H {
					let col = if sec.powered {
						[255.0, 70.0, 50.0]
					} else {
						[120.0, 120.0, 120.0]
					};
					blend(&mut pix[z as usize * W + x as usize], col, 1.0);
				}
			}
		}
	}
}

/// The guard: a red dot with his torch beam when he's on your floor; a faint ring
/// where he is when he's on another one (above or below you).
pub(super) fn paint_guards(
	pix: &mut Vec<[u8; 4]>,
	wall: &[bool],
	guards: &Query<&Guard>,
	k: usize,
	time: &Time
) {
	for g in guards.iter().filter(|g| !g.gone) {
		let (gx, gz) = px(g.pos.x, g.pos.z);
		let same = floor_of(g.pos.y) == k;
		let put = |pix: &mut Vec<[u8; 4]>, x: i32, z: i32, c: [f32; 3], a: f32| {
			if x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H {
				blend(&mut pix[z as usize * W + x as usize], c, a);
			}
		};
		if same {
			if g.light_on {
				let fwd = Vec2::new(-g.yaw.sin(), -g.yaw.cos());
				let r = (9.0 * PPM) as i32;
				for dz in -r..=r {
					for dx in -r..=r {
						let dir = Vec2::new(dx as f32, dz as f32);
						let len = dir.length();
						if len < 3.0 || len > r as f32 || (dir / len).dot(fwd) < 0.93 {
							continue;
						}
						let steps = len as i32;
						let blocked = (2..steps).any(|s| {
							let t = s as f32 / len;
							let (sx, sz) = (gx + (dx as f32 * t) as i32, gz + (dz as f32 * t) as i32);
							sx >= 0
								&& sz >= 0
								&& (sx as usize) < W
								&& (sz as usize) < H
								&& wall[sz as usize * W + sx as usize]
						});
						if !blocked {
							put(
								pix,
								gx + dx,
								gz + dz,
								[255.0, 230.0, 160.0],
								0.28 * (1.0 - len / r as f32 * 0.7)
							);
						}
					}
				}
			}
			let pulse = 0.75 + 0.25 * (time.elapsed_secs() * 6.0).sin();
			for dz in -3..=3 {
				for dx in -3i32..=3 {
					let d2 = dx * dx + dz * dz;
					// Red, ringed in white so he stands out from the cameras' red cones.
					if d2 <= 4 {
						put(pix, gx + dx, gz + dz, [255.0, 40.0, 30.0], 1.0);
					} else if d2 <= 10 {
						put(pix, gx + dx, gz + dz, [255.0, 255.0, 255.0], pulse);
					}
				}
			}
		} else {
			for dz in -4..=4 {
				for dx in -4i32..=4 {
					let d2 = dx * dx + dz * dz;
					if (9..=16).contains(&d2) {
						put(pix, gx + dx, gz + dz, [255.0, 60.0, 40.0], 0.45);
					}
				}
			}
		}
	}
}

/// You: an arrow the way you're facing (cyan while you're hidden).
pub(super) fn paint_player(
	pix: &mut Vec<[u8; 4]>,
	player: &Player
) {
	let (pxp, pzp) = (((player.pos.x - X0) * PPM), ((player.pos.z - Z0) * PPM));
	let fwd = Vec2::new(-player.yaw.sin(), -player.yaw.cos());
	let side = Vec2::new(-fwd.y, fwd.x);
	let tip = Vec2::new(pxp, pzp) + fwd * 7.0;
	let l = Vec2::new(pxp, pzp) - fwd * 4.0 + side * 4.5;
	let rr = Vec2::new(pxp, pzp) - fwd * 4.0 - side * 4.5;
	let col = if player.hide.is_some() {
		[90.0, 220.0, 255.0]
	} else {
		[255.0, 236.0, 150.0]
	};
	let edge = |a: Vec2, b: Vec2, p: Vec2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
	for z in (pzp as i32 - 9)..=(pzp as i32 + 9) {
		for x in (pxp as i32 - 9)..=(pxp as i32 + 9) {
			if x < 0 || z < 0 || x as usize >= W || z as usize >= H {
				continue;
			}
			let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
			let (e1, e2, e3) = (edge(tip, l, p), edge(l, rr, p), edge(rr, tip, p));
			if (e1 >= 0.0 && e2 >= 0.0 && e3 >= 0.0) || (e1 <= 0.0 && e2 <= 0.0 && e3 <= 0.0) {
				blend(&mut pix[z as usize * W + x as usize], col, 1.0);
			}
		}
	}
}
