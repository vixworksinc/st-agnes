//! The rest of the building around the detailed ground-floor hall: three more
//! floors on top of it, and a four-storey west wing (a corridor, big rooms on
//! both sides and a switchback stairwell). The roof collapse in the hall
//! continues up through every floor, so from the rubble you can see the sky
//! through four storeys of broken slabs.
//!
//! Also returns what the story needs: breakable ground-floor windows, rooms to
//! photograph, and the guard's walking graph.

mod rooms;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::textures::{self as tex, Rng};
use super::signs::{Sign, Style};
use crate::world::{Aabb, Builder, Mat};

// Same frame as the hall (see abandoned.rs).
const X0: f32 = -12.0;
const X1: f32 = 12.0;
const Z0: f32 = -8.0;
const Z1: f32 = 8.0;
const T: f32 = 0.3;
const ROOF: f32 = 0.35;
/// Floor-to-floor height. Floor k's slab top is at k * LEVEL.
pub const LEVEL: f32 = 4.95;
pub const FLOORS: usize = 8;
/// West end of the wing.
pub const WX0: f32 = -52.0;
/// Stairwell, north side of the wing's east end.
const SX0: f32 = -18.3;
const SX1: f32 = X0 - T;
const SMID: f32 = -15.3;
const STRIP: f32 = -2.4; // stairwell landing strip runs z STRIP..-1.2
const FLIGHT_END: f32 = -6.4;
pub const CORR: f32 = 1.2; // corridor half width
pub const PART: f32 = 0.1; // partition half thickness
const DOOR_H: f32 = 2.5;
// The lift shaft, in the south-east wing room: the only way from the ground floor
// to the first (the ground-floor stairs are buried). Interior bounds.
const SH_X0: f32 = -15.0;
const SH_X1: f32 = X0 - T;
const SH_Z0: f32 = CORR + PART;
const SH_Z1: f32 = 3.9;
/// The landing doors' opening, along z, in the wall onto the main hall (east side).
pub const SH_DOOR: (f32, f32) = (2.0, 3.2);
pub const SHAFT: Aabb = Aabb { min: Vec3::new(SH_X0 - 0.2, -1.0, SH_Z0), max: Vec3::new(SH_X1, 30.0, SH_Z1 + 0.2) };

/// Materials and meshes borrowed from the hall.
pub struct Kit {
    pub walls: Vec<Mat>,
    pub raw: Mat,
    pub facade: Mat,
    pub floor: Mat,
    pub wood: Mat,
    pub rust: Mat,
    pub rebar: Handle<StandardMaterial>,
    pub rubble: Handle<StandardMaterial>,
    pub glass: Handle<StandardMaterial>,
    pub pane: Handle<StandardMaterial>,
    pub paper: Vec<Handle<StandardMaterial>>,
    pub stains: Vec<Handle<StandardMaterial>>,
    pub moulds: Vec<Handle<StandardMaterial>>,
    pub tags: Vec<Handle<StandardMaterial>>,
    pub rocks: Vec<Handle<Mesh>>,
    pub paper_mesh: Handle<Mesh>,
    pub metal: Handle<StandardMaterial>,
    pub fabric: Handle<StandardMaterial>,
    /// A damaged concrete floor and a peeling ceiling (scans).
    pub floor2: Mat,
    pub ceiling: Mat,
    /// Choices for the upper rooms' floors.
    pub floors: Vec<Mat>,
    pub duct: Mat,
    pub grate: Mat,
    pub lift: Mat,
    pub props: Props,
}

/// Photo-scanned furniture and clutter (Poly Haven, CC0), real-world size.
pub struct Props {
    pub bed: Handle<Scene>,
    pub wheelchair: Handle<Scene>,
    pub desk: Handle<Scene>,
    pub chair: Handle<Scene>,
    pub plastic_chair: Handle<Scene>,
    pub rack: Handle<Scene>,
    pub cart: Handle<Scene>,
    pub drawer: Handle<Scene>,
    pub bin: Handle<Scene>,
    pub cardboard: Handle<Scene>,
    pub crate_: Handle<Scene>,
    pub can: Handle<Scene>,
    pub bleach: Handle<Scene>,
    pub broom: Handle<Scene>,
    pub medkit: Handle<Scene>,
    pub clipboard: Handle<Scene>,
    pub binder: Handle<Scene>,
    pub tv: Handle<Scene>,
    pub lamp: Handle<Scene>,
    pub fan: Handle<Scene>,
    pub cement: Handle<Scene>,
    pub trashbag: Handle<Scene>,
    pub crutches: Handle<Scene>,
    pub tape: Handle<Scene>,
    pub aircon: Handle<Scene>,
    pub wall_pipes: Handle<Scene>,
    pub sofa: Handle<Scene>,
    pub stool: Handle<Scene>,
    pub extinguisher: Handle<Scene>,
    pub wcrate: Handle<Scene>,
    pub locker: Handle<Scene>,
    pub cupboard: Handle<Scene>,
    pub jerrycan: Handle<Scene>,
    pub ladder: Handle<Scene>,
    pub tube_light: Handle<Scene>,
    pub picture: Handle<Scene>,
    pub clock: Handle<Scene>,
    pub bookshelf: Handle<Scene>,
    pub steel_shelves: Handle<Scene>,
    pub fuse_box: Handle<Scene>,
    pub nightstand: Handle<Scene>,
    pub gallon: Handle<Scene>,
    pub cleaner: Handle<Scene>,
    pub boots: Handle<Scene>,
    pub toolbox: Handle<Scene>,
    pub plant: Handle<Scene>,
    pub desk_lamp: Handle<Scene>,
    pub socket: Handle<Scene>,
    pub rocker: Handle<Scene>,
    pub payphone: Handle<Scene>,
    pub cage_light: Handle<Scene>,
    pub wall_lamp: Handle<Scene>,
    pub pcrate: Handle<Scene>,
    pub crate2: Handle<Scene>,
    pub wchair: Handle<Scene>,
    pub oil_can: Handle<Scene>,
    pub spray: Handle<Scene>,
    pub books: Handle<Scene>,
    pub alarm: Handle<Scene>,
    pub generator: Handle<Scene>,
    pub bucket: Handle<Scene>,
    pub pot: Handle<Scene>,
    pub side_table: Handle<Scene>,
    pub megaphone: Handle<Scene>,
    pub radio: Handle<Scene>,
    // Single pieces out of the modular duct and pipe kits.
    pub duct: Piece,
    pub duct_wire: Piece,
    pub duct_vent: Piece,
    pub round_duct: Piece,
    pub round_brace: Piece,
    pub thin_pipe: Piece,
    pub thin_pvc: Piece,
    pub thin_support: Piece,
    pub riser: Piece,
    pub riser_short: Piece,
    pub riser_pvc: Piece,
    pub valve: Piece,
}

/// One mesh of a modular kit: its primitives and their materials.
pub struct Piece(pub Vec<(Handle<Mesh>, Handle<StandardMaterial>)>);

/// Spawn a kit piece; `shadow` off for the thin stuff.
fn place(b: &mut Builder, p: &Piece, t: Transform, shadow: bool) {
    for (mesh, mat) in &p.0 {
        let mut e = b.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t));
        if !shadow {
            e.insert(bevy::pbr::NotShadowCaster);
        }
    }
}

fn piece(assets: &AssetServer, model: &str, mesh: usize, mats: &[usize]) -> Piece {
    let path = format!("models/{model}/{model}.gltf");
    Piece(
        mats.iter()
            .enumerate()
            .map(|(primitive, &index)| {
                (
                    assets.load(GltfAssetLabel::Primitive { mesh, primitive }.from_asset(path.clone())),
                    assets.load(GltfAssetLabel::Material { index, is_scale_inverted: false }.from_asset(path.clone())),
                )
            })
            .collect(),
    )
}

impl Props {
    pub fn load(assets: &AssetServer) -> Self {
        let l = |n: &str| assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{n}/{n}.gltf")));
        Props {
            bed: l("old_bed_frame"),
            wheelchair: l("wheelchair_01"),
            desk: l("metal_office_desk"),
            chair: l("SchoolChair_01"),
            plastic_chair: l("plastic_monobloc_chair_01"),
            rack: l("worn_metal_rack"),
            cart: l("tool_cart"),
            drawer: l("vintage_wooden_drawer_01"),
            bin: l("metal_trash_can"),
            cardboard: l("cardboard_box_01"),
            crate_: l("plastic_crate_03"),
            can: l("can_rusted"),
            bleach: l("bleach_bottle"),
            broom: l("wooden_broom"),
            medkit: l("medical_box"),
            clipboard: l("clipboard"),
            binder: l("binder_notebook"),
            tv: l("Television_01"),
            lamp: l("hanging_industrial_lamp"),
            fan: l("ceiling_fan"),
            cement: l("cement_bag"),
            trashbag: l("trashbag"),
            crutches: l("vintage_crutches_01"),
            tape: l("medical_tape"),
            aircon: l("exterior_aircon_unit"),
            wall_pipes: l("modular_industrial_pipes_01"),
            sofa: l("sofa_02"),
            stool: l("metal_stool_01"),
            extinguisher: l("korean_fire_extinguisher_01"),
            wcrate: l("wooden_crate_02"),
            locker: l("drawer_cabinet"),
            cupboard: l("painted_wooden_cabinet"),
            jerrycan: l("metal_jerrycan"),
            ladder: l("wooden_ladder"),
            tube_light: l("mounted_fluorescent_lights"),
            picture: l("hanging_picture_frame_01"),
            clock: l("wall_clock"),
            bookshelf: l("wooden_bookshelf_worn"),
            steel_shelves: l("steel_frame_shelves_02"),
            fuse_box: l("utility_box_01"),
            nightstand: l("painted_wooden_nightstand"),
            gallon: l("plastic_bottle_gallon"),
            cleaner: l("multi_cleaner_bottle"),
            boots: l("rubber_boots"),
            toolbox: l("metal_toolbox"),
            plant: l("potted_plant_01"),
            desk_lamp: l("desk_lamp_arm_01"),
            socket: l("pull_chain_light_socket"),
            rocker: l("Rockingchair_01"),
            payphone: l("korean_public_payphone_01"),
            cage_light: l("caged_hanging_light"),
            wall_lamp: l("industrial_wall_lamp"),
            pcrate: l("plastic_crate_01"),
            crate2: l("wooden_crate_01"),
            wchair: l("painted_wooden_chair_01"),
            oil_can: l("small_oil_can_01"),
            spray: l("spray_paint_bottles"),
            books: l("book_encyclopedia_set_01"),
            alarm: l("alarm_clock_01"),
            generator: l("portable_generator"),
            bucket: l("wooden_bucket_01"),
            pot: l("pot_enamel_01"),
            side_table: l("side_table_01"),
            megaphone: l("Megaphone_01"),
            radio: l("vintage_radio_transceiver"),
            duct: piece(assets, "modular_airduct_rectangular_01", 2, &[0, 1]),
            duct_wire: piece(assets, "modular_airduct_rectangular_01", 16, &[1]),
            duct_vent: piece(assets, "modular_airduct_rectangular_01", 12, &[1]),
            round_duct: piece(assets, "modular_airduct_circular_01", 10, &[0]),
            round_brace: piece(assets, "modular_airduct_circular_01", 8, &[1]),
            thin_pipe: piece(assets, "modular_pipes", 32, &[0]),
            thin_pvc: piece(assets, "modular_pipes", 85, &[1]),
            thin_support: piece(assets, "modular_pipes", 41, &[0]),
            riser: piece(assets, "modular_pipes", 7, &[0]),
            riser_short: piece(assets, "modular_pipes", 4, &[0]),
            riser_pvc: piece(assets, "modular_pipes", 60, &[1]),
            valve: piece(assets, "modular_pipes", 50, &[0]),
        }
    }
}

/// Place a scanned prop; `half` is its footprint's half size (x, z) and `h` its
/// height, for a collider when `solid`.
fn prop(b: &mut Builder, scene: &Handle<Scene>, at: Transform, half: Vec2, h: f32, solid: bool) {
    let p = at.translation;
    if solid {
        let (s, c) = at.rotation.to_euler(EulerRot::YXZ).0.sin_cos();
        let ex = c.abs() * half.x + s.abs() * half.y;
        let ez = s.abs() * half.x + c.abs() * half.y;
        b.colliders.push(Aabb { min: Vec3::new(p.x - ex, p.y, p.z - ez), max: Vec3::new(p.x + ex, p.y + h, p.z + ez) });
    }
    b.commands.spawn((SceneRoot(scene.clone()), at));
}

/// A rectangle with holes cut out of it, as a few rectangles.
fn cut(min: Vec2, max: Vec2, holes: &[(Vec2, Vec2)]) -> Vec<(Vec2, Vec2)> {
    let mut out = vec![(min, max)];
    for (hmin, hmax) in holes {
        let mut next = vec![];
        for (a, b) in out {
            if hmin.x >= b.x || hmax.x <= a.x || hmin.y >= b.y || hmax.y <= a.y {
                next.push((a, b));
                continue;
            }
            if hmin.x > a.x { next.push((a, Vec2::new(hmin.x, b.y))); }
            if hmax.x < b.x { next.push((Vec2::new(hmax.x, a.y), b)); }
            let (x0, x1) = (a.x.max(hmin.x), b.x.min(hmax.x));
            if hmin.y > a.y { next.push((Vec2::new(x0, a.y), Vec2::new(x1, hmin.y))); }
            if hmax.y < b.y { next.push((Vec2::new(x0, hmax.y), Vec2::new(x1, b.y))); }
        }
        out = next;
    }
    out
}

/// A crawl-in vent low in a corridor wall, for hiding from the guard.
#[derive(Clone, Copy, Debug)]
pub struct Vent {
    /// Feet, in the corridor in front of the opening.
    pub mouth: Vec3,
    /// Your eye, tucked inside the duct.
    pub eye: Vec3,
    /// Looking out of the vent into the corridor.
    pub yaw: f32,
    /// The opening, for the E prompt.
    pub bounds: Aabb,
}

/// Where the vents are on floor `k`: (x, side), side -1 = north corridor wall, +1 = south.
pub fn vent_spots(k: usize) -> &'static [(f32, f32)] {
    match k {
        1 => &[(-47.0, -1.0), (-36.5, -1.0), (-28.5, 1.0)],
        2 => &[(-46.0, 1.0), (-37.0, -1.0), (-28.0, 1.0)],
        3 => &[(-47.5, -1.0), (-36.0, 1.0), (-29.0, -1.0)],
        4 => &[(-46.5, 1.0), (-36.5, -1.0), (-28.5, -1.0)],
        5 => &[(-47.0, -1.0), (-37.0, 1.0), (-28.0, 1.0)],
        6 => &[(-46.0, 1.0), (-36.0, -1.0), (-29.0, 1.0)],
        7 => &[(-47.5, -1.0), (-36.5, 1.0), (-28.5, -1.0)],
        _ => &[],
    }
}
const VENT_W: f32 = 0.45;
const VENT_H: f32 = 0.72;
const VENT_DEPTH: f32 = 1.5;

/// The security office: floor 2, the north-east wing room.
pub const CONTROL_ROOM: Aabb = Aabb { min: Vec3::new(-32.0, 2.0 * LEVEL - 0.5, Z0), max: Vec3::new(SX0, 3.0 * LEVEL - ROOF, -CORR) };

#[derive(Default)]
pub struct Ext {
    pub vents: Vec<Vent>,
    /// Breakable ground-floor windows: (glass entity, collider index, opening).
    pub panes: Vec<(Entity, usize, Aabb)>,
    pub rooms: Vec<(String, Aabb)>,
    pub nodes: Vec<Vec3>,
    pub edges: Vec<(usize, usize)>,
    /// Node indices of the wing's ground-floor corridor east end, to join to the hall.
    pub hall_link: usize,
    pub dust: Vec<Aabb>,
    /// Room plaques, direction signs and floor directories, put up by abandoned.rs.
    pub signs: Vec<Sign>,
}


impl Ext {
    fn node(&mut self, p: Vec3) -> usize {
        self.nodes.push(p);
        self.nodes.len() - 1
    }
    fn link(&mut self, a: usize, b: usize) {
        self.edges.push((a, b));
    }
}

/// A wall box given along-axis range `u`, thickness range `w` and height range.
fn wbox(b: &mut Builder, along_x: bool, u: (f32, f32), w: (f32, f32), y: (f32, f32), m: &Mat) {
    if u.1 - u.0 < 0.01 || y.1 - y.0 < 0.01 {
        return;
    }
    let (min, max) = if along_x {
        (Vec3::new(u.0, y.0, w.0), Vec3::new(u.1, y.1, w.1))
    } else {
        (Vec3::new(w.0, y.0, u.0), Vec3::new(w.1, y.1, u.1))
    };
    b.wall(min, max, m);
}

/// A wall from u0 to u1 with openings `holes` = (u_from, u_to, bottom, top), heights relative to y0.
#[allow(clippy::too_many_arguments)]
fn holed_wall(b: &mut Builder, along_x: bool, u0: f32, u1: f32, w: (f32, f32), y0: f32, y1: f32, holes: &[(f32, f32, f32, f32)], mat: &dyn Fn(f32) -> Mat) {
    let mut u = u0;
    let mut sorted: Vec<_> = holes.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (h0, h1, bot, top) in sorted {
        let m = mat((h0 + h1) * 0.5);
        wbox(b, along_x, (u, h0), w, (y0, y1), &mat((u + h0) * 0.5));
        wbox(b, along_x, (h0, h1), w, (y0, y0 + bot), &m);
        wbox(b, along_x, (h0, h1), w, (y0 + top, y1), &m);
        u = h1;
    }
    wbox(b, along_x, (u, u1), w, (y0, y1), &mat((u + u1) * 0.5));
}

/// A slab with an optional rectangular hole (x0, z0, x1, z1).
fn slab(b: &mut Builder, x: (f32, f32), z: (f32, f32), y: (f32, f32), hole: Option<(f32, f32, f32, f32)>, m: &Mat) {
    match hole {
        None => {
            b.wall(Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1), m);
        }
        Some((hx0, hz0, hx1, hz1)) => {
            b.wall(Vec3::new(x.0, y.0, z.0), Vec3::new(hx0, y.1, z.1), m);
            b.wall(Vec3::new(hx1, y.0, z.0), Vec3::new(x.1, y.1, z.1), m);
            b.wall(Vec3::new(hx0, y.0, z.0), Vec3::new(hx1, y.1, hz0), m);
            b.wall(Vec3::new(hx0, y.0, hz1), Vec3::new(hx1, y.1, z.1), m);
        }
    }
}

// ---- the basement ------------------------------------------------------------------
/// Basement floor and ceiling (the underside of the ground slab).
const BY: f32 = -4.2;
const BC: f32 = -1.0;
/// The stairs down run west from the ground-floor corridor: their head, their
/// foot, and the west edge of the hole in the slab above them.
const STAIR_TOP: f32 = -43.4;
const STAIR_FOOT: f32 = -50.4;
const STAIR_HOLE: f32 = -51.0;
/// The basement's east wall: it only runs under the west half of the wing.
const BX1: f32 = -32.0;
/// Doors off the foot of the stairs into the two rooms.
const BDOOR: f32 = -51.2;

/// Each floor's department, for its directory board.
const DEPARTMENTS: [&str; FLOORS] = ["Admissions", "General medicine", "Surgery", "Administration", "Outpatients", "Maternity", "Psychiatry", "Archive & services"];
/// What the corridor's east end leads to on each floor.
const HALLS: [&str; FLOORS] = ["Main hall", "Nurses' station", "Surgery", "Administration", "Outpatients", "Maternity unit", "Psychiatric unit", "Stores"];

/// The wing rooms' doors: (room index, x, side of the corridor: -1 north, +1 south).
const DOORS: [(usize, f32, f32); 4] = [(1, -42.0, -1.0), (2, -25.0, -1.0), (3, -42.0, 1.0), (4, -22.0, 1.0)];

/// Room number: floor, then room (G for the ground floor, as the map counts them).
fn room_no(k: usize, idx: usize) -> String {
    if k == 0 { format!("G{idx:02}") } else { format!("{k}{idx:02}") }
}

/// The floor as the signs (and the map) name it.
fn floor_name(k: usize) -> String {
    if k == 0 { "Ground floor".into() } else { format!("Floor {k}") }
}

/// The signs on floor `k`: a plaque by every door, STAIRS over the stairwell
/// door (and the floor number inside it), a directory board at the east end, and
/// direction signs hung from the corridor ceiling.
fn signage(b: &mut Builder, kit: &Kit, ext: &mut Ext, k: usize, y0: f32, y1: f32) {
    let wall = CORR - PART - 0.022;
    for (idx, x, side) in DOORS {
        let mut s = Sign::new(&[&room_no(k, idx), ROOM_NAMES[k][idx]], Vec3::ZERO, Vec3::Z * -side, 0.05, Style::Blue);
        s.at = Vec3::new(x + 0.85 + s.size().x * 0.5, y0 + 1.6, side * wall);
        ext.signs.push(s);
    }
    ext.signs.push(Sign::new(&["Stairs"], Vec3::new(SMID, y0 + 2.95, -wall), Vec3::Z, 0.09, Style::Green));
    if k > 0 {
        ext.signs.push(Sign::new(&[&floor_name(k)], Vec3::new(SMID, y0 + 2.9, -(CORR + PART + 0.022)), Vec3::NEG_Z, 0.14, Style::Green));
    }
    // The directory, on the wall between the stairwell door and the hall.
    let mut lines: Vec<String> = vec![format!("{} - {}", floor_name(k), DEPARTMENTS[k]), String::new()];
    lines.extend((1..5).map(|idx| format!("{}  {}", room_no(k, idx), ROOM_NAMES[k][idx])));
    if k == 0 {
        lines.push("B01  Morgue".into());
        lines.push("B02  Boiler room".into());
    }
    let refs: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    ext.signs.push(Sign::new(&refs, Vec3::new(-13.35, y0 + 1.6, -wall), Vec3::Z, 0.036, Style::Blue).left());

    // Hanging direction signs: each face lists what's ahead of you (or right beside you).
    let mut places: Vec<(f32, f32, String)> = DOORS.iter().map(|(idx, x, side)| (*x, *side, format!("{} {}", room_no(k, *idx), ROOM_NAMES[k][*idx]))).collect();
    places.push((SMID, -1.0, "Stairs".into()));
    places.push((-11.0, 0.0, HALLS[k].into()));
    if k == 0 {
        places.push((STAIR_TOP, 0.0, "Basement - Morgue".into()));
    }
    for xs in [-35.0f32, -19.5] {
        let face = |west: bool| -> Vec<String> {
            let mut ahead: Vec<&(f32, f32, String)> = places.iter().filter(|p| if west { p.0 < xs } else { p.0 > xs }).collect();
            ahead.sort_by(|a, b| (a.0 - xs).abs().total_cmp(&(b.0 - xs).abs()));
            ahead
                .iter()
                .map(|(x, side, name)| {
                    // Looking west your right hand is north; looking east, south.
                    let right = if west { *side < 0.0 } else { *side > 0.0 };
                    let arrow = if *side != 0.0 && (x - xs).abs() < 3.5 {
                        if right { '>' } else { '<' }
                    } else if name.starts_with("Basement") {
                        '_'
                    } else {
                        '^'
                    };
                    format!("{arrow} {name}")
                })
                .collect()
        };
        let (w, e) = (face(true), face(false));
        let cols = w.iter().chain(e.iter()).map(|l| l.chars().count()).max().unwrap_or(4);
        let rows = w.len().max(e.len());
        let mut size = Vec2::ZERO;
        let (yc, zc) = (y0 + 2.85, -0.25);
        for (lines, dir) in [(w, 1.0f32), (e, -1.0)] {
            // Both faces padded to the same size, so they back onto each other.
            let mut padded = lines.clone();
            padded.resize(rows, String::new());
            let refs: Vec<&str> = padded.iter().map(|s| s.as_str()).collect();
            let s = Sign::new(&refs, Vec3::new(xs + dir * 0.02, yc, zc), Vec3::X * dir, 0.07, Style::Blue).left().cols(cols);
            size = s.size();
            ext.signs.push(s);
        }
        for dz in [-1.0f32, 1.0] {
            let z = zc + dz * (size.x * 0.5 - 0.12);
            b.rod(Vec3::new(xs, yc + size.y * 0.5, z), Vec3::new(xs, y1, z), 0.008, &kit.metal);
        }
    }
    if k == 0 {
        // Over the head of the stairs down.
        let s = Sign::new(&["_ Basement", "B01 Morgue", "B02 Boiler room"], Vec3::new(STAIR_TOP - 0.3, y0 + 2.9, -0.25), Vec3::X, 0.08, Style::Green).left();
        let size = s.size();
        ext.signs.push(s);
        for dz in [-1.0f32, 1.0] {
            let z = -0.25 + dz * (size.x * 0.5 - 0.12);
            b.rod(Vec3::new(STAIR_TOP - 0.31, y0 + 2.9 + size.y * 0.5, z), Vec3::new(STAIR_TOP - 0.31, y1, z), 0.008, &kit.metal);
        }
    }
}

/// The basement, under the west end of the wing: a straight flight down from the
/// ground-floor corridor, and at its foot a door either side - the morgue to the
/// north, the boiler room to the south.
fn basement(b: &mut Builder, kit: &Kit, rng: &mut Rng, ext: &mut Ext, top: usize) {
    let (wx, oz0, oz1) = (WX0 - T, Z0 - T, Z1 + T);
    let tiles = kit.walls[3 % kit.walls.len()].clone();
    // Floor, the outer walls, and the east wall.
    b.wall(Vec3::new(wx, BY - 0.4, oz0), Vec3::new(BX1 + 0.2, BY, oz1), &kit.floor);
    b.wall(Vec3::new(wx, BY, oz0), Vec3::new(WX0, BC, oz1), &tiles);
    b.wall(Vec3::new(WX0, BY, oz0), Vec3::new(BX1 + 0.2, BC, Z0), &tiles);
    b.wall(Vec3::new(WX0, BY, Z1), Vec3::new(BX1 + 0.2, BC, oz1), &kit.raw);
    b.wall(Vec3::new(BX1, BY, Z0), Vec3::new(BX1 + 0.2, BC, Z1), &kit.raw);
    // The stairs: one long flight between the two rooms' walls.
    let steps = 24;
    let rise = -BY / steps as f32;
    let run = (STAIR_TOP - STAIR_FOOT) / steps as f32;
    for i in 0..steps - 1 {
        let x_hi = STAIR_TOP - run * i as f32;
        b.wall(Vec3::new(x_hi - run, BY, -CORR + PART), Vec3::new(x_hi, -rise * (i + 1) as f32, CORR - PART), &kit.raw);
    }
    // Handrails down both sides.
    for z in [-CORR + PART + 0.06, CORR - PART - 0.06] {
        b.rod(Vec3::new(STAIR_TOP, 0.92, z), Vec3::new(STAIR_FOOT, BY + 0.92, z), 0.022, &kit.metal);
        for t in [0.0, 0.33, 0.66, 1.0] {
            let x = STAIR_TOP + (STAIR_FOOT - STAIR_TOP) * t;
            let y = BY * t;
            b.rod(Vec3::new(x, y, z), Vec3::new(x, y + 0.92, z), 0.014, &kit.metal);
        }
    }
    // The rooms' walls along the stairs, with a door each at the foot.
    let door = [(BDOOR - 0.7, BDOOR + 0.7, 0.0, 2.3)];
    holed_wall(b, true, WX0, BX1, (-CORR - PART, -CORR + PART), BY, BC, &door, &|_| tiles.clone());
    // (The boiler room's wall has a second door, at the far end: the MKULTRA room.)
    let doors_n = [door[0], (MK_DOOR - 0.45, MK_DOOR + 0.45, 0.0, 2.05)];
    holed_wall(b, true, WX0, BX1, (CORR - PART, CORR + PART), BY, BC, &doors_n, &|_| kit.raw.clone());
    // Door frames.
    for side in [-1.0f32, 1.0] {
        let z = side * CORR;
        for x in [BDOOR - 0.74, BDOOR + 0.74] {
            b.deco(Cuboid::new(0.08, 2.34, 0.26).into(), &kit.metal, Transform::from_xyz(x, BY + 1.17, z));
        }
        b.deco(Cuboid::new(1.56, 0.08, 0.26).into(), &kit.metal, Transform::from_xyz(BDOOR, BY + 2.34, z));
    }
    // The morgue's door hangs open into the room; the boiler room's is gone.
    b.deco(Cuboid::new(0.05, 2.2, 1.3).into(), &kit.metal, Transform::from_xyz(BDOOR - 0.68, BY + 1.12, -CORR - PART - 0.66).with_rotation(Quat::from_rotation_y(-0.25)));
    // A red emergency lamp over the foot of the stairs, still on its battery.
    b.commands.spawn((
        PointLight { color: Color::srgb(1.0, 0.12, 0.08), intensity: 1_800.0, range: 7.0, radius: 0.05, shadows_enabled: false, ..default() },
        Transform::from_xyz(WX0 + 0.3, BC - 0.3, 0.0),
    ));
    b.deco(Cuboid::new(0.12, 0.1, 0.3).into(), &kit.rust.handle, Transform::from_xyz(WX0 + 0.08, BC - 0.25, 0.0));
    // Signs at the foot of the stairs.
    let wall = CORR - PART - 0.022;
    ext.signs.push(Sign::new(&["Morgue"], Vec3::new(BDOOR, BY + 2.62, -wall), Vec3::Z, 0.1, Style::Red));
    ext.signs.push(Sign::new(&["Boiler room"], Vec3::new(BDOOR, BY + 2.62, wall), Vec3::NEG_Z, 0.08, Style::Blue));
    ext.signs.push(Sign::new(&["B01", "Morgue"], Vec3::new(STAIR_FOOT + 0.45, BY + 1.6, -wall), Vec3::Z, 0.05, Style::Blue));
    ext.signs.push(Sign::new(&["Authorised", "staff only"], Vec3::new(STAIR_FOOT + 0.45, BY + 1.2, -wall), Vec3::Z, 0.035, Style::White));
    ext.signs.push(Sign::new(&["B02", "Boiler room"], Vec3::new(STAIR_FOOT + 0.55, BY + 1.6, wall), Vec3::NEG_Z, 0.05, Style::Blue));
    ext.signs.push(Sign::new(&["Danger", "Hot pipes"], Vec3::new(STAIR_FOOT + 0.55, BY + 1.2, wall), Vec3::NEG_Z, 0.035, Style::Red));
    ext.signs.push(Sign::new(&["Basement", "^ Way out"], Vec3::new(WX0 + 0.022, BY + 2.0, 0.0), Vec3::X, 0.07, Style::Green));

    mk_room(b, kit, rng, ext);

    // The rooms themselves.
    for (name, z0, z1) in [("Morgue", Z0, -CORR), ("Boiler room", CORR, Z1)] {
        let area = Aabb::new(Vec3::new(WX0, BY - 0.5, z0), Vec3::new(BX1, BC, z1));
        ext.rooms.push((format!("{name} (basement)"), area));
        dress_room(b, kit, rng, area, name, BDOOR, false);
        ext.dust.push(Aabb::new(Vec3::new(WX0, BY, z0), Vec3::new(BX1, BC, z1)));
    }

    // The guard's way down, and round both rooms.
    let mid = ext.node(Vec3::new(-47.0, -2.2, 0.0));
    let foot = ext.node(Vec3::new(BDOOR, BY, 0.0));
    ext.link(top, mid);
    ext.link(mid, foot);
    // Into the MKULTRA room, through the boiler room's far door.
    let mk_out = ext.node(Vec3::new(MK_DOOR, BY, 2.2));
    let mk_in = ext.node(Vec3::new(MK_DOOR - 0.3, BY, 0.2));
    ext.link(mk_out, mk_in);
    let mut mk_from = None;
    for side in [-1.0f32, 1.0] {
        let inside = ext.node(Vec3::new(BDOOR, BY, side * 2.6));
        let a = ext.node(Vec3::new(-45.0, BY, side * 4.2));
        let c = ext.node(Vec3::new(-36.5, BY, side * 4.2));
        ext.link(foot, inside);
        ext.link(inside, a);
        ext.link(a, c);
        if side > 0.0 {
            mk_from = Some(c);
        }
    }
    if let Some(c) = mk_from {
        ext.link(c, mk_out);
    }
}

/// Where the MKULTRA room's door is, along the boiler room's corridor wall.
const MK_DOOR: f32 = -32.95;
/// The room: the space under the ground floor's corridor, east of the stairs, walled off at MK_WEST.
const MK_WEST: f32 = -38.0;

/// B03: a little concrete room with one chair facing one old television.
fn mk_room(b: &mut Builder, kit: &Kit, rng: &mut Rng, ext: &mut Ext) {
    use std::f32::consts::FRAC_PI_2;
    let w = CORR - PART;
    // The wall that makes it small, and its door's frame.
    b.wall(Vec3::new(MK_WEST - 0.2, BY, -w), Vec3::new(MK_WEST, BC, w), &kit.raw);
    for x in [MK_DOOR - 0.48, MK_DOOR + 0.48] {
        b.deco(Cuboid::new(0.07, 2.1, 0.26).into(), &kit.metal, Transform::from_xyz(x, BY + 1.05, CORR));
    }
    b.deco(Cuboid::new(1.03, 0.07, 0.26).into(), &kit.metal, Transform::from_xyz(MK_DOOR, BY + 2.08, CORR));
    // A steel door, hanging open into the room against the east wall.
    let hinge = Vec3::new(MK_DOOR + 0.45, BY, w);
    let open = Quat::from_rotation_y(1.35);
    b.deco(Cuboid::new(0.88, 2.0, 0.05).into(), &kit.rust.handle, Transform::from_translation(hinge + open * Vec3::new(-0.44, 1.0, -0.03)).with_rotation(open));
    let tip = hinge + open * Vec3::new(-0.88, 0.0, 0.0);
    b.invisible(hinge.min(tip) - Vec3::new(0.04, 0.0, 0.04), hinge.max(tip) + Vec3::new(0.04, 2.0, 0.04));
    // Signs on the boiler-room side.
    let face = CORR + PART + 0.022;
    ext.signs.push(Sign::new(&["MKULTRA"], Vec3::new(MK_DOOR, BY + 2.4, face), Vec3::Z, 0.075, Style::Red));
    ext.signs.push(Sign::new(&["B03", "Restricted"], Vec3::new(MK_DOOR - 0.95, BY + 1.55, face), Vec3::Z, 0.04, Style::White));
    ext.signs.push(Sign::new(&["Authorised", "staff only"], Vec3::new(MK_DOOR - 0.95, BY + 1.15, face), Vec3::Z, 0.03, Style::Red));
    // And inside, over the set.
    ext.signs.push(Sign::new(&["MKULTRA"], Vec3::new(MK_WEST + 0.022, BY + 2.35, 0.0), Vec3::X, 0.07, Style::White));
    ext.signs.push(Sign::new(&["Session room", "Do not look away"], Vec3::new(MK_WEST + 0.022, BY + 1.95, 0.0), Vec3::X, 0.03, Style::Red));

    // The television, on a low cabinet against the end wall, facing the chair.
    let (tv_back, tv_front) = (MK_WEST + 0.05, MK_WEST + 0.8);
    b.wall(Vec3::new(tv_back, BY, -0.45), Vec3::new(tv_front - 0.05, BY + 0.62, 0.45), &kit.wood);
    let y0 = BY + 0.62;
    // Wood-effect case, deep at the back for the tube.
    b.solid(Vec3::new(tv_front - 0.42, y0, -0.33), Vec3::new(tv_front, y0 + 0.52, 0.33), &kit.wood.handle);
    b.solid(Vec3::new(tv_front - 0.7, y0 + 0.05, -0.25), Vec3::new(tv_front - 0.42, y0 + 0.45, 0.25), &kit.metal);
    // The dark face of it: the bezel round the screen, the knob panel.
    b.deco(Cuboid::new(0.02, 0.44, 0.52).into(), &kit.metal, Transform::from_xyz(tv_front - 0.002, y0 + 0.27, 0.03));
    for (i, y) in [0.36f32, 0.24, 0.12].iter().enumerate() {
        let r = if i == 2 { 0.018 } else { 0.032 };
        b.deco(Cylinder::new(r, 0.03).into(), &kit.rust.handle, Transform::from_xyz(tv_front + 0.02, y0 + y, -0.27).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    }
    // Rabbit ears.
    for s in [-1.0f32, 1.0] {
        b.rod(Vec3::new(tv_front - 0.3, y0 + 0.52, s * 0.03), Vec3::new(tv_front - 0.38, y0 + 0.95, s * 0.32), 0.006, &kit.metal);
    }
    b.deco(Sphere::new(0.035).into(), &kit.metal, Transform::from_xyz(tv_front - 0.3, y0 + 0.53, 0.0));
    // The screen itself: tv.rs lights it.
    b.commands.spawn((crate::tv::TvScreen { size: Vec2::new(0.44, 0.224) }, Transform::from_xyz(tv_front + 0.017, y0 + 0.27, 0.06).with_rotation(Quat::from_rotation_y(FRAC_PI_2))));

    // The chair: old wood, leather straps on the arms, facing the set from 1.1 m.
    let seat = Vec3::new(MK_WEST + 2.15, BY + 0.46, 0.06);
    b.commands.spawn((crate::tv::TvChair { seat, yaw: FRAC_PI_2 }, Transform::from_translation(seat)));
    b.deco(Cuboid::new(0.5, 0.05, 0.5).into(), &kit.wood.handle, Transform::from_translation(seat - Vec3::Y * 0.025));
    for (dx, dz) in [(-0.22f32, -0.22f32), (-0.22, 0.22), (0.22, -0.22), (0.22, 0.22)] {
        b.rod(seat + Vec3::new(dx, -0.05, dz), Vec3::new(seat.x + dx, BY, seat.z + dz), 0.025, &kit.wood.handle);
    }
    // High back, behind (to the east of) the seat.
    b.deco(Cuboid::new(0.05, 0.7, 0.48).into(), &kit.wood.handle, Transform::from_translation(seat + Vec3::new(0.24, 0.4, 0.0)).with_rotation(Quat::from_rotation_z(-0.08)));
    for s in [-1.0f32, 1.0] {
        let arm = seat + Vec3::new(-0.02, 0.22, s * 0.26);
        b.deco(Cuboid::new(0.5, 0.04, 0.07).into(), &kit.wood.handle, Transform::from_translation(arm));
        b.rod(arm + Vec3::new(-0.2, 0.0, 0.0), Vec3::new(arm.x - 0.2, seat.y, arm.z), 0.018, &kit.wood.handle);
        // A strap round the arm, buckle undone.
        b.deco(Cuboid::new(0.06, 0.06, 0.09).into(), &kit.fabric, Transform::from_translation(arm + Vec3::new(-0.08, 0.0, 0.0)));
        b.deco(Cuboid::new(0.025, 0.02, 0.025).into(), &kit.metal, Transform::from_translation(arm + Vec3::new(-0.08, 0.035, s * 0.04)));
    }
    b.invisible(Vec3::new(seat.x - 0.27, BY, seat.z - 0.3), Vec3::new(seat.x + 0.27, seat.y + 0.3, seat.z + 0.3));

    // A filing cabinet, one drawer out, and the session notes all over the floor.
    b.solid(Vec3::new(BX1 - 0.5, BY, -w), Vec3::new(BX1 - 0.05, BY + 1.3, -w + 0.6), &kit.metal);
    b.deco(Cuboid::new(0.4, 0.25, 0.5).into(), &kit.metal, Transform::from_xyz(BX1 - 0.6, BY + 1.0, -w + 0.3));
    for _ in 0..26 {
        let p = Vec3::new(rng.range(MK_WEST + 0.9, BX1 - 0.3), BY + 0.006, rng.range(-w + 0.15, w - 0.15));
        let m = kit.paper[(rng.f() * kit.paper.len() as f32) as usize % kit.paper.len()].clone();
        b.commands.spawn((Mesh3d(kit.paper_mesh.clone()), MeshMaterial3d(m), Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))), NotShadowCaster));
    }
    ext.rooms.push(("MKULTRA room (basement)".into(), Aabb::new(Vec3::new(MK_WEST, BY - 0.5, -w), Vec3::new(BX1, BC, w))));
}

const ROOM_NAMES: [[&str; 5]; FLOORS] = [
    // [hall block, wing NW, wing NE, wing SW, wing SE]; floor 1's hall block rooms are named in abandoned.rs.
    // One department to a floor, each hall with its nurses' station in the middle.
    // Ground: admissions and outpatients' diagnostics.
    ["", "Reception", "Records room", "X-ray room", "Pharmacy"],
    // First: general medical wards.
    ["Nurses' station", "Ward B", "Treatment room", "Day room", "Ward C"],
    // Second: surgery, with the blood bank beside the theatre.
    ["Surgery floor", "Operating theatre", "Security office", "Recovery ward", "Blood bank"],
    // Third: administration.
    ["Administration", "Director's office", "Board room", "Chapel", "Medical records"],
    // Fourth: outpatients and the isolation unit.
    ["Outpatients", "Consulting room", "Ward D", "Isolation ward", "Sluice room"],
    // Fifth: maternity.
    ["Maternity unit", "Maternity ward", "Nursery", "Delivery room", "Special care baby unit"],
    // Sixth: the psychiatric unit.
    ["Psychiatric unit", "Psychiatric ward", "Matron's office", "Padded cells", "Dormitory"],
    // Top: what nobody wanted to see - the archive, laundry, the porter's room, the plant.
    ["Top floor", "Archive", "Laundry", "Staff quarters", "Plant room"],
];

pub fn build(b: &mut Builder, kit: &Kit, rng: &mut Rng) -> Ext {
    let mut ext = Ext::default();
    let mut stair_nodes: Vec<(usize, usize, usize)> = Vec::new();
    let mut ground_west = 0;
    let mut corridor_ends: Vec<(usize, usize, usize)> = Vec::new();
    let (ox0, ox1, oz0, oz1) = (X0 - T, X1 + T, Z0 - T, Z1 + T);
    let wx = WX0 - T;
    let wall_for = |seed: u32| kit.walls[(tex::hash(seed as i32, 3, 7, 99) * kit.walls.len() as f32) as usize % kit.walls.len()].clone();

    // Window centres along the long facades.
    let wing_windows: Vec<f32> = (0..10).map(|i| -50.0 + i as f32 * 4.0).collect();
    let hall_windows: Vec<f32> = (0..6).map(|i| -10.0 + i as f32 * 4.0).collect();
    let win_half = 1.0;

    for k in 0..FLOORS {
        let y0 = k as f32 * LEVEL;
        let y1 = (k + 1) as f32 * LEVEL - ROOF;
        let ground = k == 0;
        let (sill, head) = if ground { (0.95, 3.3) } else { (1.0, 3.4) };
        // Each room (and so each stretch of wall) gets its own surface.
        let room_wall = |x: f32, z: f32| wall_for((k as u32) * 31 + ((x - WX0) / 20.0) as u32 * 5 + (z > 0.0) as u32 * 2 + if x > X0 { 17 } else { 0 });

        // ---- slabs -----------------------------------------------------------
        // Floor of this storey (the hall's ground slab and its first upper slab are built by abandoned.rs).
        if ground {
            // With the way down to the basement cut through it at the corridor's west end.
            b.wall(Vec3::new(wx, -1.0, oz0), Vec3::new(STAIR_HOLE, 0.0, oz1), &kit.floor);
            b.wall(Vec3::new(STAIR_HOLE, -1.0, oz0), Vec3::new(STAIR_TOP, 0.0, -CORR + PART), &kit.floor);
            b.wall(Vec3::new(STAIR_HOLE, -1.0, CORR - PART), Vec3::new(STAIR_TOP, 0.0, oz1), &kit.floor);
            b.wall(Vec3::new(STAIR_TOP, -1.0, oz0), Vec3::new(ox0, 0.0, oz1), &kit.floor);
        } else {
            let stair_hole = Some((SX0, Z0, SX1, STRIP));
            slab(b, (wx, ox0), (oz0, SH_Z0), (y0 - ROOF, y0), stair_hole, &kit.floor);
            slab(b, (wx, ox0), (SH_Z0, oz1), (y0 - ROOF, y0), Some((SH_X0, SH_Z0, SH_X1, SH_Z1)), &kit.floor);
            if k >= 2 {
                // Hall block: the collapse narrows as it goes up.
                let s = ((k - 1) as f32 * 0.3).min(1.2);
                slab(b, (ox0, ox1), (oz0, oz1), (y0 - ROOF, y0), Some((-3.5 + s, 1.0 + s, 1.0 - s, 4.5 - s)), &kit.floor);
                rim_teeth(b, kit, rng, Vec2::new(-3.5 + s, 1.0 + s), Vec2::new(1.0 - s, 4.5 - s), y0 - ROOF / 2.0);
            }
        }
        if k == FLOORS - 1 {
            // Roof.
            let top = FLOORS as f32 * LEVEL;
            slab(b, (wx, ox0), (oz0, oz1), (top - ROOF, top), None, &kit.raw);
            let s = 1.2;
            slab(b, (ox0, ox1), (oz0, oz1), (top - ROOF, top), Some((-3.5 + s, 1.0 + s, 1.0 - s, 4.5 - s)), &kit.raw);
            rim_teeth(b, kit, rng, Vec2::new(-3.5 + s, 1.0 + s), Vec2::new(1.0 - s, 4.5 - s), top - ROOF / 2.0);
            // Parapet.
            for (min, max) in [
                (Vec3::new(wx, top, oz0), Vec3::new(ox1, top + 0.9, oz0 + 0.25)),
                (Vec3::new(wx, top, oz1 - 0.25), Vec3::new(ox1, top + 0.9, oz1)),
                (Vec3::new(wx, top, oz0), Vec3::new(wx + 0.25, top + 0.9, oz1)),
                (Vec3::new(ox1 - 0.25, top, oz0), Vec3::new(ox1, top + 0.9, oz1)),
            ] {
                b.wall(min, max, &kit.raw);
            }
        }

        // ---- outer walls of the wing ----------------------------------------------
        let mut wing_south: Vec<(f32, f32, f32, f32)> = wing_windows.iter().map(|c| (c - win_half, c + win_half, sill, head)).collect();
        let mut wing_north = wing_south.clone();
        if ground {
            // The wing's own front doors, chained shut.
            wing_north.retain(|h| !(h.0 < -38.0 && h.1 > -42.0));
            wing_north.push((-41.2, -38.8, 0.0, 2.8));
            wing_south.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        // No windows into the stairwell: solid wall the whole way up.
        wing_north.retain(|h| h.1 < SX0 || h.0 > SX1);
        let inner_n = |u: f32| room_wall(u, -1.0);
        let inner_s = |u: f32| room_wall(u, 1.0);
        holed_wall(b, true, wx, ox0, (Z1, oz1), y0, y1, &wing_south, &|_| kit.facade.clone());
        holed_wall(b, true, wx, ox0, (Z1 - 0.02, Z1), y0, y1, &wing_south, &inner_s);
        holed_wall(b, true, wx, ox0, (oz0, Z0), y0, y1, &wing_north, &|_| kit.facade.clone());
        holed_wall(b, true, wx, ox0, (Z0, Z0 + 0.02), y0, y1, &wing_north, &inner_n);
        let west: Vec<(f32, f32, f32, f32)> = [-5.0, 0.0, 5.0].iter().map(|c| (c - win_half, c + win_half, sill, head)).collect();
        holed_wall(b, false, oz0, oz1, (wx, WX0), y0, y1, &west, &|_| kit.facade.clone());
        holed_wall(b, false, Z0, Z1, (WX0, WX0 + 0.02), y0, y1, &west, &|z| room_wall(WX0 + 1.0, z));

        // ---- outer walls of the hall block above the ground floor ----------------------
        if !ground {
            let hw: Vec<(f32, f32, f32, f32)> = hall_windows.iter().map(|c| (c - win_half, c + win_half, sill, head)).collect();
            let hall_wall = room_wall(0.0, 0.0);
            holed_wall(b, true, ox0, ox1, (Z1, oz1), y0, y1, &hw, &|_| kit.facade.clone());
            holed_wall(b, true, X0, X1, (Z1 - 0.02, Z1), y0, y1, &hw, &|_| hall_wall.clone());
            holed_wall(b, true, ox0, ox1, (oz0, Z0), y0, y1, &hw, &|_| kit.facade.clone());
            holed_wall(b, true, X0, X1, (Z0, Z0 + 0.02), y0, y1, &hw, &|_| hall_wall.clone());
            let ew: Vec<(f32, f32, f32, f32)> = [-6.0, -2.0, 2.0, 6.0].iter().map(|c| (c - win_half, c + win_half, sill, head)).collect();
            holed_wall(b, false, oz0, oz1, (X1, ox1), y0, y1, &ew, &|_| kit.facade.clone());
            holed_wall(b, false, Z0, Z1, (X1 - 0.02, X1), y0, y1, &ew, &|_| hall_wall.clone());
            // Wall between the wing and the hall block, with a doorway on the corridor line.
            // On the first floor, also the lift's forced landing doors.
            let mut openings = vec![(-CORR, CORR, 0.0, DOOR_H)];
            openings.push((SH_DOOR.0, SH_DOOR.1, 0.0, 2.2));
            if k >= 2 {
                shut_lift_doors(b, kit, y0);
            }
            holed_wall(b, false, oz0, oz1, (ox0, X0), y0, y1, &openings, &|_| hall_wall.clone());
            for (c, wall) in [(&hw, Z1), (&hw, Z0)] {
                for h in c.iter() {
                    window_fill(b, kit, rng, true, (h.0, h.1), wall, y0 + h.2, y0 + h.3, false);
                }
            }
            for h in &ew {
                window_fill(b, kit, rng, false, (h.0, h.1), X1, y0 + h.2, y0 + h.3, false);
            }
            // Columns.
            for cx in [-6.0f32, 6.0] {
                for cz in [-3.0f32, 5.5] {
                    b.wall(Vec3::new(cx - 0.25, y0, cz - 0.25), Vec3::new(cx + 0.25, y1, cz + 0.25), &kit.raw);
                }
            }
            let name = ROOM_NAMES[k][0];
            let area = Aabb::new(Vec3::new(X0, y0 - 0.5, Z0), Vec3::new(X1, y1, Z1));
            ext.rooms.push((format!("{name} (floor {})", k + 1), area));
            dress_room(b, kit, rng, area, name, 0.0, true);
            ext.dust.push(Aabb::new(Vec3::new(X0, y0, Z0), Vec3::new(X1, y1, Z1)));
        }

        // Window fillings: glass, boards, or nothing. Ground-floor glass is breakable.
        for (holes, wall_z) in [(&wing_south, Z1), (&wing_north, Z0)] {
            for h in holes.iter() {
                if h.2 < 0.01 {
                    // The chained front doors.
                    let door = Aabb::new(Vec3::new(h.0, y0, oz0), Vec3::new(h.1, y0 + h.3, Z0));
                    b.colliders.push(door);
                    for (i, x) in [h.0 + 0.6, h.1 - 0.6].iter().enumerate() {
                        b.piece(Vec3::new(*x, y0 + 1.4, oz0 + 0.1), Vec3::new(1.15, 2.8, 0.06), Quat::from_rotation_y(0.02 * i as f32), &kit.rust, Vec3::new(*x, 0.0, 0.0));
                    }
                    b.rod(Vec3::new(h.0 + 0.9, y0 + 1.2, oz0 - 0.05), Vec3::new(h.1 - 0.9, y0 + 1.0, oz0 - 0.05), 0.012, &kit.metal);
                    b.rod(Vec3::new(h.0 + 0.9, y0 + 1.0, oz0 - 0.05), Vec3::new(h.1 - 0.9, y0 + 1.25, oz0 - 0.05), 0.012, &kit.metal);
                    continue;
                }
                if ground {
                    let bounds = Aabb::new(Vec3::new(h.0, y0 + h.2, if wall_z > 0.0 { Z1 } else { oz0 }), Vec3::new(h.1, y0 + h.3, if wall_z > 0.0 { oz1 } else { Z0 }));
                    let col = b.colliders.len();
                    b.colliders.push(bounds);
                    let z = if wall_z > 0.0 { oz1 - 0.06 } else { oz0 + 0.06 };
                    let glass = b
                        .commands
                        .spawn((
                            Mesh3d(b.meshes.add(Cuboid::new(h.1 - h.0, h.3 - h.2, 0.008))),
                            MeshMaterial3d(kit.pane.clone()),
                            Transform::from_xyz((h.0 + h.1) * 0.5, y0 + (h.2 + h.3) * 0.5, z),
                            NotShadowCaster,
                        ))
                        .id();
                    ext.panes.push((glass, col, bounds));
                } else {
                    window_fill(b, kit, rng, true, (h.0, h.1), wall_z, y0 + h.2, y0 + h.3, false);
                }
            }
        }
        for h in &west {
            window_fill(b, kit, rng, false, (h.0, h.1), WX0, y0 + h.2, y0 + h.3, ground);
        }

        // ---- wing partitions ----------------------------------------------------------
        let door = |c: f32, w: f32| (c - w / 2.0, c + w / 2.0, 0.0, DOOR_H);
        // Corridor walls with doors into each room (and the stairwell).
        let vent_hole = |side: f32| -> Vec<(f32, f32, f32, f32)> { vent_spots(k).iter().filter(|v| v.1 == side).map(|v| (v.0 - VENT_W, v.0 + VENT_W, 0.0, VENT_H)).collect() };
        let mut north_doors = vec![door(-42.0, 1.4), door(-25.0, 1.4), door(SMID, 1.6)];
        north_doors.extend(vent_hole(-1.0));
        holed_wall(b, true, WX0, X0 - T, (-CORR - PART, -CORR + PART), y0, y1, &north_doors, &|u| room_wall(u, -1.0));
        let mut south_doors = vec![door(-42.0, 1.4), door(-22.0, 1.4)];
        south_doors.extend(vent_hole(1.0));
        for &(vx, side) in vent_spots(k) {
            ext.vents.push(vent(b, kit, rng, vx, side, y0));
        }
        holed_wall(b, true, WX0, X0 - T, (CORR - PART, CORR + PART), y0, y1, &south_doors, &|u| room_wall(u, 1.0));
        // Shaft walls, through the slab to the next floor.
        b.wall(Vec3::new(SH_X0 - 0.2, y0, SH_Z0), Vec3::new(SH_X0, y0 + LEVEL, SH_Z1 + 0.2), &kit.raw);
        b.wall(Vec3::new(SH_X0 - 0.2, y0, SH_Z1), Vec3::new(SH_X1, y0 + LEVEL, SH_Z1 + 0.2), &kit.raw);
        if k == 0 {
            elevator(b, kit, rng);
            buried_stairs(b, kit, rng);
        }
        if k == 1 {
            landing_doors(b, kit, y0);
        }
        // Room dividers.
        holed_wall(b, false, Z0, -CORR - PART, (-32.0 - PART, -32.0 + PART), y0, y1, &[], &|_| room_wall(-33.0, -1.0));
        holed_wall(b, false, CORR + PART, Z1, (-32.0 - PART, -32.0 + PART), y0, y1, &[], &|_| room_wall(-33.0, 1.0));
        holed_wall(b, false, Z0, -CORR - PART, (SX0 - PART, SX0 + PART), y0, y1, &[], &|_| kit.raw.clone());

        // ---- stairs up to the next floor ------------------------------------------------
        if k + 1 < FLOORS {
            let steps = 12;
            let rise = LEVEL / 2.0 / steps as f32;
            let run = (STRIP - FLIGHT_END) / steps as f32;
            // A switchback: up the west half to a half landing, back up the east half.
            // Each step is a tread on a sloping concrete waist, open underneath, so the
            // flight above leaves full headroom over the one below.
            let waist = 0.24;
            let flights = k > 0;
            for i in 0..if flights { steps } else { 0 } {
                let top_a = y0 + rise * (i + 1) as f32;
                let za = STRIP - run * (i + 1) as f32;
                b.wall(Vec3::new(SX0 + PART, (top_a - rise - waist).max(y0), za), Vec3::new(SMID - 0.1, top_a, za + run), &kit.raw);
                let top_b = y0 + LEVEL / 2.0 + rise * (i + 1) as f32;
                let zb = FLIGHT_END + run * i as f32;
                b.wall(Vec3::new(SMID + 0.1, top_b - rise - waist, zb), Vec3::new(SX1, top_b, zb + run), &kit.raw);
            }
            if flights {
                // Half landing: a slab across the north end.
                b.wall(Vec3::new(SX0 + PART, y0 + LEVEL / 2.0 - 0.25, Z0), Vec3::new(SX1, y0 + LEVEL / 2.0, FLIGHT_END), &kit.raw);
                // Steel handrails either side of the spine wall, and along the outer walls.
                let rail = |b: &mut Builder, x: f32, y_a: f32, z_a: f32, y_b: f32, z_b: f32| {
                    b.rod(Vec3::new(x, y_a + 0.92, z_a), Vec3::new(x, y_b + 0.92, z_b), 0.022, &kit.metal);
                    for t in [0.0, 0.5, 1.0] {
                        let y = y_a + (y_b - y_a) * t;
                        let z = z_a + (z_b - z_a) * t;
                        b.rod(Vec3::new(x, y, z), Vec3::new(x, y + 0.92, z), 0.014, &kit.metal);
                    }
                };
                rail(b, SMID - 0.16, y0, STRIP, y0 + LEVEL / 2.0, FLIGHT_END);
                rail(b, SMID + 0.16, y0 + LEVEL / 2.0, FLIGHT_END, y0 + LEVEL, STRIP);
                rail(b, SX0 + PART + 0.08, y0, STRIP, y0 + LEVEL / 2.0, FLIGHT_END);
                rail(b, SX1 - 0.08, y0 + LEVEL / 2.0, FLIGHT_END, y0 + LEVEL, STRIP);
                // A painted floor number on the landing wall.
                b.deco(Cuboid::new(0.5, 0.7, 0.02).into(), &kit.rust.handle, Transform::from_xyz(SMID, y0 + LEVEL / 2.0 + 1.5, Z0 + 0.02));
            }
            // The spine wall between the two flights.
            b.wall(Vec3::new(SMID - 0.1, y0, FLIGHT_END), Vec3::new(SMID + 0.1, y0 + LEVEL - ROOF, STRIP), &kit.raw);
            // Guard route up the stairs.
            let bottom = ext.node(Vec3::new(SMID - 1.4, y0, STRIP + 0.4));
            let mid_a = ext.node(Vec3::new(SMID - 1.4, y0 + LEVEL / 2.0, (Z0 + FLIGHT_END) * 0.5));
            let mid_b = ext.node(Vec3::new(SMID + 1.4, y0 + LEVEL / 2.0, (Z0 + FLIGHT_END) * 0.5));
            let top = ext.node(Vec3::new(SMID + 1.4, y0 + LEVEL, STRIP + 0.4));
            if k > 0 {
                ext.link(bottom, mid_a);
                ext.link(mid_a, mid_b);
                ext.link(mid_b, top);
            }
            stair_nodes.push((k, bottom, top));
        }

        // ---- rooms of the wing ----------------------------------------------------------
        let wing_rooms = [
            (1, Vec3::new(WX0, y0, Z0), Vec3::new(-32.0, y1, -CORR), -42.0),
            (2, Vec3::new(-32.0, y0, Z0), Vec3::new(SX0, y1, -CORR), -25.0),
            (3, Vec3::new(WX0, y0, CORR), Vec3::new(-32.0, y1, Z1), -42.0),
            (4, Vec3::new(-32.0, y0, CORR), Vec3::new(X0 - T, y1, Z1), -22.0),
        ];
        // (On the ground floor the west end is the stairs down: the corridor stops at their head.)
        let west_end = if ground { STAIR_TOP + 0.4 } else { -49.0 };
        let mut corridor: Vec<usize> = [west_end, -42.0, -32.0, -25.0, -22.0, SMID, -13.2].iter().map(|x| ext.node(Vec3::new(*x, y0, 0.0))).collect();
        corridor.sort_by(|a, b| ext.nodes[*a].x.total_cmp(&ext.nodes[*b].x));
        for w in corridor.windows(2) {
            ext.link(w[0], w[1]);
        }
        let corridor_at = |ext: &Ext, x: f32| *corridor.iter().min_by(|a, b| (ext.nodes[**a].x - x).abs().total_cmp(&(ext.nodes[**b].x - x).abs())).unwrap();
        for (idx, min, max, door_x) in wing_rooms {
            let area = Aabb::new(min - Vec3::Y * 0.5, max);
            ext.rooms.push((format!("{} (floor {})", ROOM_NAMES[k][idx], k + 1), area));
            if !(k == 2 && idx == 2) {
                dress_room(b, kit, rng, area, ROOM_NAMES[k][idx], door_x, false);
            }
            ext.dust.push(Aabb::new(min, max));
            let inside_z = if min.z > 0.0 { 4.6 } else { -4.6 };
            let at_door = corridor_at(&ext, door_x);
            let inner = ext.node(Vec3::new(door_x, y0, inside_z));
            let far = ext.node(Vec3::new(((min.x + max.x) * 0.5 + door_x) * 0.5 + 3.0, y0, inside_z * 1.2));
            ext.link(at_door, inner);
            ext.link(inner, far);
        }
        signage(b, kit, &mut ext, k, y0, y1);
        if ground {
            ground_west = corridor_at(&ext, STAIR_TOP + 0.4);
        }
        let stair_door = corridor_at(&ext, SMID);
        corridor_ends.push((k, stair_door, corridor[corridor.len() - 1]));
        ext.dust.push(Aabb::new(Vec3::new(WX0, y0, -CORR), Vec3::new(X0, y1, CORR)));
        corridor_services(b, kit, rng, y0, y1);
        if !ground {
            hall_duct(b, kit, y1);
        } else {
            aircons(b, kit);
        }

        // Hall block above the ground floor: a ring of nodes around the collapse.
        if !ground {
            let pts = [(-10.5, 0.0), (-8.0, -4.0), (-1.0, -5.5), (4.0, -4.0), (8.5, 0.0), (8.0, 6.2), (-1.0, 6.4), (-8.0, 5.5)];
            let ids: Vec<usize> = pts.iter().map(|(x, z)| ext.node(Vec3::new(*x, y0, *z))).collect();
            for i in 0..ids.len() {
                ext.link(ids[i], ids[(i + 1) % ids.len()]);
            }
            let end = corridor[corridor.len() - 1];
            ext.link(end, ids[0]);
        } else {
            ext.hall_link = corridor[corridor.len() - 1];
        }
    }
    basement(b, kit, rng, &mut ext, ground_west);
    // Stairs join each floor's corridor to the next.
    for (k, bottom, top) in stair_nodes.clone() {
        if k == 0 {
            continue; // buried: nobody uses the ground-floor stairs
        }
        let here = corridor_ends.iter().find(|c| c.0 == k).unwrap().1;
        let above = corridor_ends.iter().find(|c| c.0 == k + 1).unwrap().1;
        ext.link(here, bottom);
        ext.link(top, above);
    }
    ext
}


/// Glass, boards or an empty frame in an upper window, with an invisible barrier so you can't fall out.
#[allow(clippy::too_many_arguments)]
fn window_fill(b: &mut Builder, kit: &Kit, rng: &mut Rng, along_x: bool, u: (f32, f32), wall: f32, y0: f32, y1: f32, barrier_only: bool) {
    let outward = if wall > 0.0 { 1.0 } else { -1.0 };
    let (w0, w1) = if outward > 0.0 { (wall, wall + T) } else { (wall - T, wall) };
    let min = if along_x { Vec3::new(u.0, y0, w0) } else { Vec3::new(w0, y0, u.0) };
    let max = if along_x { Vec3::new(u.1, y1, w1) } else { Vec3::new(w1, y1, u.1) };
    b.colliders.push(Aabb::new(min, max));
    if barrier_only {
        return;
    }
    let c = (min + max) * 0.5;
    let width = u.1 - u.0;
    let rot = if along_x { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) };
    let roll = rng.f();
    if roll < 0.35 {
        // Grimy glass, a pane or two missing.
        let panes = 3;
        for i in 0..panes {
            if rng.chance(0.3) {
                continue;
            }
            let f = (i as f32 + 0.5) / panes as f32 - 0.5;
            let off = rot * Vec3::new(f * width, 0.0, 0.0);
            b.deco(Cuboid::new(width / panes as f32 - 0.04, y1 - y0 - 0.06, 0.006).into(), &kit.glass, Transform::from_translation(c + off).with_rotation(rot));
        }
    } else if roll < 0.6 {
        // Boarded up, with gaps the light gets through.
        let n = 4 + (rng.f() * 3.0) as usize;
        for i in 0..n {
            let y = y0 + 0.15 + (y1 - y0 - 0.3) * i as f32 / (n - 1) as f32;
            let tilt = rng.range(-0.08, 0.08);
            let pos = Vec3::new(c.x, y, c.z) + rot * Vec3::new(0.0, 0.0, outward * 0.17);
            b.piece(pos, Vec3::new(width + 0.25, 0.16, 0.025), rot * Quat::from_rotation_z(tilt), &kit.wood, pos);
        }
    }
    // Otherwise the opening is empty.
    // Frame.
    for s in [-1.0, 1.0] {
        let pos = c + rot * Vec3::new(s * (width * 0.5 - 0.03), 0.0, 0.0);
        b.piece(pos, Vec3::new(0.06, y1 - y0, 0.08), rot, &kit.rust, pos);
    }
}

/// Broken teeth and bent rebar around a hole in a slab.
fn rim_teeth(b: &mut Builder, kit: &Kit, rng: &mut Rng, min: Vec2, max: Vec2, y: f32) {
    for i in 0..28 {
        let f = rng.f();
        let (pos, inward) = match i % 4 {
            0 => (Vec3::new(min.x.lerp(max.x, f), y, min.y), Vec3::Z),
            1 => (Vec3::new(min.x.lerp(max.x, f), y, max.y), Vec3::NEG_Z),
            2 => (Vec3::new(min.x, y, min.y.lerp(max.y, f)), Vec3::X),
            _ => (Vec3::new(max.x, y, min.y.lerp(max.y, f)), Vec3::NEG_X),
        };
        let depth = rng.range(0.1, 0.45);
        let yaw = Quat::from_rotation_arc(Vec3::Z, inward);
        let droop = Quat::from_axis_angle(yaw * Vec3::X, rng.range(0.0, 0.4));
        b.piece(pos + inward * depth * 0.45, Vec3::new(rng.range(0.2, 0.6), ROOF * rng.range(0.5, 1.0), depth), droop * yaw, &kit.raw, pos);
        if rng.chance(0.5) {
            let end = pos + inward * rng.range(0.3, 0.9) - Vec3::Y * rng.range(0.2, 0.8);
            b.rod(pos, end, 0.007, &kit.rebar);
        }
    }
}

/// Whether a spot on a corridor wall (side -1 north, 1 south) is solid wall: not a doorway or a vent.
pub(crate) fn wall_clear(y0: f32, x: f32, side: f32, half: f32) -> bool {
    let k = (y0 / LEVEL).round() as usize;
    let doors: &[f32] = if side < 0.0 { &[-42.0, -25.0, SMID] } else { &[-42.0, -22.0] };
    doors.iter().all(|d| (x - d).abs() > 0.9 + half) && vent_spots(k).iter().all(|(vx, s)| *s != side || (x - vx).abs() > VENT_W + 0.15 + half)
}

/// Junk, damage and graffiti for a room.
#[allow(clippy::too_many_arguments)]
fn dress_room(b: &mut Builder, kit: &Kit, rng: &mut Rng, area: Aabb, name: &str, door_x: f32, open_hall: bool) {
    let (min, max) = (area.min + Vec3::new(0.6, 0.5, 0.6), area.max - Vec3::new(0.6, 0.0, 0.6));
    let y = min.y;
    // Anywhere on the floor, but not inside the lift shaft.
    let rand_floor = |rng: &mut Rng| loop {
        let p = Vec3::new(rng.range(min.x, max.x), y, rng.range(min.z, max.z));
        let k = ((y + 0.6) / LEVEL).round() as usize;
        let in_vent = vent_spots(k).iter().any(|(vx, side)| (p.x - vx).abs() < VENT_W + 0.6 && p.z * side > CORR - 0.2 && p.z * side < CORR + VENT_DEPTH + 0.8);
        if !in_vent && !(p.x > SHAFT.min.x - 0.5 && p.x < SHAFT.max.x + 0.5 && p.z > SHAFT.min.z - 0.6 && p.z < SHAFT.max.z + 0.5) {
            break p;
        }
    };
    // Rubble and fallen concrete.
    for _ in 0..(if open_hall { 40 } else { 22 }) {
        let p = rand_floor(rng);
        let s = rng.range(0.06, 0.35);
        let rock = kit.rocks[(rng.f() * kit.rocks.len() as f32) as usize % kit.rocks.len()].clone();
        b.commands.spawn((Mesh3d(rock), MeshMaterial3d(kit.rubble.clone()), Transform::from_translation(p + Vec3::Y * s * 0.25).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))).with_scale(Vec3::splat(s))));
    }
    // Paper everywhere.
    for _ in 0..30 {
        let p = rand_floor(rng) + Vec3::Y * 0.008;
        let m = kit.paper[(rng.f() * kit.paper.len() as f32) as usize % kit.paper.len()].clone();
        b.commands.spawn((Mesh3d(kit.paper_mesh.clone()), MeshMaterial3d(m), Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28))), NotShadowCaster));
    }
    // Floor and ceiling surfaces: tiles or bare damaged concrete underfoot, peeling
    // paint overhead (thin world-mapped skins, kept clear of the lift shaft and the
    // hall's collapse).
    let mut holes = vec![(Vec2::new(SHAFT.min.x - 0.1, SHAFT.min.z - 0.1), Vec2::new(SHAFT.max.x + 0.1, SHAFT.max.z + 0.1))];
    if open_hall {
        holes.push((Vec2::new(-4.0, 0.5), Vec2::new(1.5, 5.0)));
    }
    let floor_y = area.min.y + 0.5;
    // Some rooms keep the cracked floor; the rest get the damaged concrete scan.
    let new_floor = rng.chance(0.85);
    let under = &kit.floors[(rng.f() * kit.floors.len() as f32) as usize % kit.floors.len()];
    for (lo, hi) in cut(Vec2::new(area.min.x, area.min.z), Vec2::new(area.max.x, area.max.z), &holes) {
        let size = Vec3::new(hi.x - lo.x, 0.004, hi.y - lo.y);
        if size.x < 0.05 || size.z < 0.05 {
            continue;
        }
        let c = Vec3::new((lo.x + hi.x) * 0.5, floor_y + 0.002, (lo.y + hi.y) * 0.5);
        let m = crate::world::box_mesh(size, c, 1.0 / under.tile);
        if new_floor {
            let e = b.deco(m, &under.handle, Transform::from_translation(c));
            b.commands.entity(e).insert(NotShadowCaster);
        }
        let c = Vec3::new(c.x, area.max.y - 0.004, c.z);
        let m = crate::world::box_mesh(size, c, 1.0 / kit.ceiling.tile);
        let e = b.deco(m, &kit.ceiling.handle, Transform::from_translation(c));
        b.commands.entity(e).insert(NotShadowCaster);
    }
    let y = floor_y + 0.004;
    let props = &kit.props;
    let spin = |rng: &mut Rng| rng.range(0.0, std::f32::consts::TAU);
    let rot_y = |a: f32| Quat::from_rotation_y(a);
    // Furniture, laid out for what the room was for (rooms.rs).
    rooms::furnish(b, kit, rng, area, name, door_x, open_hall);
    // Clutter.
    for _ in 0..(if open_hall { 14 } else { 7 }) {
        let p = Vec3::new(rand_floor(rng).x, y, rand_floor(rng).z);
        let at = Transform::from_translation(p).with_rotation(rot_y(spin(rng)));
        match (rng.f() * 8.0) as i32 {
            0 => prop(b, &props.cardboard, at, Vec2::new(0.19, 0.26), 0.34, true),
            1 => prop(b, &props.crate_, at, Vec2::new(0.24, 0.13), 0.27, true),
            2 => prop(b, &props.can, at, Vec2::ZERO, 0.0, false),
            3 => {
                let t = if rng.chance(0.5) { Transform::from_translation(p + Vec3::Y * 0.035).with_rotation(at.rotation * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)) } else { at };
                prop(b, &props.bleach, t, Vec2::ZERO, 0.0, false)
            }
            4 => prop(b, &props.medkit, at, Vec2::ZERO, 0.0, false),
            5 => prop(b, &props.clipboard, at, Vec2::ZERO, 0.0, false),
            6 => prop(b, &props.binder, at, Vec2::ZERO, 0.0, false),
            7 => {
                let t = Transform::from_translation(p + Vec3::Y * 0.06).with_rotation(at.rotation * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
                prop(b, &props.broom, t, Vec2::ZERO, 0.0, false)
            }
            8 => {
                // A stack of cement bags left by whoever started the repairs.
                let n = 1 + (rng.f() * 3.0) as usize;
                for i in 0..n {
                    let t = Transform::from_translation(p + Vec3::Y * (i as f32 * 0.17)).with_rotation(at.rotation * rot_y(rng.range(-0.25, 0.25)));
                    prop(b, &props.cement, t, if i == 0 { Vec2::new(0.23, 0.35) } else { Vec2::ZERO }, n as f32 * 0.17, i == 0);
                }
            }
            9 => prop(b, &props.trashbag, at, Vec2::new(0.25, 0.22), 0.5, true),
            10 => {
                // Crutches dropped flat on the floor.
                let t = Transform::from_translation(p + Vec3::Y * 0.16).with_rotation(at.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
                prop(b, &props.crutches, t, Vec2::ZERO, 0.0, false)
            }
            _ => {
                for _ in 0..(1 + (rng.f() * 3.0) as usize) {
                    let o = Vec3::new(rng.range(-0.3, 0.3), 0.012, rng.range(-0.3, 0.3));
                    prop(b, &props.tape, Transform::from_translation(p + o).with_rotation(rot_y(spin(rng))), Vec2::ZERO, 0.0, false);
                }
            }
        }
    }
    // Dead lamps hanging from the ceiling.
    for _ in 0..(if open_hall { 3 } else { 1 }) {
        let p = rand_floor(rng);
        prop(b, &props.lamp, Transform::from_translation(Vec3::new(p.x, area.max.y - 0.01, p.z)).with_rotation(rot_y(spin(rng))), Vec2::ZERO, 0.0, false);
    }
    // Chunks of ceiling on the floor.
    for _ in 0..(if open_hall { 5 } else { 2 }) {
        let p = rand_floor(rng);
        let s = Vec3::new(rng.range(0.5, 1.4), rng.range(0.08, 0.2), rng.range(0.4, 1.1));
        b.piece(p + Vec3::Y * s.y * 0.5, s, Quat::from_rotation_y(rng.range(0.0, 6.28)) * Quat::from_rotation_x(rng.range(-0.15, 0.15)), &kit.raw, p);
    }
    // Leak stains on the ceiling, mould and tags on the walls.
    let ceil = area.max.y - 0.01;
    for _ in 0..3 {
        let p = Vec3::new(rng.range(min.x, max.x), ceil, rng.range(min.z, max.z));
        let m = kit.stains[(rng.f() * kit.stains.len() as f32) as usize % kit.stains.len()].clone();
        let s = rng.range(1.0, 2.6);
        b.commands.spawn((Mesh3d(b.meshes.add(Rectangle::new(s, s))), MeshMaterial3d(m), Transform::from_translation(p).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), NotShadowCaster));
    }
    let walls = [
        (Vec3::new(0.0, 0.0, area.min.z + 0.02), Vec3::Z, true),
        (Vec3::new(0.0, 0.0, area.max.z - 0.02), Vec3::NEG_Z, true),
        (Vec3::new(area.min.x + 0.02 + PART, 0.0, 0.0), Vec3::X, false),
        (Vec3::new(area.max.x - 0.02 - PART, 0.0, 0.0), Vec3::NEG_X, false),
    ];
    let north = area.max.z < 0.0;
    let k = ((y + 0.6) / LEVEL).round() as usize;
    for i in 0..5 {
        if open_hall {
            break;
        }
        // Not on the window wall, not over a doorway or vent, not on the lift shaft.
        let pick = (rng.f() * 3.0) as usize;
        let (base, n, along_x) = match pick {
            0 => walls[if north { 1 } else { 0 }],
            1 => walls[2],
            _ => walls[3],
        };
        let mut p = base;
        if along_x {
            p.x = rng.range(min.x, max.x);
            if (p.x - door_x).abs() < 1.6 || vent_spots(k).iter().any(|(vx, side)| (*side < 0.0) == north && (p.x - vx).abs() < 1.4) {
                continue;
            }
        } else {
            p.z = rng.range(min.z, max.z);
            if p.z > SHAFT.min.z - 1.2 && p.z < SHAFT.max.z + 1.2 && p.x > SHAFT.min.x - 1.0 {
                continue;
            }
        }
        p.y = y + rng.range(0.5, 2.2);
        let (m, size) = if i < 3 {
            (kit.tags[(rng.f() * kit.tags.len() as f32) as usize % kit.tags.len()].clone(), Vec2::new(rng.range(0.7, 1.6), 0.0))
        } else {
            (kit.moulds[(rng.f() * kit.moulds.len() as f32) as usize % kit.moulds.len()].clone(), Vec2::new(rng.range(0.8, 1.8), 0.0))
        };
        let size = if i < 3 { Vec2::new(size.x, size.x * 0.375) } else { Vec2::new(size.x, size.x * 0.8) };
        let rot = Quat::from_rotation_y(n.x.atan2(n.z));
        b.commands.spawn((Mesh3d(b.meshes.add(Rectangle::new(size.x, size.y))), MeshMaterial3d(m), Transform::from_translation(p + n * 0.006).with_rotation(rot), NotShadowCaster));
    }
}


/// The lift car, stuck at the ground floor with its doors forced: a roof hatch
/// you can push open and climb through, then a service ladder up the shaft wall
/// to the first floor's landing. Above that the ladder has torn away.
fn elevator(b: &mut Builder, kit: &Kit, rng: &mut Rng) {
    let m = &kit.metal;
    let (x0, x1, z0, z1, top) = (SH_X0 + 0.05, SH_X1 - 0.05, SH_Z0 + 0.06, SH_Z1 - 0.06, 2.5);
    // Floor, back, sides, front either side of the doorway, header.
    b.wall(Vec3::new(x0, 0.0, z0), Vec3::new(x1, 0.08, z1), &kit.grate);
    b.solid(Vec3::new(x0, 0.0, z1 - 0.04), Vec3::new(x1, top, z1), m);
    b.solid(Vec3::new(x0, 0.0, z0), Vec3::new(x0 + 0.04, top, z1), m);
    b.solid(Vec3::new(x0, 0.0, z0), Vec3::new(x1, top, z0 + 0.04), m);
    // Front, facing the hall: the doorway between.
    b.solid(Vec3::new(x1 - 0.04, 0.0, z0), Vec3::new(x1, top, SH_DOOR.0), m);
    b.solid(Vec3::new(x1 - 0.04, 0.0, SH_DOOR.1), Vec3::new(x1, top, z1), m);
    b.solid(Vec3::new(x1 - 0.04, 2.2, SH_DOOR.0), Vec3::new(x1, top, SH_DOOR.1), m);
    // Car doors, jammed half open.
    for (a, c) in [(SH_DOOR.0 - 0.02, SH_DOOR.0 + 0.3), (SH_DOOR.1 - 0.28, SH_DOOR.1 + 0.02)] {
        b.deco(Cuboid::new(0.03, 2.15, c - a).into(), m, Transform::from_xyz(x1 - 0.08, 1.1, (a + c) * 0.5));
    }
    // Inside: handrail, the button panel, a dead light, rubbish on the floor.
    b.rod(Vec3::new(x0 + 0.3, 0.95, z1 - 0.1), Vec3::new(x1 - 0.3, 0.95, z1 - 0.1), 0.018, m);
    b.deco(Cuboid::new(0.02, 0.5, 0.18).into(), m, Transform::from_xyz(x1 - 0.05, 1.25, SH_DOOR.0 - 0.3));
    for k in 0..4 {
        b.deco(Cylinder::new(0.016, 0.01).into(), &kit.metal, Transform::from_xyz(x1 - 0.065, 1.08 + k as f32 * 0.09, SH_DOOR.0 - 0.3).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
    }
    b.deco(Cuboid::new(0.6, 0.04, 0.25).into(), m, Transform::from_xyz((x0 + x1) * 0.5 + 0.4, top - 0.06, (z0 + z1) * 0.5 - 0.5));
    for _ in 0..8 {
        let p = Vec3::new(rng.range(x0 + 0.2, x1 - 0.2), 0.085, rng.range(z0 + 0.3, z1 - 0.2));
        let t = Transform::from_translation(p).with_scale(Vec3::splat(rng.range(0.04, 0.12)));
        b.commands.spawn((Mesh3d(kit.rocks[rng.below(kit.rocks.len())].clone()), MeshMaterial3d(kit.rubble.clone()), t));
    }

    // Ceiling with the hatch hole.
    let (hx0, hx1, hz0, hz1) = (-13.9, -13.15, 2.45, 3.2);
    let ceil = |b: &mut Builder, a: Vec3, c: Vec3| {
        let e = b.solid(a, c, m);
        b.commands.entity(e).insert(crate::ending::CarRoof);
    };
    ceil(b, Vec3::new(x0, top, z0), Vec3::new(hx0, top + 0.08, z1));
    ceil(b, Vec3::new(hx1, top, z0), Vec3::new(x1, top + 0.08, z1));
    ceil(b, Vec3::new(hx0, top, z0), Vec3::new(hx1, top + 0.08, hz0));
    ceil(b, Vec3::new(hx0, top, hz1), Vec3::new(hx1, top + 0.08, z1));
    // The hatch: hinged on its east edge; a collider over the hole until it's open.
    let hinge = b.commands.spawn((Transform::from_xyz(hx1, top + 0.08, (hz0 + hz1) * 0.5), Visibility::default())).id();
    let panel = b.commands.spawn((crate::ending::CarRoof, Mesh3d(b.meshes.add(Cuboid::new(hx1 - hx0, 0.03, hz1 - hz0))), MeshMaterial3d(m.clone()), Transform::from_xyz(-(hx1 - hx0) * 0.5, 0.0, 0.0))).id();
    b.commands.entity(hinge).add_child(panel);
    let hatch_col = b.colliders.len();
    b.colliders.push(Aabb::new(Vec3::new(hx0, top, hz0), Vec3::new(hx1, top + 0.08, hz1)));
    // On the roof: the crosshead and hoist cables running up into the dark.
    b.deco(Cuboid::new(x1 - x0, 0.14, 0.16).into(), &kit.rust.handle, Transform::from_xyz((x0 + x1) * 0.5, top + 0.15, z1 - 0.45));
    for dx in [-0.3, -0.1, 0.1, 0.3] {
        let x = (x0 + x1) * 0.5 + dx;
        b.rod(Vec3::new(x, top + 0.2, z1 - 0.45), Vec3::new(x, LEVEL * FLOORS as f32 - 0.5, z1 - 0.45), 0.008, &kit.metal);
    }

    // Service ladder on the back (west) wall, from the car roof to just above the first floor.
    let lx = SH_X0 + 0.06;
    let (lz0, lz1) = (2.3, 2.76);
    let ladder_top = LEVEL + 1.45;
    for z in [lz0, lz1] {
        b.rod(Vec3::new(lx, top + 0.08, z), Vec3::new(lx, ladder_top, z), 0.016, &kit.rust.handle);
        // Torn off above: a bent stub.
        b.rod(Vec3::new(lx, ladder_top, z), Vec3::new(lx + 0.18, ladder_top + 0.3, z + (z - 2.53) * 0.6), 0.016, &kit.rust.handle);
    }
    let mut y = top + 0.35;
    while y < ladder_top {
        b.rod(Vec3::new(lx, y, lz0), Vec3::new(lx, y, lz1), 0.012, &kit.rust.handle);
        y += 0.3;
    }
    // A length of the old ladder still hangs from one bolt much higher up.
    let hang = Vec3::new(lx + 0.1, LEVEL * 2.0 + 1.2, 2.53);
    for (dz, tilt) in [(-0.23, 0.25), (0.23, 0.25)] {
        b.rod(hang + Vec3::new(0.0, 0.0, dz), hang + Vec3::new(0.5 * tilt, -1.6, dz + 0.1), 0.016, &kit.rust.handle);
    }
    let zone = Aabb::new(Vec3::new(SH_X0, top - 0.4, lz0 - 0.15), Vec3::new(SH_X0 + 0.7, ladder_top - 0.55, lz1 + 0.15));
    b.commands.insert_resource(crate::world::Ladders(vec![zone]));

    // What the story needs to drive the hatch and the climb.
    let hatch_bounds = Aabb::new(Vec3::new(hx0 - 0.1, top - 0.3, hz0 - 0.1), Vec3::new(hx1 + 0.1, top + 0.4, hz1 + 0.1));
    let hatch_prompt = b
        .commands
        .spawn((
            Transform::from_translation(hatch_bounds.min),
            crate::interact::Interactable { prompt: "Push the hatch open".into(), bounds: hatch_bounds, action: crate::interact::Action::Story(crate::story::StoryAction::Hatch) },
        ))
        .id();
    let door_bounds = Aabb::new(Vec3::new(SH_X0 + 0.8, LEVEL, SH_DOOR.0), Vec3::new(X0 + 0.4, LEVEL + 2.2, SH_DOOR.1));
    let ladder_prompt = b
        .commands
        .spawn((
            Transform::from_translation(door_bounds.min),
            crate::interact::Interactable { prompt: "Climb down the ladder".into(), bounds: door_bounds, action: crate::interact::Action::Story(crate::story::StoryAction::ShaftLadder) },
        ))
        .id();
    // Ground floor landing doors, shut: pried open once you know the stairs are gone.
    let mut doors = [Entity::PLACEHOLDER; 2];
    for (i, (a, c)) in [(SH_DOOR.0, (SH_DOOR.0 + SH_DOOR.1) * 0.5), ((SH_DOOR.0 + SH_DOOR.1) * 0.5, SH_DOOR.1)].into_iter().enumerate() {
        doors[i] = b.deco(Cuboid::new(0.04, 2.18, c - a - 0.005).into(), &kit.rust.handle, Transform::from_xyz(X0 + 0.03, 1.1, (a + c) * 0.5));
    }
    let door_col = b.colliders.len();
    b.colliders.push(Aabb::new(Vec3::new(X0 - T, 0.0, SH_DOOR.0), Vec3::new(X0 + 0.06, 2.2, SH_DOOR.1)));
    let lift_doors = Aabb::new(Vec3::new(X0 - T, 0.0, SH_DOOR.0 - 0.1), Vec3::new(X0 + 0.12, 2.2, SH_DOOR.1 + 0.1));
    let door_prompt = b
        .commands
        .spawn((
            Transform::from_translation(lift_doors.min),
            crate::interact::Interactable { prompt: "Pry the lift doors open".into(), bounds: lift_doors, action: crate::interact::Action::Story(crate::story::StoryAction::LiftDoors) },
        ))
        .id();
    b.commands.insert_resource(crate::story::Elevator {
        doors,
        door_col,
        door_prompt,
        doors_open: false,
        hinge,
        hatch_col,
        hatch_open: false,
        hatch_prompt,
        ladder_prompt,
        car_floor: Vec3::new((hx0 + hx1) * 0.5, 0.08, (hz0 + hz1) * 0.5),
        roof: Vec3::new(-14.45, top + 0.09, 1.75),
        ladder_top: Vec3::new(SH_X0 + 0.35, LEVEL - 0.1, (lz0 + lz1) * 0.5),
        landing: Vec3::new(X0 + 0.9, LEVEL, (SH_DOOR.0 + SH_DOOR.1) * 0.5),
    });
}

/// The lift doors on the floors above: shut, rusted in place, a dead call button.
fn shut_lift_doors(b: &mut Builder, kit: &Kit, y0: f32) {
    let mid = (SH_DOOR.0 + SH_DOOR.1) * 0.5;
    for (a, c) in [(SH_DOOR.0, mid), (mid, SH_DOOR.1)] {
        b.deco(Cuboid::new(0.04, 2.18, c - a - 0.006).into(), &kit.rust.handle, Transform::from_xyz(X0 - 0.06, y0 + 1.1, (a + c) * 0.5));
    }
    b.colliders.push(Aabb::new(Vec3::new(X0 - T, y0, SH_DOOR.0), Vec3::new(X0, y0 + 2.2, SH_DOOR.1)));
    // Frame, sill, the floor-number plate and the call button.
    b.deco(Cuboid::new(0.06, 0.1, SH_DOOR.1 - SH_DOOR.0 + 0.2).into(), &kit.metal, Transform::from_xyz(X0 + 0.01, y0 + 2.25, mid));
    for z in [SH_DOOR.0 - 0.05, SH_DOOR.1 + 0.05] {
        b.deco(Cuboid::new(0.06, 2.3, 0.1).into(), &kit.metal, Transform::from_xyz(X0 + 0.01, y0 + 1.15, z));
    }
    b.deco(Cuboid::new(0.14, 0.03, SH_DOOR.1 - SH_DOOR.0).into(), &kit.metal, Transform::from_xyz(X0 + 0.02, y0 + 0.015, mid));
    b.deco(Cuboid::new(0.02, 0.18, 0.1).into(), &kit.metal, Transform::from_xyz(X0 + 0.02, y0 + 1.2, SH_DOOR.1 + 0.35));
}

/// The first floor's lift doors: forced apart, a gap to squeeze through.
fn landing_doors(b: &mut Builder, kit: &Kit, y0: f32) {
    for (a, c) in [(SH_DOOR.0 - 0.02, SH_DOOR.0 + 0.25), (SH_DOOR.1 - 0.25, SH_DOOR.1 + 0.02)] {
        b.deco(Cuboid::new(0.04, 2.18, c - a).into(), &kit.metal, Transform::from_xyz(X0 - T - 0.03, y0 + 1.1, (a + c) * 0.5));
    }
    // Sill and frame.
    b.deco(Cuboid::new(0.14, 0.03, SH_DOOR.1 - SH_DOOR.0).into(), &kit.metal, Transform::from_xyz(X0 - T * 0.5, y0 + 0.015, (SH_DOOR.0 + SH_DOOR.1) * 0.5));
}

/// The ground-floor stairs: the flights above came down. Slabs and rubble fill the
/// stairwell to just under the first floor; there's no way up here.
fn buried_stairs(b: &mut Builder, kit: &Kit, rng: &mut Rng) {
    let (x0, x1) = (SX0 + PART, SX1);
    // Solid as far as anyone's concerned.
    b.invisible(Vec3::new(x0, 0.0, Z0), Vec3::new(x1, LEVEL - 0.25, STRIP + 0.2));
    // The mound itself: rough concrete heaped to the ceiling at the back, spilling forward.
    for i in 0..60 {
        let z = rng.range(Z0, STRIP + 0.3);
        let depth = ((STRIP + 0.3 - z) / (STRIP + 0.3 - Z0)).clamp(0.0, 1.0);
        let h = (0.6 + depth * (LEVEL - 0.9)) * rng.range(0.75, 1.0);
        let x = rng.range(x0 + 0.3, x1 - 0.3);
        let s = Vec3::new(rng.range(0.8, 1.8), rng.range(0.5, 1.1), rng.range(0.7, 1.5));
        let c = Vec3::new(x, (h - s.y * 0.4).max(s.y * 0.4), z);
        let rot = Quat::from_euler(EulerRot::YXZ, rng.range(0.0, 3.1), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5));
        let mat = if i % 3 == 0 { &kit.raw } else { &kit.floor };
        b.deco(Cuboid::new(s.x, s.y, s.z).into(), &mat.handle, Transform::from_translation(c).with_rotation(rot));
    }
    // Fallen slabs leaning every which way.
    for i in 0..7 {
        let c = Vec3::new(rng.range(x0 + 0.8, x1 - 0.8), 0.6 + i as f32 * 0.55, rng.range(Z0 + 1.0, STRIP - 0.6));
        let size = Vec3::new(rng.range(1.6, 3.2), 0.22, rng.range(1.4, 2.8));
        b.piece(c, size, Quat::from_euler(EulerRot::YXZ, rng.range(0.0, 3.1), rng.range(-0.7, 0.7), rng.range(-0.6, 0.6)), &kit.raw, c);
        if rng.chance(0.7) {
            let end = c + Vec3::new(rng.range(-0.6, 0.6), rng.range(0.2, 0.7), rng.range(-0.6, 0.6));
            b.polyline(&[c, (c + end) * 0.5 + Vec3::Y * 0.1, end], 0.008, &kit.rebar);
        }
    }
    // A spill of chunks out of the stairwell door into the corridor.
    for _ in 0..70 {
        let p = Vec3::new(rng.range(x0, x1), 0.0, rng.range(STRIP - 1.0, -CORR + 0.6));
        let h = (1.0 - (p.z - STRIP + 1.0) / 2.6).clamp(0.0, 1.0);
        let s = rng.range(0.08, 0.35);
        let t = Transform::from_translation(p + Vec3::Y * h * rng.range(0.0, 1.2)).with_rotation(rng.rot()).with_scale(Vec3::splat(s));
        b.commands.spawn((Mesh3d(kit.rocks[rng.below(kit.rocks.len())].clone()), MeshMaterial3d(kit.rubble.clone()), t));
    }
    b.invisible(Vec3::new(x0, 0.0, STRIP - 0.2), Vec3::new(x1, 0.7, STRIP + 0.6));
}

/// A vent: an opening low in the corridor wall at `x` (`side` -1 north, +1 south),
/// a sheet-metal duct running back into the room behind, and its grille lying
/// on the corridor floor where someone pulled it off.
fn vent(b: &mut Builder, kit: &Kit, rng: &mut Rng, x: f32, side: f32, y0: f32) -> Vent {
    let wall = side * (CORR + PART); // the room-side face of the corridor wall
    let back = side * (CORR + PART + VENT_DEPTH);
    let (z_a, z_b) = (wall.min(back), wall.max(back));
    let t = 0.05;
    // Top, sides, back, and a floor pan.
    b.wall(Vec3::new(x - VENT_W - t, y0 + VENT_H, z_a), Vec3::new(x + VENT_W + t, y0 + VENT_H + t, z_b), &kit.duct);
    b.wall(Vec3::new(x - VENT_W - t, y0, z_a), Vec3::new(x - VENT_W, y0 + VENT_H, z_b), &kit.duct);
    b.wall(Vec3::new(x + VENT_W, y0, z_a), Vec3::new(x + VENT_W + t, y0 + VENT_H, z_b), &kit.duct);
    let (bz0, bz1) = if side > 0.0 { (back - t, back) } else { (back, back + t) };
    b.wall(Vec3::new(x - VENT_W, y0, bz0), Vec3::new(x + VENT_W, y0 + VENT_H, bz1), &kit.duct);
    b.piece(Vec3::new(x, y0 + 0.01, (z_a + z_b) * 0.5), Vec3::new(VENT_W * 2.0, 0.02, VENT_DEPTH), Quat::IDENTITY, &kit.duct, Vec3::new(x, 0.0, 0.0));
    // A steel frame round the opening, on the corridor side.
    let face = side * (CORR - PART) - side * 0.01;
    for (cx, w, cy, h) in [(x, VENT_W * 2.0 + 0.12, VENT_H + 0.03, 0.06), (x - VENT_W - 0.03, 0.06, VENT_H * 0.5, VENT_H + 0.06), (x + VENT_W + 0.03, 0.06, VENT_H * 0.5, VENT_H + 0.06)] {
        b.deco(Cuboid::new(w, h, 0.03).into(), &kit.metal, Transform::from_xyz(cx, y0 + cy, face));
    }
    // The grille, pulled off and left against the wall beside the opening.
    let gx = x + if rng.chance(0.5) { 1.0 } else { -1.0 };
    let grille = b.commands.spawn((Transform::from_xyz(gx, y0 + 0.36, face - side * 0.12).with_rotation(Quat::from_rotation_x(side * 0.22)), Visibility::default())).id();
    let frame = b.deco(Cuboid::new(VENT_W * 2.0, VENT_H, 0.02).into(), &kit.metal, Transform::from_xyz(0.0, 0.0, side * 0.012));
    b.commands.entity(grille).add_child(frame);
    for i in 0..8 {
        let slat = b.deco(Cuboid::new(VENT_W * 2.0 - 0.06, 0.035, 0.05).into(), &kit.metal, Transform::from_xyz(0.0, -VENT_H * 0.4 + i as f32 * VENT_H * 0.8 / 7.0, -side * 0.01).with_rotation(Quat::from_rotation_x(0.6)));
        b.commands.entity(grille).add_child(slat);
    }
    let bounds = Aabb::new(Vec3::new(x - VENT_W, y0, side * (CORR - PART) - side * 0.25), Vec3::new(x + VENT_W, y0 + VENT_H, wall));
    Vent {
        mouth: Vec3::new(x, y0, side * (CORR - 0.55)),
        eye: Vec3::new(x, y0 + 0.42, side * (CORR + PART + 0.75)),
        // Looking back out toward the corridor: facing -side along z.
        yaw: if side > 0.0 { 0.0 } else { std::f32::consts::PI },
        bounds,
    }
}

/// Two risers from floor to ceiling in a room corner: a steel one with a valve
/// and a grey plastic drain beside it.
fn risers(b: &mut Builder, props: &Props, at: Vec3, ceiling: f32) {
    let mut y = at.y;
    while y < ceiling - 0.05 {
        let (piece, len) = if ceiling - y >= 2.0 { (&props.riser, 2.0) } else { (&props.riser_short, 0.6) };
        place(b, piece, Transform::from_translation(Vec3::new(at.x, y, at.z)), false);
        y += len;
    }
    place(b, &props.valve, Transform::from_translation(Vec3::new(at.x, at.y + 1.1, at.z)).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)), false);
    let mut y = at.y;
    while y < ceiling - 0.05 {
        place(b, &props.riser_pvc, Transform::from_translation(Vec3::new(at.x - 0.18, y, at.z)), false);
        y += 2.0;
    }
    b.colliders.push(Aabb { min: Vec3::new(at.x - 0.25, at.y, at.z - 0.08), max: Vec3::new(at.x + 0.06, ceiling, at.z + 0.08) });
}

/// The corridor's services under the ceiling: a big rectangular air duct hung
/// on wires down one side (a length of it sagging, one length fallen), and a
/// run of small steel and plastic pipes on brackets along the other wall.
fn corridor_services(b: &mut Builder, kit: &Kit, rng: &mut Rng, y0: f32, y1: f32) {
    let props = &kit.props;
    let along_x = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let (zd, yd) = (0.48, y1 - 0.27);
    let n = ((-14.6 - -50.0) / 1.8) as usize;
    let (sag, fallen) = (usize::MAX - 1, usize::MAX);
    for i in 0..n {
        let x = -50.0 + i as f32 * 1.8;
        if i == fallen {
            // Down on the floor, at an angle across the corridor.
            let c = Vec3::new(x + 0.9, y0 + 0.25, rng.range(-0.25, 0.25));
            let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 + rng.range(-0.5, 0.5)) * Quat::from_rotation_z(rng.range(-0.3, 0.3));
            place(b, &props.duct, Transform::from_translation(c - rot * Vec3::Z * 0.9).with_rotation(rot), true);
            b.colliders.push(Aabb { min: c - Vec3::new(0.85, 0.25, 0.55), max: c + Vec3::new(0.85, 0.27, 0.55) });
            continue;
        }
        let t = if i == sag {
            // Torn off its hanger at one end and swinging down.
            Transform::from_xyz(x, yd, zd).with_rotation(along_x * Quat::from_rotation_x(-0.32))
        } else {
            Transform::from_xyz(x, yd, zd).with_rotation(along_x)
        };
        place(b, &props.duct, t, true);
        {
            place(b, &props.duct_wire, Transform::from_xyz(x + 0.1, yd, zd).with_rotation(along_x), false);
        }
        if i % 4 == 2 && i != sag {
            // A grille on the duct's side.
            place(b, &props.duct_vent, Transform::from_xyz(x + 0.9, yd, zd - 0.36).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)), false);
        }
    }
    // The old strip lights down the corridor ceiling: dead, some hanging loose.
    let mut x = -49.0;
    while x < -14.0 {
        if rng.chance(0.85) {
            let hang = Quat::IDENTITY;
            prop(b, &props.tube_light, Transform::from_xyz(x, y1 - 0.01, 0.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * hang), Vec2::ZERO, 0.0, false);
            if hang == Quat::IDENTITY && rng.chance(0.2) {
                crate::hazards::flicker_light(b.commands, Vec3::new(x, y1 - 0.15, 0.0), rng.below(1 << 30) as u64);
            }
        }
        x += 4.0;
    }
    // Caged lamps over the doors, a payphone on the wall.
    let mut x = -46.0;
    while x < -16.0 {
        prop(b, &props.wall_lamp, Transform::from_xyz(x, y1 - 0.7, CORR - PART - 0.01).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)), Vec2::ZERO, 0.0, false);
        x += 8.0;
    }
    prop(b, &props.payphone, Transform::from_xyz(-38.0, y0 + 0.95, -CORR + PART + 0.01), Vec2::ZERO, 0.0, false);
    // A fuse box or two on the corridor wall.
    for fx in [-44.5, -27.5] {
        prop(b, &props.fuse_box, Transform::from_xyz(fx, y0 + 0.9, CORR - PART - 0.22).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)).with_scale(Vec3::splat(0.8)), Vec2::ZERO, 0.0, false);
    }
    // Fire extinguishers on the wall every so often (a couple long gone).
    let mut x = -47.0;
    while x < -16.0 {
        if rng.chance(0.7) && wall_clear(y0, x, -1.0, 0.5) {
            prop(b, &props.extinguisher, Transform::from_xyz(x, y0 + 0.45, -CORR + PART + 0.13), Vec2::ZERO, 0.0, false);
        }
        x += 9.5;
    }
    // Pipes on the far wall.
    let zw = -CORR + PART;
    let mut x = -50.5;
    while x < -15.0 {
        for (dy, pvc) in [(0.16, false), (0.29, false), (0.43, true)] {
            let piece = if pvc { &props.thin_pvc } else { &props.thin_pipe };
            place(b, piece, Transform::from_xyz(x, y1 - dy, zw + 0.1), false);
            place(b, &props.thin_support, Transform::from_xyz(x + 0.3, y1 - dy, zw), false);
        }
        x += 2.0;
    }
}

/// A round duct across the back of the hall block, on straps.
fn hall_duct(b: &mut Builder, kit: &Kit, y1: f32) {
    let props = &kit.props;
    let along_x = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let (z, y) = (-6.3, y1 - 0.26);
    let mut x = -9.6;
    while x < 10.0 {
        place(b, &props.round_duct, Transform::from_xyz(x, y, z).with_rotation(along_x), true);
        place(b, &props.round_brace, Transform::from_xyz(x + 0.2, y, z).with_rotation(along_x), false);
        x += 1.42;
    }
}

/// Air-conditioning units on the ground outside the wing, between the windows.
pub fn aircons(b: &mut Builder, kit: &Kit) {
    for x in [-44.0, -36.0, -28.0] {
        let z = Z1 + T + 0.24;
        prop(b, &kit.props.aircon, Transform::from_xyz(x, 0.32, z), Vec2::new(0.9, 0.2), 0.93, true);
    }
}
