//! The school's floor, walls and ceiling, drawn here: white terrazzo, painted block laid in
//! running bond, and a hung ceiling of square tiles with square light panels in it.

use std::f32::consts::TAU;

use bevy::{prelude::*, render::render_resource::TextureFormat};

use super::lockers::noise;
use crate::{
	textures::{with_mips, Rng},
	world::Mat
};

const N: usize = 1024;
/// One ceiling tile, or one light panel.
pub const TILE: f32 = 0.6;

/// `noise` that joins up with itself at the edges of the picture.
fn around(
	u: f32,
	v: f32,
	n: f32,
	seed: f32
) -> f32 {
	let (a, b) = ((u - 0.85).max(0.0) / 0.15, (v - 0.85).max(0.0) / 0.15);
	let f = |u, v| noise(u, v, n, n, seed);
	(f(u, v) * (1.0 - a) + f(u - 1.0, v) * a) * (1.0 - b) + (f(u, v - 1.0) * (1.0 - a) + f(u - 1.0, v - 1.0) * a) * b
}

fn picture(
	images: &mut Assets<Image>,
	colour: bool,
	mut at: impl FnMut(usize, usize) -> [f32; 3]
) -> Handle<Image> {
	let mut data = Vec::with_capacity(N * N * 4);
	for y in 0..N {
		for x in 0..N {
			let c = at(x, y);
			data.extend([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
		}
	}
	let format = if colour { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
	images.add(with_mips(N, N, 4, data, format))
}

/// A normal map from heights in pixels.
fn bumps(
	images: &mut Assets<Image>,
	h: &[f32]
) -> Handle<Image> {
	let at = |x: usize, y: usize| h[(y % N) * N + x % N];
	picture(images, false, |x, y| {
		let dx = at(x + N - 1, y) - at(x + 1, y);
		let dy = at(x, y + 1) - at(x, y + N - 1);
		(Vec3::new(dx, dy, 2.0).normalize() * 127.5 + 127.5).to_array()
	})
}

/// White terrazzo: grey and black marble chips, the odd pink or rust one, in white cement
/// with hairline cracks. Ground flat and polished.
pub fn terrazzo(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Mat {
	let mut rng = Rng::new(41);
	let mut px: Vec<[f32; 3]> = vec![[0.0; 3]; N * N];
	// The cement, and the cracks in it: the edges of a patchwork of cells.
	const CELLS: usize = 22;
	let points: Vec<Vec2> = (0..CELLS * CELLS).map(|_| Vec2::new(rng.f(), rng.f())).collect();
	for (i, p) in px.iter_mut().enumerate() {
		let (x, y) = (i % N, i / N);
		let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
		let g = Vec2::new(u, v) * CELLS as f32;
		let (mut near, mut next) = (9.0f32, 9.0f32);
		for dy in -1i32..=1 {
			for dx in -1i32..=1 {
				let c = IVec2::new(g.x as i32 + dx, g.y as i32 + dy);
				let k = c.rem_euclid(IVec2::splat(CELLS as i32));
				let d = (c.as_vec2() + points[k.y as usize * CELLS + k.x as usize] - g).length();
				if d < near {
					next = near;
					near = d;
				} else if d < next {
					next = d;
				}
			}
		}
		let crack = (1.0 - (next - near) / 0.035).clamp(0.0, 1.0) * 14.0;
		let w = 224.0 + around(u, v, 9.0, 1.0) * 10.0 - crack;
		*p = [w, w, w - 2.0];
	}
	// The chips: many-sided splinters, none on top of another.
	let mut taken = vec![false; N * N];
	for i in 0..5200 {
		let big = 1.0 - i as f32 / 5200.0;
		let r = 2.5 + 17.0 * big * big * rng.range(0.6, 1.1);
		let (cx, cy) = (rng.f() * N as f32, rng.f() * N as f32);
		let (squash, turn) = (rng.range(0.4, 1.0), rng.f() * TAU);
		let sides = 5 + (rng.f() * 4.0) as usize;
		let corners: Vec<Vec2> = (0..sides)
			.map(|k| {
				let a = (k as f32 + rng.range(-0.3, 0.3)) / sides as f32 * TAU;
				let p = Vec2::new(a.cos(), a.sin() * squash) * r * rng.range(0.72, 1.1);
				Vec2::from_angle(turn).rotate(p)
			})
			.collect();
		let reach = (r * 1.15).ceil() as i32;
		let mut mine = Vec::new();
		let mut clash = false;
		for y in -reach..=reach {
			for x in -reach..=reach {
				let p = Vec2::new(x as f32, y as f32);
				let inside = (0..sides).all(|k| {
					let (a, b) = (corners[k], corners[(k + 1) % sides]);
					(b - a).perp_dot(p - a) >= 0.0
				});
				if inside {
					let k = (cy as i32 + y).rem_euclid(N as i32) as usize * N + (cx as i32 + x).rem_euclid(N as i32) as usize;
					clash |= taken[k];
					mine.push((k, p));
				}
			}
		}
		if clash {
			continue;
		}
		let pick = rng.f();
		let base = if pick < 0.42 {
			let g = rng.range(62.0, 100.0);
			[g, g + 1.0, g + 3.0]
		} else if pick < 0.93 {
			let g = rng.range(128.0, 190.0);
			[g, g, g + 1.0]
		} else if pick < 0.985 {
			[204.0, 172.0, 164.0]
		} else {
			[140.0, 72.0, 40.0]
		};
		let seed = rng.f() * 50.0;
		for (k, p) in mine {
			taken[k] = true;
			let vein = (noise(p.x / 40.0 + 1.0, p.y / 40.0 + 1.0, 7.0, 13.0, seed) - 0.5) * 34.0;
			px[k] = base.map(|c| (c + vein).clamp(0.0, 255.0));
		}
	}
	let colour = picture(images, true, |x, y| px[y * N + x]);
	// Polished, worn duller where people walked.
	let finish = picture(images, false, |x, y| {
		let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
		[255.0, (0.14 + around(u, v, 7.0, 3.0) * 0.08) * 255.0, 0.0]
	});
	Mat {
		handle: mats.add(StandardMaterial {
			base_color_texture: Some(colour),
			metallic_roughness_texture: Some(finish),
			perceptual_roughness: 1.0,
			..default()
		}),
		tile:   1.25
	}
}

/// Noise that tiles exactly: `n` cells across and down the picture.
fn tiled(
	u: f32,
	v: f32,
	n: i32,
	seed: i32
) -> f32 {
	let at = |x: i32, y: i32| {
		let mut h = (x.rem_euclid(n) as u32).wrapping_mul(0x27d4_eb2d)
			^ (y.rem_euclid(n) as u32).wrapping_mul(0x1656_67b1)
			^ (seed as u32).wrapping_mul(0x9e37_79b9);
		h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
		h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
		((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
	};
	let (x, y) = (u * n as f32, v * n as f32);
	let (i, j) = (x.floor() as i32, y.floor() as i32);
	let s = |t: f32| t * t * (3.0 - 2.0 * t);
	let (a, b) = (s(x - i as f32), s(y - j as f32));
	(at(i, j) * (1.0 - a) + at(i + 1, j) * a) * (1.0 - b) + (at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a) * b
}

fn smooth(
	a: f32,
	b: f32,
	x: f32
) -> f32 {
	let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

/// One picture's worth of block wall, in metres, and how far the deepest of it goes in.
const WALL: f32 = 1.6;
const DEEP: f32 = 0.0075;

/// A point of the wall: how far it stands out (metres), and how much dirt and shade is on it.
/// Real blocks, 40 by 20 cm: a pitted face under thick white paint, edges rounded over, and a
/// smooth mortar joint set back between them with the odd hairline gap along the top of it.
fn block(
	u: f32,
	v: f32
) -> (f32, f32) {
	let (x, y) = (u * WALL, v * WALL);
	let row = (y / 0.2).floor();
	let shift = if row as i32 % 2 == 0 { 0.0 } else { 0.2 };
	let col = ((x + shift) / 0.4).floor();
	// Metres in from the middle of the nearest joint, the edges never quite straight.
	let wander = (tiled(u, v, 60, 1) - 0.5) * 0.0022 + (tiled(u, v, 260, 2) - 0.5) * 0.0016;
	let (fx, fy) = ((x + shift) - col * 0.4, y - row * 0.2);
	let (dx, dy) = (fx.min(0.4 - fx), fy.min(0.2 - fy));
	// Corners rounded, not mitred.
	let r = 0.012;
	let (cx, cy) = ((r - dx).max(0.0), (r - dy).max(0.0));
	let d = (r - (cx * cx + cy * cy).sqrt()).min(dx.min(dy).max(0.0)) + wander;
	let face = smooth(0.0035, 0.0095, d);
	// Some blocks came out of the mould coarser than others.
	let id = row as i32 * 7 + (col as i32).rem_euclid(4);
	let coarse = 0.35 + 0.65 * tiled((id as f32 + 0.5) / 64.0, 0.5 / 64.0, 64, 9);
	let patch = smooth(0.25, 0.7, tiled(u, v, 14, 3));
	let pits = smooth(0.6, 0.86, tiled(u, v, 310, 4)) * (0.35 + 0.65 * patch) * coarse;
	let holes = smooth(0.8, 0.93, tiled(u, v, 170, 5)) * coarse;
	let lumps = tiled(u, v, 130, 6) - 0.5;
	let skin = tiled(u, v, 620, 7) - 0.5;
	let mut h = face * (0.0052 + lumps * 0.0008 - pits * 0.0011 - holes * 0.0019) + skin * 0.00022;
	let mut shade = (1.0 - face) * 0.1 + face * (pits * 0.07 + holes * 0.16);
	// The gap under a block's bottom edge, where the mortar's shrunk away.
	let below = 0.2 - fy;
	let gap = (1.0 - ((below - 0.0052 + wander).abs() / 0.0011)).clamp(0.0, 1.0) * smooth(0.5, 0.66, tiled(u, v, 22, 8));
	h -= gap * 0.0022;
	shade += gap * 0.5;
	(h, shade)
}

/// The walls: painted concrete block, with real depth to the joints (parallax) and a normal
/// map for the pitting.
pub fn blocks(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Mat {
	const M: usize = 2048;
	let mut wall = vec![(0.0f32, 0.0f32); M * M];
	let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
	let rows = M.div_ceil(cores);
	std::thread::scope(|s| {
		for (k, part) in wall.chunks_mut(rows * M).enumerate() {
			s.spawn(move || {
				for (i, p) in part.iter_mut().enumerate() {
					let (x, y) = (i % M, k * rows + i / M);
					*p = block((x as f32 + 0.5) / M as f32, (y as f32 + 0.5) / M as f32);
				}
			});
		}
	});
	let wall = &wall;
	let (colour, normal, depth) = std::thread::scope(|s| {
		let colour = s.spawn(move || {
			let data = (0..M * M)
				.flat_map(|i| {
					let (u, v) = ((i % M) as f32 / M as f32, (i / M) as f32 / M as f32);
					// Grubbier in places: hands, years.
					let grime = smooth(0.55, 0.95, tiled(u, v, 5, 10)) * 9.0 + (tiled(u, v, 40, 11) - 0.5) * 4.0;
					let c = (229.0 - grime) * (1.0 - wall[i].1);
					[c as u8, (c * 0.992) as u8, (c * 0.972) as u8, 255]
				})
				.collect();
			with_mips(M, M, 4, data, TextureFormat::Rgba8UnormSrgb)
		});
		let normal = s.spawn(move || {
			let at = |x: usize, y: usize| wall[(y % M) * M + x % M].0;
			let k = 1.25 / (2.0 * WALL / M as f32);
			let data = (0..M * M)
				.flat_map(|i| {
					let (x, y) = (i % M, i / M);
					let n = Vec3::new(
						(at(x + M - 1, y) - at(x + 1, y)) * k,
						(at(x, y + 1) - at(x, y + M - 1)) * k,
						1.0
					)
					.normalize() * 127.5
						+ 127.5;
					[n.x as u8, n.y as u8, n.z as u8, 255]
				})
				.collect();
			with_mips(M, M, 4, data, TextureFormat::Rgba8Unorm)
		});
		let depth = s.spawn(move || {
			let data = wall
				.iter()
				.map(|p| ((0.0058 - p.0) / DEEP * 255.0).clamp(0.0, 255.0) as u8)
				.collect();
			with_mips(M, M, 1, data, TextureFormat::R8Unorm)
		});
		(colour.join().unwrap(), normal.join().unwrap(), depth.join().unwrap())
	});
	Mat {
		handle: mats.add(StandardMaterial {
			base_color_texture: Some(images.add(colour)),
			normal_map_texture: Some(images.add(normal)),
			depth_map: Some(images.add(depth)),
			parallax_depth_scale: DEEP / WALL,
			max_parallax_layer_count: 20.0,
			parallax_mapping_method: bevy::pbr::ParallaxMappingMethod::Relief { max_steps: 4 },
			perceptual_roughness: 0.5,
			..default()
		}),
		tile:   WALL
	}
}

/// Square mineral tiles in a metal grid, two by two to the picture.
pub fn ceiling(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Mat {
	let half = N / 2;
	let mut rng = Rng::new(77);
	let mut holes = vec![0.0f32; N * N];
	for _ in 0..9000 {
		let (x, y) = ((rng.f() * N as f32) as usize, (rng.f() * N as f32) as usize);
		let deep = rng.range(0.3, 1.0);
		for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
			holes[(y + dy) % N * N + (x + dx) % N] = deep;
		}
	}
	// Pixels in from the edge of its tile; the bar's 12 each side.
	let edge = |x: usize, y: usize| {
		let d = |a: usize| (a % half).min(half - 1 - a % half);
		d(x).min(d(y)) as f32
	};
	let h: Vec<f32> = (0..N * N)
		.map(|i| {
			let e = edge(i % N, i / N);
			if e < 11.0 {
				4.0
			} else {
				((e - 11.0) / 6.0).min(1.0) * 1.5 - holes[i] * 1.6
			}
		})
		.collect();
	let normal = bumps(images, &h);
	let colour = picture(images, true, |x, y| {
		let e = edge(x, y);
		if e < 11.0 {
			return [176.0, 178.0, 180.0];
		}
		let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
		let tile = [0.0, -5.0, -3.0, 2.0][(y / half) * 2 + x / half];
		let gap = (1.0 - (e - 11.0) / 5.0).clamp(0.0, 1.0) * 60.0;
		let c = 200.0 + tile + around(u, v, 30.0, 9.0) * 6.0 - gap - holes[y * N + x] * 55.0;
		[c, c, c - 3.0]
	});
	Mat {
		handle: mats.add(StandardMaterial {
			base_color_texture: Some(colour),
			normal_map_texture: Some(normal),
			perceptual_roughness: 0.92,
			..default()
		}),
		tile:   TILE * 2.0
	}
}

/// A light panel's face: four tubes glowing through its louvres.
pub fn panel(images: &mut Assets<Image>) -> Handle<Image> {
	picture(images, true, |x, y| {
		let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
		let rim = u.min(1.0 - u).min(v.min(1.0 - v));
		if rim < 0.03 {
			return [95.0, 98.0, 100.0];
		}
		let band = 0.5 - 0.5 * (v * 4.0 * TAU).cos();
		let c = 120.0 + 135.0 * band.powf(0.6);
		[c, c, c]
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_block_wall_joins_up_with_itself() {
		for i in 0..200 {
			let t = i as f32 / 200.0;
			assert!((block(0.00002, t).0 - block(0.99998, t).0).abs() < 4e-4, "across at {t}");
			assert!((block(t, 0.00002).0 - block(t, 0.99998).0).abs() < 4e-4, "down at {t}");
		}
	}

	#[test]
	fn joints_are_set_back_from_the_blocks() {
		let joint = block(0.3, 0.2 / WALL).0;
		let face = block(0.2 / WALL, 0.1 / WALL).0;
		assert!(face - joint > 0.0025, "{face} {joint}");
	}
}
