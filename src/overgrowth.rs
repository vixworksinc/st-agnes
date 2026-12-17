//! Nature taking the place back: scanned bushes, ferns, nettles, grass tufts,
//! stumps and fallen trunks round the building and along the tree line; ivy
//! climbing the walls from the ground and hanging off the roof; moss and green
//! algae streaks down the facade under every sill.
//!
//! The ivy and moss are each one merged mesh, so the whole building's worth
//! costs a couple of draws.

use bevy::asset::RenderAssetUsages;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::maps::extension::{FLOORS, LEVEL, WX0};
use crate::textures::Rng;
use crate::world::Builder;

pub struct OvergrowthPlugin;

impl Plugin for OvergrowthPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, mask_blended);
    }
}

/// Scanned materials that come in as alpha-blended: cut out instead (far cheaper,
/// and they sort properly among a few hundred of them).
static MASKED: std::sync::Mutex<Vec<Handle<StandardMaterial>>> = std::sync::Mutex::new(Vec::new());

fn mask_blended(mut mats: ResMut<Assets<StandardMaterial>>) {
    let mut list = MASKED.lock().unwrap();
    if list.is_empty() {
        return;
    }
    list.retain(|h| match mats.get(h).map(|m| matches!(m.alpha_mode, AlphaMode::Blend)) {
        Some(true) => {
            if let Some(m) = mats.get_mut(h) {
                m.alpha_mode = AlphaMode::Mask(0.35);
            }
            false
        }
        Some(false) => false,
        None => true,
    });
}

/// One mesh of a scanned plant set: (mesh, material).
type Plant = (Handle<Mesh>, Handle<StandardMaterial>);

fn plants(assets: &AssetServer, model: &str, n: usize) -> Vec<Plant> {
    let path = format!("models/{model}/{model}.gltf");
    let mat: Handle<StandardMaterial> = assets.load(GltfAssetLabel::Material { index: 0, is_scale_inverted: false }.from_asset(path.clone()));
    (0..n).map(|mesh| (assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.clone())), mat.clone())).collect()
}

fn spawn(b: &mut Builder, p: &Plant, at: Vec3, yaw: f32, scale: f32, shadow: bool) {
    let mut e = b.commands.spawn((Mesh3d(p.0.clone()), MeshMaterial3d(p.1.clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(scale))));
    if !shadow {
        e.insert(NotShadowCaster);
    }
}

// ---- textures --------------------------------------------------------------------------

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ s.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32, s: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(ix, iy, s) + (hash(ix + 1, iy, s) - hash(ix, iy, s)) * ux;
    let b = hash(ix, iy + 1, s) + (hash(ix + 1, iy + 1, s) - hash(ix, iy + 1, s)) * ux;
    a + (b - a) * uy
}

fn fbm(x: f32, y: f32, s: u32) -> f32 {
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

fn image(w: usize, h: usize, px: Vec<[u8; 4]>) -> Image {
    let mut img = Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px.concat(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Four ivy leaves in a 2x2 atlas: lobed, dark and glossy, paler veins.
fn ivy_leaves() -> Image {
    const S: usize = 128;
    let mut px = vec![[0u8; 4]; 4 * S * S];
    for cell in 0..4 {
        let (ox, oy) = ((cell % 2) * S, (cell / 2) * S);
        let lobes = if cell == 3 { 3.0 } else { 5.0 };
        let tint = [Vec3::new(0.09, 0.2, 0.06), Vec3::new(0.12, 0.24, 0.07), Vec3::new(0.08, 0.17, 0.07), Vec3::new(0.16, 0.24, 0.08)][cell];
        for y in 0..S {
            for x in 0..S {
                // Leaf space: stem at the bottom centre, tip up.
                let u = (x as f32 + 0.5) / S as f32 * 2.0 - 1.0;
                let v = 1.0 - (y as f32 + 0.5) / S as f32 * 2.0;
                let p = Vec2::new(u, v + 0.15);
                let r = p.length();
                let th = p.y.atan2(p.x) - std::f32::consts::FRAC_PI_2;
                let edge = 0.62 + 0.3 * (th * lobes * 0.5).cos().abs().powf(0.7) - 0.18 * th.abs() / std::f32::consts::PI;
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
fn moss_patch() -> Image {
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
fn streaks() -> Image {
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
            let a = ((reach - t) * 3.0).clamp(0.0, 1.0) * (1.0 - side.powi(4)) * (0.55 + 0.45 * fbm(u * 40.0, t * 6.0, 37));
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

// ---- merged quads ----------------------------------------------------------------------

#[derive(Default)]
struct Quads {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Quads {
    /// A quad round `c` spanning ±`ax` and ±`ay`, showing the `uv` rectangle (u0, v0, u1, v1).
    fn quad(&mut self, c: Vec3, ax: Vec3, ay: Vec3, n: Vec3, uv: [f32; 4]) {
        let base = self.pos.len() as u32;
        for (sx, sy, u, v) in [(-1.0, -1.0, uv[0], uv[3]), (1.0, -1.0, uv[2], uv[3]), (1.0, 1.0, uv[2], uv[1]), (-1.0, 1.0, uv[0], uv[1])] {
            self.pos.push((c + ax * sx + ay * sy).to_array());
            self.nrm.push(n.to_array());
            self.uv.push([u, v]);
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// An outside face of the building: where it starts, which way it runs, which way it faces, how long.
struct Face {
    origin: Vec3,
    along: Vec3,
    out: Vec3,
    len: f32,
}

/// Is (u, height) on this face somewhere ivy can't start (a doorway, the bay canopy)?
fn blocked(f: &Face, u: f32) -> bool {
    let p = f.origin + f.along * u;
    f.out.z < -0.5 && p.x.abs() < 6.0
}

/// One ivy plant: a stem wandering up (or down, hanging) the wall, shedding leaves.
#[allow(clippy::too_many_arguments)]
fn ivy(leaves: &mut Quads, stems: &mut Quads, rng: &mut Rng, f: &Face, mut u: f32, mut h: f32, dir: f32, reach: f32, depth: u32) {
    let top = FLOORS as f32 * LEVEL + 0.9;
    let start_h = h;
    let mut drift = rng.range(-0.3, 0.3);
    let step = 0.14;
    let mut grown = 0.0;
    while grown < reach {
        let prev = f.origin + f.along * u + Vec3::Y * h;
        drift = (drift + rng.range(-0.25, 0.25)).clamp(-0.6, 0.6);
        u = (u + drift * step).clamp(0.2, f.len - 0.2);
        h += dir * step;
        grown += step;
        if h < 0.0 || h > top {
            break;
        }
        let at = f.origin + f.along * u + Vec3::Y * h;
        // The stem, flat on the wall.
        let mid = (prev + at) * 0.5 + f.out * 0.015;
        let ay = (at - prev) * 0.5;
        let w = (0.022 * (1.0 - grown / reach) + 0.008) * if depth == 0 { 1.0 } else { 0.7 };
        stems.quad(mid, f.out.cross(ay.normalize_or_zero()) * w, ay, f.out, [0.0, 0.0, 1.0, 1.0]);
        // Leaves: thick low down, thinning toward the tips.
        let thick = 1.0 - (grown / reach) * 0.6;
        let n = (rng.range(2.5, 5.5) * thick) as usize;
        for _ in 0..n {
            let spread = rng.range(0.05, 0.38) * thick;
            let ang = rng.range(0.0, std::f32::consts::TAU);
            let c = at + (f.along * ang.cos() + Vec3::Y * ang.sin()) * spread + f.out * rng.range(0.03, 0.14);
            let size = rng.range(0.09, 0.16) * if h < 3.0 { 1.25 } else { 1.0 };
            // Leaf plane: turned in the wall's plane, tipped out from it, drooping.
            let spin = Quat::from_axis_angle(f.out, rng.range(-1.2, 1.2));
            let tilt = Quat::from_axis_angle(spin * f.along, rng.range(0.4, 1.0));
            let up = tilt * spin * Vec3::Y;
            let right = tilt * spin * f.along;
            let nrm = right.cross(up).normalize_or_zero();
            let nrm = if nrm.dot(f.out) < 0.0 { -nrm } else { nrm };
            let cell = (rng.f() * 4.0) as u32 % 4;
            let (cu, cv) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5);
            leaves.quad(c, right * size, up * size, (nrm + Vec3::Y * 0.4).normalize(), [cu, cv, cu + 0.5, cv + 0.5]);
        }
        // Side shoots.
        if depth < 2 && rng.chance(0.025) {
            let left = reach - grown;
            let r = left * rng.range(0.3, 0.7);
            ivy(leaves, stems, rng, f, u, h, dir, r, depth + 1);
        }
    }
    let _ = start_h;
}

#[allow(clippy::too_many_arguments)]
pub fn build(b: &mut Builder, assets: &AssetServer, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, rng: &mut Rng) {
    let (ba, bb) = crate::story::BUILDING;
    let top = FLOORS as f32 * LEVEL;

    // ---- ivy and moss on the walls ---------------------------------------------------------
    let faces = [
        Face { origin: Vec3::new(ba.x, 0.0, ba.y), along: Vec3::X, out: Vec3::NEG_Z, len: bb.x - ba.x },
        Face { origin: Vec3::new(ba.x, 0.0, bb.y), along: Vec3::X, out: Vec3::Z, len: bb.x - ba.x },
        Face { origin: Vec3::new(ba.x, 0.0, ba.y), along: Vec3::Z, out: Vec3::NEG_X, len: bb.y - ba.y },
        Face { origin: Vec3::new(bb.x, 0.0, ba.y), along: Vec3::Z, out: Vec3::X, len: bb.y - ba.y },
    ];
    let mut leaves = Quads::default();
    let mut stems = Quads::default();
    let mut moss = Quads::default();
    let mut algae = Quads::default();
    for f in &faces {
        // Climbing from the ground, in clumps.
        let plants = (f.len / 1.6) as usize;
        for _ in 0..plants {
            let u = rng.range(0.5, f.len - 0.5);
            if blocked(f, u) || rng.chance(0.15) {
                continue;
            }
            let reach = if rng.chance(0.15) { rng.range(18.0, top) } else if rng.chance(0.4) { rng.range(7.0, 18.0) } else { rng.range(2.5, 7.0) };
            for k in 0..(rng.range(1.0, 3.5) as usize) {
                let (du, r) = (k as f32 * rng.range(-0.4, 0.4), reach * rng.range(0.6, 1.0));
                ivy(&mut leaves, &mut stems, rng, f, u + du, 0.0, 1.0, r, 0);
            }
        }
        // Hanging off the roof edge.
        for _ in 0..(f.len / 5.0) as usize {
            let u = rng.range(0.5, f.len - 0.5);
            let r = rng.range(2.0, 9.0);
            ivy(&mut leaves, &mut stems, rng, f, u, top + 0.85, -1.0, r, 0);
        }
        // Moss along the foot of the wall, and blotches higher up.
        let mut u = 0.3;
        while u < f.len - 0.3 {
            let w = rng.range(0.6, 1.6);
            let h = rng.range(0.4, 1.3);
            let c = f.origin + f.along * u + Vec3::Y * (h * 0.5 - 0.05) + f.out * 0.012;
            moss.quad(c, f.along * w, Vec3::Y * h * 0.5, f.out, [0.0, 0.0, 1.0, 1.0]);
            u += w * rng.range(0.9, 1.6);
        }
        for _ in 0..(f.len * 0.6) as usize {
            let s = rng.range(0.4, 1.4);
            let c = f.origin + f.along * rng.range(0.5, f.len - 0.5) + Vec3::Y * rng.range(1.5, top - 1.0) + f.out * 0.012;
            moss.quad(c, f.along * s, Vec3::Y * s * 0.7, f.out, [0.0, 0.0, 1.0, 1.0]);
        }
        // Algae running down from every floor line, where the water sits.
        for k in 1..=FLOORS {
            let y = k as f32 * LEVEL - 0.05;
            let mut u = rng.range(0.0, 2.0);
            while u < f.len - 1.0 {
                if rng.chance(0.55) {
                    let w = rng.range(0.8, 2.6);
                    let h = rng.range(0.8, 2.6);
                    let c = f.origin + f.along * (u + w * 0.5) + Vec3::Y * (y - h * 0.5) + f.out * 0.011;
                    algae.quad(c, f.along * w * 0.5, Vec3::Y * h * 0.5, f.out, [0.0, 0.0, 1.0, 1.0]);
                }
                u += rng.range(1.5, 4.0);
            }
        }
    }
    let leaf_m = mats.add(StandardMaterial {
        base_color_texture: Some(images.add(ivy_leaves())),
        alpha_mode: AlphaMode::Mask(0.5),
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.45,
        reflectance: 0.35,
        diffuse_transmission: 0.25,
        ..default()
    });
    let stem_m = mats.add(StandardMaterial { base_color: Color::srgb(0.16, 0.11, 0.07), perceptual_roughness: 0.9, double_sided: true, cull_mode: None, ..default() });
    let moss_m = mats.add(StandardMaterial { base_color_texture: Some(images.add(moss_patch())), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.1, ..default() });
    let algae_m = mats.add(StandardMaterial { base_color_texture: Some(images.add(streaks())), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.6, ..default() });
    // ---- creepers smothering the dead cars and ambulances ----
    let vehicles = crate::hospital::VEHICLES.lock().unwrap().clone();
    for &(pos, yaw, size) in &vehicles {
        let rot = Quat::from_rotation_y(yaw);
        let (hw, hl, ht) = (size.x * 0.5 + 0.03, size.z * 0.5 + 0.03, size.y + 0.03);
        // How far the green has got: some cars nearly buried, others just caught at the wheels.
        let reach = rng.range(0.55, 1.0);
        let n = (size.x * size.z * 55.0 * reach) as usize;
        for _ in 0..n {
            // A point on the body: the sides (thick low down) or the roof and bonnet.
            let side = rng.f();
            let (local, nrm) = if side < 0.62 {
                let h = rng.f().powf(0.6 + (1.0 - reach) * 1.4) * ht;
                let h = ht - h;
                let s2 = rng.f();
                if s2 < 0.35 {
                    (Vec3::new(-hw, h, rng.range(-hl, hl)), Vec3::NEG_X)
                } else if s2 < 0.7 {
                    (Vec3::new(hw, h, rng.range(-hl, hl)), Vec3::X)
                } else if s2 < 0.85 {
                    (Vec3::new(rng.range(-hw, hw), h, -hl), Vec3::NEG_Z)
                } else {
                    (Vec3::new(rng.range(-hw, hw), h, hl), Vec3::Z)
                }
            } else {
                // Spilling over the top in drifts.
                let z = rng.range(-hl, hl);
                let x = rng.range(-hw, hw);
                if rng.f() > reach * 0.9 {
                    continue;
                }
                (Vec3::new(x, ht * if z.abs() > hl * 0.55 && size.y < 2.0 { 0.62 } else { 1.0 }, z), Vec3::Y)
            };
            let c = pos + rot * (local + nrm * rng.range(0.0, 0.12));
            let n = rot * nrm;
            let size_l = rng.range(0.1, 0.19);
            let along = if n.y.abs() > 0.5 { rot * Vec3::X } else { Vec3::Y };
            let spin = Quat::from_axis_angle(n, rng.range(0.0, 6.28));
            let tilt = Quat::from_axis_angle(spin * along.cross(n).normalize_or_zero(), rng.range(0.3, 0.9));
            let right = tilt * spin * along.cross(n).normalize_or_zero();
            let up = tilt * spin * along;
            let cell = (rng.f() * 4.0) as u32 % 4;
            let (cu, cv) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5);
            leaves.quad(c, right * size_l, up * size_l, (n + Vec3::Y * 0.4).normalize(), [cu, cv, cu + 0.5, cv + 0.5]);
        }
    }
    info!("overgrowth: {} ivy leaves", leaves.pos.len() / 4);
    b.commands.spawn((Mesh3d(b.meshes.add(leaves.mesh())), MeshMaterial3d(leaf_m), Transform::IDENTITY));
    b.commands.spawn((Mesh3d(b.meshes.add(stems.mesh())), MeshMaterial3d(stem_m), Transform::IDENTITY, NotShadowCaster));
    b.commands.spawn((Mesh3d(b.meshes.add(moss.mesh())), MeshMaterial3d(moss_m), Transform::IDENTITY, NotShadowCaster));
    b.commands.spawn((Mesh3d(b.meshes.add(algae.mesh())), MeshMaterial3d(algae_m), Transform::IDENTITY, NotShadowCaster));

    // ---- scanned plants on the ground ----------------------------------------------------------
    // The shrubs' own glTF materials draw nothing here: give them a plain leaf material.
    let leafy = |mats: &mut Assets<StandardMaterial>, model: &str, n: usize| -> Vec<Plant> {
        let m = mats.add(StandardMaterial {
            base_color_texture: Some(assets.load(format!("models/{model}/textures/{model}_diff_1k.png"))),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 0.75,
            reflectance: 0.3,
            double_sided: true,
            cull_mode: None,
            diffuse_transmission: 0.25,
            ..default()
        });
        plants(assets, model, n).into_iter().map(|(mesh, _)| (mesh, m.clone())).collect()
    };
    let bushes = leafy(mats, "shrub_02", 4);
    let small = leafy(mats, "shrub_03", 4);
    let cover = leafy(mats, "shrub_04", 1);
    let ferns = plants(assets, "fern_02", 4);
    let nettles = plants(assets, "nettle_plant", 6);
    let weeds = plants(assets, "weed_plant_02", 5);
    let grass = plants(assets, "grass_medium_01", 11);
    MASKED.lock().unwrap().push(grass[0].1.clone());
    let stumps = [plants(assets, "tree_stump_01", 1), plants(assets, "tree_stump_02", 1)].concat();
    let trunks = [plants(assets, "dead_tree_trunk", 1), plants(assets, "dead_tree_trunk_02", 1)].concat();
    let roots = plants(assets, "root_cluster_01", 1);
    let branches = plants(assets, "dry_branches_medium_01", 3);

    let (lx0, lz0, lx1, lz1) = crate::hospital::LOT;
    let shed = Vec2::new(crate::outside::SHED.x, crate::outside::SHED.z);
    let near_wall = |p: Vec2| crate::outside::from_building(p.x, p.y);
    let in_lot = |p: Vec2| p.x > lx0 && p.x < lx1 && p.y > lz0 && p.y < lz1;
    let keep_out = |p: Vec2| near_wall(p) < 0.4 || p.distance(shed) < 5.0 || p.distance(Vec2::new(1.5, -24.0)) < 2.5;
    let mut pick = |rng: &mut Rng, lo: f32, hi: f32| -> Option<Vec2> {
        for _ in 0..30 {
            let p = Vec2::new(rng.range(ba.x - hi, bb.x + hi), rng.range(ba.y - hi, bb.y + hi));
            let d = near_wall(p);
            if d >= lo && d <= hi && !keep_out(p) {
                return Some(p);
            }
        }
        None
    };
    let at = |p: Vec2| Vec3::new(p.x, -0.02, p.y);

    // Bushes hugging the walls, and scattered out into the clearing.
    for i in 0..150 {
        let Some(p) = (if i < 70 { pick(rng, 0.5, 2.5) } else { pick(rng, 3.0, 34.0) }) else { continue };
        if in_lot(p) && !rng.chance(0.15) {
            continue;
        }
        let v = &bushes[(rng.f() * 4.0) as usize % 4];
        spawn(b, v, at(p), rng.range(0.0, 6.28), rng.range(0.75, 1.35), true);
    }
    for _ in 0..90 {
        let Some(p) = pick(rng, 0.4, 30.0) else { continue };
        if in_lot(p) {
            continue;
        }
        spawn(b, &small[(rng.f() * 4.0) as usize % 4], at(p), rng.range(0.0, 6.28), rng.range(1.6, 2.6), false);
    }
    for _ in 0..24 {
        let Some(p) = pick(rng, 0.4, 20.0) else { continue };
        if in_lot(p) {
            continue;
        }
        spawn(b, &cover[0], at(p), rng.range(0.0, 6.28), rng.range(1.6, 2.4), false);
    }
    // Ferns at the tree line, nettles in the corners and along the walls.
    for _ in 0..140 {
        let Some(p) = pick(rng, 12.0, 38.0) else { continue };
        if in_lot(p) {
            continue;
        }
        spawn(b, &ferns[(rng.f() * 4.0) as usize % 4], at(p), rng.range(0.0, 6.28), rng.range(1.8, 3.0), false);
    }
    for _ in 0..110 {
        let Some(p) = pick(rng, 0.3, 8.0) else { continue };
        spawn(b, &nettles[(rng.f() * 6.0) as usize % 6], at(p), rng.range(0.0, 6.28), rng.range(3.0, 4.8), false);
    }
    // Grass tufts everywhere, and weeds up through the cracks in the car park.
    for _ in 0..520 {
        let Some(p) = pick(rng, 0.2, 36.0) else { continue };
        if in_lot(p) && !rng.chance(0.3) {
            continue;
        }
        spawn(b, &grass[(rng.f() * 11.0) as usize % 11], at(p), rng.range(0.0, 6.28), rng.range(2.2, 3.6), false);
    }
    for _ in 0..90 {
        let p = Vec2::new(rng.range(lx0, lx1), rng.range(lz0, lz1));
        if keep_out(p) {
            continue;
        }
        spawn(b, &weeds[(rng.f() * 5.0) as usize % 5], Vec3::new(p.x, 0.0, p.y), rng.range(0.0, 6.28), rng.range(3.5, 5.5), false);
    }
    // Weeds, nettles and bushes crowding round every wreck, and sprouting from the bonnets.
    for &(pos, yaw, size) in &vehicles {
        let rot = Quat::from_rotation_y(yaw);
        let ring = |rng: &mut Rng, pad: f32| -> Vec3 {
            let (hw, hl) = (size.x * 0.5 + pad, size.z * 0.5 + pad);
            let t = rng.f() * 2.0 * (hw + hl);
            let l = if t < hw * 2.0 { Vec3::new(t - hw, 0.0, if rng.chance(0.5) { -hl } else { hl }) } else { Vec3::new(if rng.chance(0.5) { -hw } else { hw }, 0.0, t - hw * 2.0 - hl) };
            pos + rot * l
        };
        for _ in 0..26 {
            let pad = rng.range(-0.1, 0.5);
            let p = ring(rng, pad);
            spawn(b, &grass[(rng.f() * 11.0) as usize % 11], Vec3::new(p.x, 0.0, p.z), rng.range(0.0, 6.28), rng.range(2.5, 4.0), false);
        }
        for _ in 0..9 {
            let pad = rng.range(0.0, 0.6);
            let p = ring(rng, pad);
            spawn(b, &nettles[(rng.f() * 6.0) as usize % 6], Vec3::new(p.x, 0.0, p.z), rng.range(0.0, 6.28), rng.range(3.5, 5.2), false);
        }
        for _ in 0..5 {
            let pad = rng.range(0.1, 0.5);
            let p = ring(rng, pad);
            spawn(b, &weeds[(rng.f() * 5.0) as usize % 5], Vec3::new(p.x, 0.0, p.z), rng.range(0.0, 6.28), rng.range(4.0, 6.0), false);
        }
        for _ in 0..3 {
            let pad = rng.range(0.2, 0.7);
            let p = ring(rng, pad);
            spawn(b, &ferns[(rng.f() * 4.0) as usize % 4], Vec3::new(p.x, 0.0, p.z), rng.range(0.0, 6.28), rng.range(2.0, 3.0), false);
        }
        // A shrub or two pressed against it.
        for _ in 0..2 {
            let p = ring(rng, 0.4);
            spawn(b, &small[(rng.f() * 4.0) as usize % 4], Vec3::new(p.x, 0.0, p.z), rng.range(0.0, 6.28), rng.range(1.4, 2.2), true);
        }
        // Grass and weeds rooted in the muck on the roof and bonnet.
        for _ in 0..4 {
            let l = Vec3::new(rng.range(-size.x * 0.35, size.x * 0.35), size.y, rng.range(-size.z * 0.4, size.z * 0.4));
            spawn(b, &grass[(rng.f() * 11.0) as usize % 11], pos + rot * l, rng.range(0.0, 6.28), rng.range(1.5, 2.5), false);
        }
    }
    // Dead wood at the edge of the trees.
    for i in 0..44 {
        let Some(p) = pick(rng, 16.0, 38.0) else { continue };
        if in_lot(p) {
            continue;
        }
        let yaw = rng.range(0.0, 6.28);
        match i % 4 {
            0 => {
                spawn(b, &stumps[i / 4 % 2], at(p), yaw, rng.range(0.9, 1.4), true);
                b.invisible(Vec3::new(p.x - 0.6, 0.0, p.y - 0.6), Vec3::new(p.x + 0.6, 0.5, p.y + 0.6));
            }
            1 if i < 30 => {
                let t = &trunks[i / 4 % 2];
                spawn(b, t, at(p), yaw, 1.0, true);
                b.invisible(Vec3::new(p.x - 1.0, 0.0, p.y - 1.0), Vec3::new(p.x + 1.0, 0.5, p.y + 1.0));
            }
            2 if i < 20 => spawn(b, &roots[0], at(p), yaw, rng.range(0.8, 1.2), true),
            _ => spawn(b, &branches[i % 3], at(p), yaw, rng.range(1.0, 2.0), false),
        }
    }
    let _ = WX0;
}
