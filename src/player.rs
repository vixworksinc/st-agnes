//! First-person player: feet position + yaw/pitch, axis-aligned box collision
//! against the world's colliders, with step-up for stairs and ramps.

use bevy::core_pipeline::dof::{DepthOfField, DepthOfFieldMode};
use bevy::core_pipeline::experimental::taa::TemporalAntiAliasing;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel, ShadowFilteringMethod};
use bevy::prelude::*;
use bevy::render::camera::PerspectiveProjection;

use crate::world::{Aabb, Colliders, Ladders};
use crate::Controls;

// Counter-Strike style movement (Source rules, in metres): ground friction with a stop
// speed, acceleration toward the wished speed, air acceleration capped so you can
// strafe and redirect but not gain speed in a straight line, bunny-hops kept in check
// on landing, a sprint that ramps up, ducking that takes a moment on the ground and is
// instant in the air (crouch-jumps), and edge friction so you don't slide off ledges.
/// Ground speed walking; sprinting and ducking scale it.
const WALK_SPEED: f32 = 5.4187;
const GROUND_ACCEL: f32 = 10.0;
const GROUND_FRICTION: f32 = 5.0;
const STOP_SPEED: f32 = 2.54;
const AIR_MAX_SPEED: f32 = 0.762;
const AIR_ACCEL: f32 = 10.0;
const GRAVITY: f32 = 20.32;
const MAX_FALL: f32 = 250.0;
const JUMP_SPEED: f32 = 6.81;
const CROUCH_JUMP: f32 = 0.871;
/// Landing faster than this (x walking speed) costs you speed: no endless bunny-hops.
const BHOP_LIMIT: f32 = 1.70;
const BHOP_DROP: f32 = 1.10;
/// You can still jump this long after walking off an edge.
const COYOTE: f32 = 5.0 / 64.0;
const SPRINT_FWD: f32 = 1.4335;
const SPRINT_BACK: f32 = 1.2437;
const CROUCH_SPRINT_FWD: f32 = 0.6541;
const CROUCH_SPRINT_BACK: f32 = 0.5576;
const SPRINT_UP: f32 = 0.2;
const SPRINT_DOWN: f32 = 0.15;
const DUCK_MULT: f32 = 0.433;
const DUCK_TIME: f32 = 0.2;
const EDGE_FRICTION: f32 = 50.0;
const EDGE_LOOK: (f32, f32, f32) = (0.03, 0.30, 1.5);
const EDGE_DOWN: f32 = 0.45;
const RADIUS: f32 = 0.3;
const STAND_HEIGHT: f32 = 1.75;
const CROUCH_HEIGHT: f32 = 1.1;
const EYE_BELOW_TOP: f32 = 0.12;
const STEP_HEIGHT: f32 = 0.45;
const LADDER_SPEED: f32 = 1.6;
pub const SPAWN: Vec3 = Vec3::new(0.0, 0.0, 8.0);
pub const FOV_DEGREES: f32 = 75.0;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Player>()
            .add_systems(Startup, spawn_camera)
            .add_systems(Update, (look, movement, (handheld.run_if(cs_camera), handheld_classic.run_if(not(cs_camera))), third_person).chain())
            .add_systems(Update, tp_shot.run_if(|| std::env::args().any(|a| a == "--tp-shot")))
            .add_systems(PostUpdate, autofocus.after(bevy::transform::TransformSystem::TransformPropagate));
    }
}

/// The camera that sees the world (render layer 0).
#[derive(Component)]
pub struct WorldCamera;

#[derive(Resource)]
pub struct Player {
    pub pos: Vec3, // feet
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub height: f32,
    pub on_ground: bool,
    pub crouching: bool,
    pub sprinting: bool,
    /// 0..1, set on a hard landing; the viewmodel reads and decays it.
    pub land_impact: f32,
    /// Horizontal speed, for head and hand bob.
    pub speed: f32,
    pub bob_time: f32,
    /// This frame's mouse movement, for hand sway.
    pub look_delta: Vec2,
    pub spawn: Vec3,
    pub spawn_yaw: f32,
    /// Tucked into a vent: no moving, the view from inside the duct.
    pub hide: Option<Hide>,
    /// 0..1: how far into a sprint (it ramps up and down).
    pub sprint: f32,
    /// 0..1: how far down into a crouch.
    pub duck: f32,
    /// Seconds since last on the ground.
    pub air_time: f32,
    /// Jumped since last on the ground (no coyote jump after a jump).
    pub jumped: bool,
    /// Camera offset that smooths out stair steps.
    pub step_offset: f32,
    /// Over-the-shoulder view (F5).
    pub third_person: bool,
    /// This frame's movement keys (x strafe, y forward), for the camera bob.
    pub wish: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Hide {
    pub vent: usize,
    pub eye: Vec3,
    pub yaw: f32,
    /// The guard watched you crawl in.
    pub seen: bool,
}

impl Player {
    /// Put the player at a map's start point, facing `yaw` (0 = toward -Z).
    pub fn set_spawn(&mut self, pos: Vec3, yaw: f32) {
        self.spawn = pos;
        self.spawn_yaw = yaw;
        self.pos = pos;
        self.yaw = yaw;
        self.vel = Vec3::ZERO;
    }
}

impl Default for Player {
    fn default() -> Self {
        Self {
            pos: SPAWN,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            height: STAND_HEIGHT,
            on_ground: false,
            crouching: false,
            sprinting: false,
            land_impact: 0.0,
            speed: 0.0,
            bob_time: 0.0,
            look_delta: Vec2::ZERO,
            spawn: SPAWN,
            spawn_yaw: 0.0,
            hide: None,
            sprint: 0.0,
            duck: 0.0,
            air_time: 0.0,
            jumped: false,
            step_offset: 0.0,
            third_person: false,
            wish: Vec2::ZERO,
        }
    }
}

pub fn spawn_camera(mut commands: Commands) {
    let cam = commands.spawn((
        WorldCamera,
        Camera3d::default(),
        Camera { order: 0, hdr: true, ..default() },
        Projection::from(PerspectiveProjection {
            fov: FOV_DEGREES.to_radians(),
            near: 0.05,
            far: 4000.0,
            ..default()
        }),
        Transform::from_translation(SPAWN + Vec3::Y * 1.6),
        // Shadows: temporal anti-aliasing smooths the soft-shadow and ambient-occlusion
        // sampling noise over frames; ambient occlusion darkens corners, creases and
        // the ground right under things, where the sky's light can't reach.
        Msaa::Off,
        TemporalAntiAliasing::default(),
        // A real lens: autofocus on whatever is under the crosshair, the rest soft.
        DepthOfField {
            mode: DepthOfFieldMode::Bokeh,
            focal_distance: 10.0,
            sensor_height: 0.07,
            aperture_f_stops: 2.0,
            max_circle_of_confusion_diameter: 48.0,
            ..default()
        },
        ShadowFilteringMethod::Temporal,
        ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High,
            constant_object_thickness: 0.4,
        },
        // Reflections in wet floors, glass and polished metal: screen-space
        // reflections, which need the deferred renderer (see main.rs).
        bevy::core_pipeline::prepass::DepthPrepass,
        bevy::core_pipeline::prepass::DeferredPrepass,
    )).id();
    if !std::env::args().any(|a| a == "--no-ssr") {
        commands.entity(cam).insert(bevy::pbr::ScreenSpaceReflections {
            perceptual_roughness_threshold: 0.25,
            thickness: 0.25,
            linear_steps: 24,
            linear_march_exponent: 1.0,
            bisection_steps: 4,
            use_secant: true,
        });
    }
}

fn look(
    motion: Res<AccumulatedMouseMotion>,
    controls: Res<Controls>,
    mut p: ResMut<Player>,
) {
    if !controls.locked || controls.frozen {
        p.look_delta = Vec2::ZERO;
        return;
    }
    let d = motion.delta;
    p.look_delta = d;
    p.yaw -= d.x * controls.sensitivity;
    p.pitch -= d.y * controls.sensitivity;
    let lim = std::f32::consts::FRAC_PI_2 - 0.01;
    p.pitch = p.pitch.clamp(-lim, lim);
    if let Some(h) = p.hide {
        // Inside the duct: you can only look out, not round.
        let off = (p.yaw - h.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        p.yaw = h.yaw + off.clamp(-0.55, 0.55);
        p.pitch = p.pitch.clamp(-0.35, 0.3);
    }
}

fn movement(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<Controls>,
    cols: Res<Colliders>,
    ladders: Option<Res<Ladders>>,
    mods: Res<crate::mods::Mods>,
    mut p: ResMut<Player>,
    mut cam: Query<&mut Transform, With<WorldCamera>>,
) {
    if let Some(h) = p.hide {
        p.vel = Vec3::ZERO;
        p.speed = 0.0;
        p.sprinting = false;
        p.crouching = true;
        p.height = CROUCH_HEIGHT;
        if let Ok(mut t) = cam.single_mut() {
            t.translation = h.eye;
            t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
        }
        return;
    }
    let on_ladder = ladders.is_some_and(|l| l.0.iter().any(|z| z.contains(p.pos + Vec3::Y * 0.4)));
    let dt = time.delta_secs().min(0.05);
    let active = controls.locked && !controls.frozen;
    let key = |k: KeyCode| active && keys.pressed(k);
    let cols = &cols.0;

    // --- intent -----------------------------------------------------------
    let fwd = key(KeyCode::KeyW) as i32 as f32 - key(KeyCode::KeyS) as i32 as f32;
    let strafe = key(KeyCode::KeyD) as i32 as f32 - key(KeyCode::KeyA) as i32 as f32;
    let input = Vec2::new(strafe, fwd);
    p.wish = input;
    let moving = input.length_squared() > 0.0;
    let want_crouch = key(KeyCode::KeyC) || key(KeyCode::ControlLeft);
    let in_air = !p.on_ground && !on_ladder;

    // --- stance: ducking takes DUCK_TIME on the ground, is instant in the air -
    let old_h = p.height;
    if want_crouch && !mods.fly {
        if in_air {
            if p.duck < 1.0 {
                // Pull the legs up: the head stays where it was (crouch-jumping).
                p.duck = 1.0;
                p.height = CROUCH_HEIGHT;
                p.pos.y += old_h - CROUCH_HEIGHT;
            }
        } else {
            p.duck = (p.duck + dt / DUCK_TIME).min(1.0);
        }
    } else if p.duck > 0.0 {
        if in_air {
            // Legs back down if there's room below, else stand up into the room above.
            let down = p.pos - Vec3::Y * (STAND_HEIGHT - p.height);
            let pre = overlapping(cols, p.pos, p.height);
            if new_hits(cols, &pre, down, STAND_HEIGHT).next().is_none() {
                p.pos = down;
                p.duck = 0.0;
                p.height = STAND_HEIGHT;
            } else if !head_blocked(cols, p.pos, p.height, STAND_HEIGHT) {
                p.duck = 0.0;
                p.height = STAND_HEIGHT;
            }
        } else if !head_blocked(cols, p.pos, p.height, STAND_HEIGHT) {
            p.duck = (p.duck - dt / DUCK_TIME).max(0.0);
        }
    }
    if !in_air {
        p.height = STAND_HEIGHT + (CROUCH_HEIGHT - STAND_HEIGHT) * p.duck;
    }
    p.crouching = p.duck > 0.0;
    let ducking = want_crouch || p.crouching;

    // --- sprint: ramps up and down, any direction, slower going backwards ----
    let want_sprint = key(KeyCode::ShiftLeft) && moving && !controls.walk_only;
    p.sprint = if want_sprint { (p.sprint + dt / SPRINT_UP).min(1.0) } else { (p.sprint - dt / SPRINT_DOWN).max(0.0) };
    let dir_t = if moving { (input.y / input.length() + 1.0) * 0.5 } else { 1.0 };
    let max_speed = WALK_SPEED
        * if ducking {
            DUCK_MULT + (CROUCH_SPRINT_BACK + (CROUCH_SPRINT_FWD - CROUCH_SPRINT_BACK) * dir_t - DUCK_MULT) * p.sprint
        } else {
            1.0 + (SPRINT_BACK + (SPRINT_FWD - SPRINT_BACK) * dir_t - 1.0) * p.sprint
        }
        * mods.speed_mult();
    p.sprinting = p.sprint > 0.5 && moving && !ducking;

    // Wished direction on the flat (pitch never makes you fly or sink).
    let (s, c) = p.yaw.sin_cos();
    let forward = Vec3::new(-s, 0.0, -c);
    let right = Vec3::new(c, 0.0, -s);
    let wish_dir = (forward * fwd + right * strafe).normalize_or_zero();
    let wish_speed = if moving { max_speed * input.length().min(1.0) } else { 0.0 };

    // --- jump (with a moment's grace after walking off an edge) -------------
    let grounded = p.on_ground || (p.air_time < COYOTE && !p.jumped);
    if !on_ladder && !mods.fly && active && keys.just_pressed(KeyCode::Space) && grounded {
        let impulse = JUMP_SPEED * if p.crouching { CROUCH_JUMP } else { 1.0 };
        if p.vel.y < impulse {
            p.vel.y = impulse;
        }
        p.on_ground = false;
        p.jumped = true;
        p.air_time = COYOTE;
    }

    let lateral = Vec2::new(p.vel.x, p.vel.z);
    let speed = lateral.length();
    if p.on_ground || on_ladder {
        // --- friction ----------------------------------------------------------
        if speed < 0.01 {
            p.vel.x = 0.0;
            p.vel.z = 0.0;
        } else {
            let control = speed.max(STOP_SPEED);
            let mut drop = control * GROUND_FRICTION * dt;
            // Edge friction: standing still at a drop, stop dead instead of sliding off.
            if !moving && !on_ladder {
                let dir = Vec3::new(lateral.x, 0.0, lateral.y) / speed;
                let ahead = (speed * dt * EDGE_LOOK.2).clamp(EDGE_LOOK.0, EDGE_LOOK.1);
                let from = p.pos + dir * ahead + Vec3::Y * 0.1;
                let floor = cols.iter().filter_map(|b| b.ray(from, Vec3::NEG_Y)).any(|d| d <= 0.1 + EDGE_DOWN);
                if !floor {
                    drop += speed * EDGE_FRICTION * dt;
                }
            }
            let k = (speed - drop).max(0.0) / speed;
            p.vel.x *= k;
            p.vel.z *= k;
        }
        // --- ground acceleration -------------------------------------------------
        let current = p.vel.dot(wish_dir);
        let add = wish_speed - current;
        if add > 0.0 {
            let a = (GROUND_ACCEL * dt * wish_speed).min(add);
            p.vel += wish_dir * a;
        }
    } else {
        // --- air acceleration: strafe to turn, but no free speed in a straight line
        let current = p.vel.dot(wish_dir);
        let add = wish_speed.min(AIR_MAX_SPEED) - current;
        if add > 0.0 {
            let a = (AIR_ACCEL * dt * wish_speed).min(add);
            p.vel += wish_dir * a;
        }
    }

    if on_ladder {
        // Climbing: forward/back go up/down, hardly any sideways drift.
        p.vel.y = fwd * LADDER_SPEED;
        p.vel.x *= 0.2;
        p.vel.z *= 0.2;
        p.sprinting = false;
    } else {
        p.vel.y = (p.vel.y - GRAVITY * dt).max(-MAX_FALL);
    }

    // --- mod menu: fly through everything --------------------------------
    if mods.fly {
        let look = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
        let mut v = look * Vec3::new(strafe, 0.0, -fwd);
        if key(KeyCode::Space) {
            v.y += 1.0;
        }
        if key(KeyCode::KeyC) || key(KeyCode::ControlLeft) {
            v.y -= 1.0;
        }
        let fast = if key(KeyCode::ShiftLeft) { 3.0 } else { 1.0 };
        p.vel = v.normalize_or_zero() * 9.0 * fast * mods.speed_mult();
        let step = p.vel * dt;
        p.pos += step;
        p.on_ground = false;
        p.crouching = false;
        p.height = STAND_HEIGHT;
    }
    // --- move with collision, in small substeps ----------------------------
    let start_y = p.pos.y;
    let was_ground = p.on_ground;
    // Small enough steps that even a fast bunny-hop can't tunnel through a wall.
    let steps = if mods.fly { 0 } else { (dt / 0.01).max(p.vel.length() * dt / 0.1).ceil().max(1.0) as u32 };
    let sdt = dt / steps.max(1) as f32;
    let fall_speed = p.vel.y;
    let mut landed = false;
    for _ in 0..steps {
        landed |= step(&mut p, cols, sdt);
    }
    if landed && fall_speed < -4.0 {
        p.land_impact = ((-fall_speed - 4.0) / 8.0).min(1.0);
    }
    if landed {
        // Landing too fast costs speed: bunny-hopping only goes so far.
        let lat = Vec2::new(p.vel.x, p.vel.z).length();
        if lat > WALK_SPEED * BHOP_LIMIT {
            p.vel.x /= BHOP_DROP;
            p.vel.z /= BHOP_DROP;
        }
    }
    if p.on_ground {
        p.air_time = 0.0;
        p.jumped = false;
    } else {
        p.air_time += dt;
    }
    // Stairs: the body pops up a step, the eye eases up after it.
    let dy = p.pos.y - start_y;
    if p.on_ground && was_ground && dy.abs() > 0.005 && dy.abs() < 0.4 {
        p.step_offset -= dy;
    }
    p.step_offset *= (-15.0 * dt).exp();
    if p.step_offset.abs() < 0.001 {
        p.step_offset = 0.0;
    }

    // Fell out of the world: respawn.
    if p.pos.y < -30.0 && !mods.fly {
        let (s, y) = (p.spawn, p.spawn_yaw);
        p.set_spawn(s, y);
    }

    // --- camera -----------------------------------------------------------
    p.speed = Vec2::new(p.vel.x, p.vel.z).length();
    if p.on_ground {
        let sp = p.speed;
        p.bob_time += dt * sp * 1.9;
    }
    // (Head bob, sway and shake: added on top by `handheld`.)
    if let Ok(mut t) = cam.single_mut() {
        t.translation = p.pos + Vec3::Y * (p.height - EYE_BELOW_TOP + p.step_offset);
        t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
    }
}

fn player_box(pos: Vec3, h: f32) -> Aabb {
    Aabb {
        min: Vec3::new(pos.x - RADIUS, pos.y, pos.z - RADIUS),
        max: Vec3::new(pos.x + RADIUS, pos.y + h, pos.z + RADIUS),
    }
}

/// Colliders the player box at `pos` overlaps, ignoring any in `pre`
/// (boxes the player was already inside before this move: overlapping
/// level geometry must never yank the player to its top or bottom).
fn new_hits<'a>(cols: &'a [Aabb], pre: &'a [usize], pos: Vec3, h: f32) -> impl Iterator<Item = &'a Aabb> + 'a {
    let b = player_box(pos, h);
    cols.iter().enumerate().filter(move |(i, c)| b.intersects(c) && !pre.contains(i)).map(|(_, c)| c)
}

fn overlapping(cols: &[Aabb], pos: Vec3, h: f32) -> Vec<usize> {
    let b = player_box(pos, h);
    cols.iter().enumerate().filter(|(_, c)| b.intersects(c)).map(|(i, _)| i).collect()
}

/// True if standing up from `pos` would put the head into something.
fn head_blocked(cols: &[Aabb], pos: Vec3, h_now: f32, h_new: f32) -> bool {
    let pre = overlapping(cols, pos, h_now);
    let blocked = new_hits(cols, &pre, pos, h_new).next().is_some();
    blocked
}

/// How far from the building's walls you can wander (0 = no limit). Set by the
/// map; the woods stop you here.
pub static WORLD_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn past_limit(from: Vec3, to: Vec3) -> bool {
    let limit = f32::from_bits(WORLD_LIMIT.load(std::sync::atomic::Ordering::Relaxed));
    if limit <= 0.0 {
        return false;
    }
    let d = crate::outside::from_building(to.x, to.z);
    d > limit && d > crate::outside::from_building(from.x, from.z)
}

/// One collision substep. Returns true if the player touched down.
fn step(p: &mut Player, cols: &[Aabb], dt: f32) -> bool {
    let was_on_ground = p.on_ground;
    let h = p.height;

    // Horizontal, one axis at a time, with step-up.
    for axis in [0usize, 2] {
        let d = p.vel[axis] * dt;
        if d == 0.0 {
            continue;
        }
        let pre = overlapping(cols, p.pos, h);
        let mut moved = p.pos;
        moved[axis] += d;
        if past_limit(p.pos, moved) {
            p.vel[axis] = 0.0;
            continue;
        }
        let hit: Vec<Aabb> = new_hits(cols, &pre, moved, h).copied().collect();
        if hit.is_empty() {
            p.pos = moved;
            continue;
        }
        // Try stepping up onto the obstacle (stairs, ramp slices, curbs, rubble).
        let top = hit.iter().map(|c| c.max.y).fold(f32::MIN, f32::max);
        let rise = top - p.pos.y;
        if was_on_ground && rise > 0.0 && rise <= STEP_HEIGHT {
            let mut up = moved;
            up.y = top + 0.001;
            if new_hits(cols, &pre, up, h).next().is_none() {
                p.pos = up;
                continue;
            }
        }
        // Blocked: stop against the nearest face.
        p.pos[axis] = if d > 0.0 {
            hit.iter().map(|c| c.min[axis]).fold(f32::MAX, f32::min) - RADIUS - 0.0001
        } else {
            hit.iter().map(|c| c.max[axis]).fold(f32::MIN, f32::max) + RADIUS + 0.0001
        };
        // Never let the push-out move us backwards past where we started.
        p.pos[axis] = if d > 0.0 { p.pos[axis].max(moved[axis] - d) } else { p.pos[axis].min(moved[axis] - d) };
        p.vel[axis] = 0.0;
    }

    // Vertical.
    let pre = overlapping(cols, p.pos, h);
    let start_y = p.pos.y;
    let mut moved = p.pos;
    moved.y += p.vel.y * dt;
    p.on_ground = false;
    let hit: Vec<Aabb> = new_hits(cols, &pre, moved, h).copied().collect();
    if !hit.is_empty() {
        if p.vel.y <= 0.0 {
            // Land on the highest surface we passed, never above where we started.
            let top = hit.iter().map(|c| c.max.y).fold(f32::MIN, f32::max);
            p.pos.y = top.min(start_y).max(moved.y);
            p.on_ground = true;
        } else {
            let bottom = hit.iter().map(|c| c.min.y).fold(f32::MAX, f32::min);
            p.pos.y = (bottom - h - 0.0001).max(start_y).min(moved.y);
        }
        p.vel.y = 0.0;
    } else {
        p.pos.y = moved.y;
        if was_on_ground && p.vel.y <= 0.0 {
            // Snap down small drops (walking down stairs) instead of floating off.
            let mut probe = p.pos;
            probe.y -= STEP_HEIGHT;
            let below = new_hits(cols, &pre, probe, h).map(|c| c.max.y).filter(|y| *y <= p.pos.y + 0.001).fold(f32::MIN, f32::max);
            if below > f32::MIN {
                p.pos.y = below;
                p.on_ground = true;
                p.vel.y = 0.0;
            }
        }
    }
    p.on_ground && !was_on_ground
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: &mut Player, cols: &[Aabb], frames: usize, jump: bool, vx: f32) -> (f32, f32) {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for f in 0..frames {
            let dt = 1.0 / 60.0;
            if jump && p.on_ground && f % 40 == 0 {
                p.vel.y = JUMP_SPEED;
                p.on_ground = false;
            }
            p.vel.x = vx;
            p.vel.y -= GRAVITY * dt;
            for _ in 0..2 {
                step(p, cols, dt / 2.0);
            }
            lo = lo.min(p.pos.y);
            hi = hi.max(p.pos.y);
        }
        (lo, hi)
    }

    fn level() -> Vec<Aabb> {
        vec![
            Aabb { min: Vec3::new(-10.0, -1.0, -10.0), max: Vec3::new(10.0, 0.0, 10.0) },
            // Wall sunk into the floor, like the map's walls.
            Aabb { min: Vec3::new(1.0, -0.45, -5.0), max: Vec3::new(1.3, 4.6, 5.0) },
            // Overlapping rubble and ramp slices.
            Aabb { min: Vec3::new(-2.0, -0.2, -0.5), max: Vec3::new(-1.6, 0.12, 0.5) },
            Aabb { min: Vec3::new(-1.8, -0.2, -0.5), max: Vec3::new(-1.3, 0.2, 0.5) },
        ]
    }

    #[test]
    fn jumping_inside_an_overlap_does_not_teleport() {
        let cols = level();
        let mut p = Player::default();
        p.pos = Vec3::new(0.85, 0.0, 0.0); // box already 0.15 into the wall
        p.on_ground = true;
        let (lo, hi) = run(&mut p, &cols, 400, true, 0.0);
        assert!(lo >= -0.01 && hi < 1.3, "y went {lo}..{hi}");
    }

    #[test]
    fn running_and_jumping_into_wall_and_rubble() {
        let cols = level();
        let mut p = Player::default();
        p.pos = Vec3::new(-3.0, 0.0, 0.0);
        p.on_ground = true;
        let (lo, hi) = run(&mut p, &cols, 600, true, 4.0);
        assert!(lo >= -0.01 && hi < 1.3, "y went {lo}..{hi}");
        assert!(p.pos.x < 1.0 - RADIUS + 0.01, "went through the wall: x = {}", p.pos.x);
    }
}

/// Focus on what the crosshair is on, like a camera's autofocus: quick to
/// settle, a little lag when it has to travel far.
fn autofocus(
    time: Res<Time>,
    cols: Res<Colliders>,
    guards: Query<&crate::guard::Guard>,
    mut cam: Query<(&GlobalTransform, &mut DepthOfField), With<WorldCamera>>,
) {
    let Ok((gt, mut dof)) = cam.single_mut() else { return };
    let origin = gt.translation();
    let dir = gt.forward().as_vec3();
    let mut hit = 120.0f32;
    for c in &cols.0 {
        if let Some(t) = c.ray(origin, dir) {
            if t > 0.05 && t < hit {
                hit = t;
            }
        }
    }
    // People too: focus on the guard if he's what you're looking at.
    for g in &guards {
        // (He's 2.1 m to the cap, head pushed out in front of him.)
        let b = Aabb::new(g.pos - Vec3::new(0.35, 0.0, 0.35), g.pos + Vec3::new(0.35, 2.15, 0.35));
        if let Some(t) = b.ray(origin, dir) {
            hit = hit.min(t.max(0.05));
        }
    }
    // (A cutscene says where to focus, and the camera's moving: no lag.)
    if let Some(d) = crate::tv::focus() {
        dof.focal_distance = d;
        return;
    }
    let target = hit.clamp(0.1, 120.0).ln();
    let now = dof.focal_distance.max(0.1).ln();
    let k = 1.0 - (-time.delta_secs() * 4.0).exp();
    dof.focal_distance = (now + (target - now) * k).exp();
}

/// Smooth 1-D value noise, -1..1.
fn vnoise(t: f32, seed: f32) -> f32 {
    let h = |i: f32| ((i * 127.1 + seed * 311.7).sin() * 43758.545).fract() * 2.0 - 1.0;
    let (i, f) = (t.floor(), t.fract());
    let u = f * f * (3.0 - 2.0 * f);
    h(i) + (h(i + 1.0) - h(i)) * u
}

/// Two octaves of it.
fn wobble(t: f32, seed: f32) -> f32 {
    vnoise(t, seed) * 0.7 + vnoise(t * 2.3 + 5.1, seed + 9.0) * 0.3
}

#[derive(Default)]
struct HandState {
    /// How much of the walking motion is on (eased, so stopping is not a snap).
    amp: f32,
    t: f32,
    /// How out of breath you are, 0..1.
    exertion: f32,
    /// Where in the breath you are (radians), advanced by the current rate each frame.
    breath: f32,
    /// Landing jolt: (intensity, time), a decaying bounce.
    land: (f32, f32),
    /// Motion bob: its clock, how much of it is on, and the smoothed sideways key.
    bob_t: f32,
    bob_w: f32,
    wish_x: f32,
    /// How much of the idle breath is on.
    breath_w: f32,
    /// Pitch lag from speeding up / slowing down (offset, velocity).
    lurch: (f32, f32),
    /// Turn lag: yaw and pitch the view trails behind the mouse by.
    lag: Vec2,
    last_vel: Vec3,
    was_ground: bool,
    roll: f32,
}

/// The view as if you were holding the camera: a dip on every footfall and
/// your weight rolling from foot to foot, a hand that never quite holds still,
/// breathing that gets heavier after a sprint, leaning into turns and strafes,
/// a lurch when you set off or pull up, a spring-damped dip on landing, and
/// the picture trailing a touch behind fast mouse moves.
fn handheld(
    time: Res<Time>,
    p: Res<Player>,
    controls: Res<Controls>,
    guards: Query<&crate::guard::Guard>,
    mut cam: Query<&mut Transform, With<WorldCamera>>,
    mut s: Local<HandState>,
) {
    let Ok(mut t) = cam.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    s.t += dt;
    let tt = s.t;
    let speed = p.speed;
    let moving = (speed / WALK_SPEED).min(1.6);
    let hidden = p.hide.is_some();

    // Exertion: builds while sprinting, eases off slowly.
    let target = if p.sprinting && speed > 1.0 { 1.0 } else { 0.0 };
    s.exertion += (target - s.exertion) * dt * if target > s.exertion { 0.35 } else { 0.12 };
    // Being chased: the hands shake.
    let fear = if guards.single().is_ok_and(|g| g.sees && matches!(g.mode, crate::guard::Mode::Chase | crate::guard::Mode::Tackle(_))) { 1.0 } else { 0.0 };

    // ---- motion bob (the reference controller's) ------------------------------------
    // A figure-eight: up and down twice a stride, side to side once, tilting with it,
    // faster and bigger sprinting, bigger crouched, leaning toward the way you strafe.
    let walking = p.on_ground && !hidden && (speed > 0.15 || p.wish != Vec2::ZERO);
    s.bob_w += ((walking as i32 as f32) - s.bob_w) * (1.0 - (-6.0 * dt).exp());
    let (f0, y0, x0, f1, y1, x1) = if p.crouching { (6.0, 0.0054, 0.0027, 7.471, 0.0108, 0.0054) } else { (6.0, 0.004, 0.002, 7.471, 0.008, 0.004) };
    let sp = p.sprint;
    let (freq, amp_y, amp_x) = (f0 + (f1 - f0) * sp, y0 + (y1 - y0) * sp, x0 + (x1 - x0) * sp);
    let ratio = speed / WALK_SPEED;
    let factor = if speed > 0.15 { ratio.clamp(0.3, 1.3) } else { speed / 0.15 * 0.3 };
    s.bob_t += freq * dt * factor;
    let wish = if p.wish.length_squared() > 1.0 { p.wish.normalize() } else { p.wish };
    s.wish_x += (wish.x - s.wish_x) * (1.0 - (-12.0 * dt).exp());
    let scale = s.bob_w * ratio.clamp(0.0, 1.0);
    let step_y = (s.bob_t * 2.0).sin() * amp_y * scale;
    let sway_x = ((s.bob_t).cos() * amp_x + s.wish_x * amp_x * 0.5) * scale;
    let step_pitch = ((s.bob_t * 2.0).sin() * amp_y * 1.5 * 100.0).to_radians() * scale;
    let step_roll = ((s.bob_t).cos() * amp_x * 100.0 - s.wish_x * amp_x * 4.5 * 100.0).to_radians() * scale;

    // ---- the hand -----------------------------------------------------------------
    let shake = 1.0 + moving * 0.8 + s.exertion * 1.2 + fear * 1.6;
    let hand_yaw = wobble(tt * 0.35, 1.0) * 0.0045 * shake + wobble(tt * 2.6, 7.0) * 0.0009 * shake;
    let hand_pitch = wobble(tt * 0.3, 2.0) * 0.004 * shake + wobble(tt * 2.9, 8.0) * 0.0008 * shake;
    let hand_roll = wobble(tt * 0.25, 3.0) * 0.006 * shake;
    let hand_pos = Vec3::new(wobble(tt * 0.4, 4.0), wobble(tt * 0.45, 5.0), wobble(tt * 0.38, 6.0)) * 0.004 * shake;

    // ---- breathing (the reference's idle breath, deeper when winded or scared) ---------
    let still = p.on_ground && speed <= 0.15 && p.vel.y.abs() < 0.1;
    let rate_b = if still { 4.0 } else { 5.0 };
    s.breath_w += ((still as i32 as f32) - s.breath_w) * (1.0 - (-rate_b * dt).exp());
    let deep = 1.0 + s.exertion * 2.5 + fear * 1.5;
    s.breath = (s.breath + dt * 1.5 * (1.0 + s.exertion * 0.8 + fear * 0.5)) % (std::f32::consts::TAU * 2.0);
    let bw = s.breath_w.max(s.exertion * 0.6) * deep;
    let breath_y = s.breath.sin() * 0.013 * bw;
    let breath_x = (s.breath * 0.5).cos() * 0.011 * bw;
    let breath_pitch = (s.breath.sin() * 0.04 * bw).to_radians();
    let breath_yaw = ((s.breath * 0.5).cos() * 0.03 * bw).to_radians();
    let breath_roll = ((s.breath * 0.5).sin() * 0.05 * bw).to_radians();

    // ---- momentum --------------------------------------------------------------------
    let (sy, cy) = p.yaw.sin_cos();
    let fwd = Vec3::new(-sy, 0.0, -cy);
    let right = Vec3::new(cy, 0.0, -sy);
    let accel = (p.vel - s.last_vel) / dt;
    let prev_vy = s.last_vel.y;
    s.last_vel = p.vel;
    // Setting off pitches you forward a little, pulling up rocks you back.
    let push = if p.on_ground && !hidden { -accel.dot(fwd).clamp(-40.0, 40.0) * 0.00035 } else { 0.0 };
    s.lurch.1 += (push * 60.0 - s.lurch.0 * 90.0 - s.lurch.1 * 14.0) * dt;
    s.lurch.0 += s.lurch.1 * dt;
    // Lean into strafes and turns.
    let strafe = p.vel.dot(right);
    let turn = if controls.locked { -p.look_delta.x * controls.sensitivity / dt } else { 0.0 };
    // Strafe roll, Source style: proportional to sideways speed, capped.
    const ROLL_SPEED: f32 = 300.0;
    const ROLL_ANGLE: f32 = 37.2;
    let side = (strafe.abs() * ROLL_ANGLE / ROLL_SPEED).min(ROLL_ANGLE);
    let want_roll = -(side * strafe.signum()).to_radians() + turn.clamp(-6.0, 6.0) * 0.004;
    s.roll += (want_roll - s.roll) * (dt * ROLL_SPEED / 50.0).min(1.0);
    // The picture trails fast mouse moves a touch, then catches up.
    let d = if controls.locked { -p.look_delta * controls.sensitivity } else { Vec2::ZERO };
    s.lag += d;
    s.lag *= (-dt * 18.0).exp();
    s.lag = s.lag.clamp(Vec2::splat(-0.03), Vec2::splat(0.03));

    // ---- landing -----------------------------------------------------------------------
    // A jolt that bounces out: harder the faster you came down.
    if p.on_ground && !s.was_ground {
        let impact = -prev_vy;
        if impact > 1.5 {
            s.land = ((impact * 0.015).clamp(0.0, 0.25), 0.0);
        }
    }
    s.was_ground = p.on_ground;
    let (mut land_y, mut land_pitch) = (0.0, 0.0);
    if s.land.0 > 0.001 {
        s.land.1 += dt * 9.0;
        let decay = (-s.land.1).exp();
        let wave = -(s.land.1 * 2.0).sin() * s.land.0 * decay;
        land_y = wave;
        land_pitch = (wave * 0.5 * 10.0).to_radians();
        if decay < 0.01 {
            s.land.0 = 0.0;
        }
    }

    // ---- put it together ------------------------------------------------------------------
    let calm = if hidden { 0.4 } else { 1.0 };
    let pos = Vec3::Y * (step_y + breath_y * calm + land_y) + right * (sway_x + breath_x * calm) + hand_pos * calm;
    let yaw = hand_yaw * calm - s.lag.x * 0.35 + breath_yaw;
    let pitch = step_pitch + hand_pitch * calm + breath_pitch + s.lurch.0 - s.lag.y * 0.35 + land_pitch;
    let roll = step_roll + hand_roll * calm + s.roll + breath_roll;
    t.translation += pos;
    t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw + yaw, (p.pitch + pitch).clamp(-1.55, 1.55), roll);
}

/// --tp-shot: over the shoulder, then the pause menu over it (shots/tp.png, shots/tp_pause.png).
fn tp_shot(mut commands: Commands, time: Res<Time>, mut p: ResMut<Player>, mut controls: ResMut<Controls>, mut story: ResMut<crate::story::Story>, mut n: Local<u32>, mut exit: EventWriter<AppExit>) {
    let t = time.elapsed_secs();
    story.intro_done = true;
    story.intro_t = 10.0;
    if t > 5.0 {
        p.third_person = true;
        controls.locked = *n < 1;
    }
    for (k, at, name) in [(0, 8.0, "tp"), (1, 9.5, "tp_pause")] {
        if *n == k && t > at {
            *n += 1;
            commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(format!("shots/{name}.png")));
        }
    }
    if t > 11.0 {
        exit.write(AppExit::Success);
    }
}

/// F5: over the shoulder (your own body drawn), and back. Either way the camera
/// ends up where the player can see from: never inside or through a wall.
fn third_person(
    keys: Res<ButtonInput<KeyCode>>,
    controls: Res<Controls>,
    cols: Res<Colliders>,
    mut p: ResMut<Player>,
    mut cam: Query<(Entity, &mut Transform), With<WorldCamera>>,
    mut vm: Query<&mut bevy::render::view::RenderLayers, (With<crate::viewmodel::VmCamera>, Without<WorldCamera>)>,
    mut commands: Commands,
    mut shown: Local<bool>,
) {
    if controls.locked && keys.just_pressed(KeyCode::F5) {
        p.third_person = !p.third_person;
    }
    if *shown != p.third_person {
        *shown = p.third_person;
        let tp = p.third_person;
        if let Ok((e, _)) = cam.single() {
            if tp {
                commands.entity(e).insert(bevy::render::view::RenderLayers::from_layers(&[0, crate::body::BODY_LAYER]));
            } else {
                commands.entity(e).insert(bevy::render::view::RenderLayers::layer(0));
            }
        }
        // (That camera also draws the HUD, the camcorder overlay and the menus: it stays
        // on, it just stops drawing your hands.)
        for mut l in &mut vm {
            *l = bevy::render::view::RenderLayers::layer(if tp { 7 } else { crate::viewmodel::VM_LAYER });
        }
    }
    let Ok((_, mut t)) = cam.single_mut() else { return };
    if p.hide.is_some() {
        return;
    }
    // From the middle of the head, inside the player's own box, out to where the
    // camera wants to be: stop short of anything in the way.
    let head = p.pos + Vec3::Y * (p.height - EYE_BELOW_TOP);
    let want = if p.third_person { t.translation + t.rotation * Vec3::new(0.5, 0.3, 3.0) } else { t.translation };
    let off = want - head;
    let len = off.length();
    if len < 1e-4 {
        return;
    }
    let dir = off / len;
    let hit = cols.0.iter().filter_map(|b| b.ray(head, dir)).filter(|d| *d >= 0.0).fold(f32::MAX, f32::min);
    let keep = 0.12;
    t.translation = if hit < len + keep { head + dir * (hit - keep).max(0.0) } else { want };
}

// ---- the original camcorder camera (Settings: Camera style) ----------------------------

/// Walking speed the camcorder camera was tuned for.
const CLASSIC_WALK: f32 = 4.2;

fn cs_camera(settings: Res<crate::settings::Settings>) -> bool {
    settings.cs_camera
}

#[derive(Default)]
struct ClassicHand {
    /// How much of the walking motion is on (eased, so stopping is not a snap).
    amp: f32,
    t: f32,
    /// How out of breath you are, 0..1.
    exertion: f32,
    /// Where in the breath you are (radians), advanced by the current rate each frame.
    breath: f32,
    /// Landing dip: a damped spring (offset, velocity).
    land: (f32, f32),
    /// Pitch lag from speeding up / slowing down (offset, velocity).
    lurch: (f32, f32),
    /// Turn lag: yaw and pitch the view trails behind the mouse by.
    lag: Vec2,
    last_vel: Vec3,
    was_ground: bool,
    roll: f32,
}

/// The view as if you were holding the camera: a dip on every footfall and
/// your weight rolling from foot to foot, a hand that never quite holds still,
/// breathing that gets heavier after a sprint, leaning into turns and strafes,
/// a lurch when you set off or pull up, a spring-damped dip on landing, and
/// the picture trailing a touch behind fast mouse moves.
fn handheld_classic(
    time: Res<Time>,
    p: Res<Player>,
    controls: Res<Controls>,
    guards: Query<&crate::guard::Guard>,
    mut cam: Query<&mut Transform, With<WorldCamera>>,
    mut s: Local<ClassicHand>,
) {
    let Ok(mut t) = cam.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    s.t += dt;
    let tt = s.t;
    let speed = p.speed;
    let moving = (speed / CLASSIC_WALK).min(1.6);
    let hidden = p.hide.is_some();

    // Exertion: builds while sprinting, eases off slowly.
    let target = if p.sprinting && speed > 1.0 { 1.0 } else { 0.0 };
    s.exertion += (target - s.exertion) * dt * if target > s.exertion { 0.35 } else { 0.12 };
    // Being chased: the hands shake.
    let fear = if guards.single().is_ok_and(|g| g.sees && matches!(g.mode, crate::guard::Mode::Chase | crate::guard::Mode::Tackle(_))) { 1.0 } else { 0.0 };

    // ---- footsteps --------------------------------------------------------------
    // bob_time advances by pi per step (the footstep sounds are on the same clock).
    let ph = p.bob_time;
    let gait = if p.crouching { 0.55 } else if p.sprinting { 1.45 } else { 1.0 };
    let want = if p.on_ground && !hidden { moving.min(1.0) } else { 0.0 };
    s.amp += (want - s.amp) * (dt * 5.0).min(1.0);
    let on = s.amp;
    // A soft dip as the weight lands on each foot and a rise over it: smooth,
    // small, the way a head actually moves (the eyes keep the view steady).
    let lift = ph.sin().powi(2);
    let step_y = (lift - 0.5) * 0.014 * gait * on;
    // Weight shifting foot to foot, barely.
    let sway_x = ph.sin() * 0.006 * gait * on;
    let step_roll = ph.sin() * 0.0025 * gait * on;
    let step_pitch = (0.5 - lift) * 0.0025 * gait * on;

    // ---- the hand -----------------------------------------------------------------
    let shake = 1.0 + moving * 0.8 + s.exertion * 1.2 + fear * 1.6;
    let hand_yaw = wobble(tt * 0.35, 1.0) * 0.0045 * shake + wobble(tt * 2.6, 7.0) * 0.0009 * shake;
    let hand_pitch = wobble(tt * 0.3, 2.0) * 0.004 * shake + wobble(tt * 2.9, 8.0) * 0.0008 * shake;
    let hand_roll = wobble(tt * 0.25, 3.0) * 0.006 * shake;
    let hand_pos = Vec3::new(wobble(tt * 0.4, 4.0), wobble(tt * 0.45, 5.0), wobble(tt * 0.38, 6.0)) * 0.004 * shake;

    // ---- breathing ------------------------------------------------------------------
    let rate = 0.22 + s.exertion * 0.45 + fear * 0.2;
    let depth = 0.006 + s.exertion * 0.016 + fear * 0.005;
    // (Integrated, not time x rate: with the rate changing, that sped up wildly
    // the longer you'd been playing and set the camera shaking.)
    s.breath = (s.breath + dt * rate * std::f32::consts::TAU) % std::f32::consts::TAU;
    let breath = s.breath.sin();
    let breath_y = breath * depth;
    let breath_pitch = breath * depth * 0.35;

    // ---- momentum --------------------------------------------------------------------
    let (sy, cy) = p.yaw.sin_cos();
    let fwd = Vec3::new(-sy, 0.0, -cy);
    let right = Vec3::new(cy, 0.0, -sy);
    let accel = (p.vel - s.last_vel) / dt;
    s.last_vel = p.vel;
    // Setting off pitches you forward a little, pulling up rocks you back.
    let push = if p.on_ground && !hidden { -accel.dot(fwd).clamp(-40.0, 40.0) * 0.00035 } else { 0.0 };
    s.lurch.1 += (push * 60.0 - s.lurch.0 * 90.0 - s.lurch.1 * 14.0) * dt;
    s.lurch.0 += s.lurch.1 * dt;
    // Lean into strafes and turns.
    let strafe = p.vel.dot(right);
    let turn = if controls.locked { -p.look_delta.x * controls.sensitivity / dt } else { 0.0 };
    let want_roll = -strafe * 0.006 + turn.clamp(-6.0, 6.0) * 0.004;
    s.roll += (want_roll - s.roll) * (dt * 6.0).min(1.0);
    // The picture trails fast mouse moves a touch, then catches up.
    let d = if controls.locked { -p.look_delta * controls.sensitivity } else { Vec2::ZERO };
    s.lag += d;
    s.lag *= (-dt * 18.0).exp();
    s.lag = s.lag.clamp(Vec2::splat(-0.03), Vec2::splat(0.03));

    // ---- landing -----------------------------------------------------------------------
    if p.on_ground && !s.was_ground {
        let hit = (-s.last_vel.y).max(0.0);
        let fall = (p.vel.y.min(0.0)).abs().max(hit);
        s.land.1 -= (fall * 0.06).min(0.5) + 0.05;
    }
    s.was_ground = p.on_ground;
    s.land.1 += (-s.land.0 * 160.0 - s.land.1 * 16.0) * dt;
    s.land.0 += s.land.1 * dt;
    s.land.0 = s.land.0.clamp(-0.18, 0.06);

    // ---- put it together ------------------------------------------------------------------
    let calm = if hidden { 0.4 } else { 1.0 };
    let pos = Vec3::Y * (step_y + breath_y * calm + s.land.0) + right * sway_x + hand_pos * calm;
    let yaw = hand_yaw * calm - s.lag.x * 0.35;
    let pitch = step_pitch + hand_pitch * calm + breath_pitch + s.lurch.0 - s.lag.y * 0.35 + s.land.0 * 0.4;
    let roll = step_roll + hand_roll * calm + s.roll;
    t.translation += pos;
    t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw + yaw, (p.pitch + pitch).clamp(-1.55, 1.55), roll);
}
