//! What each room was for. Every room is laid out for its job (wards with rows
//! of beds behind torn curtains, a nurses' station, an operating theatre, a
//! chapel...) and then left to rot: things shoved out of line, tipped, missing.
//!
//! A wing room is described from its outer (window) wall: `r` is metres in from
//! that wall toward the corridor, `x` runs along it. Some spots are kept free:
//! the back corners (where the filing cabinets go, archives.rs), the doorway,
//! the vents, and the lift shaft.

use super::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

struct Plan {
    lo: Vec2,
    hi: Vec2,
    taken: Vec<(Vec2, Vec2)>,
}

impl Plan {
    fn free(&self, c: Vec2, half: Vec2) -> bool {
        let (lo, hi) = (c - half, c + half);
        lo.x >= self.lo.x && lo.y >= self.lo.y && hi.x <= self.hi.x && hi.y <= self.hi.y && !self.taken.iter().any(|(a, b)| lo.x < b.x && hi.x > a.x && lo.y < b.y && hi.y > a.y)
    }
    fn keep(&mut self, a: Vec2, b: Vec2) {
        self.taken.push((a.min(b), a.max(b)));
    }
}

#[derive(Clone, Copy)]
struct Side {
    outer: f32,
    inward: f32,
    depth: f32,
    x0: f32,
    x1: f32,
    y: f32,
    ceil: f32,
}

impl Side {
    fn at(&self, x: f32, r: f32) -> Vec3 {
        Vec3::new(x, self.y, self.outer + self.inward * r)
    }
    /// The yaw that turns a model's +Z away from the outer wall, into the room.
    fn face_in(&self) -> f32 {
        if self.inward > 0.0 {
            0.0
        } else {
            PI
        }
    }
}

fn extent(yaw: f32, half: Vec2) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    Vec2::new(c.abs() * half.x + s.abs() * half.y, s.abs() * half.x + c.abs() * half.y)
}

/// Claim a spot and place a scanned prop there; false if the spot is taken.
#[allow(clippy::too_many_arguments)]
fn put(b: &mut Builder, plan: &mut Plan, scene: &Handle<Scene>, at: Vec3, yaw: f32, half: Vec2, h: f32, solid: bool) -> bool {
    let e = extent(yaw, half);
    let p = Vec2::new(at.x, at.z);
    if !plan.free(p, e) {
        return false;
    }
    plan.keep(p - e, p + e);
    prop(b, scene, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), half, h, solid);
    true
}

/// Claim a spot for something built from boxes.
fn claim(plan: &mut Plan, c: Vec3, half: Vec2) -> bool {
    let p = Vec2::new(c.x, c.z);
    if !plan.free(p, half) {
        return false;
    }
    plan.keep(p - half, p + half);
    true
}

fn wheelchair(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, at: Vec3) {
    if claim(plan, at, Vec2::splat(0.5)) {
        b.commands.spawn((
            SceneRoot(kit.props.wheelchair.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))),
            crate::pushable::Pushable { half: 0.45, height: 1.0, vel: Vec2::ZERO },
        ));
    }
}

fn bed(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, at: Vec3, yaw: f32) -> bool {
    if !put(b, plan, &kit.props.bed, at, yaw, Vec2::new(0.46, 1.0), 0.7, true) {
        return false;
    }
    if rng.chance(0.55) {
        // An old stained mattress, slid half off the frame now and then.
        let slide = rng.range(-0.04, 0.04);
        let rot = Quat::from_rotation_y(yaw + rng.range(-0.1, 0.1));
        b.deco(
            Cuboid::new(0.84, 0.13, 1.86).into(),
            &kit.fabric,
            Transform::from_translation(at + Vec3::Y * 0.5 + rot * Vec3::new(slide, 0.0, rng.range(-0.08, 0.08))).with_rotation(rot * Quat::from_rotation_z(-slide * 0.4)),
        );
    }
    true
}

fn iv_stand(b: &mut Builder, kit: &Kit, plan: &mut Plan, at: Vec3) {
    if !claim(plan, at, Vec2::splat(0.25)) {
        return;
    }
    let m = &kit.metal;
    b.rod(at + Vec3::Y * 0.06, at + Vec3::Y * 1.95, 0.011, m);
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0;
        b.rod(at + Vec3::Y * 0.08, at + Vec3::new(a.cos() * 0.26, 0.03, a.sin() * 0.26), 0.009, m);
    }
    b.rod(at + Vec3::new(-0.13, 1.9, 0.0), at + Vec3::new(0.13, 1.9, 0.0), 0.007, m);
}

/// A hospital curtain on its rail between two floor points: hung in folds,
/// torn short in places, whole strips gone.
fn curtain(b: &mut Builder, kit: &Kit, rng: &mut Rng, a: Vec3, c: Vec3, top: f32) {
    let len = Vec2::new(c.x - a.x, c.z - a.z).length();
    if len < 0.1 {
        return;
    }
    let dir = (c - a).normalize_or_zero();
    let yaw = (-dir.x).atan2(-dir.z) + FRAC_PI_2;
    b.rod(Vec3::new(a.x, top + 0.05, a.z), Vec3::new(c.x, top + 0.05, c.z), 0.012, &kit.metal);
    let n = (len / 0.3).ceil() as usize;
    for i in 0..n {
        if rng.chance(0.22) {
            continue;
        }
        let t = (i as f32 + 0.5) / n as f32;
        let p = a + (c - a) * t;
        let bottom = a.y + if rng.chance(0.3) { rng.range(0.7, 1.5) } else { rng.range(0.25, 0.4) };
        let h = top - bottom;
        let fold = if i % 2 == 0 { 0.3 } else { -0.3 };
        b.deco(
            Cuboid::new(len / n as f32 * 1.1, h, 0.012).into(),
            &kit.fabric,
            Transform::from_xyz(p.x, bottom + h * 0.5, p.z).with_rotation(Quat::from_rotation_y(yaw + fold)),
        );
    }
}

/// A counter (nurses' station, reception, pharmacy) of `len` along x or z.
fn counter(b: &mut Builder, kit: &Kit, plan: &mut Plan, c: Vec3, len: f32, along_x: bool) -> bool {
    let half = if along_x { Vec2::new(len * 0.5, 0.32) } else { Vec2::new(0.32, len * 0.5) };
    if !claim(plan, c, half) {
        return false;
    }
    let h3 = Vec3::new(half.x - 0.03, 0.0, half.y - 0.03);
    b.wall(c - h3, c + h3 + Vec3::Y * 1.0, &kit.wood);
    b.piece(c + Vec3::Y * 1.03, Vec3::new(half.x * 2.0 + 0.08, 0.05, half.y * 2.0 + 0.08), Quat::IDENTITY, &kit.wood, c);
    true
}

/// A row of plastic chairs, some shoved about, tipped or gone.
#[allow(clippy::too_many_arguments)]
fn chairs(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, from: Vec3, step: Vec3, n: usize, yaw: f32) {
    for i in 0..n {
        if rng.chance(0.15) {
            continue;
        }
        let at = from + step * i as f32;
        if false {
            if claim(plan, at, Vec2::splat(0.45)) {
                let t = Transform::from_translation(at + Vec3::Y * 0.32).with_rotation(Quat::from_rotation_y(yaw + rng.range(-1.0, 1.0)) * Quat::from_rotation_x(-FRAC_PI_2));
                prop(b, &kit.props.plastic_chair, t, Vec2::ZERO, 0.0, false);
            }
        } else {
            let j = if rng.chance(0.3) { Vec3::new(rng.range(-0.2, 0.2), 0.0, rng.range(-0.2, 0.2)) } else { Vec3::ZERO };
            put(b, plan, &kit.props.plastic_chair, at + j, yaw + rng.range(-0.2, 0.2), Vec2::splat(0.32), 0.5, true);
        }
    }
}

fn paperwork(b: &mut Builder, kit: &Kit, rng: &mut Rng, top: Vec3, spread: f32) {
    for _ in 0..(1 + (rng.f() * 3.0) as usize) {
        let s = if rng.chance(0.5) { &kit.props.clipboard } else { &kit.props.binder };
        let p = top + Vec3::new(rng.range(-spread, spread), 0.0, rng.range(-0.2, 0.2));
        prop(b, s, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))), Vec2::ZERO, 0.0, false);
    }
}

/// A desk, its chair (facing it) and whatever was left on it.
fn desk(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, at: Vec3, yaw: f32) -> bool {
    if !put(b, plan, &kit.props.desk, at, yaw, Vec2::new(1.0, 0.48), 0.79, true) {
        return false;
    }
    let rot = Quat::from_rotation_y(yaw);
    let seat = at + rot * Vec3::new(rng.range(-0.3, 0.3), 0.0, 0.8);
    put(b, plan, &kit.props.chair, seat, yaw + PI + rng.range(-0.5, 0.5), Vec2::splat(0.3), 0.5, true);
    let top = at + Vec3::Y * 0.79;
    if rng.chance(0.5) {
        prop(
            b,
            &kit.props.tv,
            Transform::from_translation(top + rot * Vec3::new(rng.range(-0.5, 0.5), 0.0, -0.12)).with_rotation(Quat::from_rotation_y(yaw + rng.range(-0.3, 0.3))),
            Vec2::ZERO,
            0.0,
            false,
        );
    }
    paperwork(b, kit, rng, top, 0.6);
    true
}

#[allow(clippy::too_many_arguments)]
pub(super) fn furnish(b: &mut Builder, kit: &Kit, rng: &mut Rng, area: Aabb, name: &str, door_x: f32, open_hall: bool) {
    let y = area.min.y + 0.5;
    if open_hall {
        hall(b, kit, rng, area, name);
        return;
    }
    let k = (y / LEVEL).round() as usize;
    let north = area.max.z < 0.0;
    let (outer, corridor, inward) = if north { (area.min.z, area.max.z, 1.0) } else { (area.max.z, area.min.z, -1.0) };
    let s = Side { outer, inward, depth: (corridor - outer).abs() - 0.1, x0: area.min.x + 0.12, x1: area.max.x - 0.12, y, ceil: area.max.y };
    let mut plan = Plan { lo: Vec2::new(area.min.x + 0.1, area.min.z + 0.1), hi: Vec2::new(area.max.x - 0.1, area.max.z - 0.1), taken: Vec::new() };
    let zr = |r: f32| outer + inward * r;
    let band = |plan: &mut Plan, x0: f32, x1: f32, r0: f32, r1: f32| plan.keep(Vec2::new(x0, zr(r0)), Vec2::new(x1, zr(r1)));
    // The filing cabinets' corners, the doorway, the vents, the lift shaft.
    band(&mut plan, area.min.x, area.min.x + 1.35, -0.2, 1.5);
    band(&mut plan, area.max.x - 1.35, area.max.x, -0.2, 1.5);
    band(&mut plan, door_x - 1.3, door_x + 1.3, s.depth - 2.3, s.depth + 0.3);
    for (vx, side) in vent_spots(k) {
        if (*side < 0.0) == north {
            band(&mut plan, vx - 1.1, vx + 1.1, s.depth - 2.7, s.depth + 0.3);
        }
    }
    plan.keep(Vec2::new(SHAFT.min.x - 0.7, SHAFT.min.z - 0.7), Vec2::new(SHAFT.max.x + 0.7, SHAFT.max.z + 0.7));
    // The plumbing comes up in the corridor-side corner.
    risers(b, &kit.props, s.at(area.min.x + 0.32, s.depth - 0.25), area.max.y);
    band(&mut plan, area.min.x, area.min.x + 0.7, s.depth - 0.7, s.depth + 0.3);

    match name {
        "Ward B" | "Ward C" | "Ward D" | "Isolation ward" | "Maternity ward" | "Psychiatric ward" => ward(b, kit, rng, &mut plan, &s, true, 0.25, true),
        "Recovery ward" | "Treatment room" | "Special care baby unit" => ward(b, kit, rng, &mut plan, &s, true, 0.7, false),
        "Staff quarters" | "Dormitory" | "Nursery" => {
            ward(b, kit, rng, &mut plan, &s, false, 0.0, true);
            for _ in 0..4 {
                let x = rng.range(s.x0 + 1.5, s.x1 - 1.5);
                put(b, &mut plan, &kit.props.locker, s.at(x, s.depth - 0.3), s.face_in() + PI, Vec2::new(0.57, 0.25), 1.88, true);
            }
        }
        "Padded cells" => ward(b, kit, rng, &mut plan, &s, false, 0.0, false),
        "Reception" => station(b, kit, rng, &mut plan, &s, name == "Reception"),
        "Waiting hall" | "Day room" | "Board room" => waiting(b, kit, rng, &mut plan, &s, name == "Day room"),
        "Records room" | "Archive" => records(b, kit, rng, &mut plan, &s),
        "Pharmacy" | "Blood bank" => pharmacy(b, kit, rng, &mut plan, &s),
        "Director's office" | "Consulting room" | "Matron's office" | "Medical records" => office(b, kit, rng, &mut plan, &s),
        "Operating theatre" | "Delivery room" => theatre(b, kit, rng, &mut plan, &s),
        "X-ray room" => xray(b, kit, rng, &mut plan, &s),
        "Chapel" => chapel(b, kit, rng, &mut plan, &s),
        "Laundry" | "Linen store" => laundry(b, kit, rng, &mut plan, &s),
        "Morgue" => morgue(b, kit, rng, &mut plan, &s),
        "Boiler room" => boiler(b, kit, rng, &mut plan, &s),
        _ => storage(b, kit, rng, &mut plan, &s),
    }

    // The note left in this room, somewhere on the floor or a surface.
    if let Some(i) = crate::lore::note_for(name).filter(|_| name != "Reception") {
        for _ in 0..30 {
            let at = s.at(rng.range(s.x0 + 1.6, s.x1 - 1.6), rng.range(0.9, s.depth - 1.0));
            if claim(&mut plan, at, Vec2::splat(0.3)) {
                prop(b, &kit.props.clipboard, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))), Vec2::ZERO, 0.0, false);
                crate::lore::place_note(b.commands, at, i);
                break;
            }
        }
    }
    // Strip lights on the ceiling (or the bare socket where one was), a clock
    // and a picture or two on the corridor wall, small rubbish on the floor.
    let mut lx = s.x0 + 2.5;
    while lx < s.x1 - 2.0 {
        let c = s.at(lx, s.depth * 0.5);
        if rng.chance(0.75) {
            let hang = Quat::IDENTITY;
            prop(b, &kit.props.tube_light, Transform::from_xyz(c.x, s.ceil - 0.01, c.z).with_rotation(hang), Vec2::ZERO, 0.0, false);
            if hang == Quat::IDENTITY && rng.chance(0.22) {
                crate::hazards::flicker_light(b.commands, Vec3::new(c.x, s.ceil - 0.15, c.z), rng.below(1 << 30) as u64);
            }
        } else {
            prop(b, &kit.props.socket, Transform::from_xyz(c.x, s.ceil, c.z), Vec2::ZERO, 0.0, false);
        }
        lx += 4.2;
    }
    let wall_z = |r: f32| s.at(0.0, r).z;
    let wall_ok = |x: f32| crate::maps::extension::wall_clear(y, x, if s.inward > 0.0 { -1.0 } else { 1.0 }, 0.35) && (x - door_x).abs() > 1.3;
    let cx = rng.range(s.x0 + 2.0, s.x1 - 2.0);
    if rng.chance(0.6) && wall_ok(cx) {
        let x = cx;
        prop(b, &kit.props.clock, Transform::from_xyz(x, y + 2.35, wall_z(s.depth + 0.02)).with_rotation(Quat::from_rotation_y(s.face_in() + PI)), Vec2::ZERO, 0.0, false);
    }
    for _ in 0..2 {
        let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
        if rng.chance(0.5) && wall_ok(x) {
            let tilt = rng.range(-0.03, 0.03);
            prop(b, &kit.props.picture, Transform::from_xyz(x, y + 1.7, wall_z(s.depth + 0.02)).with_rotation(Quat::from_rotation_y(s.face_in() + PI) * Quat::from_rotation_z(tilt)), Vec2::ZERO, 0.0, false);
        }
    }
    for _ in 0..6 {
        let at = s.at(rng.range(s.x0 + 1.5, s.x1 - 1.5), rng.range(0.5, s.depth - 0.5));
        let (item, half) = match (rng.f() * 11.0) as i32 {
            0 => (&kit.props.gallon, 0.1),
            1 => (&kit.props.cleaner, 0.05),
            2 => (&kit.props.pcrate, 0.22),
            3 => (&kit.props.crate2, 0.42),
            4 => (&kit.props.oil_can, 0.15),
            5 => (&kit.props.spray, 0.1),
            6 => (&kit.props.pot, 0.14),
            7 => (&kit.props.bucket, 0.2),
            8 => (&kit.props.megaphone, 0.22),
            9 => (&kit.props.books, 0.3),
            _ => (&kit.props.boots, 0.45),
        };
        if claim(&mut plan, at, Vec2::splat(half)) {
            let lie = if rng.chance(0.5) { Quat::from_rotation_z(FRAC_PI_2) } else { Quat::IDENTITY };
            prop(b, item, Transform::from_translation(at + if lie == Quat::IDENTITY { Vec3::ZERO } else { Vec3::Y * 0.06 }).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)) * lie), Vec2::ZERO, 0.0, false);
        }
    }
    // A dead ceiling fan, and old heating pipes on the window wall.
    if rng.chance(0.5) {
        let c = Vec3::new((s.x0 + s.x1) * 0.5 + rng.range(-2.0, 2.0), 0.0, zr(s.depth * 0.5));
        prop(b, &kit.props.fan, Transform::from_xyz(c.x, area.max.y - 0.005, c.z).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))), Vec2::ZERO, 0.0, false);
    }
    if rng.chance(0.45) {
        for _ in 0..4 {
            let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
            if put(b, &mut plan, &kit.props.wall_pipes, s.at(x, 0.2) + Vec3::Y * 1.0, s.face_in(), Vec2::new(0.7, 0.18), 1.95, true) {
                break;
            }
        }
    }
}

/// Beds in a row along the window wall, head to the wall, every 2.3 m; with
/// `both`, a second row along the corridor wall. Curtain rails round each bed.
#[allow(clippy::too_many_arguments)]
fn ward(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side, curtains: bool, iv: f32, both: bool) {
    let top = s.y + 2.35;
    let mut x = s.x0 + 1.6;
    while x < s.x1 - 1.1 {
        let shoved = rng.chance(0.22);
        let (jx, jy) = if shoved { (rng.range(-0.35, 0.35), rng.range(-0.45, 0.45)) } else { (0.0, 0.0) };
        if rng.chance(0.88) && bed(b, kit, rng, plan, s.at(x + jx, 1.12 + jy.abs() * 0.3), s.face_in() + jy) && rng.chance(iv) {
            iv_stand(b, kit, plan, s.at(x + 0.8, 0.45));
        }
        if rng.chance(0.5) {
            if put(b, plan, &kit.props.nightstand, s.at(x + jx + 0.8, 0.35), s.face_in(), Vec2::splat(0.26), 0.62, true) && rng.chance(0.35) {
                let at = s.at(x + jx + 0.8, 0.35) + Vec3::Y * 0.62;
                prop(b, &kit.props.alarm, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))), Vec2::ZERO, 0.0, false);
            }
        }
        if both && rng.chance(0.75) {
            bed(b, kit, rng, plan, s.at(x - jx, s.depth - 1.12), s.face_in() + PI - jy);
        }
        if curtains {
            // The divider to the next bed, and (sometimes) the front drawn across.
            let dx = x + 1.15;
            if dx > s.x0 + 1.5 && dx < s.x1 - 1.5 {
                curtain(b, kit, rng, s.at(dx, 0.08), s.at(dx, 2.3), top);
            }
            if rng.chance(0.35) {
                {
                    let jitter = rng.range(-0.3, 0.6);
                    curtain(b, kit, rng, s.at(x - 1.1, 2.3), s.at(x + jitter, 2.3), top);
                }
            }
        }
        x += 2.3;
    }
    if curtains {
        // The front rail along the whole row, hung off the ceiling.
        let lift = Vec3::Y * (top + 0.05 - s.y);
        b.rod(s.at(s.x0 + 1.5, 2.3) + lift, s.at(s.x1 - 1.5, 2.3) + lift, 0.012, &kit.metal);
        let mut hx = s.x0 + 2.0;
        while hx < s.x1 - 1.5 {
            b.rod(s.at(hx, 2.3) + Vec3::Y * (top - s.y), s.at(hx, 2.3) + Vec3::Y * (s.ceil - s.y), 0.006, &kit.metal);
            hx += 3.0;
        }
    }
    // A wheelchair or two left by the beds, and a trolley.
    for _ in 0..2 {
        let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth * 0.5 + rng.range(-0.6, 0.6));
        wheelchair(b, kit, rng, plan, at);
    }
    let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 0.5);
    put(b, plan, &kit.props.cart, at, s.face_in() + FRAC_PI_2, Vec2::new(0.64, 0.38), 0.96, true);
}

/// A counter facing the door with the desk behind it; chairs along the corridor wall.
fn station(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side, reception: bool) {
    let cx = (s.x0 + s.x1) * 0.5 + rng.range(-1.0, 1.0);
    if counter(b, kit, plan, s.at(cx, 2.0), 3.6, true) {
        let tv = s.at(cx + rng.range(-1.2, 1.2), 2.0) + Vec3::Y * 1.055;
        prop(b, &kit.props.tv, Transform::from_translation(tv).with_rotation(Quat::from_rotation_y(s.face_in() + PI + rng.range(-0.3, 0.3))), Vec2::ZERO, 0.0, false);
        paperwork(b, kit, rng, s.at(cx, 2.0) + Vec3::Y * 1.055, 1.5);
        counter(b, kit, plan, s.at(cx + 2.12, 1.25), 1.5, false);
        prop(b, &kit.props.radio, Transform::from_translation(s.at(cx - 1.3, 2.0) + Vec3::Y * 1.055).with_rotation(Quat::from_rotation_y(s.face_in() + PI)), Vec2::ZERO, 0.0, false);
    }
    desk(b, kit, rng, plan, s.at(cx - 0.4, 0.62), s.face_in());
    put(b, plan, &kit.props.drawer, s.at(cx - 3.0, 0.55), s.face_in(), Vec2::new(0.86, 0.5), 1.09, true);
    for x in [cx + 3.4, cx + 4.4, cx - 4.4] {
        put(b, plan, &kit.props.rack, s.at(x, 0.35), s.face_in(), Vec2::new(0.46, 0.3), 1.9, true);
    }
    // Chairs to wait in, along the corridor wall, facing the counter.
    let n = if reception { 12 } else { 6 };
    chairs(b, kit, rng, plan, s.at(s.x0 + 1.6, s.depth - 0.4), Vec3::X * 0.66, n, s.face_in() + PI);
    let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 1.4);
    wheelchair(b, kit, rng, plan, at);
    put(b, plan, &kit.props.bin, s.at(cx + 1.0, 0.35), s.face_in(), Vec2::new(0.93, 0.28), 0.9, true);
}

/// Rows of chairs back to back (waiting hall), or tables with chairs round them
/// and the old television (day room).
fn waiting(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side, day_room: bool) {
    if day_room {
        let mut x = s.x0 + 2.4;
        while x < s.x1 - 2.4 {
            let c = s.at(x + rng.range(-0.3, 0.3), 1.35);
            if put(b, plan, &kit.props.desk, c, s.face_in() + rng.range(-0.15, 0.15), Vec2::new(1.0, 0.48), 0.79, true) {
                for (dx, dr, yaw) in [(-0.5, -0.85, 0.0), (0.5, -0.85, 0.0), (-0.5, 0.85, PI), (0.5, 0.85, PI)] {
                    if rng.chance(0.75) {
                        let at = c + Vec3::new(dx, 0.0, dr * s.inward);
                        put(b, plan, &kit.props.plastic_chair, at, s.face_in() + yaw + rng.range(-0.5, 0.5), Vec2::splat(0.3), 0.5, true);
                    }
                }
                paperwork(b, kit, rng, c + Vec3::Y * 0.79, 0.6);
            }
            x += 3.4;
        }
        let tv = s.at(s.x1 - 2.2, s.depth - 0.5);
        if put(b, plan, &kit.props.cart, tv, s.face_in() + PI, Vec2::new(0.64, 0.38), 0.96, true) {
            prop(b, &kit.props.tv, Transform::from_translation(tv + Vec3::Y * 0.96).with_rotation(Quat::from_rotation_y(s.face_in() + PI)), Vec2::ZERO, 0.0, false);
        }
        let rx = rng.range(s.x0 + 2.0, s.x1 - 2.0);
        put(b, plan, &kit.props.rocker, s.at(rx, 0.7), s.face_in() + PI + rng.range(-0.4, 0.4), Vec2::splat(0.42), 1.1, true);
        put(b, plan, &kit.props.side_table, s.at(rx + 0.8, 0.5), 0.0, Vec2::splat(0.28), 0.55, true);
        for _ in 0..2 {
            let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
            put(b, plan, &kit.props.sofa, s.at(x, s.depth - 0.5), s.face_in() + PI + rng.range(-0.2, 0.2), Vec2::new(0.9, 0.42), 0.71, true);
        }
        chairs(b, kit, rng, plan, s.at(s.x0 + 1.6, s.depth - 0.4), Vec3::X * 0.66, 10, s.face_in() + PI);
        wheelchair(b, kit, rng, plan, s.at((s.x0 + s.x1) * 0.5, s.depth - 1.5));
        return;
    }
    // Back-to-back rows near the window wall, and one along the corridor wall.
    let mut x = s.x0 + 1.6;
    while x < s.x1 - 3.0 {
        chairs(b, kit, rng, plan, s.at(x, 0.5), Vec3::X * 0.66, 4, s.face_in());
        chairs(b, kit, rng, plan, s.at(x, 1.85), Vec3::X * 0.66, 4, s.face_in());
        chairs(b, kit, rng, plan, s.at(x, 2.55), Vec3::X * 0.66, 4, s.face_in() + PI);
        x += 3.4;
    }
    chairs(b, kit, rng, plan, s.at(s.x0 + 1.6, s.depth - 0.4), Vec3::X * 0.66, 20, s.face_in() + PI);
    for _ in 0..2 {
        put(b, plan, &kit.props.bin, s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 1.3), rng.range(0.0, TAU), Vec2::new(0.93, 0.28), 0.9, true);
    }
}

/// Aisles of shelving, both sides of a walkway down the middle.
fn records(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let mut x = s.x0 + 1.8;
    while x < s.x1 - 1.6 {
        for r in [0.5, 1.45, s.depth - 1.45, s.depth - 0.5] {
            if rng.chance(0.08) {
                continue;
            }
            let at = s.at(x + rng.range(-0.04, 0.04), r);
            if false {
                // One gone over, leaning on its neighbour.
                if claim(plan, at, Vec2::splat(0.55)) {
                    let t = Transform::from_translation(at + Vec3::Y * 0.4).with_rotation(Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(0.9));
                    prop(b, &kit.props.rack, t, Vec2::ZERO, 0.0, false);
                }
            } else {
                let shelf = if rng.chance(0.4) { &kit.props.steel_shelves } else { &kit.props.rack };
                put(b, plan, shelf, at, FRAC_PI_2 + rng.range(-0.03, 0.03), Vec2::new(0.46, 0.3), 1.9, true);
            }
        }
        // Boxes dumped in the aisle.
        if rng.chance(0.6) {
            let at = s.at(x + 0.85, rng.range(0.6, 2.0));
            put(b, plan, &kit.props.cardboard, at, rng.range(0.0, TAU), Vec2::new(0.2, 0.26), 0.34, true);
        }
        x += 1.75;
    }
}

/// Shelving along the window wall, a counter near the door.
fn pharmacy(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let mut x = s.x0 + 1.9;
    while x < s.x1 - 1.6 {
        if put(b, plan, &kit.props.rack, s.at(x, 0.35), s.face_in(), Vec2::new(0.46, 0.3), 1.9, true) && rng.chance(0.5) {
            let item = if rng.chance(0.5) { &kit.props.medkit } else { &kit.props.bleach };
            prop(b, item, Transform::from_translation(s.at(x + rng.range(-0.2, 0.2), 0.35) + Vec3::Y * 1.9).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))), Vec2::ZERO, 0.0, false);
        }
        x += 0.95;
    }
    let cx = (s.x0 + s.x1) * 0.5;
    if counter(b, kit, plan, s.at(cx, s.depth - 1.9), 4.0, true) {
        paperwork(b, kit, rng, s.at(cx, s.depth - 1.9) + Vec3::Y * 1.055, 1.6);
    }
    for _ in 0..5 {
        let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(1.0, 2.0));
        put(b, plan, &kit.props.crate_, at, rng.range(0.0, TAU), Vec2::new(0.24, 0.13), 0.27, true);
    }
}

fn office(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let cx = (s.x0 + s.x1) * 0.5;
    desk(b, kit, rng, plan, s.at(cx, 1.4), s.face_in() + PI);
    for dx in [-0.6, 0.6] {
        put(b, plan, &kit.props.wchair, s.at(cx + dx, 2.45), s.face_in() + PI + rng.range(-0.4, 0.4), Vec2::splat(0.3), 0.5, true);
    }
    put(b, plan, &kit.props.drawer, s.at(cx - 3.0, 0.55), s.face_in(), Vec2::new(0.86, 0.5), 1.09, true);
    for x in [cx + 2.6, cx + 3.6] {
        put(b, plan, &kit.props.rack, s.at(x, 0.35), s.face_in(), Vec2::new(0.46, 0.3), 1.9, true);
    }
    put(b, plan, &kit.props.bin, s.at(cx + 1.6, 0.4), s.face_in(), Vec2::new(0.93, 0.28), 0.9, true);
    put(b, plan, &kit.props.cupboard, s.at(cx - 4.6, 0.35), s.face_in(), Vec2::new(0.6, 0.3), 1.18, true);
    put(b, plan, &kit.props.bookshelf, s.at(cx - 1.6, 0.35), s.face_in(), Vec2::new(0.69, 0.3), 2.06, true);
    put(b, plan, &kit.props.plant, s.at(cx + 3.0, s.depth - 0.5), rng.range(0.0, TAU), Vec2::splat(0.32), 1.3, true);
    prop(b, &kit.props.desk_lamp, Transform::from_translation(s.at(cx + 0.6, 1.4) + Vec3::Y * 0.79).with_rotation(Quat::from_rotation_y(s.face_in() + 2.5)), Vec2::ZERO, 0.0, false);
    put(b, plan, &kit.props.sofa, s.at(cx + 4.5, s.depth - 0.55), s.face_in() + PI, Vec2::new(0.9, 0.42), 0.71, true);
    chairs(b, kit, rng, plan, s.at(s.x0 + 2.0, s.depth - 0.4), Vec3::X * 0.66, 4, s.face_in() + PI);
}

/// The table under its big dead lamp, instrument trolleys, a gurney by the door.
fn theatre(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let cx = (s.x0 + s.x1) * 0.5 + rng.range(-1.0, 1.0);
    let c = s.at(cx, 1.5);
    if claim(plan, c, Vec2::new(1.2, 0.5)) {
        let m = &kit.metal;
        b.deco(Cylinder::new(0.16, 0.75).into(), m, Transform::from_translation(c + Vec3::Y * 0.375));
        b.deco(Cuboid::new(0.7, 0.06, 0.5).into(), m, Transform::from_translation(c + Vec3::Y * 0.03));
        b.solid(c + Vec3::new(-1.0, 0.75, -0.3), c + Vec3::new(1.0, 0.86, 0.3), m);
        b.invisible(c + Vec3::new(-0.3, 0.0, -0.3), c + Vec3::new(0.3, 0.75, 0.3));
        b.deco(Cuboid::new(1.9, 0.07, 0.52).into(), &kit.fabric, Transform::from_translation(c + Vec3::Y * 0.9).with_rotation(Quat::from_rotation_y(rng.range(-0.06, 0.06))));
        // The theatre lamp: a big dish on a jointed arm from the ceiling.
        let hub = Vec3::new(c.x, s.ceil, c.z);
        let elbow = hub + Vec3::new(0.3, -0.9, 0.0);
        let lamp = c + Vec3::new(0.1, 2.0, 0.0);
        b.rod(hub, elbow, 0.03, m);
        b.rod(elbow, lamp + Vec3::Y * 0.12, 0.025, m);
        b.deco(
            ConicalFrustum { radius_top: 0.12, radius_bottom: 0.42, height: 0.16 }.mesh().resolution(32).into(),
            m,
            Transform::from_translation(lamp).with_rotation(Quat::from_rotation_z(0.15)),
        );
        b.deco(Cylinder::new(0.38, 0.01).mesh().resolution(32).into(), &kit.glass, Transform::from_translation(lamp - Vec3::Y * 0.08).with_rotation(Quat::from_rotation_z(0.15)));
    }
    for (dx, dr) in [(-1.8, 1.1), (1.8, 2.0), (2.6, 0.6)] {
        put(b, plan, &kit.props.cart, s.at(cx + dx, dr), s.face_in() + rng.range(-0.6, 0.6), Vec2::new(0.64, 0.38), 0.96, true);
    }
    iv_stand(b, kit, plan, s.at(cx - 1.4, 2.3));
    for (dx, dr) in [(-0.6, 2.4), (0.9, 0.6)] {
        put(b, plan, &kit.props.stool, s.at(cx + dx, dr), rng.range(0.0, TAU), Vec2::splat(0.2), 0.88, true);
    }
    put(b, plan, &kit.props.drawer, s.at(cx - 3.6, 0.55), s.face_in(), Vec2::new(0.86, 0.5), 1.09, true);
    put(b, plan, &kit.props.bin, s.at(cx + 3.8, 0.4), s.face_in(), Vec2::new(0.93, 0.28), 0.9, true);
    // A gurney left along the corridor wall.
    let g = s.at(s.x0 + 3.0 + rng.range(0.0, 3.0), s.depth - 0.6);
    {
        let jitter = rng.range(-0.2, 0.2);
        bed(b, kit, rng, plan, g, s.face_in() + FRAC_PI_2 + jitter);
    }
}

/// The X-ray table with its tube on a column, the lead screen and the desk behind it.
fn xray(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let m = &kit.metal;
    let cx = (s.x0 + s.x1) * 0.5 + rng.range(-1.0, 1.0);
    let c = s.at(cx, 1.5);
    if claim(plan, c, Vec2::new(1.4, 0.55)) {
        b.solid(c + Vec3::new(-1.05, 0.0, -0.36), c + Vec3::new(1.05, 0.78, 0.36), m);
        b.deco(Cuboid::new(2.0, 0.05, 0.6).into(), &kit.fabric, Transform::from_translation(c + Vec3::Y * 0.81));
        // The column at the foot, the arm over the table, the tube head hanging off it.
        let col = c + Vec3::new(1.25, 0.0, 0.0);
        b.solid(col + Vec3::new(-0.12, 0.0, -0.12), col + Vec3::new(0.12, 2.3, 0.12), m);
        b.deco(Cuboid::new(1.4, 0.14, 0.18).into(), m, Transform::from_translation(c + Vec3::new(0.6, 1.95, 0.0)));
        b.deco(Cuboid::new(0.36, 0.3, 0.3).into(), m, Transform::from_translation(c + Vec3::new(0.0, 1.73, 0.0)).with_rotation(Quat::from_rotation_z(0.12)));
        b.deco(Cuboid::new(0.3, 0.06, 0.3).into(), &kit.glass, Transform::from_translation(c + Vec3::new(0.0, 1.56, 0.0)));
    }
    // The lead screen the radiographer stood behind, and their desk.
    let sc = s.at(cx - 3.0, s.depth - 2.0);
    if claim(plan, sc, Vec2::new(0.65, 0.1)) {
        b.solid(sc + Vec3::new(-0.6, 0.1, -0.04), sc + Vec3::new(0.6, 2.0, 0.04), m);
        b.deco(Cuboid::new(0.5, 0.4, 0.02).into(), &kit.glass, Transform::from_translation(sc + Vec3::new(0.0, 1.6, 0.0)));
    }
    desk(b, kit, rng, plan, s.at(cx - 3.0, s.depth - 1.0), s.face_in() + PI);
    for x in [cx + 3.4, cx + 4.3] {
        put(b, plan, &kit.props.rack, s.at(x, 0.35), s.face_in(), Vec2::new(0.46, 0.3), 1.9, true);
    }
}

/// Pews either side of an aisle facing the altar at one end, a cross on the wall.
fn chapel(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let altar_x = s.x0 + 1.6;
    let mid = s.depth * 0.5;
    let c = s.at(altar_x, mid);
    if claim(plan, c, Vec2::new(0.5, 1.0)) {
        b.wall(c + Vec3::new(-0.4, 0.0, -0.9), c + Vec3::new(0.4, 1.0, 0.9), &kit.wood);
        b.deco(Cuboid::new(0.85, 0.02, 1.95).into(), &kit.fabric, Transform::from_translation(c + Vec3::Y * 1.01));
    }
    // The cross on the end wall.
    let w = Vec3::new(s.x0 - 0.06, s.y, c.z);
    b.piece(w + Vec3::Y * 2.6, Vec3::new(0.08, 1.8, 0.16), Quat::IDENTITY, &kit.wood, w);
    b.piece(w + Vec3::Y * 3.05, Vec3::new(0.08, 0.16, 1.0), Quat::IDENTITY, &kit.wood, w);
    let mut x = s.x0 + 3.4;
    while x < s.x1 - 1.4 {
        for (r0, r1) in [(0.5, mid - 0.7), (mid + 0.7, s.depth - 0.4)] {
            if rng.chance(0.12) {
                continue;
            }
            let shove = if rng.chance(0.25) { rng.range(-0.3, 0.3) } else { 0.0 };
            let len = r1 - r0;
            let at = s.at(x, (r0 + r1) * 0.5);
            if !claim(plan, at, Vec2::new(0.4, len * 0.5)) {
                continue;
            }
            let rot = Quat::from_rotation_y(shove);
            let u = Vec3::ZERO;
            b.piece(at + Vec3::Y * 0.45, Vec3::new(0.42, 0.05, len), rot, &kit.wood, u);
            b.piece(at + rot * Vec3::new(0.2, 0.75, 0.0), Vec3::new(0.05, 0.55, len), rot * Quat::from_rotation_z(-0.12), &kit.wood, u);
            for e in [-0.5, 0.5] {
                b.piece(at + rot * Vec3::new(0.0, 0.23, e * (len - 0.05)), Vec3::new(0.44, 0.46, 0.05), rot, &kit.wood, u);
            }
            b.invisible(at - Vec3::new(0.3, 0.0, len * 0.5), at + Vec3::new(0.3, 0.5, len * 0.5));
        }
        x += 1.15;
    }
}

/// Washing machines along the window wall, laundry trolleys and bags of sheets.
fn laundry(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let mut x = s.x0 + 1.9;
    let mut n = 0;
    while x < s.x1 - 1.6 && n < 10 {
        let c = s.at(x, 0.45);
        if claim(plan, c, Vec2::new(0.4, 0.4)) {
            b.solid(c + Vec3::new(-0.36, 0.0, -0.36), c + Vec3::new(0.36, 0.95, 0.36), &kit.metal);
            let door = c + Vec3::new(0.0, 0.5, 0.37 * s.inward);
            b.deco(Cylinder::new(0.22, 0.03).mesh().resolution(24).into(), &kit.glass, Transform::from_translation(door).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
            if rng.chance(0.3) {
                // Hanging open.
                b.deco(
                    Cylinder::new(0.24, 0.04).mesh().resolution(24).into(),
                    &kit.metal,
                    Transform::from_translation(door + Vec3::new(-0.25, 0.0, 0.2 * s.inward)).with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                );
            }
        }
        x += 0.85;
        n += 1;
    }
    for _ in 0..3 {
        let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(1.5, 2.2));
        put(b, plan, &kit.props.cart, at, s.face_in() + FRAC_PI_2 + rng.range(-0.4, 0.4), Vec2::new(0.64, 0.38), 0.96, true);
    }
    for f in [0.3, 0.7] {
        prop(b, &kit.props.cage_light, Transform::from_translation(s.at(s.x0 + (s.x1 - s.x0) * f, s.depth * 0.5) + Vec3::Y * (s.ceil - s.y)), Vec2::ZERO, 0.0, false);
    }
    // Piles of bagged sheets that never went anywhere.
    for _ in 0..3 {
        let c = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), s.depth - 0.6);
        for _ in 0..4 {
            let at = c + Vec3::new(rng.range(-0.6, 0.6), 0.0, rng.range(-0.3, 0.3));
            put(b, plan, &kit.props.trashbag, at, rng.range(0.0, TAU), Vec2::new(0.25, 0.22), 0.5, true);
        }
    }
    let d = s.at((s.x0 + s.x1) * 0.5 + 3.0, s.depth - 1.0);
    if put(b, plan, &kit.props.desk, d, s.face_in(), Vec2::new(1.0, 0.48), 0.79, true) {
        paperwork(b, kit, rng, d + Vec3::Y * 0.79, 0.6);
    }
}

/// Junk shoved against the walls: racks, stacked boxes, old beds, trolleys.
fn storage(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let mut x = s.x0 + 1.9;
    while x < s.x1 - 1.6 {
        match (rng.f() * 4.0) as i32 {
            0 => {
                put(b, plan, &kit.props.rack, s.at(x, 0.35), s.face_in(), Vec2::new(0.46, 0.3), 1.9, true);
            }
            1 => {
                let base = s.at(x + rng.range(-0.1, 0.1), 0.4);
                if put(b, plan, &kit.props.cardboard, base, rng.range(-0.3, 0.3), Vec2::new(0.2, 0.26), 1.0, true) {
                    for i in 1..(1 + (rng.f() * 3.0) as usize) {
                        prop(b, &kit.props.cardboard, Transform::from_translation(base + Vec3::Y * (i as f32 * 0.33)).with_rotation(Quat::from_rotation_y(rng.range(-0.4, 0.4))), Vec2::ZERO, 0.0, false);
                    }
                }
            }
            2 => {
                {
                    let jitter = rng.range(-0.3, 0.3);
                    bed(b, kit, rng, plan, s.at(x, 1.1), s.face_in() + jitter);
                }
                x += 0.6;
            }
            _ => {
                put(b, plan, &kit.props.cart, s.at(x, 0.5), s.face_in() + FRAC_PI_2, Vec2::new(0.64, 0.38), 0.96, true);
            }
        }
        x += 1.0;
    }
    chairs(b, kit, rng, plan, s.at(s.x0 + 1.6, s.depth - 0.4), Vec3::X * 0.7, 8, s.face_in() + PI);
    for _ in 0..2 {
        let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
        put(b, plan, &kit.props.steel_shelves, s.at(x, s.depth - 0.3), s.face_in() + PI, Vec2::new(0.3, 0.25), 2.1, true);
    }
    let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(0.8, 2.0));
    put(b, plan, &kit.props.generator, at, rng.range(0.0, TAU), Vec2::new(0.42, 0.3), 0.58, true);
    prop(b, &kit.props.cage_light, Transform::from_translation(s.at((s.x0 + s.x1) * 0.5, s.depth * 0.5) + Vec3::Y * (s.ceil - s.y)), Vec2::ZERO, 0.0, false);
    let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(0.8, 2.0));
    put(b, plan, &kit.props.toolbox, at, rng.range(0.0, TAU), Vec2::splat(0.2), 0.35, true);
    // Crates, fuel cans, a ladder leaning on the wall.
    for _ in 0..3 {
        let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(1.6, 2.4));
        put(b, plan, &kit.props.wcrate, at, rng.range(0.0, TAU), Vec2::new(0.26, 0.58), 0.45, true);
    }
    for _ in 0..2 {
        let at = s.at(rng.range(s.x0 + 2.0, s.x1 - 2.0), rng.range(0.5, 2.0));
        put(b, plan, &kit.props.jerrycan, at, rng.range(0.0, TAU), Vec2::new(0.18, 0.1), 0.46, true);
    }
    let lx = rng.range(s.x0 + 2.0, s.x1 - 2.0);
    let at = s.at(lx, 0.45);
    if claim(plan, at, Vec2::new(0.5, 0.4)) {
        let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(s.face_in()));
        prop(b, &kit.props.ladder, t, Vec2::ZERO, 0.0, false);
    }
}

/// The big open hall on each upper floor, round the collapse.
fn hall(b: &mut Builder, kit: &Kit, rng: &mut Rng, area: Aabb, name: &str) {
    let y = area.min.y + 0.5;
    let mut plan = Plan { lo: Vec2::new(area.min.x + 0.1, area.min.z + 0.1), hi: Vec2::new(area.max.x - 0.1, area.max.z - 0.1), taken: Vec::new() };
    // The collapse, the columns, the way in from the wing, the lift doors.
    plan.keep(Vec2::new(-4.8, -0.3), Vec2::new(2.3, 5.8));
    for cx in [-6.0f32, 6.0] {
        for cz in [-3.0f32, 5.5] {
            plan.keep(Vec2::new(cx - 0.5, cz - 0.5), Vec2::new(cx + 0.5, cz + 0.5));
        }
    }
    // The four corners, where a filing cabinet may go (archives.rs).
    for (cx, cz) in [(X0, Z0), (X0, Z1), (X1, Z0), (X1, Z1)] {
        plan.keep(Vec2::new(cx - 1.4, cz - 1.5), Vec2::new(cx + 1.4, cz + 1.5));
    }
    plan.keep(Vec2::new(X0, -2.0), Vec2::new(X0 + 2.6, 2.0));
    plan.keep(Vec2::new(X0, 1.2), Vec2::new(X0 + 2.0, 4.2));
    let north = Side { outer: Z0, inward: 1.0, depth: Z1 - Z0, x0: X0 + 0.1, x1: X1 - 0.1, y, ceil: area.max.y };
    let east = |z: f32, r: f32| Vec3::new(X1 - r, y, z);
    // Every floor's hall has its nurses' station in the middle, east of the collapse.
    nurses_station(b, kit, rng, &mut plan, y, name == "Nurses' station");
    match name {
        "Nurses' station" | "Maternity unit" | "Psychiatric unit" => {
            ward_row(b, kit, rng, &mut plan, &north);
            let mut z = -5.2;
            while z < 6.8 {
                if rng.chance(0.85) {
                    {
                        let jitter = rng.range(-0.2, 0.2);
                        bed(b, kit, rng, &mut plan, east(z, 1.12), -FRAC_PI_2 + jitter);
                    }
                }
                z += 2.3;
            }
        }
        "Administration" | "Outpatients" => {
            // Waiting chairs along the north wall, backs to the windows, and a second row.
            for r in [0.5f32, 2.2] {
                chairs(b, kit, rng, &mut plan, north.at(X0 + 3.0, r), Vec3::X * 0.66, 26, north.face_in());
            }
            let mut z = -5.0;
            while z < 6.8 {
                if rng.chance(0.6) {
                    put(b, &mut plan, &kit.props.rack, east(z, 0.35), -FRAC_PI_2, Vec2::new(0.46, 0.3), 1.9, true);
                }
                z += 2.4;
            }
        }
        "Surgery floor" => {
            // Gurneys parked nose to tail along the wall, trolleys and drips.
            let mut x = X0 + 3.0;
            while x < X1 - 1.5 {
                if rng.chance(0.8) {
                    {
                        let jitter = rng.range(-0.25, 0.25);
                        bed(b, kit, rng, &mut plan, north.at(x, 0.6), FRAC_PI_2 + jitter);
                    }
                }
                if rng.chance(0.4) {
                    iv_stand(b, kit, &mut plan, north.at(x + 1.0, 1.4));
                }
                x += 2.3;
            }
            let mut z = -5.0;
            while z < 6.8 {
                put(b, &mut plan, &kit.props.cart, east(z, 0.5), -FRAC_PI_2 + rng.range(-0.3, 0.3), Vec2::new(0.64, 0.38), 0.96, true);
                z += 1.9;
            }
        }
        _ => {
            // The top floor: where everything broken got dumped.
            storage(b, kit, rng, &mut plan, &north);
            let mut z = -5.0;
            while z < 6.8 {
                if rng.chance(0.5) {
                    put(b, &mut plan, &kit.props.rack, east(z, 0.35), -FRAC_PI_2, Vec2::new(0.46, 0.3), 1.9, true);
                } else {
                    {
                        let jitter = rng.range(-0.4, 0.4);
                        bed(b, kit, rng, &mut plan, east(z, 1.1), -FRAC_PI_2 + jitter);
                    }
                }
                z += 2.2;
            }
        }
    }
    for _ in 0..2 {
        let at = Vec3::new(rng.range(-10.0, 10.0), y, rng.range(-6.5, -4.0));
        wheelchair(b, kit, rng, &mut plan, at);
    }
}

/// The nurses' station: a U of counters in the middle of the hall, open to the east,
/// with the desk, the old monitor, files and a chair or two inside it.
fn nurses_station(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, y: f32, note: bool) {
    let (cx, cz) = (5.4, 1.2);
    let at = |x: f32, z: f32| Vec3::new(x, y, z);
    counter(b, kit, plan, at(cx, cz - 1.45), 3.6, true);
    counter(b, kit, plan, at(cx, cz + 1.45), 3.6, true);
    counter(b, kit, plan, at(cx - 1.95, cz), 2.3, false);
    for (x, z, yaw) in [(cx - 0.6, cz - 1.45, 0.0), (cx + 0.9, cz + 1.45, PI)] {
        let tv = at(x, z) + Vec3::Y * 1.055;
        prop(b, &kit.props.tv, Transform::from_translation(tv).with_rotation(Quat::from_rotation_y(yaw + rng.range(-0.3, 0.3))), Vec2::ZERO, 0.0, false);
    }
    paperwork(b, kit, rng, at(cx + 0.6, cz - 1.45) + Vec3::Y * 1.055, 1.0);
    paperwork(b, kit, rng, at(cx - 0.6, cz + 1.45) + Vec3::Y * 1.055, 1.0);
    prop(b, &kit.props.radio, Transform::from_translation(at(cx - 1.95, cz + 0.5) + Vec3::Y * 1.055).with_rotation(Quat::from_rotation_y(FRAC_PI_2)), Vec2::ZERO, 0.0, false);
    // Inside: swivel chairs, a drug trolley, a bin.
    for _ in 0..2 {
        let p = at(cx + rng.range(-0.8, 0.8), cz + rng.range(-0.5, 0.5));
        put(b, plan, &kit.props.plastic_chair, p, rng.range(0.0, TAU), Vec2::splat(0.3), 0.5, true);
    }
    put(b, plan, &kit.props.cart, at(cx + 1.3, cz), FRAC_PI_2, Vec2::new(0.64, 0.38), 0.96, true);
    if note {
        if let Some(i) = crate::lore::note_for("Nurses' station") {
            let p = at(cx - 1.95, cz - 0.4) + Vec3::Y * 1.055;
            prop(b, &kit.props.clipboard, Transform::from_translation(p), Vec2::ZERO, 0.0, false);
            crate::lore::place_note(b.commands, p, i);
        }
    }
}

/// One row of curtained beds along a wall (the hall's ward).
fn ward_row(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let top = s.y + 2.35;
    let mut x = s.x0 + 1.6;
    while x < s.x1 - 1.1 {
        if rng.chance(0.85) {
            let jy = if rng.chance(0.2) { rng.range(-0.4, 0.4) } else { 0.0 };
            bed(b, kit, rng, plan, s.at(x, 1.12), s.face_in() + jy);
        }
        let dx = x + 1.15;
        if dx < s.x1 - 1.0 {
            curtain(b, kit, rng, s.at(dx, 0.08), s.at(dx, 2.3), top);
        }
        x += 2.3;
    }
}

/// A box from two corners given in any order.
fn slab_box(b: &mut Builder, a: Vec3, c: Vec3, m: &Handle<StandardMaterial>, solid: bool) {
    let (lo, hi) = (a.min(c), a.max(c));
    if solid {
        b.solid(lo, hi, m);
    } else {
        b.deco(Cuboid::from_size(hi - lo).into(), m, Transform::from_translation((lo + hi) * 0.5));
    }
}

/// A shape under a sheet: a body, lying along `dir` from `at` (the middle of it).
fn shrouded(b: &mut Builder, kit: &Kit, at: Vec3, yaw: f32) {
    let rot = Quat::from_rotation_y(yaw);
    // Torso and legs, the head, the feet tenting the sheet at the end.
    b.deco(Capsule3d::new(0.19, 1.1).into(), &kit.fabric, Transform::from_translation(at + Vec3::Y * 0.1).with_rotation(rot * Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(1.0, 1.0, 0.55)));
    b.deco(Sphere::new(0.13).into(), &kit.fabric, Transform::from_translation(at + rot * Vec3::new(0.0, 0.11, -0.82)));
    for dx in [-0.09, 0.09] {
        b.deco(Cone { radius: 0.06, height: 0.14 }.into(), &kit.fabric, Transform::from_translation(at + rot * Vec3::new(dx, 0.17, 0.78)));
    }
    // The sheet itself, draped over and hanging down the sides.
    b.deco(Cuboid::new(0.66, 0.012, 2.0).into(), &kit.fabric, Transform::from_translation(at + Vec3::Y * 0.21).with_rotation(rot));
    for side in [-1.0f32, 1.0] {
        b.deco(Cuboid::new(0.012, 0.26, 1.9).into(), &kit.fabric, Transform::from_translation(at + rot * Vec3::new(side * 0.33, 0.08, 0.0)).with_rotation(rot * Quat::from_rotation_z(side * 0.12)));
    }
}

/// The morgue: a bank of cold chambers along the back wall (one door hanging open,
/// its tray pulled out and not empty), two steel post-mortem tables under their
/// lamps, a hanging scale, a sink, and gurneys parked where they were left.
fn morgue(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let m = &kit.metal;
    let face = s.face_in();
    let rot = Quat::from_rotation_y(face);
    // ---- the cold chambers: 4 across, 3 high ----
    let (bx0, bx1) = (s.x0 + 2.4, s.x0 + 6.4);
    let (cols, rows, depth, top) = (4, 3, 0.95, 2.1);
    plan.keep(Vec2::new(bx0 - 0.1, s.at(0.0, -0.2).z.min(s.at(0.0, depth + 1.9).z)), Vec2::new(bx1 + 0.1, s.at(0.0, -0.2).z.max(s.at(0.0, depth + 1.9).z)));
    slab_box(b, s.at(bx0, 0.0), s.at(bx1, depth) + Vec3::Y * top, m, true);
    let open = (1usize, 1usize);
    let cw = (bx1 - bx0) / cols as f32;
    let rh = (top - 0.15) / rows as f32;
    for c in 0..cols {
        for r in 0..rows {
            let cx = bx0 + cw * (c as f32 + 0.5);
            let cy = s.y + 0.15 + rh * (r as f32 + 0.5);
            let front = s.at(cx, depth + 0.012);
            if (c, r) == open {
                // A black hole where the door was; the door swung out on its hinge.
                b.deco(Cuboid::new(cw - 0.14, rh - 0.12, 0.02).into(), &kit.rust.handle, Transform::from_xyz(front.x, cy, front.z).with_rotation(rot));
                let hinge = s.at(cx - cw * 0.5 + 0.07, depth + 0.03);
                let door_rot = Quat::from_rotation_y(face - 1.9);
                b.deco(Cuboid::new(cw - 0.14, rh - 0.12, 0.04).into(), m, Transform::from_translation(Vec3::new(hinge.x, cy, hinge.z) + door_rot * Vec3::new((cw - 0.14) * 0.5, 0.0, 0.0)).with_rotation(door_rot));
                // The tray, run out on its rails, with what was in there.
                let tray = s.at(cx, depth + 0.95);
                b.deco(Cuboid::new(0.62, 0.04, 1.9).into(), m, Transform::from_xyz(tray.x, cy - 0.12, tray.z).with_rotation(rot));
                for dx in [-0.3, 0.3] {
                    b.rod(Vec3::new(cx + dx, cy - 0.14, s.at(0.0, depth).z), Vec3::new(cx + dx, cy - 0.14, s.at(0.0, depth + 1.85).z), 0.015, m);
                }
                shrouded(b, kit, Vec3::new(tray.x, cy - 0.1, tray.z), face);
                b.invisible(Vec3::new(cx - 0.35, s.y, s.at(0.0, depth).z.min(s.at(0.0, depth + 1.9).z)), Vec3::new(cx + 0.35, cy, s.at(0.0, depth).z.max(s.at(0.0, depth + 1.9).z)));
                continue;
            }
            b.deco(Cuboid::new(cw - 0.08, rh - 0.06, 0.03).into(), m, Transform::from_xyz(front.x, cy, front.z).with_rotation(rot));
            // Latch handle and a card slot for the name.
            let latch = s.at(cx + cw * 0.3, depth + 0.07);
            b.deco(Cuboid::new(0.04, 0.18, 0.05).into(), &kit.rust.handle, Transform::from_xyz(latch.x, cy, latch.z).with_rotation(rot));
            let card = s.at(cx - cw * 0.15, depth + 0.035);
            b.deco(Cuboid::new(0.12, 0.07, 0.01).into(), &kit.paper[rng.below(kit.paper.len())], Transform::from_xyz(card.x, cy + rh * 0.3, card.z).with_rotation(rot));
        }
    }
    // ---- post-mortem tables ----
    let mid = (s.x0 + s.x1) * 0.5 + 1.5;
    for (i, dx) in [-2.2f32, 2.2].iter().enumerate() {
        let c = s.at(mid + dx, 3.3);
        if !claim(plan, c, Vec2::new(0.5, 1.2)) {
            continue;
        }
        let along = Quat::from_rotation_y(face + rng.range(-0.08, 0.08));
        b.deco(Cylinder::new(0.14, 0.78).into(), m, Transform::from_translation(c + Vec3::Y * 0.39));
        b.deco(Cuboid::new(0.6, 0.05, 0.6).into(), m, Transform::from_translation(c + Vec3::Y * 0.025));
        b.invisible(c + Vec3::new(-0.45, 0.0, -0.45), c + Vec3::new(0.45, 0.9, 0.45));
        // The top: a shallow steel tray with a lip, and the drain at the foot.
        let t = c + Vec3::Y * 0.84;
        b.deco(Cuboid::new(0.76, 0.04, 2.1).into(), m, Transform::from_translation(t).with_rotation(along));
        for side in [-1.0f32, 1.0] {
            b.deco(Cuboid::new(0.03, 0.06, 2.1).into(), m, Transform::from_translation(t + along * Vec3::new(side * 0.37, 0.04, 0.0)).with_rotation(along));
        }
        b.deco(Cylinder::new(0.04, 0.01).into(), &kit.rust.handle, Transform::from_translation(t + along * Vec3::new(0.0, 0.025, 0.95)));
        if i == 1 {
            shrouded(b, kit, t + Vec3::Y * 0.03, face + rng.range(-0.1, 0.1));
        }
        // An examination lamp over each, on a stalk from the ceiling.
        let hub = Vec3::new(c.x, s.ceil, c.z);
        let lamp = c + Vec3::Y * 2.2;
        b.rod(hub, lamp + Vec3::Y * 0.1, 0.02, m);
        b.deco(ConicalFrustum { radius_top: 0.08, radius_bottom: 0.3, height: 0.14 }.mesh().resolution(24).into(), m, Transform::from_translation(lamp));
    }
    // A hanging scale, its dish swinging empty.
    let sc = s.at(mid + 4.6, 2.6);
    b.rod(Vec3::new(sc.x, s.ceil, sc.z), sc + Vec3::Y * 1.55, 0.01, m);
    b.deco(Cylinder::new(0.13, 0.16).into(), m, Transform::from_translation(sc + Vec3::Y * 1.45));
    for a in [0.0f32, 2.1, 4.2] {
        b.rod(sc + Vec3::Y * 1.36, sc + Vec3::new(a.cos() * 0.2, 1.05, a.sin() * 0.2), 0.004, m);
    }
    b.deco(ConicalFrustum { radius_top: 0.22, radius_bottom: 0.12, height: 0.08 }.mesh().resolution(24).into(), m, Transform::from_translation(sc + Vec3::Y * 1.02));
    // A long steel sink and drainer against the far end wall.
    let sink = Vec3::new(s.x1 - 0.35, s.y, s.at(0.0, 2.6).z);
    if claim(plan, sink, Vec2::new(0.35, 1.0)) {
        slab_box(b, sink + Vec3::new(-0.3, 0.0, -1.0), sink + Vec3::new(0.3, 0.9, 1.0), m, true);
        b.deco(Cuboid::new(0.5, 0.02, 0.7).into(), &kit.rust.handle, Transform::from_translation(sink + Vec3::new(0.0, 0.905, -0.4)));
        b.rod(sink + Vec3::new(0.25, 0.9, -0.4), sink + Vec3::new(0.25, 1.25, -0.4), 0.015, m);
        b.rod(sink + Vec3::new(0.25, 1.25, -0.4), sink + Vec3::new(0.05, 1.2, -0.4), 0.015, m);
    }
    // Gurneys, one of them occupied.
    for (j, (dx, r)) in [(-1.0f32, 5.6f32), (4.0, 5.4)].iter().enumerate() {
        let at = s.at(mid + dx, *r);
        let yaw = face + FRAC_PI_2 + rng.range(-0.3, 0.3);
        if bed(b, kit, rng, plan, at, yaw) && j == 0 {
            shrouded(b, kit, at + Vec3::Y * 0.62, yaw);
        }
    }
    // A drain in the floor between the tables, and the usual leftovers.
    b.deco(Cylinder::new(0.12, 0.01).into(), &kit.rust.handle, Transform::from_translation(s.at(mid, 3.3) + Vec3::Y * 0.006));
    put(b, plan, &kit.props.cart, s.at(mid - 4.4, 3.0), face + rng.range(-0.5, 0.5), Vec2::new(0.64, 0.38), 0.96, true);
    put(b, plan, &kit.props.bin, s.at(mid + 1.0, 0.4), face, Vec2::new(0.93, 0.28), 0.9, true);
    put(b, plan, &kit.props.bleach, s.at(mid + 5.4, 0.4), face, Vec2::splat(0.12), 0.3, false);
    // One cold light still on, over the chambers.
    b.commands.spawn((
        PointLight { color: Color::srgb(0.7, 0.85, 1.0), intensity: 9_000.0, range: 9.0, radius: 0.2, shadows_enabled: false, ..default() },
        Transform::from_translation(s.at((bx0 + bx1) * 0.5, 2.4) + Vec3::Y * (s.ceil - s.y - 0.3)),
    ));
}

/// The boiler room: two big riveted boilers on plinths, their flues going up
/// through the ceiling, pipes everywhere, and one pilot light still burning.
fn boiler(b: &mut Builder, kit: &Kit, rng: &mut Rng, plan: &mut Plan, s: &Side) {
    let (m, rust) = (&kit.metal, &kit.rust.handle);
    let along = Quat::from_rotation_z(FRAC_PI_2);
    let mid = (s.x0 + s.x1) * 0.5 + 1.0;
    for (i, dx) in [-3.4f32, 2.2].iter().enumerate() {
        let c = s.at(mid + dx, 1.9);
        if !claim(plan, c, Vec2::new(2.0, 1.15)) {
            continue;
        }
        // Plinth, then the drum lying on it.
        b.wall(c + Vec3::new(-1.8, 0.0, -0.8), c + Vec3::new(1.8, 0.3, 0.8), &kit.raw);
        let drum = c + Vec3::Y * 1.25;
        b.deco(Cylinder::new(0.92, 3.3).mesh().resolution(32).into(), rust, Transform::from_translation(drum).with_rotation(along));
        b.invisible(c + Vec3::new(-1.7, 0.3, -0.95), c + Vec3::new(1.7, 2.2, 0.95));
        for e in [-1.0f32, 1.0] {
            // Domed ends with bands of rivets.
            b.deco(Sphere::new(0.92).mesh().uv(24, 12).into(), rust, Transform::from_translation(drum + Vec3::X * e * 1.65).with_scale(Vec3::new(0.25, 1.0, 1.0)));
            b.deco(Torus::new(0.88, 0.95).into(), m, Transform::from_translation(drum + Vec3::X * e * 1.2).with_rotation(along));
        }
        // The burner door at the front, and a gauge.
        let front = s.at(mid + dx - 1.95, 1.9) + Vec3::Y * 0.9;
        b.deco(Cuboid::new(0.12, 0.6, 0.6).into(), m, Transform::from_translation(front));
        let gauge = drum + Vec3::new(0.4, 0.95, 0.0);
        b.rod(drum + Vec3::Y * 0.9, gauge, 0.02, m);
        b.deco(Cylinder::new(0.1, 0.05).into(), m, Transform::from_translation(gauge + Vec3::Y * 0.03));
        // Flue up into the ceiling.
        let flue = drum + Vec3::new(1.0, 0.85, 0.0);
        b.deco(Cylinder::new(0.2, s.ceil - flue.y).into(), m, Transform::from_xyz(flue.x, (flue.y + s.ceil) * 0.5, flue.z));
        if i == 0 {
            // Somehow, the pilot light is still lit.
            b.commands.spawn((
                PointLight { color: Color::srgb(1.0, 0.45, 0.12), intensity: 2_500.0, range: 6.0, radius: 0.05, shadows_enabled: false, ..default() },
                Transform::from_translation(front + Vec3::new(-0.25, -0.25, 0.0)),
            ));
        }
    }
    // Pipes along the ceiling and down the walls.
    let pz = [s.at(0.0, 0.25).z, s.at(0.0, 0.45).z, s.at(0.0, 3.6).z];
    for (j, z) in pz.iter().enumerate() {
        let y = s.ceil - 0.25 - j as f32 * 0.22;
        b.rod(Vec3::new(s.x0 + 0.3, y, *z), Vec3::new(s.x1 - 0.3, y, *z), 0.07 + j as f32 * 0.02, if j == 2 { rust } else { m });
    }
    for x in [s.x0 + 1.0, mid, s.x1 - 1.6] {
        let z = s.at(0.0, 0.25).z;
        b.rod(Vec3::new(x, s.y, z), Vec3::new(x, s.ceil - 0.25, z), 0.06, m);
    }
    for (scene, dr, half, h) in [(&kit.props.toolbox, 4.3f32, Vec2::splat(0.25), 0.3), (&kit.props.jerrycan, 4.6, Vec2::splat(0.2), 0.45), (&kit.props.ladder, 0.35, Vec2::new(0.25, 0.1), 2.0), (&kit.props.fuse_box, 0.15, Vec2::new(0.3, 0.12), 0.6)] {
        let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
        put(b, plan, scene, s.at(x, dr), s.face_in() + rng.range(-0.3, 0.3), half, h, true);
    }
    for _ in 0..3 {
        let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
        put(b, plan, &kit.props.steel_shelves, s.at(x, 4.9), s.face_in() + PI, Vec2::new(0.6, 0.25), 1.8, true);
    }
}
