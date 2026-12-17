//! The building's dying services. A few strip lights still have power and
//! stutter on and off, buzzing. And, very rarely, a corridor pipe lets go right
//! beside you: a bang, a roar of steam in your face, the lights on that stretch
//! blowing out, and you have to wrench both valves shut before the guard comes
//! to see what that was.

use bevy::prelude::*;

use crate::guard::{Guard, Mode};
use crate::interact::{Action, Interactable};
use crate::player::Player;
use crate::story::{Noise, Outcome, Story, StoryAction};
use crate::textures::Rng;

pub struct HazardsPlugin;

impl Plugin for HazardsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Burst>().add_systems(Update, (flicker, burst, valves, steam, climb_test.run_if(|| std::env::args().any(|a| a == "--climb-test")), test.run_if(|| std::env::args().any(|a| a == "--burst-test"))).run_if(resource_equals(crate::world::MapChoice::Abandoned)));
    }
}

/// A strip light that still has some power.
#[derive(Component)]
pub struct Flicker {
    pub base: f32,
    seed: u64,
    /// Seconds until the state changes, whether it's in a stuttering burst, and on/off.
    next: f32,
    burst: f32,
    on: bool,
    /// Blown by the pipe: dark for good.
    pub dead: bool,
}

impl Flicker {
    pub fn new(base: f32, seed: u64) -> Self {
        Self { base, seed, next: 0.0, burst: 0.0, on: false, dead: false }
    }
}

/// A light fitting that still works, flickering: spawn under a tube.
pub fn flicker_light(commands: &mut Commands, at: Vec3, seed: u64) {
    commands.spawn((
        PointLight { color: Color::srgb(0.82, 0.92, 1.0), intensity: 0.0, range: 7.0, radius: 0.3, shadows_enabled: false, ..default() },
        Transform::from_translation(at),
        Flicker::new(9_000.0, seed),
    ));
}

fn flicker(time: Res<Time>, player: Res<Player>, mut lights: Query<(&mut PointLight, &mut Flicker, &Transform)>, mut noise: EventWriter<Noise>) {
    let dt = time.delta_secs();
    for (mut light, mut f, t) in &mut lights {
        let mut rng = Rng::new(f.seed);
        f.seed = f.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        f.next -= dt;
        if f.dead {
            // Blown by a burst pipe: dark a while, then it stutters back to life.
            light.intensity = 0.0;
            if f.next <= 0.0 {
                f.dead = false;
                f.burst = rng.range(1.5, 3.0);
            }
            continue;
        }
        f.burst -= dt;
        if f.next <= 0.0 {
            if f.burst > 0.0 {
                // Stuttering: snapping on and off every few hundredths of a second.
                f.on = !f.on;
                f.next = if f.on { rng.range(0.02, 0.12) } else { rng.range(0.03, 0.25) };
                if f.on && rng.chance(0.6) && t.translation.distance(player.pos) < 14.0 {
                    noise.write(Noise(t.translation, 0.31));
                }
            } else if rng.chance(0.3) {
                // A spell on, buzzing, before it starts to go again.
                f.on = true;
                f.next = rng.range(0.8, 3.0);
            } else if rng.chance(0.7) {
                f.burst = rng.range(0.8, 3.0);
                f.next = 0.0;
            } else {
                f.on = false;
                f.next = rng.range(0.8, 3.0);
            }
        }
        // Even "on" it isn't steady: a weak tube wavers.
        let waver = if f.on { 0.75 + 0.25 * (time.elapsed_secs() * 47.0 + f.base).sin().abs() } else { 0.0 };
        light.intensity = f.base * waver;
    }
}

/// The pipe that's gone, while it's going.
#[derive(Resource, Default)]
pub struct Burst {
    /// Seconds before one can happen at all, then between them.
    cooldown: f32,
    started: bool,
    pub active: Option<Leak>,
    rng: Option<Rng>,
}

pub struct Leak {
    pub at: Vec3,
    /// Out from the wall.
    pub out: Vec3,
    pub valves: [(Entity, u32); 2],
    pub t: f32,
    puffs: f32,
    hiss: f32,
}

/// Turns each valve needs.
const TURNS: u32 = 3;

#[derive(Component)]
struct Puff {
    vel: Vec3,
    age: f32,
    life: f32,
}

#[derive(Resource)]
struct SteamKit {
    mesh: Handle<Mesh>,
    mats: Vec<Handle<StandardMaterial>>,
    wheel: Handle<Mesh>,
    red: Handle<StandardMaterial>,
}

#[allow(clippy::too_many_arguments)]
fn burst(
    mut commands: Commands,
    time: Res<Time>,
    mut b: ResMut<Burst>,
    player: Res<Player>,
    story: Res<Story>,
    guards: Query<&Guard>,
    mut lights: Query<(&mut Flicker, &Transform)>,
    mut noise: EventWriter<Noise>,
    mut subs: ResMut<crate::story::Subtitles>,
    kit: Option<Res<SteamKit>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    valve_q: Query<(), With<Interactable>>,
) {
    let dt = time.delta_secs();
    let test = std::env::args().any(|a| a == "--burst-test");
    if !b.started {
        b.started = true;
        b.cooldown = if test { 1.0 } else { 45.0 };
    }
    let rng = b.rng.get_or_insert_with(|| Rng::new(time.elapsed_secs().to_bits() as u64 ^ 0x5EA7));
    let roll = rng.f();
    let side_roll = rng.f();
    // A restart wiped the valves: forget the leak.
    if let Some(l) = &b.active {
        if valve_q.get(l.valves[0].0).is_err() {
            b.active = None;
            b.cooldown = 45.0;
        }
    }
    // One that went on a teammate's machine: it goes here too, at the same spot.
    let theirs = crate::net::take_events(crate::net::EV_BURST).pop();
    if b.active.is_some() {
        return;
    }
    let wall = -crate::maps::extension::CORR + crate::maps::extension::PART;
    let (at, x, fy) = if let Some((at, _)) = theirs {
        let fy = ((at.y - 1.0) / crate::maps::extension::LEVEL).round() * crate::maps::extension::LEVEL;
        // (Its bang comes from their machine, where it happened.)
        if at.distance(player.pos) < 12.0 {
            subs.say("JESUS-!", 1.4);
        }
        (at, at.x, fy)
    } else {
        b.cooldown -= dt;
        if b.cooldown > 0.0 || story.outcome != Outcome::Playing || story.struggle.is_some() || player.hide.is_some() {
            return;
        }
        // Only in a wing corridor, walking, nobody after you: every minute or two.
        let p = player.pos;
        let k = (p.y / crate::maps::extension::LEVEL).round();
        let fy = k * crate::maps::extension::LEVEL;
        if !(-48.0..-17.0).contains(&p.x) || p.z.abs() > 1.0 || (p.y - fy).abs() > 0.3 || (player.speed < 0.5 && !test) {
            return;
        }
        if guards.iter().any(|g| matches!(g.mode, Mode::Chase | Mode::Tackle(_))) {
            return;
        }
        if !test && roll > dt / 12.0 {
            return;
        }
        // It goes just ahead of you, on the pipes along the north wall.
        let ahead = if player.vel.x.abs() > 0.1 { player.vel.x.signum() } else { -player.yaw.sin().signum() };
        let x = (p.x + ahead * 1.4).clamp(-49.0, -16.0);
        let at = Vec3::new(x, fy + if side_roll < 0.5 { 1.25 } else { 1.85 }, wall + 0.12);
        noise.write(Noise(at, 27.0));
        subs.say("JESUS-!", 1.4);
        crate::net::share(crate::net::EV_BURST, at, 0.0);
        (at, x, fy)
    };

    // The lights along this stretch blow.
    for (mut f, t) in &mut lights {
        if t.translation.distance(at) < 14.0 {
            f.dead = true;
            f.next = 45.0 + (t.translation.x * 7.3).sin().abs() * 45.0;
        }
    }

    let kit = match kit {
        Some(k) => k.clone_parts(),
        None => {
            let k = SteamKit {
                mesh: meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap()),
                mats: (0..6)
                    .map(|i| {
                        mats.add(StandardMaterial {
                            base_color: Color::srgba(0.8, 0.8, 0.78, 0.34 - i as f32 * 0.055),
                            alpha_mode: AlphaMode::Blend,
                            perceptual_roughness: 1.0,
                            ..default()
                        })
                    })
                    .collect(),
                wheel: meshes.add(Torus::new(0.07, 0.11)),
                red: mats.add(StandardMaterial { base_color: Color::srgb(0.45, 0.06, 0.04), perceptual_roughness: 0.6, metallic: 0.6, ..default() }),
            };
            let parts = k.clone_parts();
            commands.insert_resource(k);
            parts
        }
    };
    // Two valve wheels either side of the break.
    let mut valves = [(Entity::PLACEHOLDER, 0); 2];
    for (i, dx) in [-0.9f32, 0.9].into_iter().enumerate() {
        let c = Vec3::new(x + dx, fy + 1.45, wall + 0.2);
        let e = commands
            .spawn((
                Mesh3d(kit.wheel.clone()),
                MeshMaterial3d(kit.red.clone()),
                Transform::from_translation(c).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                Interactable {
                    prompt: "Turn the valve".into(),
                    bounds: crate::world::Aabb { min: c - Vec3::splat(0.25), max: c + Vec3::splat(0.25) },
                    action: Action::Story(StoryAction::Valve(i)),
                },
            ))
            .id();
        valves[i] = (e, 0);
    }
    b.active = Some(Leak { at, out: Vec3::Z, valves, t: 0.0, puffs: 0.0, hiss: 0.0 });
    b.cooldown = 0.0;
}

impl SteamKit {
    fn clone_parts(&self) -> SteamKit {
        SteamKit { mesh: self.mesh.clone(), mats: self.mats.clone(), wheel: self.wheel.clone(), red: self.red.clone() }
    }
}

fn valves(
    mut events: EventReader<StoryAction>,
    mut b: ResMut<Burst>,
    mut q: Query<&mut Transform>,
    mut noise: EventWriter<Noise>,
    mut subs: ResMut<crate::story::Subtitles>,
    mut commands: Commands,
) {
    for ev in events.read() {
        let StoryAction::Valve(i) = *ev else { continue };
        let Some(l) = b.active.as_mut() else { continue };
        let (e, turns) = l.valves[i];
        if turns >= TURNS {
            subs.say("That one's shut. The other one.", 2.0);
            continue;
        }
        l.valves[i].1 += 1;
        let turns = turns + 1;
        if let Ok(mut t) = q.get_mut(e) {
            t.rotate_local_y(1.2);
        }
        // A rusty squeal of metal.
        noise.write(Noise(l.at, 0.32));
        if l.valves.iter().all(|(_, n)| *n >= TURNS) {
            subs.say("There... it's shut. Hope nobody heard that.", 3.0);
            for (e, _) in l.valves {
                commands.entity(e).remove::<Interactable>();
            }
            b.active = None;
            b.cooldown = 75.0;
        } else if turns == 1 && l.valves.iter().filter(|(_, n)| *n > 0).count() == 1 {
            subs.say("Come on, come on...", 1.6);
        }
    }
}

/// The steam itself: puffs blown out of the break, swelling, rising, thinning.
#[allow(clippy::too_many_arguments)]
fn steam(
    mut commands: Commands,
    time: Res<Time>,
    mut b: ResMut<Burst>,
    kit: Option<Res<SteamKit>>,
    mut puffs: Query<(Entity, &mut Transform, &mut Puff, &mut MeshMaterial3d<StandardMaterial>)>,
    mut noise: EventWriter<Noise>,
    mut rng: Local<Option<Rng>>,
) {
    let dt = time.delta_secs();
    let rng = rng.get_or_insert_with(|| Rng::new(77));
    let Some(kit) = kit else { return };
    if let Some(l) = b.active.as_mut() {
        l.t += dt;
        // Less pressure with every turn of the valves.
        let shut = l.valves.iter().map(|(_, n)| *n as f32).sum::<f32>() / (TURNS * 2) as f32;
        let rate = 40.0 * (1.0 - shut * 0.8) * if l.t < 1.5 { 2.0 } else { 1.0 };
        l.puffs += rate * dt;
        while l.puffs >= 1.0 {
            l.puffs -= 1.0;
            let spread = Vec3::new(rng.range(-0.6, 0.6), rng.range(-0.25, 0.5), 0.0);
            let speed = rng.range(2.5, 5.0) * (1.0 - shut * 0.6);
            commands.spawn((
                Mesh3d(kit.mesh.clone()),
                MeshMaterial3d(kit.mats[0].clone()),
                Transform::from_translation(l.at).with_scale(Vec3::splat(0.12)),
                Puff { vel: (l.out + spread).normalize() * speed, age: 0.0, life: rng.range(1.2, 2.4) },
                bevy::pbr::NotShadowCaster,
            ));
        }
        // The roar carries: every few seconds, it's still drawing him.
        l.hiss -= dt;
        if l.hiss <= 0.0 {
            l.hiss = 5.0;
            if l.t > 1.0 {
                noise.write(Noise(l.at, 27.5));
            }
        }
    }
    for (e, mut t, mut p, mut m) in &mut puffs {
        p.age += dt;
        if p.age >= p.life {
            commands.entity(e).despawn();
            continue;
        }
        let f = p.age / p.life;
        p.vel *= (-dt * 2.2).exp();
        p.vel.y += dt * 0.9;
        t.translation += p.vel * dt;
        t.scale = Vec3::splat(0.15 + f * 1.4);
        let stage = ((f * kit.mats.len() as f32) as usize).min(kit.mats.len() - 1);
        if m.0 != kit.mats[stage] {
            m.0 = kit.mats[stage].clone();
        }
    }
}

/// `--burst-test`: stand in the floor 1 corridor, let a pipe go, screenshot the
/// steam, turn both valves, log and exit.
#[allow(clippy::too_many_arguments)]
fn test(
    time: Res<Time>,
    mut player: ResMut<Player>,
    mut story: ResMut<Story>,
    mut controls: ResMut<crate::Controls>,
    b: Res<Burst>,
    mut events: EventWriter<StoryAction>,
    mut shot: Commands,
    mut st: Local<(f32, u32, bool)>,
    mut exit: EventWriter<AppExit>,
    lights: Query<&Flicker>,
) {
    let t = time.elapsed_secs();
    story.intro_done = true;
    story.intro_t = 10.0;
    controls.locked = true;
    if t < 5.0 {
        return;
    }
    if st.0 == 0.0 {
        player.pos = Vec3::new(-30.0, crate::maps::extension::LEVEL, 0.0);
        player.yaw = std::f32::consts::FRAC_PI_2;
        player.pitch = -0.05;
        st.0 = t;
        info!("burst-test: {} flickering lights", lights.iter().count());
        return;
    }
    if let Some(l) = &b.active {
        if l.t > 1.2 && !st.2 {
            st.2 = true;
            shot.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk("shots/burst.png"));
            info!("burst-test: burst at {} ", l.at);
        }
        if l.t > 2.5 && t - st.0 > 0.4 {
            st.0 = t;
            events.write(StoryAction::Valve((st.1 / TURNS) as usize % 2));
            st.1 += 1;
        }
    } else if st.2 {
        info!("burst-test: shut after {} turns", st.1);
        exit.write(AppExit::Success);
    }
    if t > 40.0 {
        info!("burst-test: timed out");
        exit.write(AppExit::Success);
    }
}

/// `--climb-test`: walk up every flight from floor 1 to the top, logging where you get to.
pub fn climb_test(
    time: Res<Time>,
    mut player: ResMut<Player>,
    mut story: ResMut<Story>,
    mut controls: ResMut<crate::Controls>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut st: Local<(u32, f32)>,
    mut exit: EventWriter<AppExit>,
) {
    let t = time.elapsed_secs();
    story.intro_done = true;
    story.intro_t = 10.0;
    controls.locked = true;
    if t < 5.0 {
        return;
    }
    if st.0 == 0 {
        player.pos = Vec3::new(-15.75, crate::maps::extension::LEVEL * 2.0, 0.6);
        st.0 = 1;
        st.1 = t;
    }
    // Each flight: up the west half facing north, across, up the east half facing south.
    let phase = ((t - st.1) / 3.0) as u32;
    let flight = phase / 3;
    if flight >= (crate::maps::extension::FLOORS - 3) as u32 {
        info!("climb-test: ended at {:?} (top floor is y {})", player.pos, (crate::maps::extension::FLOORS - 1) as f32 * crate::maps::extension::LEVEL);
        exit.write(AppExit::Success);
        return;
    }
    player.yaw = match phase % 3 {
        0 => 0.0,
        1 => -std::f32::consts::FRAC_PI_2,
        _ => std::f32::consts::PI,
    };
    if phase % 3 == 1 && (t - st.1) % 3.0 > 1.2 {
        keys.release(KeyCode::KeyW);
    } else {
        keys.press(KeyCode::KeyW);
    }
    if ((t - st.1) % 3.0) < 0.02 {
        info!("climb-test: phase {phase} at {:?}", player.pos);
    }
    if phase % 3 == 2 && (t - st.1) % 3.0 > 2.5 {
        // Off the top landing and back to the west half of the next flight.
        player.pos.x = -16.7;
    }
}
