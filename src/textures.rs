//! Procedural textures, generated at startup: tileable noise, PBR texture sets
//! (albedo / normal / roughness / depth) for worn concrete, peeling paint,
//! stained ceiling tiles, rust, wood and dirt, plus alpha decals for graffiti,
//! water stains, mould and flood tide-lines.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

// ============================================================================
// Random numbers and noise
// ============================================================================

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    /// A whole number in 0..n.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.f() * n as f32) as usize).min(n.saturating_sub(1))
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    /// Uniform random rotation.
    pub fn rot(&mut self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.range(0.0, TAU), self.range(0.0, TAU), self.range(0.0, TAU))
    }
}

#[inline]
pub fn hash(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ (z as u32).wrapping_mul(0xCB1A_B31F)
        ^ seed.wrapping_mul(0x9E37_79B9);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Periodic value noise, 0..1. Periods are in lattice cells.
pub fn vnoise2(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (fade(x - xi as f32), fade(y - yi as f32));
    let w = |a: i32, p: i32| a.rem_euclid(p.max(1));
    let h = |dx: i32, dy: i32| hash(w(xi + dx, px), w(yi + dy, py), 0, seed);
    let a = h(0, 0) + (h(1, 0) - h(0, 0)) * fx;
    let b = h(0, 1) + (h(1, 1) - h(0, 1)) * fx;
    a + (b - a) * fy
}

/// Tileable fractal noise over a 0..1 tile, 0..1 output.
pub fn fbm2(u: f32, v: f32, period: i32, octaves: u32, seed: u32) -> f32 {
    fbm2a(u, v, period, period, octaves, seed)
}

/// Anisotropic version: different base periods in u and v (for streaks).
pub fn fbm2a(u: f32, v: f32, px: i32, py: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    let (mut px, mut py) = (px, py);
    for o in 0..octaves {
        sum += amp * vnoise2(u * px as f32, v * py as f32, px, py, seed.wrapping_add(o * 101));
        norm += amp;
        amp *= 0.5;
        px *= 2;
        py *= 2;
    }
    sum / norm
}

/// Periodic cellular noise: (nearest distance, second nearest, id of nearest cell).
pub fn worley2(u: f32, v: f32, cells: i32, seed: u32) -> (f32, f32, f32) {
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2, mut id) = (9.0f32, 9.0f32, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (xi + dx, yi + dy);
            let (wx, wy) = (cx.rem_euclid(cells), cy.rem_euclid(cells));
            let px = cx as f32 + hash(wx, wy, 1, seed);
            let py = cy as f32 + hash(wx, wy, 2, seed);
            let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = hash(wx, wy, 3, seed);
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id)
}

pub fn vnoise3(x: f32, y: f32, z: f32, p: i32, seed: u32) -> f32 {
    let (xi, yi, zi) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let (fx, fy, fz) = (fade(x - xi as f32), fade(y - yi as f32), fade(z - zi as f32));
    let w = |a: i32| a.rem_euclid(p);
    let h = |dx, dy, dz| hash(w(xi + dx), w(yi + dy), w(zi + dz), seed);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = l(h(0, 0, 0), h(1, 0, 0), fx);
    let x10 = l(h(0, 1, 0), h(1, 1, 0), fx);
    let x01 = l(h(0, 0, 1), h(1, 0, 1), fx);
    let x11 = l(h(0, 1, 1), h(1, 1, 1), fx);
    l(l(x00, x10, fy), l(x01, x11, fy), fz)
}

// ============================================================================
// Image helpers
// ============================================================================

/// Build an image with a full box-filtered mip chain. `channels` is 4 or 1.
pub fn with_mips(w: usize, h: usize, channels: usize, data: Vec<u8>, format: TextureFormat) -> Image {
    let mut img = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data.clone(),
        format,
        RenderAssetUsages::default(),
    );
    let srgb = format.is_srgb();
    let to_lin = |b: u8| if srgb { (b as f32 / 255.0).powf(2.2) } else { b as f32 / 255.0 };
    let to_byte = |f: f32| if srgb { (f.powf(1.0 / 2.2) * 255.0 + 0.5) as u8 } else { (f * 255.0 + 0.5) as u8 };

    let mut all = data;
    let mut level: Vec<u8> = all.clone();
    let (mut lw, mut lh) = (w, h);
    let mut count = 1;
    while lw > 1 || lh > 1 {
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        let mut next = vec![0u8; nw * nh * channels];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..channels {
                    let at = |xx: usize, yy: usize| {
                        let v = level[((yy.min(lh - 1)) * lw + xx.min(lw - 1)) * channels + c];
                        // Alpha is always linear.
                        if c == 3 { v as f32 / 255.0 } else { to_lin(v) }
                    };
                    let s = (at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1)) * 0.25;
                    next[(y * nw + x) * channels + c] = if c == 3 { (s * 255.0 + 0.5) as u8 } else { to_byte(s) };
                }
            }
        }
        all.extend_from_slice(&next);
        level = next;
        lw = nw;
        lh = nh;
        count += 1;
    }
    img.data = Some(all);
    img.texture_descriptor.mip_level_count = count;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 16,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

/// Same, but clamped at the edges (decals).
pub fn with_mips_clamped(w: usize, h: usize, data: Vec<u8>) -> Image {
    let mut img = with_mips(w, h, 4, data, TextureFormat::Rgba8UnormSrgb);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        anisotropy_clamp: 16,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

/// Evaluate `f(x, y)` for every pixel of a w*h grid on all cores.
fn par_grid<T: Send + Default + Clone>(w: usize, h: usize, f: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let mut out = vec![T::default(); w * h];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let rows_per = h.div_ceil(threads);
    std::thread::scope(|s| {
        for (i, chunk) in out.chunks_mut(rows_per * w).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (j, px) in chunk.iter_mut().enumerate() {
                    let idx = i * rows_per * w + j;
                    *px = f(idx % w, idx / w);
                }
            });
        }
    });
    out
}

// ============================================================================
// PBR texture sets
// ============================================================================

#[derive(Clone, Copy, Default)]
pub struct Px {
    /// sRGB colour, 0..1.
    pub color: Vec3,
    /// 0 = deepest pit, 1 = highest.
    pub height: f32,
    pub rough: f32,
    pub metal: f32,
}

pub struct Pbr {
    pub albedo: Image,
    pub normal: Image,
    /// Roughness in G, metallic in B (Bevy's layout).
    pub mr: Image,
    /// Parallax depth (1 - height).
    pub depth: Image,
}

/// Bake a tileable square texture set. `bump` scales the normal map strength.
pub fn bake(n: usize, bump: f32, f: impl Fn(f32, f32) -> Px + Sync) -> Pbr {
    let px = par_grid(n, n, |x, y| f((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32));
    let mut albedo = Vec::with_capacity(n * n * 4);
    let mut mr = Vec::with_capacity(n * n * 4);
    let mut depth = Vec::with_capacity(n * n);
    for p in &px {
        let c = p.color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
        albedo.extend_from_slice(&[c.x as u8, c.y as u8, c.z as u8, 255]);
        mr.extend_from_slice(&[0, (p.rough.clamp(0.0, 1.0) * 255.0) as u8, (p.metal.clamp(0.0, 1.0) * 255.0) as u8, 255]);
        depth.push(((1.0 - p.height).clamp(0.0, 1.0) * 255.0) as u8);
    }
    let s = bump * n as f32 / 256.0;
    let normal: Vec<u8> = par_grid(n, n, |x, y| {
        let h = |xx: isize, yy: isize| px[(yy.rem_euclid(n as isize) as usize) * n + xx.rem_euclid(n as isize) as usize].height;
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
        mr: with_mips(n, n, 4, mr, TextureFormat::Rgba8Unorm),
        depth: with_mips(n, n, 1, depth, TextureFormat::R8Unorm),
    }
}

/// Raw cast concrete: aggregate, pores, formwork lines, efflorescence, water streaks.
pub fn concrete_px(u: f32, v: f32, seed: u32) -> Px {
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
    Px { color: c, height, rough: 0.92 - 0.15 * streak + 0.05 * salt, metal: 0.0 }
}

/// Painted plaster over concrete, peeling and water damaged.
pub fn painted_wall(seed: u32, paint: Vec3) -> Pbr {
    bake(1024, 3.0, move |u, v| {
        let con = concrete_px(u, v, seed + 1);
        let peel_n = fbm2(u, v, 2, 6, seed + 2) + 0.14 * (fbm2(u, v, 16, 3, seed + 3) - 0.5);
        let peel = smoothstep(0.555, 0.565, peel_n); // 1 = paint gone
        let edge = smoothstep(0.52, 0.555, peel_n) * (1.0 - peel); // curling rim
        let spall = smoothstep(0.67, 0.69, peel_n); // plaster gone too, concrete showing
        let dirt = fbm2(u, v, 2, 5, seed + 4);
        let streak = smoothstep(0.5, 0.85, fbm2a(u, v, 20, 2, 4, seed + 5)) * smoothstep(0.35, 0.65, fbm2(u, v, 2, 3, seed + 6));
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
        Px { color: c, height, rough, metal: 0.0 }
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
        let chip = smoothstep(width_main * 2.2, width_main, a2 - a1) * (1.0 - crack_main)
            * smoothstep(0.45, 0.7, vnoise2(u * 90.0, v * 90.0, 90, 90, seed + 9));
        let sunk = if plate > 0.82 { 1.0 } else { 0.0 };
        let stain = smoothstep(0.55, 0.75, fbm2(u, v, 3, 5, seed + 1));
        let dust = fbm2(u, v, 5, 5, seed + 2);
        let damp = smoothstep(0.62, 0.68, fbm2(u, v, 2, 5, seed + 3));
        let grit = smoothstep(0.8, 0.85, vnoise2(u * 300.0, v * 300.0, 300, 300, seed + 6));
        let mut c = Vec3::new(0.64, 0.64, 0.62) * (0.82 + 0.3 * fbm2(u, v, 4, 5, seed + 10)) * (con.color.x / 0.5).clamp(0.85, 1.1);
        c *= 0.94 + 0.12 * plate; // each plate weathered differently
        c = c.lerp(Vec3::new(0.7, 0.66, 0.58), smoothstep(0.45, 0.8, dust) * 0.45);
        c = c.lerp(Vec3::new(0.25, 0.24, 0.22), stain * 0.5);
        c = c.lerp(Vec3::new(0.78, 0.77, 0.74), chip * 0.6);
        c *= 1.0 - 0.4 * damp - 0.12 * sunk;
        c = c.lerp(Vec3::new(0.11, 0.09, 0.07), crack);
        c = c.lerp(Vec3::new(0.32, 0.29, 0.25), grit);
        let height = 0.55 + con.height * 0.25 - 0.55 * crack - 0.15 * chip - 0.12 * sunk + 0.06 * grit;
        Px { color: c, height, rough: con.rough - 0.45 * damp - 0.1 * stain + 0.05 * crack, metal: 0.0 }
    })
}

pub fn raw_concrete(seed: u32) -> Pbr {
    bake(1024, 3.0, move |u, v| concrete_px(u, v, seed))
}

/// Mineral-fibre drop-ceiling tile. `stain` 0..1 adds leak rings and mould.
pub fn ceiling_tile(seed: u32, stain: f32) -> Pbr {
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
        Px { color: c, height: 0.7 - 0.3 * fissure - 0.4 * pin - 0.3 * bevel, rough: 0.95, metal: 0.0 }
    })
}

/// Rusted steel with flaking paint left in patches.
pub fn rust(seed: u32, paint: Vec3) -> Pbr {
    bake(512, 2.5, move |u, v| {
        let n = fbm2(u, v, 4, 6, seed);
        let painted = smoothstep(0.58, 0.6, fbm2(u, v, 3, 5, seed + 1));
        let pit = smoothstep(0.75, 0.85, fbm2(u, v, 32, 3, seed + 2));
        let rust_c = Vec3::new(0.42, 0.2, 0.08).lerp(Vec3::new(0.22, 0.12, 0.06), n).lerp(Vec3::new(0.6, 0.35, 0.15), pit * 0.5);
        let c = rust_c.lerp(paint * (0.85 + 0.2 * n), painted);
        Px { color: c, height: 0.5 + 0.3 * n + 0.2 * painted - 0.3 * pit, rough: 0.9 - 0.35 * painted, metal: 0.25 * painted }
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
        Px { color: c, height: 0.5 + 0.3 * grain - 0.2 * smoothstep(0.08, 0.0, rings), rough: 0.88, metal: 0.0 }
    })
}

/// Outdoor ground: dirt, gravel, dead grass.
pub fn dirt(seed: u32) -> Pbr {
    bake(1024, 3.0, move |u, v| {
        let n = fbm2(u, v, 4, 6, seed);
        let (f1, _, id) = worley2(u, v, 60, seed + 1);
        let stone = smoothstep(0.35, 0.2, f1) * smoothstep(0.4, 0.6, fbm2(u, v, 3, 3, seed + 2));
        let grass = smoothstep(0.55, 0.7, fbm2(u, v, 3, 5, seed + 3)) * smoothstep(0.3, 0.7, vnoise2(u * 400.0, v * 90.0, 400, 90, seed + 4));
        let mut c = Vec3::new(0.36, 0.3, 0.22) * (0.7 + 0.5 * n);
        c = c.lerp(Vec3::splat(0.35 + 0.3 * id), stone);
        c = c.lerp(Vec3::new(0.48, 0.44, 0.26), grass * 0.8);
        Px { color: c, height: 0.4 + 0.3 * n + 0.3 * stone, rough: 0.95, metal: 0.0 }
    })
}

/// Tileable ripple normal map for water.
pub fn water_normal(seed: u32) -> Image {
    bake(512, 1.2, move |u, v| {
        let h = fbm2(u, v, 6, 4, seed) * 0.7 + fbm2(u, v, 14, 3, seed + 1) * 0.3;
        Px { color: Vec3::ONE, height: h, rough: 0.0, metal: 0.0 }
    })
    .normal
}

/// 3D noise for patchy dust in the volumetric fog.
pub fn fog_density(n: usize, seed: u32) -> Image {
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
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: n as u32 },
        TextureDimension::D3,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

// ============================================================================
// Decals (RGBA with alpha, clamped)
// ============================================================================

fn decal(w: usize, h: usize, f: impl Fn(f32, f32) -> [f32; 4] + Sync) -> Image {
    let data: Vec<u8> = par_grid(w, h, |x, y| {
        let p = f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        [
            (p[0].clamp(0.0, 1.0) * 255.0) as u8,
            (p[1].clamp(0.0, 1.0) * 255.0) as u8,
            (p[2].clamp(0.0, 1.0) * 255.0) as u8,
            (p[3].clamp(0.0, 1.0) * 255.0) as u8,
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
        let streak = streak_w * smoothstep(0.15, 0.3, v) * smoothstep(1.0, 0.45 + 0.3 * vnoise2(u * 30.0, 3.0, 30, 1, seed + 2), v)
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
        let spot = smoothstep(0.35 * id + 0.15, 0.05, f1) * smoothstep(0.3, 0.7, fbm2(u, v, 8, 3, seed + 2) + cluster * 0.4);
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
        let crust = smoothstep(0.025, 0.0, (v - line).abs()) * (0.6 + 0.4 * vnoise2(u * 200.0, v * 20.0, 200, 20, seed + 1));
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

/// A colourful bubble-letter graffiti piece: drop shadow, thick dark outline,
/// top-to-bottom gradient fill, white highlight, overspray, worn by the wall.
pub fn graffiti_piece(text: &str, top: Vec3, bottom: Vec3, outline: Vec3, shadow: Vec3, seed: u32) -> Image {
    let (w, h) = (1024usize, 400usize);
    let mut rng = Rng::new(seed as u64);
    let cap = h as f32 * 0.46;
    let letter_w = cap * 0.62;
    let gap = cap * 0.08;
    let chars: Vec<char> = text.chars().collect();
    let total: f32 = chars.iter().map(|c| if *c == ' ' { cap * 0.35 } else { letter_w + gap }).sum();
    let scale = ((w as f32 * 0.82) / total).min(1.0);
    let (cap, letter_w, gap) = (cap * scale, letter_w * scale, gap * scale);
    let radius = cap * 0.15;
    let mut segs: Vec<(Vec2, Vec2)> = Vec::new();
    let mut x = (w as f32 - total * scale) * 0.5 + radius;
    let base_y = h as f32 * 0.5 - cap * 0.5;
    for (i, c) in chars.iter().enumerate() {
        if *c == ' ' {
            x += cap * 0.35;
            continue;
        }
        // Letters bounce up and down and lean a little each way.
        let ly = base_y + (i as f32 * 1.7 + seed as f32).sin() * cap * 0.08;
        let lean = rng.range(-0.15, 0.15);
        for stroke in glyph(*c) {
            let pts: Vec<Vec2> = stroke
                .iter()
                .map(|&(gx, gy)| Vec2::new(x + gx * letter_w + (0.5 - gy) * lean * cap, ly + gy * cap))
                .collect();
            for p in pts.windows(2) {
                segs.push((p[0], p[1]));
            }
        }
        x += letter_w + gap;
    }
    let sdf = move |p: Vec2| -> f32 {
        let mut d = f32::MAX;
        for &(a, b) in &segs {
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            d = d.min((p - (a + ab * t)).length());
        }
        d - radius
    };
    let shadow_off = Vec2::new(radius * 0.55, radius * 0.45);
    let hl_off = Vec2::new(-radius * 0.35, -radius * 0.4);
    let outline_w = radius * 0.32;
    decal(w, h, move |u, v| {
        let p = Vec2::new(u * w as f32, v * h as f32);
        let d = sdf(p);
        if d > radius * 2.5 {
            // Far from the letters: only sparse overspray.
            let s = hash(p.x as i32, p.y as i32, 5, seed);
            let a = smoothstep(0.985, 1.0, s) * 0.5 * (-(d - radius * 2.5) / (radius * 3.0)).exp();
            return [outline.x, outline.y, outline.z, a];
        }
        let soft = 1.5;
        let ds = sdf(p - shadow_off);
        let a_shadow = smoothstep(outline_w + soft, outline_w - soft, ds);
        let a_out = smoothstep(outline_w + soft, outline_w - soft, d);
        let a_fill = smoothstep(soft, -soft, d);
        let dh = sdf(p - hl_off) + radius * 0.72;
        let a_hl = smoothstep(soft, -soft, dh) * a_fill * smoothstep(-radius * 0.2, 0.0, d - radius * -0.9);
        let gy = ((v - 0.25) / 0.5).clamp(0.0, 1.0);
        let fill = top.lerp(bottom, gy) * (0.9 + 0.2 * fbm2(u, v, 20, 3, seed + 2));
        let mut c = shadow;
        let mut a = a_shadow;
        c = c.lerp(outline, a_out);
        a = a.max(a_out);
        c = c.lerp(fill, a_fill);
        c = c.lerp(Vec3::splat(0.95), a_hl * 0.85);
        let wear = smoothstep(0.22, 0.42, fbm2(u, v, 6, 5, seed + 1)) * (0.75 + 0.25 * fbm2(u, v, 32, 2, seed + 3));
        [c.x, c.y, c.z, a * wear]
    })
}

/// A clump of weeds as a few double-sided triangle blades (meshes in local space).
pub fn weed_blades(rng: &mut Rng, height: f32) -> Vec<(Vec3, Vec3, Vec3)> {
    let n = 5 + (rng.f() * 8.0) as usize;
    (0..n)
        .map(|_| {
            let a = rng.range(0.0, TAU);
            let base = Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(0.0, 0.08);
            let lean = Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(0.05, 0.4) * height;
            let h = height * rng.range(0.4, 1.0);
            let side = Vec3::new(-a.sin(), 0.0, a.cos()) * rng.range(0.012, 0.03);
            (base - side, base + side, base + lean + Vec3::Y * h)
        })
        .collect()
}

/// Spray-painted text with overspray, drips, an optional outline and wear.
pub fn graffiti(text: &str, fill: Vec3, outline: Option<Vec3>, drippy: bool, weight: f32, seed: u32) -> Image {
    let (w, h) = (1024usize, 384usize);
    let mut rng = Rng::new(seed as u64);

    // Lay out the strokes in pixel space.
    let cap = h as f32 * 0.5;
    let letter_w = cap * 0.72;
    let gap = cap * 0.16;
    let chars: Vec<char> = text.chars().collect();
    let total: f32 = chars.iter().map(|c| if *c == ' ' { cap * 0.45 } else { letter_w + gap }).sum();
    let scale = ((w as f32 * 0.9) / total).min(1.0);
    let (cap, letter_w, gap) = (cap * scale, letter_w * scale, gap * scale);
    let radius = cap * 0.075 * weight;
    let slant = 0.22;

    let mut segs: Vec<(Vec2, Vec2, f32)> = Vec::new();
    let mut x = (w as f32 - total * scale) * 0.5;
    let base_y = h as f32 * 0.5 - cap * 0.5;
    for c in &chars {
        if *c == ' ' {
            x += cap * 0.45;
            continue;
        }
        let lw = letter_w * rng.range(0.9, 1.1);
        let lh = cap * rng.range(0.92, 1.1);
        let ly = base_y + rng.range(-0.06, 0.06) * cap;
        for stroke in glyph(*c) {
            let pts: Vec<Vec2> = stroke
                .iter()
                .map(|&(gx, gy)| {
                    let jx = rng.range(-0.04, 0.04);
                    let jy = rng.range(-0.04, 0.04);
                    let px = x + (gx + jx) * lw + (1.0 - gy) * slant * lh;
                    Vec2::new(px, ly + (gy + jy) * lh)
                })
                .collect();
            for p in pts.windows(2) {
                segs.push((p[0], p[1], radius * rng.range(0.85, 1.1)));
            }
            // Drips from the lowest point of some strokes.
            if drippy && rng.chance(0.55) {
                let low = pts.iter().copied().fold(pts[0], |a, b| if b.y > a.y { b } else { a });
                let len = cap * rng.range(0.1, 0.9);
                let r = radius * rng.range(0.22, 0.38);
                let end = low + Vec2::new(rng.range(-2.0, 2.0), len);
                segs.push((low, end, r));
                segs.push((end, end + Vec2::new(0.0, 0.5), r * 1.6));
            }
        }
        x += lw + gap;
    }

    let outline_r = radius * 0.9;
    decal(w, h, move |u, v| {
        let p = Vec2::new(u * w as f32, v * h as f32);
        let mut sd = f32::MAX;
        for &(a, b, r) in &segs {
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            sd = sd.min((p - (a + ab * t)).length() - r);
        }
        let soft = radius * 0.25;
        let fill_a = smoothstep(soft, -soft, sd);
        let spray = hash(p.x as i32, p.y as i32, 9, seed);
        let over = (-(sd.max(0.0)) / (radius * 0.9)).exp() * smoothstep(0.55, 1.0, spray) * 0.7;
        let wear = smoothstep(0.25, 0.5, fbm2(u, v, 6, 5, seed + 1)) * (0.7 + 0.3 * fbm2(u, v, 24, 2, seed + 2));
        let (mut c, mut a) = (fill, (fill_a + over * (1.0 - fill_a)).min(1.0));
        if let Some(oc) = outline {
            let out_a = smoothstep(soft, -soft, sd - outline_r);
            c = oc.lerp(fill, fill_a);
            a = (out_a + over * (1.0 - out_a)).min(1.0);
        }
        [c.x, c.y, c.z, a * wear]
    })
}

/// Single-stroke letters in a 0..1 box (y down).
fn glyph(c: char) -> Vec<Vec<(f32, f32)>> {
    let o: Vec<(f32, f32)> = (0..=12)
        .map(|i| {
            let a = i as f32 / 12.0 * TAU;
            (0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin())
        })
        .collect();
    let p = vec![(0.0, 1.0), (0.0, 0.0), (0.7, 0.0), (1.0, 0.2), (1.0, 0.35), (0.7, 0.5), (0.0, 0.5)];
    match c.to_ascii_uppercase() {
        'A' => vec![vec![(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)], vec![(0.2, 0.6), (0.8, 0.6)]],
        'B' => vec![
            vec![(0.0, 0.0), (0.0, 1.0), (0.7, 1.0), (1.0, 0.8), (1.0, 0.65), (0.7, 0.5), (0.0, 0.5)],
            vec![(0.0, 0.0), (0.6, 0.0), (0.9, 0.15), (0.9, 0.35), (0.6, 0.5)],
        ],
        'C' => vec![vec![(1.0, 0.15), (0.7, 0.0), (0.3, 0.0), (0.0, 0.3), (0.0, 0.7), (0.3, 1.0), (0.7, 1.0), (1.0, 0.85)]],
        'D' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.6, 1.0), (1.0, 0.65), (1.0, 0.35), (0.6, 0.0), (0.0, 0.0)]],
        'E' => vec![vec![(1.0, 0.0), (0.0, 0.0), (0.0, 1.0), (1.0, 1.0)], vec![(0.0, 0.5), (0.7, 0.5)]],
        'F' => vec![vec![(1.0, 0.0), (0.0, 0.0), (0.0, 1.0)], vec![(0.0, 0.5), (0.7, 0.5)]],
        'G' => vec![vec![
            (1.0, 0.15), (0.7, 0.0), (0.3, 0.0), (0.0, 0.3), (0.0, 0.7), (0.3, 1.0), (0.7, 1.0), (1.0, 0.75), (1.0, 0.55), (0.55, 0.55),
        ]],
        'H' => vec![vec![(0.0, 0.0), (0.0, 1.0)], vec![(1.0, 0.0), (1.0, 1.0)], vec![(0.0, 0.5), (1.0, 0.5)]],
        'I' => vec![vec![(0.5, 0.0), (0.5, 1.0)]],
        'K' => vec![vec![(0.0, 0.0), (0.0, 1.0)], vec![(1.0, 0.0), (0.0, 0.55)], vec![(0.3, 0.4), (1.0, 1.0)]],
        'L' => vec![vec![(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)]],
        'M' => vec![vec![(0.0, 1.0), (0.0, 0.0), (0.5, 0.6), (1.0, 0.0), (1.0, 1.0)]],
        'N' => vec![vec![(0.0, 1.0), (0.0, 0.0), (1.0, 1.0), (1.0, 0.0)]],
        'O' => vec![o],
        'P' => vec![p],
        'R' => vec![p, vec![(0.4, 0.5), (1.0, 1.0)]],
        'S' => vec![vec![
            (1.0, 0.1), (0.7, 0.0), (0.3, 0.0), (0.0, 0.2), (0.1, 0.45), (0.9, 0.55), (1.0, 0.8), (0.7, 1.0), (0.3, 1.0), (0.0, 0.9),
        ]],
        'T' => vec![vec![(0.0, 0.0), (1.0, 0.0)], vec![(0.5, 0.0), (0.5, 1.0)]],
        'U' => vec![vec![(0.0, 0.0), (0.0, 0.7), (0.3, 1.0), (0.7, 1.0), (1.0, 0.7), (1.0, 0.0)]],
        'V' => vec![vec![(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)]],
        'W' => vec![vec![(0.0, 0.0), (0.25, 1.0), (0.5, 0.4), (0.75, 1.0), (1.0, 0.0)]],
        'X' => vec![vec![(0.0, 0.0), (1.0, 1.0)], vec![(1.0, 0.0), (0.0, 1.0)]],
        'Y' => vec![vec![(0.0, 0.0), (0.5, 0.5), (1.0, 0.0)], vec![(0.5, 0.5), (0.5, 1.0)]],
        '?' => vec![
            vec![(0.0, 0.2), (0.3, 0.0), (0.7, 0.0), (1.0, 0.2), (1.0, 0.35), (0.5, 0.55), (0.5, 0.75)],
            vec![(0.5, 0.93), (0.5, 0.97)],
        ],
        '!' => vec![vec![(0.5, 0.0), (0.5, 0.7)], vec![(0.5, 0.93), (0.5, 0.97)]],
        '<' => vec![vec![(1.0, 0.1), (0.0, 0.5), (1.0, 0.9)]],
        '-' => vec![vec![(0.1, 0.5), (0.9, 0.5)]],
        _ => vec![],
    }
}

/// For alpha-masked foliage: scale each mip level's alpha so the same share of
/// texels passes the mask `cutoff` as at full size. (Box-filtered alpha averages
/// toward the background, so far away the needles fall under the cutoff and the
/// trees go see-through.) `img` must be RGBA8 with the chain from `with_mips`.
pub fn keep_coverage(img: &mut Image, w: usize, h: usize, cutoff: f32) {
    let Some(data) = img.data.as_mut() else { return };
    let cut = cutoff * 255.0;
    let coverage = |px: &[u8], s: f32| px.chunks_exact(4).filter(|p| p[3] as f32 * s > cut).count() as f32 / (px.len() / 4).max(1) as f32;
    let base = coverage(&data[..w * h * 4], 1.0);
    let (mut lw, mut lh, mut off) = (w, h, w * h * 4);
    while (lw > 1 || lh > 1) && off < data.len() {
        lw = (lw / 2).max(1);
        lh = (lh / 2).max(1);
        let len = lw * lh * 4;
        let level = &mut data[off..off + len];
        // Binary search for the alpha scale that gives the base coverage.
        let (mut lo, mut hi) = (1.0f32, 64.0f32);
        for _ in 0..20 {
            let mid = (lo + hi) * 0.5;
            if coverage(level, mid) < base {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        for p in level.chunks_exact_mut(4) {
            p[3] = (p[3] as f32 * hi).min(255.0) as u8;
        }
        off += len;
    }
}
