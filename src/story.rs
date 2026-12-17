//! The story: you're an urban explorer. Get into the abandoned building without
//! using its alarmed door, photograph every room, and get out without the
//! security guard calling the police.
//!
//! 1. Start outside. The building is locked up; the door is alarmed.
//! 2. Search around the back: an axe hangs in the shed.
//! 3. Break a window with it and climb in (the noise draws the guard).
//! 4. Photograph every room (Q), staying out of the guard's sight.
//! 5. Get back outside.

use bevy::prelude::*;

use crate::player::Player;
use crate::world::{Aabb, Colliders, MapChoice};
use crate::hud::{Face, DIM, TEXT};
use crate::Controls;

pub struct StoryPlugin;

impl Plugin for StoryPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<StoryAction>()
            .add_event::<Noise>()
            .init_resource::<Story>()
            .init_resource::<Windows>()
            .init_resource::<Detection>()
            .init_resource::<StoryProps>()
            .init_resource::<RoomList>()
            .init_resource::<Subtitles>()
            .add_systems(Startup, setup_ui)
            .add_systems(
                Update,
                (actions, door_trap, check_end, objective_ui, restart, intro, subtitles, look_at, opening_ui, elevator, stairs_blocked, edge_of_woods)
                    .run_if(resource_equals(MapChoice::Abandoned)),
            );
    }
}

/// The changes to the building that everyone in a co-op game shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shared {
    Window(usize),
    LiftDoors,
    Hatch,
    CamerasOff,
    Shed,
}

impl StoryAction {
    /// The action itself, and whether a teammate did it (then: no axe needed, no
    /// swing, no subtitle, and it never moves you).
    pub fn split(&self) -> (StoryAction, bool) {
        match self {
            StoryAction::Teammate(s) => (
                match s {
                    Shared::Window(i) => StoryAction::BreakWindow(*i),
                    Shared::LiftDoors => StoryAction::LiftDoors,
                    Shared::Hatch => StoryAction::Hatch,
                    Shared::CamerasOff => StoryAction::CamerasOff,
                    Shared::Shed => StoryAction::OpenShed,
                },
                true,
            ),
            e => (e.clone(), false),
        }
    }
}

/// What an `Interactable` can ask the story to do.
#[derive(Event, Clone, Debug)]
pub enum StoryAction {
    TryDoor,
    OpenShed,
    TakeAxe,
    BreakWindow(usize),
    /// A filing cabinet: handled in archives.rs.
    Cabinet(usize),
    /// The lift car's roof hatch: open it, climb through, or drop back down.
    Hatch,
    /// The first-floor landing: down the ladder, or (from the ladder) out.
    ShaftLadder,
    /// The ground floor lift doors: shut until you know the stairs are gone.
    LiftDoors,
    /// The control panel in the security office: kill the cameras.
    CamerasOff,
    /// Crawl into (or out of) a vent: handled in security.rs.
    Vent(usize),
    /// A valve by a burst pipe: handled in hazards.rs.
    Valve(usize),
    /// A note: handled in lore.rs.
    Note(usize),
    /// Something a teammate did on their machine (co-op), done here too.
    Teammate(Shared),
}

/// A loud sound somewhere: the guard comes to look.
#[derive(Event, Clone, Copy)]
pub struct Noise(pub Vec3, pub f32);

/// How long the guard has had eyes on you, in seconds. Three and he calls the police.
#[derive(Resource, Default)]
pub struct Detection {
    pub seconds: f32,
    pub seen: bool,
}
/// The meter: full, and the guard comes for you.
pub const DETECT_LIMIT: f32 = 1.6;

#[derive(PartialEq, Clone, Debug)]
pub enum Outcome {
    Playing,
    Caught(String),
    Escaped,
}

/// The lift: car hatch and the ladder up the shaft (built in extension.rs).
#[derive(Resource)]
pub struct Elevator {
    pub hinge: Entity,
    pub hatch_col: usize,
    pub hatch_open: bool,
    pub hatch_prompt: Entity,
    pub ladder_prompt: Entity,
    /// The ground floor landing doors: the two leaves, their collider, the prompt.
    pub doors: [Entity; 2],
    pub door_col: usize,
    pub door_prompt: Entity,
    pub doors_open: bool,
    /// Where you land: in the car, on its roof, at the ladder's top, out on the landing.
    pub car_floor: Vec3,
    pub roof: Vec3,
    pub ladder_top: Vec3,
    pub landing: Vec3,
}

fn in_shaft(p: Vec3) -> bool {
    let s = crate::maps::extension::SHAFT;
    p.x > s.min.x && p.x < s.max.x && p.z > s.min.z && p.z < s.max.z
}

/// Climbing through the hatch and on and off the ladder: a moment's fade, and you're there.
#[allow(clippy::too_many_arguments)]
fn elevator(
    mut events: EventReader<StoryAction>,
    lift: Option<ResMut<Elevator>>,
    mut story: ResMut<Story>,
    mut player: ResMut<Player>,
    mut cols: ResMut<Colliders>,
    mut noise: EventWriter<Noise>,
    mut subs: ResMut<Subtitles>,
    mut transforms: Query<&mut Transform>,
    mut prompts: Query<&mut crate::interact::Interactable>,
) {
    let Some(mut lift) = lift else { return };
    let face = |player: &mut Player, yaw: f32| {
        player.yaw = yaw;
        player.vel = Vec3::ZERO;
    };
    for ev in events.read() {
        let (ev, mate) = ev.split();
        match ev {
            // Already open here: a teammate's hatch never moves you.
            StoryAction::Hatch if mate && lift.hatch_open => {}
            StoryAction::Hatch if !lift.hatch_open => {
                lift.hatch_open = true;
                if let Ok(mut t) = transforms.get_mut(lift.hinge) {
                    t.rotate_z(2.0);
                }
                cols.0[lift.hatch_col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
                noise.write(Noise(lift.roof, 10.0));
                if !mate {
                    subs.say("Rusted solid... there. It gives.", 2.4);
                }
            }
            StoryAction::Hatch if player.pos.y < 1.5 => {
                story.fade = 0.7;
                player.pos = lift.roof;
                face(&mut player, std::f32::consts::FRAC_PI_2);
                if !story.seen_ladder {
                    story.seen_ladder = true;
                    subs.say("A service ladder. Most of it's gone, but it reaches the next floor.", 3.6);
                }
            }
            StoryAction::Hatch => {
                story.fade = 0.7;
                player.pos = lift.car_floor;
            }
            StoryAction::ShaftLadder if in_shaft(player.pos) => {
                // Up the ladder in the dark, the rungs ringing, and out onto the landing.
                story.fade = crate::audio::CLIMB_SECS;
                noise.write(Noise(player.pos, crate::audio::LADDER_NOISE));
                player.pos = lift.landing;
                face(&mut player, -std::f32::consts::FRAC_PI_2);
            }
            StoryAction::ShaftLadder => {
                story.fade = crate::audio::CLIMB_SECS;
                noise.write(Noise(player.pos, crate::audio::LADDER_NOISE));
                player.pos = lift.ladder_top;
                face(&mut player, -std::f32::consts::FRAC_PI_2);
            }
            StoryAction::LiftDoors if !lift.doors_open && !story.seen_caved_stairs && !mate => {
                subs.say("Jammed shut. Not worth the noise - there must be stairs somewhere.", 3.2);
            }
            StoryAction::LiftDoors if !lift.doors_open => {
                // Fingers in the gap, and they grind apart.
                lift.doors_open = true;
                for (i, e) in lift.doors.iter().enumerate() {
                    if let Ok(mut t) = transforms.get_mut(*e) {
                        t.translation.z += if i == 0 { -0.45 } else { 0.45 };
                    }
                }
                cols.0[lift.door_col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
                if mate {
                    // Heard from wherever you are: it comes from the lift.
                    let at = lift.doors.first().and_then(|e| transforms.get(*e).ok()).map_or(player.pos, |t| t.translation);
                    noise.write(Noise(at, 14.0));
                } else {
                    noise.write(Noise(player.pos, 14.0));
                    subs.say("Come on... there. The car's still down here.", 3.0);
                }
            }
            _ => {}
        }
    }
    // Prompts follow where you are.
    if lift.doors_open {
        if let Ok(mut p) = prompts.get_mut(lift.door_prompt) {
            p.bounds = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9998.0));
        }
    }
    if let Ok(mut p) = prompts.get_mut(lift.hatch_prompt) {
        let want = if !lift.hatch_open { "Push the hatch open" } else if player.pos.y < 1.5 { "Climb through the hatch" } else { "Drop down into the lift" };
        if p.prompt != want {
            p.prompt = want.into();
        }
    }
    if let Ok(mut p) = prompts.get_mut(lift.ladder_prompt) {
        let want = if in_shaft(player.pos) { "Climb out" } else { "Climb down the ladder" };
        if p.prompt != want {
            p.prompt = want.into();
        }
    }
}

/// Rooms to photograph: (name, area). The first match wins. Registered by the map.
#[derive(Resource, Default)]
pub struct RoomList(pub Vec<(String, Aabb)>);

/// The building's footprint (outer wall faces).
pub const BUILDING: (Vec2, Vec2) = (Vec2::new(-52.3, -8.3), Vec2::new(12.3, 8.3));

pub fn inside_building(p: Vec3) -> bool {
    p.x > BUILDING.0.x && p.x < BUILDING.1.x && p.z > BUILDING.0.y && p.z < BUILDING.1.y
}

#[derive(Resource)]
pub struct Story {
    pub outcome: Outcome,
    pub has_axe: bool,
    pub shed_open: bool,
    pub windows_broken: usize,
    pub been_inside: bool,
    /// Seconds since the run ended (for the end screen fade).
    pub ended: f32,
    /// Seconds left of the camera-flash overlay.
    flash: f32,
    /// Axe swing animation, 1 → 0.
    pub swing: f32,
    /// Seconds of the opening scene played (counts while the mouse is locked).
    pub intro_t: f32,
    /// The opening scene is over: you tried the door (or went round the back anyway).
    pub intro_done: bool,
    pub door_tries: u32,
    /// Turn the camera toward a point for this many seconds (a scripted look).
    pub look: Option<(Vec3, f32)>,
    /// A short fade to black and back (climbing through the hatch).
    pub fade: f32,
    /// Caught by the guard himself (he tackled you), not by the alarm.
    pub tackled: bool,
    /// Seconds into the run (for the end card).
    pub run_time: f32,
    pub seen_ladder: bool,
    /// Seen the caved-in staircase: only then will you bother with the lift.
    pub seen_caved_stairs: bool,
    /// He's on you and you're fighting him off (struggle.rs).
    pub struggle: Option<crate::struggle::Struggle>,
    /// Times you've thrown him off this run.
    pub escapes: u32,
    /// After the last file: the room it was in (leaving it springs the guard).
    pub ambush_room: Option<Aabb>,
    /// Seconds since the guard jumped you on the way out.
    pub ambush: Option<f32>,
    /// Every file is on your phone: if he catches you now, it's the shaft (ending.rs).
    pub all_files: bool,
    /// Seconds into the fall down the lift shaft.
    pub fall: Option<f32>,
    /// The run ended in the shaft and the police lights.
    pub fell: bool,
}

impl Default for Story {
    fn default() -> Self {
        Self {
            outcome: Outcome::Playing,
            has_axe: false,
            shed_open: false,
            windows_broken: 0,
            been_inside: false,
            ended: 0.0,
            flash: 0.0,
            swing: 0.0,
            intro_t: 0.0,
            intro_done: false,
            door_tries: 0,
            look: None,
            fade: 0.0,
            tackled: false,
            run_time: 0.0,
            seen_ladder: false,
            seen_caved_stairs: false,
            struggle: None,
            escapes: 0,
            ambush_room: None,
            ambush: None,
            all_files: false,
            fall: None,
            fell: false,
        }
    }
}

/// One breakable window: the glass, its collider and its prompt.
pub struct Pane {
    pub glass: Entity,
    pub collider: usize,
    pub bounds: Aabb,
    pub broken: bool,
}

#[derive(Resource, Default)]
pub struct Windows(pub Vec<Pane>);

/// Things the map registers for the story to move or hide.
#[derive(Resource, Default)]
pub struct StoryProps {
    pub door_trap: Option<Aabb>,
    /// Shed door hinge, its collider index, and the prompt entity.
    pub shed_door: Option<(Entity, usize)>,
    pub axe: Option<Entity>,
    pub glass_mat: Handle<StandardMaterial>,
    pub shard_mesh: Handle<Mesh>,
}

fn actions(
    mut commands: Commands,
    mut events: EventReader<StoryAction>,
    mut story: ResMut<Story>,
    mut windows: ResMut<Windows>,
    props: Res<StoryProps>,
    mut cols: ResMut<Colliders>,
    mut noise: EventWriter<Noise>,
    mut subs: ResMut<Subtitles>,
    mut transforms: Query<&mut Transform>,
    mut vis: Query<&mut Visibility>,
) {
    for ev in events.read() {
        if story.outcome != Outcome::Playing {
            continue;
        }
        let (ev, mate) = ev.split();
        match ev {
            StoryAction::Teammate(_) => {}
            StoryAction::Cabinet(_) => {}
            StoryAction::Hatch | StoryAction::ShaftLadder | StoryAction::LiftDoors | StoryAction::CamerasOff | StoryAction::Vent(_) | StoryAction::Valve(_) | StoryAction::Note(_) => {}
            StoryAction::TryDoor => {
                story.door_tries += 1;
                if story.has_axe {
                    if story.door_tries >= 2 && story.look.is_none() {
                        story.outcome = Outcome::Caught("You forced the alarmed door. Security was there in minutes.".into());
                    } else {
                        subs.say("I could pry it with the axe... and set off the alarm. Not a chance.", 3.5);
                        story.door_tries = 1;
                    }
                } else if story.door_tries == 1 {
                    subs.clear();
                    subs.say("Locked.", 1.6);
                    subs.say("Chained up, and padlocked.", 2.4);
                    subs.say("...And that box on the frame is an alarm contact. Great.", 3.4);
                    subs.say("There has to be another way in. I'll go round the back.", 3.6);
                    story.look = Some((Vec3::new(2.5, 1.7, -8.3), 2.2));
                } else {
                    subs.say("Still locked.", 1.6);
                }
            }
            StoryAction::OpenShed => {
                if story.shed_open {
                    continue;
                }
                story.shed_open = true;
                if let Some((hinge, col)) = props.shed_door {
                    if let Ok(mut t) = transforms.get_mut(hinge) {
                        t.rotate_y(-1.9);
                    }
                    cols.0[col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
                    commands.entity(hinge).remove::<crate::interact::Interactable>();
                }
            }
            StoryAction::TakeAxe => {
                story.has_axe = true;
                if let Some(axe) = props.axe {
                    if let Ok(mut v) = vis.get_mut(axe) {
                        *v = Visibility::Hidden;
                    }
                    commands.entity(axe).remove::<crate::interact::Interactable>();
                }
                subs.say("That'll do. Now a window, somewhere out of sight.", 3.5);
            }
            StoryAction::BreakWindow(i) => {
                let Some(pane) = windows.0.get_mut(i) else { continue };
                if pane.broken {
                    continue;
                }
                if !story.has_axe && !mate {
                    subs.say("Too thick to kick through. I need something heavy.", 3.0);
                    continue;
                }
                pane.broken = true;
                story.windows_broken += 1;
                if !mate {
                    story.swing = 1.0;
                }
                cols.0[pane.collider] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
                commands.entity(pane.glass).despawn();
                // Glass all over the floor on both sides.
                let c = (pane.bounds.min + pane.bounds.max) * 0.5;
                let mut rng = crate::textures::Rng::new(77 + i as u64);
                for _ in 0..40 {
                    let side = if rng.chance(0.7) { -1.0 } else { 1.0 };
                    let p = Vec3::new(
                        rng.range(pane.bounds.min.x, pane.bounds.max.x),
                        if side < 0.0 { 0.005 } else { 0.005 },
                        c.z + side * rng.range(0.3, 1.8),
                    );
                    let s = rng.range(0.03, 0.12);
                    commands.spawn((
                        Mesh3d(props.shard_mesh.clone()),
                        MeshMaterial3d(props.glass_mat.clone()),
                        Transform::from_translation(p)
                            .with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
                            .with_scale(Vec3::new(s, 1.0, s * rng.range(0.5, 1.5))),
                    ));
                }
                // Loud, but walls and floors swallow it: it carries to the nearby rooms, not the whole building.
                noise.write(Noise(c, 22.5));
                if !mate {
                    subs.say("...That was loud. If anyone's in there, they heard it.", 3.5);
                }
            }
        }
    }
}

/// Walking through the alarmed front door ends the run on the spot.
fn door_trap(player: Res<Player>, props: Res<StoryProps>, mut story: ResMut<Story>) {
    if story.outcome != Outcome::Playing || std::env::args().any(|a| a == "--shots") {
        return;
    }
    if let Some(trap) = props.door_trap {
        let p = player.pos + Vec3::Y * 0.9;
        if trap.contains(p) {
            story.outcome = Outcome::Caught("You went through the alarmed door. Security was waiting.".into());
        }
    }
    if inside_building(player.pos) {
        story.been_inside = true;
    }
}



fn check_end(player: Res<Player>, archives: Res<crate::archives::Archives>, mut story: ResMut<Story>, mut controls: ResMut<Controls>, time: Res<Time>) {
    if std::env::args().any(|a| a == "--shots") {
        return;
    }
    if story.outcome == Outcome::Playing && controls.locked {
        story.run_time += time.delta_secs();
        if archives.all_done() && story.been_inside {
            // Into the woods, and he gives up the chase.
            let out = crate::outside::from_building(player.pos.x, player.pos.z) > 30.0;
            if out {
                story.outcome = Outcome::Escaped;
            }
        }
    }
    if story.outcome != Outcome::Playing {
        controls.frozen = true;
        story.ended += time.delta_secs();
    }
}

// ============================================================================
// Opening scene, subtitles, scripted looks
// ============================================================================

/// Lines of the explorer's thoughts, shown one after another at the bottom.
#[derive(Resource, Default)]
pub struct Subtitles {
    queue: std::collections::VecDeque<(String, f32)>,
    /// Seconds the current line has been up.
    shown: f32,
}

impl Subtitles {
    pub fn say(&mut self, line: &str, secs: f32) {
        self.queue.push_back((line.to_string(), secs));
    }
    pub fn clear(&mut self) {
        self.queue.clear();
        self.shown = 0.0;
    }
}

/// The opening: fade in from black with letterbox bars, a location card, a couple of
/// lines. You can walk (not run). It ends when you've tried the front door, or got the axe.
fn intro(time: Res<Time>, mut story: ResMut<Story>, mut subs: ResMut<Subtitles>, mut controls: ResMut<Controls>) {
    if std::env::args().any(|a| a == "--shots") {
        story.intro_done = true;
        story.intro_t = 10.0;
    }
    if story.intro_done {
        controls.walk_only = false;
        return;
    }
    controls.walk_only = true;
    if !controls.locked {
        return;
    }
    let t0 = story.intro_t;
    story.intro_t += time.delta_secs();
    let t = story.intro_t;
    let crossed = |at: f32| t0 < at && t >= at;
    if crossed(3.0) {
        subs.say("There it is. Nobody's been inside in five years.", 3.6);
    }
    if crossed(8.0) && story.door_tries == 0 {
        subs.say("Front door first.", 2.4);
    }
    if crossed(40.0) && story.door_tries == 0 {
        subs.say("Should try the door.", 2.4);
    }
    // The scene ends once the last of the door lines is up.
    if (story.door_tries > 0 && story.look.is_none() && subs.queue.len() <= 1) || story.has_axe {
        story.intro_done = true;
    }
}

fn subtitles(time: Res<Time>, mut subs: ResMut<Subtitles>, mut text: Query<(&mut Text, &mut TextColor), With<SubtitleText>>) {
    let Ok((mut t, mut c)) = text.single_mut() else { return };
    let Some((line, secs)) = subs.queue.front().cloned() else {
        if !t.0.is_empty() {
            t.0.clear();
        }
        return;
    };
    subs.shown += time.delta_secs();
    let fade = (subs.shown / 0.25).min(1.0).min(((secs - subs.shown) / 0.35).max(0.0));
    if t.0 != line {
        t.0 = line;
    }
    c.0 = TEXT.with_alpha(fade);
    if subs.shown >= secs {
        subs.queue.pop_front();
        subs.shown = 0.0;
    }
}

/// A scripted look: ease the camera toward a point, hold, give control back.
fn look_at(time: Res<Time>, mut story: ResMut<Story>, mut player: ResMut<Player>, mut controls: ResMut<Controls>) {
    let Some((target, left)) = story.look else { return };
    let dt = time.delta_secs();
    let eye = player.pos + Vec3::Y * 1.62;
    let d = (target - eye).normalize_or_zero();
    let want_yaw = (-d.x).atan2(-d.z);
    let want_pitch = d.y.asin();
    let mut dy = want_yaw - player.yaw;
    dy = (dy + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let k = 1.0 - (-dt * 3.0).exp();
    player.yaw += dy * k;
    player.pitch += (want_pitch - player.pitch) * k;
    player.vel.x = 0.0;
    player.vel.z = 0.0;
    controls.frozen = true;
    let left = left - dt;
    if left <= 0.0 {
        story.look = None;
        if story.outcome == Outcome::Playing {
            controls.frozen = false;
        }
    } else {
        story.look = Some((target, left));
    }
}

// ============================================================================
// UI
// ============================================================================

#[derive(Component)]
struct ObjectiveText;
#[derive(Component)]
struct ObjectiveDetail;
#[derive(Component)]
struct ObjectivePanel;
#[derive(Component)]
struct DetectBar;
#[derive(Component)]
struct DetectFill;
#[derive(Component)]
struct FlashOverlay;
#[derive(Component)]
struct SubtitleText;
#[derive(Component)]
struct Letterbox;
#[derive(Component)]
struct Blackout;
#[derive(Component)]
struct LocationCard;

const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.85);

fn setup_ui(mut commands: Commands, map: Res<MapChoice>) {
    if *map != MapChoice::Abandoned {
        return;
    }
    let font = |size: f32| TextFont { font_size: size, ..default() };

    // Objective, top left: a thin rule, a small label, the goal, then details.
    commands
        .spawn((
            ObjectivePanel,
            Node {
                position_type: PositionType::Absolute,
                // Inside the camcorder's top-left corner bracket.
                left: Val::Px(62.0),
                top: Val::Px(56.0),
                max_width: Val::Px(380.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(3.0),
                padding: UiRect::left(Val::Px(12.0)),
                border: UiRect::left(Val::Px(2.0)),
                ..default()
            },
            BorderColor(ACCENT),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((Text::new("OBJECTIVE"), font(11.0), Face::Semibold, TextColor(ACCENT)));
            p.spawn((ObjectiveText, Text::new(""), font(16.0), TextColor(TEXT), TextShadow { offset: Vec2::new(0.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) }));
            p.spawn((ObjectiveDetail, Text::new(""), font(13.0), TextColor(DIM), TextShadow { offset: Vec2::new(0.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) }));
        });

    // Detection meter, top centre: a thin line that fills while the guard can see you.
    commands
        .spawn((
            DetectBar,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(26.0),
                width: Val::Px(240.0),
                height: Val::Px(3.0),
                margin: UiRect::left(Val::Px(-120.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
            BorderRadius::MAX,
            Visibility::Hidden,
        ))
        .with_child((
            DetectFill,
            Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(Color::srgb(1.0, 0.75, 0.2)),
            BorderRadius::MAX,
        ));

    // Letterbox bars for the opening.
    for top in [true, false] {
        let mut n = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(11.0), ..default() };
        if top {
            n.top = Val::Px(0.0);
        } else {
            n.bottom = Val::Px(0.0);
        }
        commands.spawn((Letterbox, n, BackgroundColor(Color::BLACK)));
    }

    // Subtitles: the explorer's thoughts.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            // Above the minimap, so long lines never run over it.
            bottom: Val::Percent(25.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((
            SubtitleText,
            Text::new(""),
            font(27.0),
            Face::Caption,
            TextColor(TEXT),
            TextShadow { offset: Vec2::new(0.0, 1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.8) },
            TextLayout::new_with_justify(JustifyText::Center),
        ));

    // Location card, lower left, during the opening.
    commands
        .spawn((
            LocationCard,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(3.2),
                top: Val::Percent(17.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            },
        ))
        .with_children(|p| {
            p.spawn((Text::new("ST. AGNES GENERAL HOSPITAL"), font(30.0), Face::Display, TextColor(TEXT.with_alpha(0.0))));
            p.spawn((Text::new("Closed 1994.  Six miles from the nearest road."), font(15.0), Face::Italic, TextColor(TEXT.with_alpha(0.0))));
        });

    // Camera flash.
    commands.spawn((
        FlashOverlay,
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
        Pickable::IGNORE,
    ));

    // Fade in from black at the start.
    commands.spawn((
        Blackout,
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundColor(Color::BLACK),
        Pickable::IGNORE,
    ));


}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn opening_ui(
    time: Res<Time>,
    mut story: ResMut<Story>,
    mut outro: Local<f32>,
    mut bars: Query<&mut Node, With<Letterbox>>,
    mut black: Query<&mut BackgroundColor, With<Blackout>>,
    card: Query<&Children, With<LocationCard>>,
    mut card_text: Query<&mut TextColor>,
) {
    let t = story.intro_t;
    // Letterbox: on during the opening, slides away over a second once it's done.
    if story.intro_done {
        *outro = (*outro + time.delta_secs()).min(1.0);
    }
    let o = *outro * *outro * (3.0 - 2.0 * *outro);
    for mut n in &mut bars {
        n.height = Val::Percent(11.0 * (1.0 - o));
    }
    if let Ok(mut c) = black.single_mut() {
        story.fade = (story.fade - time.delta_secs()).max(0.0);
        let dip = (story.fade / 0.35).min(1.0);
        c.0 = Color::BLACK.with_alpha((1.0 - (t / 2.5).clamp(0.0, 1.0)).max(dip));
    }
    if let Ok(children) = card.single() {
        let a = ((t - 1.5) / 1.2).clamp(0.0, 1.0) * (1.0 - ((t - 7.0) / 1.5).clamp(0.0, 1.0)) * (1.0 - o);
        for (i, c) in children.iter().enumerate() {
            if let Ok(mut tc) = card_text.get_mut(c) {
                tc.0 = TEXT.with_alpha(a * if i == 0 { 1.0 } else { 0.7 });
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn objective_ui(
    story: Res<Story>,
    archives: Res<crate::archives::Archives>,
    detection: Res<Detection>,
    controls: Res<Controls>,
    mut text: Query<&mut Text, (With<ObjectiveText>, Without<ObjectiveDetail>)>,
    mut detail: Query<&mut Text, (With<ObjectiveDetail>, Without<ObjectiveText>)>,
    mut panel: Query<&mut Visibility, (With<ObjectivePanel>, Without<DetectBar>)>,
    mut bar: Query<&mut Visibility, (With<DetectBar>, Without<ObjectivePanel>)>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), (With<DetectFill>, Without<FlashOverlay>, Without<Letterbox>, Without<Blackout>)>,
    mut flash: Query<&mut BackgroundColor, (With<FlashOverlay>, Without<DetectFill>, Without<Letterbox>, Without<Blackout>)>,
) {
    if let Ok(mut v) = panel.single_mut() {
        *v = if story.intro_done && story.outcome == Outcome::Playing && controls.locked { Visibility::Inherited } else { Visibility::Hidden };
    }
    let (done, total) = (archives.photographed(), archives.total());
    let (goal, more) = if archives.all_done() {
        if story.ambush.is_some() { ("RUN. Get out and into the trees.".to_string(), "Don't stop.".to_string()) } else { ("Get out the way you came in.".to_string(), format!("All {total} files photographed.")) }
    } else if archives.waiting().is_some() {
        ("Photograph the file.".to_string(), format!("K for your phone, then click.
{done} / {total} files"))
    } else if archives.open_drawer().is_some() {
        ("Take out the file.".to_string(), format!("{done} / {total} files"))
    } else if story.been_inside || story.windows_broken > 0 {
        ("Find the archive cabinets.".to_string(), format!("Not every room has one. Search them.
{done} / {total} files photographed"))
    } else if story.has_axe {
        ("Break a window and climb in.".to_string(), "Not the front door: it's alarmed.".to_string())
    } else {
        ("Find another way in.".to_string(), "Look around the back of the building.".to_string())
    };
    if let Ok(mut tt) = text.single_mut() {
        if tt.0 != goal {
            tt.0 = goal;
        }
    }
    if let Ok(mut dt) = detail.single_mut() {
        if dt.0 != more {
            dt.0 = more;
        }
    }
    if let Ok(mut v) = bar.single_mut() {
        *v = if detection.seconds > 0.01 { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok((mut n, mut c)) = fill.single_mut() {
        let f = (detection.seconds / DETECT_LIMIT).clamp(0.0, 1.0);
        n.width = Val::Percent(f * 100.0);
        c.0 = Color::srgb(1.0, 0.75 * (1.0 - f), 0.2 * (1.0 - f));
    }
    if let Ok(mut c) = flash.single_mut() {
        c.0 = Color::srgba(1.0, 1.0, 1.0, (story.flash / 0.35).powi(2) * 0.85);
    }
}

/// R after the end: start a fresh run (relaunches the game with the same options).
fn restart(keys: Res<ButtonInput<KeyCode>>, story: Res<Story>, mut menu: ResMut<crate::settings::Menu>) {
    if story.outcome == Outcome::Playing || story.ended < 0.5 || crate::spectate::active() || !keys.just_pressed(KeyCode::KeyR) {
        return;
    }
    // A fresh run in the same window (settings.rs rebuilds the world).
    menu.restart = true;
}

/// Walking up to the caved-in staircase on the ground floor: say so, once a run.
fn stairs_blocked(player: Res<Player>, mut story: ResMut<Story>, mut subs: ResMut<Subtitles>, mut said: Local<bool>) {
    if story.outcome != Outcome::Playing || !story.been_inside {
        *said = false;
        return;
    }
    let p = player.pos;
    // In front of the rubble in the stairwell (x -18.3..-12.3, the mound is z < -2.4).
    if !*said && p.y < 1.5 && p.x > -18.4 && p.x < -12.2 && p.z > -5.5 && p.z < -1.0 {
        *said = true;
        story.seen_caved_stairs = true;
        subs.say("Oh shit... the whole staircase came down. I can't get up this way.", 4.0);
        subs.say("The lift, maybe. If I can get those doors open.", 3.0);
    }
}

/// At the edge of where you can go in the woods: a reason why, now and then.
fn edge_of_woods(player: Res<Player>, story: Res<Story>, mut subs: ResMut<Subtitles>, time: Res<Time>, mut wait: Local<f32>) {
    *wait -= time.delta_secs();
    if story.outcome != Outcome::Playing || *wait > 0.0 {
        return;
    }
    if crate::outside::from_building(player.pos.x, player.pos.z) > 39.0 {
        *wait = 25.0;
        subs.say("No. I'm not getting lost out here in the dark. The building's what I came for.", 4.0);
    }
}
