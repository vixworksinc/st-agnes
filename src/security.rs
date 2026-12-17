//! Security: CCTV cameras on the upper floors, the security office on floor 2
//! where you can shut them all down, and the vents low in the corridor walls
//! you can crawl into to get out of the guard's sight.
//!
//! A camera pans back and forth. Stay in its view for about a second and it
//! trips: its light goes red, it beeps, and the guard heads straight for where
//! you were standing. The minimap (minimap.rs) shows each camera's view cone.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::guard::Guard;
use crate::interact::{Action, InteractState, Interactable};
use crate::maps::extension::{Vent, CONTROL_ROOM, LEVEL};
use crate::player::{Hide, Player, WorldCamera};
use crate::story::{Noise, Outcome, Story, StoryAction, Subtitles};
use crate::textures::Rng;
use crate::world::{Aabb, Colliders, MapChoice};

pub struct SecurityPlugin;

impl Plugin for SecurityPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (spawn, (cameras, control, vents.after(crate::interact::interact)).run_if(resource_exists::<Security>)).run_if(resource_equals(MapChoice::Abandoned)),
        );
    }
}

/// The vents, registered by the map.
#[derive(Resource, Default, Clone)]
pub struct Vents(pub Vec<Vent>);

pub struct Cam {
    /// The lens.
    pub pos: Vec3,
    /// Which storey (0 = ground).
    pub floor: usize,
    /// Where it's pointing now.
    pub yaw: f32,
    base_yaw: f32,
    sweep: f32,
    phase: f32,
    pitch: f32,
    pub range: f32,
    pub half_fov: f32,
    /// 0..1: how close it is to tripping.
    pub meter: f32,
    /// Seconds left of being tripped (light red, won't trip again).
    pub tripped: f32,
    head: Entity,
    led: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct Security {
    pub cams: Vec<Cam>,
    pub powered: bool,
    screens: Vec<Entity>,
    feed: Handle<StandardMaterial>,
    dead: Handle<StandardMaterial>,
    panel: Option<Entity>,
    buttons: Handle<StandardMaterial>,
    glow: Option<Entity>,
    told_office: bool,
}

/// (lens position, facing yaw, pan either side, range) for floor k.
fn camera_spots(k: usize) -> Vec<(Vec3, f32, f32, f32)> {
    let y = k as f32 * LEVEL + 3.75;
    let mut v = Vec::new();
    // The wing corridor, from one end or the other.
    if k % 2 == 1 {
        v.push((Vec3::new(-51.7, y, -0.9), -FRAC_PI_2, 0.28, 17.0));
    } else {
        v.push((Vec3::new(-12.6, y, 0.9), FRAC_PI_2, 0.28, 17.0));
    }
    // A corner of the open hall.
    v.push(match k {
        1 => (Vec3::new(11.6, y, 7.6), FRAC_PI_4, 0.6, 17.0),
        2 => (Vec3::new(11.6, y, -7.6), 3.0 * FRAC_PI_4, 0.6, 17.0),
        _ => (Vec3::new(-11.6, y, -7.6), -3.0 * FRAC_PI_4, 0.6, 17.0),
    });
    v
}

fn forward(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut cols: ResMut<Colliders>,
    vents: Option<Res<Vents>>,
    nav: Option<Res<crate::guard::NavGraph>>,
    existing: Option<Res<Security>>,
    surfaces: Option<Res<crate::photo::Surfaces>>,
) {
    if existing.is_some() || nav.is_none() {
        return;
    }
    let mut rng = Rng::new(31337);
    let plastic = mats.add(StandardMaterial { base_color: Color::srgb(0.62, 0.62, 0.6), perceptual_roughness: 0.55, ..default() });
    let dark = mats.add(StandardMaterial { base_color: Color::srgb(0.05, 0.05, 0.055), perceptual_roughness: 0.4, ..default() });
    let glass = mats.add(StandardMaterial { base_color: Color::srgb(0.02, 0.02, 0.03), perceptual_roughness: 0.05, metallic: 0.2, reflectance: 0.9, ..default() });
    let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.4, 0.4, 0.4), perceptual_roughness: 0.5, metallic: 0.8, ..default() });

    // ---- the cameras --------------------------------------------------------------
    let mut cams = Vec::new();
    for k in 1..crate::maps::extension::FLOORS {
        for (pos, yaw, sweep, range) in camera_spots(k) {
            let ceiling = k as f32 * LEVEL + LEVEL - 0.35;
            // A pole down from the ceiling, and the pan joint.
            let len = ceiling - (pos.y + 0.09);
            commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.018, len))), MeshMaterial3d(steel.clone()), Transform::from_translation(pos + Vec3::Y * (0.09 + len * 0.5))));
            commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.06, 0.015))), MeshMaterial3d(plastic.clone()), Transform::from_translation(Vec3::new(pos.x, ceiling - 0.008, pos.z))));
            let led = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.0, 30.0, 3.0), ..default() });
            let head = commands.spawn((Transform::from_translation(pos).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, -0.28, 0.0)), Visibility::default())).id();
            let parts = [
                (meshes.add(Cuboid::new(0.13, 0.11, 0.3)), plastic.clone(), Transform::from_xyz(0.0, 0.0, 0.04)),
                (meshes.add(Cuboid::new(0.17, 0.02, 0.36)), plastic.clone(), Transform::from_xyz(0.0, 0.065, 0.01)),
                (meshes.add(Cylinder::new(0.038, 0.05)), dark.clone(), Transform::from_xyz(0.0, 0.0, -0.13).with_rotation(Quat::from_rotation_x(FRAC_PI_2))),
                (meshes.add(Cylinder::new(0.028, 0.006)), glass.clone(), Transform::from_xyz(0.0, 0.0, -0.157).with_rotation(Quat::from_rotation_x(FRAC_PI_2))),
                (meshes.add(Sphere::new(0.009)), led.clone(), Transform::from_xyz(0.048, -0.036, -0.112)),
                (meshes.add(Cuboid::new(0.04, 0.09, 0.04)), steel.clone(), Transform::from_xyz(0.0, 0.1, 0.06)),
            ];
            for (m, mat, t) in parts {
                let e = commands.spawn((Mesh3d(m), MeshMaterial3d(mat), t)).id();
                commands.entity(head).add_child(e);
            }
            cams.push(Cam { pos, floor: k, yaw, base_yaw: yaw, sweep, phase: rng.range(0.0, 6.28), pitch: -0.28, range, half_fov: 0.42, meter: 0.0, tripped: 0.0, head, led });
        }
    }

    // ---- the security office ------------------------------------------------------
    let y0 = CONTROL_ROOM.min.y + 0.5;
    let desk = (Vec3::new(-28.4, y0, -7.95), Vec3::new(-21.6, y0 + 0.76, -6.75));
    let wood = surfaces.as_ref().map(|s| s.desk_wood.clone()).unwrap_or_else(|| mats.add(StandardMaterial { base_color: Color::srgb(0.32, 0.27, 0.22), perceptual_roughness: 0.7, ..default() }));
    let beige = mats.add(StandardMaterial { base_color: Color::srgb(0.62, 0.58, 0.5), perceptual_roughness: 0.6, ..default() });
    // Desk: top, front panel, ends.
    let boxy = |commands: &mut Commands, meshes: &mut Assets<Mesh>, min: Vec3, max: Vec3, m: &Handle<StandardMaterial>| {
        commands.spawn((Mesh3d(meshes.add(Cuboid::from_size(max - min))), MeshMaterial3d(m.clone()), Transform::from_translation((min + max) * 0.5)));
    };
    boxy(&mut commands, &mut meshes, Vec3::new(desk.0.x, desk.1.y - 0.05, desk.0.z), desk.1, &wood);
    boxy(&mut commands, &mut meshes, Vec3::new(desk.0.x + 0.05, y0 + 0.1, desk.1.z - 0.06), Vec3::new(desk.1.x - 0.05, desk.1.y - 0.05, desk.1.z - 0.03), &wood);
    for x in [desk.0.x, desk.1.x - 0.05] {
        boxy(&mut commands, &mut meshes, Vec3::new(x, y0, desk.0.z), Vec3::new(x + 0.05, desk.1.y - 0.05, desk.1.z), &wood);
    }
    cols.0.push(Aabb::new(desk.0, desk.1));
    // The wall of monitors: two rows of three CRTs.
    let feed_img = images.add(feed_image(&mut rng));
    let feed = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(9.0, 11.0, 9.0), emissive_texture: Some(feed_img), perceptual_roughness: 0.15, ..default() });
    let dead = mats.add(StandardMaterial { base_color: Color::srgb(0.02, 0.02, 0.025), emissive: LinearRgba::rgb(0.2, 0.5, 2.2), perceptual_roughness: 0.15, ..default() });
    let mut screens = Vec::new();
    for row in 0..2 {
        for i in 0..3 {
            let c = Vec3::new(-27.0 + i as f32 * 2.0 + if row == 1 { 0.0 } else { 0.0 }, desk.1.y + 0.22 + row as f32 * 0.45, -7.58);
            boxy(&mut commands, &mut meshes, c - Vec3::new(0.27, 0.21, 0.24), c + Vec3::new(0.27, 0.22, 0.2), &beige);
            // The screen, a little proud of the bezel, offset so each shows a different bit of the feed.
            let mut mesh = Mesh::from(Rectangle::new(0.44, 0.33));
            if let Some(bevy::render::mesh::VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
                let (ox, oy) = ((row * 3 + i) as f32 % 3.0 * 0.33, row as f32 * 0.5);
                for p in uv.iter_mut() {
                    p[0] = ox + p[0] * 0.33;
                    p[1] = oy + p[1] * 0.5;
                }
            }
            let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(feed.clone()), Transform::from_translation(c + Vec3::new(0.0, 0.0, 0.205)))).id();
            screens.push(e);
        }
    }
    cols.0.push(Aabb::new(Vec3::new(-27.4, desk.1.y, -7.85), Vec3::new(-22.6, desk.1.y + 0.9, -7.35)));
    // Their glow on the room.
    let glow = commands.spawn((PointLight { color: Color::srgb(0.75, 0.9, 0.85), intensity: 9_000.0, range: 6.0, shadows_enabled: false, ..default() }, Transform::from_xyz(-25.0, y0 + 1.2, -6.6))).id();
    // The control panel on the desk: a sloped board with a row of lit buttons.
    let buttons = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.0, 25.0, 2.0), ..default() });
    let board_c = Vec3::new(-25.0, desk.1.y + 0.05, -7.05);
    let board = commands.spawn((Mesh3d(meshes.add(Cuboid::new(1.3, 0.06, 0.42))), MeshMaterial3d(dark.clone()), Transform::from_translation(board_c).with_rotation(Quat::from_rotation_x(0.25)))).id();
    for i in 0..6 {
        let b = commands.spawn((Mesh3d(meshes.add(Sphere::new(0.022))), MeshMaterial3d(buttons.clone()), Transform::from_xyz(-0.45 + i as f32 * 0.12, 0.035, -0.06))).id();
        commands.entity(board).add_child(b);
    }
    let red = mats.add(StandardMaterial { base_color: Color::srgb(0.7, 0.05, 0.04), perceptual_roughness: 0.4, ..default() });
    let big = commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.05, 0.05))), MeshMaterial3d(red), Transform::from_xyz(0.42, 0.04, 0.05))).id();
    commands.entity(board).add_child(big);
    let panel = commands
        .spawn((
            Transform::from_translation(board_c),
            Interactable {
                prompt: "Shut down the cameras".into(),
                bounds: Aabb::new(board_c - Vec3::new(0.7, 0.12, 0.3), board_c + Vec3::new(0.7, 0.2, 0.3)),
                action: Action::Story(StoryAction::CamerasOff),
            },
        ))
        .id();
    // A chair pushed back from the desk.
    boxy(&mut commands, &mut meshes, Vec3::new(-25.3, y0 + 0.42, -6.3), Vec3::new(-24.8, y0 + 0.48, -5.8), &dark);
    boxy(&mut commands, &mut meshes, Vec3::new(-25.3, y0 + 0.48, -5.82), Vec3::new(-24.8, y0 + 0.98, -5.76), &dark);
    boxy(&mut commands, &mut meshes, Vec3::new(-25.08, y0, -6.08), Vec3::new(-25.02, y0 + 0.42, -6.02), &steel);

    // ---- the vents' prompts ---------------------------------------------------------
    if let Some(vents) = vents {
        for (i, v) in vents.0.iter().enumerate() {
            commands.spawn((
                Transform::from_translation(v.mouth),
                Interactable { prompt: "Hide in the vent".into(), bounds: v.bounds, action: Action::Story(StoryAction::Vent(i)) },
            ));
        }
    }

    commands.insert_resource(Security { cams, powered: true, screens, feed, dead, panel: Some(panel), buttons, glow: Some(glow), told_office: false });
}


/// A grainy grey CCTV picture: a corridor in perspective, a time bar along the top.
fn feed_image(rng: &mut Rng) -> Image {
    let (w, h) = (192usize, 128usize);
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            // Three tiles across, two down: each a slightly different corridor.
            let (tx, ty) = (x % 64, y % 64);
            let (u, v) = (tx as f32 / 64.0 - 0.5, ty as f32 / 64.0 - 0.45);
            let vanish = 0.08 + (x / 64 + y / 64 * 3) as f32 * 0.015;
            let depth = (v.abs().max(u.abs() * 0.7) / 0.5).clamp(0.0, 1.0);
            let mut l = 0.12 + depth * 0.35;
            if u.abs() * 0.7 > v.abs() {
                l *= 0.8; // the walls
            }
            if v > vanish && u.abs() * 0.7 < v {
                l *= 1.1; // the floor
            }
            if depth < 0.12 {
                l = 0.05;
            }
            l += (rng.f() - 0.5) * 0.12;
            if ty % 2 == 0 {
                l *= 0.85;
            }
            if ty < 6 {
                l = if tx > 4 && tx < 30 && ty > 1 && ty < 5 && (tx / 2) % 3 != 0 { 0.85 } else { 0.03 };
            }
            let c = (l.clamp(0.0, 1.0) * 255.0) as u8;
            let i = (y * w + x) * 4;
            data[i] = (c as f32 * 0.9) as u8;
            data[i + 1] = c;
            data[i + 2] = (c as f32 * 0.92) as u8;
            data[i + 3] = 255;
        }
    }
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

/// Pan, look, trip.
#[allow(clippy::too_many_arguments)]
fn cameras(
    time: Res<Time>,
    player: Res<Player>,
    story: Res<Story>,
    cols: Res<Colliders>,
    controls: Res<crate::Controls>,
    cam: Query<&Transform, With<WorldCamera>>,
    sec: Option<ResMut<Security>>,
    mut heads: Query<&mut Transform, Without<WorldCamera>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut noise: EventWriter<Noise>,
    mut subs: ResMut<Subtitles>,
) {
    // Gone for a frame while the map is rebuilt (restart).
    let Some(mut sec) = sec else { return };
    let live = controls.locked || std::env::args().any(|a| a == "--shots");
    let dt = if live { time.delta_secs().min(0.05) } else { 0.0 };
    let t = time.elapsed_secs();
    let eye = cam.single().map(|c| c.translation).unwrap_or(player.pos + Vec3::Y * 1.6);
    let powered = sec.powered;
    for c in &mut sec.cams {
        if powered {
            c.yaw = c.base_yaw + (t * 0.42 + c.phase).sin() * c.sweep;
        }
        if let Ok(mut h) = heads.get_mut(c.head) {
            h.rotation = Quat::from_euler(EulerRot::YXZ, c.yaw, if powered { c.pitch } else { c.pitch - 0.25 }, 0.0);
        }
        c.tripped = (c.tripped - dt).max(0.0);
        let mut sees = false;
        if powered && story.outcome == Outcome::Playing && player.hide.is_none() && (player.pos.y - c.floor as f32 * LEVEL).abs() < 2.5 {
            let fwd = forward(c.yaw);
            for p in [eye, player.pos + Vec3::Y * player.height * 0.55] {
                let to = p - c.pos;
                let dist = to.length();
                if dist > c.range || dist < 0.3 {
                    continue;
                }
                let flat = Vec3::new(to.x, 0.0, to.z).normalize_or_zero();
                if flat.dot(fwd).clamp(-1.0, 1.0).acos() > c.half_fov {
                    continue;
                }
                let dir = to / dist;
                if cols.0.iter().filter_map(|b| b.ray(c.pos + dir * 0.25, dir)).any(|d| d < dist - 0.55) {
                    continue;
                }
                sees = true;
                let near = 1.0 - dist / c.range;
                c.meter += dt * (0.85 + 1.6 * near);
                break;
            }
        }
        if !sees {
            c.meter = (c.meter - dt * 0.6).max(0.0);
        }
        if c.meter >= 1.0 && c.tripped <= 0.0 {
            c.meter = 0.0;
            c.tripped = 10.0;
            noise.write(Noise(player.pos, 250.0));
            subs.say("Its light's gone red. He'll know where I am.", 2.8);
        }
        // The light: off, red when tripped, amber while it's looking at you, else a slow green blink.
        if let Some(m) = mats.get_mut(&c.led) {
            m.emissive = if !powered {
                LinearRgba::BLACK
            } else if c.tripped > 0.0 {
                LinearRgba::rgb(60.0, 1.0, 0.5)
            } else if c.meter > 0.02 {
                LinearRgba::rgb(50.0, 18.0, 0.0) * if (t * 8.0).sin() > 0.0 { 1.0 } else { 0.25 }
            } else if (t * 1.3 + c.phase).fract() < 0.12 {
                LinearRgba::rgb(0.0, 30.0, 3.0)
            } else {
                LinearRgba::rgb(0.0, 3.0, 0.3)
            }
        }
    }
}

/// The security office: the panel kills the cameras; the screens flicker.
#[allow(clippy::too_many_arguments)]
fn control(
    mut commands: Commands,
    time: Res<Time>,
    player: Res<Player>,
    mut events: EventReader<StoryAction>,
    sec: Option<ResMut<Security>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut subs: ResMut<Subtitles>,
    mut lights: Query<&mut PointLight>,
) {
    // Gone for a frame while the map is rebuilt (restart).
    let Some(mut sec) = sec else { return };
    for ev in events.read() {
        let (ev, mate) = ev.split();
        if !matches!(ev, StoryAction::CamerasOff) || !sec.powered {
            continue;
        }
        sec.powered = false;
        for c in &mut sec.cams {
            c.meter = 0.0;
            c.tripped = 0.0;
        }
        let dead = sec.dead.clone();
        for e in sec.screens.clone() {
            commands.entity(e).insert(MeshMaterial3d(dead.clone()));
        }
        if let Some(p) = sec.panel.take() {
            commands.entity(p).remove::<Interactable>();
        }
        if let Some(m) = mats.get_mut(&sec.buttons) {
            m.emissive = LinearRgba::rgb(20.0, 0.5, 0.2);
        }
        if let Some(Ok(mut l)) = sec.glow.map(|g| lights.get_mut(g)) {
            l.color = Color::srgb(0.3, 0.45, 1.0);
            l.intensity = 3_000.0;
        }
        subs.say(if mate { "Someone got to the panel. The cameras are down." } else { "Every feed's dead. Cameras are down." }, 2.8);
    }
    if !sec.told_office && CONTROL_ROOM.contains(player.pos + Vec3::Y * 0.5) {
        sec.told_office = true;
        subs.say("The security office. That's every camera in the building.", 3.0);
        if sec.powered {
            subs.say("If I kill the feeds from that panel, they're blind.", 3.0);
        }
    }
    // A live picture flickers.
    if sec.powered {
        if let Some(m) = mats.get_mut(&sec.feed) {
            let k = 0.9 + ((time.elapsed_secs() * 37.0).sin() * 0.5 + 0.5) * 0.15;
            m.emissive = LinearRgba::rgb(9.0, 11.0, 9.0) * k;
        }
    }
}

/// In and out of the vents.
#[allow(clippy::too_many_arguments)]
fn vents(
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<crate::Controls>,
    story: Res<Story>,
    vents: Option<Res<Vents>>,
    mut events: EventReader<StoryAction>,
    mut player: ResMut<Player>,
    guards: Query<&Guard>,
    mut state: ResMut<InteractState>,
    mut entered: Local<bool>,
) {
    let Some(vents) = vents else { return };
    let mut just_in = false;
    for ev in events.read() {
        let StoryAction::Vent(i) = ev else { continue };
        if player.hide.is_some() || story.outcome != Outcome::Playing {
            continue;
        }
        let Some(v) = vents.0.get(*i) else { continue };
        // He saw you go in if he's got eyes on you right now and isn't far off.
        let seen = guards.single().is_ok_and(|g| g.sees && g.pos.distance(player.pos) < 16.0);
        player.hide = Some(Hide { vent: *i, eye: v.eye, yaw: v.yaw, seen });
        player.pos = v.mouth;
        player.yaw = v.yaw;
        player.pitch = -0.08;
        player.crouching = true;
        just_in = true;
    }
    let Some(h) = player.hide else {
        *entered = false;
        return;
    };
    if just_in {
        *entered = true;
        return;
    }
    state.prompt = Some("Climb out".into());
    if controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyE) && *entered {
        let v = vents.0[h.vent];
        player.hide = None;
        player.pos = v.mouth;
        player.yaw = v.yaw;
        player.vel = Vec3::ZERO;
        *entered = false;
    }
    let _ = PI;
}
