//! Pure helpers for the flashlight: procedural texture data and easing.

use bevy::prelude::*;

/// Normal map for diamond knurling: a grid of small four-sided pyramids.
pub(super) fn knurl_normal_map() -> Image {
	const N: usize = 256;
	const CELLS: f32 = 16.0;
	let height = |x: f32, y: f32| {
		let (u, v) = ((x + y) * CELLS, (x - y) * CELLS);
		let tri = |t: f32| 1.0 - 2.0 * (t - t.floor() - 0.5).abs();
		tri(u).min(tri(v))
	};
	let mut data = Vec::with_capacity(N * N * 4);
	let e = 1.0 / N as f32;
	for y in 0..N {
		for x in 0..N {
			let (fx, fy) = (x as f32 * e, y as f32 * e);
			let dx = (height(fx + e, fy) - height(fx - e, fy)) * 0.5;
			let dy = (height(fx, fy + e) - height(fx, fy - e)) * 0.5;
			let n = Vec3::new(-dx * 6.0, -dy * 6.0, 1.0).normalize();
			data.extend_from_slice(&[
				((n.x * 0.5 + 0.5) * 255.0) as u8,
				((n.y * 0.5 + 0.5) * 255.0) as u8,
				((n.z * 0.5 + 0.5) * 255.0) as u8,
				255
			]);
		}
	}
	crate::textures::with_mips(N, N, 4, data, bevy::render::render_resource::TextureFormat::Rgba8Unorm)
}

pub(super) fn ease(x: f32) -> f32 {
	x * x * (3.0 - 2.0 * x)
}
