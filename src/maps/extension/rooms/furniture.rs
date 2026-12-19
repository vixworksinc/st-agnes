//! Furniture shared between rooms: beds, desks, chairs, counters, curtains.

use super::*;

/// Claim a spot and place a scanned prop there; false if the spot is taken.
#[allow(clippy::too_many_arguments)]
pub(super) fn put(
	b: &mut Builder,
	plan: &mut Plan,
	scene: &Handle<WorldAsset>,
	at: Vec3,
	yaw: f32,
	half: Vec2,
	h: f32,
	solid: bool
) -> bool {
	let e = extent(yaw, half);
	let p = Vec2::new(at.x, at.z);
	if !plan.free(p, e) {
		return false;
	}
	plan.keep(p - e, p + e);
	prop(
		b,
		scene,
		Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
		half,
		h,
		solid
	);
	true
}

/// Claim a spot for something built from boxes.
pub(super) fn claim(
	plan: &mut Plan,
	c: Vec3,
	half: Vec2
) -> bool {
	let p = Vec2::new(c.x, c.z);
	if !plan.free(p, half) {
		return false;
	}
	plan.keep(p - half, p + half);
	true
}

pub(super) fn wheelchair(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	at: Vec3
) {
	if claim(plan, at, Vec2::splat(0.5)) {
		b.commands.spawn((
			WorldAssetRoot(kit.props.wheelchair.clone()),
			Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))),
			crate::pushable::Pushable {
				half:   0.45,
				height: 1.0,
				vel:    Vec2::ZERO
			}
		));
	}
}

pub(super) fn bed(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	at: Vec3,
	yaw: f32
) -> bool {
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
			Transform::from_translation(at + Vec3::Y * 0.5 + rot * Vec3::new(slide, 0.0, rng.range(-0.08, 0.08)))
				.with_rotation(rot * Quat::from_rotation_z(-slide * 0.4))
		);
	}
	true
}

pub(super) fn iv_stand(
	b: &mut Builder,
	kit: &Kit,
	plan: &mut Plan,
	at: Vec3
) {
	if !claim(plan, at, Vec2::splat(0.25)) {
		return;
	}
	let m = &kit.metal;
	b.rod(at + Vec3::Y * 0.06, at + Vec3::Y * 1.95, 0.011, m);
	for i in 0..5 {
		let a = i as f32 * TAU / 5.0;
		b.rod(
			at + Vec3::Y * 0.08,
			at + Vec3::new(a.cos() * 0.26, 0.03, a.sin() * 0.26),
			0.009,
			m
		);
	}
	b.rod(
		at + Vec3::new(-0.13, 1.9, 0.0),
		at + Vec3::new(0.13, 1.9, 0.0),
		0.007,
		m
	);
}

/// A hospital curtain on its rail between two floor points: hung in folds,
/// torn short in places, whole strips gone.
pub(super) fn curtain(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	a: Vec3,
	c: Vec3,
	top: f32
) {
	let len = Vec2::new(c.x - a.x, c.z - a.z).length();
	if len < 0.1 {
		return;
	}
	let dir = (c - a).normalize_or_zero();
	let yaw = (-dir.x).atan2(-dir.z) + FRAC_PI_2;
	b.rod(
		Vec3::new(a.x, top + 0.05, a.z),
		Vec3::new(c.x, top + 0.05, c.z),
		0.012,
		&kit.metal
	);
	let n = (len / 0.3).ceil() as usize;
	for i in 0..n {
		if rng.chance(0.22) {
			continue;
		}
		let t = (i as f32 + 0.5) / n as f32;
		let p = a + (c - a) * t;
		let bottom = a.y
			+ if rng.chance(0.3) {
				rng.range(0.7, 1.5)
			} else {
				rng.range(0.25, 0.4)
			};
		let h = top - bottom;
		let fold = if i % 2 == 0 { 0.3 } else { -0.3 };
		b.deco(
			Cuboid::new(len / n as f32 * 1.1, h, 0.012).into(),
			&kit.fabric,
			Transform::from_xyz(p.x, bottom + h * 0.5, p.z).with_rotation(Quat::from_rotation_y(yaw + fold))
		);
	}
}

/// A counter (nurses' station, reception, pharmacy) of `len` along x or z.
pub(super) fn counter(
	b: &mut Builder,
	kit: &Kit,
	plan: &mut Plan,
	c: Vec3,
	len: f32,
	along_x: bool
) -> bool {
	let half = if along_x {
		Vec2::new(len * 0.5, 0.32)
	} else {
		Vec2::new(0.32, len * 0.5)
	};
	if !claim(plan, c, half) {
		return false;
	}
	let h3 = Vec3::new(half.x - 0.03, 0.0, half.y - 0.03);
	b.wall(c - h3, c + h3 + Vec3::Y * 1.0, &kit.wood);
	b.piece(
		c + Vec3::Y * 1.03,
		Vec3::new(half.x * 2.0 + 0.08, 0.05, half.y * 2.0 + 0.08),
		Quat::IDENTITY,
		&kit.wood,
		c
	);
	true
}

/// A row of plastic chairs, some shoved about, tipped or gone.
#[allow(clippy::too_many_arguments)]
pub(super) fn chairs(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	from: Vec3,
	step: Vec3,
	n: usize,
	yaw: f32
) {
	for i in 0..n {
		if rng.chance(0.15) {
			continue;
		}
		let at = from + step * i as f32;
		if false {
			if claim(plan, at, Vec2::splat(0.45)) {
				let t = Transform::from_translation(at + Vec3::Y * 0.32).with_rotation(
					Quat::from_rotation_y(yaw + rng.range(-1.0, 1.0)) * Quat::from_rotation_x(-FRAC_PI_2)
				);
				prop(b, &kit.props.plastic_chair, t, Vec2::ZERO, 0.0, false);
			}
		} else {
			let j = if rng.chance(0.3) {
				Vec3::new(rng.range(-0.2, 0.2), 0.0, rng.range(-0.2, 0.2))
			} else {
				Vec3::ZERO
			};
			put(
				b,
				plan,
				&kit.props.plastic_chair,
				at + j,
				yaw + rng.range(-0.2, 0.2),
				Vec2::splat(0.32),
				0.5,
				true
			);
		}
	}
}

pub(super) fn paperwork(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	top: Vec3,
	spread: f32
) {
	for _ in 0..(1 + (rng.f() * 3.0) as usize) {
		let s = if rng.chance(0.5) {
			&kit.props.clipboard
		} else {
			&kit.props.binder
		};
		let p = top + Vec3::new(rng.range(-spread, spread), 0.0, rng.range(-0.2, 0.2));
		prop(
			b,
			s,
			Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.range(0.0, TAU))),
			Vec2::ZERO,
			0.0,
			false
		);
	}
}

/// A desk, its chair (facing it) and whatever was left on it.
pub(super) fn desk(
	b: &mut Builder,
	kit: &Kit,
	rng: &mut Rng,
	plan: &mut Plan,
	at: Vec3,
	yaw: f32
) -> bool {
	if !put(b, plan, &kit.props.desk, at, yaw, Vec2::new(1.0, 0.48), 0.79, true) {
		return false;
	}
	let rot = Quat::from_rotation_y(yaw);
	let seat = at + rot * Vec3::new(rng.range(-0.3, 0.3), 0.0, 0.8);
	put(
		b,
		plan,
		&kit.props.chair,
		seat,
		yaw + PI + rng.range(-0.5, 0.5),
		Vec2::splat(0.3),
		0.5,
		true
	);
	let top = at + Vec3::Y * 0.79;
	if rng.chance(0.5) {
		prop(
			b,
			&kit.props.tv,
			Transform::from_translation(top + rot * Vec3::new(rng.range(-0.5, 0.5), 0.0, -0.12))
				.with_rotation(Quat::from_rotation_y(yaw + rng.range(-0.3, 0.3))),
			Vec2::ZERO,
			0.0,
			false
		);
	}
	paperwork(b, kit, rng, top, 0.6);
	true
}
