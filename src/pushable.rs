//! Things you can shove: the wheelchairs. Walk into one and it rolls away from
//! you, keeps rolling a little and slows to a stop, turning to follow the way
//! it's pushed (they're on castors). Walls and furniture stop it.
//!
//! In co-op the host rolls them, shoved by everyone, and tells the others where
//! they are, so a chair one of you pushes rolls the same way on every screen.

use bevy::prelude::*;

use crate::player::Player;
use crate::world::{Aabb, Colliders};

pub struct PushablePlugin;

impl Plugin for PushablePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (number, push, follow_host).chain());
    }
}

#[derive(Component)]
pub struct Pushable {
    /// Half the footprint (x, z) and the height.
    pub half: f32,
    pub height: f32,
    pub vel: Vec2,
}

const PLAYER_R: f32 = 0.3;

/// The same number for the same chair on every machine (they're placed from the shared
/// seed): numbered by where they started.
#[derive(Component)]
pub struct PushId(pub u16);

fn number(mut commands: Commands, new: Query<(), (With<Pushable>, Without<PushId>)>, all: Query<(Entity, &Transform), With<Pushable>>) {
    if new.is_empty() {
        return;
    }
    let mut list: Vec<(Entity, Vec3)> = all.iter().map(|(e, t)| (e, t.translation)).collect();
    list.sort_by(|a, b| (a.1.x, a.1.y, a.1.z).partial_cmp(&(b.1.x, b.1.y, b.1.z)).unwrap_or(std::cmp::Ordering::Equal));
    for (i, (e, _)) in list.into_iter().enumerate() {
        commands.entity(e).insert(PushId(i as u16));
    }
}

/// A co-op client: the chairs go where the host says, eased so they glide.
fn follow_host(time: Res<Time>, mut q: Query<(&PushId, &mut Transform, &mut Pushable)>, mut goal: Local<std::collections::HashMap<u16, (f32, f32, f32)>>) {
    if !crate::net::is_client() {
        goal.clear();
        return;
    }
    for (id, x, z, yaw) in crate::net::take_pushes() {
        goal.insert(id, (x, z, yaw));
    }
    let k = (time.delta_secs() * 14.0).min(1.0);
    for (id, mut t, mut p) in &mut q {
        p.vel = Vec2::ZERO;
        let Some((x, z, yaw)) = goal.get(&id.0).copied() else { continue };
        t.translation.x += (x - t.translation.x) * k;
        t.translation.z += (z - t.translation.z) * k;
        t.rotation = t.rotation.slerp(Quat::from_rotation_y(yaw), k);
    }
}

fn push(time: Res<Time>, player: Res<Player>, net: Res<crate::net::Net>, cols: Res<Colliders>, mut q: Query<(&mut Transform, &mut Pushable, Option<&PushId>)>, mut sent: Local<(f32, std::collections::HashMap<u16, Vec3>)>) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 || crate::net::is_client() {
        return;
    }
    // Everyone in the building shoves them: us, and (on the host) everyone else.
    let mut pushers: Vec<(Vec3, Vec3)> = vec![(player.pos, player.vel)];
    if crate::net::is_host() {
        pushers.extend(net.remotes.iter().filter(|x| !x.st.caught).map(|x| (x.st.pos, x.st.vel)));
    }
    let host = crate::net::is_host() && !net.remotes.is_empty();
    sent.0 += dt;
    let send_now = host && sent.0 >= 1.0 / 30.0;
    if send_now {
        sent.0 = 0.0;
    }
    let mut out: Vec<(u16, f32, f32, f32)> = Vec::new();
    for (mut t, mut p, id) in &mut q {
        if send_now {
            if let Some(id) = id {
                let last = sent.1.get(&id.0).copied();
                if last.is_none_or(|l| l.distance(t.translation) > 0.002) || p.vel != Vec2::ZERO {
                    sent.1.insert(id.0, t.translation);
                    out.push((id.0, t.translation.x, t.translation.z, t.rotation.to_euler(EulerRot::YXZ).0));
                }
            }
        }
        for (pos, vel) in &pushers {
            let pp = Vec2::new(pos.x, pos.z);
            let pv = Vec2::new(vel.x, vel.z);
            let c = Vec2::new(t.translation.x, t.translation.z);
            let same_floor = (pos.y - t.translation.y).abs() < 1.0;
            let d = c - pp;
            let reach = p.half + PLAYER_R;
            if same_floor && d.length() < reach && d.length() > 1e-4 {
                // Shoved: out of the way, and carried along at their speed.
                let away = d.normalize();
                let along = pv.dot(away).max(0.0);
                p.vel = p.vel.lerp(away * along.max(1.2) * 1.05, (dt * 12.0).min(1.0));
                t.translation += Vec3::new(away.x, 0.0, away.y) * (reach - d.length()) * 0.5;
            }
        }
        // Rolling to a stop.
        p.vel *= (-dt * 2.2).exp();
        if p.vel.length() < 0.02 {
            p.vel = Vec2::ZERO;
            continue;
        }
        let step = p.vel * dt;
        let base = t.translation.y;
        let (half, height) = (p.half, p.height);
        let blocked = |x: f32, z: f32| {
            let me = Aabb { min: Vec3::new(x - half * 0.8, base + 0.08, z - half * 0.8), max: Vec3::new(x + half * 0.8, base + height, z + half * 0.8) };
            cols.0.iter().any(|a| a.min.x < me.max.x && a.max.x > me.min.x && a.min.y < me.max.y && a.max.y > me.min.y && a.min.z < me.max.z && a.max.z > me.min.z)
        };
        let (x, z) = (t.translation.x, t.translation.z);
        if !blocked(x + step.x, z) {
            t.translation.x += step.x;
        } else {
            p.vel.x *= -0.25;
        }
        if !blocked(t.translation.x, z + step.y) {
            t.translation.z += step.y;
        } else {
            p.vel.y *= -0.25;
        }
        // Castors: it swings round to trail the push.
        let want = (-p.vel.x).atan2(-p.vel.y) + std::f32::consts::PI;
        let cur = t.rotation.to_euler(EulerRot::YXZ).0;
        let mut diff = want - cur;
        while diff > std::f32::consts::PI {
            diff -= std::f32::consts::TAU;
        }
        while diff < -std::f32::consts::PI {
            diff += std::f32::consts::TAU;
        }
        let turn = diff * (dt * 3.0 * p.vel.length().min(1.5)).min(1.0);
        t.rotation = Quat::from_rotation_y(cur + turn);
    }
    if !out.is_empty() {
        crate::net::send_pushes(&out);
    }
}
