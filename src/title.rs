//! The title screen: a summer afternoon, the camera drifting slowly round the
//! hospital from up in the treetops. Click to play and it's night, and you're
//! arriving.

use bevy::prelude::*;
use bevy::pbr::DistanceFog;
use bevy::render::camera::Exposure;
use bevy::transform::TransformSystem;

use crate::player::WorldCamera;
use crate::sky::SkyMaterial;
use crate::viewmodel::VmCamera;

pub struct TitlePlugin;

impl Plugin for TitlePlugin {
    fn build(&self, app: &mut App) {
        // Tests and the screenshot tour go straight to the game.
        let on = !std::env::args().skip(1).any(|a| a.starts_with("--") && a != "--fps" && a != "--no-ssr" && a != "--title-shot");
        app.insert_resource(Title { on, night: None, t: 0.0 })
            .add_systems(PostUpdate, title.before(TransformSystem::TransformPropagate).run_if(resource_equals(crate::world::MapChoice::Abandoned)))
            .add_systems(Update, menu.run_if(resource_equals(crate::world::MapChoice::Abandoned)))
            .add_systems(Update, shot.run_if(|| std::env::args().any(|a| a == "--title-shot")));
    }
}

#[derive(Resource)]
pub struct Title {
    pub on: bool,
    /// The night settings, put back when you click play.
    night: Option<Night>,
    t: f32,
}

struct Night {
    sun: (f32, Color),
    ambient: (f32, Color),
    fog: Option<DistanceFog>,
    ev: f32,
}

#[allow(clippy::too_many_arguments)]
fn title(
    time: Res<Time>,
    mut title: ResMut<Title>,
    controls: Res<crate::Controls>,
    mut cam: Query<(&mut Transform, Option<&mut DistanceFog>, Option<&mut Exposure>), With<WorldCamera>>,
    mut vm: Query<&mut bevy::render::view::RenderLayers, (With<VmCamera>, Without<WorldCamera>)>,
    mut sun: Query<&mut DirectionalLight>,
    mut ambient: ResMut<AmbientLight>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut ui: Query<(&mut Visibility, Has<crate::hud::PauseScreen>), (With<Node>, Without<ChildOf>, Without<GlobalZIndex>)>,
    mut pause_bg: Query<(&mut BackgroundColor, &mut Node), With<crate::hud::PauseScreen>>,
) {
    if !title.on {
        return;
    }
    let Ok((mut t, fog, exposure)) = cam.single_mut() else { return };
    let Some(mut light) = sun.iter_mut().max_by(|a, b| a.illuminance.total_cmp(&b.illuminance)) else { return };

    if title.night.is_none() {
        title.night = Some(Night {
            sun: (light.illuminance, light.color),
            ambient: (ambient.brightness, ambient.color),
            fog: fog.as_deref().cloned(),
            ev: exposure.as_deref().map(|e| e.ev100).unwrap_or(9.7),
        });
    }

    if controls.locked && !std::env::args().any(|a| a == "--title-shot") {
        // Play: back to the night, and to the player's own eyes.
        title.on = false;
        let n = title.night.take().unwrap();
        light.illuminance = n.sun.0;
        light.color = n.sun.1;
        ambient.brightness = n.ambient.0;
        ambient.color = n.ambient.1;
        if let (Some(mut f), Some(nf)) = (fog, n.fog) {
            *f = nf;
        }
        if let Some(mut e) = exposure {
            e.ev100 = n.ev;
        }
        for (_, m) in skies.iter_mut() {
            m.params.wind.w = 0.0;
        }
        for mut l in &mut vm {
            *l = bevy::render::view::RenderLayers::layer(crate::viewmodel::VM_LAYER);
        }
        for (mut v, _) in &mut ui {
            *v = Visibility::Inherited;
        }
        for (mut bg, _) in &mut pause_bg {
            bg.0 = Color::srgba(0.02, 0.02, 0.02, 0.72);
        }
        return;
    }

    // Daylight.
    light.illuminance = 22_000.0;
    light.color = Color::srgb(1.0, 0.95, 0.86);
    ambient.brightness = 900.0;
    ambient.color = Color::srgb(0.75, 0.85, 1.0);
    if let Some(mut f) = fog {
        f.color = Color::srgba(0.62, 0.7, 0.78, 1.0);
        f.falloff = bevy::pbr::FogFalloff::Exponential { density: 0.0016 };
    }
    if let Some(mut e) = exposure {
        e.ev100 = 13.4;
    }
    for (_, m) in skies.iter_mut() {
        m.params.wind.w = 1.0;
    }
    // The torch camera still draws the menu text; it just shows nothing of the torch.
    for mut l in &mut vm {
        *l = bevy::render::view::RenderLayers::layer(7);
    }
    // Only the title over it: no HUD, and just a soft shade behind the words.
    for (mut v, is_title) in &mut ui {
        let _ = is_title;
        *v = Visibility::Hidden;
    }
    // The pause menu's buttons have no place on the title.
    for (mut bg, mut n) in &mut pause_bg {
        bg.0 = Color::srgba(0.0, 0.0, 0.0, 0.18);
        n.display = Display::None;
    }

    // Slowly round the building, up at the height of the treetops.
    title.t += time.delta_secs();
    let a = 2.2 + title.t * 0.035;
    let centre = Vec3::new(-20.0, 13.0, 0.0);
    let eye = centre + Vec3::new(a.cos() * 62.0, 12.0 + (title.t * 0.2).sin() * 0.6, a.sin() * 44.0);
    *t = Transform::from_translation(eye).looking_at(centre, Vec3::Y);
    if title.t > 44.0 && std::env::args().any(|a| a == "--title-shot") {
        // The front, from the car park.
        *t = Transform::from_xyz(16.0, 2.2, -34.0).looking_at(Vec3::new(-2.0, 7.0, -8.0), Vec3::Y);
    }
    if title.t > 53.0 && std::env::args().any(|a| a == "--title-shot") {
        *t = Transform::from_xyz(-2.0, 1.8, -27.0).looking_at(Vec3::new(2.0, 2.0, -12.0), Vec3::Y);
    }
}

/// `--title-shot`: screenshots of the title at two points round its circle, then exits.
fn shot(time: Res<Time>, mut commands: Commands, mut n: Local<u32>, mut exit: EventWriter<AppExit>) {
    let t = time.elapsed_secs();
    for (i, at) in [12.0f32, 40.0, 50.0, 58.0].into_iter().enumerate() {
        if *n == i as u32 && t > at {
            *n += 1;
            commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(format!("shots/title{i}.png")));
        }
    }
    if t > 60.0 {
        exit.write(AppExit::Success);
    }
}

// ---- the menu: name, play alone / host / join ------------------------------------------

#[derive(Component)]
pub(crate) struct MenuRoot;

#[derive(Component, Clone, Copy, PartialEq)]
enum MenuButton {
    Name,
    Ip,
    Alone,
    Host,
    Join,
    Quit,
}

#[derive(Component)]
struct FieldText(MenuButton);

#[derive(Component)]
struct StatusText;

#[derive(Default)]
struct Form {
    name: String,
    ip: String,
    focus: Option<MenuButton>,
    joining: Option<f32>,
}

fn name_file() -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("name.txt"))).unwrap_or_else(|| "name.txt".into())
}


#[allow(clippy::too_many_arguments)]
fn menu(
    mut commands: Commands,
    time: Res<Time>,
    title: Res<Title>,
    mut form: Local<Option<Form>>,
    mut keys: EventReader<bevy::input::keyboard::KeyboardInput>,
    held: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&Interaction, &MenuButton), Changed<Interaction>>,
    mut fields: Query<(&FieldText, &mut Text), Without<StatusText>>,
    mut status: Query<&mut Text, (With<StatusText>, Without<FieldText>)>,
    mut boxes: Query<(&MenuButton, &mut BorderColor)>,
    root: Query<Entity, With<MenuRoot>>,
    mut net: ResMut<crate::net::Net>,
    mut controls: ResMut<crate::Controls>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut exit: EventWriter<AppExit>,
) {
    if !title.on {
        for e in &root {
            commands.entity(e).despawn();
        }
        return;
    }
    let f = form.get_or_insert_with(|| Form { name: std::fs::read_to_string(name_file()).ok().map(|s| s.trim().chars().take(16).collect()).filter(|s: &String| !s.is_empty()).unwrap_or_else(|| "Player".into()), ..default() });
    if root.is_empty() {
        spawn_menu(&mut commands, f);
        return;
    }

    // Typing into the focused box.
    for k in keys.read() {
        if !k.state.is_pressed() {
            continue;
        }
        let Some(which) = f.focus else { continue };
        let s = if which == MenuButton::Name { &mut f.name } else { &mut f.ip };
        let max = if which == MenuButton::Name { 16 } else { 40 };
        // Paste: Ctrl+V or Shift+Insert. Spaces and line breaks round a copied code go.
        let ctrl = held.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
        let shift = held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        if (ctrl && k.key_code == KeyCode::KeyV) || (shift && k.key_code == KeyCode::Insert) {
            if let Some(clip) = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()) {
                for ch in clip.trim().chars().filter(|ch| !ch.is_control()) {
                    if s.chars().count() < max {
                        s.push(ch);
                    }
                }
            }
            continue;
        }
        // Ctrl+Backspace clears the box.
        if ctrl && k.key_code == KeyCode::Backspace {
            s.clear();
            continue;
        }
        if ctrl {
            continue;
        }
        match &k.logical_key {
            bevy::input::keyboard::Key::Backspace => {
                s.pop();
            }
            bevy::input::keyboard::Key::Character(c) => {
                for ch in c.chars().filter(|ch| !ch.is_control()) {
                    if s.chars().count() < max {
                        s.push(ch);
                    }
                }
            }
            bevy::input::keyboard::Key::Tab => f.focus = Some(if which == MenuButton::Name { MenuButton::Ip } else { MenuButton::Name }),
            _ => {}
        }
    }
    let blink = (time.elapsed_secs() * 2.0).fract() < 0.5;
    for (ft, mut t) in &mut fields {
        let v = if ft.0 == MenuButton::Name { &f.name } else { &f.ip };
        let cursor = if f.focus == Some(ft.0) && blink { "_" } else { " " };
        let shown = if v.is_empty() && f.focus != Some(ft.0) && ft.0 == MenuButton::Ip { "type the game code".to_string() } else { format!("{v}{cursor}") };
        if t.0 != shown {
            t.0 = shown;
        }
    }
    for (b, mut c) in &mut boxes {
        if matches!(b, MenuButton::Name | MenuButton::Ip) {
            c.0 = if f.focus == Some(*b) { Color::srgb(0.95, 0.85, 0.6) } else { Color::srgba(1.0, 1.0, 1.0, 0.35) };
        }
    }

    let mut say = |s: String, status: &mut Query<&mut Text, (With<StatusText>, Without<FieldText>)>| {
        if let Ok(mut t) = status.single_mut() {
            t.0 = s;
        }
    };
    let mut go = false;
    for (i, b) in &buttons {
        if *i != Interaction::Pressed {
            continue;
        }
        let name = if f.name.trim().is_empty() { "Player".to_string() } else { f.name.trim().to_string() };
        match b {
            MenuButton::Name | MenuButton::Ip => f.focus = Some(*b),
            MenuButton::Alone => go = true,
            MenuButton::Quit => {
                exit.write(AppExit::Success);
            }
            MenuButton::Host => match net.host(&name) {
                Ok(_) => go = true,
                Err(e) => say(e, &mut status),
            },
            MenuButton::Join => {
                if f.ip.trim().is_empty() {
                    say("Type your friend's game code first.".into(), &mut status);
                    f.focus = Some(MenuButton::Ip);
                } else if f.joining.is_none() {
                    match net.join(&name, &f.ip) {
                        Ok(()) => f.joining = Some(time.elapsed_secs()),
                        Err(e) => say(e, &mut status),
                    }
                }
            }
        }
        let _ = std::fs::write(name_file(), &name);
    }
    if let Some(t0) = f.joining {
        if net.ready {
            go = true;
        } else if time.elapsed_secs() - t0 > 15.0 {
            say("No game found with that code. Check it, and that your friend is still hosting.".into(), &mut status);
            f.joining = None;
        } else {
            say(net.status.clone(), &mut status);
        }
    }
    if go {
        if let Ok(mut w) = windows.single_mut() {
            w.cursor_options.grab_mode = bevy::window::CursorGrabMode::Locked;
            w.cursor_options.visible = false;
        }
        controls.locked = true;
    }
}

fn spawn_menu(commands: &mut Commands, f: &Form) {
    let ink = Color::srgb(0.92, 0.9, 0.86);
    let dim = Color::srgba(0.92, 0.9, 0.86, 0.7);
    let button = |p: &mut ChildSpawnerCommands, label: &str, which: MenuButton, w: f32| {
        p.spawn((
            Button,
            which,
            Node { width: Val::Px(w), height: Val::Px(40.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(1.0)), ..default() },
            BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.5)),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        ))
        .with_children(|b| {
            b.spawn((Text::new(label), TextFont { font_size: 17.0, ..default() }, crate::hud::Face::Semibold, TextColor(Color::srgb(0.92, 0.9, 0.86))));
        });
    };
    let field = |p: &mut ChildSpawnerCommands, which: MenuButton, text: &str| {
        p.spawn((
            Button,
            which,
            Node { width: Val::Px(300.0), height: Val::Px(38.0), align_items: AlignItems::Center, padding: UiRect::horizontal(Val::Px(10.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
            BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.35)),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        ))
        .with_children(|b| {
            b.spawn((FieldText(which), Text::new(text), TextFont { font_size: 17.0, ..default() }, crate::hud::Face::Osd, TextColor(Color::srgb(0.95, 0.95, 0.9))));
        });
    };
    commands
        .spawn((
            MenuRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Percent(8.0)),
                row_gap: Val::Px(10.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
            GlobalZIndex(50),
        ))
        .with_children(|p| {
            p.spawn((Text::new("ST. AGNES"), TextFont { font_size: 72.0, ..default() }, crate::hud::Face::Display, TextColor(ink), TextShadow { offset: Vec2::new(2.0, 3.0), color: Color::srgba(0.0, 0.0, 0.0, 0.7) }));
            p.spawn((Text::new("YOUR NAME"), TextFont { font_size: 13.0, ..default() }, crate::hud::Face::Semibold, TextColor(dim), Node { margin: UiRect::top(Val::Px(22.0)), ..default() }));
            field(p, MenuButton::Name, &f.name);
            p.spawn(Node { column_gap: Val::Px(10.0), margin: UiRect::top(Val::Px(14.0)), ..default() }).with_children(|row| {
                button(row, "PLAY ALONE", MenuButton::Alone, 170.0);
                button(row, "HOST CO-OP", MenuButton::Host, 170.0);
                button(row, "QUIT", MenuButton::Quit, 110.0);
            });
            p.spawn((Text::new("JOIN WITH A CODE"), TextFont { font_size: 13.0, ..default() }, crate::hud::Face::Semibold, TextColor(dim), Node { margin: UiRect::top(Val::Px(18.0)), ..default() }));
            p.spawn(Node { column_gap: Val::Px(10.0), ..default() }).with_children(|row| {
                field(row, MenuButton::Ip, "");
                button(row, "JOIN", MenuButton::Join, 110.0);
            });
            p.spawn((StatusText, Text::new(""), TextFont { font_size: 15.0, ..default() }, crate::hud::Face::Italic, TextColor(Color::srgb(1.0, 0.85, 0.6)), Node { margin: UiRect::top(Val::Px(10.0)), ..default() }));
            p.spawn((
                Text::new("Host co-op gives you a 5-letter code (top right, in game): your friends type it here.\nIn co-op your mic is open to anyone nearby (M to mute). B switches your radio on, hold V to talk on it. Its battery lasts about four minutes."),
                TextFont { font_size: 13.0, ..default() },
                TextColor(dim),
                Node { margin: UiRect::top(Val::Px(18.0)), max_width: Val::Px(560.0), ..default() },
            ));
        });
}
