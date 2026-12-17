//! The player's own body, for shadows only: black hoodie (hood down), balaclava,
//! joggers, gloves and trainers.
//!
//! It lives on render layer 2: the sun lights layers 0 and 2, so the body casts a
//! full human shadow (walking legs, swinging arm, the torch held out in front)
//! onto the world and into the light shafts, but no camera ever draws it.

use bevy::prelude::*;
use bevy::render::view::RenderLayers;

use crate::player::{Player, WorldCamera};

pub const BODY_LAYER: usize = 2;

/// Render layers for a light that should light the world and cast the body's shadow.
pub fn shadow_layers() -> RenderLayers {
    RenderLayers::from_layers(&[0, BODY_LAYER])
}

pub struct BodyPlugin;

impl Plugin for BodyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(PostUpdate, pose.before(TransformSystem::TransformPropagate));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    Head,
    Hood,
    Neck,
    Torso,
    Pelvis,
    Thigh(bool),
    Shin(bool),
    Foot(bool),
    UpperArm(bool),
    Forearm(bool),
    Hand(bool),
    Torch,
}

#[derive(Component)]
struct BodyPart(Part);

// Bone lengths and radii (metres) for a 1.75 m adult.
const THIGH: f32 = 0.45;
const SHIN: f32 = 0.46;
const UPPER_ARM: f32 = 0.3;
const FOREARM: f32 = 0.28;
const HIP_HALF: f32 = 0.1;
const SHOULDER_HALF: f32 = 0.19;

#[derive(Resource, Default, Clone)]
pub(crate) struct Gait {
    phase: f32,
    amp: f32,
    air: f32,
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let layer = RenderLayers::layer(BODY_LAYER);
    let cloth = mats.add(StandardMaterial { base_color: Color::srgb(0.05, 0.05, 0.055), perceptual_roughness: 0.9, ..default() });
    let parts = part_meshes(&mut meshes);
    for (part, mesh) in parts {
        commands.spawn((BodyPart(part), Mesh3d(mesh), MeshMaterial3d(cloth.clone()), Transform::default(), layer.clone()));
    }
    commands.insert_resource(Gait::default());
}

/// Knee/elbow position for a two-bone limb from `root` to `target`, bending toward `bend`.
fn two_bone(root: Vec3, target: Vec3, a: f32, b: f32, bend: Vec3) -> (Vec3, Vec3) {
    let to = target - root;
    let d = to.length().clamp(0.05, a + b - 0.002);
    let dir = to.normalize_or(Vec3::NEG_Y);
    let end = root + dir * d;
    let x = (a * a - b * b + d * d) / (2.0 * d);
    let h = (a * a - x * x).max(0.0).sqrt();
    let side = (bend - dir * bend.dot(dir)).normalize_or(Vec3::Z);
    (root + dir * x + side * h, end)
}

/// Transform that stretches a unit-length (cylinder part 1.0) capsule between two points.
fn bone(p0: Vec3, p1: Vec3, radius: f32) -> Transform {
    let v = p1 - p0;
    let len = v.length().max(0.001);
    // Capsule3d::new(r, 1.0) is 1.0 + 2r tall; scale the cylinder part to the bone length.
    let sy = (len + radius) / (1.0 + 2.0 * radius);
    Transform::from_translation((p0 + p1) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, v / len))
        .with_scale(Vec3::new(1.0, sy, 1.0))
}

fn pose(
    time: Res<Time>,
    player: Res<Player>,
    mut gait: ResMut<Gait>,
    cam: Query<&Transform, (With<WorldCamera>, Without<BodyPart>)>,
    mut parts: Query<(&BodyPart, &mut Transform)>,
) {
    let Ok(cam) = cam.single() else { return };
    // Over the shoulder the camera is behind you: pose the body from where the eye is.
    let eye = Transform::from_translation(player.pos + Vec3::Y * (player.height - 0.12)).with_rotation(Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0));
    let cam = if player.third_person { &eye } else { cam };
    let dt = time.delta_secs().min(0.05);
    let p = PoseIn { pos: player.pos, yaw: player.yaw, height: player.height, speed: player.speed, on_ground: player.on_ground, sprinting: player.sprinting, bob_time: player.bob_time };
    for (part, t) in solve(cam, &p, &mut gait, dt) {
        for (bp, mut tr) in parts.iter_mut() {
            if bp.0 == part {
                *tr = t;
            }
        }
    }
}

/// What the pose needs to know about a body.
#[derive(Clone, Copy, Default)]
pub(crate) struct PoseIn {
    pub pos: Vec3,
    pub yaw: f32,
    pub height: f32,
    pub speed: f32,
    pub on_ground: bool,
    pub sprinting: bool,
    pub bob_time: f32,
}

/// Where every part of a body goes this frame: eye position and look from the
/// camera, the rest from how it is moving.
pub(crate) fn solve(cam: &Transform, p: &PoseIn, gait: &mut Gait, dt: f32) -> Vec<(Part, Transform)> {
    let mut out = Vec::with_capacity(18);
    // Gait: stride phase from the same clock as the head bob (one step per half cycle).
    gait.phase = p.bob_time;
    let amp_target = if p.on_ground { (p.speed / 4.2).min(1.5) } else { 0.0 };
    gait.amp += (amp_target - gait.amp) * (dt * 10.0).min(1.0);
    let air_target = if p.on_ground { 0.0 } else { 1.0 };
    gait.air += (air_target - gait.air) * (dt * 8.0).min(1.0);
    let (ph, amp, air) = (gait.phase, gait.amp, gait.air);

    let rot = Quat::from_rotation_y(p.yaw);
    let fwd = rot * Vec3::NEG_Z;
    let right = rot * Vec3::X;
    let up = Vec3::Y;
    let crouch = ((1.75 - p.height) / (1.75 - 1.1)).clamp(0.0, 1.0);
    let sprint = if p.sprinting && p.on_ground { 1.0 } else { 0.0 };

    let eye = cam.translation;
    let feet = p.pos;
    let head = eye - fwd * 0.07 + up * 0.03;
    let neck_top = head - up * 0.09 - fwd * 0.01;
    let lean = fwd * (0.06 * sprint + 0.12 * crouch);
    let chest = neck_top - up * 0.1 + lean * 0.5;
    // Hips: drop and push back when crouching so the knees come forward.
    let hip_y = (eye.y - feet.y) - 0.68 * (1.0 - crouch) - 0.45 * crouch;
    let pelvis = feet + up * hip_y.max(0.3) - fwd * (0.04 + 0.22 * crouch) + up * (ph * 2.0).cos().abs() * 0.02 * amp;


    out.push((Part::Head, Transform::from_translation(head).with_rotation(cam.rotation).with_scale(Vec3::new(0.85, 1.12, 1.05))));
    // The hood, bunched at the back of the neck.
    out.push((Part::Hood, Transform::from_translation(neck_top - fwd * 0.1 - up * 0.02).with_rotation(rot).with_scale(Vec3::new(1.15, 0.65, 0.8))));
    out.push((Part::Neck, bone(neck_top, chest + up * 0.08, 0.055)));
    let torso_mid = (chest + pelvis + up * 0.12) * 0.5;
    let torso_up = (chest - pelvis).normalize_or(up);
    out.push((Part::Torso,
        Transform::from_translation(torso_mid)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, torso_up) * rot)
            .with_scale(Vec3::new(1.0, ((chest - pelvis).length() - 0.12).max(0.2) / 0.5 + 0.2, 0.62))));
    out.push((Part::Pelvis, Transform::from_translation(pelvis).with_rotation(rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(1.0, 1.0, 0.7))));

    // Legs.
    for (side, sgn, off) in [(false, -1.0, 0.0), (true, 1.0, std::f32::consts::PI)] {
        let hip = pelvis + right * sgn * HIP_HALF;
        let s = (ph + off).sin();
        let lift = (ph + off).cos().max(0.0);
        let stride = 0.32 + 0.12 * sprint;
        let mut foot = feet + right * sgn * 0.12 + fwd * (s * stride * amp + 0.05 * crouch) + up * (0.045 + lift * 0.13 * amp);
        // In the air: knees up, feet tucked under.
        foot = foot.lerp(hip - up * 0.62 + fwd * (0.08 + 0.12 * sgn * 0.5), air);
        let (knee, ankle) = two_bone(hip, foot, THIGH, SHIN, fwd + up * 0.1);
        out.push((Part::Thigh(side), bone(hip, knee, 0.075)));
        out.push((Part::Shin(side), bone(knee, ankle, 0.055)));
        let toe_pitch = -s * 0.25 * amp;
        out.push((Part::Foot(side),
            Transform::from_translation(ankle - up * 0.03 + fwd * 0.07).with_rotation(rot * Quat::from_rotation_x(toe_pitch - std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(1.05, 1.0, 0.85))));
    }

    // Right arm holds the torch out where the first-person view shows it.
    let grip = cam.transform_point(Vec3::new(0.17, -0.2, -0.36));
    let shoulder_r = chest + right * SHOULDER_HALF + up * 0.04;
    let (elbow, wrist) = two_bone(shoulder_r, grip, UPPER_ARM, FOREARM, -up + right * 0.6 - fwd * 0.2);
    out.push((Part::UpperArm(true), bone(shoulder_r, elbow, 0.05)));
    out.push((Part::Forearm(true), bone(elbow, wrist, 0.042)));
    let look = cam.rotation;
    out.push((Part::Hand(true), Transform::from_translation(wrist + (look * Vec3::NEG_Z) * 0.04).with_rotation(look)));
    out.push((Part::Torch,
        Transform::from_translation(wrist + (look * Vec3::NEG_Z) * 0.1 + (look * Vec3::Y) * 0.01)
            .with_rotation(look * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));

    // Left arm swings opposite the left leg.
    let shoulder_l = chest - right * SHOULDER_HALF + up * 0.04;
    let swing = ph.sin() * 0.28 * amp * (1.0 + sprint);
    let hand_l = shoulder_l - up * (0.54 - 0.1 * air) + fwd * (swing + 0.05 + 0.15 * crouch) - right * 0.06 + up * 0.25 * air;
    let (elbow_l, wrist_l) = two_bone(shoulder_l, hand_l, UPPER_ARM, FOREARM, -fwd - right * 0.3);
    out.push((Part::UpperArm(false), bone(shoulder_l, elbow_l, 0.05)));
    out.push((Part::Forearm(false), bone(elbow_l, wrist_l, 0.042)));
    out.push((Part::Hand(false), Transform::from_translation(wrist_l - up * 0.05).with_rotation(rot)));
    out
}

/// The meshes for every part of a body.
pub(crate) fn part_meshes(meshes: &mut Assets<Mesh>) -> Vec<(Part, Handle<Mesh>)> {
    let unit_capsule = |r: f32, meshes: &mut Assets<Mesh>| meshes.add(Capsule3d::new(r, 1.0));
    let mut parts: Vec<(Part, Handle<Mesh>)> = vec![
        (Part::Head, meshes.add(Sphere::new(0.105).mesh().uv(24, 16))),
        (Part::Hood, meshes.add(Sphere::new(0.12).mesh().uv(20, 12))),
        (Part::Neck, unit_capsule(0.055, meshes)),
        (Part::Torso, meshes.add(Capsule3d::new(0.19, 0.32))),
        (Part::Pelvis, meshes.add(Capsule3d::new(0.15, 0.08))),
        (Part::Torch, meshes.add(Cylinder::new(0.024, 0.24))),
    ];
    for side in [false, true] {
        parts.push((Part::Thigh(side), unit_capsule(0.075, meshes)));
        parts.push((Part::Shin(side), unit_capsule(0.055, meshes)));
        parts.push((Part::Foot(side), meshes.add(Capsule3d::new(0.05, 0.18).mesh().longitudes(12))));
        parts.push((Part::UpperArm(side), unit_capsule(0.058, meshes)));
        parts.push((Part::Forearm(side), unit_capsule(0.05, meshes)));
        parts.push((Part::Hand(side), meshes.add(Cuboid::new(0.05, 0.1, 0.09))));
    }
    parts
}

/// A body sat in a chair (the MKULTRA room's): `seat` is the middle of the seat's
/// top, `yaw` the way it faces, `head_pitch` how far the head tips down.
/// Hands on the armrests, feet flat on the floor `drop` below the seat.
pub(crate) fn sitting(seat: Vec3, yaw: f32, head_pitch: f32, drop: f32) -> Vec<(Part, Transform)> {
    let mut out = Vec::with_capacity(18);
    let rot = Quat::from_rotation_y(yaw);
    let fwd = rot * Vec3::NEG_Z;
    let right = rot * Vec3::X;
    let up = Vec3::Y;
    // Sunk back into it, shoulders a little rounded.
    let pelvis = seat + up * 0.12 - fwd * 0.06;
    let chest = pelvis + up * 0.44 + fwd * 0.03;
    let neck_top = chest + up * 0.1 + fwd * 0.01;
    let head_rot = rot * Quat::from_rotation_x(-head_pitch);
    let head = neck_top + up * 0.09 + fwd * 0.03;
    out.push((Part::Head, Transform::from_translation(head).with_rotation(head_rot).with_scale(Vec3::new(0.85, 1.12, 1.05))));
    out.push((Part::Hood, Transform::from_translation(neck_top - fwd * 0.1 - up * 0.02).with_rotation(rot).with_scale(Vec3::new(1.15, 0.65, 0.8))));
    out.push((Part::Neck, bone(neck_top, chest + up * 0.08, 0.055)));
    let torso_mid = (chest + pelvis + up * 0.12) * 0.5;
    let torso_up = (chest - pelvis).normalize_or(up);
    out.push((Part::Torso,
        Transform::from_translation(torso_mid)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, torso_up) * rot)
            .with_scale(Vec3::new(1.0, ((chest - pelvis).length() - 0.12).max(0.2) / 0.5 + 0.2, 0.62))));
    out.push((Part::Pelvis, Transform::from_translation(pelvis).with_rotation(rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(1.0, 1.0, 0.7))));
    let floor = seat.y - drop;
    for (side, sgn) in [(false, -1.0f32), (true, 1.0)] {
        let hip = pelvis + right * sgn * HIP_HALF;
        // Knees a touch apart, feet flat under them.
        let foot = Vec3::new(hip.x, floor + 0.075, hip.z) + fwd * 0.5 + right * sgn * 0.05;
        let (knee, ankle) = two_bone(hip, foot, THIGH, SHIN, fwd + up * 0.6);
        out.push((Part::Thigh(side), bone(hip, knee, 0.075)));
        out.push((Part::Shin(side), bone(knee, ankle, 0.055)));
        out.push((Part::Foot(side), Transform::from_translation(ankle - up * 0.03 + fwd * 0.07).with_rotation(rot * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(1.05, 1.0, 0.85))));
        // Hands on the armrests.
        let shoulder = chest + right * sgn * SHOULDER_HALF + up * 0.04;
        let hand = seat + right * sgn * 0.26 + fwd * 0.2 + up * 0.25;
        let (elbow, wrist) = two_bone(shoulder, hand, UPPER_ARM, FOREARM, -fwd * 0.6 - up * 0.4 + right * sgn * 0.3);
        out.push((Part::UpperArm(side), bone(shoulder, elbow, 0.05)));
        out.push((Part::Forearm(side), bone(elbow, wrist, 0.042)));
        out.push((Part::Hand(side), Transform::from_translation(wrist + fwd * 0.05).with_rotation(rot * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))));
    }
    // The torch, switched off, in their lap.
    out.push((Part::Torch, Transform::from_translation(pelvis + fwd * 0.22 + up * 0.08).with_rotation(rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))));
    out
}
