//! Locker metal: baked enamel on thin sheet steel. Smooth enough for the screen-space
//! reflections (they start under a roughness of 0.25), but never a mirror: the sheet isn't
//! flat, hands have dulled it, and the paint's chipped to bare steel at the edges.

use bevy::{prelude::*, render::render_resource::TextureFormat};

const W: usize = 128;
const H: usize = 512;

/// Smooth noise, 0..1, `n` cells across the sheet and `m` down.
pub fn noise(
	u: f32,
	v: f32,
	n: f32,
	m: f32,
	seed: f32
) -> f32 {
	let (x, y) = (u * n, v * m);
	let at = |i: f32, j: f32| {
		let h = ((i * 127.1 + j * 311.7 + seed * 74.7).sin() * 43_758.547).abs();
		h.fract()
	};
	let (i, j) = (x.floor(), y.floor());
	let s = |t: f32| t * t * (3.0 - 2.0 * t);
	let (a, b) = (s(x - i), s(y - j));
	let top = at(i, j) * (1.0 - a) + at(i + 1.0, j) * a;
	let low = at(i, j + 1.0) * (1.0 - a) + at(i + 1.0, j + 1.0) * a;
	top * (1.0 - b) + low * b
}

/// How far the sheet stands out: long soft buckles, a few knocks, and the paint's own skin.
fn height(
	u: f32,
	v: f32
) -> f32 {
	noise(u, v, 2.0, 5.0, 1.0) * 0.9 + noise(u, v, 5.0, 17.0, 2.0) * 0.16 + noise(u, v, 40.0, 160.0, 3.0) * 0.008
}

/// How much paint is gone, 0..1: along the edges and at the foot, where shoes get it.
fn chipped(
	u: f32,
	v: f32
) -> f32 {
	let edge = u.min(1.0 - u) * 0.28;
	let end = (v.min(1.0 - v)) * 1.7;
	let near = (1.0 - edge.min(end) / 0.02).clamp(0.0, 1.0);
	let foot = ((v - 0.86) / 0.14).clamp(0.0, 1.0);
	let n = noise(u, v, 22.0, 120.0, 4.0);
	((near * 0.34 + foot * 0.12 + n - 0.95) * 12.0).clamp(0.0, 1.0)
}

/// The same sheet of metal in three colours (sRGB).
pub fn paint(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	colours: [[u8; 3]; 3]
) -> [Handle<StandardMaterial>; 3] {
	let at = |i: usize| ((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
	let mut add = |data: Vec<u8>, format: TextureFormat| {
		images.add(crate::textures::with_mips(W, H, 4, data, format))
	};
	let normal: Vec<u8> = (0..W * H)
		.flat_map(|i| {
			let (u, v) = at(i);
			let (du, dv) = (1.0 / W as f32, 1.0 / H as f32);
			let x = (height(u - du, v) - height(u + du, v)) * 1.1;
			let y = (height(u, v + dv) - height(u, v - dv)) * 1.1;
			let n = Vec3::new(x, y, 1.0).normalize() * 127.5 + 127.5;
			[n.x as u8, n.y as u8, n.z as u8, 255]
		})
		.collect();
	let normal = add(normal, TextureFormat::Rgba8Unorm);
	// Green is roughness, blue is metal.
	let finish: Vec<u8> = (0..W * H)
		.flat_map(|i| {
			let (u, v) = at(i);
			let smudge = noise(u, v, 6.0, 20.0, 5.0) * noise(u, v, 14.0, 50.0, 6.0);
			let hands = (1.0 - ((v - 0.45) / 0.16).abs()).clamp(0.0, 1.0) * 0.04;
			let c = chipped(u, v);
			// (Under 0.25 all over, but for the chips: past that the reflections stop dead.)
			let rough = (0.14 + smudge * 0.06 + hands * 0.7) * (1.0 - c) + 0.42 * c;
			let metal = 0.06 + 0.85 * c;
			[0, (rough * 255.0) as u8, (metal * 255.0) as u8, 255]
		})
		.collect();
	let finish = add(finish, TextureFormat::Rgba8Unorm);
	colours.map(|c| {
		let colour: Vec<u8> = (0..W * H)
			.flat_map(|i| {
				let (u, v) = at(i);
				let (k, worn) = (chipped(u, v), 0.9 + 0.1 * noise(u, v, 4.0, 12.0, 7.0));
				let mix = |p: u8, s: f32| (p as f32 * worn * (1.0 - k) + s * k) as u8;
				[mix(c[0], 118.0), mix(c[1], 112.0), mix(c[2], 106.0), 255]
			})
			.collect();
		let colour = add(colour, TextureFormat::Rgba8UnormSrgb);
		mats.add(StandardMaterial {
			base_color_texture: Some(colour),
			normal_map_texture: Some(normal.clone()),
			metallic_roughness_texture: Some(finish.clone()),
			perceptual_roughness: 1.0,
			metallic: 1.0,
			reflectance: 0.45,
			..default()
		})
	})
}
