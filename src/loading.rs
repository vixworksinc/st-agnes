//! A loading screen: black, the title, a blinking LOADING, until every model in
//! the world has arrived on the card. Then it fades out onto the title screen.

use bevy::prelude::*;

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        let on = !std::env::args().skip(1).any(|a| a.starts_with("--") && a != "--fps" && a != "--no-ssr");
        if on {
            app.add_systems(Startup, spawn).add_systems(Update, wait);
        }
    }
}

#[derive(Component)]
struct Loading;

#[derive(Component)]
struct Blink;

fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Loading,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(1000),
        ))
        .with_children(|p| {
            p.spawn((Text::new("ST. AGNES"), TextFont { font_size: 120.0, ..default() }, crate::hud::Face::Display, TextColor(Color::srgb(0.88, 0.86, 0.82))));
            p.spawn((Blink, Text::new("LOADING..."), TextFont { font_size: 22.0, ..default() }, crate::hud::Face::Osd, TextColor(Color::srgb(0.7, 0.7, 0.68))));
        });
}

fn wait(
    mut commands: Commands,
    time: Res<Time>,
    server: Res<AssetServer>,
    scenes: Query<&SceneRoot>,
    mut root: Query<(Entity, &mut BackgroundColor, &Children), With<Loading>>,
    mut texts: Query<&mut TextColor>,
    mut blink: Query<&mut Visibility, With<Blink>>,
    mut fade: Local<Option<f32>>,
) {
    let Ok((e, mut bg, kids)) = root.single_mut() else { return };
    let t = time.elapsed_secs();
    for mut v in &mut blink {
        *v = if (t * 1.6).fract() < 0.65 { Visibility::Inherited } else { Visibility::Hidden };
    }
    if fade.is_none() {
        let ready = t > 1.5 && !scenes.is_empty() && scenes.iter().all(|s| server.is_loaded_with_dependencies(&s.0) || server.load_state(&s.0).is_failed());
        if ready || t > 40.0 {
            *fade = Some(t);
        }
        return;
    }
    let a = 1.0 - ((t - fade.unwrap()) / 1.2).clamp(0.0, 1.0);
    bg.0 = Color::srgba(0.0, 0.0, 0.0, a);
    for k in kids.iter() {
        if let Ok(mut c) = texts.get_mut(k) {
            c.0 = c.0.with_alpha(a);
        }
    }
    if a <= 0.0 {
        commands.entity(e).despawn();
    }
}
