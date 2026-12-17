//! What makes it read as a hospital from outside: rusted letters across the
//! front, an ambulance bay over the loading door with EMERGENCY on its fascia,
//! a red cross, a cracked car park with dead cars, burnt-out lamp posts, two
//! wrecked ambulances and a blue H sign by the old way in.

use bevy::prelude::*;

use crate::textures::Rng;
use crate::world::{Builder, Mat};

/// The car park in front of the building (x0, z0, x1, z1): trees stay out of it.
/// Every dead vehicle placed: centre on the ground, yaw, and rough size (width, height, length along local Z).
pub static VEHICLES: std::sync::Mutex<Vec<(Vec3, f32, Vec3)>> = std::sync::Mutex::new(Vec::new());

pub const LOT: (f32, f32, f32, f32) = (-44.0, -34.0, 24.0, -9.0);

const FONT: &[(char, [&str; 7])] = &[
    ('A', [" ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"]),
    ('C', [" ####", "#    ", "#    ", "#    ", "#    ", "#    ", " ####"]),
    ('E', ["#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####"]),
    ('G', [" ####", "#    ", "#    ", "#  ##", "#   #", "#   #", " ####"]),
    ('H', ["#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"]),
    ('I', ["#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "#####"]),
    ('L', ["#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####"]),
    ('M', ["#   #", "## ##", "# # #", "# # #", "#   #", "#   #", "#   #"]),
    ('N', ["#   #", "##  #", "# # #", "#  ##", "#   #", "#   #", "#   #"]),
    ('O', [" ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### "]),
    ('P', ["#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    "]),
    ('R', ["#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #"]),
    ('S', [" ####", "#    ", "#    ", " ### ", "    #", "    #", "#### "]),
    ('T', ["#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  "]),
    ('Y', ["#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  "]),
    ('.', ["     ", "     ", "     ", "     ", "     ", "     ", "  #  "]),
];

/// Block letters made of little bars, on a wall facing `-Z` (read from the north).
/// `fate(i)` per letter: None to leave it out, or Some(tilt in radians) — a
/// letter hanging off one fixing.
fn letters(b: &mut Builder, text: &str, centre: Vec3, px: f32, depth: f32, mat: &Handle<StandardMaterial>, fate: &dyn Fn(usize) -> Option<f32>) {
    let n = text.chars().count() as f32;
    let width = (n * 6.0 - 1.0) * px;
    // Seen from the north, reading left to right runs toward -X.
    let left = centre.x + width / 2.0;
    for (i, ch) in text.chars().enumerate() {
        let Some(glyph) = FONT.iter().find(|(c, _)| *c == ch).map(|(_, g)| g) else { continue };
        let Some(tilt) = fate(i) else { continue };
        let lx = left - i as f32 * 6.0 * px;
        // The letter hangs from its top-left fixing.
        let pivot = Vec3::new(lx, centre.y + 3.5 * px, centre.z);
        let rot = Quat::from_rotation_z(tilt);
        for (row, line) in glyph.iter().enumerate() {
            let cells: Vec<bool> = line.chars().map(|c| c == '#').collect();
            let mut c = 0;
            while c < cells.len() {
                if !cells[c] {
                    c += 1;
                    continue;
                }
                let start = c;
                while c < cells.len() && cells[c] {
                    c += 1;
                }
                let run = (c - start) as f32;
                let local = Vec3::new(-(start as f32 + run / 2.0) * px, -(row as f32 + 0.5) * px, 0.0);
                let at = pivot + rot * local;
                b.deco(Cuboid::new(run * px, px, depth).into(), mat, Transform::from_translation(at).with_rotation(rot));
            }
        }
    }
}

struct Paint {
    white: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    tyre: Handle<StandardMaterial>,
    blue: Handle<StandardMaterial>,
    chrome: Handle<StandardMaterial>,
}

/// A part of a vehicle: `local` centre and size in its own frame (front is -Z).
fn part(b: &mut Builder, at: Vec3, rot: Quat, local: Vec3, size: Vec3, mat: &Handle<StandardMaterial>) {
    b.deco(Cuboid::new(size.x, size.y, size.z).into(), mat, Transform::from_translation(at + rot * local).with_rotation(rot));
}

fn wheel(b: &mut Builder, at: Vec3, rot: Quat, local: Vec3, r: f32, p: &Paint) {
    let spin = rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    b.deco(Cylinder::new(r, 0.26).into(), &p.tyre, Transform::from_translation(at + rot * local).with_rotation(spin));
    b.deco(Cylinder::new(r * 0.55, 0.27).into(), &p.chrome, Transform::from_translation(at + rot * local).with_rotation(spin));
}

/// A boxy old ambulance. `sag` drops one front corner (a flat), `open` swings the back doors.
fn ambulance(b: &mut Builder, rng: &mut Rng, p: &Paint, rust: &Mat, pos: Vec3, yaw: f32, sag: f32, open: bool) {
    VEHICLES.lock().unwrap().push((pos, yaw, Vec3::new(2.3, 2.7, 5.6)));
    let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(sag * 0.06) * Quat::from_rotation_x(-sag * 0.03);
    let at = pos + Vec3::Y * (0.0 - sag * 0.12);
    // Chassis, hood, cab, the box behind.
    part(b, at, rot, Vec3::new(0.0, 0.5, 0.2), Vec3::new(1.9, 0.22, 5.8), &p.tyre);
    part(b, at, rot, Vec3::new(0.0, 0.95, -2.62), Vec3::new(2.0, 0.75, 0.75), &p.white);
    part(b, at, rot, Vec3::new(0.0, 1.35, -1.8), Vec3::new(2.05, 1.55, 0.95), &p.white);
    part(b, at, rot, Vec3::new(0.0, 1.7, 0.95), Vec3::new(2.25, 2.25, 4.1), &p.white);
    // Windscreen (cracked dark glass), side windows, the grille and bumper.
    part(b, at, rot, Vec3::new(0.0, 1.75, -2.28), Vec3::new(1.8, 0.62, 0.04), &p.glass);
    for sx in [-1.0, 1.0] {
        part(b, at, rot, Vec3::new(sx * 1.03, 1.75, -1.8), Vec3::new(0.03, 0.55, 0.7), &p.glass);
    }
    part(b, at, rot, Vec3::new(0.0, 0.92, -3.0), Vec3::new(1.4, 0.45, 0.04), &p.chrome);
    part(b, at, rot, Vec3::new(0.0, 0.55, -3.05), Vec3::new(2.05, 0.2, 0.14), &p.chrome);
    // The red band all round, and red crosses on the sides and roof.
    for sx in [-1.0, 1.0] {
        part(b, at, rot, Vec3::new(sx * 1.13, 1.35, 0.95), Vec3::new(0.02, 0.24, 4.1), &p.red);
        part(b, at, rot, Vec3::new(sx * 1.03, 1.1, -1.8), Vec3::new(0.02, 0.24, 0.95), &p.red);
        part(b, at, rot, Vec3::new(sx * 1.135, 2.15, 1.3), Vec3::new(0.02, 0.7, 0.22), &p.red);
        part(b, at, rot, Vec3::new(sx * 1.135, 2.15, 1.3), Vec3::new(0.02, 0.22, 0.7), &p.red);
    }
    part(b, at, rot, Vec3::new(0.0, 2.835, 1.3), Vec3::new(0.9, 0.02, 0.28), &p.red);
    part(b, at, rot, Vec3::new(0.0, 2.835, 1.3), Vec3::new(0.28, 0.02, 0.9), &p.red);
    // The light bar on the cab: dead, one lens smashed out.
    part(b, at, rot, Vec3::new(-0.45, 2.2, -1.9), Vec3::new(0.7, 0.14, 0.25), &p.red);
    part(b, at, rot, Vec3::new(0.45, 2.2, -1.9), Vec3::new(0.7, 0.14, 0.25), &p.blue);
    // Back doors: shut, or hanging open off their hinges.
    for sx in [-1.0f32, 1.0] {
        if open {
            let swing = Quat::from_rotation_y(sx * rng.range(1.2, 1.9));
            let hinge = Vec3::new(sx * 1.1, 1.7, 3.0);
            let r = rot * swing;
            b.deco(Cuboid::new(1.08, 2.1, 0.05).into(), &p.white, Transform::from_translation(at + rot * hinge + r * Vec3::new(-sx * 0.54, 0.0, 0.03)).with_rotation(r));
        } else {
            part(b, at, rot, Vec3::new(sx * 0.55, 1.7, 3.02), Vec3::new(1.06, 2.1, 0.04), &p.white);
        }
    }
    if open {
        // Inside: the dark, and a stretcher half out.
        part(b, at, rot, Vec3::new(0.0, 1.7, 2.95), Vec3::new(2.0, 2.0, 0.02), &p.glass);
        part(b, at, rot, Vec3::new(0.2, 0.95, 3.3), Vec3::new(0.6, 0.08, 1.4), &p.chrome);
    }
    // Rust bubbling out along the sills and round the arches.
    for _ in 0..7 {
        let z = rng.range(-2.6, 2.8);
        let sx = if rng.chance(0.5) { -1.0 } else { 1.0 };
        let w = rng.range(0.25, 0.8);
        part(b, at, rot, Vec3::new(sx * 1.131, rng.range(0.7, 1.05), z), Vec3::new(0.02, rng.range(0.12, 0.35), w), &rust.handle);
    }
    for (x, z) in [(-1.0, -2.2), (1.0, -2.2), (-1.0, 1.8), (1.0, 1.8)] {
        wheel(b, at, rot, Vec3::new(x, 0.42, z), 0.42, p);
    }
    // Something to walk into: an axis-aligned box round it.
    let (hx, hz) = if (yaw.sin()).abs() > 0.7 { (3.1, 1.15) } else { (1.15, 3.1) };
    b.invisible(pos - Vec3::new(hx, 0.0, hz), pos + Vec3::new(hx, 2.8, hz));
}

/// A real car (a Poly Haven scan) under a dusty tarp, left where it was parked. Without
/// wheels it sits down on its hubs, the tarp nearly touching the ground.
fn covered_car(b: &mut Builder, assets: &AssetServer, rng: &mut Rng, pos: Vec3, yaw: f32, wheels: bool) {
    VEHICLES.lock().unwrap().push((pos, yaw, Vec3::new(1.8, 1.45, 4.3)));
    let path = "models/covered_car/covered_car.gltf";
    let prim = |mesh: usize| assets.load::<Mesh>(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path));
    let mat = |index: usize| assets.load::<StandardMaterial>(GltfAssetLabel::Material { index, is_scale_inverted: false }.from_asset(path));
    // Settled unevenly: a little roll and pitch, lower without its wheels.
    let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(rng.range(-0.025, 0.025)) * Quat::from_rotation_z(rng.range(-0.03, 0.03));
    let at = pos - Vec3::Y * if wheels { 0.0 } else { 0.24 };
    let root = b.commands.spawn((Transform::from_translation(at).with_rotation(rot), Visibility::default())).id();
    let body = b.commands.spawn((Mesh3d(prim(4)), MeshMaterial3d(mat(1)), Transform::from_xyz(0.04, 0.0, 0.04))).id();
    b.commands.entity(root).add_child(body);
    if wheels {
        for (m, mi, t) in [(0, 0, Vec3::new(0.76, 0.3, 1.28)), (1, 1, Vec3::new(-0.68, 0.3, 1.28)), (2, 1, Vec3::new(-0.67, 0.3, -1.3)), (3, 0, Vec3::new(0.75, 0.3, -1.3))] {
            let w = b.commands.spawn((Mesh3d(prim(m)), MeshMaterial3d(mat(mi)), Transform::from_translation(t))).id();
            b.commands.entity(root).add_child(w);
        }
    }
    let (hx, hz) = if (yaw.sin()).abs() > 0.7 { (2.2, 0.92) } else { (0.92, 2.2) };
    b.invisible(pos - Vec3::new(hx, 0.0, hz), pos + Vec3::new(hx, 1.4, hz));
}

/// Loose tyres and rusted rims lying about.
fn junk(b: &mut Builder, assets: &AssetServer, rng: &mut Rng, around: Vec3, n: usize) {
    for i in 0..n {
        let name = if i % 2 == 0 { "old_tyre" } else { "rusted_wheel_rim_01" };
        let path = format!("models/{name}/{name}.gltf");
        let mesh = assets.load::<Mesh>(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(path.clone()));
        let mat = assets.load::<StandardMaterial>(GltfAssetLabel::Material { index: 0, is_scale_inverted: false }.from_asset(path));
        let a = rng.range(0.0, std::f32::consts::TAU);
        let d = rng.range(2.6, 4.2);
        let p = around + Vec3::new(a.cos() * d, 0.0, a.sin() * d);
        // Most lie flat; the odd one leans on its edge.
        let flat = rng.chance(0.75);
        let r = if name == "old_tyre" { 0.3 } else { 0.2 };
        let (y, rot) = if flat { (0.08, Quat::from_rotation_y(rng.f() * 6.28) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)) } else { (r - 0.02, Quat::from_rotation_y(rng.f() * 6.28) * Quat::from_rotation_z(rng.range(-0.15, 0.15))) };
        b.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_xyz(p.x, y, p.z).with_rotation(rot)));
    }
}

/// A rotting saloon car.
#[allow(dead_code)]
fn car(b: &mut Builder, rng: &mut Rng, p: &Paint, body: &Handle<StandardMaterial>, rust: &Mat, pos: Vec3, yaw: f32, wheels: bool) {
    VEHICLES.lock().unwrap().push((pos, yaw, Vec3::new(1.8, 1.45, 4.3)));
    let rot = Quat::from_rotation_y(yaw);
    let at = pos - Vec3::Y * if wheels { 0.0 } else { 0.32 };
    part(b, at, rot, Vec3::new(0.0, 0.68, 0.0), Vec3::new(1.75, 0.62, 4.4), body);
    part(b, at, rot, Vec3::new(0.0, 1.2, 0.25), Vec3::new(1.5, 0.45, 2.1), body);
    part(b, at, rot, Vec3::new(0.0, 1.2, 0.25), Vec3::new(1.52, 0.34, 1.9), &p.glass);
    part(b, at, rot, Vec3::new(0.0, 0.5, -2.22), Vec3::new(1.7, 0.16, 0.1), &p.chrome);
    part(b, at, rot, Vec3::new(0.0, 0.5, 2.22), Vec3::new(1.7, 0.16, 0.1), &p.chrome);
    for _ in 0..5 {
        let sx = if rng.chance(0.5) { -1.0 } else { 1.0 };
        part(b, at, rot, Vec3::new(sx * 0.881, rng.range(0.5, 0.85), rng.range(-1.9, 1.9)), Vec3::new(0.02, rng.range(0.15, 0.4), rng.range(0.3, 0.9)), &rust.handle);
    }
    if wheels {
        for (x, z) in [(-0.82, -1.35), (0.82, -1.35), (-0.82, 1.35), (0.82, 1.35)] {
            wheel(b, at, rot, Vec3::new(x, 0.34, z), 0.34, p);
        }
    }
    let (hx, hz) = if (yaw.sin()).abs() > 0.7 { (2.3, 0.95) } else { (0.95, 2.3) };
    b.invisible(pos - Vec3::new(hx, 0.0, hz), pos + Vec3::new(hx, 1.5, hz));
}

pub fn build(b: &mut Builder, assets: &AssetServer, mats: &mut Assets<StandardMaterial>, rng: &mut Rng, rust: &Mat, raw: &Mat, metal: &Handle<StandardMaterial>, gravel: &Mat) {
    VEHICLES.lock().unwrap().clear();
    // Paint over the concrete scan, so it comes out grimy, not clean.
    let grime = mats.get(&raw.handle).cloned().unwrap_or_default();
    let paint = |mats: &mut Assets<StandardMaterial>, c: Color, rough: f32| mats.add(StandardMaterial { base_color: c, perceptual_roughness: rough, ..grime.clone() });
    let p = Paint {
        white: paint(mats, Color::srgb(1.0, 0.98, 0.9), 0.75),
        red: paint(mats, Color::srgb(0.75, 0.06, 0.05), 0.7),
        blue: paint(mats, Color::srgb(0.08, 0.2, 0.75), 0.6),
        glass: mats.add(StandardMaterial { base_color: Color::srgb(0.02, 0.025, 0.03), perceptual_roughness: 0.15, ..default() }),
        tyre: mats.add(StandardMaterial { base_color: Color::srgb(0.03, 0.03, 0.03), perceptual_roughness: 0.95, ..default() }),
        chrome: metal.clone(),
    };
    let car_paint = [paint(mats, Color::srgb(0.32, 0.38, 0.45), 0.8), paint(mats, Color::srgb(0.5, 0.42, 0.28), 0.8), paint(mats, Color::srgb(0.42, 0.12, 0.09), 0.8), paint(mats, Color::srgb(0.3, 0.36, 0.28), 0.8)];
    let asphalt = paint(mats, Color::srgb(0.32, 0.32, 0.33), 0.95);
    let line = paint(mats, Color::srgb(0.75, 0.73, 0.62), 0.9);
    let red_letters = paint(mats, Color::srgb(0.7, 0.05, 0.04), 0.6);
    let white_board = paint(mats, Color::srgb(0.95, 0.95, 0.92), 0.7);

    // ---- the name across the front, rusted iron letters near the roof ---------------------
    let top = crate::maps::extension::FLOORS as f32 * crate::maps::extension::LEVEL;
    // One letter is gone, one hangs off a single fixing.
    letters(b, "ST. AGNES HOSPITAL", Vec3::new(0.0, top - 2.3, -8.42), 0.22, 0.12, &rust.handle, &|i| match i {
        14 => None,
        4 => Some(0.35),
        _ => Some(0.0),
    });

    // ---- the ambulance bay over the loading door -----------------------------------------
    let (bz0, bz1, by) = (-8.3, -14.2, 3.85);
    b.wall(Vec3::new(-5.2, by, bz1), Vec3::new(5.2, by + 0.14, bz0), raw);
    for x in [-4.8f32, 4.8] {
        b.wall(Vec3::new(x - 0.15, 0.0, bz1 + 0.1), Vec3::new(x + 0.15, by, bz1 + 0.4), raw);
    }
    // The fascia, EMERGENCY in red on what's left of the white.
    b.deco(Cuboid::new(10.4, 0.7, 0.12).into(), &white_board, Transform::from_xyz(0.0, by - 0.2, bz1 - 0.02));
    letters(b, "EMERGENCY", Vec3::new(0.0, by - 0.2, bz1 - 0.1), 0.075, 0.03, &red_letters, &|_| Some(0.0));
    // A red cross on the wall above.
    b.deco(Cuboid::new(0.55, 1.8, 0.1).into(), &red_letters, Transform::from_xyz(0.0, 6.2, -8.36));
    b.deco(Cuboid::new(1.8, 0.55, 0.1).into(), &red_letters, Transform::from_xyz(0.0, 6.2, -8.36));
    // Kerb and painted bay lines.
    b.deco(Cuboid::new(10.6, 0.15, 0.3).into(), raw_handle(raw), Transform::from_xyz(0.0, 0.07, bz1 + 0.15));

    // ---- the car park --------------------------------------------------------------------
    let (lx0, lz0, lx1, lz1) = LOT;
    // One old pour of concrete over the whole lot, broken up: long wandering cracks that
    // fork, potholes down to the dirt, and chunks heaved up by the roots.
    let concrete = Mat { handle: mats.get(&gravel.handle).cloned().map(|m| mats.add(StandardMaterial { base_color: Color::srgb(0.8, 0.8, 0.82), perceptual_roughness: 0.9, ..m })).unwrap_or_else(|| asphalt.clone()), tile: gravel.tile * 1.6 };
    b.piece(Vec3::new((lx0 + lx1) / 2.0, -0.005, (lz0 + lz1) / 2.0), Vec3::new(lx1 - lx0, 0.03, lz1 - lz0), Quat::IDENTITY, &concrete, Vec3::ZERO);
    let crack = mats.add(StandardMaterial { base_color: Color::srgb(0.03, 0.03, 0.025), perceptual_roughness: 1.0, ..default() });
    let soil = mats.add(StandardMaterial { base_color: Color::srgb(0.11, 0.09, 0.07), perceptual_roughness: 1.0, ..default() });
    let inside = |p: Vec2| p.x > lx0 + 0.3 && p.x < lx1 - 0.3 && p.y > lz0 + 0.3 && p.y < lz1 - 0.3;
    // A crack: a random walk that narrows as it goes and sometimes forks.
    fn walk(out: &mut Vec<(Vec2, Vec2, f32)>, rng: &mut Rng, inside: &dyn Fn(Vec2) -> bool, mut p: Vec2, mut dir: f32, len: usize, w: f32, depth: u32) {
        for i in 0..len {
            dir += rng.range(-0.45, 0.45);
            let step = rng.range(0.25, 0.6);
            let q = p + Vec2::new(dir.cos(), dir.sin()) * step;
            if !inside(q) {
                return;
            }
            let mid = (p + q) * 0.5;
            let ww = w * (1.0 - i as f32 / len as f32 * 0.7);
            let _ = mid;
            out.push((p, q, ww));
            if depth < 2 && rng.chance(0.08) {
                let side = if rng.chance(0.5) { 0.8 } else { -0.8 };
                walk(out, rng, inside, q, dir + side, len / 2, ww * 0.7, depth + 1);
            }
            p = q;
        }
    }
    let mut lines: Vec<(Vec2, Vec2, f32)> = Vec::new();
    for _ in 0..70 {
        let p = Vec2::new(rng.range(lx0, lx1), rng.range(lz0, lz1));
        let dir = rng.range(0.0, std::f32::consts::TAU);
        let len = 8 + rng.below(30);
        let w = rng.range(0.015, 0.045);
        walk(&mut lines, rng, &inside, p, dir, len, w, 0);
        if rng.chance(0.5) {
            walk(&mut lines, rng, &inside, p, dir + std::f32::consts::PI, len / 2, w, 0);
        }
    }
    // All the cracks as one flat mesh.
    {
        let (mut pos, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<u32>::new());
        for (p, q, w) in &lines {
            let d = (*q - *p).normalize_or_zero();
            let (p, q) = (*p - d * w, *q + d * w);
            let n = Vec2::new(-d.y, d.x) * *w * 0.5;
            let base = pos.len() as u32;
            for c in [p - n, p + n, q + n, q - n] {
                pos.push([c.x, 0.0115, c.y]);
            }
            idx.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 2, base + 1, base, base + 3, base + 2]);
        }
        let count = pos.len();
        let mesh = Mesh::new(bevy::render::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; count])
            .with_inserted_indices(bevy::render::mesh::Indices::U32(idx));
        b.commands.spawn((Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(crack.clone()), Transform::IDENTITY, bevy::pbr::NotShadowCaster));
    }
    // Potholes: ragged patches where the concrete has gone and the soil shows.
    for _ in 0..22 {
        let p = Vec2::new(rng.range(lx0 + 1.0, lx1 - 1.0), rng.range(lz0 + 1.0, lz1 - 1.0));
        let r = rng.range(0.3, 1.1);
        for _ in 0..4 {
            let o = Vec2::new(rng.range(-r, r), rng.range(-r, r)) * 0.4;
            let rr = r * rng.range(0.5, 0.9);
            b.deco(Cylinder::new(rr, 0.004).mesh().resolution(7).into(), &soil, Transform::from_xyz(p.x + o.x, 0.0117, p.y + o.y).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))).with_scale(Vec3::new(1.0, 1.0, rng.range(0.5, 1.0))));
            b.deco(Cylinder::new(rr + 0.04, 0.003).mesh().resolution(7).into(), &crack, Transform::from_xyz(p.x + o.x, 0.0112, p.y + o.y).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))));
        }
    }
    // Chunks broken loose and pushed up, edges showing.
    for _ in 0..12 {
        let p = Vec2::new(rng.range(lx0 + 1.0, lx1 - 1.0), rng.range(lz0 + 1.0, lz1 - 1.0));
        let r = rng.range(0.2, 0.5);
        let tilt = Quat::from_rotation_y(rng.range(0.0, 6.28)) * Quat::from_rotation_x(rng.range(-0.12, 0.12)) * Quat::from_rotation_z(rng.range(-0.12, 0.12));
        let mesh: Mesh = Cylinder::new(r, 0.05).mesh().resolution(4 + rng.below(2) as u32).into();
        b.deco(mesh, &concrete.handle, Transform::from_xyz(p.x, rng.range(-0.01, 0.03), p.y).with_rotation(tilt).with_scale(Vec3::new(rng.range(0.6, 1.4), 1.0, rng.range(0.4, 0.9))));
    }
    // Two rows of bays, west of the door, nose to the building and back to back.
    for row_z in [-12.0f32, -22.0] {
        let mut x = -40.0;
        while x < -14.0 {
            b.deco(Cuboid::new(0.1, 0.035, 4.6).into(), &line, Transform::from_xyz(x, 0.0, row_z - 2.3));
            x += 2.6;
        }
    }
    // Hatching where the ambulances stopped.
    for i in 0..6 {
        let x = 6.0 + i as f32 * 0.9;
        b.deco(Cuboid::new(0.12, 0.035, 3.0).into(), &line, Transform::from_xyz(x, 0.0, -11.5).with_rotation(Quat::from_rotation_y(0.6)));
    }
    // Dead cars, a few still on their wheels.
    let spots = [(-38.7, -12.1, 0.0), (-33.5, -12.0, 0.05), (-25.7, -12.2, -0.04), (-36.1, -22.2, 3.1), (-20.5, -22.0, 3.2), (-28.2, -17.0, 1.4)];
    for (i, (x, z, yaw)) in spots.into_iter().enumerate() {
        let wheels = i % 3 != 2;
        let _ = &car_paint;
        covered_car(b, assets, rng, Vec3::new(x, 0.02, z), yaw, wheels);
        if i % 2 == 0 {
            junk(b, assets, rng, Vec3::new(x, 0.0, z), 2);
        }
    }
    // The two ambulances: one left in its bay with a flat, one slewed across the lot with its doors open.
    ambulance(b, rng, &p, rust, Vec3::new(8.2, 0.0, -14.5), 0.08, 1.0, false);
    ambulance(b, rng, &p, rust, Vec3::new(-9.5, 0.0, -21.5), std::f32::consts::FRAC_PI_2 + 0.12, 0.0, true);
    junk(b, assets, rng, Vec3::new(8.2, 0.0, -14.5), 2);

    // Lamp posts, every one dead; one bent over.
    for (i, (x, z)) in [(-42.0, -18.0), (-14.0, -30.0), (-14.0, -10.5), (18.0, -12.0), (18.0, -28.0)].into_iter().enumerate() {
        let lean = if i == 3 { 0.35 } else { 0.0 };
        let base = Vec3::new(x, 0.0, z);
        let tip = base + Vec3::new(lean * 6.0, 6.5 - lean * 2.0, 0.0);
        b.rod(base, tip, 0.08, metal);
        let arm = tip + Vec3::new(0.0, 0.0, 1.2);
        b.rod(tip, arm, 0.05, metal);
        b.deco(Cuboid::new(0.35, 0.14, 0.6).into(), &p.tyre, Transform::from_translation(arm - Vec3::Y * 0.07));
        b.invisible(base - Vec3::new(0.15, 0.0, 0.15), base + Vec3::new(0.15, 3.0, 0.15));
    }

    // ---- a blue H by the way in, and a sign pointing to the ambulance bay --------------------
    let post = Vec3::new(14.0, 0.0, -24.0);
    b.rod(post, post + Vec3::Y * 3.2, 0.06, metal);
    b.deco(Cuboid::new(1.3, 1.3, 0.06).into(), &p.blue, Transform::from_translation(post + Vec3::new(0.0, 3.6, -0.06)));
    letters(b, "H", post + Vec3::new(0.0, 3.6, -0.1), 0.13, 0.03, &white_board, &|_| Some(0.0));
    b.invisible(post - Vec3::new(0.12, 0.0, 0.12), post + Vec3::new(0.12, 3.0, 0.12));
    let post2 = Vec3::new(12.0, 0.0, -18.0);
    for dx in [-1.1f32, 1.1] {
        b.rod(post2 + Vec3::X * dx, post2 + Vec3::new(dx, 2.2, 0.0), 0.04, metal);
    }
    b.deco(Cuboid::new(2.9, 0.55, 0.05).into(), &white_board, Transform::from_translation(post2 + Vec3::new(0.0, 2.25, -0.05)).with_rotation(Quat::IDENTITY));
    letters(b, "EMERGENCY", post2 + Vec3::new(0.0, 2.25, -0.09), 0.045, 0.02, &red_letters, &|_| Some(0.0));
    b.invisible(post2 - Vec3::new(1.2, 0.0, 0.1), post2 + Vec3::new(1.2, 2.0, 0.1));
}

fn raw_handle(m: &Mat) -> &Handle<StandardMaterial> {
    &m.handle
}
