//! Outside the building: an overgrown clearing in the middle of a conifer
//! forest. Dense grass, hundreds of spruces (and a few dead trees), fallen logs,
//! and behind the building a wooden shed with an axe in it.
//!
//! Grass is built in 10 m chunk meshes (one draw each, hidden past 75 m); trees
//! are eight variant meshes placed many times, so the GPU instances them.


use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};


use crate::interact::{Action, Interactable};
use crate::story::{StoryAction, StoryProps, BUILDING};
use crate::textures::{self as tex, Rng};
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::world::{Aabb, Builder, Mat};

/// The playable area (invisible walls beyond).
const EDGE: f32 = 140.0;
/// Scanned surfaces for the outside (see abandoned.rs).
pub struct Surfaces {
    pub ground: Mat,
    pub dirt: Mat,
    pub bark: Handle<StandardMaterial>,
    pub bark_flat: Handle<StandardMaterial>,
    pub planks: Mat,
    pub roof: Mat,
    pub door: Mat,
}

/// The shed, behind the building.
pub const SHED: Vec3 = Vec3::new(-22.0, 0.0, 26.0);

/// Distance from a point to the building's footprint (0 inside).
pub fn from_building(x: f32, z: f32) -> f32 {
    let (a, b) = BUILDING;
    let dx = (a.x - x).max(x - b.x).max(0.0);
    let dz = (a.y - z).max(z - b.y).max(0.0);
    (dx * dx + dz * dz).sqrt()
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    b: &mut Builder,
    mats: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    rng: &mut Rng,
    dirt: &Mat,
    wood: &Mat,
    rust: &Mat,
    raw: &Mat,
    metal: &Handle<StandardMaterial>,
    more: &Surfaces,
) {
    let (a, c) = BUILDING;
    // The soil outside: the dirt scan, darker and a little mossy.
    // Dead ground: the bare gravelly dirt scan, darkened and drained to a dead
    // grey-brown. Nothing grows here.
    // The clearing: years of fallen leaves and needles over the soil (the leaf litter scan).
    let ground = Mat {
        handle: mats.get(&more.ground.handle).cloned().map(|m| mats.add(StandardMaterial { base_color: Color::srgb(0.66, 0.62, 0.56), ..m })).unwrap_or_else(|| more.ground.handle.clone()),
        tile: 7.0,
    };
    // Bare, trodden earth: round the walls and in patches out into the clearing.
    let bare = Mat {
        handle: mats.get(&more.dirt.handle).cloned().map(|m| mats.add(StandardMaterial { base_color: Color::srgb(0.6, 0.56, 0.5), ..m })).unwrap_or_else(|| more.dirt.handle.clone()),
        tile: 2.8,
    };
    // Break the litter's tiling up: overlapping patches at other scales, turned, shifted and
    // tinted a little lighter or darker, so no repeat lines up across the clearing.
    let litter: Vec<Mat> = [(0.72, 0.66, 0.56, 4.3), (0.55, 0.52, 0.47, 5.6), (0.8, 0.7, 0.55, 3.1), (0.6, 0.6, 0.5, 6.4)]
        .iter()
        .map(|&(r, g, bl, tile)| Mat {
            handle: mats.get(&more.ground.handle).cloned().map(|m| mats.add(StandardMaterial { base_color: Color::srgb(r, g, bl), ..m })).unwrap_or_else(|| more.ground.handle.clone()),
            tile,
        })
        .collect();
    let mut n = 0;
    while n < 520 {
        let (x, z) = (rng.range(-EDGE - 8.0, EDGE + 8.0), rng.range(-EDGE - 8.0, EDGE + 8.0));
        if from_building(x, z) < 0.3 {
            continue;
        }
        n += 1;
        let size = Vec3::new(rng.range(3.0, 9.0), 0.01, rng.range(3.0, 9.0));
        let y = -0.019 + (n % 5) as f32 * 0.0006;
        b.piece(Vec3::new(x, y, z), size, Quat::from_rotation_y(rng.range(0.0, 6.28)), &litter[n % litter.len()], Vec3::new(rng.f() * 9.0, 0.0, rng.f() * 9.0));
    }
    for i in 0..170 {
        // Mostly hugging the building, a few out on the old paths.
        let near = i < 120;
        let (x, z) = if near {
            let t = rng.f();
            let per = 2.0 * ((c.x - a.x) + (c.y - a.y));
            let mut u = t * per;
            let out = rng.range(0.4, 3.2);
            let w = c.x - a.x;
            let h = c.y - a.y;
            if u < w { (a.x + u, a.y - out) } else { u -= w; if u < h { (c.x + out, a.y + u) } else { u -= h; if u < w { (c.x - u, c.y + out) } else { u -= w; (a.x - out, c.y - u) } } }
        } else {
            (rng.range(-EDGE + 6.0, EDGE - 6.0), rng.range(-EDGE + 6.0, EDGE - 6.0))
        };
        if from_building(x, z) < 0.05 {
            continue;
        }
        let size = if near { Vec3::new(rng.range(2.0, 4.5), 0.01, rng.range(1.5, 3.5)) } else { Vec3::new(rng.range(1.5, 4.0), 0.01, rng.range(1.2, 3.0)) };
        let y = -0.016 + (i % 7) as f32 * 0.0015;
        b.piece(Vec3::new(x, y, z), size, Quat::from_rotation_y(rng.range(0.0, 6.28)), &bare, Vec3::new(rng.f() * 5.0, 0.0, rng.f() * 5.0));
    }
    let _ = dirt;
    let dirt = &ground;

    // ---- ground ---------------------------------------------------------------------
    for (min, max) in [
        (Vec3::new(-EDGE - 20.0, -1.0, -EDGE - 20.0), Vec3::new(EDGE + 20.0, -0.02, a.y)),
        (Vec3::new(-EDGE - 20.0, -1.0, c.y), Vec3::new(EDGE + 20.0, -0.02, EDGE + 20.0)),
        (Vec3::new(-EDGE - 20.0, -1.0, a.y), Vec3::new(a.x, -0.02, c.y)),
        (Vec3::new(c.x, -1.0, a.y), Vec3::new(EDGE + 20.0, -0.02, c.y)),
    ] {
        b.wall(min, max, dirt);
    }
    for (min, max) in [
        (Vec3::new(-EDGE - 1.0, -1.0, -EDGE - 1.0), Vec3::new(EDGE + 1.0, 30.0, -EDGE)),
        (Vec3::new(-EDGE - 1.0, -1.0, EDGE), Vec3::new(EDGE + 1.0, 30.0, EDGE + 1.0)),
        (Vec3::new(-EDGE - 1.0, -1.0, -EDGE), Vec3::new(-EDGE, 30.0, EDGE)),
        (Vec3::new(EDGE, -1.0, -EDGE), Vec3::new(EDGE + 1.0, 30.0, EDGE)),
    ] {
        b.invisible(min, max);
    }

    // ---- steps up to the windows you can break -----------------------------------------
    // Old cinder blocks and a crate left under a few south windows.
    for x in [-46.0, -34.0, -22.0, -9.0, 0.0, 9.0] {
        let z0 = c.y + 0.05;
        b.wall(Vec3::new(x - 0.45, -0.02, z0), Vec3::new(x + 0.45, 0.42, z0 + 0.55), raw);
        if rng.chance(0.5) {
            b.wall(Vec3::new(x - 0.2, 0.42, z0 + 0.05), Vec3::new(x + 0.25, 0.62, z0 + 0.45), raw);
        }
    }

    debris(b, mats, images, rng, raw, wood);
    let _ = &more.ground;

    // No grass: the ground round the building is dead.
    // ---- the forest -------------------------------------------------------------------
    // Bark: the pine bark scan (see abandoned.rs).
    let needles_m = mats.add(StandardMaterial {
        base_color_texture: Some(images.add(needle_card())),
        alpha_mode: AlphaMode::Mask(0.45),
        perceptual_roughness: 0.7,
        reflectance: 0.35,
        double_sided: true,
        cull_mode: None,
        // (No diffuse transmission: it let the light through the needles and the
        // crowns looked see-through.)
        ..default()
    });
    let variants: Vec<(Handle<Mesh>, Option<Handle<Mesh>>)> = (0..10)
        .map(|i| {
            let dead = i >= 8;
            let (trunk, crown) = tree(&mut Rng::new(900 + i), dead);
            (b.meshes.add(trunk), crown.map(|m| b.meshes.add(m)))
        })
        .collect();
    let mut placed: Vec<Vec2> = Vec::new();
    let mut tries = 0;
    while placed.len() < 650 && tries < 20000 {
        tries += 1;
        let p = Vec2::new(rng.range(-EDGE, EDGE), rng.range(-EDGE, EDGE));
        let d = from_building(p.x, p.y);
        // A clearing round the building that thins out into forest.
        let keep = tex::smoothstep(16.0, 34.0, d);
        let (lx0, lz0, lx1, lz1) = crate::hospital::LOT;
        let in_lot = p.x > lx0 - 3.0 && p.x < lx1 + 3.0 && p.y > lz0 - 3.0 && p.y < lz1;
        if in_lot || !rng.chance(keep) || p.distance(Vec2::new(SHED.x, SHED.z)) < 7.0 || p.distance(Vec2::new(-6.0, -40.0)) < 9.0 {
            continue;
        }
        if placed.iter().any(|q| q.distance(p) < 2.6) {
            continue;
        }
        placed.push(p);
        let v = (rng.f() * variants.len() as f32) as usize % variants.len();
        let v = if v >= 8 && rng.chance(0.6) { v - 8 } else { v }; // dead trees are rarer
        let scale = rng.range(0.8, 1.25);
        let t = Transform::from_xyz(p.x, -0.05, p.y).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))).with_scale(Vec3::splat(scale));
        b.commands.spawn((Mesh3d(variants[v].0.clone()), MeshMaterial3d(more.bark.clone()), t));
        if let Some(crown) = &variants[v].1 {
            b.commands.spawn((Mesh3d(crown.clone()), MeshMaterial3d(needles_m.clone()), t));
        }
        b.invisible(Vec3::new(p.x - 0.22 * scale, 0.0, p.y - 0.22 * scale), Vec3::new(p.x + 0.22 * scale, 6.0, p.y + 0.22 * scale));
    }
    // Fallen logs.
    for _ in 0..30 {
        let p = Vec2::new(rng.range(-90.0, 90.0), rng.range(-90.0, 90.0));
        let (lx0, lz0, lx1, lz1) = crate::hospital::LOT;
        if from_building(p.x, p.y) < 14.0 || p.distance(Vec2::new(SHED.x, SHED.z)) < 6.0 || (p.x > lx0 - 8.0 && p.x < lx1 + 8.0 && p.y > lz0 - 8.0 && p.y < lz1) {
            continue;
        }
        let len = rng.range(3.0, 8.0);
        let r = rng.range(0.15, 0.3);
        let yaw = rng.range(0.0, 6.28);
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let centre = Vec3::new(p.x, r * 0.8, p.y);
        b.rod(centre - dir * len * 0.5, centre + dir * len * 0.5, r, &more.bark_flat);
        b.invisible(centre - Vec3::new(len * 0.5 * dir.x.abs() + r, r, len * 0.5 * dir.z.abs() + r), centre + Vec3::new(len * 0.5 * dir.x.abs() + r, r, len * 0.5 * dir.z.abs() + r));
    }

    // ---- the shed ---------------------------------------------------------------------
    let _ = (wood, rust);
    shed(b, mats, &more.planks, &more.roof, &more.door, metal);
}

/// One 10 m square of grass blades, denser where the ground is open.
#[allow(dead_code)]
fn grass_chunk(rng: &mut Rng, origin: Vec2, size: f32) -> Option<Mesh> {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nrm: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let cells = 40;
    let step = size / cells as f32;
    for gx in 0..cells {
        for gz in 0..cells {
            let x = origin.x + (gx as f32 + rng.f()) * step;
            let z = origin.y + (gz as f32 + rng.f()) * step;
            let d = from_building(x, z);
            if d < 1.2 {
                continue;
            }
            // Patchy: bare earth in places, thick near the edge of the trees.
            let patch = tex::fbm2(x / 40.0 + 50.0, z / 40.0 + 50.0, 64, 4, 71);
            let mut density = tex::smoothstep(0.18, 0.45, patch) * tex::smoothstep(1.2, 4.0, d) * (1.0 - 0.5 * tex::smoothstep(40.0, 70.0, d));
            // Near the walls the ground is trodden bare, with dry clumps here and there.
            let near = 1.0 - tex::smoothstep(7.0, 18.0, d);
            let clumps = tex::smoothstep(0.58, 0.72, tex::fbm2(x / 3.0 + 9.0, z / 3.0, 64, 3, 73));
            density *= 1.0 - near * (1.0 - clumps);
            let blades = (density * 4.0 + rng.f()) as usize;
            for _ in 0..blades {
                let bx = x + rng.range(-step, step) * 0.5;
                let bz = z + rng.range(-step, step) * 0.5;
                let h = rng.range(0.25, 0.75) * (0.6 + 0.6 * patch);
                let w = rng.range(0.012, 0.022);
                let yaw = rng.range(0.0, 6.28);
                let lean = Vec3::new(rng.range(-0.25, 0.25), 0.0, rng.range(-0.25, 0.25)) * h;
                let side = Vec3::new(yaw.cos(), 0.0, yaw.sin());
                let face = side.cross(Vec3::Y).normalize();
                let n = (face * 0.4 + Vec3::Y * 0.9).normalize();
                // Green-gold mix, dry tips, darker at the root.
                // Linear colours: a living green, the odd dry blade.
                let dry = rng.f().powi(5);
                let lush = rng.range(0.8, 1.2);
                let base_c = Vec3::new(0.008, 0.02, 0.004);
                let mid_c = (Vec3::new(0.018, 0.075, 0.022) * lush).lerp(Vec3::new(0.16, 0.13, 0.05), dry);
                let tip_c = (Vec3::new(0.04, 0.15, 0.05) * lush).lerp(Vec3::new(0.3, 0.25, 0.1), dry);
                let i0 = pos.len() as u32;
                let root = Vec3::new(bx, -0.03, bz);
                let pts = [
                    (root - side * w, base_c),
                    (root + side * w, base_c),
                    (root + Vec3::Y * h * 0.5 + lean * 0.3 - side * w * 0.7, mid_c),
                    (root + Vec3::Y * h * 0.5 + lean * 0.3 + side * w * 0.7, mid_c),
                    (root + Vec3::Y * h + lean, tip_c),
                ];
                for (p, c) in pts {
                    pos.push(p.to_array());
                    nrm.push(n.to_array());
                    col.push([c.x, c.y, c.z, 1.0]);
                }
                idx.extend_from_slice(&[i0, i0 + 1, i0 + 3, i0, i0 + 3, i0 + 2, i0 + 2, i0 + 3, i0 + 4]);
            }
        }
    }
    if pos.is_empty() {
        return None;
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

/// A spruce branch spray on a transparent card: a twig with side shoots, densely needled.
fn needle_card() -> Image {
    const W: usize = 256;
    const H: usize = 512;
    // Clear texels carry a needle colour, so the mips don't fringe the needles black.
    let mut px = vec![[34u8, 48, 28, 0]; W * H];
    let mut rng = Rng::new(555);
    let stroke = |px: &mut Vec<[u8; 4]>, a: Vec2, b: Vec2, width: f32, c: Vec3| {
        let len = a.distance(b).max(1.0);
        let steps = (len * 1.5) as usize + 1;
        for s in 0..=steps {
            let p = a.lerp(b, s as f32 / steps as f32);
            let r = width.ceil() as i32;
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (p.x as i32 + dx, p.y as i32 + dy);
                    if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 || ((dx * dx + dy * dy) as f32) > width * width {
                        continue;
                    }
                    let e = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array();
                    px[y as usize * W + x as usize] = [e[0] as u8, e[1] as u8, e[2] as u8, 255];
                }
            }
        }
    };
    // Main twig runs up the card (v = 0 at the tip, branch base at the bottom).
    let twig = |t: f32| Vec2::new(W as f32 * 0.5 + (t * 3.0).sin() * 6.0, H as f32 * (0.98 - t * 0.94));
    let mut shoots: Vec<(Vec2, Vec2)> = Vec::new();
    for i in 0..14 {
        let t = 0.08 + i as f32 * 0.062;
        let base = twig(t);
        for s in [-1.0, 1.0] {
            let len = (1.0 - t * 0.6) * W as f32 * 0.42 * rng.range(0.8, 1.1);
            let tip = base + Vec2::new(s * len, -len * 0.55);
            shoots.push((base, tip));
        }
    }
    shoots.push((twig(0.0), twig(1.0)));
    for (a, b) in &shoots {
        stroke(&mut px, *a, *b, 1.6, Vec3::new(0.2, 0.14, 0.09));
    }
    // Needles along every shoot, angled forward, lighter at the tips (new growth).
    for (a, b) in &shoots {
        let dir = (*b - *a).normalize();
        let perp = Vec2::new(-dir.y, dir.x);
        let len = a.distance(*b);
        let n = (len / 2.2) as usize;
        for k in 0..n {
            let f = k as f32 / n as f32;
            let p = a.lerp(*b, f);
            for s in [-1.0, 1.0] {
                let nl = rng.range(9.0, 15.0) * (1.0 - f * 0.3);
                let d = (dir * 0.55 + perp * s).normalize();
                let shade = rng.range(0.75, 1.15);
                let c = Vec3::new(0.07, 0.15, 0.07).lerp(Vec3::new(0.22, 0.34, 0.12), f * f) * shade;
                stroke(&mut px, p, p + d * nl, 1.1, c);
            }
        }
    }
    let data: Vec<u8> = px.into_iter().flatten().collect();
    let mut img = tex::with_mips_clamped(W, H, data);
    // (So the needles don't thin out to nothing with distance.)
    tex::keep_coverage(&mut img, W, H, 0.45);
    img
}

/// A spruce (or a dead snag): trunk mesh and crown-of-cards mesh.
fn tree(rng: &mut Rng, dead: bool) -> (Mesh, Option<Mesh>) {
    let height = rng.range(13.0, 22.0);
    let base_r = height * rng.range(0.016, 0.02);
    let mut trunk = MeshBuild::default();
    trunk.tapered(Vec3::ZERO, Vec3::new(rng.range(-0.3, 0.3), height, rng.range(-0.3, 0.3)), base_r * 1.25, 0.03, 10, 2.0);
    let top = |t: f32| Vec3::new(0.0, height * t, 0.0);
    let mut crown = MeshBuild::default();
    let crown_start = if dead { 0.35 } else { rng.range(0.12, 0.3) };
    let whorls = (height / 0.38) as usize;
    for w in 0..whorls {
        let t = crown_start + (1.0 - crown_start) * w as f32 / whorls as f32;
        // Cone-shaped crown, slightly irregular.
        let reach = (1.0 - t).powf(0.9) * height * 0.24 * rng.range(0.8, 1.15) + 0.25;
        let n = 5 + (rng.f() * 3.0) as usize;
        let spin = rng.range(0.0, 6.28);
        for i in 0..n {
            let yaw = spin + i as f32 * std::f32::consts::TAU / n as f32 + rng.range(-0.3, 0.3);
            let out = Vec3::new(yaw.cos(), 0.0, yaw.sin());
            let droop = rng.range(0.15, 0.45) + t * -0.2;
            let start = top(t) + out * base_r * (1.0 - t);
            let end = start + out * reach - Vec3::Y * reach * droop;
            if dead {
                // Bare, broken branches.
                trunk.tapered(start, start.lerp(end, rng.range(0.3, 0.9)), 0.025, 0.005, 4, 1.0);
            } else {
                crown.card(start, end, reach * 0.55 + 0.3, yaw, rng);
            }
        }
    }
    (trunk.finish(true), (!dead).then(|| crown.finish(false)))
}

#[derive(Default)]
struct MeshBuild {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl MeshBuild {
    /// A tapered cylinder from a to b, UVs wrapping `u_repeat` times round.
    fn tapered(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, sides: usize, u_repeat: f32) {
        let axis = (b - a).normalize();
        let side = axis.any_orthonormal_vector();
        let side2 = axis.cross(side);
        let len = a.distance(b);
        let rings = ((len / 1.5) as usize).max(1);
        let i0 = self.pos.len() as u32;
        for ring in 0..=rings {
            let t = ring as f32 / rings as f32;
            let c = a.lerp(b, t);
            let r = r0 + (r1 - r0) * t.powf(0.8);
            for s in 0..=sides {
                let ang = s as f32 / sides as f32 * std::f32::consts::TAU;
                let n = side * ang.cos() + side2 * ang.sin();
                self.pos.push((c + n * r).to_array());
                self.nrm.push(n.to_array());
                self.uv.push([s as f32 / sides as f32 * u_repeat, t * len / 2.0]);
            }
        }
        let row = sides as u32 + 1;
        for ring in 0..rings as u32 {
            for s in 0..sides as u32 {
                let a = i0 + ring * row + s;
                let b = a + row;
                self.idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    /// Two crossed cards spanning a branch from `a` to `b`.
    fn card(&mut self, a: Vec3, b: Vec3, width: f32, yaw: f32, rng: &mut Rng) {
        let along = b - a;
        let flat = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        for k in 0..2 {
            let tilt = if k == 0 { 0.15 } else { 1.2 };
            let across = (flat * (1.0 - tilt * 0.5) + Vec3::Y * tilt * 0.6).normalize() * width * 0.5;
            let n = along.cross(across).normalize();
            let n = if n.y < 0.0 { -n } else { n };
            let n = (n + Vec3::Y * 0.6).normalize(); // softer, more volumetric shading
            let i0 = self.pos.len() as u32;
            let jitter = rng.range(-0.05, 0.05);
            for (p, uv) in [
                (a - across, [0.0, 1.0]),
                (a + across, [1.0, 1.0]),
                (b + across + Vec3::Y * jitter, [1.0, 0.0]),
                (b - across + Vec3::Y * jitter, [0.0, 0.0]),
            ] {
                self.pos.push(p.to_array());
                self.nrm.push(n.to_array());
                self.uv.push(uv);
            }
            self.idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
        }
    }

    fn finish(self, tangents: bool) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx));
        if tangents {
            m.generate_tangents().ok();
        }
        m
    }
}

/// A wedge filling the top of a side wall up to a sloping roof: `w` thick (x),
/// `d` deep (z), rising by `rise` from front (z = 0) to back (z = d).
fn gable(w: f32, d: f32, rise: f32, tile: f32) -> Mesh {
    let p = [
        Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, d), Vec3::new(0.0, rise, d),
        Vec3::new(w, 0.0, 0.0), Vec3::new(w, 0.0, d), Vec3::new(w, rise, d),
    ];
    let tris: [[usize; 3]; 8] = [[0, 2, 1], [3, 4, 5], [1, 2, 5], [1, 5, 4], [0, 3, 5], [0, 5, 2], [0, 1, 4], [0, 4, 3]];
    let mut pos = Vec::new();
    let mut uv = Vec::new();
    for t in tris {
        for i in t {
            pos.push(p[i].to_array());
            uv.push([(p[i].z + p[i].x) / tile, p[i].y / tile]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_computed_flat_normals()
}

/// The wooden shed behind the building, its door, and the axe inside.
fn shed(b: &mut Builder, mats: &mut Assets<StandardMaterial>, wood: &Mat, rust: &Mat, door_m: &Mat, metal: &Handle<StandardMaterial>) {
    let (x, z) = (SHED.x, SHED.z);
    let (hw, hd, h) = (1.7, 1.4, 2.4);
    let t = 0.06;
    let door = (x - 0.55, x + 0.55, 2.0);
    // A lean-to: low at the front (facing the building, -Z), high at the back,
    // the side walls cut to the slope so the roof sits right on them.
    let pitch: f32 = 0.18;
    let lo = h - 0.1;
    let hi = lo + 2.0 * hd * pitch.tan();
    b.wall(Vec3::new(x - hw, 0.0, z + hd - t), Vec3::new(x + hw, hi, z + hd), wood);
    for sx in [x - hw, x + hw - t] {
        b.wall(Vec3::new(sx, 0.0, z - hd), Vec3::new(sx + t, lo, z + hd), wood);
        b.deco(gable(t, 2.0 * hd, hi - lo, wood.tile), &wood.handle, Transform::from_xyz(sx, lo, z - hd));
    }
    b.wall(Vec3::new(x - hw, 0.0, z - hd), Vec3::new(door.0, lo, z - hd + t), wood);
    b.wall(Vec3::new(door.1, 0.0, z - hd), Vec3::new(x + hw, lo, z - hd + t), wood);
    b.wall(Vec3::new(door.0, door.2, z - hd), Vec3::new(door.1, lo, z - hd + t), wood);
    // Sloping corrugated roof, resting on the walls, overhanging all round.
    let roof_rot = Quat::from_rotation_x(-pitch);
    b.piece(Vec3::new(x, (lo + hi) * 0.5 + 0.03, z), Vec3::new(hw * 2.0 + 0.4, 0.04, (hd * 2.0) / pitch.cos() + 0.5), roof_rot, rust, Vec3::new(x, 0.0, z));
    // Rafters showing under the eaves.
    for k in 0..5 {
        let rx = x - hw + 0.1 + k as f32 * (hw * 2.0 - 0.2) / 4.0;
        b.deco(Cuboid::new(0.06, 0.09, (hd * 2.0) / pitch.cos() + 0.4).into(), &wood.handle, Transform::from_xyz(rx, (lo + hi) * 0.5 - 0.04, z).with_rotation(roof_rot));
    }
    b.wall(Vec3::new(x - hw - 0.2, -0.02, z - hd - 0.2), Vec3::new(x + hw + 0.2, 0.05, z + hd + 0.2), wood);

    // The door, on a hinge at its left edge. Opened by the story.
    let hinge = b.commands.spawn((Transform::from_xyz(door.0, 0.0, z - hd + t * 0.5), Visibility::default())).id();
    let leaf = b.piece(Vec3::new((door.1 - door.0) * 0.5, door.2 * 0.5 + 0.03, 0.0), Vec3::new(door.1 - door.0, door.2 - 0.04, 0.04), Quat::IDENTITY, door_m, Vec3::new(x, 0.0, 0.0));
    b.commands.entity(hinge).add_child(leaf);
    let handle_m = metal.clone();
    let knob = b.commands.spawn((Mesh3d(b.meshes.add(Sphere::new(0.03))), MeshMaterial3d(handle_m), Transform::from_xyz(door.1 - door.0 - 0.1, 1.0, -0.04))).id();
    b.commands.entity(hinge).add_child(knob);
    let col = b.colliders.len();
    b.colliders.push(Aabb::new(Vec3::new(door.0, 0.0, z - hd - 0.02), Vec3::new(door.1, door.2, z - hd + t + 0.02)));
    let door_box = Aabb::new(Vec3::new(door.0, 0.0, z - hd - 0.2), Vec3::new(door.1, door.2, z - hd + 0.2));
    b.commands.entity(hinge).insert(Interactable {
        prompt: "Open the shed".into(),
        bounds: door_box,
        action: Action::Story(StoryAction::OpenShed),
    });

    // Inside: a workbench, junk, and the axe hanging on the back wall.
    b.piece(Vec3::new(x + 0.6, 0.85, z + hd - 0.4), Vec3::new(1.6, 0.06, 0.6), Quat::IDENTITY, wood, Vec3::ZERO);
    for dx in [-0.15, 1.35] {
        b.piece(Vec3::new(x + dx, 0.42, z + hd - 0.4), Vec3::new(0.06, 0.84, 0.5), Quat::IDENTITY, wood, Vec3::ZERO);
    }
    b.colliders.push(Aabb::new(Vec3::new(x - 0.2, 0.0, z + hd - 0.7), Vec3::new(x + 1.4, 0.9, z + hd)));
    let can_m = mats.add(StandardMaterial { base_color: Color::srgb(0.55, 0.12, 0.08), perceptual_roughness: 0.6, metallic: 0.6, ..default() });
    b.deco(Cylinder::new(0.1, 0.3).into(), &can_m, Transform::from_xyz(x + 1.0, 1.03, z + hd - 0.35));

    let axe = b.commands.spawn((Transform::from_xyz(x - 0.8, 1.3, z + hd - t - 0.05).with_rotation(Quat::from_rotation_z(0.25)), Visibility::default())).id();
    let haft_m = mats.add(StandardMaterial { base_color: Color::srgb(0.55, 0.38, 0.2), perceptual_roughness: 0.55, ..default() });
    let head_m = mats.add(StandardMaterial { base_color: Color::srgb(0.45, 0.45, 0.47), metallic: 1.0, perceptual_roughness: 0.35, ..default() });
    let edge_m = mats.add(StandardMaterial { base_color: Color::srgb(0.85, 0.85, 0.87), metallic: 1.0, perceptual_roughness: 0.15, ..default() });
    for (mesh, m, tr) in axe_parts() {
        let mat = match m {
            0 => haft_m.clone(),
            1 => head_m.clone(),
            _ => edge_m.clone(),
        };
        let e = b.commands.spawn((Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(mat), tr)).id();
        b.commands.entity(axe).add_child(e);
    }
    let axe_pos = Vec3::new(x - 0.8, 1.3, z + hd - 0.1);
    b.commands.entity(axe).insert(Interactable {
        prompt: "Take the axe".into(),
        bounds: Aabb::from_center_size(axe_pos, Vec3::new(0.5, 0.9, 0.3)),
        action: Action::Story(StoryAction::TakeAxe),
    });
    b.commands.insert_resource(StoryProps {
        door_trap: Some(Aabb::new(Vec3::new(-1.6, -0.5, -8.35), Vec3::new(1.6, 3.0, -7.7))),
        shed_door: Some((hinge, col)),
        axe: Some(axe),
        glass_mat: mats.add(StandardMaterial {
            base_color: Color::srgba(0.6, 0.66, 0.62, 0.5),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.05,
            reflectance: 0.8,
            ..default()
        }),
        shard_mesh: b.meshes.add(Triangle3d::new(Vec3::new(-0.5, 0.0, -0.4), Vec3::new(0.5, 0.0, -0.2), Vec3::new(0.0, 0.003, 0.6))),
    });
}

/// An axe, about 80 cm long, head up: (mesh, 0 haft / 1 head / 2 edge, transform).
pub fn axe_parts() -> Vec<(Mesh, u8, Transform)> {
    vec![
        (Capsule3d::new(0.018, 0.74).into(), 0, Transform::from_xyz(0.0, 0.0, 0.0)),
        (Cuboid::new(0.16, 0.07, 0.03).into(), 1, Transform::from_xyz(0.05, 0.36, 0.0)),
        (Cuboid::new(0.04, 0.12, 0.012).into(), 2, Transform::from_xyz(0.14, 0.36, 0.0)),
        (Cuboid::new(0.045, 0.05, 0.034).into(), 1, Transform::from_xyz(-0.04, 0.36, 0.0)),
    ]
}

/// Brick seen bare: 0.25 x 0.077 m courses, 1 m per texture repeat.
fn brick_texture() -> tex::Pbr {
    tex::bake(512, 3.0, |u, v| {
        let rows = 13.0;
        let row = (v * rows).floor();
        let bu = u * 4.0 + 0.5 * (row % 2.0);
        let (cx, fx, fy) = (bu.floor(), bu.fract(), (v * rows).fract());
        let mortar = 1.0 - tex::smoothstep(0.0, 0.05, fx) * tex::smoothstep(1.0, 0.95, fx) * tex::smoothstep(0.0, 0.16, fy) * tex::smoothstep(1.0, 0.84, fy);
        let h = tex::hash(cx as i32 & 3, row as i32, 0, 611);
        let grain = tex::fbm2(u * 24.0, v * 24.0, 24, 3, 612);
        let mut c = Vec3::new(0.58, 0.55, 0.5).lerp(Vec3::new(0.52, 0.32, 0.24), tex::smoothstep(0.45, 0.75, h));
        c *= 0.8 + 0.35 * grain;
        let col = c.lerp(Vec3::new(0.46, 0.44, 0.4), mortar);
        tex::Px { color: col, height: (1.0 - mortar) * (0.7 + 0.3 * grain), rough: 0.92, metal: 0.0 }
    })
}

/// What's lying around the building: brick and concrete debris thickest along
/// the walls, rubble heaps, the stumps of an outbuilding's walls, heaps of dead
/// brush, a few beams; on the roof, squat vent stacks.
fn debris(b: &mut Builder, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, rng: &mut Rng, raw: &Mat, wood: &Mat) {
    let (a, c) = BUILDING;
    let brick_tex = brick_texture();
    let brick = Mat {
        handle: mats.add(StandardMaterial {
            base_color_texture: Some(images.add(brick_tex.albedo)),
            normal_map_texture: Some(images.add(brick_tex.normal)),
            metallic_roughness_texture: Some(images.add(brick_tex.mr)),
            perceptual_roughness: 1.0,
            metallic: 1.0,
            ..default()
        }),
        tile: 1.0,
    };
    let base = mats.get(&raw.handle).cloned().unwrap_or_default();
    let tinted = |mats: &mut Assets<StandardMaterial>, col: Color| mats.add(StandardMaterial { base_color: col, ..base.clone() });
    let brick_bits = [
        tinted(mats, Color::srgb(0.95, 0.62, 0.5)),
        tinted(mats, Color::srgb(0.85, 0.5, 0.4)),
        tinted(mats, Color::srgb(1.0, 0.95, 0.88)),
        tinted(mats, Color::srgb(0.7, 0.66, 0.6)),
    ];
    let render_bits = [tinted(mats, Color::srgb(1.05, 0.85, 0.82)), tinted(mats, Color::srgb(1.05, 0.98, 0.88))];
    let concrete = raw.handle.clone();
    let twig_m = mats.add(StandardMaterial { base_color: Color::srgb(0.17, 0.14, 0.12), perceptual_roughness: 0.95, ..default() });
    let brick_mesh = b.meshes.add(Cuboid::new(0.25, 0.065, 0.12));
    let half_mesh = b.meshes.add(Cuboid::new(0.12, 0.065, 0.12));
    let chunk_mesh = b.meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let flake_mesh = b.meshes.add(Cuboid::new(1.0, 0.02, 1.0));

    // A point near the building: along a random wall, pushed out by a distance
    // that's mostly small.
    let near_wall = |rng: &mut Rng, spread: f32| -> Vec2 {
        let side = rng.below(4);
        let d = 0.2 + spread * rng.f() * rng.f();
        match side {
            0 => Vec2::new(rng.range(a.x, c.x), a.y - d),
            1 => Vec2::new(rng.range(a.x, c.x), c.y + d),
            2 => Vec2::new(a.x - d, rng.range(a.y, c.y)),
            _ => Vec2::new(c.x + d, rng.range(a.y, c.y)),
        }
    };
    let door_path = |p: Vec2| p.x.abs() < 2.2 && p.y < a.y && p.y > a.y - 16.0;

    // Loose bricks, halves and broken render along the walls.
    for i in 0..1400 {
        let p = near_wall(rng, 9.0);
        if door_path(p) {
            continue;
        }
        let (mesh, m) = if i % 5 == 0 { (half_mesh.clone(), &brick_bits[rng.below(4)]) } else { (brick_mesh.clone(), &brick_bits[rng.below(4)]) };
        let on_edge = rng.chance(0.25);
        let rot = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(if on_edge { FRAC_PI_2 } else { rng.range(-0.12, 0.12) });
        let y = if on_edge { 0.04 } else { 0.02 };
        b.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), Transform::from_xyz(p.x, y, p.y).with_rotation(rot)));
    }
    for _ in 0..500 {
        let p = near_wall(rng, 5.0);
        if door_path(p) {
            continue;
        }
        let s = rng.range(0.08, 0.35);
        let m = &render_bits[rng.below(2)];
        b.commands.spawn((
            Mesh3d(flake_mesh.clone()),
            MeshMaterial3d(m.clone()),
            Transform::from_xyz(p.x, 0.01, p.y)
                .with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_z(rng.range(-0.15, 0.15)))
                .with_scale(Vec3::new(s, 1.0, s * rng.range(0.4, 1.0))),
        ));
    }
    // Concrete chunks, further out too.
    for _ in 0..260 {
        let p = near_wall(rng, 16.0);
        if door_path(p) {
            continue;
        }
        let s = Vec3::new(rng.range(0.1, 0.55), rng.range(0.06, 0.3), rng.range(0.1, 0.5));
        if s.x.max(s.z) > 0.32 {
            let r = s.x.max(s.z) * 0.4;
            b.invisible(Vec3::new(p.x - r, -0.1, p.y - r), Vec3::new(p.x + r, s.y * 0.6, p.y + r));
        }
        b.commands.spawn((
            Mesh3d(chunk_mesh.clone()),
            MeshMaterial3d(concrete.clone()),
            Transform::from_xyz(p.x, s.y * 0.35, p.y)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, rng.range(0.0, TAU), rng.range(-0.3, 0.3), rng.range(-0.3, 0.3)))
                .with_scale(s),
        ));
    }

    // Rubble heaps: brick and concrete piled into mounds.
    let heaps = [(Vec2::new(-30.0, -13.5), 2.6, 1.0), (Vec2::new(-45.0, 12.0), 3.2, 1.3), (Vec2::new(16.5, -3.0), 2.2, 0.8), (Vec2::new(-8.0, -12.5), 1.6, 0.55), (Vec2::new(5.0, 13.0), 2.4, 0.9)];
    for (centre, r, h) in heaps {
        let n = (r * r * 40.0) as usize;
        for _ in 0..n {
            let ang = rng.range(0.0, TAU);
            let rr = r * rng.f().sqrt();
            let p = centre + Vec2::new(ang.cos(), ang.sin()) * rr;
            let top = h * (1.0 - (rr / r).powi(2)).max(0.0);
            let y = top * rng.range(0.55, 1.0);
            let big = rng.chance(0.3);
            let (mesh, m, scale) = if big {
                (chunk_mesh.clone(), concrete.clone(), Vec3::new(rng.range(0.15, 0.6), rng.range(0.08, 0.3), rng.range(0.15, 0.5)))
            } else {
                (brick_mesh.clone(), brick_bits[rng.below(4)].clone(), Vec3::ONE)
            };
            b.commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(m),
                Transform::from_xyz(p.x, y, p.y).with_rotation(Quat::from_euler(EulerRot::YXZ, rng.range(0.0, TAU), rng.range(-0.8, 0.8), rng.range(-0.8, 0.8))).with_scale(scale),
            ));
        }
        // Solid: stepped tiers you can clamber up.
        let tiers = ((h / 0.3).ceil() as usize).max(1);
        for t in 0..tiers {
            let top = h * (t + 1) as f32 / tiers as f32;
            let reach = r * (1.0 - top / h).max(0.0).sqrt() * 0.92 + 0.15;
            b.invisible(Vec3::new(centre.x - reach, -0.1, centre.y - reach), Vec3::new(centre.x + reach, top * 0.9, centre.y + reach));
        }
    }

    // What's left of an outbuilding east of the hall: brick wall stumps with broken tops.
    let stumps = [(Vec2::new(17.0, -8.0), Vec2::new(26.0, -8.0)), (Vec2::new(26.0, -8.0), Vec2::new(26.0, 2.0)), (Vec2::new(-58.0, -4.0), Vec2::new(-58.0, 6.0))];
    for (from, to) in stumps {
        let len = from.distance(to);
        let dir = (to - from) / len;
        let cols = (len / 0.25) as usize;
        let mut h = rng.range(0.4, 1.4);
        for k in 0..cols {
            h = (h + rng.range(-0.18, 0.18)).clamp(0.08, 1.6);
            if rng.chance(0.06) {
                continue; // a gap
            }
            let p = from + dir * (k as f32 + 0.5) * 0.25;
            let hw = Vec2::new(dir.x.abs() * 0.125 + dir.y.abs() * 0.12, dir.y.abs() * 0.125 + dir.x.abs() * 0.12);
            let top = (h * 13.0).round() / 13.0;
            b.wall(Vec3::new(p.x - hw.x, -0.02, p.y - hw.y), Vec3::new(p.x + hw.x, top, p.y + hw.y), &brick);
        }
    }

    // Heaps of dead brush and branches.
    for centre in [Vec2::new(-14.0, -14.0), Vec2::new(-38.0, 13.5), Vec2::new(14.5, 9.0), Vec2::new(-55.5, -10.0), Vec2::new(-2.0, 15.0)] {
        for _ in 0..70 {
            let ang = rng.range(0.0, TAU);
            let rr = 1.3 * rng.f().sqrt();
            let p0 = centre + Vec2::new(ang.cos(), ang.sin()) * rr;
            let y0 = 0.6 * (1.0 - (rr / 1.3).powi(2)) * rng.f();
            let len = rng.range(0.4, 1.6);
            let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.25, 0.5), rng.range(-1.0, 1.0)).normalize() * len;
            let a0 = Vec3::new(p0.x, y0, p0.y);
            let mid = a0 + d * 0.5 + Vec3::new(rng.range(-0.08, 0.08), rng.range(-0.05, 0.08), rng.range(-0.08, 0.08));
            let r = rng.range(0.005, 0.016);
            b.polyline(&[a0, mid, a0 + d], r, &twig_m);
            if rng.chance(0.5) {
                let fork = mid + Vec3::new(rng.range(-0.3, 0.3), rng.range(0.0, 0.25), rng.range(-0.3, 0.3));
                b.rod(mid, fork, r * 0.6, &twig_m);
            }
        }
    }

    // A few beams and boards thrown out of the windows.
    for _ in 0..14 {
        let p = near_wall(rng, 6.0);
        if door_path(p) {
            continue;
        }
        let size = Vec3::new(rng.range(1.2, 3.2), rng.range(0.03, 0.12), rng.range(0.12, 0.22));
        let tilt = rng.range(-0.1, 0.25);
        b.piece(Vec3::new(p.x, size.y * 0.5 + tilt.max(0.0) * size.x * 0.4, p.y), size, Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_z(tilt), wood, Vec3::new(p.x, 0.0, p.y));
    }

    // Vent stacks on the roof.
    let roof = crate::maps::extension::FLOORS as f32 * crate::maps::extension::LEVEL;
    let stack = b.meshes.add(Cylinder::new(0.38, 0.9).mesh().resolution(20));
    let cap = b.meshes.add(Cylinder::new(0.46, 0.06).mesh().resolution(20));
    let rust_cap = tinted(mats, Color::srgb(0.6, 0.35, 0.22));
    for x in [-46.0, -34.0, -22.0, -10.0, 2.0] {
        for z in [-3.2, 3.2] {
            if rng.chance(0.35) {
                continue;
            }
            b.commands.spawn((Mesh3d(stack.clone()), MeshMaterial3d(brick_bits[3].clone()), Transform::from_xyz(x, roof + 0.45, z)));
            b.commands.spawn((Mesh3d(cap.clone()), MeshMaterial3d(rust_cap.clone()), Transform::from_xyz(x, roof + 0.93, z).with_rotation(Quat::from_rotation_x(rng.range(-0.06, 0.06)))));
        }
    }
}
