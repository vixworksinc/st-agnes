//! Crosshair, interaction prompt, message line, the F3 stats readout and the pause screen.
//! Also loads the UI fonts (Windows' Segoe UI and Bahnschrift if present).

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;

use crate::interact::InteractState;
use crate::Controls;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, load_fonts)
            .add_systems(Startup, setup)
            .add_systems(Update, (update, apply_fonts));
    }
}

/// Which face a piece of text uses. Text without one gets `Regular`.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Face {
    Regular,
    Semibold,
    Italic,
    Display,
    /// The camcorder's on-screen display (REC, counter, date, minimap labels).
    Osd,
    /// Subtitles: the same tall condensed face as the title.
    Caption,
}

#[derive(Resource, Default)]
pub struct Fonts {
    regular: Handle<Font>,
    semibold: Handle<Font>,
    italic: Handle<Font>,
    display: Handle<Font>,
    osd: Handle<Font>,
    caption: Handle<Font>,
}

fn load_fonts(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let mut load = |file: &str| -> Handle<Font> {
        // The game's own fonts first (assets/fonts), then Windows' as a fallback.
        let own = crate::photo::assets_dir().join("fonts").join(file);
        let path = if own.is_file() { own } else { std::path::Path::new("C:/Windows/Fonts").join(file) };
        std::fs::read(&path)
            .ok()
            .and_then(|b| Font::try_from_bytes(b).ok())
            .map(|f| fonts.add(f))
            .unwrap_or_default()
    };
    // A worn typewriter for objectives and menus; tall, condensed, bold capitals
    // (Bebas Neue, OFL) for the title, end cards and subtitles; a pixel VCR face
    // for the camcorder OSD.
    let typewriter = load("SpecialElite-Regular.ttf");
    let bebas = load("BebasNeue-Regular.ttf");
    let f = Fonts { regular: typewriter.clone(), semibold: typewriter.clone(), italic: typewriter, display: bebas.clone(), osd: load("VT323-Regular.ttf"), caption: bebas };
    commands.insert_resource(f);
}

fn apply_fonts(fonts: Res<Fonts>, mut q: Query<(&mut TextFont, Option<&Face>), Or<(Added<TextFont>, Changed<Face>)>>) {
    for (mut tf, face) in &mut q {
        tf.font = match face.copied().unwrap_or(Face::Regular) {
            Face::Regular => fonts.regular.clone(),
            Face::Semibold => fonts.semibold.clone(),
            Face::Italic => fonts.italic.clone(),
            Face::Display => fonts.display.clone(),
            Face::Caption => fonts.caption.clone(),
            Face::Osd => fonts.osd.clone(),
        };
    }
}

#[derive(Component)]
struct PromptRow;
#[derive(Component)]
struct PromptText;
#[derive(Component)]
struct MessageText;
#[derive(Component)]
struct StatsText;
#[derive(Component)]
pub struct PauseScreen;

const KEYS: &[(&str, &str)] = &[
    ("W A S D", "Move"),
    ("Mouse", "Look"),
    ("Shift", "Sprint"),
    ("Space", "Jump"),
    ("C / Ctrl", "Crouch"),
    ("F", "Flashlight"),
    ("E", "Interact"),
    ("Scroll / 1 2 3", "Flashlight, phone, firecrackers"),
    ("K", "Phone camera"),
    ("Click", "Use: photo / set a firecracker"),
    ("G", "Set off your firecrackers"),
    
    ("F3", "Show frame rate"),
    ("Esc", "Pause"),
];

pub const TEXT: Color = Color::srgb(0.93, 0.92, 0.89);
pub const DIM: Color = Color::srgba(0.93, 0.92, 0.89, 0.55);

fn setup(mut commands: Commands) {
    let font = |size: f32| TextFont { font_size: size, ..default() };

    // Crosshair: a small soft dot.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(3.0),
            height: Val::Px(3.0),
            margin: UiRect { left: Val::Px(-1.5), top: Val::Px(-1.5), ..default() },
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
        BorderRadius::MAX,
    ));

    // Interaction prompt under the crosshair: a key cap and a label.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Percent(50.0),
            width: Val::Percent(100.0),
            margin: UiRect::top(Val::Px(26.0)),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|p| {
            p.spawn((PromptRow, Node { column_gap: Val::Px(10.0), align_items: AlignItems::Center, display: Display::None, ..default() }))
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: Val::Px(22.0),
                            height: Val::Px(22.0),
                            border: UiRect::all(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
                        BorderRadius::all(Val::Px(4.0)),
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.25)),
                    ))
                    .with_child((Text::new("E"), font(13.0), Face::Semibold, TextColor(TEXT)));
                    row.spawn((PromptText, Text::new(""), font(15.0), TextColor(TEXT)));
                });
        });

    // Message line near the bottom (photos taken, notes read).
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Percent(20.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((MessageText, Text::new(""), font(16.0), TextColor(TEXT), TextLayout::new_with_justify(JustifyText::Center)));

    // F3 readout.
    commands.spawn((
        StatsText,
        Text::new(""),
        font(12.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.5)),
        Node { position_type: PositionType::Absolute, right: Val::Px(12.0), bottom: Val::Px(10.0), display: Display::None, ..default() },
    ));

    // Pause / start screen: title, then the controls in two columns.
    commands
        .spawn((
            PauseScreen,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Percent(9.0)),
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.02, 0.72)),
        ))
        .with_children(|p| {
            p.spawn((Text::new("ST. AGNES"), font(120.0), Face::Display, TextColor(TEXT)));
            p.spawn((Text::new("Click to play"), font(17.0), Face::Italic, TextColor(DIM), Node { margin: UiRect::bottom(Val::Px(28.0)), ..default() }));
        });
}

#[allow(clippy::too_many_arguments)]
fn update(
    controls: Res<Controls>,
    keys: Res<ButtonInput<KeyCode>>,
    title: Res<crate::title::Title>,
    state: Res<InteractState>,
    diagnostics: Res<DiagnosticsStore>,
    player: Res<crate::player::Player>,
    mut show_stats: Local<bool>,
    mut prompt: Query<&mut Text, (With<PromptText>, Without<MessageText>, Without<StatsText>)>,
    mut msg_text: Query<&mut Text, (With<MessageText>, Without<PromptText>, Without<StatsText>)>,
    mut stats: Query<(&mut Text, &mut Node), (With<StatsText>, Without<PromptText>, Without<MessageText>, Without<PauseScreen>, Without<PromptRow>)>,
    mut row: Query<&mut Node, (With<PromptRow>, Without<PauseScreen>, Without<StatsText>)>,
    mut pause: Query<&mut Node, (With<PauseScreen>, Without<PromptRow>, Without<StatsText>)>,
    menu: Res<crate::settings::Menu>,
) {
    let shown = state.prompt.as_ref().filter(|_| controls.locked && !controls.frozen);
    if let (Ok(mut t), Ok(mut n)) = (prompt.single_mut(), row.single_mut()) {
        match shown {
            Some(p) => {
                t.0 = p.trim_end_matches("[E]").trim().to_string();
                n.display = Display::Flex;
            }
            None => n.display = Display::None,
        }
    }
    if let Ok(mut t) = msg_text.single_mut() {
        t.0 = state.message.as_ref().map(|(m, _)| m.clone()).unwrap_or_default();
    }
    if let Ok(mut n) = pause.single_mut() {
        n.display = if controls.locked || controls.frozen || menu.settings_open || title.on || crate::mods::is_open() { Display::None } else { Display::Flex };
    }
    if keys.just_pressed(KeyCode::F3) {
        *show_stats = !*show_stats;
    }
    if let Ok((mut t, mut n)) = stats.single_mut() {
        n.display = if *show_stats { Display::Flex } else { Display::None };
        let fps = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or(0.0);
        let p = player.pos;
        t.0 = format!("{fps:.0} fps   {:.1}, {:.1}, {:.1}", p.x, p.y, p.z);
    }
}
