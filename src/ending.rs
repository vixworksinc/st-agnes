//! The ending. With every file on your phone, if he gets his hands on you,
//! there's no fight: he drives you back into the lift doors, they give, and you
//! go down the shaft. A long fall into black, a thud. You come to on your back
//! in the lift car, under the hole you tore through its roof, and crawl out
//! through the doors you prised open at the start - onto the ground floor, into
//! red and blue light beaming in through the windows. Then the tape ends.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::pbr::{NotShadowCaster, VolumetricLight};
use bevy::prelude::*;
use bevy::render::view::RenderLayers;

use crate::guard::{Guard, Mode};
use crate::maps::extension::{FLOORS, LEVEL};
use crate::player::{Player, WorldCamera};
use crate::viewmodel::VmCamera;
use crate::world::{Aabb, Colliders};
use crate::story::{Noise, Outcome, Story, Subtitles};

pub struct EndingPlugin;

impl Plugin for EndingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, track_files).add_systems(PostUpdate, fall.before(bevy::transform::TransformSystem::TransformPropagate)).add_systems(Update, flash)
            .add_systems(PostUpdate, fall_death)
            .add_systems(Update, team_fall)
            .add_systems(Update, falldeath_test.run_if(|| std::env::args().any(|a| a == "--falldeath-test")))
            .add_systems(Update, test.run_if(|| std::env::args().any(|a| a == "--fall-test")));
    }
}

/// Noise radii the audio plays as the landing thud and the distant siren.
pub const THUD: f32 = 49.0;
pub const SIREN: f32 = 49.5;

/// The lift shaft's landing doors, in the wall between the wing and the hall.
const DOOR_X: f32 = -12.0;
const DOOR_Z: f32 = 2.6;
/// Lying in the car, under the hole.
const CAR_X: f32 = -14.3;
const HOLE: Vec3 = Vec3::new(-13.6, 2.5, 2.6);

fn track_files(archives: Res<crate::archives::Archives>, mut story: ResMut<Story>) {
    let done = archives.all_done();
    if story.all_files != done {
        story.all_files = done;
    }
    if std::env::args().any(|a| a == "--fall-test") {
        story.all_files = true;
    }
}

/// The lift car's roof panels (built in extension.rs): swapped for a torn one when you come through it.
#[derive(Component)]
pub struct CarRoof;

#[derive(Component)]
struct Police(f32);

#[derive(Default)]
struct Script {
    floor_y: f32,
    beats: u32,
}

/// Black, by how much: kept up through the story's own fade overlay.
fn black(story: &mut Story, dt: f32, a: f32) {
    story.fade = story.fade.max(a.clamp(0.0, 1.0) * 0.35 + dt);
}

/// A beat fires once, when its time comes.
fn beat(sc: &mut Script, t: f32, n: u32, at: f32) -> bool {
    if t >= at && sc.beats & (1 << n) == 0 {
        sc.beats |= 1 << n;
        true
    } else {
        false
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn look_from(eye: Vec3, at: Vec3) -> (f32, f32) {
    let d = (at - eye).normalize_or_zero();
    (f32::atan2(-d.x, -d.z), d.y.asin())
}

#[allow(clippy::too_many_arguments)]
fn fall(
    mut commands: Commands,
    time: Res<Time>,
    mut story: ResMut<Story>,
    mut player: ResMut<Player>,
    mut controls: ResMut<crate::Controls>,
    mut cam: Query<&mut Transform, (With<WorldCamera>, Without<Guard>)>,
    mut vm: Query<&mut RenderLayers, With<VmCamera>>,
    mut guards: Query<&mut Guard>,
    mut subs: ResMut<Subtitles>,
    mut noise: EventWriter<Noise>,
    (mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut lift: Option<ResMut<crate::story::Elevator>>,
    mut cols: ResMut<Colliders>,
    mut roof: Query<&mut Visibility, With<CarRoof>>,
    mut moved: Query<&mut Transform, (Without<WorldCamera>, Without<CarRoof>, Without<Guard>)>,
    mut sc: Local<Script>,
) {
    let Some(t0) = story.fall else {
        *sc = Script::default();
        return;
    };
    if story.outcome != Outcome::Playing {
        return;
    }
    let dt = time.delta_secs();
    let t = t0 + dt;
    story.fall = Some(t);
    controls.frozen = true;
    story.struggle = None;
    // The torch in your hand goes out of shot for all of this.
    for mut l in &mut vm {
        *l = RenderLayers::layer(7);
    }
    // Black, by how much: kept up through the story's own fade overlay.

    if beat(&mut sc, t, 0, 0.0) {
        sc.floor_y = ((player.pos.y + 0.5) / LEVEL).floor().clamp(1.0, (FLOORS - 1) as f32) * LEVEL;
        noise.write(Noise(player.pos, 31.0));
    }
    let y0 = sc.floor_y;
    let shake = |s: f32| Vec3::new((t * 37.0).sin(), (t * 29.0).cos(), (t * 41.0).sin()) * s;

    let (eye, yaw, pitch, roll);
    if t < 0.6 {
        // The hit: everything lurches, and goes black.
        black(&mut story, dt, t / 0.6);
        eye = player.pos + Vec3::Y * (player.height - 0.1) + shake(0.05);
        (yaw, pitch, roll) = (player.yaw, player.pitch, 0.0);
    } else if t < 1.9 {
        // He's driving you backwards into the lift doors.
        black(&mut story, dt, 1.0 - (t - 0.6) / 0.35);
        let k = smooth((t - 0.6) / 1.3);
        let x = -10.6 + (DOOR_X + 0.1 - -10.6) * k;
        eye = Vec3::new(x, y0 + 1.55 - k * 0.15, DOOR_Z) + shake(0.03);
        (yaw, pitch, roll) = (-FRAC_PI_2, 0.05 + k * 0.15, k * 0.12);
        for mut g in &mut guards {
            g.pos = Vec3::new(x + 1.0, y0, DOOR_Z);
            g.yaw = FRAC_PI_2;
            g.light_on = true;
            g.mode = Mode::Chase;
        }
        if beat(&mut sc, t, 1, 0.9) {
            subs.say("No- NO-", 1.2);
        }
    } else if t < 4.4 {
        // Through the doors and down. You can see him in the doorway, getting smaller.
        if beat(&mut sc, t, 2, 1.9) {
            noise.write(Noise(Vec3::new(DOOR_X, y0 + 1.2, DOOR_Z), 48.0));
        }
        let ft = t - 1.9;
        let x = DOOR_X - (ft * 3.0).min(1.5);
        let y = (y0 + 1.4 - 0.5 * 9.8 * ft * ft).max(2.7);
        eye = Vec3::new(x, y, DOOR_Z) + shake(0.02);
        let (yw, p) = look_from(eye, Vec3::new(DOOR_X + 1.0, y0 + 1.6, DOOR_Z));
        (yaw, pitch, roll) = (yw, p.max(0.2 + ft * 0.4).min(1.35), 0.3 + ft * 0.2);
        black(&mut story, dt, ((t - 2.9) / 1.2).max(0.0));
        // He's gone back to the dark. (Not when hosting with others still inside:
        // he's their guard too.)
        if ft > 1.4 && !(crate::net::is_host() && crate::net::others()) {
            for mut g in &mut guards {
                g.pos = Vec3::new(5.0, (FLOORS - 1) as f32 * LEVEL, -4.0);
                g.mode = Mode::Patrol;
                g.stun = 999.0;
                g.light_on = false;
            }
        }
    } else if t < 9.0 {
        // Nothing. Then the ground.
        black(&mut story, dt, 1.0);
        if beat(&mut sc, t, 3, 4.4) {
            noise.write(Noise(HOLE, THUD));
            // While it's black: the hole through the car roof, the wreckage under it.
            broken_roof(&mut commands, &mut meshes, &mut mats);
            for mut v in &mut roof {
                *v = Visibility::Hidden;
            }
            // The ground floor doors stand open, the way you left them.
            if let Some(l) = lift.as_mut() {
                if !l.doors_open {
                    l.doors_open = true;
                    for (i, e) in l.doors.iter().enumerate() {
                        if let Ok(mut t) = moved.get_mut(*e) {
                            t.translation.z += if i == 0 { -0.45 } else { 0.45 };
                        }
                    }
                    cols.0[l.door_col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
                }
            }
        }
        eye = Vec3::new(CAR_X, 0.35, DOOR_Z);
        (yaw, pitch, roll) = (-FRAC_PI_2, 1.3, 0.4);
    } else if t < 15.0 {
        // Coming round on your back, staring up through the hole.
        black(&mut story, dt, 1.0 - (t - 9.0) / 3.5);
        let k = smooth((t - 12.5) / 2.5);
        eye = Vec3::new(CAR_X, 0.3 + k * 0.25, DOOR_Z) + shake(0.004);
        let (yw, _) = look_from(eye, HOLE);
        (yaw, pitch, roll) = (yw + (-FRAC_PI_2 - yw) * k, 1.3 * (1.0 - k) + 0.05 * k, 0.4 * (1.0 - k));
        if beat(&mut sc, t, 4, 10.5) {
            subs.say("...I fell... through the lift...", 3.0);
        }
        if beat(&mut sc, t, 5, 13.2) {
            subs.say("Get up. Get out.", 2.0);
        }
    } else if t < 22.0 {
        // On hands and knees, out through the doors you prised open at the start.
        if beat(&mut sc, t, 6, 15.0) {
            police(&mut commands, &mut meshes, &mut mats);
        }
        if beat(&mut sc, t, 7, 17.0) {
            noise.write(Noise(Vec3::new(0.0, 1.0, 20.0), SIREN));
        }
        let k = smooth((t - 15.0) / 6.5);
        let x = CAR_X + (-9.8 - CAR_X) * k;
        let bob = ((t - 15.0) * 4.2).sin();
        eye = Vec3::new(x, 0.55 + bob.abs() * 0.05, DOOR_Z);
        (yaw, pitch, roll) = (-FRAC_PI_2, -0.1 + bob * 0.03, bob * 0.04);
    } else {
        // Up on your knees. Red and blue, through every window.
        let k = smooth((t - 22.0) / 2.5);
        eye = Vec3::new(-9.8, 0.55 + k * 0.45, DOOR_Z);
        let (yw, p) = look_from(eye, Vec3::new(1.0, 1.6, 8.0));
        let mut dy = yw - -FRAC_PI_2;
        if dy > PI {
            dy -= 2.0 * PI;
        } else if dy < -PI {
            dy += 2.0 * PI;
        }
        (yaw, pitch, roll) = (-FRAC_PI_2 + dy * k, p * k, 0.0);
        if beat(&mut sc, t, 8, 23.5) {
            subs.say("Police. Someone called it in.", 3.0);
        }
        if beat(&mut sc, t, 9, 27.5) {
            subs.say("...It's over.", 2.5);
        }
        black(&mut story, dt, ((t - 30.0) / 2.0).max(0.0));
        if t > 32.5 {
            story.fell = true;
            story.outcome = Outcome::Escaped;
        }
    }

    player.pos = eye - Vec3::Y * 0.5;
    player.vel = Vec3::ZERO;
    player.yaw = yaw;
    player.pitch = pitch;
    if let Ok(mut c) = cam.single_mut() {
        c.translation = eye;
        c.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
    }
}

/// Torn sheet steel hanging into the car round the hole, and what came down with you.
fn broken_roof(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.3, 0.3, 0.29), perceptual_roughness: 0.55, metallic: 0.8, double_sided: true, cull_mode: None, ..default() });
    let rusty = mats.add(StandardMaterial { base_color: Color::srgb(0.28, 0.16, 0.08), perceptual_roughness: 0.9, ..default() });
    let dark = mats.add(StandardMaterial { base_color: Color::srgb(0.01, 0.01, 0.01), unlit: true, ..default() });
    // What's left of the roof, round a hole you went through.
    let (x0, x1, z0, z1) = (-14.95, -12.4, 1.4, 3.85);
    let (hx0, hx1, hz0, hz1) = (HOLE.x - 0.6, HOLE.x + 0.6, HOLE.z - 0.55, HOLE.z + 0.55);
    for (a, c) in [((x0, z0), (hx0, z1)), ((hx1, z0), (x1, z1)), ((hx0, z0), (hx1, hz0)), ((hx0, hz1), (hx1, z1))] {
        let size = Vec3::new(c.0 - a.0, 0.06, c.1 - a.1);
        commands.spawn((Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))), MeshMaterial3d(steel.clone()), Transform::from_xyz((a.0 + c.0) * 0.5, HOLE.y + 0.03, (a.1 + c.1) * 0.5)));
    }
    let _ = dark;
    // Flaps bent down round the edge.
    for (i, (dx, dz, ax)) in [(0.6, 0.0, Vec3::Z), (-0.6, 0.0, Vec3::Z), (0.0, 0.55, Vec3::X), (0.0, -0.55, Vec3::X)].into_iter().enumerate() {
        let out = Vec3::new(dx, 0.0, dz).normalize();
        let bend = Quat::from_axis_angle(ax, if dx + dz > 0.0 { -1.0 } else { 1.0 } * (1.0 + i as f32 * 0.15));
        let hinge = HOLE + Vec3::new(dx, -0.02, dz);
        commands.spawn((Mesh3d(meshes.add(Cuboid::new(if dx != 0.0 { 0.03 } else { 1.0 }, 0.5, if dz != 0.0 { 0.03 } else { 0.9 }))), MeshMaterial3d(steel.clone()), Transform::from_translation(hinge - Vec3::Y * 0.24 - out * 0.08).with_rotation(bend)));
    }
    // A dangling cable, ceiling panels and grit on the floor.
    commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.008, 1.3))), MeshMaterial3d(rusty.clone()), Transform::from_translation(HOLE + Vec3::new(0.2, -0.6, 0.3)).with_rotation(Quat::from_rotation_z(0.2))));
    for i in 0..9 {
        let f = i as f32;
        let at = Vec3::new(-14.6 + (f * 1.7).sin().abs() * 1.9, 0.1 + (i % 3) as f32 * 0.02, 1.6 + (f * 2.3).cos().abs() * 2.0);
        let size = if i < 3 { Vec3::new(0.7, 0.03, 0.5) } else { Vec3::new(0.12 + f * 0.02, 0.06, 0.1) };
        commands.spawn((Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))), MeshMaterial3d(if i < 3 { steel.clone() } else { rusty.clone() }), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(f) * Quat::from_rotation_x(if i < 3 { 0.15 } else { 0.0 }))));
    }
    // A little cold light from far above.
    commands.spawn((PointLight { color: Color::srgb(0.55, 0.6, 0.8), intensity: 9000.0, range: 9.0, shadows_enabled: false, ..default() }, Transform::from_translation(HOLE + Vec3::Y * 1.2)));
}

/// Police cars outside the south windows: light bars, and beams through the glass into the dust.
fn police(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    for (i, x) in [-7.0f32, 2.0, 8.0].into_iter().enumerate() {
        let src = Vec3::new(x, 2.0, 15.5 + i as f32);
        let aim = Vec3::new(x - 3.0, 0.4, 1.0);
        commands.spawn((
            Police(i as f32 * 0.5),
            SpotLight { color: Color::srgb(1.0, 0.1, 0.1), intensity: 6_000_000.0, range: 40.0, outer_angle: 0.55, inner_angle: 0.15, shadows_enabled: true, ..default() },
            VolumetricLight,
            Transform::from_translation(src).looking_at(aim, Vec3::Y),
        ));
        let bar = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(40.0, 2.0, 2.0), ..default() });
        commands.spawn((Police(i as f32 * 0.5 + 100.0), Mesh3d(meshes.add(Cuboid::new(1.2, 0.12, 0.3))), MeshMaterial3d(bar), Transform::from_translation(src - Vec3::Y * 0.4), NotShadowCaster));
    }
}

/// Red, blue, red, blue.
fn flash(time: Res<Time>, mut lights: Query<(&Police, Option<&mut SpotLight>, Option<&MeshMaterial3d<StandardMaterial>>)>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let t = time.elapsed_secs();
    for (p, light, mat) in &mut lights {
        let phase = p.0 % 100.0;
        let red = ((t * 2.6 + phase) % 2.0) < 1.0;
        let pulse = 0.55 + 0.45 * ((t * 16.0 + phase * 3.0).sin() * 0.5 + 0.5);
        let c = if red { Color::srgb(1.0, 0.08, 0.06) } else { Color::srgb(0.1, 0.2, 1.0) };
        if let Some(mut l) = light {
            l.color = c;
            l.intensity = 6_000_000.0 * pulse;
        }
        if let Some(m) = mat.and_then(|m| mats.get_mut(&m.0)) {
            m.emissive = if red { LinearRgba::rgb(40.0, 2.0, 1.5) } else { LinearRgba::rgb(2.0, 5.0, 45.0) } * pulse;
        }
    }
}

/// `--fall-test`: on the top floor with every file, he catches you; screenshots of each beat.
fn test(mut commands: Commands, time: Res<Time>, mut player: ResMut<Player>, mut story: ResMut<Story>, mut controls: ResMut<crate::Controls>, mut taken: Local<usize>, mut exit: EventWriter<AppExit>) {
    let t = time.elapsed_secs();
    story.intro_done = true;
    story.intro_t = 10.0;
    controls.locked = true;
    if t < 6.0 {
        player.pos = Vec3::new(-8.0, (FLOORS - 1) as f32 * LEVEL, 2.6);
        return;
    }
    if story.fall.is_none() && story.outcome == Outcome::Playing {
        crate::struggle::tackled(&mut story, "test");
    }
    let f = story.fall.unwrap_or(0.0);
    let at = [1.2, 2.6, 3.6, 11.0, 13.5, 17.5, 21.5, 25.0, 28.5];
    if *taken < at.len() && f >= at[*taken] {
        info!("fall-test: shot {} at {:.1}s, eye {:?}", *taken, f, player.pos);
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(format!("shots/fall_{}.png", *taken)));
        *taken += 1;
    }
    if story.outcome != Outcome::Playing && story.ended > 5.0 {
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk("shots/fall_end.png"));
        info!("fall-test: outcome {:?} fell {}", story.outcome, story.fell);
    }
    if story.ended > 5.5 {
        exit.write(AppExit::Success);
    }
}

/// Falling three floors or more is the end: the moment you hit the ground, black.
/// Tracks the top of each fall; climbing, the scripted shaft fall and teleports
/// (the hatch, the ladder, restarts) never count.
fn fall_death(player: Res<Player>, mut story: ResMut<Story>, mut noise: EventWriter<Noise>, mut st: Local<(f32, Vec3, bool)>) {
    let (ref mut top, ref mut last, ref mut was_ground) = *st;
    let p = player.pos;
    let teleported = (p - *last).length() > 2.5;
    *last = p;
    if story.outcome != Outcome::Playing || story.fall.is_some() || teleported || crate::mods::god() || crate::mods::flying() {
        *top = p.y;
        *was_ground = player.on_ground;
        return;
    }
    if player.on_ground && !*was_ground && *top - p.y >= 3.0 * LEVEL - 0.6 {
        noise.write(Noise(p, 31.0));
        story.fade = 4.0;
        story.outcome = Outcome::Caught(format!("You fell {:.0} metres. The camera kept recording for a while after you stopped moving.", *top - p.y));
        info!("fall-death: dropped {:.1} m", *top - p.y);
    }
    // Standing, climbing, or only just stepped off an edge: the fall starts here.
    *top = if player.on_ground || player.vel.y > -2.0 { p.y } else { top.max(p.y) };
    *was_ground = player.on_ground;
}

/// `--falldeath-test`: an 8 m drop (lives), then a 16 m drop (dies).
pub fn falldeath_test(time: Res<Time>, mut player: ResMut<Player>, mut story: ResMut<Story>, mut controls: ResMut<crate::Controls>, mut st: Local<u32>, mut exit: EventWriter<AppExit>) {
    let t = time.elapsed_secs();
    story.intro_done = true;
    story.intro_t = 10.0;
    controls.locked = true;
    if t > 6.0 && *st == 0 {
        player.pos = Vec3::new(1.5, 8.0, -26.0);
        player.vel = Vec3::ZERO;
        *st = 1;
    }
    if t > 9.0 && *st == 1 {
        info!("falldeath-test: after 8 m, outcome {:?}", story.outcome);
        player.pos = Vec3::new(1.5, 16.0, -26.0);
        player.vel = Vec3::ZERO;
        *st = 2;
    }
    if t > 12.0 && *st == 2 {
        info!("falldeath-test: after 16 m, outcome {:?}", story.outcome);
        exit.write(AppExit::Success);
    }
}

/// Co-op: when it ends for one of you, it ends for all of you, together. Whoever
/// goes down the shaft first, everyone else is put where they were and sees the same
/// fall, the same car, the same police lights (the dead too: the tape plays out).
fn team_fall(mut story: ResMut<Story>, mut player: ResMut<Player>, mut st: Local<(bool, bool)>) {
    let (ref mut was, ref mut theirs) = *st;
    if let Some((at, _)) = crate::net::take_events(crate::net::EV_FALL).pop() {
        if story.fall.is_none() && story.outcome != Outcome::Escaped {
            player.pos = at;
            player.vel = Vec3::ZERO;
            player.hide = None;
            story.struggle = None;
            story.tackled = false;
            story.outcome = Outcome::Playing;
            story.fall = Some(0.0);
            *theirs = true;
            info!("ending: a teammate went down the shaft - the same ending here");
        }
    }
    let on = story.fall.is_some();
    if on && !*was && !*theirs {
        crate::net::share(crate::net::EV_FALL, player.pos, 0.0);
    }
    if !on {
        *theirs = false;
    }
    *was = on;
}
