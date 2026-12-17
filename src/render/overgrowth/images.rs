//! Procedural textures: ivy leaf atlas, moss patches, algae streaks.

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat}
};

pub(super) fn hash(
	x: i32,
	y: i32,
	s: u32
) -> f32 {
	let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ s.wrapping_mul(2246822519);
	h = (h ^ (h >> 13)).wrapping_mul(1274126177);
	(h ^ (h >> 16)) as f32 / u32::MAX as f32
}

pub(super) fn noise(
	x: f32,
	y: f32,
	s: u32
) -> f32 {
	let (ix, iy) = (x.floor() as i32, y.floor() as i32);
	let (fx, fy) = (x - x.floor(), y - y.floor());
	let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
	let a = hash(ix, iy, s) + (hash(ix + 1, iy, s) - hash(ix, iy, s)) * ux;
	let b = hash(ix, iy + 1, s) + (hash(ix + 1, iy + 1, s) - hash(ix, iy + 1, s)) * ux;
	a + (b - a) * uy
}

pub(super) fn fbm(
	x: f32,
	y: f32,
	s: u32
) -> f32 {
	let mut v = 0.0;
	let mut a = 0.5;
	let mut f = 1.0;
	for o in 0..5 {
		v += noise(x * f, y * f, s + o) * a;
		a *= 0.5;
		f *= 2.0;
	}
	v
}

pub(super) fn image(
	w: usize,
	h: usize,
	px: Vec<[u8; 4]>
) -> Image {
	let mut img = Image::new(
		Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		px.concat(),
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::RENDER_WORLD
	);
	img.sampler = bevy::image::ImageSampler::linear();
	img
}

/// Four ivy leaves in a 2x2 atlas: lobed, dark and glossy, paler veins.
pub(super) fn ivy_leaves() -> Image {
	const S: usize = 128;
	let mut px = vec![[0u8; 4]; 4 * S * S];
	for cell in 0..4 {
		let (ox, oy) = ((cell % 2) * S, (cell / 2) * S);
		let lobes = if cell == 3 { 3.0 } else { 5.0 };
		let tint = [
			Vec3::new(0.09, 0.2, 0.06),
			Vec3::new(0.12, 0.24, 0.07),
			Vec3::new(0.08, 0.17, 0.07),
			Vec3::new(0.16, 0.24, 0.08)
		][cell];
		for y in 0..S {
			for x in 0..S {
				// Leaf space: stem at the bottom centre, tip up.
				let u = (x as f32 + 0.5) / S as f32 * 2.0 - 1.0;
				let v = 1.0 - (y as f32 + 0.5) / S as f32 * 2.0;
				let p = Vec2::new(u, v + 0.15);
				let r = p.length();
				let th = p.y.atan2(p.x) - std::f32::consts::FRAC_PI_2;
				let edge =
					0.62 + 0.3 * (th * lobes * 0.5).cos().abs().powf(0.7) - 0.18 * th.abs() / std::f32::consts::PI;
				if r > edge * 0.95 {
					continue;
				}
				let vein = ((th * lobes * 0.5).sin().abs() < 0.06 && r > 0.08) || (u.abs() < 0.025 && v > -0.6);
				let n = fbm(x as f32 * 0.08, y as f32 * 0.08, cell as u32 * 7) - 0.5;
				let mut c = tint * (1.0 + n * 0.5) * (0.75 + 0.25 * (1.0 - r / edge));
				if vein {
					c = c * 1.6 + Vec3::splat(0.03);
				}
				// A browned edge on some.
				if r > edge * 0.8 && cell == 2 {
					c = c.lerp(Vec3::new(0.25, 0.17, 0.06), 0.5);
				}
				let e = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array();
				px[(oy + y) * 2 * S + ox + x] = [e[0] as u8, e[1] as u8, e[2] as u8, 255];
			}
		}
	}
	image(2 * S, 2 * S, px)
}

/// A soft blotch of moss: green-to-olive, thick in the middle, broken at the edges.
pub(super) fn moss_patch() -> Image {
	const S: usize = 256;
	let mut px = vec![[0u8; 4]; S * S];
	for y in 0..S {
		for x in 0..S {
			let (u, v) = (x as f32 / S as f32 * 2.0 - 1.0, y as f32 / S as f32 * 2.0 - 1.0);
			let fall = 1.0 - (u * u + v * v).sqrt();
			let n = fbm(x as f32 * 0.03, y as f32 * 0.03, 11);
			let a = ((n - 0.5 + fall * 0.55) * 4.0).clamp(0.0, 1.0);
			if a <= 0.0 {
				continue;
			}
			let d = fbm(x as f32 * 0.12, y as f32 * 0.12, 23);
			let c = Vec3::new(0.12, 0.22, 0.05).lerp(Vec3::new(0.26, 0.32, 0.08), d) * (0.75 + 0.5 * n);
			let e = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array();
			px[y * S + x] = [e[0] as u8, e[1] as u8, e[2] as u8, (a.sqrt() * 250.0) as u8];
		}
	}
	image(S, S, px)
}

/// Green-black algae streaks, running down from the top edge.
pub(super) fn streaks() -> Image {
	const W: usize = 256;
	const H: usize = 256;
	let mut px = vec![[0u8; 4]; W * H];
	for y in 0..H {
		for x in 0..W {
			let u = x as f32 / W as f32;
			let t = y as f32 / H as f32;
			let col = fbm(u * 18.0, 0.5, 31);
			let reach = 0.25 + col * 0.9;
			let side = (u * 2.0 - 1.0).abs();
			let a =
				((reach - t) * 3.0).clamp(0.0, 1.0) * (1.0 - side.powi(4)) * (0.55 + 0.45 * fbm(u * 40.0, t * 6.0, 37));
			if a <= 0.01 {
				continue;
			}
			let c = Vec3::new(0.06, 0.09, 0.04).lerp(Vec3::new(0.14, 0.16, 0.07), fbm(u * 9.0, t * 9.0, 41));
			let e = (c * 255.0).to_array();
			px[y * W + x] = [e[0] as u8, e[1] as u8, e[2] as u8, (a * 200.0) as u8];
		}
	}
	image(W, H, px)
}
