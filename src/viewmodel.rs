//! The first-person flashlight.
//!
//! The torch is drawn by a second camera (render layer 1) that renders after the
//! world camera with its own depth buffer, so it never clips into walls.
//! The actual light is a spotlight in the world, parented to the world camera.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::pbr::NotShadowCaster;
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::camera::PerspectiveProjection;
use bevy::render::view::RenderLayers;

use crate::player::{spawn_camera, Player, WorldCamera, FOV_DEGREES};
use crate::world::MapChoice;
use crate::Controls;

pub const VM_LAYER: usize = 1;
/// The flashlight beam, in lumens (lowered while you hold something else).
pub const BEAM_LUMENS: f32 = 480_000.0;
/// Where the hand rests in camera space.
const REST_POS: Vec3 = Vec3::new(0.14, -0.15, -0.34);

pub struct ViewmodelPlugin;

impl Plugin for ViewmodelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup.after(spawn_camera))
            .add_systems(Update, (toggle_flashlight, animate));
    }
}

#[derive(Component)]
pub struct ViewmodelRoot;

/// The world-space light. Toggle its Visibility to switch it on and off.
#[derive(Component)]
pub struct Flashlight;

/// The camera the held items are drawn with.
#[derive(Component)]
pub struct VmCamera;

#[derive(Resource)]
pub struct FlashlightState {
    pub on: bool,
    lens: Handle<StandardMaterial>,
    /// Kick animation when the button is clicked, counts down from 1.
    click: f32,
    sway: Vec2,
    sprint: f32,
    land: f32,
}

const LENS_ON: LinearRgba = LinearRgba::rgb(12.0, 11.0, 8.0);

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    world_cam: Query<Entity, With<WorldCamera>>,
    map: Res<MapChoice>,
) {
    // Daylight map: start with the torch off.
    let start_on = *map == MapChoice::Test || std::env::args().any(|a| a == "--torch");
    let world_cam = world_cam.single().expect("world camera");
    let layer = RenderLayers::layer(VM_LAYER);

    // ---- the flashlight beam (lights the world) ----------------------------
    let beam = commands
        .spawn((
            Flashlight,
            if start_on { Visibility::Inherited } else { Visibility::Hidden },
            SpotLight {
                color: Color::srgb(1.0, 0.95, 0.85),
                intensity: BEAM_LUMENS,
                range: 28.0,
                radius: 0.025,
                shadows_enabled: true,
                soft_shadows_enabled: true,
                inner_angle: 0.08,
                outer_angle: 0.5,
                ..default()
            },
            // A little right of and below the eye, aimed at the crosshair.
            // At the lens, just ahead of the torch, so it never lights the torch itself.
            Transform::from_xyz(0.14, -0.15, -0.5).looking_at(Vec3::new(0.0, 0.0, -25.0), Vec3::Y),
        ))
        .id();
    commands.entity(world_cam).add_child(beam);
    // Bounce: what the beam lights up lights the room a little around it.
    let bounce = commands
        .spawn((PointLight { intensity: 7_000.0, range: 7.0, color: Color::srgb(1.0, 0.92, 0.82), shadows_enabled: true, ..default() }, Transform::from_xyz(0.0, 0.0, -1.6)))
        .id();
    commands.entity(beam).add_child(bounce);

    // ---- the hand camera --------------------------------------------------
    let vm_cam = commands
        .spawn((
            Camera3d::default(),
            Camera { order: 1, hdr: true, clear_color: ClearColorConfig::None, ..default() },
            Projection::from(PerspectiveProjection {
                fov: FOV_DEGREES.to_radians(),
                near: 0.01,
                far: 5.0,
                ..default()
            }),
            Transform::IDENTITY,
            layer.clone(),
            IsDefaultUiCamera,
            VmCamera,
        ))
        .id();
    commands.entity(world_cam).add_child(vm_cam);

    // ---- lighting for the torch model -----------------------------------------
    // A reflection environment (warm walls, bright window panes) so the chrome,
    // the machined edges and the lens glass have something real to reflect.
    let (diffuse, specular) = crate::envmap::interior();
    // Dim: it's a dark building, and the torch should only catch a little light.
    let env_strength = if start_on { 30.0 } else { 12.0 };
    commands.entity(vm_cam).insert((
        Msaa::Off,
        // The deferred renderer (main.rs) needs these to draw the hand at all.
        bevy::core_pipeline::prepass::DepthPrepass,
        bevy::core_pipeline::prepass::DeferredPrepass,
        EnvironmentMapLight {
            diffuse_map: images.add(diffuse),
            specular_map: images.add(specular),
            intensity: env_strength,
            ..default()
        },
    ));
    // Spill from the beam bouncing back off whatever it hits (warm, from ahead and
    // below), and a faint cool moonlight rim from above.
    for (pos, color, intensity) in [
        (Vec3::new(0.15, -0.35, -0.9), Color::srgb(1.0, 0.88, 0.72), 140.0),
        (Vec3::new(-0.3, 0.4, -0.2), Color::srgb(0.6, 0.68, 0.9), 25.0),
    ] {
        let l = commands.spawn((PointLight { intensity, range: 2.0, color, ..default() }, Transform::from_translation(pos), layer.clone())).id();
        commands.entity(vm_cam).add_child(l);
    }

    // ---- materials ----------------------------------------------------------
    // Hard-anodised black aluminium with diamond knurling on the grip.
    let knurl = images.add(knurl_normal_map());
    let anodised = |knurled: bool, mats: &mut Assets<StandardMaterial>| {
        mats.add(StandardMaterial {
            base_color: Color::srgb(0.035, 0.035, 0.04),
            metallic: 0.75,
            perceptual_roughness: if knurled { 0.42 } else { 0.3 },
            clearcoat: 0.5,
            clearcoat_perceptual_roughness: 0.25,
            normal_map_texture: knurled.then(|| knurl.clone()),
            uv_transform: Affine2::from_scale(Vec2::new(6.0, 7.0)),
            ..default()
        })
    };
    let grip = anodised(true, &mut mats);
    let body = anodised(false, &mut mats);
    // Bare machined aluminium where the anodising was cut through (fins, ring edges).
    let machined = mats.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.86, 0.88),
        metallic: 1.0,
        perceptual_roughness: 0.16,
        ..default()
    });
    // Polished stainless bezel and pocket clip.
    let chrome = mats.add(StandardMaterial {
        base_color: Color::srgb(0.93, 0.93, 0.95),
        metallic: 1.0,
        perceptual_roughness: 0.05,
        ..default()
    });
    // Mirror reflector cup behind the lens (seen from inside, so both faces drawn).
    let reflector = mats.add(StandardMaterial {
        base_color: Color::srgb(0.97, 0.97, 0.98),
        metallic: 1.0,
        perceptual_roughness: 0.03,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    // Glass: almost no base colour, but full mirror-like specular on top.
    let glass = mats.add(StandardMaterial {
        base_color: Color::srgba(0.9, 0.95, 1.0, 0.06),
        alpha_mode: AlphaMode::Premultiplied,
        perceptual_roughness: 0.02,
        reflectance: 0.6,
        ..default()
    });
    let rubber = mats.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.03, 0.03),
        perceptual_roughness: 0.85,
        ..default()
    });
    // The LED die: yellow phosphor, lit when the torch is on.
    let lens = mats.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.85, 0.35),
        emissive: if start_on { LENS_ON } else { LinearRgba::BLACK },
        perceptual_roughness: 0.4,
        ..default()
    });

    // ---- the model ----------------------------------------------------------
    // Local space: the torch runs along Z with its lens at -Z. About 19 cm long.
    let root = commands
        .spawn((ViewmodelRoot, Transform::from_translation(REST_POS), Visibility::default()))
        .id();
    // On its own camera so the world camera's depth of field, motion blur and TAA
    // don't smear it; lit dimly (below) so it still sits in the dark.
    commands.entity(vm_cam).add_child(root);

    let along_z = Quat::from_rotation_x(FRAC_PI_2);
    let facing_fwd = Quat::from_rotation_x(-FRAC_PI_2);
    let mut parts: Vec<(Mesh3d, MeshMaterial3d<StandardMaterial>, Transform)> = Vec::new();
    let mut part = |mesh: Mesh, mat: &Handle<StandardMaterial>, t: Transform| {
        parts.push((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), t));
    };
    let ring = |r: f32, len: f32| -> Mesh { Cylinder::new(r, len).mesh().resolution(64).into() };
    let tube = |r: f32, len: f32| -> Mesh {
        let mut m: Mesh = Cylinder::new(r, len).mesh().resolution(64).into();
        m.generate_tangents().ok();
        m
    };

    // Tail: rubber switch boot, crenellated tail cap, lanyard ring.
    part(Sphere::new(0.011).mesh().uv(32, 16).into(), &rubber, Transform::from_xyz(0.0, 0.0, 0.1).with_scale(Vec3::new(1.0, 1.0, 0.45)));
    part(ring(0.0215, 0.022), &body, Transform::from_xyz(0.0, 0.0, 0.089).with_rotation(along_z));
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2 + 0.4;
        part(Cuboid::new(0.008, 0.006, 0.006).into(), &body, Transform::from_xyz(a.cos() * 0.0185, a.sin() * 0.0185, 0.101).with_rotation(Quat::from_rotation_z(a + FRAC_PI_2)));
    }
    part(Torus::new(0.0035, 0.0055).mesh().into(), &chrome, Transform::from_xyz(0.0, -0.021, 0.094).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    part(ring(0.0205, 0.0025), &machined, Transform::from_xyz(0.0, 0.0, 0.0775).with_rotation(along_z));

    // Knurled body tube with machined grip rings.
    part(tube(0.0195, 0.13), &grip, Transform::from_xyz(0.0, 0.0, 0.01).with_rotation(along_z));
    for z in [-0.052, 0.072] {
        part(ring(0.0203, 0.003), &body, Transform::from_xyz(0.0, 0.0, z).with_rotation(along_z));
        part(ring(0.0206, 0.0008), &machined, Transform::from_xyz(0.0, 0.0, z + 0.0019).with_rotation(along_z));
    }

    // Stainless pocket clip along the top, bent over at the tail.
    part(Cuboid::new(0.006, 0.0012, 0.07).into(), &chrome, Transform::from_xyz(0.0, 0.0225, 0.045).with_rotation(Quat::from_rotation_x(-0.035)));
    part(Cuboid::new(0.006, 0.004, 0.0012).into(), &chrome, Transform::from_xyz(0.0, 0.0215, 0.0805));
    part(Sphere::new(0.0032).mesh().uv(16, 8).into(), &chrome, Transform::from_xyz(0.0, 0.0215, 0.0105).with_scale(Vec3::new(1.0, 0.6, 1.4)));

    // Head: flared neck, cooling fins cut through the anodising, then the bezel.
    part(
        ConicalFrustum { radius_top: 0.0285, radius_bottom: 0.0195, height: 0.03 }.mesh().resolution(64).into(),
        &body,
        Transform::from_xyz(0.0, 0.0, -0.07).with_rotation(facing_fwd),
    );
    part(ring(0.0285, 0.032), &body, Transform::from_xyz(0.0, 0.0, -0.101).with_rotation(along_z));
    for i in 0..6 {
        let z = -0.09 - i as f32 * 0.0042;
        part(ring(0.0305, 0.0016), &machined, Transform::from_xyz(0.0, 0.0, z).with_rotation(along_z));
    }
    part(ring(0.0312, 0.008), &chrome, Transform::from_xyz(0.0, 0.0, -0.1205).with_rotation(along_z));
    // Crenellated strike bezel.
    for i in 0..6 {
        let a = i as f32 * PI / 3.0;
        part(
            Cuboid::new(0.011, 0.004, 0.004).into(),
            &chrome,
            Transform::from_xyz(a.cos() * 0.0292, a.sin() * 0.0292, -0.1265).with_rotation(Quat::from_rotation_z(a + FRAC_PI_2)),
        );
    }

    // Inside the head: mirror reflector cup, the LED, and the glass in front.
    part(
        ConicalFrustum { radius_top: 0.026, radius_bottom: 0.0045, height: 0.02 }.mesh().resolution(64).into(),
        &reflector,
        Transform::from_xyz(0.0, 0.0, -0.112).with_rotation(facing_fwd),
    );
    part(Cuboid::new(0.0045, 0.0045, 0.0012).into(), &lens, Transform::from_xyz(0.0, 0.0, -0.1025));
    part(Cylinder::new(0.0268, 0.0015).mesh().resolution(64).into(), &glass, Transform::from_xyz(0.0, 0.0, -0.1235).with_rotation(along_z));

    for (mesh, mat, t) in parts {
        let e = commands.spawn((mesh, mat, t, layer.clone(), NotShadowCaster)).id();
        commands.entity(root).add_child(e);
    }

    commands.insert_resource(FlashlightState {
        on: start_on,
        lens,
        click: 0.0,
        sway: Vec2::ZERO,
        sprint: 0.0,
        land: 0.0,
    });
}

/// Normal map for diamond knurling: a grid of small four-sided pyramids.
fn knurl_normal_map() -> Image {
    const N: usize = 256;
    const CELLS: f32 = 16.0;
    let height = |x: f32, y: f32| {
        let (u, v) = ((x + y) * CELLS, (x - y) * CELLS);
        let tri = |t: f32| 1.0 - 2.0 * (t - t.floor() - 0.5).abs();
        tri(u).min(tri(v))
    };
    let mut data = Vec::with_capacity(N * N * 4);
    let e = 1.0 / N as f32;
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 * e, y as f32 * e);
            let dx = (height(fx + e, fy) - height(fx - e, fy)) * 0.5;
            let dy = (height(fx, fy + e) - height(fx, fy - e)) * 0.5;
            let n = Vec3::new(-dx * 6.0, -dy * 6.0, 1.0).normalize();
            data.extend_from_slice(&[((n.x * 0.5 + 0.5) * 255.0) as u8, ((n.y * 0.5 + 0.5) * 255.0) as u8, ((n.z * 0.5 + 0.5) * 255.0) as u8, 255]);
        }
    }
    crate::textures::with_mips(N, N, 4, data, bevy::render::render_resource::TextureFormat::Rgba8Unorm)
}

fn toggle_flashlight(
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<Controls>,
    mut state: ResMut<FlashlightState>,
    mut beam: Query<&mut Visibility, With<Flashlight>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    if !controls.locked || !keys.just_pressed(KeyCode::KeyF) {
        return;
    }
    state.on = !state.on;
    state.click = 1.0;
    if let Ok(mut v) = beam.single_mut() {
        *v = if state.on { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Some(m) = mats.get_mut(&state.lens) {
        m.emissive = if state.on { LENS_ON } else { LinearRgba::BLACK };
    }
}

/// Bob, sway, sprint pose, landing dip and the button-click kick.
fn animate(
    time: Res<Time>,
    mut player: ResMut<Player>,
    mut state: ResMut<FlashlightState>,
    mut root: Query<&mut Transform, With<ViewmodelRoot>>,
    inv: Option<Res<crate::items::Inventory>>,
) {
    let Ok(mut t) = root.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();

    // Sway: lag behind mouse movement, then settle.
    let target = (-player.look_delta * 0.0005).clamp(Vec2::splat(-0.05), Vec2::splat(0.05));
    state.sway = state.sway.lerp(target, (dt * 10.0).min(1.0));

    // Sprint pose.
    let sprint_target = if player.sprinting && player.on_ground { 1.0 } else { 0.0 };
    state.sprint += (sprint_target - state.sprint) * (dt * 8.0).min(1.0);

    // Landing dip (take the impulse from the player, then decay).
    if player.land_impact > 0.0 {
        state.land = state.land.max(player.land_impact);
        player.land_impact = 0.0;
    }
    state.land = (state.land - dt * 3.0).max(0.0);

    state.click = (state.click - dt * 7.0).max(0.0);

    let amp = if player.on_ground { (player.speed / 4.2).min(1.6) } else { 0.0 };
    let bt = player.bob_time;
    let bob = Vec3::new(bt.sin() * 0.011 * amp, -(bt.cos().abs()) * 0.012 * amp, 0.0);
    let breathe = Vec3::Y * (now * 1.6).sin() * 0.0025;
    let sprint = Vec3::new(-0.03, -0.05, 0.03) * state.sprint;
    let land = Vec3::Y * -0.06 * ease(state.land);
    let click = Vec3::Z * 0.008 * (state.click * PI).sin();
    let sway = Vec3::new(state.sway.x, -state.sway.y, 0.0);

    // Lowered out of view while you hold something else.
    let away = 1.0 - inv.map(|i| i.torch_raise()).unwrap_or(1.0);
    let away = away * away * (3.0 - 2.0 * away);
    t.translation = REST_POS + bob + breathe + sprint + land + click + sway + Vec3::new(0.05, -0.35, 0.08) * away;
    t.rotation = Quat::from_euler(
        EulerRot::YXZ,
        0.2 + state.sway.x * 2.0 - state.sprint * 0.5,
        0.1 + state.sway.y * 2.0 - state.sprint * 0.35 - ease(state.land) * 0.12,
        -state.sway.x * 1.5 + bt.sin() * 0.02 * amp,
    );
}

fn ease(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}
