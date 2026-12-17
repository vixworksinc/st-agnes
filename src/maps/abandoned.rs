//! "Abandoned": a derelict concrete building on a sunny afternoon.
//!
//! Layout (interior x -12..12, z -8..8, slab at 4.6 m, drop ceiling at 3.6 m):
//! - main hall with five south windows the late sun shines through: one glazed,
//!   one boarded, one bent, one smashed out to the floor, one with shards left
//! - the roof has partly collapsed onto a broken column; a slab hangs off the
//!   hole's edge and another lies on the rubble as a ramp
//! - the drop ceiling is missing tiles, has others hanging and sagging, and the
//!   ducts and pipes above show through
//! - NW office: desk, papers, a note to read
//! - NE back room: sunken floor, flooded, a burst pipe dripping into it
//! - peeling paint, leak stains, mould, tide-lines, graffiti, double doors off their hinges in the west wall
//!
//! The light: a low sun with volumetric scattering through a patchy fog volume
//! (shadow-mapped, so the shafts take the exact shape of every opening), fake
//! bounce lights where the sun lands, and thousands of dust motes that only
//! show where the sun hits them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::Affine2;
use bevy::pbr::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, DistanceFog, FogFalloff, FogVolume, NotShadowCaster,
    VolumetricFog, VolumetricLight,
};
use bevy::prelude::*;
use bevy::pbr::ParallaxMappingMethod;
use bevy::core_pipeline::bloom::Bloom;
use bevy::render::camera::Exposure;
use bevy::render::mesh::PrimitiveTopology;
use bevy::render::mesh::VertexAttributeValues;

use crate::interact::{Action, Interactable};
use crate::photo;
use crate::player::{Player, WorldCamera};
use crate::textures::{self as tex, smoothstep, Rng};
use crate::world::{Aabb, Builder, Colliders, Mat};

const X0: f32 = -12.0;
const X1: f32 = 12.0;
const Z0: f32 = -8.0;
const Z1: f32 = 8.0;
const T: f32 = 0.3; // wall thickness
const H: f32 = 4.6; // underside of the roof slab
const ROOF: f32 = 0.35;
const DROP: f32 = 3.6; // drop ceiling height
const WALL_BOTTOM: f32 = -0.45;
const FLOOD_FLOOR: f32 = -0.35;

/// Ground-floor puddles: centre (x, z), radii, rotation about Y. The audio splashes in them.
pub const PUDDLES: [([f32; 2], [f32; 2], f32); 5] = [
    ([-3.4, 0.9], [1.5, 0.9], 0.3),
    ([-2.2, 0.2], [0.8, 0.6], -0.2),
    ([7.8, 0.4], [1.1, 1.4], 0.1),
    ([8.6, 1.6], [0.6, 0.9], 0.5),
    ([-10.5, -3.0], [0.9, 0.6], 0.8),
];

/// Feet at `p` are in water: a puddle on the ground floor, or wading in the flooded back room.
pub fn in_water(p: Vec3) -> bool {
    if p.y < 0.0 && p.y > FLOOD_FLOOR - 0.3 && p.x > 5.15 && p.x < X1 && p.z > Z0 && p.z < -1.15 {
        return true;
    }
    if p.y.abs() > 0.3 {
        return false;
    }
    PUDDLES.iter().any(|&(c, r, rot)| {
        // Into the puddle's own frame (it's turned by `rot` about Y), then the ellipse test.
        let d = Vec2::new(p.x - c[0], p.z - c[1]);
        let (s, co) = rot.sin_cos();
        let local = Vec2::new(d.x * co - d.y * s, d.x * s + d.y * co);
        (local.x / r[0]).powi(2) + (local.y / r[1]).powi(2) <= 1.0
    })
}
const FLOOD_WATER: f32 = -0.12;
const COLLAPSE: Vec2 = Vec2::new(-1.2, 2.8); // (x, z) centre of the roof collapse
const COLLAPSE_R: f32 = 3.0;
const HOLE_MIN: Vec2 = Vec2::new(-3.5, 1.0);
const HOLE_MAX: Vec2 = Vec2::new(1.0, 4.5);

/// Sun shadow softness (PCSS light size).
const SUN_SOFTNESS: f32 = 2.0;

/// The way the moonlight travels.
fn sun_dir() -> Vec3 {
    -crate::sky::sun_towards()
}

pub fn plugin(app: &mut App) {
    app.insert_resource(DirectionalLightShadowMap { size: 4096 })
        .add_systems(Update, (dust, drips, ripples, floating, drift_fog, scroll_water));
}

// ============================================================================
// Effect components
// ============================================================================

#[derive(Component)]
struct Dust {
    seed: f32,
    size: f32,
}

/// Interior volumes dust is allowed in.
#[derive(Resource)]
struct DustBounds(Vec<Aabb>);

#[derive(Component)]
struct Drip {
    top: Vec3,
    floor: f32,
    t: f32,
    period: f32,
    ripple: Entity,
}

#[derive(Component)]
struct Ripple {
    age: f32,
    mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Floating {
    base: Vec3,
    rot: Quat,
    phase: f32,
}

#[derive(Resource)]
struct WaterMats(Vec<(Handle<StandardMaterial>, f32)>);

// ============================================================================
// Build
// ============================================================================

#[derive(Clone, Copy, PartialEq)]
enum WindowStyle {
    Glazed,
    Boarded,
    Bent,
    Smashed,
    Shards,
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut colliders: ResMut<Colliders>,
    mut player: ResMut<Player>,
    cam: Query<Entity, With<WorldCamera>>,
    assets: Res<AssetServer>,
) {
    let started = std::time::Instant::now();
    // The story starts outside, in front of the building.
    player.set_spawn(Vec3::new(1.5, 0.0, -24.0), PI - 0.094);

    // ---- sky, exposure, atmosphere -------------------------------------------
    commands.insert_resource(ClearColor(Color::srgb(0.01, 0.012, 0.02)));
    // Night: only a little blue skylight. Indoors it's dark without a torch.
    // Out in the woods you get 40 m from the walls and no further.
    crate::player::WORLD_LIMIT.store(40f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
    commands.insert_resource(AmbientLight { color: Color::srgb(0.55, 0.66, 1.0), brightness: 7.0, ..default() });
    if let Ok(cam) = cam.single() {
        commands.entity(cam).insert((
            Exposure { ev100: 9.7 },
            Bloom { intensity: 0.22, ..Bloom::NATURAL },
            // Thin blue night haze over the clearing.
            DistanceFog {
                color: Color::srgba(0.008, 0.011, 0.018, 1.0),
                // No sun glow in the fog: it ignores walls and shines through the building.
                directional_light_color: Color::NONE,
                directional_light_exponent: 30.0,
                falloff: FogFalloff::Exponential { density: 0.0035 },
            },
            VolumetricFog { ambient_intensity: 0.0, step_count: 80, jitter: 0.6, ..default() },
        ));
    }

    // ---- textures and materials ------------------------------------------------
    let paint_hall = Vec3::new(0.68, 0.76, 0.74);
    let paint_office = Vec3::new(0.76, 0.7, 0.57);

    // Photo-scanned surfaces (Poly Haven, CC0). A missing set falls back to a generated one.
    let mut sets = photo::load_sets(&[
        "peeling_painted_wall",
        "blue_plaster_weathered",
        "cracked_concrete",
        "damaged_concrete_floor_03",
        "cement_spoiled",
        "dirt",
        "metal_plate_02",
        "old_planks_02",
        "concrete_vintage",
        "concrete_grunge",
        "concrete_moss",
        "concrete_wall_003",
        "concrete_floor_damaged_01",
        "ceiling_interior",
        "worn_tile_floor",
        "dirty_tiles",
        "old_linoleum_flooring_01",
        "forest_leaves_02",
        "forest_ground_04",
        "pine_bark",
        "gravel_ground_01",
        "concrete_debris",
        "rusty_metal_02",
        "rust_coarse_01",
        "green_metal_rust",
        "rusty_metal_sheet",
        "metal_grate_rusty",
        "worn_corrugated_iron",
        "weathered_planks",
        "wood_peeling_paint_weathered",
        "wood_table_worn",
        "rusty_painted_metal",
        // Real abandoned interior walls (third batch).
        "worn_plaster_wall",
        "worn_cracked_plaster",
        "damaged_plaster",
        "rough_plaster_broken",
        "wall_bricks_plaster",
        "red_brick_plaster_patch_02",
        "broken_brick_wall",
        "peeling_painted_wall",
        // Fourth batch: worn floors, then tiled and bare walls.
        "concrete_floor_worn_001",
        "dirty_concrete",
        "worn_concrete_floor",
        "linoleum_brown",
        "terrazzo_tiles",
        "square_tiled_wall",
        "long_white_tiles",
        "painted_worn_brick",
        "cracked_concrete_wall",
    ])
    .into_iter();
    let mut next = || sets.next().flatten();
    let (peel, plaster, cracked, damaged, concrete, dirt_s, metal, planks) =
        (next(), next(), next(), next(), next(), next(), next(), next());
    let (vintage, grunge, moss) = (next(), next(), next());
    let (painted3, floor_dmg_s, ceiling_s) = (next(), next(), next());
    let mut more: Vec<Option<photo::PhotoSet>> = (0..18).map(|_| next()).collect();
    let mut fresh: Vec<Option<photo::PhotoSet>> = (0..8).map(|_| next()).collect();
    let new_floors: Vec<Option<photo::PhotoSet>> = (0..5).map(|_| next()).collect();
    fresh.extend((0..4).map(|_| next()));
    let mut take = |i: usize| more[i].take();

    // The scanned peeling wall is red paint over white plaster: repaint it in the
    // reference room's mint (and the office's beige), keeping every flake and crack.
    let peel_mint = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.62, 0.74, 0.70)));
    let peel_beige = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.74, 0.68, 0.55)));

    let mut pick = |set: Option<photo::PhotoSet>, fallback: &dyn Fn() -> tex::Pbr, parallax: f32, mats: &mut Assets<StandardMaterial>| match set {
        Some(set) => {
            // Sets made from the player's own photos carry a height map: real
            // depth in the pits and cracks (parallax occlusion).
            let depth = set.depth.map(|d| images.add(d));
            let albedo = images.add(set.albedo);
            let arm = images.add(set.arm);
            let normal = images.add(set.normal);
            (
                mats.add(StandardMaterial {
                    base_color_texture: Some(albedo.clone()),
                    normal_map_texture: Some(normal),
                    metallic_roughness_texture: Some(arm.clone()),
                    occlusion_texture: Some(arm.clone()),
                    perceptual_roughness: 1.0,
                    metallic: 1.0,
                    parallax_depth_scale: 0.018,
                    max_parallax_layer_count: 24.0,
                    parallax_mapping_method: ParallaxMappingMethod::Relief { max_steps: 4 },
                    depth_map: depth,
                    ..default()
                }),
                albedo,
                arm,
            )
        }
        None => {
            let p = fallback();
            let albedo = images.add(p.albedo);
            let normal = images.add(p.normal);
            let mr = images.add(p.mr);
            let depth = images.add(p.depth);
            (
                mats.add(StandardMaterial {
                    base_color_texture: Some(albedo.clone()),
                    normal_map_texture: Some(normal),
                    metallic_roughness_texture: Some(mr.clone()),
                    perceptual_roughness: 1.0,
                    metallic: 1.0,
                    depth_map: (parallax > 0.0).then_some(depth),
                    parallax_depth_scale: parallax,
                    max_parallax_layer_count: 12.0,
                    ..default()
                }),
                albedo,
                mr,
            )
        }
    };

    // More paint colours for the extra rooms, all from the same scanned peeling wall.
    let peel_white = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.8, 0.78, 0.72)));
    let peel_grey = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.55, 0.6, 0.6)));
    let peel_green = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.5, 0.62, 0.46)));
    let peel_dado = peel.as_ref().map(|s| photo::repaint(s, Vec3::new(0.24, 0.4, 0.38)));
    let (wall_white_h, _, _) = pick(peel_white, &|| tex::painted_wall(41, Vec3::new(0.8, 0.78, 0.72)), 0.006, &mut mats);
    let (wall_grey_h, _, _) = pick(peel_grey, &|| tex::painted_wall(43, Vec3::new(0.55, 0.6, 0.6)), 0.006, &mut mats);
    let (wall_green_h, _, _) = pick(peel_green, &|| tex::painted_wall(47, Vec3::new(0.5, 0.62, 0.46)), 0.006, &mut mats);
    let (dado_h, _, _) = pick(peel_dado, &|| tex::painted_wall(53, Vec3::new(0.24, 0.4, 0.38)), 0.006, &mut mats);
    let (wall_hall, _, _) = pick(peel_mint, &|| tex::painted_wall(11, paint_hall), 0.006, &mut mats);
    let (wall_office, _, _) = pick(peel_beige, &|| tex::painted_wall(23, paint_office), 0.006, &mut mats);
    let (plaster_h, _, _) = pick(plaster.clone(), &|| tex::painted_wall(37, Vec3::new(0.6, 0.66, 0.7)), 0.006, &mut mats);
    let (wall_back, _, _) = pick(vintage.or(plaster), &|| tex::painted_wall(37, Vec3::new(0.6, 0.66, 0.7)), 0.006, &mut mats);
    let (floor_h, _, _) = pick(cracked, &|| tex::floor(5), 0.004, &mut mats);
    let (floor_back_h, _, _) = pick(damaged, &|| tex::floor(6), 0.004, &mut mats);
    let (raw_h, raw_albedo, raw_mr) = pick(concrete, &|| tex::raw_concrete(71), 0.006, &mut mats);
    let (dirt_h, _, _) = pick(dirt_s, &|| tex::dirt(3), 0.01, &mut mats);
    let (rust_h, rust_albedo, rust_mr) = pick(metal, &|| tex::rust(9, Vec3::new(0.35, 0.42, 0.36)), 0.0, &mut mats);
    let (rust_orange_h, _, _) = pick(None, &|| tex::rust(19, Vec3::new(0.7, 0.36, 0.12)), 0.0, &mut mats);
    let (wood_h, wood_albedo, _) = pick(planks, &|| tex::wood(4), 0.0, &mut mats);
    let (grunge_h, _, _) = pick(grunge, &|| tex::raw_concrete(73), 0.006, &mut mats);
    let (moss_h, _, _) = pick(moss, &|| tex::raw_concrete(79), 0.006, &mut mats);
    let (painted3_h, _, _) = pick(painted3, &|| tex::painted_wall(59, Vec3::new(0.75, 0.74, 0.68)), 0.006, &mut mats);
    let (floor_dmg_h, _, _) = pick(floor_dmg_s, &|| tex::floor(8), 0.004, &mut mats);
    let (ceiling_h, _, _) = pick(ceiling_s, &|| tex::painted_wall(61, Vec3::new(0.7, 0.7, 0.66)), 0.006, &mut mats);
    // The second batch of scans (Poly Haven, CC0).
    let (worn_tiles_h, _, _) = pick(take(0), &|| tex::floor(9), 0.004, &mut mats);
    let (dirty_tiles_h, _, _) = pick(take(1), &|| tex::floor(10), 0.004, &mut mats);
    let (lino_h, _, _) = pick(take(2), &|| tex::floor(11), 0.002, &mut mats);
    let (leaves_h, _, _) = pick(take(3), &|| tex::dirt(12), 0.008, &mut mats);
    let (forest_dirt_h, _, _) = pick(take(4), &|| tex::dirt(13), 0.008, &mut mats);
    let (bark_h, bark_albedo, bark_arm) = pick(take(5), &|| tex::wood(14), 0.0, &mut mats);
    let (_gravel_h, _, _) = pick(take(6), &|| tex::dirt(15), 0.006, &mut mats);
    let (_debris_h, debris_albedo, debris_arm) = pick(take(7), &|| tex::raw_concrete(16), 0.0, &mut mats);
    let (_galv_rust_h, galv_rust_albedo, galv_rust_arm) = pick(take(8), &|| tex::rust(17, Vec3::new(0.6, 0.6, 0.6)), 0.0, &mut mats);
    let (rust_coarse_h, rust_coarse_albedo, rust_coarse_arm) = pick(take(9), &|| tex::rust(18, Vec3::new(0.5, 0.3, 0.15)), 0.0, &mut mats);
    let (_green_h, green_albedo, green_arm) = pick(take(10), &|| tex::rust(20, Vec3::new(0.3, 0.42, 0.3)), 0.0, &mut mats);
    let (duct_h, _, _) = pick(take(11), &|| tex::rust(21, Vec3::new(0.55, 0.55, 0.55)), 0.0, &mut mats);
    let (grate_h, _, _) = pick(take(12), &|| tex::rust(22, Vec3::new(0.5, 0.3, 0.15)), 0.002, &mut mats);
    let (corrugated_h, _, _) = pick(take(13), &|| tex::rust(23, Vec3::new(0.5, 0.5, 0.5)), 0.004, &mut mats);
    let (planks_h, _, _) = pick(take(14), &|| tex::wood(24), 0.004, &mut mats);
    let (door_wood_h, _, _) = pick(take(15), &|| tex::wood(25), 0.002, &mut mats);
    let (desk_wood_h, desk_albedo, desk_arm) = pick(take(16), &|| tex::wood(26), 0.0, &mut mats);
    let (red_metal_h, _, _) = pick(take(17), &|| tex::rust(27, Vec3::new(0.6, 0.25, 0.2)), 0.0, &mut mats);
    let more_floors: Vec<Mat> = new_floors
        .into_iter()
        .enumerate()
        .filter(|(_, s)| s.is_some())
        .map(|(i, s)| Mat { handle: pick(s, &|| tex::floor(20 + i as u32), 0.004, &mut mats).0, tile: 2.2 })
        .collect();
    // The abandoned-wall scans: each room gets one of these.
    // (Not the bare-brick scans, 4-6: a hospital's rooms are plastered and painted;
    // brick only shows where the plaster has come away, see antitile.wgsl.)
    let worn_walls: Vec<Mat> = fresh
        .into_iter()
        .enumerate()
        .filter(|(i, s)| s.is_some() && !(4..=6).contains(i))
        .map(|(i, s)| Mat { handle: pick(s, &|| tex::painted_wall(90 + i as u32, Vec3::new(0.7, 0.68, 0.62)), 0.008, &mut mats).0, tile: 2.6 })
        .collect();
    drop(pick);
    drop(take);
    let worn_tiles = Mat { handle: worn_tiles_h, tile: 2.0 };
    let dirty_tiles = Mat { handle: dirty_tiles_h, tile: 1.6 };
    let lino = Mat { handle: lino_h, tile: 2.0 };
    let outside = crate::outside::Surfaces {
        ground: Mat { handle: leaves_h, tile: 3.0 },
        dirt: Mat { handle: forest_dirt_h, tile: 3.0 },
        bark: bark_h,
        bark_flat: mats.add(StandardMaterial { base_color_texture: Some(bark_albedo), metallic_roughness_texture: Some(bark_arm), perceptual_roughness: 1.0, metallic: 1.0, ..default() }),
        planks: Mat { handle: planks_h, tile: 1.6 },
        roof: Mat { handle: corrugated_h, tile: 1.8 },
        door: Mat { handle: door_wood_h, tile: 1.2 },
    };
    let desk_wood = Mat { handle: desk_wood_h, tile: 1.4 };
    let flat = |mats: &mut Assets<StandardMaterial>, a: Handle<Image>, m: Handle<Image>| mats.add(StandardMaterial { base_color_texture: Some(a), metallic_roughness_texture: Some(m), perceptual_roughness: 1.0, metallic: 1.0, ..default() });
    commands.insert_resource(photo::Surfaces {
        green_metal: flat(&mut mats, green_albedo, green_arm),
        desk_wood: flat(&mut mats, desk_albedo, desk_arm),
    });
    let painted3 = Mat { handle: painted3_h, tile: 2.4 };
    let floor_dmg = Mat { handle: floor_dmg_h, tile: 2.6 };
    let ceiling = Mat { handle: ceiling_h, tile: 2.4 };

    // Real-world scale: the scans each cover about 2 m.
    let wall_hall = Mat { handle: wall_hall, tile: 2.2 };
    let wall_office = Mat { handle: wall_office, tile: 2.2 };
    let wall_back = Mat { handle: wall_back, tile: 2.4 };
    let raw = Mat { handle: raw_h, tile: 2.4 };
    let grunge = Mat { handle: grunge_h, tile: 3.6 };
    let moss = Mat { handle: moss_h, tile: 3.0 };
    // Outer walls: the plaster scan, weathered by the facade shader (see facade.rs).
    let facade_h = mats.get(&plaster_h).cloned().map(|m| mats.add(m)).unwrap_or_else(|| raw.handle.clone());
    let facade = Mat { handle: facade_h.clone(), tile: 3.2 };
    commands.insert_resource(crate::facade::FacadeSwap { from: facade_h, to: None });
    let floor = Mat { handle: floor_h, tile: 2.6 };
    let floor_back = Mat { handle: floor_back_h, tile: 2.4 };
    let dirt = Mat { handle: dirt_h, tile: 3.0 };
    let rust = Mat { handle: rust_h, tile: 1.6 };
    let _ = rust_orange_h;
    let rust_orange = Mat { handle: rust_coarse_h, tile: 1.4 };
    let wood = Mat { handle: wood_h, tile: 1.6 };
    let wall_white = Mat { handle: wall_white_h, tile: 2.3 };
    let wall_grey = Mat { handle: wall_grey_h, tile: 2.1 };
    let wall_green = Mat { handle: wall_green_h, tile: 2.5 };
    let dado = Mat { handle: dado_h, tile: 2.2 };
    // Inside walls and floors: shader-side anti-repeat and grime (antitile.rs).
    let walls_grime = 0.32;
    let mut swap = vec![];
    for m in [&wall_hall, &wall_office, &wall_back, &wall_white, &wall_grey, &wall_green, &dado, &raw, &grunge, &moss, &painted3].into_iter().chain(worn_walls.iter()) {
        swap.push((m.handle.clone(), walls_grime));
    }
    for m in [&floor, &floor_back, &floor_dmg, &ceiling, &worn_tiles, &dirty_tiles, &lino].into_iter().chain(more_floors.iter()) {
        swap.push((m.handle.clone(), 0.0));
    }
    let mut wall_swap = crate::antitile::WallSwap::new(swap);
    {
        use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
        let repeat = |srgb: bool| {
            move |s: &mut ImageLoaderSettings| {
                s.is_srgb = srgb;
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
            }
        };
        wall_swap.brick = (
            assets.load_with_settings("textures/brick_wall_13/brick_wall_13_diff_2k.jpg", repeat(true)),
            assets.load_with_settings("textures/brick_wall_13/brick_wall_13_nor_gl_2k.jpg", repeat(false)),
        );
    }
    commands.insert_resource(wall_swap);

    // Materials for meshes without tangents (rods, rocks, spheres): no normal map.
    let _ = (&raw_albedo, &raw_mr);
    let rubble_m = mats.add(StandardMaterial {
        base_color_texture: Some(debris_albedo.clone()),
        metallic_roughness_texture: Some(debris_arm.clone()),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        ..default()
    });
    let _ = (&rust_albedo, &rust_mr);
    let rebar_m = mats.add(StandardMaterial {
        base_color_texture: Some(rust_coarse_albedo.clone()),
        metallic_roughness_texture: Some(rust_coarse_arm.clone()),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        ..default()
    });
    let plain = |c: Color, rough: f32, metal: f32| StandardMaterial {
        base_color: c,
        perceptual_roughness: rough,
        metallic: metal,
        ..default()
    };
    let grid_m = mats.add(plain(Color::srgb(0.74, 0.73, 0.69), 0.55, 0.4));
    let galv_m = mats.add(plain(Color::srgb(0.55, 0.56, 0.56), 0.5, 0.75));
    let cable_m = mats.add(plain(Color::srgb(0.04, 0.04, 0.04), 0.6, 0.0));
    let pipe_m = mats.add(StandardMaterial {
        base_color_texture: Some(galv_rust_albedo.clone()),
        metallic_roughness_texture: Some(galv_rust_arm.clone()),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        ..default()
    });
    let _wood_m = mats.add(StandardMaterial { base_color_texture: Some(wood_albedo), perceptual_roughness: 0.9, ..default() });
    let paper_ms = [
        mats.add(plain(Color::srgb(0.86, 0.85, 0.8), 0.9, 0.0)),
        mats.add(plain(Color::srgb(0.78, 0.72, 0.56), 0.9, 0.0)),
        mats.add(plain(Color::srgb(0.6, 0.52, 0.38), 0.9, 0.0)),
    ];
    let leaf_ms = [
        mats.add(plain(Color::srgb(0.45, 0.3, 0.12), 0.8, 0.0)),
        mats.add(plain(Color::srgb(0.35, 0.22, 0.1), 0.8, 0.0)),
        mats.add(plain(Color::srgb(0.5, 0.42, 0.18), 0.8, 0.0)),
    ];
    let flake_ms = [
        mats.add(plain(Color::srgb(paint_hall.x, paint_hall.y, paint_hall.z), 0.7, 0.0)),
        mats.add(plain(Color::srgb(paint_office.x, paint_office.y, paint_office.z), 0.7, 0.0)),
    ];
    let glass_m = mats.add(StandardMaterial {
        base_color: Color::srgba(0.5, 0.56, 0.52, 0.28),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.12,
        reflectance: 0.6,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let fabric_m = mats.add(plain(Color::srgb(0.52, 0.47, 0.4), 0.95, 0.0));
    let card_m = mats.add(plain(Color::srgb(0.45, 0.35, 0.22), 0.95, 0.0));
    let tin_m = mats.add(plain(Color::srgb(0.6, 0.58, 0.55), 0.35, 0.9));
    let bottle_m = mats.add(StandardMaterial {
        base_color: Color::srgba(0.15, 0.35, 0.15, 0.6),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.1,
        reflectance: 0.6,
        ..default()
    });
    let diffuser_m = mats.add(plain(Color::srgb(0.82, 0.82, 0.78), 0.4, 0.0));

    let tile_ms: Vec<Handle<StandardMaterial>> = [(101, 0.0), (102, 0.45), (103, 0.8), (104, 1.0)]
        .into_iter()
        .map(|(seed, stain)| {
            let p = tex::ceiling_tile(seed, stain);
            let (albedo, normal, mr) = (images.add(p.albedo), images.add(p.normal), images.add(p.mr));
            mats.add(StandardMaterial {
                base_color_texture: Some(albedo),
                normal_map_texture: Some(normal),
                metallic_roughness_texture: Some(mr),
                perceptual_roughness: 1.0,
                metallic: 1.0,
                ..default()
            })
        })
        .collect();

    let water_normal = images.add(tex::water_normal(77));
    let water = |alpha: f32| StandardMaterial {
        base_color: Color::srgba(0.045, 0.05, 0.04, alpha),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.04,
        reflectance: 0.55,
        normal_map_texture: Some(water_normal.clone()),
        ..default()
    };
    let flood_water_m = mats.add(water(0.9));
    let puddle_m = mats.add(water(0.8));
    let damp_m = mats.add(StandardMaterial {
        base_color: Color::srgba(0.08, 0.07, 0.05, 0.45),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.25,
        ..default()
    });

    // Decal textures.
    let decal_mat = |mats: &mut Assets<StandardMaterial>, image: Handle<Image>, rough: f32| {
        mats.add(StandardMaterial {
            base_color_texture: Some(image),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: rough,
            ..default()
        })
    };
    let stain_ms: Vec<_> = (0..3).map(|i| { let h = images.add(tex::water_stain(200 + i)); decal_mat(&mut mats, h, 0.6) }).collect();
    let mould_ms: Vec<_> = (0..2).map(|i| { let h = images.add(tex::mould(300 + i)); decal_mat(&mut mats, h, 0.9) }).collect();
    let tide_img = images.add(tex::tide_band(400));

    info!("textures generated in {:.2}s", started.elapsed().as_secs_f32());

    let mut rng = Rng::new(12345);
    let mut b = Builder { commands: &mut commands, meshes: &mut meshes, colliders: &mut colliders.0 };

    // Shared meshes for things there are many of.
    let unit_cube = b.meshes.add(crate::world::box_mesh(Vec3::ONE, Vec3::ZERO, 1.0));
    let tile_mesh = b.meshes.add(Cuboid::new(0.59, 0.016, 1.19));
    let rocks: Vec<Handle<Mesh>> = (0..8).map(|i| b.meshes.add(rock_mesh(i))).collect();
    let paper_mesh = b.meshes.add(Cuboid::new(0.21, 0.0015, 0.297));
    let leaf_mesh = b.meshes.add(Cuboid::new(0.06, 0.0015, 0.04));

    // ========================================================================
    // Ground, floors
    // ========================================================================
    let (ox0, ox1, oz0, oz1) = (X0 - T, X1 + T, Z0 - T, Z1 + T);
    // Building slab: everywhere at 0 except the sunken back room.
    b.wall(Vec3::new(ox0, -1.0, oz0), Vec3::new(5.0, 0.0, oz1), &floor);
    b.wall(Vec3::new(5.0, -1.0, -1.0), Vec3::new(ox1, 0.0, oz1), &floor);
    b.wall(Vec3::new(5.0, -1.0, oz0), Vec3::new(ox1, FLOOD_FLOOR, -1.0), &floor_back);

    // ========================================================================
    // Outer walls (painted inside, bare concrete outside)
    // ========================================================================
    // South wall with five windows.
    let pane_m = mats.add(StandardMaterial {
        base_color: Color::srgba(0.42, 0.46, 0.42, 0.22),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.08,
        reflectance: 0.7,
        ..default()
    });
    let mut hall_panes: Vec<(Entity, usize, Aabb)> = Vec::new();
    let windows = [
        (-9.0, WindowStyle::Glazed),
        (-4.5, WindowStyle::Boarded),
        (0.0, WindowStyle::Bent),
        (4.5, WindowStyle::Smashed),
        (9.0, WindowStyle::Shards),
    ];
    let (win_half, sill, head) = (1.15, 0.95, 3.3);
    let mut x = ox0;
    for (cx, style) in windows {
        split_z(&mut b, Vec3::new(x, WALL_BOTTOM, Z1), Vec3::new(cx - win_half, head, oz1), &wall_hall, &facade);
        if style == WindowStyle::Smashed {
            // The wall under this window has been knocked through almost to the floor.
            split_z(&mut b, Vec3::new(cx - win_half, WALL_BOTTOM, Z1), Vec3::new(cx - 0.62, 0.72, oz1), &wall_hall, &facade);
            split_z(&mut b, Vec3::new(cx + 0.35, WALL_BOTTOM, Z1), Vec3::new(cx + win_half, 0.42, oz1), &wall_hall, &facade);
            split_z(&mut b, Vec3::new(cx - 0.62, WALL_BOTTOM, Z1), Vec3::new(cx + 0.35, 0.06, oz1), &wall_hall, &facade);
            jagged_edge(&mut b, &mut rng, Vec3::new(cx - 0.62, 0.72, Z1 + T / 2.0), Vec3::new(cx + 0.35, 0.06, Z1 + T / 2.0), &raw, &rebar_m);
            jagged_edge(&mut b, &mut rng, Vec3::new(cx + 0.35, 0.42, Z1 + T / 2.0), Vec3::new(cx + win_half, 0.42, Z1 + T / 2.0), &raw, &rebar_m);
        } else {
            split_z(&mut b, Vec3::new(cx - win_half, WALL_BOTTOM, Z1), Vec3::new(cx + win_half, sill, oz1), &wall_hall, &facade);
        }
        window_dressing(&mut b, &mut rng, cx, win_half, sill, head, style, &rust, &wood, &glass_m, &rebar_m);
        // Every window is sealed: boarded ones for good, the rest with glass an axe can break.
        let pane_bottom = if style == WindowStyle::Smashed { 0.06 } else { sill };
        let bounds = Aabb::new(Vec3::new(cx - win_half, pane_bottom, Z1), Vec3::new(cx + win_half, head, oz1));
        let col = b.colliders.len();
        b.colliders.push(bounds);
        if style != WindowStyle::Boarded {
            let glass = b
                .commands
                .spawn((
                    Mesh3d(b.meshes.add(Cuboid::new(win_half * 2.0, head - pane_bottom, 0.008))),
                    MeshMaterial3d(pane_m.clone()),
                    Transform::from_xyz(cx, (pane_bottom + head) / 2.0, oz1 - 0.06),
                    NotShadowCaster,
                ))
                .id();
            hall_panes.push((glass, col, bounds));
        }
        x = cx + win_half;
    }
    split_z(&mut b, Vec3::new(x, WALL_BOTTOM, Z1), Vec3::new(ox1, head, oz1), &wall_hall, &facade);
    split_z(&mut b, Vec3::new(ox0, head, Z1), Vec3::new(ox1, H, oz1), &wall_hall, &facade);

    // North wall with the entrance: a roll-up door, shut, chained and padlocked.
    let door_half = 1.6;
    let door_h = 3.0;
    split_z_neg(&mut b, Vec3::new(ox0, WALL_BOTTOM, oz0), Vec3::new(-6.0, H, Z0), &wall_office, &facade);
    split_z_neg(&mut b, Vec3::new(-6.0, WALL_BOTTOM, oz0), Vec3::new(-door_half, H, Z0), &wall_hall, &facade);
    split_z_neg(&mut b, Vec3::new(door_half, WALL_BOTTOM, oz0), Vec3::new(5.0, H, Z0), &wall_hall, &facade);
    split_z_neg(&mut b, Vec3::new(5.0, WALL_BOTTOM, oz0), Vec3::new(ox1, H, Z0), &wall_back, &facade);
    split_z_neg(&mut b, Vec3::new(-door_half, door_h, oz0), Vec3::new(door_half, H, Z0), &wall_hall, &facade);
    for i in 0..30 {
        let y = door_h - 0.05 - i as f32 * 0.1;
        // A dent where someone once kicked it, and the odd slat bowed outward.
        let dent = (-((y - 0.7).powi(2) / 0.08)).exp() * 0.035;
        let bow = if i % 7 == 3 { 0.012 } else { 0.0 };
        b.deco(
            Cuboid::new(door_half * 2.0, 0.095, 0.03).into(),
            if i % 5 == 2 { &rust.handle } else { &rust_orange.handle },
            Transform::from_xyz(0.0, y, Z0 - T * 0.5 + dent - bow).with_rotation(Quat::from_rotation_x(0.04)),
        );
    }
    b.invisible(Vec3::new(-door_half, 0.0, Z0 - T * 0.5 - 0.05), Vec3::new(door_half, door_h, Z0 - T * 0.5 + 0.05));
    // Bottom bar, hasp, chain through the handle to a ring in the floor, padlock.
    let zf = Z0 - T * 0.5 - 0.035;
    b.deco(Cuboid::new(door_half * 2.0, 0.06, 0.05).into(), &rust.handle, Transform::from_xyz(0.0, 0.05, zf));
    b.deco(Cuboid::new(0.18, 0.05, 0.04).into(), &galv_m, Transform::from_xyz(0.35, 0.32, zf - 0.02));
    for k in 0..7 {
        let t = k as f32 / 6.0;
        let pos = Vec3::new(0.35 + t * 0.05, 0.3 - t * 0.26, zf - 0.06 - (t * PI).sin() * 0.03);
        let rot = Quat::from_rotation_z(0.2) * Quat::from_rotation_y(if k % 2 == 0 { 0.0 } else { FRAC_PI_2 });
        b.deco(Torus::new(0.012, 0.03).into(), &galv_m, Transform::from_translation(pos).with_rotation(rot * Quat::from_rotation_x(FRAC_PI_2)));
    }
    b.deco(Cuboid::new(0.07, 0.065, 0.025).into(), &galv_m, Transform::from_xyz(0.36, 0.21, zf - 0.09));
    b.deco(Torus::new(0.006, 0.022).into(), &galv_m, Transform::from_xyz(0.36, 0.255, zf - 0.09).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    b.piece(Vec3::new(0.0, door_h + 0.25, Z0 - T * 0.5), Vec3::new(door_half * 2.0 + 0.2, 0.5, 0.45), Quat::IDENTITY, &rust_orange, Vec3::ZERO);
    for sx in [-1.0, 1.0] {
        b.piece(Vec3::new(sx * (door_half - 0.03), door_h / 2.0, Z0 - T * 0.5), Vec3::new(0.06, door_h, 0.1), Quat::IDENTITY, &rust, Vec3::ZERO);
    }

    // West wall: double doors (long since off their hinges) into the wing corridor;
    // just south of them, the lift (its doors forced open).
    let (breach_z0, breach_z1, breach_top) = (-1.2, 1.2, 2.6);
    let (lift0, lift1) = super::extension::SH_DOOR;
    split_x_neg(&mut b, Vec3::new(ox0, WALL_BOTTOM, oz0), Vec3::new(X0, H, -2.0), &wall_office, &facade);
    split_x_neg(&mut b, Vec3::new(ox0, WALL_BOTTOM, -2.0), Vec3::new(X0, H, breach_z0), &wall_white, &facade);
    split_x_neg(&mut b, Vec3::new(ox0, WALL_BOTTOM, breach_z1), Vec3::new(X0, H, lift0), &wall_white, &facade);
    split_x_neg(&mut b, Vec3::new(ox0, 2.2, lift0), Vec3::new(X0, H, lift1), &wall_white, &facade);
    split_x_neg(&mut b, Vec3::new(ox0, WALL_BOTTOM, lift1), Vec3::new(X0, H, oz1), &wall_white, &facade);
    split_x_neg(&mut b, Vec3::new(ox0, breach_top, breach_z0), Vec3::new(X0, H, breach_z1), &wall_white, &facade);
    split_x_neg(&mut b, Vec3::new(ox0, WALL_BOTTOM, breach_z0), Vec3::new(X0, 0.12, breach_z1), &wall_hall, &facade);
    corridor_doors(&mut b, breach_z0, breach_z1, breach_top, &rust, &wood);

    // East wall.
    // Back room part of the east wall: two high windows the low sun shines through onto the water.
    let east_windows = [(-6.6f32, -5.4f32), (-3.6, -2.4)];
    let (ew_sill, ew_head) = (2.1, 3.2);
    let mut z = oz0;
    for (w0, w1) in east_windows {
        split_x(&mut b, Vec3::new(X1, WALL_BOTTOM, z), Vec3::new(ox1, H, w0), &wall_back, &facade);
        split_x(&mut b, Vec3::new(X1, WALL_BOTTOM, w0), Vec3::new(ox1, ew_sill, w1), &wall_back, &facade);
        split_x(&mut b, Vec3::new(X1, ew_head, w0), Vec3::new(ox1, H, w1), &wall_back, &facade);
        for k in 0..3 {
            let zz = w0 + (w1 - w0) * (k as f32 + 0.5) / 3.0;
            b.piece(Vec3::new(X1 + 0.08, (ew_sill + ew_head) / 2.0, zz), Vec3::new(0.03, ew_head - ew_sill, 0.03), Quat::IDENTITY, &rust, Vec3::ZERO);
        }
        b.invisible(Vec3::new(X1, ew_sill, w0), Vec3::new(ox1, ew_head, w1));
        z = w1;
    }
    split_x(&mut b, Vec3::new(X1, WALL_BOTTOM, z), Vec3::new(ox1, H, -1.0), &wall_back, &facade);
    split_x(&mut b, Vec3::new(X1, WALL_BOTTOM, -1.0), Vec3::new(ox1, H, oz1), &wall_grey, &facade);

    // ========================================================================
    // Partitions
    // ========================================================================
    // Office (NW): wall along z = -2 with a doorway, wall along x = -6 with a smashed interior window.
    let (od0, od1, part_door_h) = (-9.6, -8.6, 2.2);
    split_z(&mut b, Vec3::new(X0, WALL_BOTTOM, -2.15), Vec3::new(od0, H, -1.85), &wall_office, &wall_hall);
    split_z(&mut b, Vec3::new(od1, WALL_BOTTOM, -2.15), Vec3::new(-5.85, H, -1.85), &wall_office, &wall_hall);
    split_z(&mut b, Vec3::new(od0, part_door_h, -2.15), Vec3::new(od1, H, -1.85), &wall_office, &wall_hall);
    let (iw0, iw1, iw_sill, iw_head) = (-6.0, -3.4, 1.0, 2.2);
    split_x(&mut b, Vec3::new(-6.15, WALL_BOTTOM, Z0), Vec3::new(-5.85, H, iw0), &wall_office, &wall_hall);
    split_x(&mut b, Vec3::new(-6.15, WALL_BOTTOM, iw1), Vec3::new(-5.85, H, -2.15), &wall_office, &wall_hall);
    split_x(&mut b, Vec3::new(-6.15, WALL_BOTTOM, iw0), Vec3::new(-5.85, iw_sill, iw1), &wall_office, &wall_hall);
    split_x(&mut b, Vec3::new(-6.15, iw_head, iw0), Vec3::new(-5.85, H, iw1), &wall_office, &wall_hall);
    for (z, len) in [(-5.7, 0.5), (-3.65, 0.35)] {
        let shard = Triangle3d::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, len, 0.0), Vec3::new(0.0, 0.0, len * 0.7));
        b.deco(shard.into(), &glass_m, Transform::from_xyz(-6.0, iw_sill, z));
    }
    // Broken office door lying in the hall.
    b.piece(Vec3::new(-8.4, 0.03, -0.9), Vec3::new(0.9, 0.045, 2.05), Quat::from_rotation_y(0.4), &wood, Vec3::ZERO);
    b.invisible(Vec3::new(-9.2, 0.0, -1.9), Vec3::new(-7.6, 0.055, 0.1));

    // Back room (NE): wall along z = -1 with a doorway, wall along x = 5.
    let (bd0, bd1) = (7.0, 8.6);
    split_z(&mut b, Vec3::new(5.0, WALL_BOTTOM, -1.15), Vec3::new(bd0, H, -0.85), &wall_back, &wall_hall);
    split_z(&mut b, Vec3::new(bd1, WALL_BOTTOM, -1.15), Vec3::new(X1, H, -0.85), &wall_back, &wall_hall);
    split_z(&mut b, Vec3::new(bd0, part_door_h, -1.15), Vec3::new(bd1, H, -0.85), &wall_back, &wall_hall);
    split_x(&mut b, Vec3::new(4.85, WALL_BOTTOM, Z0), Vec3::new(5.15, H, -1.15), &wall_hall, &wall_back);
    // Its door hangs off one hinge.
    b.piece(
        Vec3::new(bd1 - 0.2, 1.0, -1.75),
        Vec3::new(0.045, 2.05, 0.85),
        Quat::from_rotation_y(0.5) * Quat::from_rotation_x(0.12) * Quat::from_rotation_z(-0.08),
        &wood,
        Vec3::ZERO,
    );

    // ========================================================================
    // Roof slab with the collapse
    // ========================================================================
    let roof = |b: &mut Builder, min: Vec3, max: Vec3| {
        b.wall(min, max, &raw);
    };
    roof(&mut b, Vec3::new(ox0, H, oz0), Vec3::new(HOLE_MIN.x, H + ROOF, oz1));
    roof(&mut b, Vec3::new(HOLE_MAX.x, H, oz0), Vec3::new(ox1, H + ROOF, oz1));
    roof(&mut b, Vec3::new(HOLE_MIN.x, H, oz0), Vec3::new(HOLE_MAX.x, H + ROOF, HOLE_MIN.y));
    roof(&mut b, Vec3::new(HOLE_MIN.x, H, HOLE_MAX.y), Vec3::new(HOLE_MAX.x, H + ROOF, oz1));
    // Jagged teeth around the hole, with rebar poking out.
    for i in 0..44 {
        let side = i % 4;
        let f = rng.f();
        let (pos, inward) = match side {
            0 => (Vec3::new(HOLE_MIN.x.lerp(HOLE_MAX.x, f), H + ROOF / 2.0, HOLE_MIN.y), Vec3::Z),
            1 => (Vec3::new(HOLE_MIN.x.lerp(HOLE_MAX.x, f), H + ROOF / 2.0, HOLE_MAX.y), Vec3::NEG_Z),
            2 => (Vec3::new(HOLE_MIN.x, H + ROOF / 2.0, HOLE_MIN.y.lerp(HOLE_MAX.y, f)), Vec3::X),
            _ => (Vec3::new(HOLE_MAX.x, H + ROOF / 2.0, HOLE_MIN.y.lerp(HOLE_MAX.y, f)), Vec3::NEG_X),
        };
        let depth = rng.range(0.08, 0.5);
        let size = Vec3::new(rng.range(0.2, 0.6), ROOF * rng.range(0.5, 1.0), depth);
        let yaw = Quat::from_rotation_arc(Vec3::Z, inward);
        let droop = Quat::from_axis_angle(yaw * Vec3::X, rng.range(0.0, 0.35));
        b.piece(pos + inward * depth * 0.45 - Vec3::Y * depth * 0.1, size, droop * yaw, &raw, pos);
        if rng.chance(0.55) {
            let start = pos + Vec3::Y * rng.range(-0.1, 0.1);
            let len = rng.range(0.4, 1.4);
            let mid = start + inward * len * 0.5 - Vec3::Y * rng.range(0.05, 0.3);
            let end = mid + inward * len * 0.3 - Vec3::Y * rng.range(0.2, 0.9);
            b.polyline(&[start, mid, end], 0.007, &rebar_m);
        }
    }
    // Rebar mesh sagging across the hole.
    for i in 0..5 {
        let z = HOLE_MIN.y + 0.4 + i as f32 * 0.65;
        let sag = rng.range(0.3, 1.1);
        let pts: Vec<Vec3> = (0..=8)
            .map(|k| {
                let f = k as f32 / 8.0;
                let x = HOLE_MIN.x.lerp(HOLE_MAX.x, f);
                Vec3::new(x, H + 0.1 - sag * (f * PI).sin(), z + rng.range(-0.05, 0.05))
            })
            .collect();
        if i != 2 {
            b.polyline(&pts, 0.006, &rebar_m);
        } else {
            // One snapped bar dangling.
            b.polyline(&pts[..4], 0.006, &rebar_m);
            b.rod(pts[3], pts[3] + Vec3::new(0.1, -1.1, 0.2), 0.006, &rebar_m);
        }
    }
    // A slab hanging off the east edge of the hole on its rebar.
    let hinge = Vec3::new(HOLE_MAX.x, H + 0.05, 2.8);
    let a: f32 = 1.05;
    let dir = Vec3::new(-a.cos(), -a.sin(), 0.0);
    b.piece(hinge + dir * 0.75, Vec3::new(1.5, 0.3, 1.9), Quat::from_rotation_z(a), &raw, hinge);
    for k in 0..6 {
        let z = 2.0 + k as f32 * 0.32;
        let p = Vec3::new(HOLE_MAX.x + 0.02, H + 0.12, z);
        b.polyline(&[p, p + Vec3::new(-0.1, -0.15, 0.0), p + dir * 0.25 + Vec3::new(0.0, -0.05, 0.0)], 0.007, &rebar_m);
    }
    // A slab fallen on the rubble, forming a ramp.
    let (fs_x0, fs_x1, fs_z0, fs_z1, fs_h): (f32, f32, f32, f32, f32) = (-3.0, -0.4, 1.3, 3.3, 1.1);
    let fs_len = ((fs_z1 - fs_z0).powi(2) + fs_h * fs_h).sqrt();
    let fs_ang = (fs_h / (fs_z1 - fs_z0)).atan();
    b.piece(
        Vec3::new((fs_x0 + fs_x1) / 2.0, fs_h / 2.0 + 0.02, (fs_z0 + fs_z1) / 2.0),
        Vec3::new(fs_x1 - fs_x0, 0.3, fs_len + 0.2),
        Quat::from_rotation_x(-fs_ang) * Quat::from_rotation_y(0.0),
        &raw,
        Vec3::new(3.0, 0.0, 1.0),
    );
    b.slope_z(fs_x0, fs_x1, fs_z0, fs_z1, 0.0, fs_h + 0.15);
    // Broken column under the collapse, its top lying beside it.
    let col_c = Vec2::new(0.0, 3.5);
    b.wall(Vec3::new(col_c.x - 0.25, 0.0, col_c.y - 0.25), Vec3::new(col_c.x + 0.25, 1.25, col_c.y + 0.25), &raw);
    for _ in 0..6 {
        let c = Vec3::new(col_c.x + rng.range(-0.2, 0.2), 1.25 + rng.range(0.0, 0.12), col_c.y + rng.range(-0.2, 0.2));
        b.deco_rock(&rocks[rng.f() as usize % 8], &rubble_m, c, Vec3::new(rng.range(0.15, 0.3), rng.range(0.1, 0.25), rng.range(0.15, 0.3)), rng.rot());
    }
    for (dx, dz) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
        let base = Vec3::new(col_c.x + dx, 1.0, col_c.y + dz);
        let top = base + Vec3::new(dx * rng.range(0.5, 2.5), rng.range(0.5, 1.1), dz * rng.range(0.5, 2.5));
        b.polyline(&[base, base + Vec3::Y * 0.4, top], 0.009, &rebar_m);
    }
    let fallen = Quat::from_rotation_y(0.7) * Quat::from_rotation_z(FRAC_PI_2);
    let fallen_c = Vec3::new(1.4, 0.25, 2.0);
    b.piece(fallen_c, Vec3::new(0.5, 2.6, 0.5), fallen, &raw, Vec3::new(9.0, 0.0, 0.0));
    let axis = fallen * Vec3::Y;
    for k in -2..=2 {
        let p = fallen_c + axis * (k as f32 * 0.5);
        b.invisible(p - Vec3::new(0.28, 0.25, 0.28), p + Vec3::new(0.28, 0.27, 0.28));
    }

    // ========================================================================
    // Drop ceiling
    // ========================================================================
    let damage = |x: f32, z: f32, rng: &mut Rng| -> f32 {
        let d = Vec2::new(x, z).distance(COLLAPSE);
        let collapse = 1.0 - (d / (COLLAPSE_R * 1.9)).min(1.0);
        let room = if x > 5.0 && z < -1.0 {
            0.5
        } else if x < -6.0 && z < -2.0 {
            0.35
        } else {
            0.12
        };
        collapse * 1.2 + room + tex::fbm2(x / 48.0 + 0.5, z / 48.0 + 0.5, 4, 3, 5) * 0.35 + rng.f() * 0.35
    };
    let in_collapse = |x: f32, z: f32| Vec2::new(x, z).distance(COLLAPSE) < COLLAPSE_R;
    let fixtures = [(Vec2::new(-3.3, -4.4)), (Vec2::new(3.3, -4.4)), (Vec2::new(5.7, 2.8)), (Vec2::new(-8.7, 3.4)), (Vec2::new(-9.3, -4.4))];
    let (tw, td) = (0.6, 1.2);
    let nx = ((X1 - X0) / tw).round() as i32;
    let nz = ((Z1 - Z0) / td).ceil() as i32;
    let mut fallen_tiles = Vec::new();
    for ix in 0..nx {
        for iz in 0..nz {
            let cx = X0 + (ix as f32 + 0.5) * tw;
            let cz = (Z0 + (iz as f32 + 0.5) * td).min(Z1 - td / 2.0);
            if in_collapse(cx, cz) {
                continue;
            }
            if fixtures.iter().any(|f| (f.x - cx).abs() < 0.3 && (f.y - cz).abs() < 0.6) {
                continue;
            }
            let dmg = damage(cx, cz, &mut rng);
            let stain = ((dmg - 0.2) * 2.5).clamp(0.0, 3.0) as usize;
            let m = &tile_ms[stain.min(3)];
            let c = Vec3::new(cx, DROP + 0.008, cz);
            if dmg > 0.95 {
                if rng.chance(0.45) {
                    fallen_tiles.push((cx, cz));
                }
            } else if dmg > 0.82 {
                // Hanging from one long edge.
                let ang = rng.range(0.5, 1.4);
                let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                let hinge = c + Vec3::X * side * 0.3;
                let rot = Quat::from_rotation_z(side * ang);
                let center = hinge + rot * Vec3::X * (-side * 0.3);
                b.inst(&tile_mesh, m, Transform::from_translation(center).with_rotation(rot * Quat::from_rotation_x(rng.range(-0.08, 0.08))));
            } else if dmg > 0.7 {
                // Sagging, soaked.
                b.inst(
                    &tile_mesh,
                    m,
                    Transform::from_translation(c - Vec3::Y * rng.range(0.02, 0.07))
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, rng.range(-0.08, 0.08), 0.0, rng.range(-0.1, 0.1))),
                );
            } else {
                b.inst(&tile_mesh, m, Transform::from_translation(c));
            }
        }
    }
    // Grid rails; missing in the collapse, some dangling near it.
    let rail = |b: &mut Builder, rng: &mut Rng, a: Vec3, bb: Vec3| {
        let mid = (a + bb) * 0.5;
        let d = Vec2::new(mid.x, mid.z).distance(COLLAPSE);
        if d < COLLAPSE_R {
            return;
        }
        if d < COLLAPSE_R + 0.9 && rng.chance(0.5) {
            // Hangs down from its far end.
            let end = if Vec2::new(a.x, a.z).distance(COLLAPSE) > Vec2::new(bb.x, bb.z).distance(COLLAPSE) { a } else { bb };
            let other = if end == a { bb } else { a };
            let len = (other - end).length();
            let flat = (other - end).normalize();
            let tip = end + flat * len * 0.55 - Vec3::Y * len * rng.range(0.6, 0.8);
            b.rod(end, tip, 0.012, &grid_m);
            return;
        }
        b.rod(a, bb, 0.012, &grid_m);
    };
    for ix in 0..=nx {
        let x = X0 + ix as f32 * tw;
        for iz in 0..nz {
            let z0 = Z0 + iz as f32 * td;
            let z1 = (z0 + td).min(Z1);
            rail(&mut b, &mut rng, Vec3::new(x, DROP, z0), Vec3::new(x, DROP, z1));
        }
    }
    for iz in 0..=nz {
        let z = (Z0 + iz as f32 * td).min(Z1);
        for ix in 0..nx {
            let x0 = X0 + ix as f32 * tw;
            rail(&mut b, &mut rng, Vec3::new(x0, DROP, z), Vec3::new(x0 + tw, DROP, z));
        }
    }
    // Fallen tiles on the floor, mostly broken.
    for (cx, cz) in fallen_tiles {
        let floor_y = if cx > 5.0 && cz < -1.0 { FLOOD_FLOOR } else { 0.0 };
        let pieces = 1 + (rng.f() * 3.0) as usize;
        for _ in 0..pieces {
            let s = Vec3::new(rng.range(0.25, 0.59), 0.016, rng.range(0.3, 1.19)) / Vec3::new(0.59, 0.016, 1.19);
            let p = Vec3::new(cx + rng.range(-0.5, 0.5), floor_y + 0.012, cz + rng.range(-0.6, 0.6));
            let rot = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(rng.range(-0.15, 0.15));
            let m = tile_ms[2 + (rng.f() * 2.0) as usize].clone();
            if floor_y < 0.0 {
                // Waterlogged tiles float, just.
                let base = Vec3::new(p.x, FLOOD_WATER - 0.004, p.z);
                let e = b.inst(&tile_mesh, &m, Transform::from_translation(base).with_rotation(rot).with_scale(s));
                b.commands.entity(e).insert(Floating { base, rot, phase: rng.range(0.0, TAU) });
            } else {
                b.inst(&tile_mesh, &m, Transform::from_translation(p).with_rotation(rot).with_scale(s));
            }
        }
    }
    // Light fixtures: one fine, one hanging on a single chain, one fallen.
    for (i, f) in fixtures.iter().enumerate() {
        let c = Vec3::new(f.x, DROP + 0.05, f.y);
        let (center, rot) = match i {
            1 => {
                let rot = Quat::from_rotation_x(0.9) * Quat::from_rotation_z(0.15);
                let hang = Vec3::new(f.x, DROP, f.y - 0.55);
                b.rod(Vec3::new(f.x, H, f.y - 0.55), hang, 0.004, &galv_m);
                (hang + rot * Vec3::new(0.0, 0.0, 0.6), rot)
            }
            4 => (Vec3::new(f.x + 0.4, 0.07, f.y + 0.6), Quat::from_rotation_y(0.6) * Quat::from_rotation_z(0.25)),
            _ => (c, Quat::IDENTITY),
        };
        b.piece(center, Vec3::new(0.6, 0.1, 1.2), rot, &Mat { handle: grid_m.clone(), tile: 1.0 }, Vec3::ZERO);
        b.deco(Cuboid::new(0.54, 0.01, 1.14).into(), &diffuser_m, Transform::from_translation(center + rot * Vec3::new(0.0, -0.05, 0.0)).with_rotation(rot));
    }
    // Ducts, pipes and cables above the grid.
    b.piece(Vec3::new(0.0, 4.15, -4.0), Vec3::new(24.0, 0.45, 0.8), Quat::IDENTITY, &Mat { handle: galv_m.clone(), tile: 1.0 }, Vec3::ZERO);
    for k in 0..12 {
        let x = X0 + 1.0 + k as f32 * 2.0;
        b.rod(Vec3::new(x, 4.37, -4.4), Vec3::new(x, H, -4.4), 0.008, &galv_m);
        b.rod(Vec3::new(x, 4.37, -3.6), Vec3::new(x, H, -3.6), 0.008, &galv_m);
    }
    b.rod(Vec3::new(X0, 4.3, 5.6), Vec3::new(HOLE_MIN.x - 0.2, 4.3, 5.6), 0.06, &pipe_m);
    b.rod(Vec3::new(HOLE_MAX.x + 0.6, 4.3, 5.6), Vec3::new(X1, 4.3, 5.6), 0.06, &pipe_m);
    b.polyline(&[Vec3::new(HOLE_MIN.x - 0.2, 4.3, 5.6), Vec3::new(HOLE_MIN.x + 0.8, 3.2, 5.4), Vec3::new(HOLE_MIN.x + 1.3, 2.4, 5.1)], 0.06, &pipe_m);
    // The burst pipe in the back room.
    b.rod(Vec3::new(5.0, 4.3, -5.0), Vec3::new(8.8, 4.3, -5.0), 0.05, &pipe_m);
    b.polyline(&[Vec3::new(8.8, 4.3, -5.0), Vec3::new(9.1, 3.6, -4.8), Vec3::new(9.2, 3.05, -4.6)], 0.05, &pipe_m);
    for _ in 0..12 {
        let x = rng.range(X0 + 1.0, X1 - 1.0);
        let z = rng.range(Z0 + 1.0, Z1 - 1.0);
        if in_collapse(x, z) && rng.chance(0.5) {
            continue;
        }
        let top = Vec3::new(x, DROP + 0.2, z);
        let drop = rng.range(0.6, 2.2);
        let end = top + Vec3::new(rng.range(-0.6, 0.6), -drop, rng.range(-0.6, 0.6));
        let pts: Vec<Vec3> = (0..=6)
            .map(|k| {
                let f = k as f32 / 6.0;
                top.lerp(end, f) + Vec3::new(0.0, -0.25 * (f * PI).sin(), 0.0)
            })
            .collect();
        b.polyline(&pts, 0.005, &cable_m);
    }

    // ========================================================================
    // Columns
    // ========================================================================
    for c in [Vec2::new(-6.0, 3.5), Vec2::new(6.0, 3.5), Vec2::new(-3.0, -4.5), Vec2::new(3.0, -4.5)] {
        b.wall(Vec3::new(c.x - 0.25, 0.0, c.y - 0.25), Vec3::new(c.x + 0.25, H, c.y + 0.25), &raw);
        // Spalled corners showing their bars.
        for _ in 0..2 {
            let (sx, sz) = (if rng.chance(0.5) { 1.0 } else { -1.0 }, if rng.chance(0.5) { 1.0 } else { -1.0 });
            let y0 = rng.range(0.1, 3.5);
            let p = Vec3::new(c.x + sx * 0.245, y0, c.y + sz * 0.245);
            b.rod(p, p + Vec3::Y * rng.range(0.2, 0.6), 0.009, &rebar_m);
        }
    }

    // ========================================================================
    // Rubble
    // ========================================================================
    let rubble = |b: &mut Builder, rng: &mut Rng, center: Vec2, radius: Vec2, count: usize, floor_y: f32| {
        for _ in 0..count {
            let a = rng.range(0.0, TAU);
            let r = rng.f().sqrt();
            let p = center + Vec2::new(a.cos() * radius.x, a.sin() * radius.y) * r;
            let size = 0.04 + 0.42 * rng.f().powi(3) * (1.2 - r);
            let scale = Vec3::new(size * rng.range(0.8, 1.6), size * rng.range(0.5, 1.0), size * rng.range(0.8, 1.6));
            let pos = Vec3::new(p.x, floor_y + scale.y * 0.3, p.y);
            b.deco_rock(&rocks[(rng.f() * 8.0) as usize % 8], &rubble_m, pos, scale, rng.rot());
            if size > 0.2 {
                b.invisible(pos - scale * 0.4 - Vec3::Y * 0.2, pos + Vec3::new(scale.x * 0.4, scale.y * 0.35, scale.z * 0.4));
            }
            if size > 0.15 && rng.chance(0.3) {
                let d = rng.rot() * Vec3::X;
                b.rod(pos, pos + d * rng.range(0.2, 0.6), 0.006, &rebar_m);
            }
        }
    };
    rubble(&mut b, &mut rng, COLLAPSE, Vec2::new(2.6, 2.2), 160, 0.0);
    rubble(&mut b, &mut rng, Vec2::new(-11.2, 2.0), Vec2::new(1.4, 2.2), 70, 0.0);
    rubble(&mut b, &mut rng, Vec2::new(-12.9, 2.0), Vec2::new(0.8, 2.0), 40, -0.02);
    rubble(&mut b, &mut rng, Vec2::new(4.3, 7.2), Vec2::new(1.4, 0.7), 45, 0.0);
    rubble(&mut b, &mut rng, Vec2::new(0.0, 0.0), Vec2::new(11.5, 7.5), 260, 0.0);

    // ========================================================================
    // Props
    // ========================================================================
    // Rusted drums, one on its side.
    let drum = b.meshes.add(Mesh::from(Cylinder::new(0.29, 0.88)).with_generated_tangents().unwrap());
    for (p, rot, solid) in [
        (Vec3::new(10.6, 0.44, 6.2), Quat::IDENTITY, true),
        (Vec3::new(11.2, 0.44, 5.5), Quat::from_rotation_y(1.0), true),
        (Vec3::new(9.7, 0.29, 5.4), Quat::from_rotation_y(0.4) * Quat::from_rotation_x(FRAC_PI_2), true),
        (Vec3::new(10.3, FLOOD_WATER + 0.18, -6.6), Quat::from_rotation_x(0.2), false),
    ] {
        b.inst(&drum, &rust_orange.handle, Transform::from_translation(p).with_rotation(rot));
        if solid {
            b.invisible(p - Vec3::new(0.3, p.y, 0.3), p + Vec3::new(0.3, 0.44, 0.3));
        }
    }
    // Pallets: a stack and one leaning on the wall.
    let pallet = |b: &mut Builder, base: Vec3, rot: Quat| {
        for k in 0..3 {
            let z = (k as f32 - 1.0) * 0.5;
            b.piece(base + rot * Vec3::new(0.0, 0.05, z), Vec3::new(1.2, 0.1, 0.09), rot, &wood, base);
        }
        for k in 0..7 {
            let x = (k as f32 - 3.0) * 0.18;
            b.piece(base + rot * Vec3::new(x, 0.115, 0.0), Vec3::new(0.14, 0.022, 1.15), rot, &wood, base + Vec3::X * x);
        }
    };
    for k in 0..3 {
        pallet(&mut b, Vec3::new(10.5, k as f32 * 0.13, 1.5), Quat::from_rotation_y(k as f32 * 0.07));
    }
    b.invisible(Vec3::new(9.85, 0.0, 0.85), Vec3::new(11.15, 0.4, 2.15));
    pallet(&mut b, Vec3::new(11.75, 0.0, 3.2), Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(-1.3));
    // Rusted shelving with a collapsed shelf and soggy boxes.
    let (sx, sz0, sz1) = (11.55, -0.3, 0.0);
    let _ = (sz0, sz1);
    for (dx, dz) in [(-0.2, 4.5), (0.2, 4.5), (-0.2, 6.3), (0.2, 6.3)] {
        let _ = dx;
        b.piece(Vec3::new(sx + dx, 1.0, dz - 3.5), Vec3::new(0.04, 2.0, 0.04), Quat::IDENTITY, &rust, Vec3::ZERO);
    }
    for (k, y) in [0.1, 0.7, 1.3, 1.9].iter().enumerate() {
        let rot = if k == 1 { Quat::from_rotation_x(0.35) } else { Quat::IDENTITY };
        let yy = if k == 1 { y - 0.15 } else { *y };
        b.piece(Vec3::new(sx, yy, 1.9), Vec3::new(0.45, 0.02, 1.85), rot, &rust, Vec3::new(0.0, *y, 0.0));
    }
    b.invisible(Vec3::new(sx - 0.25, 0.0, 0.95), Vec3::new(sx + 0.25, 2.0, 2.85));
    for (p, s, r) in [
        (Vec3::new(sx, 1.45, 1.4), Vec3::new(0.4, 0.28, 0.45), 0.1),
        (Vec3::new(sx - 0.02, 2.05, 2.3), Vec3::new(0.38, 0.25, 0.5), -0.2),
        (Vec3::new(sx - 0.6, 0.12, 2.4), Vec3::new(0.45, 0.22, 0.4), 0.9),
    ] {
        b.deco(Cuboid::from_size(s).into(), &card_m, Transform::from_translation(p).with_rotation(Quat::from_euler(EulerRot::YXZ, r, 0.05, -0.12)));
    }
    // Office: desk with a note, tipped chair, fallen filing cabinet, papers everywhere.
    let desk = Vec3::new(-10.2, 0.0, -6.8);
    b.piece(desk + Vec3::new(0.0, 0.74, 0.0), Vec3::new(1.6, 0.04, 0.8), Quat::from_rotation_z(0.02), &desk_wood, Vec3::ZERO);
    for (dx, dz) in [(-0.75, -0.35), (0.75, -0.35), (-0.75, 0.35), (0.75, 0.35)] {
        b.piece(desk + Vec3::new(dx, 0.36, dz), Vec3::new(0.05, 0.72, 0.05), Quat::IDENTITY, &rust, Vec3::ZERO);
    }
    b.piece(desk + Vec3::new(0.45, 0.45, 0.0), Vec3::new(0.5, 0.5, 0.72), Quat::IDENTITY, &desk_wood, Vec3::ONE);
    b.invisible(desk - Vec3::new(0.82, 0.0, 0.42), desk + Vec3::new(0.82, 0.76, 0.42));
    let note_pos = desk + Vec3::new(-0.3, 0.762, 0.05);
    let note = b.inst(&paper_mesh, &paper_ms[1], Transform::from_translation(note_pos).with_rotation(Quat::from_rotation_y(0.35)));
    b.commands.entity(note).insert(Interactable {
        prompt: "Read note".into(),
        bounds: Aabb::from_center_size(note_pos, Vec3::new(0.32, 0.05, 0.34)),
        action: Action::Story(crate::story::StoryAction::Note(crate::lore::note_for("Reception").unwrap_or(0))),
    });
    // Chair on its back.
    let chair = Vec3::new(-9.0, 0.0, -5.6);
    let cr = Quat::from_rotation_y(2.2) * Quat::from_rotation_x(-FRAC_PI_2 + 0.1);
    b.piece(chair + Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.45, 0.04, 0.45), cr, &wood, Vec3::ZERO);
    b.piece(chair + cr * Vec3::new(0.0, 0.25, -0.22) + Vec3::Y * 0.25, Vec3::new(0.45, 0.45, 0.03), cr, &wood, Vec3::ZERO);
    // Filing cabinet on its side.
    b.piece(Vec3::new(-7.3, 0.24, -7.2), Vec3::new(1.3, 0.47, 0.62), Quat::from_rotation_y(0.15), &rust, Vec3::ZERO);
    b.invisible(Vec3::new(-8.0, 0.0, -7.6), Vec3::new(-6.6, 0.48, -6.8));
    // Squatter's corner: stained mattress, cans and a bottle.
    let matt = Vec3::new(-10.7, 0.09, 6.6);
    b.deco(Cuboid::new(1.9, 0.18, 0.9).into(), &fabric_m, Transform::from_translation(matt).with_rotation(Quat::from_rotation_y(0.08)));
    b.invisible(matt - Vec3::new(0.95, 0.09, 0.45), matt + Vec3::new(0.95, 0.09, 0.45));
    decal(&mut b, &stain_ms[1], matt + Vec3::Y * 0.091, Vec2::new(0.8, 1.2), Vec3::Y, 0.4);
    let can = b.meshes.add(Cylinder::new(0.033, 0.12));
    for _ in 0..6 {
        let p = matt + Vec3::new(rng.range(-0.4, 1.6), -0.09 + 0.033, rng.range(-1.2, -0.5));
        b.inst(&can, &tin_m, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(FRAC_PI_2)));
    }
    b.deco(Cylinder::new(0.035, 0.3).into(), &bottle_m, Transform::from_xyz(-9.4, 0.15, 6.9));

    // Paper, leaves, glass on the floor.
    for _ in 0..70 {
        let (x, z) = if rng.chance(0.5) {
            (rng.range(X0 + 0.3, -6.3), rng.range(Z0 + 0.3, -2.4))
        } else {
            (rng.range(X0 + 0.5, X1 - 0.5), rng.range(-0.5, Z1 - 0.5))
        };
        if in_collapse(x, z) {
            continue;
        }
        let rot = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(rng.range(-0.05, 0.05));
        let m = &paper_ms[(rng.f() * 3.0) as usize % 3];
        b.inst(&paper_mesh, m, Transform::from_xyz(x, 0.003 + rng.f() * 0.004, z).with_rotation(rot));
    }
    for (center, spread, n) in [(Vec2::new(-11.0, 2.0), Vec2::new(1.5, 2.0), 90), (Vec2::new(4.5, 7.0), Vec2::new(1.5, 1.0), 60), (Vec2::new(-1.2, 2.8), Vec2::new(2.5, 2.0), 50)] {
        for _ in 0..n {
            let p = center + Vec2::new(rng.range(-1.0, 1.0) * spread.x, rng.range(-1.0, 1.0) * spread.y);
            let rot = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(rng.range(-0.3, 0.3));
            b.inst(&leaf_mesh, &leaf_ms[(rng.f() * 3.0) as usize % 3], Transform::from_xyz(p.x, 0.004, p.y).with_rotation(rot).with_scale(Vec3::splat(rng.range(0.7, 1.4))));
        }
    }
    for wx in [-9.0, 9.0, -6.6] {
        for _ in 0..22 {
            let (x, z) = if wx < -6.5 { (rng.range(-6.8, -6.2), rng.range(-5.9, -3.5)) } else { (wx + rng.range(-1.1, 1.1), rng.range(6.6, 7.8)) };
            let s = rng.range(0.02, 0.09);
            let tri = Triangle3d::new(Vec3::ZERO, Vec3::new(s, 0.0, s * rng.range(0.2, 0.8)), Vec3::new(s * rng.range(-0.3, 0.6), 0.0, s));
            b.deco(tri.into(), &glass_m, Transform::from_xyz(x, 0.004, z).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))));
        }
    }

    // Paint flakes curling off the walls, and chips along the skirting.
    let flake = |b: &mut Builder, rng: &mut Rng, p: Vec3, n: Vec3, m: &Handle<StandardMaterial>| {
        let s = Vec3::new(rng.range(0.03, 0.14), rng.range(0.02, 0.1), 0.0015);
        let face = Quat::from_rotation_y(n.x.atan2(n.z));
        let curl = Quat::from_rotation_x(-rng.range(0.15, 0.9)) * Quat::from_rotation_z(rng.range(-0.4, 0.4));
        let rot = face * curl;
        let center = p + n * 0.004 + rot * Vec3::new(0.0, -s.y * 0.5, 0.0);
        b.commands.spawn((Mesh3d(unit_cube.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(center).with_rotation(rot).with_scale(s), NotShadowCaster));
    };
    for _ in 0..260 {
        // Pick a wall face in the hall.
        let (p, n) = match (rng.f() * 4.0) as i32 {
            0 => (Vec3::new(rng.range(-5.5, 4.8), rng.range(0.3, 3.3), Z0), Vec3::Z),
            1 => (Vec3::new(X1, rng.range(0.3, 3.3), rng.range(-0.6, 7.8)), Vec3::NEG_X),
            2 => (Vec3::new(X0, rng.range(0.3, 3.3), rng.range(4.0, 7.8)), Vec3::X),
            _ => (Vec3::new(rng.range(X0, X1), rng.range(0.2, sill), Z1), Vec3::NEG_Z),
        };
        flake(&mut b, &mut rng, p, n, &flake_ms[0]);
    }
    for _ in 0..80 {
        let p = Vec3::new(rng.range(X0, -6.2), rng.range(0.3, 3.3), Z0);
        flake(&mut b, &mut rng, p, Vec3::Z, &flake_ms[1]);
    }
    for _ in 0..260 {
        let (x, z) = match (rng.f() * 3.0) as i32 {
            0 => (rng.range(-5.5, 4.8), Z0 + rng.range(0.02, 0.4)),
            1 => (X1 - rng.range(0.02, 0.4), rng.range(-0.6, 7.8)),
            _ => (rng.range(X0, X1), Z1 - rng.range(0.02, 0.4)),
        };
        let s = Vec3::new(rng.range(0.01, 0.05), 0.0015, rng.range(0.01, 0.04));
        b.commands.spawn((
            Mesh3d(unit_cube.clone()),
            MeshMaterial3d(flake_ms[0].clone()),
            Transform::from_xyz(x, 0.002, z).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))).with_scale(s),
            NotShadowCaster,
        ));
    }

    // ========================================================================
    // Water
    // ========================================================================
    let flat = |m: Mesh| m.with_generated_tangents().unwrap();
    // The flooded back room.
    let fw = Vec2::new(X1 - 5.15, -1.15 - Z0);
    b.deco(
        flat(Rectangle::new(fw.x, fw.y).into()),
        &flood_water_m,
        Transform::from_xyz((5.15 + X1) / 2.0, FLOOD_WATER, (Z0 - 1.15) / 2.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    );
    // Puddles: under the roof hole, seeping out of the back room, under the office leak.
    let circle = b.meshes.add(flat(Circle::new(1.0).mesh().resolution(48).into()));
    for (c, r, rot) in PUDDLES {
        let (c, r) = (Vec2::from(c), Vec2::from(r));
        let rot = Quat::from_rotation_y(rot) * Quat::from_rotation_x(-FRAC_PI_2);
        b.inst(&circle, &damp_m, Transform::from_xyz(c.x, 0.0025, c.y).with_rotation(rot).with_scale(Vec3::new(r.x * 1.25, r.y * 1.25, 1.0)));
        b.inst(&circle, &puddle_m, Transform::from_xyz(c.x, 0.004, c.y).with_rotation(rot).with_scale(Vec3::new(r.x, r.y, 1.0)));
    }
    // Floating debris in the flood.
    for _ in 0..10 {
        let base = Vec3::new(rng.range(5.6, 11.6), FLOOD_WATER + 0.002, rng.range(-7.6, -1.6));
        let rot = Quat::from_rotation_y(rng.range(0.0, TAU));
        let e = b.inst(&paper_mesh, &paper_ms[2], Transform::from_translation(base).with_rotation(rot));
        b.commands.entity(e).insert(Floating { base, rot, phase: rng.range(0.0, TAU) });
    }
    for _ in 0..2 {
        let base = Vec3::new(rng.range(6.0, 11.0), FLOOD_WATER + 0.01, rng.range(-7.0, -2.0));
        let rot = Quat::from_rotation_y(rng.range(0.0, TAU));
        let e = b.piece(base, Vec3::new(1.1, 0.03, 0.12), rot, &wood, base);
        b.commands.entity(e).insert(Floating { base, rot, phase: rng.range(0.0, TAU) });
    }
    b.deco(Cylinder::new(0.04, 0.25).into(), &bottle_m, Transform::from_xyz(9.0, FLOOD_WATER + 0.02, -3.2).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    // Submerged chair.
    let sc = Vec3::new(6.5, FLOOD_FLOOR, -6.5);
    b.piece(sc + Vec3::Y * 0.45, Vec3::new(0.45, 0.04, 0.45), Quat::from_rotation_y(0.6), &rust, Vec3::ZERO);
    b.piece(sc + Vec3::new(0.0, 0.7, -0.2), Vec3::new(0.45, 0.5, 0.03), Quat::from_rotation_y(0.6), &rust, Vec3::ZERO);

    // Drips, each with a ripple ring.
    let drop_m = mats.add(StandardMaterial { base_color: Color::srgba(0.8, 0.85, 0.9, 0.5), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.05, ..default() });
    let ring = b.meshes.add(Annulus::new(0.9, 1.0).mesh().resolution(40));
    let drop_mesh = b.meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap());
    for (top, floor_y, period) in [
        (Vec3::new(9.2, 3.0, -4.6), FLOOD_WATER, 1.3),
        (Vec3::new(-3.4, H - 0.05, 1.05), 0.004, 2.1),
        (Vec3::new(-3.0, H - 0.05, 0.5), 0.004, 3.4),
        (Vec3::new(-10.5, DROP, -3.0), 0.004, 2.7),
        (Vec3::new(8.2, DROP, 0.6), 0.004, 4.0),
    ] {
        let rm = mats.add(StandardMaterial {
            base_color: Color::srgba(0.85, 0.9, 0.95, 0.0),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        let ripple = b
            .commands
            .spawn((
                Mesh3d(ring.clone()),
                MeshMaterial3d(rm.clone()),
                Transform::from_xyz(top.x, floor_y + 0.002, top.z).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(Vec3::splat(0.001)),
                Ripple { age: 9.0, mat: rm },
                NotShadowCaster,
            ))
            .id();
        b.commands.spawn((
            Mesh3d(drop_mesh.clone()),
            MeshMaterial3d(drop_m.clone()),
            Transform::from_translation(top).with_scale(Vec3::splat(0.0001)),
            Drip { top, floor: floor_y, t: rng.range(0.0, period), period, ripple },
            NotShadowCaster,
        ));
    }
    commands.insert_resource(WaterMats(vec![(flood_water_m, 4.0), (puddle_m, 1.0)]));

    let mut b = Builder { commands: &mut commands, meshes: &mut meshes, colliders: &mut colliders.0 };

    // ========================================================================
    // Decals: graffiti, leak stains, mould, flood tide-lines
    // ========================================================================
    let red = Vec3::new(0.62, 0.06, 0.05);
    let black = Vec3::new(0.03, 0.03, 0.03);
    let white = Vec3::new(0.88, 0.88, 0.85);
    for (text, fill, outline, drippy, center, size, normal, seed) in [
        ("WAKE UP", red, Some(black), true, Vec3::new(3.2, 1.9, Z0), Vec2::new(3.0, 1.12), Vec3::Z, 1u32),
        ("NO ONE LEFT", white, None, true, Vec3::new(X1, 2.0, 4.2), Vec2::new(4.6, 1.72), Vec3::NEG_X, 2),
        ("VOID", Vec3::new(0.1, 0.25, 0.65), Some(white), false, Vec3::new(-6.75, 1.5, Z1), Vec2::new(1.7, 0.64), Vec3::NEG_Z, 3),
        ("WHO ARE YOU?", black, None, true, Vec3::new(-9.0, 1.85, Z0), Vec2::new(3.6, 1.35), Vec3::Z, 4),
        ("GET OUT", red, None, true, Vec3::new(X1, 1.6, -4.5), Vec2::new(3.2, 1.2), Vec3::NEG_X, 5),
        ("<--", Vec3::new(0.85, 0.45, 0.05), None, true, Vec3::new(10.0, 1.5, -0.85), Vec2::new(1.4, 0.52), Vec3::Z, 6),
        ("RIP", Vec3::new(0.85, 0.75, 0.1), Some(black), false, Vec3::new(6.0, 1.6, 3.25), Vec2::new(0.48, 0.18), Vec3::NEG_Z, 7),
        ("SEE YOU", black, None, false, Vec3::new(X0, 1.4, 6.0), Vec2::new(2.4, 0.9), Vec3::X, 8),
    ] {
        let image = images.add(tex::graffiti(text, fill, outline, drippy, 1.0, 500 + seed));
        let m = decal_mat(&mut mats, image, 0.55);
        decal(&mut b, &m, center, size, normal, 0.0);
    }
    // Leak stains under every window and down from the ceiling.
    for (i, cx) in [-9.0f32, -4.5, 0.0, 9.0].iter().enumerate() {
        decal(&mut b, &stain_ms[i % 3], Vec3::new(*cx + rng.range(-0.4, 0.4), sill - 0.55, Z1), Vec2::new(1.3, 1.6), Vec3::NEG_Z, 0.0);
    }
    for (p, n, s) in [
        (Vec3::new(X1, 2.6, 6.5), Vec3::NEG_X, 1.6),
        (Vec3::new(X1, 2.5, -6.0), Vec3::NEG_X, 2.0),
        (Vec3::new(8.0, 2.5, Z0), Vec3::Z, 1.8),
        (Vec3::new(-11.0, 2.6, Z0), Vec3::Z, 1.6),
        (Vec3::new(X0, 2.6, -5.0), Vec3::X, 1.7),
        (Vec3::new(-4.0, 2.7, Z0), Vec3::Z, 1.4),
        (Vec3::new(-6.15, 2.4, -7.0), Vec3::NEG_X, 1.5),
    ] {
        decal(&mut b, &stain_ms[(rng.f() * 3.0) as usize % 3], p, Vec2::new(s * 0.6, s), n, 0.0);
    }
    // Ceiling-tile leak stain on the slab under the hole edge, and mould in the damp corners.
    for (p, n, s) in [
        (Vec3::new(X1, 0.5, -7.5), Vec3::NEG_X, 1.2),
        (Vec3::new(11.5, 0.6, Z0), Vec3::Z, 1.4),
        (Vec3::new(5.15, 0.5, -7.2), Vec3::X, 1.1),
        (Vec3::new(-11.4, 0.4, Z0), Vec3::Z, 1.0),
        (Vec3::new(X0, 2.9, -7.4), Vec3::X, 0.9),
        (Vec3::new(X1, 0.35, 7.5), Vec3::NEG_X, 0.9),
        (Vec3::new(-2.0, 0.35, Z1), Vec3::NEG_Z, 1.0),
        (Vec3::new(5.6, 3.3, Z0), Vec3::Z, 1.2),
    ] {
        decal(&mut b, &mould_ms[(rng.f() * 2.0) as usize % 2], p, Vec2::splat(s), n, 0.0);
    }
    // Tide-lines round the flooded room.
    let tide = |b: &mut Builder, mats: &mut Assets<StandardMaterial>, center: Vec3, len: f32, n: Vec3| {
        let m = mats.add(StandardMaterial {
            base_color_texture: Some(tide_img.clone()),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.6,
            uv_transform: Affine2::from_scale(Vec2::new(len / 2.5, 1.0)),
            ..default()
        });
        decal(b, &m, center, Vec2::new(len, 1.1), n, 0.0);
    };
    let ty = FLOOD_FLOOR + 0.55;
    tide(&mut b, &mut mats, Vec3::new((5.15 + X1) / 2.0, ty, Z0), X1 - 5.15, Vec3::Z);
    tide(&mut b, &mut mats, Vec3::new(X1, ty, (Z0 - 1.15) / 2.0), -1.15 - Z0, Vec3::NEG_X);
    tide(&mut b, &mut mats, Vec3::new(5.15, ty, (Z0 - 1.15) / 2.0), -1.15 - Z0, Vec3::X);
    tide(&mut b, &mut mats, Vec3::new((5.15 + bd0) / 2.0, ty, -1.15), bd0 - 5.15, Vec3::NEG_Z);
    tide(&mut b, &mut mats, Vec3::new((bd1 + X1) / 2.0, ty, -1.15), X1 - bd1, Vec3::NEG_Z);

    // Big colourful pieces. Images dropped into assets/graffiti/ take these walls first.
    let mut own = photo::user_graffiti().into_iter();
    let own_decal = |b: &mut Builder, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, img: Image, center: Vec3, room: Vec2, normal: Vec3| {
        let aspect = img.width() as f32 / img.height().max(1) as f32;
        let mut size = Vec2::new(room.y * 1.2 * aspect, room.y * 1.2);
        if size.x > room.x * 1.15 {
            size *= room.x * 1.15 / size.x;
        }
        let m = decal_mat(mats, images.add(img), 0.5);
        decal(b, &m, center, size, normal, 0.0);
    };
    for (text, top, bottom, outline, center, size, normal, seed) in [
        ("ECHO", Vec3::new(0.35, 0.9, 0.95), Vec3::new(0.05, 0.3, 0.8), Vec3::new(0.03, 0.05, 0.15), Vec3::new(X0, 1.25, 5.9), Vec2::new(3.8, 1.48), Vec3::X, 11u32),
        ("LOST", Vec3::new(1.0, 0.88, 0.2), Vec3::new(0.95, 0.4, 0.05), Vec3::new(0.2, 0.05, 0.25), Vec3::new(-3.8, 1.3, Z0), Vec2::new(3.6, 1.4), Vec3::Z, 12),
        ("RUST", Vec3::new(0.5, 0.95, 0.4), Vec3::new(0.05, 0.55, 0.45), Vec3::new(0.02, 0.02, 0.02), Vec3::new(-7.3, 1.2, -1.85), Vec2::new(2.4, 0.94), Vec3::Z, 13),
        ("DUST", Vec3::new(1.0, 0.45, 0.75), Vec3::new(0.5, 0.1, 0.55), Vec3::new(0.05, 0.02, 0.08), Vec3::new(X1, 0.9, 1.5), Vec2::new(3.0, 1.17), Vec3::NEG_X, 14),
    ] {
        if let Some((name, img)) = own.next() {
            info!("graffiti: {name}");
            own_decal(&mut b, &mut mats, &mut images, img, center, size, normal);
            continue;
        }
        let image = images.add(tex::graffiti_piece(text, top, bottom, outline, Vec3::new(0.05, 0.04, 0.06), 700 + seed));
        let m = decal_mat(&mut mats, image, 0.5);
        decal(&mut b, &m, center, size, normal, 0.0);
    }
    // Small tags all over.
    let letters: Vec<char> = "ABCDEKLMNOPRSTUVWXY".chars().collect();
    let palette = [
        Vec3::new(0.03, 0.03, 0.03),
        Vec3::new(0.03, 0.03, 0.03),
        Vec3::new(0.9, 0.9, 0.88),
        Vec3::new(0.7, 0.08, 0.06),
        Vec3::new(0.1, 0.3, 0.8),
        Vec3::new(0.6, 0.62, 0.65),
        Vec3::new(0.1, 0.55, 0.2),
        Vec3::new(0.95, 0.8, 0.1),
    ];
    let tag_spots: Vec<(Vec3, Vec3)> = (0..34)
        .map(|_| match (rng.f() * 6.0) as i32 {
            0 => (Vec3::new(rng.range(-5.5, 4.6), rng.range(0.4, 2.6), Z0), Vec3::Z),
            1 => (Vec3::new(X1, rng.range(0.4, 2.8), rng.range(-0.4, 7.6)), Vec3::NEG_X),
            2 => (Vec3::new(X0, rng.range(0.4, 2.8), rng.range(4.2, 7.6)), Vec3::X),
            3 => (Vec3::new(rng.range(-11.5, -6.5), rng.range(0.4, 2.6), Z0), Vec3::Z),
            4 => (Vec3::new(rng.range(9.0, 11.7), rng.range(0.4, 2.0), -0.85), Vec3::Z),
            _ => {
                let piers = [-10.8f32, -6.75, -2.25, 2.25, 6.75, 10.9];
                (Vec3::new(piers[(rng.f() * 6.0) as usize % 6] + rng.range(-0.4, 0.4), rng.range(0.5, 2.8), Z1), Vec3::NEG_Z)
            }
        })
        .collect();
    for (i, (p, n)) in tag_spots.into_iter().enumerate() {
        let len = 2 + (rng.f() * 4.0) as usize;
        // Extra images of your own replace tags, about 1.5 m wide.
        if let Some((name, img)) = own.next() {
            info!("graffiti: {name}");
            let p = Vec3::new(p.x, p.y.max(1.1), p.z);
            own_decal(&mut b, &mut mats, &mut images, img, p, Vec2::new(1.6, 1.0), n);
            continue;
        }
        let word: String = (0..len).map(|_| letters[(rng.f() * letters.len() as f32) as usize % letters.len()]).collect();
        let color = palette[(rng.f() * palette.len() as f32) as usize % palette.len()];
        let image = images.add(tex::graffiti(&word, color, None, rng.chance(0.4), rng.range(0.55, 1.0), 900 + i as u32));
        let m = decal_mat(&mut mats, image, 0.55);
        let w = rng.range(0.5, 1.4);
        decal(&mut b, &m, p, Vec2::new(w, w * 0.375), n, rng.range(-0.12, 0.12));
    }
    // Dark water runs from the ceiling line down the walls.
    let streak_img = images.add(tex::wall_streaks(66));
    let streaks = |b: &mut Builder, mats: &mut Assets<StandardMaterial>, a: f32, bb: f32, fixed: f32, along_x: bool, n: Vec3| {
        let len = bb - a;
        let m = mats.add(StandardMaterial {
            base_color_texture: Some(streak_img.clone()),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.75,
            uv_transform: Affine2::from_scale(Vec2::new(len / 3.0, 1.0)),
            ..default()
        });
        let c = if along_x { Vec3::new((a + bb) / 2.0, DROP - 1.4, fixed) } else { Vec3::new(fixed, DROP - 1.4, (a + bb) / 2.0) };
        decal(b, &m, c, Vec2::new(len, 2.8), n, 0.0);
    };
    streaks(&mut b, &mut mats, -5.85, -door_half, Z0, true, Vec3::Z);
    streaks(&mut b, &mut mats, door_half, 4.85, Z0, true, Vec3::Z);
    streaks(&mut b, &mut mats, -0.85, Z1, X1, false, Vec3::NEG_X);
    streaks(&mut b, &mut mats, breach_z1, Z1, X0, false, Vec3::X);
    streaks(&mut b, &mut mats, -1.85, breach_z0, X0, false, Vec3::X);
    streaks(&mut b, &mut mats, X0, -6.15, Z0, true, Vec3::Z);
    streaks(&mut b, &mut mats, Z0, -2.15, X0, false, Vec3::X);
    streaks(&mut b, &mut mats, 5.15, X1, Z0, true, Vec3::Z);
    streaks(&mut b, &mut mats, Z0, -1.15, X1, false, Vec3::NEG_X);
    streaks(&mut b, &mut mats, bd1, X1, -0.85, true, Vec3::Z);

    // Weeds pushing through cracks, by the smashed window, and outside.
    let weed_ms = [
        mats.add(StandardMaterial { base_color: Color::srgb(0.28, 0.42, 0.12), perceptual_roughness: 0.7, cull_mode: None, double_sided: true, diffuse_transmission: 0.4, ..default() }),
        mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.45, 0.16), perceptual_roughness: 0.7, cull_mode: None, double_sided: true, diffuse_transmission: 0.4, ..default() }),
    ];
    let mut weed_spots: Vec<(Vec3, f32)> = Vec::new();
    for _ in 0..14 {
        weed_spots.push((Vec3::new(rng.range(3.3, 5.6), 0.0, rng.range(7.0, 7.9)), rng.range(0.15, 0.45)));
    }
    for _ in 0..30 {
        let (x, z) = (rng.range(X0 + 0.5, X1 - 0.5), rng.range(-0.5, Z1 - 0.5));
        if !in_collapse(x, z) {
            weed_spots.push((Vec3::new(x, 0.0, z), rng.range(0.08, 0.25)));
        }
    }
    for _ in 0..120 {
        let side = (rng.f() * 4.0) as i32;
        let p = match side {
            0 => Vec3::new(rng.range(-20.0, 20.0), -0.02, Z1 + T + rng.range(0.05, 3.0)),
            1 => Vec3::new(rng.range(-20.0, 20.0), -0.02, Z0 - T - rng.range(0.05, 3.0)),
            2 => Vec3::new(X0 - T - rng.range(0.05, 3.0), -0.02, rng.range(-12.0, 12.0)),
            _ => Vec3::new(X1 + T + rng.range(0.05, 3.0), -0.02, rng.range(-12.0, 12.0)),
        };
        weed_spots.push((p, rng.range(0.2, 0.8)));
    }
    for (p, h) in weed_spots {
        let blades = tex::weed_blades(&mut rng, h);
        let pos: Vec<[f32; 3]> = blades.iter().flat_map(|(a, b2, c)| [a.to_array(), b2.to_array(), c.to_array()]).collect();
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.compute_flat_normals();
        let wm = weed_ms[(rng.f() * 2.0) as usize % 2].clone();
        b.commands.spawn((Mesh3d(b.meshes.add(m)), MeshMaterial3d(wm), Transform::from_translation(p), NotShadowCaster));
    }

    // ========================================================================
    // A two-tone wall in the hall: a darker painted band below the windows.
    // ========================================================================
    {
        let band = 0.9;
        let strip = |b: &mut Builder, min: Vec3, max: Vec3| {
            let c = (min + max) * 0.5;
            b.piece(c, max - min, Quat::IDENTITY, &dado, c);
        };
        for (x0, x1) in [(X0 + 0.02, 3.35), (5.65, X1 - 0.02)] {
            strip(&mut b, Vec3::new(x0, 0.0, Z1 - 0.012), Vec3::new(x1, band, Z1));
        }
        for (x0, x1) in [(-5.85, -1.6), (1.6, 4.85)] {
            strip(&mut b, Vec3::new(x0, 0.0, Z0), Vec3::new(x1, band, Z0 + 0.012));
        }
        for (z0, z1) in [(-1.85, 0.2), (3.8, Z1 - 0.02)] {
            strip(&mut b, Vec3::new(X0, 0.0, z0), Vec3::new(X0 + 0.012, band, z1));
        }
        strip(&mut b, Vec3::new(X1 - 0.012, 0.0, -0.85), Vec3::new(X1, band, Z1 - 0.02));
    }

    // ========================================================================
    // The rest of the building: three more floors and the west wing
    // ========================================================================
    let tag_ms: Vec<Handle<StandardMaterial>> = ["KILROY", "NOBODY", "LOOK UP", "RUN", "ZERO", "ST AGNES", "HELP", "4EVER"]
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let colors = [Vec3::new(0.03, 0.03, 0.03), Vec3::new(0.7, 0.08, 0.06), Vec3::new(0.1, 0.3, 0.8), Vec3::new(0.9, 0.9, 0.88)];
            let img = images.add(tex::graffiti(w, colors[i % 4], None, i % 3 == 0, 0.8, 1500 + i as u32));
            decal_mat(&mut mats, img, 0.55)
        })
        .collect();
    let kit = super::extension::Kit {
        walls: if worn_walls.is_empty() { vec![wall_hall.clone(), wall_office.clone(), wall_back.clone(), wall_white.clone(), wall_grey.clone(), wall_green.clone(), raw.clone(), grunge.clone(), moss.clone(), wall_back.clone(), painted3.clone()] } else { worn_walls.iter().cloned().chain([wall_office.clone(), wall_back.clone(), grunge.clone()]).collect() },
        raw: raw.clone(),
        facade: facade.clone(),
        floor: floor.clone(),
        wood: wood.clone(),
        rust: rust.clone(),
        rebar: rebar_m.clone(),
        rubble: rubble_m.clone(),
        glass: glass_m.clone(),
        pane: pane_m.clone(),
        paper: paper_ms.to_vec(),
        stains: stain_ms.clone(),
        moulds: mould_ms.clone(),
        tags: tag_ms,
        rocks: rocks.clone(),
        paper_mesh: paper_mesh.clone(),
        metal: galv_m.clone(),
        fabric: fabric_m.clone(),
        floor2: floor_dmg.clone(),
        ceiling: ceiling.clone(),
        floors: [floor_dmg.clone(), worn_tiles.clone(), dirty_tiles.clone(), lino.clone()].into_iter().chain(more_floors.iter().cloned()).collect(),
        duct: Mat { handle: duct_h, tile: 1.4 },
        grate: Mat { handle: grate_h, tile: 1.2 },
        lift: Mat { handle: red_metal_h, tile: 1.8 },
        props: super::extension::Props::load(&assets),
    };
    let ext = super::extension::build(&mut b, &kit, &mut rng);
    super::signs::spawn(b.commands, b.meshes, &mut mats, &mut images, &ext.signs);

    // ---- what the story needs ----------------------------------------------------
    let mut panes: Vec<crate::story::Pane> = Vec::new();
    for (glass, collider, bounds) in hall_panes.iter().chain(ext.panes.iter()) {
        let i = panes.len();
        b.commands.entity(*glass).insert(Interactable {
            prompt: "Break the window".into(),
            bounds: Aabb::new(bounds.min - Vec3::new(0.0, 0.0, 0.4), bounds.max + Vec3::new(0.0, 0.0, 0.4)),
            action: Action::Story(crate::story::StoryAction::BreakWindow(i)),
        });
        panes.push(crate::story::Pane { glass: *glass, collider: *collider, bounds: *bounds, broken: false });
    }
    b.commands.insert_resource(crate::story::Windows(panes));

    // The roll-up door is wired to an alarm. A sign says so.
    let sign_m = mats.add(StandardMaterial { base_color: Color::srgb(0.6, 0.06, 0.04), perceptual_roughness: 0.6, ..default() });
    let sign_pos = Vec3::new(2.5, 1.7, Z0 - T - 0.02);
    b.commands.spawn((
        Mesh3d(b.meshes.add(Cuboid::new(0.7, 0.45, 0.02))),
        MeshMaterial3d(sign_m),
        Transform::from_translation(sign_pos),
        Interactable {
            prompt: "Read the sign".into(),
            bounds: Aabb::from_center_size(sign_pos, Vec3::new(0.8, 0.55, 0.3)),
            action: Action::Message("WARNING: THIS DOOR IS ALARMED. Security responds to any entry. Trespassers will be prosecuted.".into()),
        },
    ));
    let door_box = Aabb::new(Vec3::new(-1.6, 0.0, Z0 - T - 0.4), Vec3::new(1.6, 2.8, Z0));
    b.commands.spawn((
        Transform::from_xyz(0.0, 1.2, Z0 - T),
        Interactable { prompt: "Try the door".into(), bounds: door_box, action: Action::Story(crate::story::StoryAction::TryDoor) },
    ));
    let warn_img = images.add(tex::graffiti("ALARMED", Vec3::new(0.95, 0.95, 0.9), None, false, 0.6, 2001));
    let warn_m = decal_mat(&mut mats, warn_img, 0.6);
    decal(&mut b, &warn_m, sign_pos - Vec3::Z * 0.012, Vec2::new(0.62, 0.23), Vec3::NEG_Z, 0.0);

    let mut rooms: Vec<(String, Aabb)> = vec![
        ("Roof collapse".into(), Aabb::new(Vec3::new(-3.6, -1.0, 0.9), Vec3::new(1.1, 4.0, 4.6))),
        ("Security office".into(), Aabb::new(Vec3::new(X0, -1.0, Z0), Vec3::new(-6.0, 4.0, -2.0))),
        ("Flooded back room".into(), Aabb::new(Vec3::new(5.0, -1.0, Z0), Vec3::new(X1, 4.0, -1.0))),
        ("Entrance".into(), Aabb::new(Vec3::new(-6.0, -1.0, Z0), Vec3::new(5.0, 4.0, -1.0))),
        ("Main hall".into(), Aabb::new(Vec3::new(X0, -1.0, -2.0), Vec3::new(X1, 4.0, Z1))),
    ];
    rooms.extend(ext.rooms.iter().cloned());
    b.commands.insert_resource(crate::story::RoomList(rooms));
    b.commands.insert_resource(crate::security::Vents(ext.vents.clone()));

    // The guard's walking graph: the hall's ground floor, then the wing and upper floors.
    let mut nodes = ext.nodes.clone();
    let mut edges = ext.edges.clone();
    let base = nodes.len();
    let ground = [
        (-9.0, -5.0), (-9.1, -0.8), (-6.0, 2.0), (-8.0, 6.0), (-4.5, 6.8), (3.0, 6.8), (8.5, 5.0), (6.0, 1.5),
        (7.8, 0.2), (7.8, -3.0), (10.5, -5.5), (0.0, -5.0), (-4.0, -4.5), (3.0, -3.0), (-1.5, -1.0), (-10.8, 0.6),
    ];
    for (x, z) in ground {
        let y = if x > 5.0 && z < -1.0 { FLOOD_FLOOR } else { 0.0 };
        nodes.push(Vec3::new(x, y, z));
    }
    for (a, c) in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 10), (7, 14), (14, 11), (11, 12), (11, 13), (13, 7), (12, 14), (2, 14), (1, 15), (15, 2)] {
        edges.push((base + a, base + c));
    }
    edges.push((base + 15, ext.hall_link));
    // His spare batteries are kept up in the nurses' station: the ground floor's cut off.
    let station = Vec3::new(-25.0, super::extension::LEVEL, -4.6);
    let office = (0..nodes.len()).min_by(|x, y| nodes[*x].distance(station).total_cmp(&nodes[*y].distance(station))).unwrap_or(base);
    b.commands.insert_resource(crate::guard::NavGraph::new(nodes, edges, office, base + 11));

    // ---- outside: the clearing, the woods and the shed --------------------------------
    crate::outside::build(&mut b, &mut mats, &mut images, &mut rng, &dirt, &wood, &rust, &raw, &galv_m, &outside);
    crate::scenery::build(&mut b, &mut mats, &mut rng);
    crate::hospital::build(&mut b, &assets, &mut mats, &mut rng, &rust, &raw, &galv_m, &Mat { handle: floor.handle.clone(), tile: 3.0 });
    crate::overgrowth::build(&mut b, &assets, &mut mats, &mut images, &mut rng);

    let sun = sun_dir();

    // ========================================================================
    // Light
    // ========================================================================
    b.commands.spawn((
        DirectionalLight {
            // Moonlight: cool and dim, still with crisp shadows.
            color: Color::srgb(0.68, 0.78, 1.0),
            illuminance: 1_300.0,
            shadows_enabled: true,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 1.0,
            // Contact-hardening shadows: sharp where things touch, softer further away.
            soft_shadow_size: Some(SUN_SOFTNESS),
            ..default()
        },
        VolumetricLight,
        // Layer 2 is the player's own body: it casts sun shadows but the camera never draws it.
        crate::body::shadow_layers(),
        Transform::IDENTITY.looking_to(sun, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            minimum_distance: 0.1,
            first_cascade_far_bound: 6.0,
            maximum_distance: 90.0,
            overlap_proportion: 0.25,
        }
        .build(),
    ));
    // Fake bounce: warm light just above each sunlit patch, cool skylight inside each opening.
    let bounce = |b: &mut Builder, p: Vec3, color: Color, intensity: f32, range: f32| {
        // Night: moonlight bounce is a whisper of what sunlight was, and blue.
        let _ = color;
        b.commands.spawn((PointLight { color: Color::srgb(0.62, 0.72, 1.0), intensity: intensity * 0.05, range, shadows_enabled: false, ..default() }, Transform::from_translation(p)));
    };
    for (cx, style) in windows {
        let open_mid = Vec3::new(cx, (sill + head) / 2.0, Z1);
        let t = open_mid.y / -sun.y;
        let land = open_mid + sun * t;
        let strength = if style == WindowStyle::Boarded { 0.5 } else { 1.0 };
        bounce(&mut b, land + Vec3::Y * 1.6, Color::srgb(1.0, 0.66, 0.4), 90_000.0 * strength, 9.0);
        bounce(&mut b, open_mid + Vec3::new(0.0, 0.2, -0.8), Color::srgb(0.7, 0.8, 1.0), 25_000.0, 7.0);
    }
    let hole_mid = Vec3::new((HOLE_MIN.x + HOLE_MAX.x) / 2.0, H, (HOLE_MIN.y + HOLE_MAX.y) / 2.0);
    let land = hole_mid + sun * (H / -sun.y);
    bounce(&mut b, land + Vec3::Y * 1.8, Color::srgb(1.0, 0.66, 0.4), 110_000.0, 10.0);
    bounce(&mut b, Vec3::new(9.5, 0.6, -4.5), Color::srgb(1.0, 0.7, 0.45), 35_000.0, 7.0);
    bounce(&mut b, hole_mid - Vec3::Y * 0.8, Color::srgb(0.7, 0.8, 1.0), 40_000.0, 9.0);
    bounce(&mut b, Vec3::new(-11.0, 1.4, 2.0), Color::srgb(0.7, 0.8, 1.0), 20_000.0, 6.0);
    bounce(&mut b, Vec3::new(0.0, 1.6, -7.2), Color::srgb(0.7, 0.8, 1.0), 25_000.0, 7.0);

    // ========================================================================
    // Air: patchy dust fog for the shafts, and dust motes
    // ========================================================================
    let density = images.add(tex::fog_density(48, 909));
    b.commands.spawn((
        FogVolume {
            density_factor: 0.24,
            density_texture: Some(density),
            scattering: 0.6,
            absorption: 0.04,
            scattering_asymmetry: 0.7,
            light_tint: Color::srgb(0.7, 0.8, 1.0),
            light_intensity: 1.0,
            ..default()
        },
        Transform::from_xyz((super::extension::WX0 + X1) / 2.0, super::extension::LEVEL * super::extension::FLOORS as f32 / 2.0, 0.0).with_scale(Vec3::new(X1 - super::extension::WX0, super::extension::LEVEL * super::extension::FLOORS as f32, Z1 - Z0)),
    ));
    let mote_m = mats.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.29, 0.25),
        alpha_mode: AlphaMode::Add,
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        diffuse_transmission: 0.7,
        ..default()
    });
    let mote_mesh = b.meshes.add(Sphere::new(1.0).mesh().ico(0).unwrap());
    let spawn = Vec3::new(0.0, 1.6, -6.6);
    for _ in 0..6000 {
        let p = spawn + Vec3::new(rng.range(-4.0, 4.0), rng.range(-4.0, 4.0), rng.range(-4.0, 4.0));
        let size = 0.0012 + 0.003 * rng.f().powi(3);
        b.commands.spawn((
            Mesh3d(mote_mesh.clone()),
            MeshMaterial3d(mote_m.clone()),
            Transform::from_translation(p).with_scale(Vec3::splat(size)),
            Dust { seed: rng.f() * 100.0, size },
            NotShadowCaster,
        ));
    }
    let mut dust_bounds = vec![Aabb::new(Vec3::new(X0, FLOOD_WATER, Z0), Vec3::new(X1, DROP + 0.8, Z1))];
    dust_bounds.extend(ext.dust.iter().copied());
    commands.insert_resource(DustBounds(dust_bounds));

    info!("abandoned map built in {:.2}s", started.elapsed().as_secs_f32());
}

// ============================================================================
// Builder helpers specific to this map
// ============================================================================

impl Builder<'_, '_, '_> {
    /// Spawn a shared mesh.
    fn inst(&mut self, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform) -> Entity {
        self.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t)).id()
    }

    fn deco_rock(&mut self, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, pos: Vec3, scale: Vec3, rot: Quat) {
        self.inst(mesh, mat, Transform::from_translation(pos).with_rotation(rot).with_scale(scale));
    }
}

/// A wall split in two along Z: `inner` on the -Z half, `outer` on the +Z half.
fn split_z(b: &mut Builder, min: Vec3, max: Vec3, neg: &Mat, pos: &Mat) {
    let mid = (min.z + max.z) / 2.0;
    b.wall(min, Vec3::new(max.x, max.y, mid), neg);
    b.wall(Vec3::new(min.x, min.y, mid), max, pos);
}
/// North-wall version: the room is on the +Z side.
fn split_z_neg(b: &mut Builder, min: Vec3, max: Vec3, inside: &Mat, outside: &Mat) {
    split_z(b, min, max, outside, inside);
}
/// A wall split along X: `neg` on the -X half, `pos` on the +X half.
fn split_x(b: &mut Builder, min: Vec3, max: Vec3, neg: &Mat, pos: &Mat) {
    let mid = (min.x + max.x) / 2.0;
    b.wall(min, Vec3::new(mid, max.y, max.z), neg);
    b.wall(Vec3::new(mid, min.y, min.z), max, pos);
}
fn split_x_neg(b: &mut Builder, min: Vec3, max: Vec3, inside: &Mat, outside: &Mat) {
    split_x(b, min, max, outside, inside);
}

/// Broken concrete teeth and bars along an edge from `a` to `b`.
fn jagged_edge(b: &mut Builder, rng: &mut Rng, a: Vec3, bb: Vec3, raw: &Mat, rebar: &Handle<StandardMaterial>) {
    let n = ((bb - a).length() / 0.12).ceil() as i32;
    for i in 0..n {
        let p = a.lerp(bb, (i as f32 + rng.f()) / n as f32);
        let s = Vec3::new(rng.range(0.08, 0.22), rng.range(0.06, 0.2), T * rng.range(0.5, 1.0));
        b.piece(p + Vec3::Y * rng.range(-0.05, 0.05), s, Quat::from_euler(EulerRot::XYZ, rng.range(-0.3, 0.3), 0.0, rng.range(-0.5, 0.5)), raw, p);
        if rng.chance(0.35) {
            b.polyline(&[p, p + Vec3::new(rng.range(-0.1, 0.1), rng.range(0.15, 0.4), rng.range(-0.15, 0.15))], 0.006, rebar);
        }
    }
}

/// Ragged edges and bars around the west-wall breach.
/// The double doors from the hall into the wing corridor: a painted steel frame
/// and architrave, one leaf swung wide open, the other
/// hanging off its bottom hinge and leaning into the hall.
fn corridor_doors(b: &mut Builder, z0: f32, z1: f32, top: f32, frame: &Mat, wood: &Mat) {
    let (xo, xi) = (X0 - T, X0);
    let xc = (xo + xi) / 2.0;
    let depth = T + 0.04;
    // Jambs and head, lining the opening.
    for z in [z0 + 0.04, z1 - 0.04] {
        b.piece(Vec3::new(xc, top / 2.0, z), Vec3::new(depth, top, 0.08), Quat::IDENTITY, frame, Vec3::ZERO);
    }
    b.piece(Vec3::new(xc, top - 0.05, (z0 + z1) / 2.0), Vec3::new(depth, 0.1, z1 - z0), Quat::IDENTITY, frame, Vec3::ZERO);
    // Architrave on the hall face.
    for z in [z0 - 0.04, z1 + 0.04] {
        b.piece(Vec3::new(xi + 0.015, top / 2.0, z), Vec3::new(0.03, top + 0.08, 0.1), Quat::IDENTITY, frame, Vec3::ZERO);
    }
    b.piece(Vec3::new(xi + 0.015, top + 0.04, (z0 + z1) / 2.0), Vec3::new(0.03, 0.1, z1 - z0 + 0.18), Quat::IDENTITY, frame, Vec3::ZERO);
    let leaf_w = (z1 - z0) / 2.0 - 0.06;
    let leaf_h = top - 0.15;
    // A leaf hinged at `hinge`, swung open by `a` (0 = shut) into the hall,
    // `dir` = which way it closes along z (+1 from the north jamb, -1 from the south).
    let leaf = |b: &mut Builder, hinge: Vec3, dir: f32, a: f32, lean: Quat| {
        let along = Vec3::new(a.sin(), 0.0, dir * a.cos());
        let rot = Quat::from_rotation_arc(Vec3::Z, along);
        let c = hinge + lean * (along * leaf_w / 2.0 + Vec3::Y * leaf_h / 2.0);
        b.piece(c, Vec3::new(0.045, leaf_h, leaf_w), lean * rot, wood, Vec3::ZERO);
        // Kick plate and push plate.
        let n = rot * Vec3::X;
        b.piece(c + lean * (n * 0.026 - Vec3::Y * (leaf_h / 2.0 - 0.15)), Vec3::new(0.006, 0.25, leaf_w - 0.06), lean * rot, frame, Vec3::ZERO);
        b.piece(c + lean * (n * 0.026 + Vec3::Y * 0.05 + along * (leaf_w / 2.0 - 0.18)), Vec3::new(0.006, 0.3, 0.1), lean * rot, frame, Vec3::ZERO);
    };
    // South leaf: swung right open, square to the wall (clear of the lift doors).
    leaf(b, Vec3::new(xi + 0.03, 0.02, z1 - 0.08), -1.0, 1.5, Quat::IDENTITY);
    // North leaf: torn off its top hinge, sagging out into the hall.
    leaf(b, Vec3::new(xi + 0.03, 0.02, z0 + 0.08), 1.0, 1.05, Quat::from_rotation_z(0.08));
}

#[allow(dead_code)]
fn breach_edges(b: &mut Builder, rng: &mut Rng, z0: f32, z1: f32, top: f32, raw: &Mat, rebar: &Handle<StandardMaterial>) {
    let x = X0 - T / 2.0;
    // Lintel teeth hanging down.
    let n = ((z1 - z0) / 0.18) as i32;
    for i in 0..n {
        let z = z0 + (i as f32 + rng.f()) * (z1 - z0) / n as f32;
        let hang = rng.range(0.05, 0.55) * (1.0 - ((z - (z0 + z1) / 2.0) / ((z1 - z0) / 2.0)).abs()).max(0.2);
        b.piece(Vec3::new(x, top - hang / 2.0, z), Vec3::new(T * rng.range(0.6, 1.0), hang, rng.range(0.12, 0.28)), Quat::from_rotation_x(rng.range(-0.2, 0.2)), raw, Vec3::new(0.0, top, z));
    }
    // Side teeth.
    for (z, dir) in [(z0, 1.0f32), (z1, -1.0)] {
        for k in 0..12 {
            let y = 0.1 + k as f32 * (top - 0.1) / 12.0;
            let out = rng.range(0.03, 0.4);
            b.piece(Vec3::new(x, y, z + dir * out / 2.0), Vec3::new(T * rng.range(0.6, 1.0), rng.range(0.12, 0.26), out), Quat::IDENTITY, raw, Vec3::new(0.0, y, z));
        }
    }
    // Horizontal bars across the hole, bent, some cut.
    for k in 0..5 {
        let y = 0.45 + k as f32 * 0.45;
        for (z, dir) in [(z0, 1.0f32), (z1, -1.0)] {
            let len = rng.range(0.2, 1.1);
            let p0 = Vec3::new(x, y, z);
            let p1 = p0 + Vec3::new(0.0, 0.0, dir * len * 0.6);
            let p2 = p1 + Vec3::new(rng.range(-0.3, 0.3), rng.range(-0.4, 0.1), dir * len * 0.4);
            b.polyline(&[p0, p1, p2], 0.007, rebar);
        }
    }
    for k in 0..6 {
        let z = z0 + 0.3 + k as f32 * (z1 - z0 - 0.6) / 5.0;
        let p0 = Vec3::new(x, top, z);
        b.polyline(&[p0, p0 + Vec3::new(rng.range(-0.1, 0.1), -rng.range(0.3, 0.9), rng.range(-0.15, 0.15))], 0.007, rebar);
    }
}

/// Frames, glass, boards for one south window.
#[allow(clippy::too_many_arguments)]
fn window_dressing(
    b: &mut Builder,
    rng: &mut Rng,
    cx: f32,
    half: f32,
    sill: f32,
    head: f32,
    style: WindowStyle,
    rust: &Mat,
    wood: &Mat,
    glass: &Handle<StandardMaterial>,
    rebar: &Handle<StandardMaterial>,
) {
    let z = Z1 + 0.08;
    let w = half * 2.0;
    let h = head - sill;
    let bar = 0.045;
    let frame = |b: &mut Builder, center: Vec3, size: Vec3, rot: Quat| {
        b.piece(center, size, rot, rust, center);
    };
    match style {
        WindowStyle::Glazed | WindowStyle::Shards | WindowStyle::Bent => {
            frame(b, Vec3::new(cx, sill + bar / 2.0, z), Vec3::new(w, bar, bar), Quat::IDENTITY);
            frame(b, Vec3::new(cx, head - bar / 2.0, z), Vec3::new(w, bar, bar), Quat::IDENTITY);
            frame(b, Vec3::new(cx - half + bar / 2.0, (sill + head) / 2.0, z), Vec3::new(bar, h, bar), Quat::IDENTITY);
            frame(b, Vec3::new(cx + half - bar / 2.0, (sill + head) / 2.0, z), Vec3::new(bar, h, bar), Quat::IDENTITY);
            let transom = sill + h * 0.62;
            for i in 1..3 {
                let x = cx - half + w * i as f32 / 3.0;
                if style == WindowStyle::Bent && i == 2 {
                    // Mullion torn loose and bent inward.
                    b.polyline(&[Vec3::new(x, head, z), Vec3::new(x + 0.1, transom, z - 0.35), Vec3::new(x - 0.2, sill + 0.4, z - 0.6)], 0.02, rebar);
                } else {
                    frame(b, Vec3::new(x, (sill + head) / 2.0, z), Vec3::new(0.03, h, 0.035), Quat::IDENTITY);
                }
            }
            if style == WindowStyle::Bent {
                frame(b, Vec3::new(cx - half * 0.5, transom - 0.12, z - 0.06), Vec3::new(w * 0.55, 0.03, 0.035), Quat::from_rotation_z(-0.2));
            } else {
                frame(b, Vec3::new(cx, transom, z), Vec3::new(w, 0.03, 0.035), Quat::IDENTITY);
            }
            // Glass: whole panes when glazed (some missing), corner shards otherwise.
            let (pw, rows) = (w / 3.0, [(sill, transom), (transom, head)]);
            for i in 0..3 {
                for (r, (y0, y1)) in rows.iter().enumerate() {
                    let px0 = cx - half + pw * i as f32;
                    let keep = match style {
                        WindowStyle::Glazed => !(i == 1 && r == 0) && !(i == 2 && r == 1),
                        _ => false,
                    };
                    if keep {
                        b.deco(Cuboid::new(pw - 0.04, y1 - y0 - 0.04, 0.006).into(), glass, Transform::from_xyz(px0 + pw / 2.0, (y0 + y1) / 2.0, z));
                    } else if style != WindowStyle::Bent || rng.chance(0.4) {
                        for _ in 0..2 {
                            let corner = Vec3::new(if rng.chance(0.5) { px0 + 0.02 } else { px0 + pw - 0.02 }, if rng.chance(0.5) { y0 + 0.02 } else { y1 - 0.02 }, z);
                            let sx = if corner.x < px0 + pw / 2.0 { 1.0 } else { -1.0 };
                            let sy = if corner.y < (y0 + y1) / 2.0 { 1.0 } else { -1.0 };
                            let tri = Triangle3d::new(
                                Vec3::ZERO,
                                Vec3::new(sx * rng.range(0.1, pw * 0.7), 0.0, 0.0),
                                Vec3::new(sx * rng.range(0.0, 0.1), sy * rng.range(0.15, (y1 - y0) * 0.8), 0.0),
                            );
                            b.deco(tri.into(), glass, Transform::from_translation(corner));
                        }
                    }
                }
            }
        }
        WindowStyle::Boarded => {
            let zb = Z1 - 0.03;
            let mut y = sill + 0.08;
            let mut k = 0;
            while y < head - 0.1 {
                let ph = 0.19;
                if k == 3 {
                    // One board has come loose and hangs off a single nail.
                    let pivot = Vec3::new(cx - half - 0.05, y + ph / 2.0, zb);
                    let rot = Quat::from_rotation_z(-1.1);
                    b.piece(pivot + rot * Vec3::new(w * 0.5 + 0.1, 0.0, 0.0), Vec3::new(w + 0.2, ph, 0.025), rot, wood, Vec3::new(0.0, y, 0.0));
                } else {
                    let tilt = rng.range(-0.03, 0.03);
                    b.piece(Vec3::new(cx, y + ph / 2.0, zb), Vec3::new(w + 0.3, ph, 0.025), Quat::from_rotation_z(tilt), wood, Vec3::new(0.0, y * 3.0, 0.0));
                }
                y += ph + rng.range(0.07, 0.16);
                k += 1;
            }
        }
        WindowStyle::Smashed => {
            // Frame torn out: one twisted piece left hanging from the head.
            b.polyline(&[Vec3::new(cx - half + 0.1, head, z), Vec3::new(cx - 0.2, head - 0.5, z - 0.3), Vec3::new(cx - 0.4, head - 1.3, z - 0.2)], 0.022, rebar);
            frame(b, Vec3::new(cx + 0.5, 0.06, 6.9), Vec3::new(1.4, bar, bar), Quat::from_rotation_y(0.7));
        }
    }
}

/// A flat decal on a wall (or floor), lifted a few millimetres off the surface.
pub(super) fn decal(b: &mut Builder, m: &Handle<StandardMaterial>, center: Vec3, size: Vec2, normal: Vec3, spin: f32) {
    let rot = if normal.y.abs() > 0.5 {
        Quat::from_rotation_y(spin) * Quat::from_rotation_x(-FRAC_PI_2)
    } else {
        Quat::from_rotation_y(normal.x.atan2(normal.z)) * Quat::from_rotation_z(spin)
    };
    let lift = 0.004 + (center.x * 13.1 + center.y * 7.3 + center.z * 3.7).sin().abs() * 0.002;
    b.commands.spawn((
        Mesh3d(b.meshes.add(Rectangle::new(size.x, size.y))),
        MeshMaterial3d(m.clone()),
        Transform::from_translation(center + normal * lift).with_rotation(rot),
        NotShadowCaster,
    ));
}

/// A broken concrete chunk: a lumpy, flattened, flat-shaded icosphere.
fn rock_mesh(seed: u32) -> Mesh {
    let mut m = Sphere::new(0.5).mesh().ico(1).unwrap();
    if let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in pos.iter_mut() {
            let v = Vec3::from(*p);
            let n = tex::hash((v.x * 97.0) as i32, (v.y * 97.0) as i32, (v.z * 97.0) as i32, seed);
            let v = v * (0.7 + 0.6 * n);
            *p = [v.x, v.y * 0.65, v.z];
        }
    }
    m.duplicate_vertices();
    m.compute_flat_normals();
    m
}

// ============================================================================
// Effects
// ============================================================================

/// Dust motes drift on slow air currents in a box around the player and are
/// wrapped to the far side when they leave it. They only show in the sun.
fn dust(
    time: Res<Time>,
    bounds: Option<Res<DustBounds>>,
    cam: Query<&GlobalTransform, With<WorldCamera>>,
    mut q: Query<(&mut Transform, &Dust)>,
) {
    let Some(bounds) = bounds else { return };
    let Ok(cam) = cam.single() else { return };
    let c = cam.translation();
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.05);
    const R: f32 = 4.0;
    q.par_iter_mut().for_each(|(mut tr, d)| {
        let s = d.seed;
        let drift = Vec3::new(
            (t * 0.21 + s * 17.0).sin() + 0.5 * (t * 0.53 + s * 5.0).sin(),
            (t * 0.17 + s * 11.0).sin() * 0.7 - 0.12,
            (t * 0.19 + s * 13.0).cos() + 0.5 * (t * 0.47 + s * 7.0).cos(),
        ) * 0.03;
        let mut p = tr.translation + drift * dt;
        for i in 0..3 {
            let rel = p[i] - c[i];
            if rel > R {
                p[i] -= 2.0 * R;
            } else if rel < -R {
                p[i] += 2.0 * R;
            }
        }
        tr.translation = p;
        let inside = bounds.0.iter().any(|b| b.contains(p));
        let edge = 1.0 - smoothstep(R * 0.7, R, (p - c).abs().max_element());
        tr.scale = Vec3::splat(if inside { (d.size * edge).max(1e-5) } else { 1e-5 });
    });
}

/// Drops swell at the leak, fall, and start a ripple where they land.
fn drips(time: Res<Time>, mut q: Query<(&mut Transform, &mut Drip)>, mut ripples: Query<&mut Ripple>) {
    let dt = time.delta_secs().min(0.05);
    for (mut tr, mut d) in &mut q {
        let fall = (2.0 * (d.top.y - d.floor) / 9.81).sqrt();
        let hang = (d.period - fall).max(0.2);
        d.t += dt;
        if d.t >= hang + fall {
            d.t -= hang + fall;
            if let Ok(mut r) = ripples.get_mut(d.ripple) {
                r.age = 0.0;
            }
        }
        if d.t < hang {
            let s = 0.0045 * (d.t / hang).powf(0.7);
            tr.translation = d.top - Vec3::Y * s;
            tr.scale = Vec3::new(s, s * 1.2, s);
        } else {
            let tt = d.t - hang;
            tr.translation = d.top - Vec3::Y * (0.5 * 9.81 * tt * tt);
            tr.scale = Vec3::new(0.0035, 0.0035 + tt * 0.03, 0.0035);
        }
    }
}

fn ripples(time: Res<Time>, mut q: Query<(&mut Transform, &mut Ripple)>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let dt = time.delta_secs().min(0.05);
    for (mut tr, mut r) in &mut q {
        if r.age > 2.0 {
            continue;
        }
        r.age += dt;
        let f = (r.age / 1.4).min(1.0);
        tr.scale = Vec3::splat(0.01 + 0.3 * f.sqrt());
        if let Some(m) = mats.get_mut(&r.mat) {
            m.base_color = Color::srgba(0.85, 0.9, 0.95, 0.12 * (1.0 - f).powi(2));
        }
    }
}

fn floating(time: Res<Time>, mut q: Query<(&mut Transform, &Floating)>) {
    let t = time.elapsed_secs();
    for (mut tr, f) in &mut q {
        let p = f.phase;
        tr.translation = f.base + Vec3::new((t * 0.07 + p).sin() * 0.05, (t * 0.9 + p).sin() * 0.004, (t * 0.05 + p * 2.0).cos() * 0.05);
        tr.rotation = Quat::from_rotation_y((t * 0.03 + p).sin() * 0.2) * f.rot * Quat::from_rotation_x((t * 0.7 + p).sin() * 0.02);
    }
}

fn drift_fog(time: Res<Time>, mut q: Query<&mut FogVolume>) {
    let dt = time.delta_secs();
    for mut f in &mut q {
        f.density_texture_offset += Vec3::new(0.004, 0.0015, 0.0025) * dt;
    }
}

fn scroll_water(time: Res<Time>, water: Option<Res<WaterMats>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let Some(water) = water else { return };
    let t = time.elapsed_secs();
    for (h, scale) in &water.0 {
        if let Some(m) = mats.get_mut(h) {
            m.uv_transform = Affine2::from_scale_angle_translation(Vec2::splat(*scale), 0.0, Vec2::new(t * 0.012, t * 0.007));
        }
    }
}
