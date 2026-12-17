//! The archives: steel filing cabinets hidden in about one room in nine. Search
//! one (E) and its top drawer screeches open; take the file out (E) and it lies
//! open on top of the cabinet; photograph it with your phone (K, then click).
//!
//! Which rooms get a cabinet changes every run.

use std::f32::consts::FRAC_PI_2;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::interact::{Action, Interactable};
use crate::maps::extension::LEVEL;
use crate::story::{Noise, RoomList, StoryAction, Subtitles};
use crate::textures::Rng;
use crate::world::{Aabb, Colliders, MapChoice};

pub struct ArchivesPlugin;

impl Plugin for ArchivesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Archives>()
            .add_systems(Update, (spawn, act, slide).run_if(resource_equals(MapChoice::Abandoned)));
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FileState {
    /// Drawer shut.
    Closed,
    /// Drawer open, the file still in it.
    Open,
    /// Lying open on top of the cabinet.
    Out,
    /// On your phone.
    Photographed,
}

pub struct Cabinet {
    #[allow(dead_code)]
    pub room: String,
    pub state: FileState,
    /// Where the open file lies, for the phone to aim at.
    pub file_pos: Vec3,
    drawer: Entity,
    /// The drawer's travel, 0 shut to 1 open.
    open: f32,
    pub out_dir: Vec3,
    /// Which way its drawers face, in the world.
    pub front: Vec3,
    pub drawer_home: Vec3,
    file_in_drawer: Entity,
    file_on_top: Entity,
    prompt: Entity,
}

#[derive(Resource, Default)]
pub struct Archives {
    pub cabinets: Vec<Cabinet>,
    placed: bool,
    first_drawer: bool,
}

impl Archives {
    pub fn total(&self) -> usize {
        self.cabinets.len()
    }
    pub fn photographed(&self) -> usize {
        self.cabinets.iter().filter(|c| c.state == FileState::Photographed).count()
    }
    pub fn all_done(&self) -> bool {
        self.placed && self.cabinets.iter().all(|c| c.state == FileState::Photographed)
    }
    /// A file that's out and not yet photographed, if any.
    pub fn waiting(&self) -> Option<&Cabinet> {
        self.cabinets.iter().find(|c| c.state == FileState::Out)
    }
    pub fn open_drawer(&self) -> Option<&Cabinet> {
        self.cabinets.iter().find(|c| c.state == FileState::Open)
    }
    pub fn mark_photographed(&mut self, i: usize) {
        self.cabinets[i].state = FileState::Photographed;
    }
    /// A teammate photographed file `i` on their machine: it's done here too. The
    /// drawer stands open and empty, nothing left to take.
    pub fn photographed_elsewhere(&mut self, i: usize, commands: &mut Commands, vis: &mut Query<&mut Visibility>) {
        let Some(c) = self.cabinets.get_mut(i) else { return };
        if c.state == FileState::Photographed {
            return;
        }
        c.state = FileState::Photographed;
        for e in [c.file_in_drawer, c.file_on_top] {
            if let Ok(mut v) = vis.get_mut(e) {
                *v = Visibility::Hidden;
            }
        }
        if let Ok(mut ec) = commands.get_entity(c.prompt) {
            ec.remove::<crate::interact::Interactable>();
        }
    }
}

/// Rooms that never get a cabinet: open ruins, flooded, the way in.
/// How many files to photograph.
pub const FILES: usize = 6;

const SKIP: [&str; 4] = ["Roof collapse", "Flooded back room", "Main hall", "Entrance"];

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut cols: ResMut<Colliders>,
    rooms: Res<RoomList>,
    mut archives: ResMut<Archives>,
    surfaces: Option<Res<crate::photo::Surfaces>>,
    title: Res<crate::title::Title>,
    net: Res<crate::net::Net>,
) {
    // Wait for the menu (and, joining, for the host's seed) so everyone's files are in the same places.
    if archives.placed || rooms.0.is_empty() || title.on || (crate::net::is_client() && !net.ready) {
        return;
    }
    archives.placed = true;
    archives.first_drawer = true;
    let seed = if std::env::args().any(|a| a == "--shots") {
        7
    } else if crate::net::SEED.load(std::sync::atomic::Ordering::Relaxed) != 0 {
        crate::net::SEED.load(std::sync::atomic::Ordering::Relaxed)
    } else {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7)
    };
    let mut rng = Rng::new(seed);
    // Any room above the ground floor, at random.
    let mut pool: Vec<&(String, Aabb)> = rooms.0.iter().filter(|(n, a)| !n.is_empty() && !SKIP.contains(&n.as_str()) && a.min.y > LEVEL * 0.5).collect();
    let count = FILES;

    let paint = surfaces.as_ref().map(|s| s.green_metal.clone()).unwrap_or_else(|| mats.add(StandardMaterial { base_color: Color::srgb(0.38, 0.42, 0.38), perceptual_roughness: 0.5, metallic: 0.55, ..default() }));
    let gap_m = mats.add(StandardMaterial { base_color: Color::srgb(0.02, 0.02, 0.02), perceptual_roughness: 0.9, ..default() });
    let chrome = mats.add(StandardMaterial { base_color: Color::srgb(0.75, 0.75, 0.72), perceptual_roughness: 0.3, metallic: 1.0, ..default() });
    let label = mats.add(StandardMaterial { base_color: Color::srgb(0.85, 0.82, 0.72), perceptual_roughness: 0.8, ..default() });
    let manila = mats.add(StandardMaterial { base_color: Color::srgb(0.82, 0.68, 0.45), perceptual_roughness: 0.85, ..default() });
    let green = mats.add(StandardMaterial { base_color: Color::srgb(0.3, 0.42, 0.3), perceptual_roughness: 0.85, ..default() });
    let red_tab = mats.add(StandardMaterial { base_color: Color::srgb(0.75, 0.12, 0.1), perceptual_roughness: 0.6, ..default() });
    let sheet = mats.add(StandardMaterial { base_color_texture: Some(images.add(file_page())), perceptual_roughness: 0.9, ..default() });

    // The last file is always on the top floor; the rest anywhere below it.
    let top_y = (crate::maps::extension::FLOORS - 1) as f32 * LEVEL - 0.6;
    let mut tops: Vec<&(String, Aabb)> = pool.iter().copied().filter(|(_, a)| a.min.y > top_y).collect();
    pool.retain(|(_, a)| a.min.y <= top_y);
    let mut picks: Vec<(String, Aabb)> = Vec::new();
    for _ in 0..(count - 1).min(pool.len()) {
        let pick = (rng.f() * pool.len() as f32) as usize % pool.len();
        picks.push(pool.swap_remove(pick).clone());
    }
    if !tops.is_empty() {
        let pick = (rng.f() * tops.len() as f32) as usize % tops.len();
        picks.push(tops.swap_remove(pick).clone());
    }
    for (name, area) in picks {
        let floor = ((area.min.y + 0.6) / LEVEL).round() * LEVEL;
        // A back corner: against a side wall, on the outer wall's side.
        let toward_plus_x = rng.chance(0.5);
        let x = if toward_plus_x { area.min.x + 0.45 } else { area.max.x - 0.45 };
        let z = if area.max.z.abs() > area.min.z.abs() { area.max.z - 0.62 } else { area.min.z + 0.62 };
        let facing = if toward_plus_x { Vec3::X } else { Vec3::NEG_X };
        let base = Vec3::new(x, floor, z);
        let root = commands.spawn((Transform::from_translation(base).looking_to(facing, Vec3::Y), Visibility::default())).id();
        let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
            let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t)).id();
            commands.entity(parent).add_child(e);
            e
        };
        // Body (local: front is -Z), plinth, the three lower drawer fronts.
        part(&mut commands, root, Cuboid::new(0.46, 1.3, 0.6).into(), &paint, Transform::from_xyz(0.0, 0.67, 0.02));
        part(&mut commands, root, Cuboid::new(0.44, 0.05, 0.56).into(), &gap_m, Transform::from_xyz(0.0, 0.025, 0.03));
        for k in 0..3 {
            let y = 0.2 + k as f32 * 0.31;
            drawer_front(&mut commands, &mut part, root, y, -0.29, &paint, &gap_m, &chrome, &label);
        }
        // The top drawer: front plus tray, full of hanging folders.
        let drawer_home = Vec3::new(0.0, 0.0, 0.0);
        let drawer = commands.spawn((Transform::from_translation(drawer_home), Visibility::default())).id();
        commands.entity(root).add_child(drawer);
        drawer_front(&mut commands, &mut part, drawer, 1.13, -0.29, &paint, &gap_m, &chrome, &label);
        for (sz, p) in [(Vec3::new(0.4, 0.26, 0.012), Vec3::new(0.0, 1.11, 0.24)), (Vec3::new(0.012, 0.26, 0.52), Vec3::new(-0.195, 1.11, -0.01)), (Vec3::new(0.012, 0.26, 0.52), Vec3::new(0.195, 1.11, -0.01)), (Vec3::new(0.4, 0.012, 0.52), Vec3::new(0.0, 0.985, -0.01))] {
            part(&mut commands, drawer, Cuboid::from_size(sz).into(), &paint, Transform::from_translation(p));
        }
        for f in 0..14 {
            let z = -0.22 + f as f32 * 0.032;
            let m = if f % 3 == 1 { &green } else { &manila };
            part(&mut commands, drawer, Cuboid::new(0.37, 0.22, 0.006).into(), m, Transform::from_xyz(0.0, 1.1 + (f % 4) as f32 * 0.008, z).with_rotation(Quat::from_rotation_x((f as f32 * 1.7).sin() * 0.08)));
        }
        // The one that matters: red tab, standing a little proud.
        let file_in_drawer = part(&mut commands, drawer, Cuboid::new(0.37, 0.24, 0.01).into(), &manila, Transform::from_xyz(0.0, 1.125, -0.09));
        let tab = part(&mut commands, file_in_drawer, Cuboid::new(0.06, 0.03, 0.012).into(), &red_tab, Transform::from_xyz(0.1, 0.13, 0.0));
        let _ = tab;
        // The same file, lying open on top (hidden until you take it out).
        let file_on_top = commands.spawn((Transform::from_xyz(0.0, 1.322, -0.02).with_rotation(Quat::from_rotation_y(0.25)), Visibility::Hidden)).id();
        commands.entity(root).add_child(file_on_top);
        part(&mut commands, file_on_top, Cuboid::new(0.22, 0.004, 0.3).into(), &manila, Transform::from_xyz(-0.115, 0.0, 0.0).with_rotation(Quat::from_rotation_z(0.04)));
        part(&mut commands, file_on_top, Cuboid::new(0.22, 0.004, 0.3).into(), &manila, Transform::from_xyz(0.115, 0.0, 0.0));
        part(&mut commands, file_on_top, Plane3d::new(Vec3::Y, Vec2::new(0.1, 0.14)).into(), &sheet, Transform::from_xyz(0.115, 0.0025, 0.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2 * 2.0)));
        part(&mut commands, file_on_top, Plane3d::new(Vec3::Y, Vec2::new(0.1, 0.14)).into(), &sheet, Transform::from_xyz(-0.112, 0.0035, 0.01).with_rotation(Quat::from_rotation_y(3.1)));

        // World-space box, collider and prompt.
        let half = if facing.x.abs() > 0.5 { Vec3::new(0.31, 0.0, 0.23) } else { Vec3::new(0.23, 0.0, 0.31) };
        let bounds = Aabb::new(base - half, base + half + Vec3::Y * 1.32);
        cols.0.push(bounds);
        let i = archives.cabinets.len();
        let prompt = commands
            .spawn((
                Transform::from_translation(base),
                Interactable { prompt: "Search the filing cabinet".into(), bounds: Aabb::new(bounds.min - Vec3::splat(0.05), bounds.max + Vec3::splat(0.05)), action: Action::Story(StoryAction::Cabinet(i)) },
            ))
            .id();
        info!("archive cabinet in {name} at {base} facing {facing}");
        archives.cabinets.push(Cabinet {
            room: name,
            state: FileState::Closed,
            file_pos: base + Vec3::Y * 1.325,
            drawer,
            open: 0.0,
            out_dir: Vec3::NEG_Z,
            front: facing,
            drawer_home,
            file_in_drawer,
            file_on_top,
            prompt,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn drawer_front(
    commands: &mut Commands,
    part: &mut impl FnMut(&mut Commands, Entity, Mesh, &Handle<StandardMaterial>, Transform) -> Entity,
    parent: Entity,
    y: f32,
    z: f32,
    paint: &Handle<StandardMaterial>,
    gap: &Handle<StandardMaterial>,
    chrome: &Handle<StandardMaterial>,
    label: &Handle<StandardMaterial>,
) {
    part(commands, parent, Cuboid::new(0.44, 0.3, 0.012).into(), gap, Transform::from_xyz(0.0, y, z + 0.004));
    part(commands, parent, Cuboid::new(0.42, 0.285, 0.02).into(), paint, Transform::from_xyz(0.0, y, z - 0.006));
    part(commands, parent, Cuboid::new(0.13, 0.016, 0.022).into(), chrome, Transform::from_xyz(0.0, y + 0.05, z - 0.026));
    part(commands, parent, Cuboid::new(0.075, 0.038, 0.004).into(), chrome, Transform::from_xyz(0.0, y + 0.1, z - 0.018));
    part(commands, parent, Cuboid::new(0.065, 0.028, 0.004).into(), label, Transform::from_xyz(0.0, y + 0.1, z - 0.02));
}

/// E on a cabinet: open the drawer (loud), then take the file out.
#[allow(clippy::too_many_arguments)]
fn act(
    mut commands: Commands,
    mut events: EventReader<StoryAction>,
    mut archives: ResMut<Archives>,
    mut noise: EventWriter<Noise>,
    mut subs: ResMut<Subtitles>,
    mut vis: Query<&mut Visibility>,
    mut prompts: Query<&mut Interactable>,
) {
    for ev in events.read() {
        let StoryAction::Cabinet(i) = ev else { continue };
        let first = archives.first_drawer;
        let others_done = archives.cabinets.iter().enumerate().all(|(j, c)| j == *i || c.state == FileState::Photographed);
        let Some(c) = archives.cabinets.get_mut(*i) else { continue };
        let at = c.file_pos;
        match c.state {
            FileState::Closed => {
                // The top floor's cabinet is rusted shut: forcing it is loud, so it's the last one.
                let top = at.y > (crate::maps::extension::FLOORS - 1) as f32 * LEVEL - 0.6;
                if top && !others_done {
                    subs.say("Rusted shut. Forcing it would bring him running... get the other files first.", 3.6);
                    continue;
                }
                if top {
                    subs.say("Come on... come ON- got it. He heard that. He definitely heard that.", 3.6);
                    noise.write(Noise(at, 40.0));
                }
                c.state = FileState::Open;
                // Dry runners: it screeches. Loud enough to carry.
                noise.write(Noise(at, 13.0));
                if let Ok(mut p) = prompts.get_mut(c.prompt) {
                    p.prompt = "Take out the file".into();
                }
                if first {
                    subs.say("Archive drawer. And the runners screech - he'll have heard that.", 3.4);
                }
                archives.first_drawer = false;
            }
            FileState::Open => {
                c.state = FileState::Out;
                noise.write(Noise(at, 3.0));
                if let Ok(mut v) = vis.get_mut(c.file_in_drawer) {
                    *v = Visibility::Hidden;
                }
                if let Ok(mut v) = vis.get_mut(c.file_on_top) {
                    *v = Visibility::Inherited;
                }
                commands.entity(c.prompt).remove::<Interactable>();
                subs.say("Got it. Now a photo of it.", 2.6);
            }
            _ => {}
        }
    }
}

/// Drawers slide out over a second.
fn slide(time: Res<Time>, mut archives: ResMut<Archives>, mut t: Query<&mut Transform>) {
    for c in &mut archives.cabinets {
        let want = if c.state == FileState::Closed { 0.0 } else { 1.0 };
        if (c.open - want).abs() < 1e-3 {
            continue;
        }
        c.open = (c.open + (want - c.open).signum() * time.delta_secs() * 1.1).clamp(0.0, 1.0);
        let e = c.open * c.open * (3.0 - 2.0 * c.open);
        if let Ok(mut tr) = t.get_mut(c.drawer) {
            tr.translation = c.drawer_home + c.out_dir * 0.42 * e;
        }
    }
}

/// A typed page: header, lines of type, a stamp, a clipped photo.
fn file_page() -> Image {
    let (w, h) = (128usize, 176usize);
    let mut d = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let n = crate::textures::hash(x as i32, y as i32, 0, 901);
            let mut c = [232.0 - n * 14.0, 226.0 - n * 14.0, 208.0 - n * 12.0];
            let line = (y >= 34) && ((y - 34) % 7 < 2) && x > 10 && x < 118 - ((y * 37) % 23);
            let header = (8..14).contains(&y) && (10..84).contains(&x);
            let photo = (18..30).contains(&y) && (92..118).contains(&x) || (36..70).contains(&y) && (88..118).contains(&x);
            let stamp_edge = ((128..150).contains(&y) && (x == 52 || x == 53 || x == 112 || x == 113)) || ((y == 128 || y == 129 || y == 148 || y == 149) && (52..114).contains(&x));
            let stamp_fill = (134..144).contains(&y) && (58..108).contains(&x) && n > 0.45;
            if header || line && !(88..118).contains(&x) || line && y > 72 {
                c = [60.0, 58.0, 60.0];
            }
            if photo && y >= 36 {
                c = [110.0 + n * 40.0, 105.0 + n * 40.0, 100.0 + n * 40.0];
            }
            if stamp_edge || stamp_fill {
                c = [170.0, 40.0, 35.0];
            }
            d[i..i + 4].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, d, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}
