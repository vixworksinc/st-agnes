//! The end credits, after the lift-shaft ending. "Interlude" starts as you come
//! round on the floor of the shaft with the sirens going, carries on through the
//! fade to black, and the credits roll over it. Every single credit goes to the
//! same two people.
//!
//! Hold Space to fast-forward. When the roll is done it fades off to the end
//! card underneath (files, time, press R).

use std::sync::Arc;

use bevy::audio::{AudioSinkPlayback, Volume};
use bevy::prelude::*;

use crate::hud::Face;
use crate::story::{Outcome, Story};

pub struct CreditsPlugin;

impl Plugin for CreditsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load).add_systems(Update, (music, roll));
    }
}

/// The two names on everything.
const US: &str = "507KAZ and Claude";

/// (role, the small print under the names). Every one of them: 507KAZ and Claude.
const ROLES: &[(&str, &str)] = &[
    ("Directed by", ""),
    ("Written by", ""),
    ("Produced by", ""),
    ("Executive Producer", "executively"),
    ("Starring", ""),
    ("The Night Guard", ""),
    ("The Night Guard's Teeth (all nine)", ""),
    ("The Night Guard's Torch", ""),
    ("The Night Guard's Walkie-Talkie", "both of the voices on the other end"),
    ("Static", ""),
    ("Lead Flickering Light", ""),
    ("Flickering Light (understudy)", "flickered in for one night only"),
    ("Puddle #3", ""),
    ("The Window You Smashed", "a career-defining role"),
    ("Glass Shards (forty)", ""),
    ("The Axe", ""),
    ("The Alarmed Front Door", "you did read the sign, right?"),
    ("Filing Cabinet, Rusted Shut", ""),
    ("File Number Six (the annoying one)", ""),
    ("The Ground-Floor Stairs", "in loving memory"),
    ("The Lift", ""),
    ("The Lift Hatch", ""),
    ("The Bottom of the Lift Shaft", "broke your fall, mostly"),
    ("Security Cameras", ""),
    ("Person Who Turned Off The Security Cameras", ""),
    ("Body Under the Sheet", "we took turns"),
    ("Morgue Drawer, Second Row", ""),
    ("Pilot Light That Somehow Still Works", ""),
    ("Sign Painter", ""),
    ("Person Who Made \"OPERATING THEATRE\" Too Long For The Sign", ""),
    ("Room Numbering Consultant", "G01 was a bold choice"),
    ("Police Officer #1", ""),
    ("Police Officer #2", ""),
    ("Police Siren", "doing the voice"),
    ("The Trees", "for standing there"),
    ("Stunt Double for the Player", ""),
    ("Stunt Double for the Stunt Double", ""),
    ("Gaffer", ""),
    ("Best Boy", ""),
    ("Key Grip", ""),
    ("Grip Who Lost the Key", ""),
    ("Catering", "cold"),
    ("Craft Services", "the vending machine on floor 2. it does not work"),
    ("Multiplayer Netcode", ""),
    ("Netcode Apology Department", ""),
    ("Bugs", ""),
    ("Bug Fixes", ""),
    ("New Bugs Introduced While Fixing Bugs", ""),
    ("Rubber Duck", "for debugging. it did nothing"),
    ("Quality Assurance", "it compiles"),
    ("Legal Department", "no lawyers were consulted"),
    ("Accounting", "$0.00"),
    ("Human Resources", "please stop calling"),
    ("Moral Support", ""),
    ("Emotional Damage", ""),
    ("Special Thanks", ""),
    ("Very Special Thanks", ""),
    ("No Thanks To", "you know what you did"),
    ("The Player", "wait, that's you"),
];

/// Seconds of the lift-fall ending at which "Interlude" comes in: as you come round.
const MUSIC_AT: f32 = 9.5;
const MUSIC_VOLUME: f32 = 0.85;
/// How long the roll takes at normal speed (the track has about this much left by then).
const ROLL_SECS: f32 = 128.0;

#[derive(Resource)]
struct Track(Handle<AudioSource>);

#[derive(Component)]
struct CreditsMusic;
#[derive(Component)]
struct CreditsRoot;
#[derive(Component)]
struct CreditsColumn;

fn load(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let h = sources.add(AudioSource { bytes: Arc::from(&include_bytes!("../assets/audio/music/interlude.wav")[..]) });
    commands.insert_resource(Track(h));
}

/// Interlude in as you come round, the game's own music out; both back to normal
/// on a new run.
#[allow(clippy::too_many_arguments)]
fn music(
    mut commands: Commands,
    time: Res<Time>,
    story: Res<Story>,
    track: Res<Track>,
    settings: Res<crate::settings::Settings>,
    mut ours: Query<(Entity, &mut AudioSink), With<CreditsMusic>>,
    mut duck: ResMut<crate::audio::MusicDuck>,
    mut playing: Local<Option<f32>>,
) {
    if !(story.fell || story.fall.is_some_and(|t| t >= MUSIC_AT)) {
        // A new run (or never got there): stop it, and give the game its music back.
        if playing.take().is_some() {
            for (e, _) in &ours {
                commands.entity(e).despawn();
            }
            duck.0 = 1.0;
        }
        return;
    }
    let started = *playing.get_or_insert_with(|| {
        commands.spawn((AudioPlayer::new(track.0.clone()), PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0)), CreditsMusic));
        time.elapsed_secs()
    });
    let k = ((time.elapsed_secs() - started) / 4.0).clamp(0.0, 1.0);
    for (_, mut s) in &mut ours {
        s.set_volume(Volume::Linear(MUSIC_VOLUME * settings.effects.max(0.3) * k));
    }
    // The game's music (and any chase) fades out as Interlude fades in.
    duck.0 = 1.0 - k;
}

/// The roll itself: over black once the ending fades out, then off to the end card.
#[allow(clippy::too_many_arguments)]
fn roll(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    story: Res<Story>,
    windows: Query<&Window>,
    mut root: Query<(Entity, &mut BackgroundColor), With<CreditsRoot>>,
    mut column: Query<(&mut Node, &ComputedNode), With<CreditsColumn>>,
    mut texts: Query<(&mut TextColor, &BaseAlpha)>,
    mut state: Local<(f32, f32)>,
) {
    let (ref mut scroll, ref mut gone) = *state;
    let on = story.fell && story.outcome == Outcome::Escaped;
    if !on {
        for (e, _) in &root {
            commands.entity(e).despawn();
        }
        (*scroll, *gone) = (0.0, 0.0);
        return;
    }
    let Ok((e, mut bg)) = root.single_mut() else {
        spawn(&mut commands);
        return;
    };
    let view_h = windows.single().map(|w| w.height()).unwrap_or(720.0);
    let Ok((mut node, computed)) = column.single_mut() else { return };
    let height = computed.size().y * computed.inverse_scale_factor();
    if height < 1.0 {
        return;
    }
    // From just below the screen until the last line sits in the middle of it.
    let travel = height + view_h * 0.5;
    let speed = travel / ROLL_SECS * if keys.pressed(KeyCode::Space) { 8.0 } else { 1.0 };
    let dt = time.delta_secs();
    if *scroll < travel {
        *scroll = (*scroll + speed * dt).min(travel);
    } else {
        // Hold on THE END, then fade off to the end card.
        *gone += dt;
    }
    node.top = Val::Px(view_h - *scroll);
    let a = (1.0 - (*gone - 4.0) / 2.0).clamp(0.0, 1.0);
    bg.0 = Color::srgba(0.0, 0.0, 0.0, a);
    for (mut c, base) in &mut texts {
        c.0 = c.0.with_alpha(base.0 * a);
    }
    if a <= 0.0 {
        commands.entity(e).insert(Visibility::Hidden);
    }
}

/// A line's own opacity, before the fade-out.
#[derive(Component)]
struct BaseAlpha(f32);

fn spawn(commands: &mut Commands) {
    let gold = Color::srgb(0.98, 0.84, 0.45);
    let dim = Color::srgba(0.94, 0.94, 0.9, 0.55);
    let white = Color::srgb(0.95, 0.95, 0.92);
    let text = |s: &str, size: f32, c: Color, face: Face| (Text::new(s), TextFont { font_size: size, ..default() }, TextColor(c), BaseAlpha(c.alpha()), face, TextLayout::new_with_justify(JustifyText::Center));
    commands
        .spawn((
            CreditsRoot,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), overflow: Overflow::clip(), ..default() },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(30),
        ))
        .with_children(|p| {
            p.spawn((
                CreditsColumn,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(10_000.0),
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    ..default()
                },
            ))
            .with_children(|c| {
                c.spawn(text("ST. AGNES", 120.0, gold, Face::Display));
                c.spawn(text("a game by", 16.0, dim, Face::Italic));
                c.spawn(text(US, 30.0, white, Face::Semibold));
                c.spawn(Node { height: Val::Px(120.0), ..default() });
                for (role, note) in ROLES {
                    c.spawn(text(&role.to_uppercase(), 14.0, dim, Face::Osd));
                    c.spawn(text(US, 26.0, white, Face::Semibold));
                    if !note.is_empty() {
                        c.spawn(text(&format!("({note})"), 14.0, dim, Face::Italic));
                    }
                    c.spawn(Node { height: Val::Px(46.0), ..default() });
                }
                c.spawn(Node { height: Val::Px(80.0), ..default() });
                c.spawn(text("No ghosts were harmed in the making of this game.", 16.0, dim, Face::Italic));
                c.spawn(text("Several were mildly inconvenienced.", 16.0, dim, Face::Italic));
                c.spawn(text("(by 507KAZ and Claude)", 14.0, dim, Face::Italic));
                c.spawn(Node { height: Val::Px(140.0), ..default() });
                c.spawn(text("Thank you for playing", 18.0, dim, Face::Italic));
                c.spawn(text("THE END", 110.0, gold, Face::Display));
                c.spawn(text("of a game by 507KAZ and Claude", 16.0, dim, Face::Italic));
            });
        });
}
