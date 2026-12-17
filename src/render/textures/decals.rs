//! Alpha decals: water stains, mould, tide lines and wall streaks.

use super::*;

pub(super) fn decal(
	w: usize,
	h: usize,
	f: impl Fn(f32, f32) -> [f32; 4] + Sync
) -> Image {
	let data: Vec<u8> = par_grid(w, h, |x, y| {
		let p = f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
		[
			(p[0].clamp(0.0, 1.0) * 255.0) as u8,
			(p[1].clamp(0.0, 1.0) * 255.0) as u8,
			(p[2].clamp(0.0, 1.0) * 255.0) as u8,
			(p[3].clamp(0.0, 1.0) * 255.0) as u8
		]
	})
	.into_iter()
	.flatten()
	.collect();
	with_mips_clamped(w, h, data)
}

/// A leak stain running down a wall: soft blob with tide-lines and drip streaks.
pub fn water_stain(seed: u32) -> Image {
	decal(256, 512, move |u, v| {
		let blob = {
			let d = ((u - 0.5) / 0.42).powi(2) + ((v - 0.22) / 0.2).powi(2);
			let d = d.sqrt() + 0.4 * (fbm2(u, v, 4, 5, seed) - 0.5);
			d
		};
		let inside = smoothstep(1.0, 0.75, blob);
		let rings = smoothstep(0.07, 0.0, ((blob * 5.0).fract() - 0.5).abs() - 0.42) * inside;
		let streak_w = smoothstep(0.55, 0.85, vnoise2(u * 30.0, 0.0, 30, 1, seed + 1));
		let streak = streak_w
			* smoothstep(0.15, 0.3, v)
			* smoothstep(1.0, 0.45 + 0.3 * vnoise2(u * 30.0, 3.0, 30, 1, seed + 2), v)
			* smoothstep(0.0, 0.15, u.min(1.0 - u));
		let edge = smoothstep(0.0, 0.1, u.min(1.0 - u)) * smoothstep(0.0, 0.05, v);
		let a = (inside * 0.45 + rings * 0.35 + streak * 0.5) * edge;
		let c = Vec3::new(0.3, 0.22, 0.12).lerp(Vec3::new(0.18, 0.13, 0.07), rings);
		[c.x, c.y, c.z, a]
	})
}

/// Black mould colony.
pub fn mould(seed: u32) -> Image {
	decal(512, 512, move |u, v| {
		let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0 + 0.5 * (fbm2(u, v, 4, 5, seed) - 0.5);
		let cluster = smoothstep(1.0, 0.4, d);
		let (f1, _, id) = worley2(u, v, 40, seed + 1);
		let spot =
			smoothstep(0.35 * id + 0.15, 0.05, f1) * smoothstep(0.3, 0.7, fbm2(u, v, 8, 3, seed + 2) + cluster * 0.4);
		let haze = cluster * 0.35 * fbm2(u, v, 16, 3, seed + 3);
		let a = (spot * cluster + haze).min(0.95);
		let c = Vec3::new(0.05, 0.07, 0.04).lerp(Vec3::new(0.12, 0.14, 0.08), id);
		[c.x, c.y, c.z, a]
	})
}

/// Flood tide-line along the bottom of a wall: wet dark band, crusty line, mould at the base.
/// Tiles horizontally (repeat it along U with a uv_transform).
pub fn tide_band(seed: u32) -> Image {
	let mut img = decal(1024, 256, move |u, v| {
		let line = 0.3 + 0.12 * (fbm2a(u, 0.0, 6, 1, 4, seed) - 0.5);
		let wet = smoothstep(line - 0.01, line + 0.04, v);
		let crust =
			smoothstep(0.025, 0.0, (v - line).abs()) * (0.6 + 0.4 * vnoise2(u * 200.0, v * 20.0, 200, 20, seed + 1));
		let second = 0.55 + 0.06 * (fbm2a(u, 0.0, 9, 1, 3, seed + 2) - 0.5);
		let crust2 = smoothstep(0.015, 0.0, (v - second).abs()) * 0.6;
		let speck = smoothstep(0.75, 0.85, fbm2a(u, v, 64, 16, 3, seed + 3)) * smoothstep(0.6, 1.0, v);
		let a = (wet * 0.5 + crust * 0.6 + crust2 * 0.5 + speck * 0.6).min(0.95);
		let c = Vec3::new(0.2, 0.18, 0.12)
			.lerp(Vec3::new(0.55, 0.5, 0.4), (crust + crust2).min(1.0))
			.lerp(Vec3::new(0.05, 0.07, 0.04), speck);
		[c.x, c.y, c.z, a]
	});
	if let ImageSampler::Descriptor(d) = &mut img.sampler {
		d.address_mode_u = ImageAddressMode::Repeat;
	}
	img
}

/// Dark water runs streaking down from the top of a wall (place along wall tops,
/// repeat along U). Blotchy grime at the top, long thin drips below.
pub fn wall_streaks(seed: u32) -> Image {
	let mut img = decal(1024, 512, move |u, v| {
		let col = vnoise2(u * 90.0, 0.5, 90, 1, seed);
		let col2 = vnoise2(u * 23.0, 0.5, 23, 1, seed + 1);
		let len = 0.15 + 0.85 * col2.powf(1.5) * (0.6 + 0.4 * col);
		let run = smoothstep(0.6, 0.85, col * 0.6 + col2 * 0.5) * smoothstep(len, len * 0.6, v);
		let blotch = smoothstep(0.45, 0.65, fbm2a(u, v, 12, 4, 5, seed + 2)) * smoothstep(0.35, 0.0, v);
		let speck = smoothstep(0.7, 0.8, fbm2a(u, v, 60, 30, 3, seed + 3)) * smoothstep(0.7, 0.1, v);
		let a = ((run * 0.6 + blotch * 0.45 + speck * 0.35) * (0.6 + 0.4 * fbm2a(u, v, 30, 10, 3, seed + 4))).min(0.85);
		let c = Vec3::new(0.1, 0.11, 0.11).lerp(Vec3::new(0.2, 0.19, 0.15), fbm2a(u, v, 8, 4, 3, seed + 5));
		[c.x, c.y, c.z, a]
	});
	if let ImageSampler::Descriptor(d) = &mut img.sampler {
		d.address_mode_u = ImageAddressMode::Repeat;
	}
	img
}
