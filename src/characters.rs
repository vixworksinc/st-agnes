//! Character models built from smooth meshes: the night security guard. Over two
//! metres of stooped, gaunt body in a zipped slate work jacket and a SECURITY cap,
//! a long craning neck, a small grey face with black pits for eyes and a thin
//! mouth stretched nearly ear to ear, and arms hanging to his knees that end in
//! long fingers with dark hooked nails. One hand holds his torch.
//!
//! Bodies are lathed: a vertical profile of elliptical cross-sections, so the
//! torso narrows at the waist and fills out at the chest, and the head is
//! egg-shaped rather than a ball. Limbs are tapered and hang from joint pivots
//! (`Joint`) that `guard.rs` swings to walk.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// A body surface from a profile of (height, half-width, half-depth, forward offset)
/// rings, bottom to top, closed at both ends. Facing -Z.
pub fn lathe(profile: &[(f32, f32, f32, f32)], seg: usize) -> Mesh {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for &(y, rx, rz, fz) in profile {
        for s in 0..seg {
            let a = s as f32 / seg as f32 * TAU;
            pos.push([a.cos() * rx, y, a.sin() * rz - fz]);
        }
    }
    let rings = profile.len();
    for r in 0..rings - 1 {
        for s in 0..seg {
            let a = (r * seg + s) as u32;
            let b = (r * seg + (s + 1) % seg) as u32;
            let c = a + seg as u32;
            let d = b + seg as u32;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    // Caps.
    let bottom = pos.len() as u32;
    let (y0, _, _, f0) = profile[0];
    pos.push([0.0, y0, -f0]);
    let top = pos.len() as u32;
    let (y1, _, _, f1) = profile[rings - 1];
    pos.push([0.0, y1, -f1]);
    for s in 0..seg {
        let a = s as u32;
        let b = ((s + 1) % seg) as u32;
        idx.extend_from_slice(&[bottom, a, b]);
        let o = ((rings - 1) * seg) as u32;
        idx.extend_from_slice(&[top, o + b, o + a]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_indices(Indices::U32(idx))
        .with_computed_normals()
}

/// A limb segment hanging down from its pivot: tapered, with rounded ends.
fn taper(top: f32, bottom: f32, len: f32) -> Mesh {
    let n = 7;
    let mut prof = Vec::new();
    // Rounded bottom end.
    for k in 0..=n {
        let a = k as f32 / n as f32 * FRAC_PI_2;
        prof.push((-len - bottom * a.cos() * 0.8, bottom * a.sin(), bottom * a.sin(), 0.0));
    }
    for k in 1..n {
        let t = k as f32 / n as f32;
        // A little muscle swell in the upper third.
        let r = bottom + (top - bottom) * t + (t * PI).sin() * 0.08 * top;
        prof.push((-len * (1.0 - t), r, r, 0.0));
    }
    for k in 0..=n {
        let a = (1.0 - k as f32 / n as f32) * FRAC_PI_2;
        prof.push((top * a.cos() * 0.8, top * a.sin().max(0.02), top * a.sin().max(0.02), 0.0));
    }
    lathe(&prof, 20)
}

/// What a joint pivot is, for the walk animation.
#[derive(Clone, Copy, PartialEq)]
pub enum JointKind {
    Hip,
    Knee,
    Shoulder,
    Elbow,
    /// The arm holding the torch out: doesn't swing.
    Held,
}

#[derive(Component)]
pub struct Joint {
    pub kind: JointKind,
    /// 0 for the left side, PI for the right: the stride phase offset.
    pub phase: f32,
    pub rest: Quat,
}

/// "SECURITY" in a 5 x 7 pixel face, white on clear, for the cap's front panel.
pub fn security_text() -> Image {
    const GLYPHS: [[&str; 7]; 8] = [
        ["01111", "10000", "10000", "01110", "00001", "00001", "11110"], // S
        ["11111", "10000", "10000", "11110", "10000", "10000", "11111"], // E
        ["01111", "10000", "10000", "10000", "10000", "10000", "01111"], // C
        ["10001", "10001", "10001", "10001", "10001", "10001", "01110"], // U
        ["11110", "10001", "10001", "11110", "10100", "10010", "10001"], // R
        ["11111", "00100", "00100", "00100", "00100", "00100", "11111"], // I
        ["11111", "00100", "00100", "00100", "00100", "00100", "00100"], // T
        ["10001", "10001", "01010", "00100", "00100", "00100", "00100"], // Y
    ];
    let (cols, rows, scale) = (8 * 6 + 1, 9, 4);
    let (w, h) = (cols * scale, rows * scale);
    let mut data = vec![0u8; w * h * 4];
    for (gi, g) in GLYPHS.iter().enumerate() {
        for (ry, row) in g.iter().enumerate() {
            for (rx, c) in row.chars().enumerate() {
                if c != '1' {
                    continue;
                }
                let (px, py) = (1 + gi * 6 + rx, 1 + ry);
                for sy in 0..scale {
                    for sx in 0..scale {
                        let i = ((py * scale + sy) * w + px * scale + sx) * 4;
                        data[i..i + 4].copy_from_slice(&[235, 235, 230, 255]);
                    }
                }
            }
        }
    }
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

pub struct GuardRig {
    /// The hand holding the torch: the spotlight goes here.
    pub torch_hand: Entity,
}

/// Build the guard under `root` (feet at the origin, facing -Z, 2.11 m tall to the cap).
pub fn guard(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, root: Entity) -> GuardRig {
    let mut mat = |c: Color, rough: f32, metal: f32| mats.add(StandardMaterial { base_color: c, perceptual_roughness: rough, metallic: metal, ..default() });
    // Palette: a washed-out slate work jacket, near-black trousers and boots, and
    // skin the grey-white of something that hasn't seen daylight in years.
    let jacket = mat(Color::srgb(0.05, 0.056, 0.066), 0.92, 0.0);
    let jacket_dark = mat(Color::srgb(0.028, 0.03, 0.036), 0.92, 0.0);
    let trousers = mat(Color::srgb(0.04, 0.042, 0.048), 0.8, 0.0);
    let leather = mat(Color::srgb(0.02, 0.02, 0.02), 0.35, 0.0);
    let skin = mat(Color::srgb(0.4, 0.38, 0.35), 0.78, 0.0);
    let skin_shadow = mat(Color::srgb(0.16, 0.14, 0.13), 0.85, 0.0);
    let void = mat(Color::srgb(0.0, 0.0, 0.0), 1.0, 0.0);
    let gum = mat(Color::srgb(0.12, 0.03, 0.03), 0.6, 0.0);
    let tooth = mat(Color::srgb(0.62, 0.58, 0.47), 0.45, 0.0);
    let nail = mat(Color::srgb(0.1, 0.085, 0.07), 0.3, 0.0);
    let silver = mat(Color::srgb(0.72, 0.72, 0.74), 0.3, 1.0);
    let zip = mat(Color::srgb(0.35, 0.36, 0.38), 0.4, 0.8);
    let text_m = mats.add(StandardMaterial {
        base_color_texture: Some(images.add(security_text())),
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 0.8,
        ..default()
    });

    let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
        let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t)).id();
        commands.entity(parent).add_child(e);
        e
    };
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);

    // ---- torso: a long, narrow, round-shouldered body in a zipped jacket --------
    // (Forward offsets grow toward the top: he stoops, head pushed out ahead of him.)
    part(
        commands,
        root,
        lathe(&[(0.94, 0.13, 0.095, 0.0), (1.0, 0.142, 0.1, 0.0), (1.06, 0.145, 0.102, 0.002)], 28),
        &trousers,
        Transform::IDENTITY,
    );
    part(
        commands,
        root,
        lathe(
            &[
                (1.0, 0.152, 0.11, 0.0),
                (1.06, 0.15, 0.108, 0.004),
                (1.16, 0.138, 0.1, 0.01),
                (1.28, 0.142, 0.1, 0.018),
                (1.4, 0.152, 0.104, 0.028),
                (1.5, 0.16, 0.106, 0.04),
                (1.58, 0.155, 0.1, 0.052),
                (1.63, 0.12, 0.08, 0.062),
                (1.665, 0.055, 0.05, 0.07),
            ],
            28,
        ),
        &jacket,
        Transform::IDENTITY,
    );
    // Hem band, and the duty belt showing under it.
    part(commands, root, lathe(&[(0.995, 0.156, 0.114, 0.0), (1.035, 0.155, 0.113, 0.002)], 28), &jacket_dark, Transform::IDENTITY);
    part(commands, root, lathe(&[(0.955, 0.136, 0.1, 0.0), (0.99, 0.138, 0.101, 0.0)], 28), &leather, Transform::IDENTITY);
    part(commands, root, Cuboid::new(0.05, 0.1, 0.03).into(), &leather, at(-0.135, 0.93, -0.06).with_rotation(Quat::from_rotation_y(0.6)));
    part(commands, root, Cylinder::new(0.004, 0.08).into(), &leather, at(-0.148, 1.02, -0.06));
    part(commands, root, Torus::new(0.004, 0.014).into(), &silver, at(0.07, 0.94, -0.105).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    for k in 0..3 {
        part(commands, root, Cuboid::new(0.008, 0.035, 0.002).into(), &silver, at(0.063 + k as f32 * 0.008, 0.91, -0.106).with_rotation(Quat::from_rotation_z(0.25 - k as f32 * 0.25)));
    }
    // Zip down the front, following the stoop.
    for k in 0..6 {
        let y = 1.04 + k as f32 * 0.095;
        let fz = 0.004 + (y - 1.0) * 0.1;
        let r = if y < 1.3 { 0.104 } else { 0.11 };
        part(commands, root, Cuboid::new(0.008, 0.1, 0.004).into(), &zip, at(0.0, y, -(r + fz) + 0.002).with_rotation(Quat::from_rotation_x(-0.1)));
    }
    // Chest patch with SECURITY on it, a pocket flap opposite.
    part(commands, root, Cuboid::new(0.11, 0.035, 0.004).into(), &jacket_dark, at(0.075, 1.47, -0.142).with_rotation(Quat::from_rotation_y(-0.25) * Quat::from_rotation_x(-0.15)));
    part(commands, root, Rectangle::new(0.095, 0.019).into(), &text_m, at(0.075, 1.47, -0.1448).with_rotation(Quat::from_rotation_y(PI - 0.25) * Quat::from_rotation_x(0.15)));
    part(commands, root, Cuboid::new(0.085, 0.03, 0.006).into(), &jacket_dark, at(-0.075, 1.45, -0.141).with_rotation(Quat::from_rotation_y(0.25) * Quat::from_rotation_x(-0.15)));
    // Lower pockets.
    for sx in [-1.0, 1.0] {
        part(commands, root, Cuboid::new(0.004, 0.1, 0.006).into(), &jacket_dark, at(sx * 0.1, 1.12, -0.103).with_rotation(Quat::from_rotation_y(-sx * 0.6) * Quat::from_rotation_z(sx * 0.25)));
    }
    // Turned-up collar standing round the neck, open at the front.
    for sx in [-1.0, 1.0] {
        part(commands, root, Cuboid::new(0.075, 0.06, 0.012).into(), &jacket, at(sx * 0.045, 1.675, -0.11).with_rotation(Quat::from_rotation_y(sx * 0.7) * Quat::from_rotation_x(-0.35)));
        part(commands, root, Cuboid::new(0.08, 0.055, 0.012).into(), &jacket, at(sx * 0.065, 1.68, -0.045).with_rotation(Quat::from_rotation_y(sx * 1.4)));
    }
    // Shoulder radio.
    part(commands, root, Cuboid::new(0.032, 0.05, 0.024).into(), &leather, at(-0.12, 1.58, -0.12));

    // ---- neck and head ------------------------------------------------------------
    // Far too long a neck, thin and corded, craning forward.
    part(
        commands,
        root,
        lathe(
            &[
                (1.62, 0.05, 0.048, 0.06),
                (1.68, 0.04, 0.04, 0.075),
                (1.74, 0.034, 0.036, 0.092),
                (1.8, 0.033, 0.035, 0.108),
                (1.86, 0.036, 0.038, 0.122),
            ],
            20,
        ),
        &skin,
        Transform::IDENTITY,
    );
    // Tendons standing out down the front of it.
    for sx in [-1.0, 1.0] {
        part(commands, root, Capsule3d::new(0.007, 0.2).into(), &skin, at(sx * 0.018, 1.75, -0.125).with_rotation(Quat::from_rotation_x(-0.28) * Quat::from_rotation_z(sx * 0.12)));
    }
    // A narrow, long head, the jaw hanging low. Centre pushed forward by HF.
    const HF: f32 = 0.14;
    part(
        commands,
        root,
        lathe(
            &[
                (1.835, 0.025, 0.03, HF - 0.03),
                (1.85, 0.05, 0.055, HF - 0.012),
                (1.875, 0.06, 0.072, HF),
                (1.92, 0.064, 0.082, HF),
                (1.97, 0.07, 0.088, HF - 0.004),
                (2.01, 0.07, 0.086, HF - 0.008),
                (2.045, 0.058, 0.074, HF - 0.012),
                (2.07, 0.028, 0.038, HF - 0.014),
            ],
            24,
        ),
        &skin,
        Transform::IDENTITY,
    );
    let face_z = -(HF + 0.083);
    // Eyes: two deep black pits with sunken, shadowed rims. No eyes in them.
    for sx in [-1.0, 1.0] {
        part(commands, root, Sphere::new(0.024).into(), &skin_shadow, at(sx * 0.03, 1.985, face_z + 0.012).with_scale(Vec3::new(1.1, 1.2, 0.45)));
        part(commands, root, Sphere::new(0.019).into(), &void, at(sx * 0.03, 1.982, face_z + 0.006).with_scale(Vec3::new(1.0, 1.25, 0.4)));
        // Cheekbones jutting under them, hollows beneath.
        part(commands, root, Sphere::new(0.016).into(), &skin, at(sx * 0.05, 1.952, face_z + 0.02).with_scale(Vec3::new(1.2, 0.7, 0.8)));
        part(commands, root, Sphere::new(0.02).into(), &skin_shadow, at(sx * 0.052, 1.92, face_z + 0.03).with_scale(Vec3::new(0.7, 1.1, 0.4)));
        // Small flat ears, set low.
        part(commands, root, Sphere::new(0.02).into(), &skin, at(sx * 0.068, 1.95, -HF + 0.005).with_scale(Vec3::new(0.35, 1.0, 0.7)));
    }
    // A pinched little nose.
    part(commands, root, Capsule3d::new(0.008, 0.02).into(), &skin, at(0.0, 1.955, face_z - 0.006).with_rotation(Quat::from_rotation_x(0.3)));
    // The mouth: a thin slit stretched almost ear to ear, lips peeled back off a
    // row of small yellow teeth, the corners hooked up.
    let mouth_y = 1.895;
    part(commands, root, Capsule3d::new(0.008, 0.075).into(), &gum, at(0.0, mouth_y, face_z + 0.01).with_rotation(Quat::from_rotation_z(FRAC_PI_2)).with_scale(Vec3::new(1.0, 1.0, 0.6)));
    for k in 0..9 {
        let x = -0.036 + k as f32 * 0.009;
        let curve = (x / 0.04).powi(2) * 0.006;
        part(commands, root, Cuboid::new(0.0065, 0.009, 0.004).into(), &tooth, at(x, mouth_y + 0.002 + curve, face_z + 0.004 + (x / 0.04).powi(2) * 0.01));
    }
    for sx in [-1.0, 1.0] {
        part(commands, root, Capsule3d::new(0.004, 0.02).into(), &gum, at(sx * 0.052, mouth_y + 0.008, face_z + 0.026).with_rotation(Quat::from_rotation_y(sx * 0.6) * Quat::from_rotation_z(sx * 1.0)));
    }
    // Cap, worn low: crown, band, bill, button, SECURITY on the front panel.
    part(
        commands,
        root,
        lathe(
            &[
                (2.0, 0.074, 0.092, HF - 0.004),
                (2.035, 0.076, 0.094, HF - 0.006),
                (2.07, 0.07, 0.087, HF - 0.008),
                (2.095, 0.054, 0.066, HF - 0.01),
                (2.11, 0.02, 0.025, HF - 0.01),
            ],
            24,
        ),
        &jacket_dark,
        Transform::IDENTITY,
    );
    part(commands, root, Cylinder::new(0.072, 0.006).into(), &jacket_dark, at(0.0, 2.006, -HF - 0.115).with_scale(Vec3::new(1.0, 1.0, 0.72)).with_rotation(Quat::from_rotation_x(-0.18)));
    part(commands, root, Sphere::new(0.007).into(), &jacket_dark, at(0.0, 2.113, -HF + 0.01));
    part(commands, root, Rectangle::new(0.095, 0.019).into(), &text_m, at(0.0, 2.05, -HF - 0.09).with_rotation(Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.25)));

    // ---- limbs ------------------------------------------------------------------
    let joint = |commands: &mut Commands, parent: Entity, at_: Vec3, kind: JointKind, phase: f32, rest: Quat| {
        let e = commands.spawn((Joint { kind, phase, rest }, Transform::from_translation(at_).with_rotation(rest), Visibility::default())).id();
        commands.entity(parent).add_child(e);
        e
    };
    let mut torch_hand = None;
    for (sx, phase) in [(-1.0f32, 0.0f32), (1.0, PI)] {
        // Legs: long and thin, trousers bagging on them, heavy boots.
        let hip = joint(commands, root, Vec3::new(sx * 0.075, 1.06, 0.0), JointKind::Hip, phase, Quat::IDENTITY);
        part(commands, hip, taper(0.068, 0.052, 0.5), &trousers, Transform::IDENTITY);
        let knee = joint(commands, hip, Vec3::new(0.0, -0.505, 0.0), JointKind::Knee, phase, Quat::IDENTITY);
        part(commands, knee, taper(0.054, 0.05, 0.45), &trousers, Transform::IDENTITY);
        part(commands, knee, Capsule3d::new(0.046, 0.15).into(), &leather, at(0.0, -0.5, -0.045).with_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(1.0, 1.0, 0.75)));
        part(commands, knee, Cuboid::new(0.095, 0.024, 0.28).into(), &leather, at(0.0, -0.535, -0.045));

        // Arms: much too long, hanging to the knees in loose sleeves.
        let held = sx > 0.0;
        let rest = if held { Quat::from_rotation_x(0.85) * Quat::from_rotation_z(0.12) } else { Quat::from_rotation_z(-sx * 0.05) * Quat::from_rotation_x(0.08) };
        let shoulder = joint(commands, root, Vec3::new(sx * 0.17, 1.57, -0.045), if held { JointKind::Held } else { JointKind::Shoulder }, phase + PI, rest);
        part(commands, shoulder, Sphere::new(0.056).into(), &jacket, Transform::IDENTITY);
        part(commands, shoulder, taper(0.054, 0.044, 0.37), &jacket, Transform::IDENTITY);
        let elbow_rest = if held { Quat::from_rotation_x(0.5) } else { Quat::from_rotation_x(0.12) };
        let elbow = joint(commands, shoulder, Vec3::new(0.0, -0.375, 0.0), if held { JointKind::Held } else { JointKind::Elbow }, phase + PI, elbow_rest);
        part(commands, elbow, taper(0.044, 0.036, 0.33), &jacket, Transform::IDENTITY);
        // Cuff, then the bare wrist: bony, the skin too tight.
        part(commands, elbow, lathe(&[(-0.345, 0.04, 0.04, 0.0), (-0.32, 0.041, 0.041, 0.0)], 16), &jacket_dark, Transform::IDENTITY);
        part(commands, elbow, Capsule3d::new(0.018, 0.04).into(), &skin, at(0.0, -0.37, 0.0));
        if held {
            // The torch hand: the long fingers wrapped round the grip.
            part(commands, elbow, Cuboid::new(0.05, 0.07, 0.026).into(), &skin, at(0.0, -0.42, 0.0));
            part(commands, elbow, Cylinder::new(0.02, 0.2).into(), &leather, at(0.0, -0.45, 0.0));
            for f in 0..4 {
                let y = -0.4 - f as f32 * 0.018;
                part(commands, elbow, Torus::new(0.006, 0.024).into(), &skin, at(0.0, y, 0.0));
            }
            part(commands, elbow, Cylinder::new(0.031, 0.06).into(), &leather, at(0.0, -0.58, 0.0));
            part(commands, elbow, Torus::new(0.004, 0.029).into(), &silver, at(0.0, -0.61, 0.0));
            let hand = commands.spawn((Transform::from_xyz(0.0, -0.62, 0.0).looking_to(Vec3::NEG_Y, Vec3::Z), Visibility::default())).id();
            commands.entity(elbow).add_child(hand);
            torch_hand = Some(hand);
        } else {
            // The free hand: a narrow palm and four long, jointed fingers ending in
            // dark, thick nails, curled a little as if about to grab.
            part(commands, elbow, Cuboid::new(0.048, 0.085, 0.022).into(), &skin, at(0.0, -0.43, 0.0));
            for f in 0..4 {
                let x = -0.018 + f as f32 * 0.012;
                let len = [0.07, 0.085, 0.082, 0.065][f];
                let base = Vec3::new(x, -0.47, 0.0);
                let bend = 0.25 + f as f32 * 0.05;
                let r1 = Quat::from_rotation_x(-bend * 0.5);
                let mid = base + r1 * Vec3::new(0.0, -len, 0.0);
                let r2 = Quat::from_rotation_x(-bend * 1.3);
                let tip = mid + r2 * Vec3::new(0.0, -len * 0.85, 0.0);
                part(commands, elbow, Capsule3d::new(0.0055, len).into(), &skin, Transform::from_translation((base + mid) / 2.0).with_rotation(r1));
                part(commands, elbow, Capsule3d::new(0.0048, len * 0.85).into(), &skin, Transform::from_translation((mid + tip) / 2.0).with_rotation(r2));
                // Nail: a dark hooked point past the fingertip.
                let r3 = Quat::from_rotation_x(-bend * 2.0);
                let claw = tip + r3 * Vec3::new(0.0, -0.016, 0.0);
                part(commands, elbow, Cone { radius: 0.0055, height: 0.032 }.into(), &nail, Transform::from_translation(claw).with_rotation(r3 * Quat::from_rotation_x(PI)));
            }
            // Thumb.
            let tb = Vec3::new(sx * 0.026, -0.44, -0.01);
            let rt = Quat::from_rotation_z(sx * 0.5) * Quat::from_rotation_x(-0.4);
            let tt = tb + rt * Vec3::new(0.0, -0.06, 0.0);
            part(commands, elbow, Capsule3d::new(0.006, 0.05).into(), &skin, Transform::from_translation((tb + tt) / 2.0).with_rotation(rt));
            part(commands, elbow, Cone { radius: 0.0055, height: 0.028 }.into(), &nail, Transform::from_translation(tt + rt * Vec3::new(0.0, -0.014, 0.0)).with_rotation(rt * Quat::from_rotation_x(PI)));
        }
    }
    GuardRig { torch_hand: torch_hand.expect("torch hand") }
}

