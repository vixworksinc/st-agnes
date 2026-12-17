//! The minimap, bottom left: a plan of the floor you're on, drawn from the
//! world's own colliders (so it's always the real layout), with the security
//! cameras' view cones sweeping across it (cut off by walls), the vents, the
//! security office, the guard, and you.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::maps::extension::{CONTROL_ROOM, LEVEL};
use crate::player::Player;
use crate::security::{Security, Vents};
use crate::story::{Outcome, Story};
use crate::world::{Colliders, MapChoice};

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, draw.run_if(resource_equals(MapChoice::Abandoned)));
    }
}

/// The area drawn: the building and a strip round it.
const X0: f32 = -54.0;
const Z0: f32 = -10.0;
const W_M: f32 = 68.0;
const H_M: f32 = 20.0;
/// Pixels per metre.
const PPM: f32 = 6.0;
const W: usize = (W_M * PPM) as usize;
const H: usize = (H_M * PPM) as usize;

#[derive(Component)]
struct MapRoot;
#[derive(Component)]
struct FloorLabel;
#[derive(Component)]
struct CamsLabel;
#[derive(Component)]
struct OfficeLabel;

#[derive(Resource)]
struct MapImage(Handle<Image>);

/// Per floor: the plan's pixels and which of them are walls (for cones).
#[derive(Default)]
struct Plans {
    colliders: usize,
    floors: Vec<(Vec<[u8; 4]>, Vec<bool>)>,
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, map: Res<MapChoice>) {
    if *map != MapChoice::Abandoned {
        return;
    }
    let img = Image::new_fill(
        Extent3d { width: W as u32, height: H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let handle = images.add(img);
    commands.insert_resource(MapImage(handle.clone()));
    let font = TextFont { font_size: 17.0, ..default() };
    let ink = TextColor(Color::srgba(0.94, 0.94, 0.9, 0.85));
    commands
        .spawn((
            MapRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(3.2),
                bottom: Val::Percent(4.5),
                width: Val::Px(W as f32),
                height: Val::Px(H as f32),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor(Color::srgba(0.94, 0.94, 0.9, 0.35)),
            ImageNode::new(handle),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((FloorLabel, Text::new(""), font.clone(), crate::hud::Face::Osd, ink, Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(-21.0), ..default() }));
            p.spawn((CamsLabel, Text::new(""), font.clone(), crate::hud::Face::Osd, TextColor(Color::srgba(1.0, 0.35, 0.3, 0.9)), Node { position_type: PositionType::Absolute, right: Val::Px(0.0), top: Val::Px(-21.0), ..default() }));
            // The security office's label, placed over it on its floor.
            let (ox, oz) = px((CONTROL_ROOM.min.x + CONTROL_ROOM.max.x) * 0.5, (CONTROL_ROOM.min.z + CONTROL_ROOM.max.z) * 0.5);
            p.spawn((
                OfficeLabel,
                Text::new("SECURITY"),
                TextFont { font_size: 13.0, ..default() },
                crate::hud::Face::Osd,
                TextColor(Color::srgba(0.45, 1.0, 0.55, 0.95)),
                Node { position_type: PositionType::Absolute, left: Val::Px(ox as f32 - 24.0), top: Val::Px(oz as f32 - 6.0), ..default() },
                Visibility::Hidden,
            ));
        });
}

/// World x/z to pixel.
fn px(x: f32, z: f32) -> (i32, i32) {
    (((x - X0) * PPM) as i32, ((z - Z0) * PPM) as i32)
}

fn floor_of(y: f32) -> usize {
    (((y + 1.0) / LEVEL).floor().max(0.0) as usize).min(crate::maps::extension::FLOORS - 1)
}

fn build_plans(cols: &Colliders) -> Vec<(Vec<[u8; 4]>, Vec<bool>)> {
    let (ba, bb) = crate::story::BUILDING;
    (0..crate::maps::extension::FLOORS)
        .map(|k| {
            let mut pix = vec![[0u8, 0, 0, 150]; W * H];
            let mut wall = vec![false; W * H];
            // The building's floor.
            let (x0, z0) = px(ba.x, ba.y);
            let (x1, z1) = px(bb.x, bb.y);
            for z in z0.max(0)..z1.min(H as i32) {
                for x in x0.max(0)..x1.min(W as i32) {
                    pix[z as usize * W + x as usize] = [34, 36, 34, 190];
                }
            }
            let h = k as f32 * LEVEL + 1.0;
            for c in &cols.0 {
                if c.min.y > h || c.max.y < h {
                    continue;
                }
                let size = c.max - c.min;
                if size.x > 90.0 || size.z > 90.0 {
                    continue;
                }
                let (colour, solid) = if size.x < 0.6 && size.z < 0.6 && size.y > 4.0 {
                    ([40, 70, 44, 230], false) // a tree
                } else if size.y >= 2.0 {
                    ([222, 226, 214, 245], true)
                } else {
                    ([105, 108, 100, 220], false) // furniture, rubble
                };
                if k > 0 && !crate::story::inside_building((c.min + c.max) * 0.5) {
                    continue;
                }
                let (ax, az) = px(c.min.x, c.min.z);
                let (bx, bz) = px(c.max.x, c.max.z);
                for z in az.max(0)..=bz.min(H as i32 - 1) {
                    for x in ax.max(0)..=bx.min(W as i32 - 1) {
                        let i = z as usize * W + x as usize;
                        pix[i] = colour;
                        wall[i] |= solid;
                    }
                }
            }
            (pix, wall)
        })
        .collect()
}

fn blend(p: &mut [u8; 4], c: [f32; 3], a: f32) {
    for i in 0..3 {
        p[i] = (p[i] as f32 * (1.0 - a) + c[i] * a) as u8;
    }
    p[3] = p[3].max((a * 255.0) as u8);
}

#[allow(clippy::too_many_arguments)]
fn draw(
    time: Res<Time>,
    cols: Res<Colliders>,
    player: Res<Player>,
    story: Res<Story>,
    controls: Res<crate::Controls>,
    sec: Option<Res<Security>>,
    vents: Option<Res<Vents>>,
    image: Option<Res<MapImage>>,
    mut images: ResMut<Assets<Image>>,
    mut root: Query<&mut Visibility, (With<MapRoot>, Without<OfficeLabel>)>,
    mut floor_label: Query<&mut Text, (With<FloorLabel>, Without<CamsLabel>)>,
    mut cams_label: Query<&mut Text, (With<CamsLabel>, Without<FloorLabel>)>,
    mut office: Query<&mut Visibility, (With<OfficeLabel>, Without<MapRoot>)>,
    guards: Query<&crate::guard::Guard>,
    mut plans: Local<Plans>,
    mut frame: Local<u32>,
) {
    let Some(image) = image else { return };
    let shots = std::env::args().any(|a| a == "--shots");
    let show = story.outcome == Outcome::Playing && ((story.intro_done && controls.locked) || shots);
    for mut v in &mut root {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
    if !show || cols.0.len() < 100 {
        return;
    }
    *frame += 1;
    if *frame % 2 == 1 {
        return;
    }
    if plans.colliders != cols.0.len() {
        plans.colliders = cols.0.len();
        plans.floors = build_plans(&cols);
    }
    let k = floor_of(player.pos.y);
    let Some((base, wall)) = plans.floors.get(k) else { return };
    let mut pix = base.clone();

    // The security office, outlined on its floor.
    let office_here = k == 2;
    for mut v in &mut office {
        *v = if office_here { Visibility::Inherited } else { Visibility::Hidden };
    }
    if office_here {
        let (ax, az) = px(CONTROL_ROOM.min.x + 0.3, CONTROL_ROOM.min.z + 0.3);
        let (bx, bz) = px(CONTROL_ROOM.max.x - 0.3, CONTROL_ROOM.max.z - 0.3);
        for x in ax..=bx {
            for z in [az, bz] {
                if (x / 3) % 2 == 0 {
                    blend(&mut pix[z as usize * W + x as usize], [110.0, 255.0, 130.0], 0.9);
                }
            }
        }
        for z in az..=bz {
            for x in [ax, bx] {
                if (z / 3) % 2 == 0 {
                    blend(&mut pix[z as usize * W + x as usize], [110.0, 255.0, 130.0], 0.9);
                }
            }
        }
    }

    // Vents: little cyan slots in the corridor walls.
    if let Some(vents) = &vents {
        for v in &vents.0 {
            if floor_of(v.mouth.y) != k {
                continue;
            }
            let (ax, az) = px(v.bounds.min.x, v.bounds.min.z.min(v.bounds.max.z) - 0.1);
            let (bx, bz) = px(v.bounds.max.x, v.bounds.max.z.max(v.bounds.min.z) + 0.1);
            for z in az..=bz {
                for x in ax..=bx {
                    if x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H {
                        blend(&mut pix[z as usize * W + x as usize], [90.0, 220.0, 255.0], 0.95);
                    }
                }
            }
        }
    }

    // Cameras and what they can see.
    let mut on = false;
    if let Some(sec) = &sec {
        on = sec.powered;
        for c in sec.cams.iter().filter(|c| c.floor == k) {
            let (cx, cz) = px(c.pos.x, c.pos.z);
            if sec.powered {
                let r = (c.range * PPM) as i32;
                let fwd = Vec2::new(-c.yaw.sin(), -c.yaw.cos());
                let hot = c.tripped > 0.0 || c.meter > 0.02;
                let colour = if hot { [255.0, 60.0, 40.0] } else { [255.0, 120.0, 90.0] };
                let alpha = if c.tripped > 0.0 { 0.5 } else if hot { 0.4 } else { 0.26 };
                for dz in -r..=r {
                    for dx in -r..=r {
                        let d2 = dx * dx + dz * dz;
                        if d2 > r * r || d2 < 4 {
                            continue;
                        }
                        let dir = Vec2::new(dx as f32, dz as f32);
                        let len = dir.length();
                        if (dir / len).dot(fwd) < c.half_fov.cos() {
                            continue;
                        }
                        let (x, z) = (cx + dx, cz + dz);
                        if x < 0 || z < 0 || x as usize >= W || z as usize >= H {
                            continue;
                        }
                        // Walls cut the cone off.
                        let steps = len as i32;
                        let blocked = (2..steps).any(|s| {
                            let t = s as f32 / len;
                            let (sx, sz) = (cx + (dx as f32 * t) as i32, cz + (dz as f32 * t) as i32);
                            sx >= 0 && sz >= 0 && (sx as usize) < W && (sz as usize) < H && wall[sz as usize * W + sx as usize]
                        });
                        if blocked {
                            continue;
                        }
                        let fade = 1.0 - (len / r as f32) * 0.6;
                        blend(&mut pix[z as usize * W + x as usize], colour, alpha * fade);
                    }
                }
            }
            for dz in -2..=2 {
                for dx in -2..=2 {
                    let (x, z) = (cx + dx, cz + dz);
                    if x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H {
                        let col = if sec.powered { [255.0, 70.0, 50.0] } else { [120.0, 120.0, 120.0] };
                        blend(&mut pix[z as usize * W + x as usize], col, 1.0);
                    }
                }
            }
        }
    }

    // The guard: a red dot with his torch beam when he's on your floor; a faint ring
    // where he is when he's on another one (above or below you).
    for g in &guards {
        let (gx, gz) = px(g.pos.x, g.pos.z);
        let same = floor_of(g.pos.y) == k;
        let put = |pix: &mut Vec<[u8; 4]>, x: i32, z: i32, c: [f32; 3], a: f32| {
            if x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H {
                blend(&mut pix[z as usize * W + x as usize], c, a);
            }
        };
        if same {
            if g.light_on {
                let fwd = Vec2::new(-g.yaw.sin(), -g.yaw.cos());
                let r = (9.0 * PPM) as i32;
                for dz in -r..=r {
                    for dx in -r..=r {
                        let dir = Vec2::new(dx as f32, dz as f32);
                        let len = dir.length();
                        if len < 3.0 || len > r as f32 || (dir / len).dot(fwd) < 0.93 {
                            continue;
                        }
                        let steps = len as i32;
                        let blocked = (2..steps).any(|s| {
                            let t = s as f32 / len;
                            let (sx, sz) = (gx + (dx as f32 * t) as i32, gz + (dz as f32 * t) as i32);
                            sx >= 0 && sz >= 0 && (sx as usize) < W && (sz as usize) < H && wall[sz as usize * W + sx as usize]
                        });
                        if !blocked {
                            put(&mut pix, gx + dx, gz + dz, [255.0, 230.0, 160.0], 0.28 * (1.0 - len / r as f32 * 0.7));
                        }
                    }
                }
            }
            let pulse = 0.75 + 0.25 * (time.elapsed_secs() * 6.0).sin();
            for dz in -3..=3 {
                for dx in -3i32..=3 {
                    let d2 = dx * dx + dz * dz;
                    // Red, ringed in white so he stands out from the cameras' red cones.
                    if d2 <= 4 {
                        put(&mut pix, gx + dx, gz + dz, [255.0, 40.0, 30.0], 1.0);
                    } else if d2 <= 10 {
                        put(&mut pix, gx + dx, gz + dz, [255.0, 255.0, 255.0], pulse);
                    }
                }
            }
        } else {
            for dz in -4..=4 {
                for dx in -4i32..=4 {
                    let d2 = dx * dx + dz * dz;
                    if (9..=16).contains(&d2) {
                        put(&mut pix, gx + dx, gz + dz, [255.0, 60.0, 40.0], 0.45);
                    }
                }
            }
        }
    }

    // You: an arrow the way you're facing (cyan while you're hidden).
    let (pxp, pzp) = (((player.pos.x - X0) * PPM), ((player.pos.z - Z0) * PPM));
    let fwd = Vec2::new(-player.yaw.sin(), -player.yaw.cos());
    let side = Vec2::new(-fwd.y, fwd.x);
    let tip = Vec2::new(pxp, pzp) + fwd * 7.0;
    let l = Vec2::new(pxp, pzp) - fwd * 4.0 + side * 4.5;
    let rr = Vec2::new(pxp, pzp) - fwd * 4.0 - side * 4.5;
    let col = if player.hide.is_some() { [90.0, 220.0, 255.0] } else { [255.0, 236.0, 150.0] };
    let edge = |a: Vec2, b: Vec2, p: Vec2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    for z in (pzp as i32 - 9)..=(pzp as i32 + 9) {
        for x in (pxp as i32 - 9)..=(pxp as i32 + 9) {
            if x < 0 || z < 0 || x as usize >= W || z as usize >= H {
                continue;
            }
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            let (e1, e2, e3) = (edge(tip, l, p), edge(l, rr, p), edge(rr, tip, p));
            if (e1 >= 0.0 && e2 >= 0.0 && e3 >= 0.0) || (e1 <= 0.0 && e2 <= 0.0 && e3 <= 0.0) {
                blend(&mut pix[z as usize * W + x as usize], col, 1.0);
            }
        }
    }

    if let Some(img) = images.get_mut(&image.0) {
        if let Some(data) = img.data.as_mut() {
            for (i, p) in pix.iter().enumerate() {
                data[i * 4..i * 4 + 4].copy_from_slice(p);
            }
        }
    }
    let name = if player.pos.y < -0.6 { "BASEMENT" } else { ["GROUND FLOOR", "FLOOR 1", "FLOOR 2", "FLOOR 3", "FLOOR 4", "FLOOR 5", "FLOOR 6", "FLOOR 7"][k] };
    for mut t in &mut floor_label {
        if t.0 != name {
            t.0 = name.into();
        }
    }
    let cams = if sec.is_none() { "" } else if on { if (time.elapsed_secs() * 2.0).fract() < 0.5 { "● CCTV" } else { "  CCTV" } } else { "CCTV OFF" };
    for mut t in &mut cams_label {
        if t.0 != cams {
            t.0 = cams.into();
        }
    }
}
