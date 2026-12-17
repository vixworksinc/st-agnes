//! Everything past the fence you can't reach: the land running on to the horizon, the
//! forest going on for miles. Nothing here has a
//! collider, and it's all cut into sectors so only what's in view gets drawn.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};

use crate::textures::Rng;
use crate::world::Builder;

/// Where the walkable map ends (the outside.rs boundary).
const NEAR: f32 = 150.0;
const SECTORS: usize = 16;

fn hash(i: i32, s: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(374761393) ^ s.wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

/// Smooth 1D noise round the horizon (wraps at `period`).
fn wave(x: f32, period: i32, s: u32) -> f32 {
    let i = x.floor() as i32;
    let f = x - x.floor();
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i.rem_euclid(period), s);
    let b = hash((i + 1).rem_euclid(period), s);
    a + (b - a) * u
}

/// Ridge height at an angle: a few octaves, sharpened into peaks.
fn ridge(angle: f32, s: u32) -> f32 {
    let t = angle / TAU;
    let mut v = 0.0;
    let mut amp = 0.55;
    let mut freq = 7.0;
    for o in 0..5 {
        let n = wave(t * freq, freq as i32, s + o);
        v += (1.0 - (n * 2.0 - 1.0).abs()) * amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    v
}

struct Mesher {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Mesher {
    fn new() -> Self {
        Self { pos: vec![], nor: vec![], col: vec![], idx: vec![] }
    }
    fn vert(&mut self, p: Vec3, c: Vec3) -> u32 {
        self.pos.push(p.into());
        self.nor.push([0.0, 1.0, 0.0]);
        self.col.push([c.x, c.y, c.z, 1.0]);
        (self.pos.len() - 1) as u32
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }
    fn build(self) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        m.insert_indices(Indices::U32(self.idx));
        m.compute_smooth_normals();
        m
    }
}

/// Ground height out past the fence.
fn ground_at(a: f32, r: f32) -> f32 {
    let rise = ((r - NEAR) / 1200.0).clamp(0.0, 1.0);
    -0.3 + rise * rise * 60.0 * (0.4 + ridge(a * 1.7, 31))
}

/// A point on the mountain ring: v 0 at the near foot to 1 at the far foot.
fn mountain_at(a: f32, v: f32) -> Vec3 {
    let (rin, rout) = (1400.0, 2400.0);
    let r = rin + (rout - rin) * v + (ridge(a * 2.0, 11) - 0.5) * 200.0;
    let p = Vec2::new(a.sin() * r, a.cos() * r);
    // Big masses round the horizon, cut by ridged 2D noise into spurs and gullies.
    let mass = ridge(a, 7);
    let detail = ridged2(p / 520.0, 4) * 0.65 + ridged2(p / 140.0 + 13.0, 3) * 0.35;
    let prof = (v * std::f32::consts::PI).sin().powf(0.7);
    let height = (40.0 + mass * mass * 260.0) * (0.55 + detail * 0.75);
    let y = 25.0 + height * prof;
    Vec3::new(p.x, y, p.y)
}

fn noise2(p: Vec2, s: u32) -> f32 {
    let (ix, iy) = (p.x.floor() as i32, p.y.floor() as i32);
    let (fx, fy) = (p.x - p.x.floor(), p.y - p.y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |x: i32, y: i32| hash(x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663), s);
    let a = h(ix, iy) + (h(ix + 1, iy) - h(ix, iy)) * ux;
    let b = h(ix, iy + 1) + (h(ix + 1, iy + 1) - h(ix, iy + 1)) * ux;
    a + (b - a) * uy
}

/// Ridged multifractal: sharp crests, soft valleys.
fn ridged2(p: Vec2, oct: u32) -> f32 {
    let (mut v, mut amp, mut f, mut sum) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..oct {
        let n = 1.0 - (noise2(p * f, 40 + o) * 2.0 - 1.0).abs();
        v += n * n * amp;
        sum += amp;
        amp *= 0.5;
        f *= 2.1;
    }
    v / sum
}

/// Where the forest gives out on the mountainsides.
const TREELINE: f32 = 170.0;

/// One full, bushy conifer: three wide tiers stacked up a trunk.
fn cone(f: &mut Mesher, rng: &mut Rng, base: Vec3, h: f32) {
    let c = Vec3::new(0.035, 0.065, 0.04) * rng.range(0.65, 1.15);
    let w = h * rng.range(0.36, 0.46);
    let n = 6;
    let spin = rng.f();
    for tier in 0..3 {
        let t = tier as f32;
        let y0 = h * (0.08 + t * 0.24);
        let tw = w * (1.0 - t * 0.27);
        let th = h * (0.5 - t * 0.06);
        let top = f.vert(base + Vec3::Y * (y0 + th), c * (1.15 + t * 0.1));
        let ring: Vec<u32> = (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * TAU + spin + t;
                let jag = rng.range(0.8, 1.15);
                f.vert(base + Vec3::new(a.cos() * tw * jag, y0 - tw * 0.15, a.sin() * tw * jag), c * 0.6)
            })
            .collect();
        for i in 0..n {
            f.tri(top, ring[(i + 1) % n], ring[i]);
        }
    }
    let foot = f.vert(base - Vec3::Y * 2.0 + Vec3::X * w * 0.08, Vec3::splat(0.03));
    let foot2 = f.vert(base - Vec3::Y * 2.0 - Vec3::X * w * 0.08, Vec3::splat(0.03));
    let mid = f.vert(base + Vec3::Y * h * 0.2, Vec3::splat(0.03));
    f.tri(foot, foot2, mid);
}

pub fn build(b: &mut Builder, mats: &mut Assets<StandardMaterial>, rng: &mut Rng) {
    let land = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, reflectance: 0.1, ..default() });

    for s in 0..SECTORS {
        let a0 = s as f32 / SECTORS as f32 * TAU;
        let a1 = (s + 1) as f32 / SECTORS as f32 * TAU;

        // ---- the ground, out to the horizon: rising gently into hills ----
        let mut g = Mesher::new();
        let steps = 10;
        let rings = [NEAR - 15.0, 220.0, 320.0, 450.0, 620.0, 850.0, 1150.0, 1500.0, 2000.0, 2600.0];
        let mut grid = vec![];
        for (ri, r) in rings.iter().enumerate() {
            let mut row = vec![];
            for k in 0..=steps {
                let a = a0 + (a1 - a0) * k as f32 / steps as f32;
                let h = ground_at(a, *r) + if ri == 0 { -0.2 } else { 0.0 };
                // Forest floor, darkening into the trees.
                let c = Vec3::new(0.07, 0.085, 0.055);
                row.push(g.vert(Vec3::new(a.sin() * r, h, a.cos() * r), c));
            }
            grid.push(row);
        }
        for ri in 0..rings.len() - 1 {
            for k in 0..steps {
                let (p, q, r, t) = (grid[ri][k], grid[ri][k + 1], grid[ri + 1][k], grid[ri + 1][k + 1]);
                g.tri(p, r, q);
                g.tri(q, r, t);
            }
        }
        b.commands.spawn((Mesh3d(b.meshes.add(g.build())), MeshMaterial3d(land.clone()), Transform::default(), NotShadowCaster));

        // ---- the forest going on: low cones, dense, dark ----
        let mut f = Mesher::new();
        // Thick right up to the fence, then on over the hills.
        for _ in 0..1700 {
            let a = rng.range(a0, a1);
            let r = NEAR + 4.0 + rng.f().powf(1.5) * 700.0;
            let h = rng.range(14.0, 26.0) * (1.0 + (r - NEAR) / 500.0);
            cone(&mut f, rng, Vec3::new(a.sin() * r, ground_at(a, r), a.cos() * r), h);
        }
        b.commands.spawn((Mesh3d(b.meshes.add(f.build())), MeshMaterial3d(land.clone()), Transform::default(), NotShadowCaster));

    }
}
