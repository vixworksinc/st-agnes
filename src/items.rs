//! What you carry: the flashlight, your phone (its camera is how you get the
//! files) and a few homemade firecrackers. Scroll to switch, or 1 / 2 / 3; K
//! goes straight to the phone.
//!
//! Firecrackers: click to set one down where you stand, then once any are set,
//! G sets them all off. The bang carries through the building and the guard
//! goes to look - for a while. Use it to pull him away before you open a
//! drawer or break a window.
//!
//! Noise: walking (and crouching) is silent. Running, landing a jump, drawers,
//! breaking glass and bangs make noise; the guard hears roughly where it came
//! from, not where you are.

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::render::view::RenderLayers;

use crate::archives::{Archives, FileState};
use crate::hud::{Face, DIM, TEXT};
use crate::player::{Player, WorldCamera};
use crate::story::{Noise, Outcome, Story, Subtitles};
use crate::viewmodel::{Flashlight, VmCamera, VM_LAYER};
use crate::world::{Colliders, MapChoice};
use crate::Controls;

pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inventory>()
            .add_systems(Startup, setup_hud)
            .add_systems(Update, (setup_models, switch, use_item, (others_throws, others_bangs, flight), fuses, footsteps, animate, hud, lifetimes).run_if(resource_equals(MapChoice::Abandoned)));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Flashlight,
    Phone,
    Firecrackers,
}

const ITEMS: [Item; 3] = [Item::Flashlight, Item::Phone, Item::Firecrackers];
const START_CRACKERS: u32 = 4;
/// How far a bang carries (the guard hears it across a floor or two).
const BANG_RADIUS: f32 = 48.0;

#[derive(Resource)]
pub struct Inventory {
    pub selected: Item,
    pub crackers: u32,
    pub placed: Vec<Entity>,
    /// Bangs still to go off: (where, seconds to go).
    fuses: Vec<(Vec3, f32)>,
    /// 0 = lowered, 1 = in hand: one value per item.
    raise: [f32; 3],
    /// Seconds left of the "you made noise" marker.
    pub noise_mark: f32,
    /// Seconds left of the phone's shutter flash.
    pub shutter: f32,
    models: Option<(Entity, Entity)>,
}

impl Default for Inventory {
    fn default() -> Self {
        Self { selected: Item::Flashlight, crackers: START_CRACKERS, placed: Vec::new(), fuses: Vec::new(), raise: [1.0, 0.0, 0.0], noise_mark: 0.0, shutter: 0.0, models: None }
    }
}

impl Inventory {
    /// How far the flashlight is in hand (the viewmodel lowers it when you switch).
    pub fn torch_raise(&self) -> f32 {
        self.raise[0]
    }
    fn phone_up(&self) -> bool {
        self.selected == Item::Phone && self.raise[1] > 0.95
    }
}

fn slot(i: Item) -> usize {
    ITEMS.iter().position(|x| *x == i).unwrap()
}

#[derive(Component)]
struct PhoneModel;
#[derive(Component)]
struct CrackerModel;
#[derive(Component)]
struct Placed;

/// A lit firecracker in the air: falls, bounces, goes off when its fuse runs out.
#[derive(Component)]
struct Thrown {
    vel: Vec3,
}

/// Someone else's firecracker, drawn here: the bang is theirs to make heard.
#[derive(Component)]
struct Echo;

const THROW_SPEED: f32 = 11.0;
const THROW_FUSE: f32 = 1.6;
#[derive(Component)]
struct Lifetime {
    left: f32,
    grow: f32,
    rise: f32,
}

// ---- view models --------------------------------------------------------------

fn setup_models(
    mut commands: Commands,
    mut inv: ResMut<Inventory>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    vm: Query<Entity, With<VmCamera>>,
) {
    if inv.models.is_some() {
        return;
    }
    let Ok(vm) = vm.single() else { return };
    let layer = RenderLayers::layer(VM_LAYER);
    let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: Handle<StandardMaterial>, t: Transform| {
        let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m), t, layer.clone())).id();
        commands.entity(parent).add_child(e);
    };

    // Phone: a black glass slab in an aluminium frame, camera bump, the screen lit.
    let phone = commands.spawn((PhoneModel, Transform::from_xyz(0.1, -0.5, -0.3), Visibility::Hidden, layer.clone())).id();
    commands.entity(vm).add_child(phone);
    let frame = mats.add(StandardMaterial { base_color: Color::srgb(0.6, 0.6, 0.62), metallic: 1.0, perceptual_roughness: 0.25, ..default() });
    let glass = mats.add(StandardMaterial { base_color: Color::srgb(0.01, 0.01, 0.012), perceptual_roughness: 0.05, reflectance: 0.6, ..default() });
    let screen = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.6, 0.65, 0.7), ..default() });
    part(&mut commands, phone, Cuboid::new(0.074, 0.152, 0.0085).into(), frame.clone(), Transform::IDENTITY);
    part(&mut commands, phone, Cuboid::new(0.07, 0.148, 0.002).into(), glass.clone(), Transform::from_xyz(0.0, 0.0, 0.0046));
    part(&mut commands, phone, Cuboid::new(0.064, 0.138, 0.001).into(), screen, Transform::from_xyz(0.0, 0.0, 0.0058));
    part(&mut commands, phone, Cuboid::new(0.03, 0.03, 0.003).into(), glass.clone(), Transform::from_xyz(-0.017, 0.054, -0.0055));
    for (x, y) in [(-0.024, 0.062), (-0.01, 0.062), (-0.024, 0.047)] {
        part(&mut commands, phone, Cylinder::new(0.0055, 0.004).into(), frame.clone(), Transform::from_xyz(x, y, -0.007).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    }

    // A homemade firecracker: red tubes taped together, a fuse, and a cheap
    // receiver with an antenna and a red LED.
    let cracker = commands.spawn((CrackerModel, Transform::from_xyz(0.14, -0.5, -0.3), Visibility::Hidden, layer.clone())).id();
    commands.entity(vm).add_child(cracker);
    cracker_parts(&mut commands, &mut meshes, &mut mats, cracker, Some(layer.clone()));
    inv.models = Some((phone, cracker));
}

fn cracker_parts(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, parent: Entity, layer: Option<RenderLayers>) {
    let red = mats.add(StandardMaterial { base_color: Color::srgb(0.6, 0.07, 0.05), perceptual_roughness: 0.6, ..default() });
    let tape = mats.add(StandardMaterial { base_color: Color::srgb(0.45, 0.46, 0.47), perceptual_roughness: 0.35, metallic: 0.3, ..default() });
    let black = mats.add(StandardMaterial { base_color: Color::srgb(0.03, 0.03, 0.03), perceptual_roughness: 0.5, ..default() });
    let led = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(30.0, 0.5, 0.2), ..default() });
    let mut add = |commands: &mut Commands, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
        let mut e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t));
        if let Some(l) = &layer {
            e.insert(l.clone());
        }
        let e = e.id();
        commands.entity(parent).add_child(e);
    };
    let r = std::f32::consts::FRAC_PI_2;
    for (x, z) in [(-0.018, 0.0), (0.0, 0.0), (0.018, 0.0), (-0.009, 0.016), (0.009, 0.016)] {
        add(commands, Cylinder::new(0.0095, 0.1).into(), &red, Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_z(r)));
    }
    for x in [-0.03, 0.03] {
        add(commands, Cylinder::new(0.025, 0.012).into(), &tape, Transform::from_xyz(x, 0.0, 0.008).with_rotation(Quat::from_rotation_z(r)).with_scale(Vec3::new(1.0, 1.0, 0.85)));
    }
    add(commands, Cuboid::new(0.034, 0.016, 0.024).into(), &black, Transform::from_xyz(0.0, 0.017, 0.006));
    add(commands, Cylinder::new(0.0012, 0.06).into(), &black, Transform::from_xyz(0.012, 0.05, 0.006));
    add(commands, Sphere::new(0.0025).into(), &led, Transform::from_xyz(-0.008, 0.026, 0.0));
    add(commands, Cylinder::new(0.0012, 0.03).into(), &tape, Transform::from_xyz(-0.06, 0.004, 0.0).with_rotation(Quat::from_rotation_z(r + 0.4)));
}

// ---- switching and using -------------------------------------------------------------

fn switch(keys: Res<ButtonInput<KeyCode>>, mut wheel: EventReader<MouseWheel>, controls: Res<Controls>, story: Res<Story>, mut inv: ResMut<Inventory>) {
    let mut step = 0i32;
    for w in wheel.read() {
        step += if w.y > 0.0 { -1 } else if w.y < 0.0 { 1 } else { 0 };
    }
    if !controls.locked || controls.frozen || !story.intro_done {
        return;
    }
    let mut want = inv.selected;
    if step != 0 {
        want = ITEMS[(slot(want) as i32 + step).rem_euclid(3) as usize];
    }
    for (k, i) in [(KeyCode::Digit1, Item::Flashlight), (KeyCode::Digit2, Item::Phone), (KeyCode::Digit3, Item::Firecrackers)] {
        if keys.just_pressed(k) {
            want = i;
        }
    }
    if keys.just_pressed(KeyCode::KeyK) {
        want = if inv.selected == Item::Phone { Item::Flashlight } else { Item::Phone };
    }
    inv.selected = want;
}

#[allow(clippy::too_many_arguments)]
fn use_item(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<Controls>,
    player: Res<Player>,
    cols: Res<Colliders>,
    cam: Query<&GlobalTransform, With<WorldCamera>>,
    mut inv: ResMut<Inventory>,
    mut archives: ResMut<Archives>,
    mut story: ResMut<Story>,
    mut subs: ResMut<Subtitles>,
    mut noise: EventWriter<Noise>,
    mut state: ResMut<crate::interact::InteractState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    net: Res<crate::net::Net>,
) {
    if !controls.locked || controls.frozen || story.outcome != Outcome::Playing {
        return;
    }
    let Ok(cam) = cam.single() else { return };
    let click = mouse.just_pressed(MouseButton::Left);

    // G: set off everything you've placed, one after another.
    if keys.just_pressed(KeyCode::KeyG) && !inv.placed.is_empty() {
        let placed: Vec<Entity> = std::mem::take(&mut inv.placed);
        for (k, e) in placed.into_iter().enumerate() {
            commands.entity(e).insert(Lifetime { left: 0.25 + k as f32 * 0.5, grow: 0.0, rise: 0.0 });
        }
    }

    match inv.selected {
        Item::Phone if click && inv.phone_up() => {
            inv.shutter = 0.18;
            noise.write(Noise(player.pos, 3.0));
            let eye = cam.translation();
            let fwd = cam.forward().as_vec3();
            let target = archives.cabinets.iter().position(|c| {
                if c.state != FileState::Out {
                    return false;
                }
                let to = c.file_pos - eye;
                let d = to.length();
                let blocked = cols.0.iter().filter_map(|b| b.ray(eye, to / d)).any(|t| t < d - 0.3);
                d < 3.2 && fwd.angle_between(to) < 0.3 && !blocked
            });
            match target {
                Some(i) => {
                    archives.mark_photographed(i);
                    let (n, total) = (archives.photographed(), archives.total());
                    state.message = Some((format!("File photographed  ·  {n} / {total}"), 3.0));
                    if n == total {
                        subs.say("That's all of them. Time to go.", 3.0);
                    }
                }
                None => {
                    let near = archives.cabinets.iter().any(|c| c.state == FileState::Out && c.file_pos.distance(eye) < 4.0);
                    state.message = Some((if near { "Blurry. Get closer, and frame the file." } else { "Nothing worth keeping in that shot." }.into(), 2.4));
                }
            }
            story.been_inside |= crate::story::inside_building(player.pos);
        }
        Item::Firecrackers if mouse.just_pressed(MouseButton::Right) && inv.raise[2] > 0.9 => {
            // Light one and throw it (at him, if he's got your friend on the floor).
            if inv.crackers == 0 {
                state.message = Some(("You're out of firecrackers.".into(), 2.0));
                return;
            }
            inv.crackers -= 1;
            let fwd = cam.forward().as_vec3();
            let from = cam.translation() + fwd * 0.4 + cam.right().as_vec3() * 0.15 - Vec3::Y * 0.1;
            let vel = (fwd + Vec3::Y * 0.18).normalize() * THROW_SPEED + player.vel * 0.5;
            spawn_thrown(&mut commands, &mut meshes, &mut mats, from, vel, false);
            if net.ready {
                crate::net::share_throw(net.my_id, from, vel);
            }
            noise.write(Noise(player.pos, 4.0));
            state.message = Some((format!("Firecracker thrown. {} left.", inv.crackers), 2.0));
        }
        Item::Firecrackers if click && inv.raise[2] > 0.9 => {
            if inv.crackers == 0 {
                state.message = Some(("You're out of firecrackers.".into(), 2.0));
                return;
            }
            inv.crackers -= 1;
            let flat = (cam.forward().as_vec3() * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
            let at = player.pos + flat * 0.55 + Vec3::Y * 0.013;
            let root = commands.spawn((Placed, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(player.yaw + 0.4)), Visibility::default())).id();
            cracker_parts(&mut commands, &mut meshes, &mut mats, root, None);
            inv.placed.push(root);
            state.message = Some((format!("Firecracker set. {} left.  G to set them off, right-click to throw one.", inv.crackers), 3.0));
        }
        _ => {}
    }
}

/// Placed crackers with a fuse running: bang, flash, smoke, and the noise.
#[allow(clippy::too_many_arguments)]
fn fuses(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &GlobalTransform, &mut Lifetime), With<Placed>>,
    echo: Query<(), With<Echo>>,
    thrown: Query<(), With<Thrown>>,
    mut noise: EventWriter<Noise>,
    mut inv: ResMut<Inventory>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut smoke: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>)>>,
) {
    let (puff, smoke_m, scorch_m) = smoke
        .get_or_insert_with(|| {
            (
                meshes.add(Sphere::new(0.25).mesh().ico(2).unwrap()),
                mats.add(StandardMaterial { base_color: Color::srgba(0.55, 0.55, 0.55, 0.35), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, ..default() }),
                mats.add(StandardMaterial { base_color: Color::srgba(0.02, 0.02, 0.02, 0.8), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, ..default() }),
            )
        })
        .clone();
    let dt = time.delta_secs();
    for (e, gt, mut l) in &mut q {
        l.left -= dt;
        if l.left > 0.0 {
            continue;
        }
        let at = gt.translation();
        commands.entity(e).despawn();
        if echo.contains(e) {
            // Theirs: we only see it here; they make it heard.
        } else {
            noise.write(Noise(at, BANG_RADIUS));
            // (A thrown one is already in flight on their screens.)
            if !thrown.contains(e) {
                crate::net::share(crate::net::EV_BANG, at, 0.0);
            }
            // Right by him while he has someone down: he lets go.
            crate::net::send_order(crate::guard::Order::Firecracker(at));
        }
        inv.noise_mark = 1.2;
        // A string of cracks: three short flashes.
        for k in 0..3 {
            commands.spawn((
                PointLight { color: Color::srgb(1.0, 0.7, 0.35), intensity: 2_500_000.0, range: 12.0, shadows_enabled: k == 0, ..default() },
                Transform::from_translation(at + Vec3::new(0.0, 0.25, 0.0)),
                Visibility::Hidden,
                Lifetime { left: 0.06 + k as f32 * 0.18, grow: -1.0, rise: 0.0 },
            ));
        }
        for k in 0..7 {
            let off = Vec3::new((k as f32 * 2.3).sin() * 0.2, 0.1 + k as f32 * 0.05, (k as f32 * 1.7).cos() * 0.2);
            commands.spawn((Mesh3d(puff.clone()), MeshMaterial3d(smoke_m.clone()), Transform::from_translation(at + off).with_scale(Vec3::splat(0.4)), Lifetime { left: 2.5 + k as f32 * 0.3, grow: 0.9, rise: 0.25 }));
        }
        commands.spawn((Mesh3d(meshes.add(Circle::new(0.35))), MeshMaterial3d(scorch_m.clone()), Transform::from_translation(at + Vec3::Y * 0.004).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))));
    }
    inv.fuses.clear();
}

/// Flashes, smoke and other short-lived things.
fn lifetimes(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Lifetime, &mut Transform, Option<&mut Visibility>), Without<Placed>>) {
    let dt = time.delta_secs();
    for (e, mut l, mut t, vis) in &mut q {
        l.left -= dt;
        if l.grow < 0.0 {
            // A flash: on for its last 0.06 s.
            if let Some(mut v) = vis {
                *v = if l.left < 0.06 { Visibility::Inherited } else { Visibility::Hidden };
            }
        } else {
            t.scale += Vec3::splat(l.grow * dt);
            t.translation.y += l.rise * dt;
        }
        if l.left <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Running and hard landings are heard; walking and crouching aren't.
fn footsteps(time: Res<Time>, player: Res<Player>, mut noise: EventWriter<Noise>, mut inv: ResMut<Inventory>, mut last: Local<(f32, f32)>, story: Res<Story>) {
    if !story.intro_done || !crate::story::inside_building(player.pos) && player.pos.y < 1.0 && !player.sprinting {
        last.0 = player.bob_time;
        return;
    }
    let (prev_bob, air) = *last;
    // A footfall every half bob cycle.
    let step = (player.bob_time / std::f32::consts::PI).floor() != (prev_bob / std::f32::consts::PI).floor();
    if step && player.sprinting && player.on_ground {
        noise.write(Noise(player.pos, 11.0));
        inv.noise_mark = 0.6;
    }
    let air = if player.on_ground {
        if air > 0.45 {
            noise.write(Noise(player.pos, 8.0));
            inv.noise_mark = 0.6;
        }
        0.0
    } else {
        air + time.delta_secs()
    };
    *last = (player.bob_time, air);
    inv.noise_mark = (inv.noise_mark - time.delta_secs()).max(0.0);
}

/// Raise what's selected, lower the rest; the flashlight beam dims to the
/// phone's own light while you're not holding the torch.
fn animate(
    time: Res<Time>,
    mut inv: ResMut<Inventory>,
    mut phone: Query<(&mut Transform, &mut Visibility), (With<PhoneModel>, Without<CrackerModel>)>,
    mut cracker: Query<(&mut Transform, &mut Visibility), (With<CrackerModel>, Without<PhoneModel>)>,
    mut beam: Query<&mut SpotLight, With<Flashlight>>,
) {
    let dt = time.delta_secs();
    let sel = slot(inv.selected);
    for (i, r) in inv.raise.iter_mut().enumerate() {
        // Put the old thing away before the new one comes up.
        let others_down = true;
        let want = if i == sel && others_down { 1.0 } else { 0.0 };
        *r = (*r + (want - *r).signum() * dt * 4.0).clamp(0.0, 1.0);
    }
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    if let Ok((mut t, mut v)) = phone.single_mut() {
        let r = ease(inv.raise[1]);
        // Comes up into view, then (fully up) the screen fills your view.
        *v = if r > 0.01 && r < 0.97 { Visibility::Inherited } else { Visibility::Hidden };
        t.translation = Vec3::new(0.02, -0.42 + r * 0.33, -0.22);
        t.rotation = Quat::from_rotation_x(-0.9 * (1.0 - r)) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2 * r);
    }
    if let Ok((mut t, mut v)) = cracker.single_mut() {
        let r = ease(inv.raise[2]);
        *v = if r > 0.01 && inv.crackers > 0 { Visibility::Inherited } else { Visibility::Hidden };
        t.translation = Vec3::new(0.15, -0.42 + r * 0.24, -0.32);
        t.rotation = Quat::from_euler(EulerRot::YXZ, 0.5, -0.3, 0.1);
    }
    if let Ok(mut l) = beam.single_mut() {
        l.intensity = crate::viewmodel::BEAM_LUMENS * (0.35 + 0.65 * inv.raise[0]);
    }
    inv.shutter = (inv.shutter - dt).max(0.0);
}

// ---- HUD -----------------------------------------------------------------------------

#[derive(Component)]
struct SlotText(usize);
#[derive(Component)]
struct SlotBar(usize);
#[derive(Component)]
struct DetonateRow;
#[derive(Component)]
struct DetonateText;
#[derive(Component)]
struct NoiseMark;
#[derive(Component)]
struct Viewfinder;
#[derive(Component)]
struct ViewfinderText;
#[derive(Component)]
struct Shutter;
#[derive(Component)]
struct ItemsPanel;

const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.9);

fn setup_hud(mut commands: Commands, map: Res<MapChoice>) {
    if *map != MapChoice::Abandoned {
        return;
    }
    let font = |s: f32| TextFont { font_size: s, ..default() };
    let shadow = TextShadow { offset: Vec2::new(0.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };

    // Phone viewfinder: the screen fills your view.
    commands
        .spawn((
            Viewfinder,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            // Corner brackets.
            for (l, t) in [(true, true), (false, true), (true, false), (false, false)] {
                for horiz in [true, false] {
                    let mut n = Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(if horiz { 46.0 } else { 2.0 }),
                        height: Val::Px(if horiz { 2.0 } else { 46.0 }),
                        ..default()
                    };
                    if l {
                        n.left = Val::Percent(8.0);
                    } else {
                        n.right = Val::Percent(8.0);
                    }
                    if t {
                        n.top = Val::Percent(10.0);
                    } else {
                        n.bottom = Val::Percent(10.0);
                    }
                    p.spawn((n, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.75))));
                }
            }
            // Focus square.
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(84.0),
                    height: Val::Px(84.0),
                    margin: UiRect { left: Val::Px(-42.0), top: Val::Px(-42.0), ..default() },
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BorderColor(Color::srgba(1.0, 0.86, 0.35, 0.9)),
            ));
            p.spawn((
                ViewfinderText,
                Text::new("PHOTO"),
                font(14.0),
                Face::Semibold,
                TextColor(Color::srgba(1.0, 0.86, 0.35, 0.95)),
                shadow,
                Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), bottom: Val::Percent(11.5), margin: UiRect::left(Val::Px(-60.0)), width: Val::Px(120.0), ..default() },
                TextLayout::new_with_justify(JustifyText::Center),
            ));
            // Shutter button.
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Percent(4.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(46.0),
                    height: Val::Px(46.0),
                    margin: UiRect::top(Val::Px(-23.0)),
                    border: UiRect::all(Val::Px(3.0)),
                    ..default()
                },
                BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
                BorderRadius::MAX,
            ));
        });
    commands.spawn((
        Shutter,
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
    ));

    // Items, bottom right.
    commands
        .spawn((
            ItemsPanel,
            Node {
                position_type: PositionType::Absolute,
                // Inside the camcorder's corner bracket.
                right: Val::Percent(4.8),
                bottom: Val::Percent(4.2),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(10.0),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((DetonateRow, Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, display: Display::None, ..default() })).with_children(|row| {
                row.spawn((
                    Node { width: Val::Px(22.0), height: Val::Px(22.0), border: UiRect::all(Val::Px(1.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    BorderColor(Color::srgba(1.0, 0.55, 0.3, 0.9)),
                    BorderRadius::all(Val::Px(4.0)),
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
                ))
                .with_child((Text::new("G"), font(13.0), Face::Semibold, TextColor(TEXT)));
                row.spawn((DetonateText, Text::new(""), font(15.0), TextColor(Color::srgb(1.0, 0.7, 0.45)), shadow));
            });
            p.spawn(Node { column_gap: Val::Px(18.0), ..default() }).with_children(|row| {
                for (i, _) in ITEMS.iter().enumerate() {
                    row.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0), ..default() }).with_children(|c| {
                        c.spawn((SlotText(i), Text::new(""), font(14.0), TextColor(DIM), shadow));
                        c.spawn((SlotBar(i), Node { width: Val::Percent(100.0), height: Val::Px(2.0), ..default() }, BackgroundColor(ACCENT)));
                    });
                }
            });
        });

    // "You made noise": a small mark under the crosshair.
    commands
        .spawn(Node { position_type: PositionType::Absolute, top: Val::Percent(50.0), width: Val::Percent(100.0), margin: UiRect::top(Val::Px(52.0)), justify_content: JustifyContent::Center, ..default() })
        .with_child((NoiseMark, Text::new("((  noise  ))"), font(13.0), Face::Semibold, TextColor(Color::srgba(1.0, 0.6, 0.35, 0.0)), shadow, Visibility::Hidden));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn hud(
    inv: Res<Inventory>,
    story: Res<Story>,
    controls: Res<Controls>,
    archives: Res<Archives>,
    mut panel: Query<&mut Visibility, (With<ItemsPanel>, Without<Viewfinder>)>,
    mut finder: Query<&mut Visibility, (With<Viewfinder>, Without<ItemsPanel>)>,
    mut finder_text: Query<&mut Text, (With<ViewfinderText>, Without<SlotText>, Without<DetonateText>)>,
    mut slots: Query<(&SlotText, &mut Text, &mut TextColor), (Without<ViewfinderText>, Without<DetonateText>, Without<NoiseMark>)>,
    mut bars: Query<(&SlotBar, &mut BackgroundColor), Without<Shutter>>,
    mut det_row: Query<&mut Node, With<DetonateRow>>,
    mut det_text: Query<&mut Text, (With<DetonateText>, Without<SlotText>, Without<ViewfinderText>)>,
    mut mark: Query<(&mut TextColor, &mut Visibility), (With<NoiseMark>, Without<SlotText>, Without<ItemsPanel>, Without<Viewfinder>)>,
    mut shutter: Query<&mut BackgroundColor, (With<Shutter>, Without<SlotBar>)>,
) {
    let playing = story.intro_done && story.outcome == Outcome::Playing && controls.locked;
    if let Ok(mut v) = panel.single_mut() {
        *v = if playing { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok(mut v) = finder.single_mut() {
        *v = if playing && inv.phone_up() { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok(mut t) = finder_text.single_mut() {
        let s = if archives.waiting().is_some() { "PHOTO  ·  FILE IN RANGE?" } else { "PHOTO" };
        if t.0 != s {
            t.0 = s.into();
        }
    }
    for (s, mut t, mut c) in &mut slots {
        let name = match ITEMS[s.0] {
            Item::Flashlight => "Flashlight".to_string(),
            Item::Phone => "Phone".to_string(),
            Item::Firecrackers => format!("Homemade firecrackers  ×{}", inv.crackers),
        };
        if t.0 != name {
            t.0 = name;
        }
        c.0 = if s.0 == slot(inv.selected) { TEXT } else { DIM.with_alpha(0.45) };
    }
    for (b, mut c) in &mut bars {
        c.0 = if b.0 == slot(inv.selected) { ACCENT } else { Color::NONE };
    }
    if let Ok(mut n) = det_row.single_mut() {
        n.display = if inv.placed.is_empty() { Display::None } else { Display::Flex };
    }
    if let Ok(mut t) = det_text.single_mut() {
        let s = format!("Detonate  ({} set)", inv.placed.len());
        if t.0 != s {
            t.0 = s;
        }
    }
    if let Ok((mut c, mut v)) = mark.single_mut() {
        let a = (inv.noise_mark / 0.6).min(1.0) * 0.9;
        c.0 = Color::srgba(1.0, 0.6, 0.35, a);
        *v = if a > 0.02 && playing { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok(mut c) = shutter.single_mut() {
        c.0 = Color::srgba(1.0, 1.0, 1.0, (inv.shutter / 0.18).powi(2) * 0.7);
    }
}

fn spawn_thrown(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, from: Vec3, vel: Vec3, echo: bool) {
    let root = commands.spawn((Placed, Thrown { vel }, Lifetime { left: THROW_FUSE, grow: 0.0, rise: 0.0 }, Transform::from_translation(from), Visibility::default())).id();
    if echo {
        commands.entity(root).insert(Echo);
    }
    cracker_parts(commands, meshes, mats, root, None);
    // The fuse, fizzing.
    let spark = commands.spawn((PointLight { color: Color::srgb(1.0, 0.6, 0.25), intensity: 6_000.0, range: 2.5, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.08, 0.0))).id();
    commands.entity(root).add_child(spark);
}

/// Firecrackers the others set off where they'd placed them: the flash and smoke here too.
fn others_bangs(mut commands: Commands) {
    for (at, _) in crate::net::take_events(crate::net::EV_BANG) {
        commands.spawn((Placed, Echo, Lifetime { left: 0.0, grow: 0.0, rise: 0.0 }, Transform::from_translation(at), Visibility::default()));
    }
}

/// Firecrackers the others threw: the same arc here.
fn others_throws(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    for (from, vel) in crate::net::take_throws() {
        spawn_thrown(&mut commands, &mut meshes, &mut mats, from, vel, true);
    }
}

/// Thrown firecrackers in flight: gravity, and a dull bounce off whatever they hit.
fn flight(time: Res<Time>, cols: Res<Colliders>, mut q: Query<(&mut Thrown, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    for (mut th, mut t) in &mut q {
        th.vel.y -= 9.81 * dt;
        let step = th.vel * dt;
        let len = step.length();
        if len < 1e-5 {
            continue;
        }
        let dir = step / len;
        let from = t.translation;
        let hit = cols.0.iter().filter_map(|b| b.ray(from, dir).map(|d| (d, b))).filter(|(d, _)| *d >= 0.0 && *d <= len + 0.03).min_by(|a, b| a.0.total_cmp(&b.0));
        match hit {
            Some((d, b)) => {
                let p = from + dir * (d - 0.03).max(0.0);
                // The face hit: the axis the point is closest to the box's edge on.
                let c = (b.min + b.max) * 0.5;
                let h = (b.max - b.min) * 0.5;
                let q = (p - c) / h.max(Vec3::splat(1e-3));
                let n = if q.x.abs() >= q.y.abs() && q.x.abs() >= q.z.abs() { Vec3::X * q.x.signum() } else if q.y.abs() >= q.z.abs() { Vec3::Y * q.y.signum() } else { Vec3::Z * q.z.signum() };
                let v = th.vel;
                th.vel = (v - n * 2.0 * v.dot(n)) * 0.35;
                if n.y > 0.5 && th.vel.y.abs() < 0.8 {
                    th.vel.y = 0.0;
                    th.vel *= 0.6;
                }
                t.translation = p;
            }
            None => t.translation = from + step,
        }
        t.rotate_local_x(dt * 9.0);
    }
}
