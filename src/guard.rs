//! The night-shift... well, afternoon-shift security guard.
//!
//! He walks the building on his own along a graph of waypoints (every floor,
//! up and down the stairs), torch in hand. The torch dies every minute or so,
//! and he walks back to the security office for fresh batteries. Loud noises
//! (a window breaking, a camera shutter close by) bring him over to look.
//!
//! He sees in a wide cone (peripheral vision included), much further with his
//! torch on. Stay in his sight for three seconds and he calls the police.

use std::collections::VecDeque;
use std::f32::consts::PI;

use bevy::pbr::VolumetricLight;
use bevy::prelude::*;

use crate::player::{Player, WorldCamera};
use crate::characters::{Joint, JointKind};
use crate::story::{Detection, Noise, Outcome, Story, DETECT_LIMIT};
use crate::textures::Rng;
use crate::world::{Aabb, Colliders, MapChoice};

pub struct GuardPlugin;

/// The guard stops dead while the game is paused (the cursor is free), so he
/// can't walk up and take you down behind the pause menu. Not when hosting a game
/// with others in it: they're still playing (and he leaves the paused host be).
fn live(controls: Res<crate::Controls>, net: Res<crate::net::Net>) -> bool {
    controls.locked || (crate::net::is_host() && !net.remotes.is_empty()) || std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test")
}

impl Plugin for GuardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (spawn_guard, (ambush, think, walk, vision).chain().run_if(live).run_if(crate::net::not_client), orders.run_if(crate::net::not_client), animate).run_if(resource_equals(MapChoice::Abandoned)),
        );
    }
}

/// Waypoints and the straight walkable links between them.
#[derive(Resource)]
pub struct NavGraph {
    pub nodes: Vec<Vec3>,
    pub adj: Vec<Vec<usize>>,
    /// Where the spare batteries are.
    pub office: usize,
    #[allow(dead_code)]
    pub spawn: usize,
}

impl NavGraph {
    pub fn new(nodes: Vec<Vec3>, edges: Vec<(usize, usize)>, office: usize, spawn: usize) -> Self {
        let mut adj = vec![Vec::new(); nodes.len()];
        for (a, b) in edges {
            if a != b && !adj[a].contains(&b) {
                adj[a].push(b);
                adj[b].push(a);
            }
        }
        Self { nodes, adj, office, spawn }
    }

    pub fn nearest(&self, p: Vec3) -> usize {
        // Prefer the same floor: vertical distance counts triple.
        (0..self.nodes.len())
            .min_by(|a, b| {
                let d = |i: usize| {
                    let v = self.nodes[i] - p;
                    Vec2::new(v.x, v.z).length() + v.y.abs() * 3.0
                };
                d(*a).total_cmp(&d(*b))
            })
            .unwrap_or(0)
    }

    /// Shortest path by number of links (they're all short), excluding `from`.
    pub fn path(&self, from: usize, to: usize) -> VecDeque<usize> {
        let mut prev = vec![usize::MAX; self.nodes.len()];
        let mut queue = VecDeque::from([from]);
        prev[from] = from;
        while let Some(n) = queue.pop_front() {
            if n == to {
                break;
            }
            for &m in &self.adj[n] {
                if prev[m] == usize::MAX {
                    prev[m] = n;
                    queue.push_back(m);
                }
            }
        }
        let mut out = VecDeque::new();
        if prev[to] == usize::MAX {
            return out;
        }
        let mut n = to;
        while n != from {
            out.push_front(n);
            n = prev[n];
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Patrol,
    /// Standing still, looking around.
    Pause(f32),
    /// Torch is dead: heading back to the office.
    ToOffice,
    /// Swapping the batteries.
    Changing(f32),
    /// Walking to a noise or where he last saw you.
    Investigate,
    /// Searching the spot.
    Search(f32),
    /// You're in sight: he stops and stares.
    Watching,
    /// He's seen you: running you down.
    Chase,
    /// Lunging at you (seconds since).
    Tackle(f32),
}

#[derive(Component)]
pub struct Guard {
    pub pos: Vec3,
    pub yaw: f32,
    pub mode: Mode,
    at: usize,
    path: VecDeque<usize>,
    battery: f32,
    pub light_on: bool,
    stride: f32,
    look: f32,
    last_seen: Option<Vec3>,
    /// Your velocity when he last saw you (to guess where you ran).
    last_vel: Vec3,
    lost_for: f32,
    /// Seconds left of being on edge after an alarm: faster, sharper, searching.
    hunt: f32,
    /// Dazed after you threw him off: he stands there for this long.
    pub stun: f32,
    /// Whether he can see you this frame.
    pub sees: bool,
    sweep: f32,
    stride_speed: f32,
    /// Where he (and his torch) are looking: his heading plus the sweep.
    look_yaw: f32,
    /// Seconds left of keeping to the upper floors (unless something draws him down).
    calm: f32,
    rng: Rng,
    /// The ambush after the last file: running you down along your own path.
    pub ambush: bool,
    /// Mod menu: stood still where he is / sees no one.
    pub held: bool,
    /// Pinning you in a struggle (struggle.rs moves him): he doesn't walk meanwhile.
    pub pinning: bool,
    pub blind: bool,
    /// Where you went since (and how fast you were going there).
    trail: VecDeque<(Vec3, f32)>,
    /// Whether the first time you came up to floor 1 has been dealt with.
    checked_arrival: bool,
    /// Where he's seen or heard you before, and how fresh it is (1 down to 0 over
    /// a few minutes): on his rounds he goes back to look.
    memory: Vec<(Vec3, f32)>,
    /// Rooms just searched, so a hunt moves on instead of going round in circles.
    searched: VecDeque<usize>,
    /// After giving up on you: when he'll quietly come back to check, and where.
    recheck: Option<(f32, Vec3)>,
}

impl Guard {
    /// Note a place you were (merging with one he already remembers nearby).
    fn remember(&mut self, p: Vec3) {
        if let Some(m) = self.memory.iter_mut().find(|(q, _)| q.distance(p) < 6.0) {
            m.0 = m.0.lerp(p, 0.3);
            m.1 = 1.0;
        } else {
            if self.memory.len() >= 8 {
                let weakest = self.memory.iter().enumerate().min_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).map(|(i, _)| i).unwrap_or(0);
                self.memory.swap_remove(weakest);
            }
            self.memory.push((p, 1.0));
        }
    }
}

#[derive(Component)]
struct GuardTorch;

const WALK: f32 = 1.35;
const HURRY: f32 = 2.4;
/// Flat out after you: slower than your sprint, quicker than your walk.
const RUN: f32 = 5.4;
const EYE: f32 = 1.98;
/// A set of batteries lasts a minute.
const BATTERY: (f32, f32) = (60.0, 60.0);
/// How long he keeps to the upper floors at the start.
const UPSTAIRS_FOR: f32 = 60.0;
/// The ambush: just under your sprint, so stopping (or fumbling a ladder) is fatal.
const AMBUSH_RUN: f32 = 6.3;
const HALF_FOV: f32 = 1.05; // 60 degrees each side: peripheral vision included

fn spawn_guard(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    nav: Option<Res<NavGraph>>,
    existing: Query<(), With<Guard>>,
) {
    let Some(nav) = nav else { return };
    if !existing.is_empty() {
        return;
    }
    let mut rng = Rng::new(4242);
    // He starts at the far end of the top floor, so the way in is quiet.
    let start = nav.nearest(Vec3::new(-46.0, 3.0 * crate::maps::extension::LEVEL, 0.0));
    let reachable = (0..nav.nodes.len()).filter(|n| *n == start || !nav.path(start, *n).is_empty()).count();
    let floors: std::collections::BTreeSet<i32> = (0..nav.nodes.len()).filter(|n| *n == start || !nav.path(start, *n).is_empty()).map(|n| (nav.nodes[n].y / 4.95).round() as i32).collect();
    info!("guard: {reachable}/{} waypoints reachable, floors {floors:?}", nav.nodes.len());
    let pos = nav.nodes[start];
    let root = commands
        .spawn((
            Guard {
                pos,
                yaw: 0.0,
                mode: Mode::Patrol,
                at: start,
                path: VecDeque::new(),
                // A fresh set of batteries: the first trip down is a while off.
                battery: BATTERY.0,
                light_on: true,
                stride: 0.0,
                look: 0.0,
                last_seen: None,
                last_vel: Vec3::ZERO,
                lost_for: 0.0,
                hunt: 0.0,
                stun: 0.0,
                held: false,
                pinning: false,
                blind: false,
                sees: false,
                sweep: 0.0,
                stride_speed: 0.0,
                look_yaw: 0.0,
                calm: UPSTAIRS_FOR,
                rng,
                ambush: false,
                trail: VecDeque::new(),
                checked_arrival: false,
                memory: Vec::new(),
                searched: VecDeque::new(),
                recheck: None,
            },
            Transform::from_translation(pos),
            Visibility::default(),
        ))
        .id();
    let rig = crate::characters::guard(&mut commands, &mut meshes, &mut mats, &mut images, root);
    let light = commands
        .spawn((
            GuardTorch,
            SpotLight {
                color: Color::srgb(1.0, 0.93, 0.8),
                intensity: 650_000.0,
                range: 32.0,
                radius: 0.02,
                shadows_enabled: true,
                soft_shadows_enabled: true,
                inner_angle: 0.2,
                outer_angle: 0.48,
                ..default()
            },
            VolumetricLight,
            // At his torch hand, aimed by `vision` as his eyes sweep.
            Transform::from_xyz(0.24, 1.2, -0.42).with_rotation(Quat::from_rotation_x(-0.2)),
        ))
        .id();
    let _ = rig.torch_hand;
    commands.entity(root).add_child(light);
}

/// Decide where to go next.
fn think(time: Res<Time>, nav: Option<Res<NavGraph>>, player: Res<crate::net::Target>, mut noise: EventReader<Noise>, mut guards: Query<&mut Guard>) {
    let Some(nav) = nav else { return };
    let Ok(mut g) = guards.single_mut() else { return };
    if g.ambush {
        noise.clear();
        return;
    }
    let dt = time.delta_secs().min(0.05);
    g.hunt = (g.hunt - dt).max(0.0);
    let busy = matches!(g.mode, Mode::Chase | Mode::Tackle(_));

    // Torch battery. Mid-chase he doesn't stop to change it.
    if g.light_on {
        g.battery -= dt;
        if g.battery <= 0.0 && !busy {
            g.light_on = false;
            g.mode = Mode::ToOffice;
            let at = g.at;
            g.path = nav.path(at, nav.office);
        }
    }
    if g.battery < -20.0 && g.light_on {
        g.light_on = false;
    }

    // Noises: drop what he's doing and go look (unless he's sorting his torch out).
    // Floors and walls muffle: height counts extra. He knows roughly where it came
    // from, not exactly - except a bang loud enough to place. Once he's on edge
    // (hunting) his ears are sharper.
    let mut heard_at: Option<(Vec3, f32)> = None;
    for Noise(p, radius) in noise.read() {
        let flat = Vec2::new(p.x - g.pos.x, p.z - g.pos.z).length();
        let reach = if g.hunt > 0.0 { radius * 1.3 } else { *radius };
        if flat + (p.y - g.pos.y).abs() * 1.6 < reach {
            let spread = if *radius >= 30.0 { 0.8 } else if g.hunt > 0.0 { g.rng.range(1.0, 3.0) } else { g.rng.range(2.5, 5.5) };
            heard_at = Some((*p, spread));
        }
    }
    // Footsteps: right next to him even walking (not creeping); running, from well
    // down a corridor. He turns round.
    let close = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z).length();
    let ears = if player.sprinting && player.speed > 3.0 { if g.hunt > 0.0 { 11.0 } else { 9.0 } } else if player.speed > 1.0 && !player.crouching { 3.2 } else { 0.0 };
    if close < ears && (player.pos.y - g.pos.y).abs() < 1.5 && player.hide.is_none() && !player.ghost && g.rng.chance(dt * if player.sprinting { 3.0 } else { 2.0 }) {
        heard_at = Some((player.pos, if close < 3.2 { 0.6 } else { 1.5 }));
    }
    if let Some((p, spread)) = heard_at {
        g.remember(p);
        if !busy && !matches!(g.mode, Mode::ToOffice | Mode::Changing(_) | Mode::Watching) {
            let a = g.rng.range(0.0, std::f32::consts::TAU);
            let guess = p + Vec3::new(a.cos(), 0.0, a.sin()) * spread;
            go_near(&mut g, &nav, guess);
            g.mode = Mode::Investigate;
            g.calm = 0.0;
            g.hunt = g.hunt.max(30.0);
        }
    }
    g.calm = (g.calm - dt).max(0.0);
    // Memories fade over about four minutes.
    for m in g.memory.iter_mut() {
        m.1 -= dt / 240.0;
    }
    g.memory.retain(|m| m.1 > 0.0);
    // Coming back to where he gave up on you, when you'd think he'd gone.
    if let Some((t, p)) = g.recheck {
        let t = t - dt;
        g.recheck = Some((t, p));
        if t <= 0.0 && g.mode == Mode::Patrol && !g.ambush {
            g.recheck = None;
            go_near(&mut g, &nav, p);
            g.mode = Mode::Investigate;
            g.hunt = g.hunt.max(20.0);
        }
    }

    // The first time you climb up to floor 1, don't have him standing right there.
    let level = crate::maps::extension::LEVEL;
    if !g.checked_arrival && player.pos.y > level * 0.6 {
        g.checked_arrival = true;
        let near = (g.pos.y - player.pos.y).abs() < 2.0 && g.pos.distance(player.pos) < 30.0;
        if near && !matches!(g.mode, Mode::Chase | Mode::Tackle(_) | Mode::Watching) {
            g.mode = Mode::Patrol;
            send_upstairs(&mut g, &nav, player.pos, 60.0);
        }
    }

    match g.mode {
        Mode::Pause(t) | Mode::Search(t) | Mode::Changing(t) if t > 0.0 => {
            let left = t - dt;
            g.mode = match g.mode {
                Mode::Pause(_) => Mode::Pause(left),
                Mode::Search(_) => Mode::Search(left),
                _ => Mode::Changing(left),
            };
        }
        Mode::Changing(_) => {
            g.light_on = true;
            g.battery = g.rng.range(BATTERY.0, BATTERY.1);
            g.mode = Mode::Patrol;
        }
        Mode::Search(_) if g.last_seen.is_none() => {
            // Nothing there (he only heard something): back up to his rounds upstairs.
            g.mode = Mode::Patrol;
            send_upstairs(&mut g, &nav, player.pos, 45.0);
        }
        Mode::Search(_) => {
            // Nothing. He moves off - and will come back later to check again.
            if let Some(p) = g.last_seen {
                if g.recheck.is_none() && g.hunt <= 0.0 {
                    let t = g.rng.range(25.0, 45.0);
                    g.recheck = Some((t, p));
                }
            }
            g.mode = Mode::Patrol;
        }
        Mode::Pause(_) => g.mode = Mode::Patrol,
        Mode::ToOffice if g.path.is_empty() => g.mode = Mode::Changing(6.0),
        Mode::Investigate if g.path.is_empty() => g.mode = Mode::Search(if g.hunt > 0.0 { 3.5 } else { 6.0 }),
        Mode::Patrol if g.path.is_empty() => {
            if g.hunt > 0.0 && g.last_seen.is_some() {
                // On edge: work through the rooms round where he last saw or heard you.
                let centre = g.last_seen.unwrap_or(g.pos);
                let near: Vec<usize> = (0..nav.nodes.len()).filter(|n| nav.nodes[*n].distance(centre) < 14.0 && *n != g.at && !g.searched.contains(n)).collect();
                if !near.is_empty() {
                    // Favour the rooms the way you were running.
                    let heading = g.last_vel.normalize_or_zero();
                    let mut best = (f32::MIN, near[0]);
                    for n in &near {
                        let d = nav.nodes[*n] - centre;
                        let along = Vec3::new(d.x, 0.0, d.z).normalize_or_zero().dot(heading);
                        let score = along * 0.8 + g.rng.f() * 0.6 - d.length() * 0.02;
                        if score > best.0 {
                            best = (score, *n);
                        }
                    }
                    let pick = best.1;
                    g.searched.push_back(pick);
                    if g.searched.len() > 8 {
                        g.searched.pop_front();
                    }
                    let at = g.at;
                    g.path = nav.path(at, pick);
                }
                if g.path.is_empty() || g.rng.chance(0.15) {
                    g.mode = Mode::Pause(g.rng.range(0.8, 1.8));
                }
            } else if g.calm <= 0.0 && !g.memory.is_empty() && g.rng.chance(0.4) {
                // His rounds take in the places he's run into you before (fresher, likelier).
                let total: f32 = g.memory.iter().map(|m| m.1).sum();
                let mut r = g.rng.f() * total;
                let mut target = g.memory[0].0;
                for m in &g.memory {
                    r -= m.1;
                    if r <= 0.0 {
                        target = m.0;
                        break;
                    }
                }
                go_near(&mut g, &nav, target);
                g.searched.clear();
            } else if g.rng.chance(0.3) {
                g.mode = Mode::Pause(g.rng.range(1.5, 4.0));
            } else {
                // Wander: a few links at a time, not straight back the way he came.
                let mut n = g.at;
                let mut prev = usize::MAX;
                for _ in 0..(2 + (g.rng.f() * 4.0) as usize) {
                    let upstairs = g.calm > 0.0;
                    let options: Vec<usize> = nav.adj[n]
                        .iter()
                        .copied()
                        .filter(|m| *m != prev && (!upstairs || nav.nodes[*m].y > crate::maps::extension::LEVEL * 1.5))
                        .collect();
                    let options = if options.is_empty() { nav.adj[n].clone() } else { options };
                    if options.is_empty() {
                        break;
                    }
                    prev = n;
                    n = options[(g.rng.f() * options.len() as f32) as usize % options.len()];
                    g.path.push_back(n);
                }
            }
        }
        _ => {}
    }
}

/// Path to the closest spot to `p` he can actually reach.
fn go_near(g: &mut Guard, nav: &NavGraph, p: Vec3) {
    let at = g.at;
    let mut order: Vec<usize> = (0..nav.nodes.len()).collect();
    order.sort_by(|a, b| nav.nodes[*a].distance(p).total_cmp(&nav.nodes[*b].distance(p)));
    g.path = order.into_iter().take(40).map(|n| if n == at { VecDeque::from([n]) } else { nav.path(at, n) }).find(|p| !p.is_empty()).unwrap_or_default();
}

/// Walk along the path, turning smoothly. In a chase, straight at you while he can see you.
fn walk(time: Res<Time>, nav: Option<Res<NavGraph>>, player: Res<crate::net::Target>, story: Res<Story>, mut guards: Query<(&mut Guard, &mut Transform)>) {
    let Some(nav) = nav else { return };
    let Ok((mut g, mut t)) = guards.single_mut() else { return };
    // Screenshot tour: he stands at his post, facing down the corridor.
    if std::env::args().any(|a| a == "--shots") {
        g.path.clear();
        g.yaw = std::f32::consts::FRAC_PI_2;
        t.translation = g.pos;
        t.rotation = Quat::from_rotation_y(g.yaw);
        return;
    }
    let dt = time.delta_secs().min(0.05);
    // (Only while there is a struggle: never left stuck if it ends some other way.)
    if g.pinning && story.struggle.is_none() {
        g.pinning = false;
    }
    if g.held || g.pinning {
        // Frozen, or holding you (struggle.rs puts him in your face and turns him to you).
        g.stride_speed = 0.0;
        t.translation = g.pos;
        t.rotation = Quat::from_rotation_y(g.yaw);
        return;
    }
    if g.stun > 0.0 {
        // Thrown off: dazed where he landed, then straight back after you.
        g.stun -= dt;
        t.translation = g.pos;
        if g.stun <= 0.0 {
            g.mode = Mode::Chase;
            g.hunt = 120.0;
            g.path.clear();
        }
        return;
    }
    let mut speed = 0.0;
    let mut want_yaw = g.yaw;

    let mut direct: Option<(Vec3, f32)> = None;
    let (sees, gpos) = (g.sees, g.pos);
    match g.mode {
        Mode::Tackle(tt) => {
            // The lunge: a burst forward onto you, then he's down on top of you.
            g.mode = Mode::Tackle(tt + dt);
            let to = player.pos - gpos;
            if Vec2::new(to.x, to.z).length() > 0.55 && tt < 0.6 {
                direct = Some((player.pos, RUN * 1.4));
            }
        }
        Mode::Chase if sees => direct = Some((player.pos, RUN)),
        // Cautious: a few slow steps toward what he thinks he saw.
        Mode::Watching if sees && gpos.distance(player.pos) > 4.0 => direct = Some((player.pos, WALK * 0.45)),
        _ => {}
    }
    if g.ambush {
        let since = story.ambush.unwrap_or(9.0);
        direct = None;
        if since < 1.1 || story.outcome != Outcome::Playing && !story.tackled {
            // The reveal: he just stands there, torch in your face.
            let to = player.pos - gpos;
            want_yaw = (-to.x).atan2(-to.z);
        } else if !matches!(g.mode, Mode::Tackle(_)) {
            // Along your trail, point by point: wherever you went, he goes.
            let mut target = player.pos;
            // He winds up to a flat-out run over the first couple of seconds.
            let top = AMBUSH_RUN * (0.7 + 0.3 * ((since - 1.1) / 2.0).clamp(0.0, 1.0));
            let mut s = top;
            while let Some(&(p, seg)) = g.trail.front() {
                if p.distance(gpos) < 0.3 {
                    g.trail.pop_front();
                } else {
                    target = p;
                    s = (seg * 1.08).clamp(1.7, top);
                    break;
                }
            }
            if gpos.distance(player.pos) < 2.4 && (player.pos.y - gpos.y).abs() < 1.0 {
                target = player.pos;
                s = top;
            }
            direct = Some((target, s));
        }
    }

    if let Some((target, s)) = direct {
        let to = target - g.pos;
        let flat = Vec2::new(to.x, to.z);
        if flat.length() > 0.05 {
            want_yaw = (-flat.x).atan2(-flat.y);
        }
        let step = (s * dt).min(to.length());
        g.pos += to.normalize_or_zero() * step;
        // Stay on the floor he's on unless he's on the stairs.
        speed = step / dt.max(1e-4);
        if g.rng.chance(dt * 4.0) {
            g.at = nav.nearest(g.pos);
            g.path.clear();
        }
    } else if g.mode == Mode::Watching || matches!(g.mode, Mode::Tackle(_)) {
        // Turned toward the player in `vision`.
    } else if let Some(&next) = g.path.front() {
        let target = nav.nodes[next];
        let to = target - g.pos;
        let flat = Vec2::new(to.x, to.z);
        let s = match g.mode {
            Mode::Chase => RUN,
            Mode::Investigate | Mode::ToOffice => HURRY * if g.hunt > 0.0 { 0.95 } else { 0.75 },
            _ if g.hunt > 0.0 => WALK * 1.35,
            _ => WALK,
        };
        if to.length() < 0.15 {
            g.at = next;
            g.path.pop_front();
        } else {
            if flat.length() > 0.05 {
                want_yaw = (-flat.x).atan2(-flat.y);
            }
            // Only walk once roughly facing the way.
            let turn = wrap(want_yaw - g.yaw).abs();
            let step = (s * dt * (1.0 - turn / PI).max(0.15)).min(to.length());
            g.pos += to.normalize() * step;
            speed = step / dt.max(1e-4);
        }
    } else if matches!(g.mode, Mode::Pause(_) | Mode::Search(_)) {
        // Look around: proper head turns, checking over his shoulder now and then.
        g.look += dt;
        let k = if matches!(g.mode, Mode::Search(_)) { 1.4 } else { 0.9 };
        want_yaw = g.yaw + (g.look * k).sin() * 0.06 + if g.rng.chance(dt * 0.3) { PI * 0.7 } else { 0.0 };
    }
    let turn_rate = if matches!(g.mode, Mode::Chase | Mode::Tackle(_)) { 9.0 } else { 4.0 };
    g.yaw += wrap(want_yaw - g.yaw) * (dt * turn_rate).min(1.0);
    // His torch (and his eyes) sweep side to side as he walks a room.
    g.sweep += dt;
    let sweep = if matches!(g.mode, Mode::Patrol | Mode::Investigate | Mode::Search(_)) && g.light_on { (g.sweep * 0.8).sin() * 0.38 } else { 0.0 };
    g.look_yaw = g.yaw + sweep;
    g.stride += speed * dt * 3.2;
    g.stride_speed += (speed - g.stride_speed) * (dt * 8.0).min(1.0);
    t.translation = g.pos;
    t.rotation = Quat::from_rotation_y(g.yaw);
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(2.0 * PI) - PI
}

/// Can he see you? The meter fills faster the closer and better lit you are; full,
/// and he comes for you. Catch up and he tackles you.
#[allow(clippy::too_many_arguments)]
fn vision(
    time: Res<Time>,
    player: Res<crate::net::Target>,
    cols: Res<Colliders>,
    mut story: ResMut<Story>,
    nav: Option<Res<NavGraph>>,
    flashlight: Option<Res<crate::viewmodel::FlashlightState>>,
    cam: Query<&Transform, (With<WorldCamera>, Without<Guard>)>,
    mut detection: ResMut<Detection>,
    mut guards: Query<&mut Guard>,
    mut torch: Query<(&mut SpotLight, &mut Visibility, &mut Transform), (With<GuardTorch>, Without<WorldCamera>)>,
) {
    let Ok(mut g) = guards.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);

    // Torch: flickers in its last seconds, dark while dead; it follows his sweep.
    if let Ok((mut l, mut v, mut tt)) = torch.single_mut() {
        let flicker = g.light_on && g.battery < 5.0 && g.rng.chance(0.25);
        *v = if g.light_on && !flicker { Visibility::Inherited } else { Visibility::Hidden };
        l.intensity = 650_000.0 * if g.battery < 10.0 { (0.4 + g.battery / 16.0).max(0.25) } else { 1.0 };
        tt.rotation = Quat::from_rotation_y(wrap(g.look_yaw - g.yaw)) * Quat::from_rotation_x(-0.2);
    }
    // Done for us here. In co-op he keeps going for whoever's still in the building.
    if story.outcome != Outcome::Playing && player.remote.is_none() {
        g.sees = false;
        return;
    }
    // The one he had is gone (dead, or thrown him off): up, and after the next one.
    if let Mode::Tackle(tt) = g.mode {
        if tt > 1.5 && player.free(&story) && g.stun <= 0.0 {
            g.mode = Mode::Chase;
            g.hunt = 120.0;
            g.last_seen = Some(player.pos);
            g.path.clear();
            g.pinning = false;
            info!("guard: done with that one - after the next");
        }
    }

    let eye = g.pos + Vec3::Y * EYE;
    let facing = Quat::from_rotation_y(g.look_yaw) * Vec3::NEG_Z;
    let your_torch = player.torch;
    let mut range: f32 = if g.light_on { 18.0 } else { 0.0 };
    if your_torch {
        // A torch in the dark gives you away from a long way off - even to him
        // with his own torch dead.
        range = range.max(if g.light_on { 26.0 } else { 16.0 });
    }
    if player.crouching {
        range *= 0.7;
    }
    let half_fov = if your_torch { HALF_FOV * 1.3 } else { HALF_FOV };
    let targets = [player.eye, player.pos + Vec3::Y * (player.height * 0.55)];
    let mut best: Option<(f32, f32)> = None;
    // Tucked in a vent: invisible, unless he watched you crawl in.
    let hidden = player.hide;
    let targets: &[Vec3] = if hidden.is_some() || player.ghost || g.blind || g.held { &[] } else { &targets };
    if hidden.is_some_and(|h| h.seen) {
        best = Some((0.9, 0.0));
    }
    for &p in targets {
        let to = p - eye;
        let dist = to.length();
        let flat = Vec3::new(to.x, 0.0, to.z).normalize_or_zero();
        let angle = flat.dot(facing).clamp(-1.0, 1.0).acos();
        // Caught square in the torch beam: seen from further away.
        let r = if g.light_on && angle < 0.35 { range * 1.4 } else { range };
        if dist > r || dist < 0.01 || angle > half_fov || to.y.abs() > dist * 0.9 {
            continue;
        }
        let dir = to / dist;
        if !cols.0.iter().filter_map(|c| c.ray(eye, dir)).any(|d| d < dist - 0.25) {
            let near = 1.0 - dist / r;
            best = Some(best.map_or((near, angle), |b: (f32, f32)| (b.0.max(near), b.1.min(angle))));
        }
    }
    g.sees = best.is_some();
    detection.seen = g.sees;

    if let Some((near, angle)) = best {
        // How fast he twigs: close, lit, moving, dead ahead, already on edge.
        let mut rate = 0.45 + 2.6 * near * near;
        if g.light_on && angle < 0.35 {
            rate *= 1.7;
        }
        if angle > 0.7 {
            rate *= 0.55;
        }
        if player.speed > 1.0 {
            rate *= if player.sprinting { 1.6 } else { 1.2 };
        }
        if g.hunt > 0.0 {
            rate *= 1.5;
        }
        detection.seconds = (detection.seconds + dt * rate).min(DETECT_LIMIT);
        g.last_seen = Some(player.pos);
        g.last_vel = Vec3::new(player.vel.x, 0.0, player.vel.z);
        g.lost_for = 0.0;
        let seen_at = player.pos;
        g.remember(seen_at);
        g.recheck = None;
        let dist = g.pos.distance(player.pos);
        if matches!(g.mode, Mode::Chase) {
            if dist < 1.25 && (player.pos.y - g.pos.y).abs() < 1.2 && g.stun <= 0.0 && player.free(&story) {
                g.mode = Mode::Tackle(0.0);
                player.tackle(&mut story, if g.ambush { "He ran you down before you made it out." } else if hidden.is_some() { "He saw you crawl in. He dragged you out by the ankles." } else { "He came out of the dark and put you on the floor." });
            }
        } else if detection.seconds >= DETECT_LIMIT || (g.hunt > 0.0 && dist < 5.0) {
            // That's someone. He goes for you.
            g.mode = Mode::Chase;
            g.hunt = 120.0;
            detection.seconds = DETECT_LIMIT;
        } else if !matches!(g.mode, Mode::ToOffice | Mode::Changing(_)) || dist < 6.0 {
            g.mode = Mode::Watching;
        }
        if matches!(g.mode, Mode::Watching) {
            let to = player.pos - g.pos;
            let want = (-to.x).atan2(-to.z);
            g.yaw += wrap(want - g.yaw) * (dt * 3.0).min(1.0);
        }
    } else {
        g.lost_for += dt;
        let decay = if g.hunt > 0.0 { 0.25 } else { 0.5 };
        if !matches!(g.mode, Mode::Chase) {
            detection.seconds = (detection.seconds - dt * decay).max(0.0);
        }
        let nav = nav.as_ref();
        if g.ambush {
            return;
        }
        match g.mode {
            Mode::Watching => {
                // Lost you: go to where you were.
                g.mode = Mode::Investigate;
                g.hunt = g.hunt.max(45.0);
                if let (Some(p), Some(nav)) = (g.last_seen, nav) {
                    go_near(&mut g, nav, p);
                }
            }
            Mode::Chase if g.path.is_empty() => {
                if g.lost_for < 0.2 {
                    // Just lost sight: run to where you were heading, not where you were.
                    if let (Some(p), Some(nav)) = (g.last_seen, nav) {
                        let ahead = g.last_vel.clamp_length_max(5.0) * 0.9;
                        go_near(&mut g, nav, p + ahead);
                    }
                } else {
                    // Got there and you're gone: search hard round here.
                    g.mode = Mode::Search(2.5);
                    detection.seconds = DETECT_LIMIT * 0.6;
                }
            }
            _ => {}
        }
    }
}

/// Walk cycle: hips and shoulders swing in opposition, knees bend on the
/// swing-through, elbows a little; the torch arm stays up.
fn animate(guards: Query<&Guard>, mut joints: Query<(&Joint, &mut Transform)>) {
    let Ok(g) = guards.single() else { return };
    let m = (g.stride_speed / WALK).clamp(0.0, 1.8);
    let s = g.stride;
    for (j, mut t) in &mut joints {
        let p = s + j.phase;
        let a = match j.kind {
            JointKind::Hip => p.sin() * 0.42 * m,
            JointKind::Knee => -((p + 1.3).sin().max(0.0) * 0.85 * m + 0.04),
            JointKind::Shoulder => p.sin() * 0.32 * m,
            JointKind::Elbow => 0.12 + (p.sin() * 0.5 + 0.5) * 0.25 * m,
            JointKind::Held => 0.0,
        };
        t.rotation = Quat::from_rotation_x(a) * j.rest;
    }
}

/// After the last file: the moment you step out of that room, he's there, just
/// outside the door. Then he runs you down along the exact way you go - down
/// the stairs, the shaft, out of the window - until you reach the trees.
#[allow(clippy::too_many_arguments)]
fn ambush(
    time: Res<Time>,
    player: Res<crate::net::Target>,
    archives: Res<crate::archives::Archives>,
    rooms: Res<crate::story::RoomList>,
    cols: Res<Colliders>,
    mut story: ResMut<Story>,
    mut subs: ResMut<crate::story::Subtitles>,
    mut guards: Query<(&mut Guard, &mut Transform)>,
    mut last: Local<(Vec3, f32)>,
) {
    let Ok((mut g, mut tr)) = guards.single_mut() else { return };
    let t = time.elapsed_secs();
    if story.outcome != Outcome::Playing {
        if g.ambush && !story.tackled {
            // You made the trees: he stops at the edge, and stares after you.
            g.trail.clear();
        }
        return;
    }
    let here = player.pos + Vec3::Y * 0.5;
    let Some(since) = story.ambush else {
        let Some(room) = story.ambush_room else {
            if archives.all_done() {
                // The room you're in as you photograph the last file.
                let vol = |a: &Aabb| (a.max - a.min).element_product();
                let r = rooms.0.iter().map(|(_, a)| *a).filter(|a| a.contains(here)).min_by(|a, b| vol(a).total_cmp(&vol(b)));
                story.ambush_room = Some(r.unwrap_or(Aabb::new(player.pos - Vec3::new(3.0, 1.0, 3.0), player.pos + Vec3::new(3.0, 3.0, 3.0))));
            }
            return;
        };
        let grown = Aabb::new(room.min - Vec3::new(0.15, 0.0, 0.15), room.max + Vec3::new(0.15, 0.0, 0.15));
        if grown.contains(here) || player.hide.is_some() {
            return;
        }
        // Spring it: in the corridor beside the door, on the side away from the
        // way out, close enough to make you jump.
        let away = if player.pos.x < -13.0 { Vec3::NEG_X } else { Vec3::X };
        let eye = player.pos + Vec3::Y * 1.5;
        let clear = |p: Vec3| {
            let body = Aabb::new(p + Vec3::new(-0.3, 0.15, -0.3), p + Vec3::new(0.3, 2.1, 0.3));
            let to = p + Vec3::Y * 1.4 - eye;
            let d = to.length();
            !cols.0.iter().any(|c| c.intersects(&body)) && !cols.0.iter().filter_map(|c| c.ray(eye, to / d)).any(|x| x < d - 0.3)
        };
        let spot = [4.0, 3.4, 4.6, 2.8]
            .iter()
            .flat_map(|d| [player.pos + away * *d, player.pos - away * (*d + 0.8)])
            .find(|p| clear(*p))
            .unwrap_or(player.pos + away * 3.5);
        g.pos = spot;
        let to = player.pos - spot;
        g.yaw = (-to.x).atan2(-to.z);
        g.look_yaw = g.yaw;
        tr.translation = spot;
        tr.rotation = Quat::from_rotation_y(g.yaw);
        g.mode = Mode::Chase;
        g.ambush = true;
        g.light_on = true;
        g.battery = 9999.0;
        g.hunt = 9999.0;
        g.path.clear();
        g.trail.clear();
        g.trail.push_back((player.pos, AMBUSH_RUN));
        *last = (player.pos, t);
        story.ambush = Some(0.0);
        subs.clear();
        subs.say("No. No no no -", 1.6);
        subs.say("RUN.", 1.4);
        return;
    };
    story.ambush = Some(since + time.delta_secs());
    // Leave a trail for him: every 35 cm, with how fast you covered it.
    let d = player.pos.distance(last.0);
    if d > 0.35 {
        let seg = d / (t - last.1).max(0.01);
        g.trail.push_back((player.pos, seg));
        *last = (player.pos, t);
    }
    // Caught up with you.
    let flat = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z).length();
    if since > 1.1 && flat < 1.15 && (player.pos.y - g.pos.y).abs() < 1.3 && g.stun <= 0.0 && player.free(&story) {
        g.mode = Mode::Tackle(0.0);
        player.tackle(&mut story, "He ran you down before you made it out.");
    }
}

/// Off to a random spot on floors 2-3, as far from `away` as he can manage,
/// and keep to the upper floors for `calm` seconds.
fn send_upstairs(g: &mut Guard, nav: &NavGraph, away: Vec3, calm: f32) {
    let level = crate::maps::extension::LEVEL;
    let at = g.at;
    let mut upper: Vec<usize> = (0..nav.nodes.len()).filter(|n| nav.nodes[*n].y > level * 1.5 && nav.nodes[*n].distance(away) > 12.0).collect();
    upper.sort_by(|a, b| nav.nodes[*b].distance(away).total_cmp(&nav.nodes[*a].distance(away)));
    upper.truncate(12);
    if !upper.is_empty() {
        let pick = upper[g.rng.below(upper.len())];
        let path = nav.path(at, pick);
        if !path.is_empty() {
            g.path = path;
        }
    }
    g.calm = calm;
    g.hunt = 0.0;
}

/// Orders from the mod menu (the host carries them out for everyone).
#[derive(Clone, Copy, Debug)]
pub enum Order {
    Hold(bool),
    Blind(bool),
    Stun,
    /// Off to the far side of the building from this spot.
    SendAway(Vec3),
    /// Right here.
    Bring(Vec3),
    Refill,
    /// A firecracker went off here: if he's on top of someone, he lets go, stunned.
    Firecracker(Vec3),
}

pub static ORDERS: std::sync::Mutex<Vec<Order>> = std::sync::Mutex::new(Vec::new());

fn orders(nav: Option<Res<NavGraph>>, target: Res<crate::net::Target>, net: Res<crate::net::Net>, mut guards: Query<(&mut Guard, &mut Transform)>) {
    let Some(nav) = nav else { return };
    let Ok((mut g, mut t)) = guards.single_mut() else { return };
    for o in ORDERS.lock().unwrap().drain(..) {
        info!("mods: guard order {o:?}");
        let warp = |g: &mut Guard, n: usize| {
            g.pos = nav.nodes[n];
            g.at = n;
            g.path.clear();
            g.mode = Mode::Patrol;
            g.last_seen = None;
            g.hunt = 0.0;
            g.lost_for = 0.0;
        };
        match o {
            Order::Hold(v) => g.held = v,
            Order::Blind(v) => {
                g.blind = v;
                if v {
                    g.mode = Mode::Patrol;
                    g.last_seen = None;
                    g.hunt = 0.0;
                    g.path.clear();
                }
            }
            Order::Stun => g.stun = 10.0,
            Order::Firecracker(at) => {
                // Only while he's got someone pinned, and only if it went off right by him.
                // (Only he puts people on the floor: anyone struggling is someone he has.)
                let attacking = g.pinning || target.struggling || net.remotes.iter().any(|r| r.st.struggling);
                if attacking && g.pos.distance(at) < 4.0 {
                    g.pinning = false;
                    g.stun = 60.0;
                    g.path.clear();
                    crate::struggle::FREED.store(true, std::sync::atomic::Ordering::Relaxed);
                    crate::net::emit(vec![crate::net::RESCUE]);
                    info!("guard: firecracker - let go, stunned for a minute");
                }
            }
            Order::SendAway(from) => {
                let far = (0..nav.nodes.len()).max_by(|a, b| nav.nodes[*a].distance(from).total_cmp(&nav.nodes[*b].distance(from))).unwrap_or(0);
                warp(&mut g, far);
            }
            Order::Bring(to) => {
                let n = nav.nearest(to);
                warp(&mut g, n);
            }
            Order::Refill => {
                g.battery = BATTERY.1;
                g.light_on = true;
                if matches!(g.mode, Mode::ToOffice | Mode::Changing(_)) {
                    g.mode = Mode::Patrol;
                    g.path.clear();
                }
            }
        }
        t.translation = g.pos;
    }
}
