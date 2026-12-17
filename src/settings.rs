//! Settings: display mode, vsync, motion blur, depth of field, field of view, mouse
//! sensitivity and volumes. Changed from the pause menu, saved to
//! %APPDATA%\StAgnes\settings.txt. Also the pause menu's buttons, and restarting a
//! run in place (the world is rebuilt; the window and the music carry on).

use bevy::audio::{AudioSink, GlobalVolume, Volume};
use bevy::core_pipeline::dof::{DepthOfField, DepthOfFieldMode};
use bevy::core_pipeline::motion_blur::MotionBlur;
use bevy::prelude::*;
use bevy::render::camera::Projection;
use bevy::window::{CursorGrabMode, MonitorSelection, PresentMode, PrimaryWindow, WindowMode};

use crate::hud::{Face, DIM, TEXT};
use crate::player::WorldCamera;
use crate::Controls;

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Settings::load())
            .init_resource::<Menu>()
            .add_systems(Startup, build_ui)
            .add_systems(Update, (buttons, keys, apply, graphics, show).chain().before(crate::cursor_lock))
            .add_systems(Update, restart_in_place.run_if(|m: Res<Menu>| m.restart))
            .add_systems(Update, settings_shot.run_if(|| std::env::args().any(|a| a == "--settings-shot")))
            .add_systems(Update, restart_test.run_if(|| std::env::args().any(|a| a == "--restart-test")));
    }
}

const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.9);
const BLUR: [&str; 4] = ["Off", "Low", "Medium", "High"];
const QUALITY: [&str; 4] = ["Low", "Medium", "High", "Ultra"];

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    pub fullscreen: bool,
    pub vsync: bool,
    /// 0 off .. 3 high.
    pub motion_blur: u8,
    pub depth_of_field: bool,
    pub fov: f32,
    pub sensitivity: f32,
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    /// Other players' voices (nearby and on the radio).
    pub voice: f32,
    /// 0 low .. 3 ultra: shadows, ambient occlusion, reflections, volumetric fog.
    pub graphics: u8,
    /// Counter-Strike camera (bob, roll, landing) or the original camcorder one.
    pub cs_camera: bool,
    /// The camcorder look: grain, scanlines, the viewfinder display.
    pub footage: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { fullscreen: true, vsync: true, motion_blur: 2, depth_of_field: true, fov: 75.0, sensitivity: 0.0022, master: 1.0, music: 0.5, effects: 1.0, voice: 1.0, graphics: 3, cs_camera: true, footage: true }
    }
}

impl Settings {
    fn path() -> Option<std::path::PathBuf> {
        std::env::var_os("APPDATA").map(|d| std::path::Path::new(&d).join("StAgnes").join("settings.txt"))
    }

    pub fn load() -> Self {
        let mut s = Settings::default();
        let Some(text) = Self::path().and_then(|p| std::fs::read_to_string(p).ok()) else { return s };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let f = v.parse::<f32>().ok();
            let b = v == "true";
            match k {
                "fullscreen" => s.fullscreen = b,
                "vsync" => s.vsync = b,
                "motion_blur" => s.motion_blur = v.parse().unwrap_or(s.motion_blur).min(3),
                "depth_of_field" => s.depth_of_field = b,
                "fov" => s.fov = f.unwrap_or(s.fov).clamp(60.0, 100.0),
                "sensitivity" => s.sensitivity = f.unwrap_or(s.sensitivity).clamp(0.0003, 0.01),
                "master" => s.master = f.unwrap_or(s.master).clamp(0.0, 1.0),
                "music" => s.music = f.unwrap_or(s.music).clamp(0.0, 1.0),
                "effects" => s.effects = f.unwrap_or(s.effects).clamp(0.0, 1.0),
                "footage" => s.footage = b,
                "voice" => s.voice = f.unwrap_or(s.voice).clamp(0.0, 1.0),
                "cs_camera" => s.cs_camera = b,
                "graphics" => s.graphics = v.parse().unwrap_or(s.graphics).min(3),
                _ => {}
            }
        }
        s
    }

    fn save(&self) {
        let Some(p) = Self::path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "fullscreen={}\nvsync={}\nmotion_blur={}\ndepth_of_field={}\nfov={}\nsensitivity={}\nmaster={}\nmusic={}\neffects={}\nfootage={}\nvoice={}\ngraphics={}\ncs_camera={}\n",
            self.fullscreen, self.vsync, self.motion_blur, self.depth_of_field, self.fov, self.sensitivity, self.master, self.music, self.effects, self.footage, self.voice, self.graphics, self.cs_camera
        );
        let _ = std::fs::write(p, text);
    }

    pub fn window_mode(&self) -> WindowMode {
        if self.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        }
    }

    pub fn present_mode(&self) -> PresentMode {
        if self.vsync && !std::env::args().any(|a| a == "--fps") {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        }
    }
}

/// What the pause menu is showing, and whether a restart was asked for.
#[derive(Resource, Default)]
pub struct Menu {
    pub settings_open: bool,
    pub restart: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Row {
    Display,
    Vsync,
    MotionBlur,
    DepthOfField,
    Fov,
    Sensitivity,
    Master,
    Music,
    Effects,
    Footage,
    Voice,
    Graphics,
    Camera,
}

const ROWS: [(Row, &str); 13] = [
    (Row::Footage, "Camcorder effects"),
    (Row::Camera, "Camera style"),
    (Row::Graphics, "Graphics quality"),
    (Row::Display, "Display"),
    (Row::Vsync, "VSync"),
    (Row::MotionBlur, "Motion blur"),
    (Row::DepthOfField, "Depth of field"),
    (Row::Fov, "Field of view"),
    (Row::Sensitivity, "Mouse sensitivity"),
    (Row::Master, "Master volume"),
    (Row::Music, "Music volume"),
    (Row::Effects, "Effects volume"),
    (Row::Voice, "Voice chat volume"),
];

#[derive(Component, Clone, Copy)]
enum Click {
    Adjust(Row, i32),
    OpenSettings,
    Back,
    Resume,
    Restart,
    Quit,
}

#[derive(Component)]
struct ValueText(Row);

#[derive(Component)]
struct SettingsPanel;

/// The buttons on the pause screen (Resume, Settings, Restart, Quit).
#[derive(Component)]
pub struct PauseButtons;

fn value_of(s: &Settings, r: Row) -> String {
    let pct = |v: f32| format!("{:.0}%", v * 100.0);
    match r {
        Row::Display => if s.fullscreen { "Fullscreen" } else { "Windowed" }.into(),
        Row::Vsync => if s.vsync { "On" } else { "Off" }.into(),
        Row::MotionBlur => BLUR[s.motion_blur as usize].into(),
        Row::DepthOfField => if s.depth_of_field { "On" } else { "Off" }.into(),
        Row::Fov => format!("{:.0}°", s.fov),
        Row::Sensitivity => format!("{:.1}", s.sensitivity / 0.0022 * 5.0),
        Row::Master => pct(s.master),
        Row::Music => pct(s.music),
        Row::Effects => pct(s.effects),
        Row::Footage => if s.footage { "On" } else { "Off" }.into(),
        Row::Voice => pct(s.voice),
        Row::Graphics => QUALITY[s.graphics as usize].into(),
        Row::Camera => if s.cs_camera { "CS" } else { "Camcorder" }.into(),
    }
}

fn adjust(s: &mut Settings, r: Row, d: i32) {
    let df = d as f32;
    let step = |v: f32, by: f32| ((v + by * df) * 100.0).round() / 100.0;
    match r {
        Row::Display => s.fullscreen = !s.fullscreen,
        Row::Vsync => s.vsync = !s.vsync,
        Row::MotionBlur => s.motion_blur = (s.motion_blur as i32 + d).rem_euclid(4) as u8,
        Row::DepthOfField => s.depth_of_field = !s.depth_of_field,
        Row::Fov => s.fov = (s.fov + 5.0 * df).clamp(60.0, 100.0),
        Row::Sensitivity => s.sensitivity = (s.sensitivity * if d > 0 { 1.0 / 0.88 } else { 0.88 }).clamp(0.0003, 0.01),
        Row::Master => s.master = step(s.master, 0.1).clamp(0.0, 1.0),
        Row::Music => s.music = step(s.music, 0.1).clamp(0.0, 1.0),
        Row::Effects => s.effects = step(s.effects, 0.1).clamp(0.0, 1.0),
        Row::Footage => s.footage = !s.footage,
        Row::Voice => s.voice = step(s.voice, 0.1).clamp(0.0, 1.0),
        Row::Camera => s.cs_camera = !s.cs_camera,
        Row::Graphics => s.graphics = (s.graphics as i32 + d).clamp(0, 3) as u8,
    }
}

fn button(p: &mut ChildSpawnerCommands, label: &str, click: Click, size: f32, width: f32) {
    p.spawn((
        Button,
        click,
        Node { width: Val::Px(width), height: Val::Px(size * 2.1), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06)),
        BorderRadius::all(Val::Px(3.0)),
    ))
    .with_children(|b| {
        b.spawn((Text::new(label), TextFont { font_size: size, ..default() }, Face::Semibold, TextColor(TEXT)));
    });
}

fn build_ui(mut commands: Commands, existing: Query<(), With<SettingsPanel>>) {
    if !existing.is_empty() {
        return;
    }
    // Buttons on the pause screen, bottom left.
    commands
        .spawn((
            PauseButtons,
            Node { position_type: PositionType::Absolute, left: Val::Percent(9.0), bottom: Val::Percent(9.0), column_gap: Val::Px(10.0), ..default() },
            GlobalZIndex(20),
        ))
        .with_children(|p| {
            button(p, "Resume", Click::Resume, 16.0, 130.0);
            button(p, "Settings", Click::OpenSettings, 16.0, 130.0);
            button(p, "Restart", Click::Restart, 16.0, 130.0);
            button(p, "Quit", Click::Quit, 16.0, 130.0);
        });

    // The settings panel.
    commands
        .spawn((
            SettingsPanel,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Percent(9.0)),
                row_gap: Val::Px(8.0),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.02, 0.86)),
            GlobalZIndex(21),
        ))
        .with_children(|p| {
            p.spawn((Text::new("SETTINGS"), TextFont { font_size: 40.0, ..default() }, Face::Display, TextColor(TEXT)));
            p.spawn((Node { width: Val::Px(40.0), height: Val::Px(2.0), margin: UiRect::bottom(Val::Px(18.0)), ..default() }, BackgroundColor(ACCENT)));
            for (row, label) in ROWS {
                p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), ..default() }).with_children(|r| {
                    r.spawn((Text::new(label), TextFont { font_size: 16.0, ..default() }, TextColor(DIM), Node { width: Val::Px(190.0), ..default() }));
                    button(r, "<", Click::Adjust(row, -1), 15.0, 34.0);
                    r.spawn((
                        ValueText(row),
                        Text::new(""),
                        TextFont { font_size: 16.0, ..default() },
                        Face::Semibold,
                        TextColor(TEXT),
                        TextLayout::new_with_justify(JustifyText::Center),
                        Node { width: Val::Px(130.0), justify_content: JustifyContent::Center, ..default() },
                    ));
                    button(r, ">", Click::Adjust(row, 1), 15.0, 34.0);
                });
            }
            p.spawn(Node { margin: UiRect::top(Val::Px(22.0)), ..default() }).with_children(|r| {
                button(r, "Back", Click::Back, 16.0, 130.0);
            });
        });
}

#[allow(clippy::type_complexity)]
fn buttons(
    mut q: Query<(&Interaction, &Click, &mut BackgroundColor), (Changed<Interaction>, With<Button>)>,
    mut settings: ResMut<Settings>,
    mut menu: ResMut<Menu>,
    mut controls: ResMut<Controls>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut exit: EventWriter<AppExit>,
) {
    for (i, click, mut bg) in &mut q {
        bg.0 = match i {
            Interaction::Pressed => Color::srgba(0.93, 0.78, 0.5, 0.35),
            Interaction::Hovered => Color::srgba(1.0, 1.0, 1.0, 0.14),
            Interaction::None => Color::srgba(1.0, 1.0, 1.0, 0.06),
        };
        if *i != Interaction::Pressed {
            continue;
        }
        match *click {
            Click::Adjust(row, d) => adjust(&mut settings, row, d),
            Click::OpenSettings => menu.settings_open = true,
            Click::Back => menu.settings_open = false,
            Click::Quit => {
                exit.write(AppExit::Success);
            }
            Click::Restart => menu.restart = true,
            Click::Resume => {
                if let Ok(mut w) = windows.single_mut() {
                    w.cursor_options.grab_mode = CursorGrabMode::Locked;
                    w.cursor_options.visible = false;
                    controls.locked = true;
                }
            }
        }
    }
}

/// Keyboard: Esc backs out of the settings panel; [ and ] still change sensitivity.
fn keys(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>, mut menu: ResMut<Menu>, controls: Res<Controls>) {
    if menu.settings_open && !controls.locked && keys.just_pressed(KeyCode::Escape) {
        menu.settings_open = false;
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        adjust(&mut settings, Row::Sensitivity, -1);
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        adjust(&mut settings, Row::Sensitivity, 1);
    }
}

/// Pushes the settings into the window, camera, controls and audio.
#[allow(clippy::too_many_arguments)]
fn apply(
    mut commands: Commands,
    settings: Res<Settings>,
    mut controls: ResMut<Controls>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut cams: Query<(Entity, &mut Projection, Has<DepthOfField>, Has<MotionBlur>), With<WorldCamera>>,
    mut global: ResMut<GlobalVolume>,
    mut music: Query<&mut AudioSink, With<crate::audio::Ambience>>,
    mut last: Local<Option<Settings>>,
    new_cam: Query<(), Added<WorldCamera>>,
) {
    if std::env::args().any(|a| a == "--shots" || a == "--restart-test" || a == "--tackle-test" || a == "--ambush-test") {
        return;
    }
    // (The music volume itself is set every frame in audio.rs, under the chase track.)
    let _ = &mut music;
    if last.as_ref() == Some(&*settings) && new_cam.is_empty() {
        return;
    }
    if last.is_some() {
        settings.save();
    }
    *last = Some(settings.clone());

    controls.sensitivity = settings.sensitivity;
    global.volume = Volume::Linear(settings.master);
    if let Ok(mut w) = windows.single_mut() {
        if w.mode != settings.window_mode() {
            w.mode = settings.window_mode();
        }
        if w.present_mode != settings.present_mode() {
            w.present_mode = settings.present_mode();
        }
    }
    for (e, mut proj, has_dof, has_blur) in &mut cams {
        if let Projection::Perspective(p) = &mut *proj {
            p.fov = settings.fov.to_radians();
        }
        if settings.depth_of_field && !has_dof {
            commands.entity(e).insert(DepthOfField {
                mode: DepthOfFieldMode::Bokeh,
                focal_distance: 10.0,
                sensor_height: 0.07,
                aperture_f_stops: 2.0,
                max_circle_of_confusion_diameter: 48.0,
                ..default()
            });
        } else if !settings.depth_of_field && has_dof {
            commands.entity(e).remove::<DepthOfField>();
        }
        // Per-pixel motion-vector blur, like RSMB: camera turns and moving things smear.
        match settings.motion_blur {
            0 if has_blur => {
                commands.entity(e).remove::<MotionBlur>();
            }
            0 => {}
            n => {
                let (shutter_angle, samples) = [(0.0, 0), (0.25, 2), (0.5, 3), (1.0, 4)][n as usize];
                commands.entity(e).insert(MotionBlur { shutter_angle, samples });
            }
        }
    }
}

/// Shows the settings panel and the pause buttons when they belong on screen.
fn show(
    menu: Res<Menu>,
    controls: Res<Controls>,
    settings: Res<Settings>,
    mut panel: Query<&mut Node, (With<SettingsPanel>, Without<PauseButtons>)>,
    mut pause_buttons: Query<&mut Node, (With<PauseButtons>, Without<SettingsPanel>)>,
    mut values: Query<(&ValueText, &mut Text)>,
    title: Res<crate::title::Title>,
    mods: Res<crate::mods::Mods>,
) {
    let paused = !controls.locked && !controls.frozen && !title.on && !mods.open;
    let shots = std::env::args().any(|a| a == "--shots");
    for mut n in &mut panel {
        n.display = if menu.settings_open && !controls.locked && !shots { Display::Flex } else { Display::None };
    }
    for mut n in &mut pause_buttons {
        n.display = if paused && !menu.settings_open && !shots { Display::Flex } else { Display::None };
    }
    if settings.is_changed() || menu.is_changed() {
        for (v, mut t) in &mut values {
            t.0 = value_of(&settings, v.0);
        }
    }
}

/// True while the pointer is over any menu button: clicks there don't start the game.
pub fn over_button(q: &Query<&Interaction, With<Button>>) -> bool {
    q.iter().any(|i| *i != Interaction::None)
}

/// --restart-test: restart twice and report, to check nothing piles up.
fn restart_test(mut commands: Commands, time: Res<Time>, mut menu: ResMut<Menu>, mut n: Local<u32>, all: Query<()>, guards: Query<(), With<crate::guard::Guard>>, cams: Query<(), With<WorldCamera>>, music: Query<(), With<crate::audio::Ambience>>) {
    let t = time.elapsed_secs();
    let due = [6.0, 12.0, 16.0];
    if *n < 3 && t > due[*n as usize] {
        info!("restart-test {}: {} entities, {} guards, {} cameras, {} music", *n, all.iter().count(), guards.iter().count(), cams.iter().count(), music.iter().count());
        if *n < 2 {
            menu.restart = true;
        }
        if *n >= 1 {
            menu.settings_open = *n == 2;
            let path = format!("shots/restart{}.png", *n);
            commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(path));
        }
        *n += 1;
    }
}

/// A fresh run without closing the game: everything in the world is cleared, the
/// state reset and the world built again. The window, the settings and the ambient
/// track are left alone.
fn restart_in_place(world: &mut World) {
    world.resource_mut::<Menu>().restart = false;
    world.resource_mut::<Menu>().settings_open = false;

    let doomed: Vec<Entity> = world
        .query_filtered::<Entity, (Or<(With<Transform>, With<Node>, With<Camera>, With<AudioPlayer>)>, Without<crate::audio::Ambience>, Without<ChildOf>)>()
        .iter(world)
        .collect();
    for e in doomed {
        if let Ok(em) = world.get_entity_mut(e) {
            em.despawn();
        }
    }

    macro_rules! reset {
        ($($t:ty),*) => {$(
            world.remove_resource::<$t>();
            world.init_resource::<$t>();
        )*};
    }
    reset!(
        crate::player::Player,
        crate::story::Story,
        crate::story::Windows,
        crate::story::Detection,
        crate::story::StoryProps,
        crate::story::RoomList,
        crate::story::Subtitles,
        crate::archives::Archives,
        crate::interact::InteractState,
        crate::items::Inventory,
        crate::world::Colliders
    );
    world.remove_resource::<crate::world::Ladders>();
    world.remove_resource::<crate::story::Elevator>();
    world.remove_resource::<crate::guard::NavGraph>();
    world.remove_resource::<crate::security::Security>();
    world.remove_resource::<crate::security::Vents>();
    world.remove_resource::<crate::antitile::WallSwap>();
    {
        let mut c = world.resource_mut::<Controls>();
        c.frozen = false;
        c.walk_only = false;
    }
    {
        // No second opening scene: straight back in at the start, out of a dip to black.
        let mut s = world.resource_mut::<crate::story::Story>();
        s.intro_done = true;
        s.intro_t = 10.0;
        s.fade = 0.8;
    }
    world.run_schedule(PreStartup);
    world.run_schedule(Startup);
    world.run_schedule(PostStartup);
    let mut s = world.resource_mut::<crate::story::Story>();
    s.intro_done = true;
    s.intro_t = 10.0;
    s.fade = 0.8;
}

/// Graphics quality: the expensive parts of the picture, scaled down a step at a time.
/// Ultra is the full look; each step down trades some of it for frame rate.
#[allow(clippy::type_complexity)]
fn graphics(
    mut commands: Commands,
    settings: Res<Settings>,
    mut shadow_map: Option<ResMut<bevy::pbr::DirectionalLightShadowMap>>,
    mut cams: Query<(Entity, Option<&mut bevy::pbr::VolumetricFog>), With<WorldCamera>>,
    suns: Query<Entity, With<DirectionalLight>>,
    new: Query<(), Or<(Added<WorldCamera>, Added<DirectionalLight>)>>,
    mut last: Local<Option<u8>>,
) {
    if std::env::args().any(|a| a == "--shots") {
        return;
    }
    let q = settings.graphics;
    if *last == Some(q) && new.is_empty() {
        return;
    }
    *last = Some(q);
    use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel as Ao, ScreenSpaceReflections};
    let (map, cascades, far, ao, ssr, fog) = match q {
        0 => (1024, 2, 40.0, None, false, 24),
        1 => (2048, 3, 60.0, Some(Ao::Low), false, 40),
        2 => (4096, 4, 90.0, Some(Ao::Medium), true, 64),
        _ => (4096, 4, 90.0, Some(Ao::High), true, 80),
    };
    if let Some(m) = shadow_map.as_mut() {
        if m.size != map {
            m.size = map;
        }
    }
    for e in &suns {
        commands.entity(e).insert(bevy::pbr::CascadeShadowConfigBuilder { num_cascades: cascades, minimum_distance: 0.1, first_cascade_far_bound: 6.0, maximum_distance: far, overlap_proportion: 0.25 }.build());
    }
    let ssr = ssr && !std::env::args().any(|a| a == "--no-ssr");
    for (e, fog_c) in &mut cams {
        match ao {
            Some(quality_level) => {
                commands.entity(e).insert(ScreenSpaceAmbientOcclusion { quality_level, constant_object_thickness: 0.4 });
            }
            None => {
                commands.entity(e).remove::<ScreenSpaceAmbientOcclusion>();
            }
        }
        if ssr {
            commands.entity(e).insert(ScreenSpaceReflections { perceptual_roughness_threshold: 0.25, thickness: 0.25, linear_steps: 24, linear_march_exponent: 1.0, bisection_steps: 4, use_secant: true });
        } else {
            commands.entity(e).remove::<ScreenSpaceReflections>();
        }
        if let Some(mut f) = fog_c {
            f.step_count = fog;
        }
    }
    info!("graphics: {}", QUALITY[q as usize]);
}

/// --settings-shot: the settings page, saved to shots/settings.png.
fn settings_shot(mut commands: Commands, time: Res<Time>, mut menu: ResMut<Menu>, mut controls: ResMut<Controls>, mut story: ResMut<crate::story::Story>, mut n: Local<u32>, mut exit: EventWriter<AppExit>) {
    let t = time.elapsed_secs();
    story.intro_done = true;
    if t > 6.0 {
        controls.locked = false;
        menu.settings_open = true;
    }
    if t > 8.0 && *n == 0 {
        *n = 1;
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk("shots/settings.png"));
    }
    if t > 9.5 {
        exit.write(AppExit::Success);
    }
}
