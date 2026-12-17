//! PBR texture sets: concrete, paint, tiles, rust, wood, dirt, water and fog.

use super::*;

#[derive(Clone, Copy, Default)]
pub struct Px {
	/// sRGB colour, 0..1.
	pub color:  Vec3,
	/// 0 = deepest pit, 1 = highest.
	pub height: f32,
	pub rough:  f32,
	pub metal:  f32
}

pub struct Pbr {
	pub albedo: Image,
	pub normal: Image,
	/// Roughness in G, metallic in B (Bevy's layout).
	pub mr:     Image,
	/// Parallax depth (1 - height).
	pub depth:  Image
}

/// Bake a tileable square texture set. `bump` scales the normal map strength.
pub fn bake(
	n: usize,
	bump: f32,
	f: impl Fn(f32, f32) -> Px + Sync
) -> Pbr {
	let px = par_grid(n, n, |x, y| f((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32));
	let mut albedo = Vec::with_capacity(n * n * 4);
	let mut mr = Vec::with_capacity(n * n * 4);
	let mut depth = Vec::with_capacity(n * n);
	for p in &px {
		let c = p.color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
		albedo.extend_from_slice(&[c.x as u8, c.y as u8, c.z as u8, 255]);
		mr.extend_from_slice(&[
			0,
			(p.rough.clamp(0.0, 1.0) * 255.0) as u8,
			(p.metal.clamp(0.0, 1.0) * 255.0) as u8,
			255
		]);
		depth.push(((1.0 - p.height).clamp(0.0, 1.0) * 255.0) as u8);
	}
	let s = bump * n as f32 / 256.0;
	let normal: Vec<u8> = par_grid(n, n, |x, y| {
		let h = |xx: isize, yy: isize| {
			px[(yy.rem_euclid(n as isize) as usize) * n + xx.rem_euclid(n as isize) as usize].height
		};
		let (x, y) = (x as isize, y as isize);
		let dx = (h(x + 1, y) - h(x - 1, y)) * 0.5 * s;
		let dy = (h(x, y + 1) - h(x, y - 1)) * 0.5 * s;
		let nrm = Vec3::new(-dx, -dy, 1.0).normalize();
		let e = (nrm * 0.5 + 0.5) * 255.0;
		[e.x as u8, e.y as u8, e.z as u8, 255u8]
	})
	.into_iter()
	.flatten()
	.collect();
	Pbr {
		albedo: with_mips(n, n, 4, albedo, TextureFormat::Rgba8UnormSrgb),
		normal: with_mips(n, n, 4, normal, TextureFormat::Rgba8Unorm),
		mr:     with_mips(n, n, 4, mr, TextureFormat::Rgba8Unorm),
		depth:  with_mips(n, n, 1, depth, TextureFormat::R8Unorm)
	}
}

/// Raw cast concrete: aggregate, pores, formwork lines, efflorescence, water streaks.
pub fn concrete_px(
	u: f32,
	v: f32,
	seed: u32
) -> Px {
	let base = fbm2(u, v, 4, 6, seed);
	let fine = fbm2(u, v, 32, 3, seed + 7);
	// Aggregate: small stones of varied tone.
	let (f1, _, id) = worley2(u, v, 70, seed + 11);
	let stone = smoothstep(0.42, 0.3, f1) * 0.55;
	// Pores / bug holes.
	let pore = smoothstep(0.86, 0.9, vnoise2(u * 220.0, v * 220.0, 220, 220, seed + 13));
	// Formwork board seams every eighth of the tile.
	let board = (v * 8.0).fract();
	let seam = smoothstep(0.03, 0.0, board.min(1.0 - board)) * 0.6;
	// Efflorescence: white salt bloom.
	let salt = smoothstep(0.62, 0.78, fbm2(u, v, 3, 5, seed + 17)) * smoothstep(0.4, 0.7, fine);
	// Vertical water streaks.
	let streak = smoothstep(0.55, 0.85, fbm2a(u, v, 24, 2, 4, seed + 19)) * fbm2(u, v, 2, 2, seed + 23);

	let mut c = Vec3::new(0.5, 0.49, 0.47) * (0.78 + 0.35 * base) * (0.92 + 0.16 * fine);
	c = c.lerp(Vec3::splat(0.35 + 0.45 * id), stone);
	c *= 1.0 - 0.6 * pore - 0.25 * seam;
	c = c.lerp(Vec3::new(0.3, 0.26, 0.2), streak * 0.55);
	c = c.lerp(Vec3::new(0.86, 0.86, 0.83), salt * 0.6);

	let height = 0.55 + 0.25 * fine + 0.1 * stone - 0.45 * pore - 0.2 * seam;
	Px {
		color: c,
		height,
		rough: 0.92 - 0.15 * streak + 0.05 * salt,
		metal: 0.0
	}
}

/// Painted plaster over concrete, peeling and water damaged.
pub fn painted_wall(
	seed: u32,
	paint: Vec3
) -> Pbr {
	bake(1024, 3.0, move |u, v| {
		let con = concrete_px(u, v, seed + 1);
		let peel_n = fbm2(u, v, 2, 6, seed + 2) + 0.14 * (fbm2(u, v, 16, 3, seed + 3) - 0.5);
		let peel = smoothstep(0.555, 0.565, peel_n); // 1 = paint gone
		let edge = smoothstep(0.52, 0.555, peel_n) * (1.0 - peel); // curling rim
		let spall = smoothstep(0.67, 0.69, peel_n); // plaster gone too, concrete showing
		let dirt = fbm2(u, v, 2, 5, seed + 4);
		let streak =
			smoothstep(0.5, 0.85, fbm2a(u, v, 20, 2, 4, seed + 5)) * smoothstep(0.35, 0.65, fbm2(u, v, 2, 3, seed + 6));
		let tide = {
			// Brown tide rings of old leaks.
			let r = fbm2(u, v, 2, 4, seed + 8);
			let ring = ((r * 9.0).fract() - 0.5).abs();
			smoothstep(0.06, 0.0, ring) * smoothstep(0.45, 0.6, r)
		};
		let (c1, c2, _) = worley2(u, v, 5, seed + 9);
		let crack = smoothstep(0.018, 0.0, c2 - c1) * smoothstep(0.6, 0.72, fbm2(u, v, 4, 3, seed + 10));
		let mould = smoothstep(0.7, 0.8, fbm2(u, v, 6, 5, seed + 12)) * smoothstep(0.5, 0.7, dirt);

		let mut paint_c = paint * (0.9 + 0.15 * fbm2(u, v, 8, 4, seed + 14));
		paint_c = paint_c.lerp(Vec3::new(0.55, 0.5, 0.38), smoothstep(0.4, 0.8, dirt) * 0.35); // yellowing
																							   // Under the paint: a beige-brown plaster coat, then the concrete.
		let plaster = Vec3::new(0.7, 0.6, 0.47) * (0.85 + 0.25 * fbm2(u, v, 12, 3, seed + 16));
		let mut c = paint_c.lerp(plaster, peel);
		c = c.lerp(con.color * 0.75, spall);
		c *= 1.0 - 0.35 * edge;
		c = c.lerp(Vec3::new(0.32, 0.25, 0.16), streak * 0.6);
		c = c.lerp(Vec3::new(0.38, 0.28, 0.15), tide * 0.45);
		c = c.lerp(Vec3::new(0.07, 0.09, 0.05), mould * 0.85);
		c *= 1.0 - 0.7 * crack;

		let mut height = 0.62 + 0.02 * fbm2(u, v, 32, 2, seed + 15);
		height = height * (1.0 - peel) + (0.42 + con.height * 0.12) * peel;
		height = height * (1.0 - spall) + (0.12 + con.height * 0.2) * spall;
		height += 0.07 * edge;
		height -= 0.25 * crack;
		let rough = (0.72 * (1.0 - peel) + con.rough * peel) - 0.2 * streak + 0.1 * mould;
		Px {
			color: c,
			height,
			rough,
			metal: 0.0
		}
	})
}

/// Worn floor slab broken into polygonal plates: dark dirt-filled cracks with
/// chipped edges, a few sunken pieces, dust, stains and damp patches.
pub fn floor(seed: u32) -> Pbr {
	bake(1024, 2.5, move |u, v| {
		let con = concrete_px(u, v, seed);
		// Warp the lookup so cracks wander instead of running straight.
		let wu = u + 0.025 * (fbm2(u, v, 8, 3, seed + 20) - 0.5);
		let wv = v + 0.025 * (fbm2(u, v, 8, 3, seed + 21) - 0.5);
		let (a1, a2, plate) = worley2(wu, wv, 5, seed + 4);
		let (b1, b2, _) = worley2(wu, wv, 11, seed + 7);
		let width_main = 0.012 + 0.02 * fbm2(u, v, 6, 2, seed + 8);
		let crack_main = smoothstep(width_main, width_main * 0.3, a2 - a1);
		let minor_mask = smoothstep(0.4, 0.6, fbm2(u, v, 3, 3, seed + 5));
		let crack_minor = smoothstep(0.012, 0.003, b2 - b1) * minor_mask;
		let crack = crack_main.max(crack_minor * 0.8);
		let chip = smoothstep(width_main * 2.2, width_main, a2 - a1)
			* (1.0 - crack_main)
			* smoothstep(0.45, 0.7, vnoise2(u * 90.0, v * 90.0, 90, 90, seed + 9));
		let sunk = if plate > 0.82 { 1.0 } else { 0.0 };
		let stain = smoothstep(0.55, 0.75, fbm2(u, v, 3, 5, seed + 1));
		let dust = fbm2(u, v, 5, 5, seed + 2);
		let damp = smoothstep(0.62, 0.68, fbm2(u, v, 2, 5, seed + 3));
		let grit = smoothstep(0.8, 0.85, vnoise2(u * 300.0, v * 300.0, 300, 300, seed + 6));
		let mut c = Vec3::new(0.64, 0.64, 0.62)
			* (0.82 + 0.3 * fbm2(u, v, 4, 5, seed + 10))
			* (con.color.x / 0.5).clamp(0.85, 1.1);
		c *= 0.94 + 0.12 * plate; // each plate weathered differently
		c = c.lerp(Vec3::new(0.7, 0.66, 0.58), smoothstep(0.45, 0.8, dust) * 0.45);
		c = c.lerp(Vec3::new(0.25, 0.24, 0.22), stain * 0.5);
		c = c.lerp(Vec3::new(0.78, 0.77, 0.74), chip * 0.6);
		c *= 1.0 - 0.4 * damp - 0.12 * sunk;
		c = c.lerp(Vec3::new(0.11, 0.09, 0.07), crack);
		c = c.lerp(Vec3::new(0.32, 0.29, 0.25), grit);
		let height = 0.55 + con.height * 0.25 - 0.55 * crack - 0.15 * chip - 0.12 * sunk + 0.06 * grit;
		Px {
			color: c,
			height,
			rough: con.rough - 0.45 * damp - 0.1 * stain + 0.05 * crack,
			metal: 0.0
		}
	})
}

pub fn raw_concrete(seed: u32) -> Pbr {
	bake(1024, 3.0, move |u, v| concrete_px(u, v, seed))
}

/// Mineral-fibre drop-ceiling tile. `stain` 0..1 adds leak rings and mould.
pub fn ceiling_tile(
	seed: u32,
	stain: f32
) -> Pbr {
	let mut r = Rng::new(seed as u64);
	let (cx, cy, rad) = (r.range(0.25, 0.75), r.range(0.25, 0.75), r.range(0.25, 0.5));
	bake(256, 1.5, move |u, v| {
		let fis = (vnoise2(u * 18.0, v * 40.0, 18, 40, seed) - 0.5).abs();
		let fissure = smoothstep(0.04, 0.0, fis);
		let pin = smoothstep(0.9, 0.95, vnoise2(u * 120.0, v * 120.0, 120, 120, seed + 1));
		let bevel = smoothstep(0.03, 0.0, u.min(1.0 - u).min(v.min(1.0 - v)));
		let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt() / rad + 0.35 * (fbm2(u, v, 4, 4, seed + 2) - 0.5);
		let inside = smoothstep(1.0, 0.9, d) * stain;
		let rings = smoothstep(0.12, 0.0, ((d * 6.0).fract() - 0.5).abs()) * inside;
		let rim = smoothstep(0.08, 0.0, (d - 0.95).abs()) * stain;
		let mould = smoothstep(0.72, 0.8, fbm2(u, v, 8, 4, seed + 3)) * stain * stain;
		let mut c = Vec3::new(0.8, 0.78, 0.72) * (0.93 + 0.1 * fbm2(u, v, 8, 3, seed + 4));
		c = c.lerp(Vec3::new(0.62, 0.5, 0.32), inside * 0.6);
		c = c.lerp(Vec3::new(0.45, 0.33, 0.18), (rings * 0.25 + rim * 0.35).min(1.0));
		c = c.lerp(Vec3::new(0.12, 0.13, 0.08), mould);
		c *= 1.0 - 0.3 * fissure - 0.4 * pin - 0.2 * bevel;
		Px {
			color:  c,
			height: 0.7 - 0.3 * fissure - 0.4 * pin - 0.3 * bevel,
			rough:  0.95,
			metal:  0.0
		}
	})
}

/// Rusted steel with flaking paint left in patches.
pub fn rust(
	seed: u32,
	paint: Vec3
) -> Pbr {
	bake(512, 2.5, move |u, v| {
		let n = fbm2(u, v, 4, 6, seed);
		let painted = smoothstep(0.58, 0.6, fbm2(u, v, 3, 5, seed + 1));
		let pit = smoothstep(0.75, 0.85, fbm2(u, v, 32, 3, seed + 2));
		let rust_c = Vec3::new(0.42, 0.2, 0.08)
			.lerp(Vec3::new(0.22, 0.12, 0.06), n)
			.lerp(Vec3::new(0.6, 0.35, 0.15), pit * 0.5);
		let c = rust_c.lerp(paint * (0.85 + 0.2 * n), painted);
		Px {
			color:  c,
			height: 0.5 + 0.3 * n + 0.2 * painted - 0.3 * pit,
			rough:  0.9 - 0.35 * painted,
			metal:  0.25 * painted
		}
	})
}

/// Grey weathered wood, grain along U.
pub fn wood(seed: u32) -> Pbr {
	bake(512, 2.0, move |u, v| {
		let grain = fbm2a(u, v, 2, 48, 5, seed);
		let rings = ((grain * 14.0).fract() - 0.5).abs();
		let knot = smoothstep(0.75, 0.8, fbm2(u, v, 3, 3, seed + 1));
		let rot = smoothstep(0.6, 0.75, fbm2(u, v, 4, 4, seed + 2));
		let mut c = Vec3::new(0.46, 0.4, 0.33) * (0.75 + 0.4 * grain);
		c *= 1.0 - 0.25 * smoothstep(0.1, 0.0, rings);
		c = c.lerp(Vec3::new(0.18, 0.14, 0.1), knot.max(rot * 0.7));
		Px {
			color:  c,
			height: 0.5 + 0.3 * grain - 0.2 * smoothstep(0.08, 0.0, rings),
			rough:  0.88,
			metal:  0.0
		}
	})
}

/// Outdoor ground: dirt, gravel, dead grass.
pub fn dirt(seed: u32) -> Pbr {
	bake(1024, 3.0, move |u, v| {
		let n = fbm2(u, v, 4, 6, seed);
		let (f1, _, id) = worley2(u, v, 60, seed + 1);
		let stone = smoothstep(0.35, 0.2, f1) * smoothstep(0.4, 0.6, fbm2(u, v, 3, 3, seed + 2));
		let grass = smoothstep(0.55, 0.7, fbm2(u, v, 3, 5, seed + 3))
			* smoothstep(0.3, 0.7, vnoise2(u * 400.0, v * 90.0, 400, 90, seed + 4));
		let mut c = Vec3::new(0.36, 0.3, 0.22) * (0.7 + 0.5 * n);
		c = c.lerp(Vec3::splat(0.35 + 0.3 * id), stone);
		c = c.lerp(Vec3::new(0.48, 0.44, 0.26), grass * 0.8);
		Px {
			color:  c,
			height: 0.4 + 0.3 * n + 0.3 * stone,
			rough:  0.95,
			metal:  0.0
		}
	})
}

/// Tileable ripple normal map for water.
pub fn water_normal(seed: u32) -> Image {
	bake(512, 1.2, move |u, v| {
		let h = fbm2(u, v, 6, 4, seed) * 0.7 + fbm2(u, v, 14, 3, seed + 1) * 0.3;
		Px {
			color:  Vec3::ONE,
			height: h,
			rough:  0.0,
			metal:  0.0
		}
	})
	.normal
}

/// 3D noise for patchy dust in the volumetric fog.
pub fn fog_density(
	n: usize,
	seed: u32
) -> Image {
	let mut data = Vec::with_capacity(n * n * n);
	for z in 0..n {
		for y in 0..n {
			for x in 0..n {
				let (fx, fy, fz) = (x as f32 / n as f32, y as f32 / n as f32, z as f32 / n as f32);
				let mut s = 0.0;
				let mut amp = 1.0;
				let mut norm = 0.0;
				for o in 0..4 {
					let p = 4 << o;
					s += amp * vnoise3(fx * p as f32, fy * p as f32, fz * p as f32, p, seed + o as u32);
					norm += amp;
					amp *= 0.5;
				}
				let d = smoothstep(0.25, 0.75, s / norm);
				data.push((40.0 + d * 215.0) as u8);
			}
		}
	}
	let mut img = Image::new(
		Extent3d {
			width:                 n as u32,
			height:                n as u32,
			depth_or_array_layers: n as u32
		},
		TextureDimension::D3,
		data,
		TextureFormat::R8Unorm,
		RenderAssetUsages::default()
	);
	img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
		address_mode_u: ImageAddressMode::Repeat,
		address_mode_v: ImageAddressMode::Repeat,
		address_mode_w: ImageAddressMode::Repeat,
		..ImageSamplerDescriptor::linear()
	});
	img
}
