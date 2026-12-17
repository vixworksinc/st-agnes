//! A small HDR reflection environment, generated at startup, so polished metal and
//! glass on the flashlight reflect a warm interior with bright window light
//! instead of a flat colour. Sampled in world space, so reflections slide over
//! the metal as you turn.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

use crate::textures::fbm2;

const SPEC_SIZE: usize = 128;
const DIFF_SIZE: usize = 16;

/// Direction through texel (x, y) of cube face `face` (wgpu order +X -X +Y -Y +Z -Z).
fn face_dir(face: usize, x: usize, y: usize, size: usize) -> Vec3 {
    let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Radiance seen in direction `d` from inside the building on a sunny evening.
fn radiance(d: Vec3) -> Vec3 {
    let az = d.x.atan2(d.z);
    let n = fbm2(az * 3.0 + 10.0, d.y * 3.0 + 10.0, 64, 4, 7);
    // Concrete walls, a darker floor, a dim ceiling.
    let wall = Vec3::new(0.34, 0.3, 0.26) * (0.7 + 0.6 * n);
    let floor = Vec3::new(0.16, 0.14, 0.12) * (0.6 + 0.8 * n);
    let ceil = Vec3::new(0.22, 0.2, 0.19) * (0.7 + 0.5 * n);
    let mut c = if d.y > 0.0 { wall.lerp(ceil, (d.y * 1.6).min(1.0)) } else { wall.lerp(floor, (-d.y * 2.2).min(1.0)) };
    // A row of bright windows on the sunny side, with frames between panes.
    if d.z > 0.35 && d.y > -0.08 && d.y < 0.38 {
        let pane = ((az * 7.0).fract() - 0.5).abs() < 0.36 && ((d.y * 12.0).fract() - 0.5).abs() < 0.42;
        if pane {
            let glow = Vec3::new(9.0, 5.8, 3.2) * (0.6 + 0.4 * d.z);
            c = c.lerp(glow, ((d.z - 0.35) * 5.0).min(1.0));
        }
    }
    // Sunlit floor patches in front of the windows.
    if d.y < -0.2 && d.z > 0.1 {
        let patch = ((az * 5.0).sin() * 0.5 + 0.5) * ((d.z - 0.1) * 2.0).min(1.0);
        c += Vec3::new(1.6, 1.0, 0.55) * patch * patch;
    }
    // Sky through the hole in the roof.
    if d.y > 0.8 {
        c = c.lerp(Vec3::new(3.0, 2.4, 1.9), ((d.y - 0.8) * 6.0).min(1.0) * (0.5 + 0.5 * (az * 2.0).cos()).max(0.0));
    }
    c
}

fn f16_bits(f: f32) -> u16 {
    let b = f.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let mant = b & 0x7f_ffff;
    if exp <= 0 {
        sign
    } else if exp >= 31 {
        sign | 0x7bff
    } else {
        sign | ((exp as u16) << 10) | ((mant >> 13) as u16)
    }
}

fn cube_image(levels: Vec<Vec<Vec<Vec3>>>, size: usize) -> Image {
    // levels[mip][face][texel]; wgpu wants layer-major: every mip of face 0, then face 1, ...
    let mips = levels.len();
    let mut data = Vec::new();
    for face in 0..6 {
        for level in &levels {
            for c in &level[face] {
                for v in [c.x, c.y, c.z, 1.0] {
                    data.extend_from_slice(&f16_bits(v).to_le_bytes());
                }
            }
        }
    }
    let mut img = Image::new(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 6 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.mip_level_count = mips as u32;
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    img
}

/// (diffuse, specular) cube maps for an `EnvironmentMapLight`.
pub fn interior() -> (Image, Image) {
    // Specular: base level, then each mip a 2x2 average of the last (blurrier = rougher).
    let base: Vec<Vec<Vec3>> = (0..6)
        .map(|f| (0..SPEC_SIZE * SPEC_SIZE).map(|i| radiance(face_dir(f, i % SPEC_SIZE, i / SPEC_SIZE, SPEC_SIZE))).collect())
        .collect();
    let mut levels = vec![base];
    let mut s = SPEC_SIZE;
    while s > 1 {
        let n = s / 2;
        let prev = levels.last().unwrap();
        let next: Vec<Vec<Vec3>> = (0..6)
            .map(|f| {
                (0..n * n)
                    .map(|i| {
                        let (x, y) = (i % n * 2, i / n * 2);
                        let p = &prev[f];
                        (p[y * s + x] + p[y * s + x + 1] + p[(y + 1) * s + x] + p[(y + 1) * s + x + 1]) * 0.25
                    })
                    .collect()
            })
            .collect();
        levels.push(next);
        s = n;
    }
    // Diffuse: cosine-weighted average of a coarse copy of the environment.
    let coarse = &levels[3]; // 16x16 per face
    let cs = SPEC_SIZE >> 3;
    let samples: Vec<(Vec3, Vec3)> = (0..6)
        .flat_map(|f| (0..cs * cs).map(move |i| (f, i)))
        .map(|(f, i)| (face_dir(f, i % cs, i / cs, cs), coarse[f][i]))
        .collect();
    let diffuse: Vec<Vec<Vec3>> = (0..6)
        .map(|f| {
            (0..DIFF_SIZE * DIFF_SIZE)
                .map(|i| {
                    let n = face_dir(f, i % DIFF_SIZE, i / DIFF_SIZE, DIFF_SIZE);
                    let (mut sum, mut w) = (Vec3::ZERO, 0.0);
                    for (d, c) in &samples {
                        let k = n.dot(*d).max(0.0);
                        sum += *c * k;
                        w += k;
                    }
                    sum / w.max(1e-4)
                })
                .collect()
        })
        .collect();
    (cube_image(vec![diffuse], DIFF_SIZE), cube_image(levels, SPEC_SIZE))
}
