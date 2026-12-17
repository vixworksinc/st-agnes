//! What each room was for. Every room is laid out for its job (wards with rows
//! of beds behind torn curtains, a nurses' station, an operating theatre, a
//! chapel...) and then left to rot: things shoved out of line, tipped, missing.
//!
//! A wing room is described from its outer (window) wall: `r` is metres in from
//! that wall toward the corridor, `x` runs along it. Some spots are kept free:
//! the back corners (where the filing cabinets go, archives.rs), the doorway,
//! the vents, and the lift shaft.

use super::*;

mod admin;
mod basement;
mod clinical;
mod furniture;
mod hall;
mod plan;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use admin::*;
use basement::*;
use clinical::*;
use furniture::*;
use hall::*;
use plan::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn furnish(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	area: Aabb,
	name: &str,
	door_x: f32,
	open_hall: bool
) {
	let y = area.min.y + 0.5;
	if open_hall {
		hall(b, kit, rng, area, name);
		return;
	}
	let k = (y / LEVEL).round() as usize;
	let north = area.max.z < 0.0;
	let (outer, corridor, inward) = if north {
		(area.min.z, area.max.z, 1.0)
	} else {
		(area.max.z, area.min.z, -1.0)
	};
	let s = Side {
		outer,
		inward,
		depth: (corridor - outer).abs() - 0.1,
		x0: area.min.x + 0.12,
		x1: area.max.x - 0.12,
		y,
		ceil: area.max.y
	};
	let mut plan = Plan {
		lo:    Vec2::new(area.min.x + 0.1, area.min.z + 0.1),
		hi:    Vec2::new(area.max.x - 0.1, area.max.z - 0.1),
		taken: Vec::new()
	};
	reserve_spots(b, kit, &mut plan, &s, area, door_x, k, north);
	lay_out(b, kit, rng, &mut plan, &s, name);
	leave_note(b, kit, rng, &mut plan, &s, name);
	strip_lights(b, kit, rng, &s);
	wall_decor(b, kit, rng, &s, y, door_x);
	floor_rubbish(b, kit, rng, &mut plan, &s);
	fan_and_pipes(b, kit, rng, &mut plan, &s, area);
}

/// Keep free: the filing cabinets' corners, the doorway, the vents, the lift shaft and the plumbing corner.
#[allow(clippy::too_many_arguments)]
fn reserve_spots(
	b: &mut Builder,
	kit: &Kit,
	plan: &mut Plan,
	s: &Side,
	area: Aabb,
	door_x: f32,
	k: usize,
	north: bool
) {
	let zr = |r: f32| s.outer + s.inward * r;
	let band =
		|plan: &mut Plan, x0: f32, x1: f32, r0: f32, r1: f32| plan.keep(Vec2::new(x0, zr(r0)), Vec2::new(x1, zr(r1)));
	// The filing cabinets' corners, the doorway, the vents, the lift shaft.
	band(plan, area.min.x, area.min.x + 1.35, -0.2, 1.5);
	band(plan, area.max.x - 1.35, area.max.x, -0.2, 1.5);
	band(plan, door_x - 1.3, door_x + 1.3, s.depth - 2.3, s.depth + 0.3);
	for (vx, side) in vent_spots(k) {
		if (*side < 0.0) == north {
			band(plan, vx - 1.1, vx + 1.1, s.depth - 2.7, s.depth + 0.3);
		}
	}
	plan.keep(
		Vec2::new(SHAFT.min.x - 0.7, SHAFT.min.z - 0.7),
		Vec2::new(SHAFT.max.x + 0.7, SHAFT.max.z + 0.7)
	);
	// The plumbing comes up in the corridor-side corner.
	risers(b, &kit.props, s.at(area.min.x + 0.32, s.depth - 0.25), area.max.y);
	band(plan, area.min.x, area.min.x + 0.7, s.depth - 0.7, s.depth + 0.3);
}

/// Lay the room out for what it was for.
fn lay_out(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	name: &str
) {
	match name {
		"Ward B" | "Ward C" | "Ward D" | "Isolation ward" | "Maternity ward" | "Psychiatric ward" => {
			ward(b, kit, rng, plan, &s, true, 0.25, true)
		}
		"Recovery ward" | "Treatment room" | "Special care baby unit" => ward(b, kit, rng, plan, &s, true, 0.7, false),
		"Staff quarters" | "Dormitory" | "Nursery" => {
			ward(b, kit, rng, plan, &s, false, 0.0, true);
			for _ in 0..4 {
				let x = rng.range(s.x0 + 1.5, s.x1 - 1.5);
				put(
					b,
					plan,
					&kit.props.locker,
					s.at(x, s.depth - 0.3),
					s.face_in() + PI,
					Vec2::new(0.57, 0.25),
					1.88,
					true
				);
			}
		}
		"Padded cells" => ward(b, kit, rng, plan, &s, false, 0.0, false),
		"Reception" => station(b, kit, rng, plan, &s, name == "Reception"),
		"Waiting hall" | "Day room" | "Board room" => waiting(b, kit, rng, plan, &s, name == "Day room"),
		"Records room" | "Archive" => records(b, kit, rng, plan, &s),
		"Pharmacy" | "Blood bank" => pharmacy(b, kit, rng, plan, &s),
		"Director's office" | "Consulting room" | "Matron's office" | "Medical records" => {
			office(b, kit, rng, plan, &s)
		}
		"Operating theatre" | "Delivery room" => theatre(b, kit, rng, plan, &s),
		"X-ray room" => xray(b, kit, rng, plan, &s),
		"Chapel" => chapel(b, kit, rng, plan, &s),
		"Laundry" | "Linen store" => laundry(b, kit, rng, plan, &s),
		"Morgue" => morgue(b, kit, rng, plan, &s),
		"Boiler room" => boiler(b, kit, rng, plan, &s),
		_ => storage(b, kit, rng, plan, &s)
	}
}

/// The note left in this room, somewhere on the floor or a surface.
fn leave_note(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	name: &str
) {
	if let Some(i) = crate::lore::note_for(name).filter(|_| name != "Reception") {
		for _ in 0..30 {
			let at = s.at(rng.range(s.x0 + 1.6, s.x1 - 1.6), rng.range(0.9, s.depth - 1.0));
			if claim(plan, at, Vec2::splat(0.3)) {
				prop(
					b,
					&kit.props.clipboard,
					Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))),
					Vec2::ZERO,
					0.0,
					false
				);
				crate::lore::place_note(b.commands, at, i);
				break;
			}
		}
	}
}

/// Strip lights on the ceiling (or the bare socket where one was).
fn strip_lights(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	s: &Side
) {
	let mut lx = s.x0 + 2.5;
	while lx < s.x1 - 2.0 {
		let c = s.at(lx, s.depth * 0.5);
		if rng.chance(0.75) {
			let hang = Quat::IDENTITY;
			prop(
				b,
				&kit.props.tube_light,
				Transform::from_xyz(c.x, s.ceil - 0.01, c.z).with_rotation(hang),
				Vec2::ZERO,
				0.0,
				false
			);
			if hang == Quat::IDENTITY && rng.chance(0.22) {
				crate::hazards::flicker_light(
					b.commands,
					Vec3::new(c.x, s.ceil - 0.15, c.z),
					rng.below(1 << 30) as u64
				);
			}
		} else {
			prop(
				b,
				&kit.props.socket,
				Transform::from_xyz(c.x, s.ceil, c.z),
				Vec2::ZERO,
				0.0,
				false
			);
		}
		lx += 4.2;
	}
}

/// A clock and a picture or two on the corridor wall.
fn wall_decor(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	s: &Side,
	y: f32,
	door_x: f32
) {
	let wall_z = |r: f32| s.at(0.0, r).z;
	let wall_ok = |x: f32| {
		crate::maps::extension::wall_clear(y, x, if s.inward > 0.0 { -1.0 } else { 1.0 }, 0.35)
			&& (x - door_x).abs() > 1.3
	};
	let cx = rng.range(s.x0 + 2.0, s.x1 - 2.0);
	if rng.chance(0.6) && wall_ok(cx) {
		let x = cx;
		prop(
			b,
			&kit.props.clock,
			Transform::from_xyz(x, y + 2.35, wall_z(s.depth + 0.02))
				.with_rotation(Quat::from_rotation_y(s.face_in() + PI)),
			Vec2::ZERO,
			0.0,
			false
		);
	}
	for _ in 0..2 {
		let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
		if rng.chance(0.5) && wall_ok(x) {
			let tilt = rng.range(-0.03, 0.03);
			prop(
				b,
				&kit.props.picture,
				Transform::from_xyz(x, y + 1.7, wall_z(s.depth + 0.02))
					.with_rotation(Quat::from_rotation_y(s.face_in() + PI) * Quat::from_rotation_z(tilt)),
				Vec2::ZERO,
				0.0,
				false
			);
		}
	}
}

/// Small rubbish on the floor.
fn floor_rubbish(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side
) {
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
			_ => (&kit.props.boots, 0.45)
		};
		if claim(plan, at, Vec2::splat(half)) {
			let lie = if rng.chance(0.5) {
				Quat::from_rotation_z(FRAC_PI_2)
			} else {
				Quat::IDENTITY
			};
			prop(
				b,
				item,
				Transform::from_translation(
					at + if lie == Quat::IDENTITY {
						Vec3::ZERO
					} else {
						Vec3::Y * 0.06
					}
				)
				.with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU)) * lie),
				Vec2::ZERO,
				0.0,
				false
			);
		}
	}
}

/// A dead ceiling fan, and old heating pipes on the window wall.
fn fan_and_pipes(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	s: &Side,
	area: Aabb
) {
	let zr = |r: f32| s.outer + s.inward * r;
	// A dead ceiling fan, and old heating pipes on the window wall.
	if rng.chance(0.5) {
		let c = Vec3::new((s.x0 + s.x1) * 0.5 + rng.range(-2.0, 2.0), 0.0, zr(s.depth * 0.5));
		prop(
			b,
			&kit.props.fan,
			Transform::from_xyz(c.x, area.max.y - 0.005, c.z).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))),
			Vec2::ZERO,
			0.0,
			false
		);
	}
	if rng.chance(0.45) {
		for _ in 0..4 {
			let x = rng.range(s.x0 + 2.0, s.x1 - 2.0);
			if put(
				b,
				plan,
				&kit.props.wall_pipes,
				s.at(x, 0.2) + Vec3::Y * 1.0,
				s.face_in(),
				Vec2::new(0.7, 0.18),
				1.95,
				true
			) {
				break;
			}
		}
	}
}
