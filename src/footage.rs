//! The camcorder look. The game is the tape: grain, scanlines, a rolling tracking
//! band, head-switching noise at the bottom, a little colour fringing, and the
//! viewfinder's own display (REC, the counter, battery, date and time). It
//! interferes when the guard is onto you.
//!
//! Also: being tackled (the camera hits the floor) and the end of the tape (the
//! win and lose screens).

use bevy::asset::weak_handle;
use bevy::core_pipeline::post_process::ChromaticAberration;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};

use crate::hud::Face;
use crate::player::{Player, WorldCamera};
use crate::settings::Settings;
use crate::story::{Detection, Outcome, Story, DETECT_LIMIT};
use crate::world::MapChoice;

const SHADER: Handle<Shader> = weak_handle!("2b7a4c1e-5f3d-4e8a-9c6b-1d0e2f3a4b5c");

pub struct FootagePlugin;

/// The tackle camera (spectating runs after it).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TackleCam;

impl Plugin for FootagePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<FootageMaterial>::default())
            .init_resource::<Glitch>()
            .add_systems(Startup, setup)
            .add_systems(Update, (overlay, osd, lens, end_screen).run_if(resource_equals(MapChoice::Abandoned)))
            .add_systems(Update, ambush_test.run_if(|| std::env::args().any(|a| a == "--ambush-test")))
            .add_systems(Update, tackle_test.run_if(|| std::env::args().any(|a| a == "--tackle-test")))
            .add_systems(PostUpdate, tackle_cam.in_set(TackleCam).before(TransformSystem::TransformPropagate).run_if(resource_equals(MapChoice::Abandoned)));
    }
}

#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct FootageMaterial {
    /// x: time, y: glitch 0..1, z: strength, w: aspect.
    #[uniform(0)]
    params: Vec4,
}

impl UiMaterial for FootageMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(SHADER)
    }
}

/// Interference: bumps up on a hit, dies away.
#[derive(Resource, Default)]
pub struct Glitch(pub f32);

#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct Osd;
#[derive(Component)]
struct RecDot;
#[derive(Component)]
struct Counter;
#[derive(Component)]
struct Clock;

#[derive(Component)]
struct EndRoot;
/// One layer of the title: 0 red, 1 cyan, 2 white.
#[derive(Component)]
struct EndTitle(u8);
#[derive(Component)]
struct EndLine(u8);

const RED: Color = Color::srgb(0.95, 0.16, 0.12);
const OSD: Color = Color::srgba(0.94, 0.94, 0.9, 0.88);

fn setup(mut commands: Commands, mut shaders: ResMut<Assets<Shader>>, mut mats: ResMut<Assets<FootageMaterial>>, map: Res<MapChoice>) {
    if *map != MapChoice::Abandoned {
        return;
    }
    let _ = shaders.insert(&SHADER, Shader::from_wgsl(include_str!("footage.wgsl"), "footage.wgsl"));
    commands.spawn((
        Overlay,
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        MaterialNode(mats.add(FootageMaterial { params: Vec4::new(0.0, 0.0, 1.0, 16.0 / 9.0) })),
        GlobalZIndex(12),
        Pickable::IGNORE,
    ));

    let text = |s: &str, size: f32| (Text::new(s), TextFont { font_size: size * 1.35, ..default() }, Face::Osd, TextColor(OSD));
    // The viewfinder display.
    commands
        .spawn((
            Osd,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            GlobalZIndex(11),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            // Corner brackets.
            for (l, t) in [(true, true), (false, true), (true, false), (false, false)] {
                let mut n = Node { position_type: PositionType::Absolute, width: Val::Px(46.0), height: Val::Px(30.0), ..default() };
                let edge = Val::Percent(3.2);
                if l { n.left = edge } else { n.right = edge }
                if t { n.top = Val::Percent(4.5) } else { n.bottom = Val::Percent(4.5) }
                n.border = UiRect {
                    left: Val::Px(if l { 2.0 } else { 0.0 }),
                    right: Val::Px(if l { 0.0 } else { 2.0 }),
                    top: Val::Px(if t { 2.0 } else { 0.0 }),
                    bottom: Val::Px(if t { 0.0 } else { 2.0 }),
                };
                p.spawn((n, BorderColor(Color::srgba(0.94, 0.94, 0.9, 0.55))));
            }
            // REC and the tape counter, top right.
            p.spawn(Node { position_type: PositionType::Absolute, right: Val::Percent(5.2), top: Val::Percent(7.0), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: Val::Px(2.0), ..default() })
                .with_children(|c| {
                    c.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                        r.spawn((RecDot, Node { width: Val::Px(12.0), height: Val::Px(12.0), ..default() }, BackgroundColor(RED), BorderRadius::MAX));
                        r.spawn(text("REC", 22.0));
                    });
                    c.spawn((Counter, text("0:00:00", 17.0)));
                    c.spawn(text("SP  [|||| ]", 14.0));
                    // Date and time, a little gap under the counter, in the same column
                    // so it lines up at any resolution.
                    c.spawn((Clock, text("AM 2:13:00", 19.0), Node { margin: UiRect::top(Val::Px(12.0)), ..default() }));
                    c.spawn(text("DEC.16.1999", 17.0));
                });
        });

    // The end of the tape.
    commands
        .spawn((
            EndRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Percent(10.0)),
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(Color::NONE),
            Visibility::Hidden,
            GlobalZIndex(13),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((EndLine(0), Text::new(""), TextFont { font_size: 18.0, ..default() }, Face::Regular, TextColor(Color::NONE)));
            // The title: red and cyan copies under the white, split apart and jittering.
            p.spawn(Node { margin: UiRect::vertical(Val::Px(6.0)), ..default() }).with_children(|t| {
                for layer in 0..3u8 {
                    let mut n = Node::default();
                    if layer < 2 {
                        n.position_type = PositionType::Absolute;
                    }
                    t.spawn((EndTitle(layer), Text::new(""), TextFont { font_size: 120.0, ..default() }, Face::Display, TextColor(Color::NONE), n));
                }
            });
            p.spawn((EndLine(1), Text::new(""), TextFont { font_size: 22.0, ..default() }, Face::Regular, TextColor(Color::NONE), Node { max_width: Val::Px(760.0), ..default() }));
            p.spawn((EndLine(2), Text::new(""), TextFont { font_size: 18.0, ..default() }, Face::Regular, TextColor(Color::NONE), Node { margin: UiRect::top(Val::Px(22.0)), ..default() }));
            p.spawn((EndLine(3), Text::new(""), TextFont { font_size: 18.0, ..default() }, Face::Regular, TextColor(Color::NONE), Node { margin: UiRect::top(Val::Px(30.0)), ..default() }));
        });
}

fn enabled(settings: &Settings) -> bool {
    settings.footage && !std::env::args().any(|a| a == "--clean")
}

/// Grain and interference: more when he's onto you, a burst when you hit the floor.
fn overlay(
    time: Res<Time>,
    settings: Res<Settings>,
    story: Res<Story>,
    detection: Res<Detection>,
    mut glitch: ResMut<Glitch>,
    windows: Query<&Window>,
    mut q: Query<(&MaterialNode<FootageMaterial>, &mut Visibility), With<Overlay>>,
    mut mats: ResMut<Assets<FootageMaterial>>,
) {
    let dt = time.delta_secs();
    glitch.0 = (glitch.0 - dt * 2.2).max(0.0);
    let tension = if story.outcome == Outcome::Playing { (detection.seconds / DETECT_LIMIT).powi(2) * 0.1 } else { 0.0 };
    // The tape ending: static fills the screen as the end card comes up.
    let ending = if story.outcome != Outcome::Playing {
        let start = if story.tackled { 1.45 } else { 0.1 };
        let e = story.ended - start;
        if (0.0..0.5).contains(&e) { 1.0 - e / 0.5 } else { 0.0 }
    } else {
        0.0
    };
    let aspect = windows.iter().next().map(|w| w.width() / w.height().max(1.0)).unwrap_or(16.0 / 9.0);
    let on = enabled(&settings);
    for (h, mut v) in &mut q {
        *v = if on || glitch.0 > 0.0 || ending > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(m) = mats.get_mut(&h.0) {
            m.params = Vec4::new(time.elapsed_secs(), (glitch.0 + tension + ending).min(1.0), if on { 1.0 } else { 0.0 }, aspect);
        }
    }
}

/// The viewfinder display: REC blinks, the counter runs, the clock ticks.
#[allow(clippy::type_complexity)]
fn osd(
    time: Res<Time>,
    settings: Res<Settings>,
    story: Res<Story>,
    controls: Res<crate::Controls>,
    mut run: Local<f32>,
    mut root: Query<&mut Visibility, With<Osd>>,
    mut dot: Query<&mut BackgroundColor, With<RecDot>>,
    mut counter: Query<&mut Text, (With<Counter>, Without<Clock>)>,
    mut clock: Query<&mut Text, (With<Clock>, Without<Counter>)>,
) {
    if story.outcome == Outcome::Playing && story.intro_t < 0.1 {
        *run = 0.0;
    }
    if story.outcome == Outcome::Playing {
        *run += time.delta_secs();
    }
    let show = enabled(&settings) && story.outcome == Outcome::Playing && (controls.locked || std::env::args().any(|a| a == "--shots" || a == "--tackle-test"));
    for mut v in &mut root {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
    let blink = (time.elapsed_secs() * 1.1).fract() < 0.55;
    for mut c in &mut dot {
        c.0 = RED.with_alpha(if blink { 1.0 } else { 0.0 });
    }
    let s = *run as u32;
    for mut t in &mut counter {
        let v = format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60);
        if t.0 != v {
            t.0 = v;
        }
    }
    let c = 2 * 3600 + 13 * 60 + s;
    for mut t in &mut clock {
        let v = format!("AM {}:{:02}:{:02}", c / 3600, (c / 60) % 60, c % 60);
        if t.0 != v {
            t.0 = v;
        }
    }
}

/// A cheap lens: a touch of colour fringing toward the edges.
fn lens(mut commands: Commands, settings: Res<Settings>, cams: Query<(Entity, Has<ChromaticAberration>), With<WorldCamera>>) {
    let on = enabled(&settings);
    for (e, has) in &cams {
        if on && !has {
            commands.entity(e).insert(ChromaticAberration { intensity: 0.012, max_samples: 6, ..default() });
        } else if !on && has {
            commands.entity(e).remove::<ChromaticAberration>();
        }
    }
}

/// Tackled: the camera goes flying and lands on its side on the floor, the guard
/// standing over it.
#[allow(clippy::type_complexity)]
fn tackle_cam(
    time: Res<Time>,
    story: Res<Story>,
    player: Res<Player>,
    mut glitch: ResMut<Glitch>,
    guards: Query<&crate::guard::Guard>,
    mut cam: Query<&mut Transform, With<WorldCamera>>,
    mut vm: Query<&mut Visibility, With<crate::viewmodel::ViewmodelRoot>>,
    mut state: Local<Option<(Transform, f32, bool)>>,
) {
    if !story.tackled {
        *state = None;
        for mut v in &mut vm {
            if *v == Visibility::Hidden {
                *v = Visibility::Inherited;
            }
        }
        return;
    }
    let Ok(mut t) = cam.single_mut() else { return };
    let Ok(g) = guards.single() else { return };
    let (start, ref mut el, ref mut landed) = *state.get_or_insert((*t, 0.0, false));
    *el += time.delta_secs();
    let e = *el;
    // The flashlight goes too.
    // (Only the hands and torch: the UI draws through the viewmodel camera.)
    for mut v in &mut vm {
        *v = Visibility::Hidden;
    }
    let from_guard = Vec3::new(player.pos.x - g.pos.x, 0.0, player.pos.z - g.pos.z).normalize_or(Vec3::X);
    let rest = player.pos + from_guard * 0.5 + Vec3::Y * 0.11;
    let look_at = g.pos + Vec3::Y * 1.45;
    let side = from_guard.cross(Vec3::Y);
    let end_rot = Transform::from_translation(rest).looking_at(look_at + side * 0.6, Vec3::Y).rotation * Quat::from_rotation_z(1.32);

    const FALL: f32 = 0.5;
    let k = (e / FALL).clamp(0.0, 1.0);
    let drop = k * k;
    let mut pos = start.translation.lerp(rest, drop);
    // Tumbling on the way down.
    let tumble = Quat::from_rotation_x(-(k * 3.0).sin() * 0.9) * Quat::from_rotation_z(k * 2.2);
    let mut rot = start.rotation.slerp(end_rot, (k * 1.2).min(1.0)) * Quat::IDENTITY.slerp(tumble, (1.0 - k) * k * 2.0);
    if e >= FALL {
        if !*landed {
            *landed = true;
            glitch.0 = 0.55;
        }
        // Bounce and settle.
        let b = e - FALL;
        pos.y += (b * 18.0).sin().abs() * 0.05 * (-b * 7.0).exp();
        rot = end_rot * Quat::from_rotation_x((b * 23.0).sin() * 0.04 * (-b * 5.0).exp());
    }
    t.translation = pos;
    t.rotation = rot;
}

/// The end of the tape: a burst of static, then the card, glitching in, typed out.
#[allow(clippy::type_complexity)]
fn end_screen(
    time: Res<Time>,
    story: Res<Story>,
    archives: Res<crate::archives::Archives>,
    mut root: Query<(&mut Visibility, &mut BackgroundColor), With<EndRoot>>,
    mut titles: Query<(&EndTitle, &mut Text, &mut TextColor, &mut Node), Without<EndLine>>,
    mut lines: Query<(&EndLine, &mut Text, &mut TextColor), Without<EndTitle>>,
) {
    let Ok((mut v, mut bg)) = root.single_mut() else { return };
    if story.outcome == Outcome::Playing || crate::spectate::active() {
        *v = Visibility::Hidden;
        return;
    }
    let start = if story.tackled { 1.6 } else { 0.25 };
    let e = story.ended - start;
    if e < 0.0 {
        *v = Visibility::Hidden;
        return;
    }
    *v = Visibility::Inherited;
    bg.0 = Color::srgba(0.0, 0.0, 0.0, (e * 2.0).min(0.9));

    let (done, total) = (archives.photographed(), archives.total());
    let caught = matches!(story.outcome, Outcome::Caught(_));
    let why = match &story.outcome {
        Outcome::Caught(w) => w.clone(),
        _ if story.fell => "You fell seven floors down the lift shaft with every file on your phone. The police found you crawling out of it.".into(),
        _ if story.ambush.is_some() => "You didn't stop running until the building was gone behind the trees. He stopped at the treeline.".into(),
        _ => "You walked out with every file on your phone. Nobody saw a thing.".into(),
    };
    let title = if caught { "SIGNAL LOST" } else { "TAPE RECOVERED" };
    let header = if caught { "|| TAPE 03   CAMERA DAMAGED" } else { "[] TAPE 03   STOP" };
    let bar: String = (0..total).map(|i| if i < done { '#' } else { '.' }).collect();
    let mins = (story.run_time / 60.0) as u32;
    let secs = story.run_time as u32 % 60;
    let stats = format!("FILES  [{bar}]  {done}/{total}      TIME  {mins}:{secs:02}");
    let hint = "<< PRESS R TO REWIND";

    // Typewriter: characters revealed over time.
    let typed = |s: &str, from: f32, cps: f32| -> String {
        let n = (((e - from) * cps).max(0.0) as usize).min(s.chars().count());
        let mut out: String = s.chars().take(n).collect();
        if n < s.chars().count() && n > 0 {
            out.push('_');
        }
        out
    };
    let t = time.elapsed_secs();
    // The title glitches in: random letters settling into the word.
    let settle = ((e - 0.15) / 0.7).clamp(0.0, 1.0);
    let scrambled: String = title
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let seed = ((t * 30.0) as u32).wrapping_mul(2654435761).wrapping_add(i as u32 * 97);
            if c == ' ' || (i as f32 / title.len() as f32) < settle * 1.05 {
                c
            } else {
                b"#%&@$X0/\\"[(seed % 9) as usize] as char
            }
        })
        .collect();
    let shown = if e < 0.15 { String::new() } else { scrambled };
    // Jitter: big at first, then a twitch now and then.
    let twitch = if ((t * 7.0).sin() * 43758.5).fract() > 0.93 { 1.0 } else { 0.0 };
    let jit = (1.0 - settle) * 9.0 + twitch * 4.0 + 2.0;
    let accent = if caught { RED } else { Color::srgb(0.98, 0.84, 0.45) };
    for (layer, mut text, mut color, mut node) in &mut titles {
        if text.0 != shown {
            text.0 = shown.clone();
        }
        let (dx, c) = match layer.0 {
            0 => (-jit, Color::srgba(1.0, 0.1, 0.15, 0.75)),
            1 => (jit, Color::srgba(0.1, 0.9, 1.0, 0.6)),
            _ => (0.0, accent),
        };
        node.left = Val::Px(dx);
        node.top = Val::Px(if layer.0 == 0 { twitch * 2.0 } else { 0.0 });
        color.0 = c;
    }
    let blink = (t * 1.6).fract() < 0.6;
    for (l, mut text, mut color) in &mut lines {
        let (s, c) = match l.0 {
            0 => (typed(header, 0.0, 40.0), Color::srgba(0.94, 0.94, 0.9, 0.6)),
            1 => (typed(&why, 0.9, 45.0), Color::srgba(0.94, 0.94, 0.9, 0.95)),
            2 => (typed(&stats, 0.9 + why.len() as f32 / 45.0 + 0.2, 60.0), Color::srgba(0.94, 0.94, 0.9, 0.75)),
            _ => {
                let at = 0.9 + why.len() as f32 / 45.0 + 0.4 + stats.len() as f32 / 60.0;
                (if e > at { hint.to_string() } else { String::new() }, accent.with_alpha(if blink { 0.95 } else { 0.25 }))
            }
        };
        if text.0 != s {
            text.0 = s;
        }
        color.0 = c;
    }
}

/// `--tackle-test`: stand in a ward, have the guard take you down, screenshot
/// the fall and the end card into `shots/tackle_N.png`, then quit.
fn tackle_test(
    mut commands: Commands,
    time: Res<Time>,
    mut player: ResMut<Player>,
    mut story: ResMut<Story>,
    mut guards: Query<&mut crate::guard::Guard>,
    mut taken: Local<usize>,
    mut frames: Local<u32>,
    mut since: Local<f32>,
    mut exit: EventWriter<AppExit>,
) {
    *frames += 1;
    if *frames < 300 {
        story.intro_done = true;
        story.intro_t = 10.0;
        player.pos = Vec3::new(-30.0, 4.95, 5.0);
        player.yaw = std::f32::consts::FRAC_PI_2;
        return;
    }
    *since += time.delta_secs();
    let t = *since;
    if story.outcome == Outcome::Playing {
        if let Ok(mut g) = guards.single_mut() {
            g.pos = player.pos + Vec3::new(-1.0, 0.0, 0.0);
        }
        story.outcome = Outcome::Caught("He came out of the dark and put you on the floor.".into());
        story.tackled = true;
    }
    let marks = [0.15, 0.4, 0.75, 1.1, 1.4, 4.5];
    if *taken < marks.len() && t > marks[*taken] {
        std::fs::create_dir_all("shots").ok();
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(format!("shots/tackle_{}.png", *taken)));
        *taken += 1;
    }
    if t > 5.5 {
        exit.write(AppExit::Success);
    }
}

/// `--ambush-test`: all files done, step out of a floor-1 room, screenshot the
/// guard's reveal, sprint east down the corridor, then stop: log the gap and
/// whether he catches you. Saves `shots/ambush_N.png`.
#[allow(clippy::too_many_arguments)]
fn ambush_test(
    mut commands: Commands,
    time: Res<Time>,
    mut player: ResMut<Player>,
    mut story: ResMut<Story>,
    mut archives: ResMut<crate::archives::Archives>,
    guards: Query<&crate::guard::Guard>,
    mut frames: Local<u32>,
    mut since: Local<f32>,
    mut taken: Local<usize>,
    mut exit: EventWriter<AppExit>,
) {
    *frames += 1;
    let y = crate::maps::extension::LEVEL;
    if *frames < 300 {
        story.intro_done = true;
        story.intro_t = 10.0;
        story.been_inside = true;
        player.pos = Vec3::new(-42.0, y, -4.0);
        player.yaw = 0.0;
        return;
    }
    for c in archives.cabinets.iter_mut() {
        c.state = crate::archives::FileState::Photographed;
    }
    let dt = time.delta_secs();
    *since += dt;
    let t = *since;
    if t < 0.5 {
        // Photographing the last file, in the room.
        player.pos = Vec3::new(-42.0, y, -4.0);
        return;
    }
    if t < 1.5 {
        // Out through the door into the corridor, looking west.
        player.pos = Vec3::new(-42.0, y, -0.2);
        player.yaw = std::f32::consts::FRAC_PI_2;
    } else if t < 5.5 {
        // Sprint east.
        player.pos.x += 6.8 * dt;
        player.yaw = -std::f32::consts::FRAC_PI_2;
    }
    let marks = [0.6, 1.0, 2.5];
    if *taken < marks.len() && t > marks[*taken] {
        std::fs::create_dir_all("shots").ok();
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(format!("shots/ambush_{}.png", *taken)));
        *taken += 1;
    }
    if (t * 4.0).floor() != ((t - dt) * 4.0).floor() {
        if let Ok(g) = guards.single() {
            info!("ambush t={t:.2} ambush={:?} gap={:.2} guard={:.1?} mode={:?} outcome={:?}", story.ambush.map(|a| (a * 100.0).round() / 100.0), g.pos.distance(player.pos), g.pos, g.mode, story.outcome);
        }
    }
    if t > 9.0 {
        exit.write(AppExit::Success);
    }
}
