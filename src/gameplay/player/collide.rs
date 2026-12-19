//! Collision of the player's box against the world: substeps, step-up, landing.

use super::*;

fn player_box(
	pos: Vec3,
	h: f32
) -> Aabb {
	Aabb {
		min: Vec3::new(pos.x - RADIUS, pos.y, pos.z - RADIUS),
		max: Vec3::new(pos.x + RADIUS, pos.y + h, pos.z + RADIUS)
	}
}

/// Colliders the player box at `pos` overlaps, ignoring any in `pre`
/// (boxes the player was already inside before this move: overlapping
/// level geometry must never yank the player to its top or bottom).
pub(super) fn new_hits<'a>(
	cols: &'a [Aabb],
	pre: &'a [usize],
	pos: Vec3,
	h: f32
) -> impl Iterator<Item = &'a Aabb> + 'a {
	let b = player_box(pos, h);
	cols.iter()
		.enumerate()
		.filter(move |(i, c)| b.intersects(c) && !pre.contains(i))
		.map(|(_, c)| c)
}

pub(super) fn overlapping(
	cols: &[Aabb],
	pos: Vec3,
	h: f32
) -> Vec<usize> {
	let b = player_box(pos, h);
	cols.iter()
		.enumerate()
		.filter(|(_, c)| b.intersects(c))
		.map(|(i, _)| i)
		.collect()
}

/// True if standing up from `pos` would put the head into something.
pub(super) fn head_blocked(
	cols: &[Aabb],
	pos: Vec3,
	h_now: f32,
	h_new: f32
) -> bool {
	let pre = overlapping(cols, pos, h_now);
	let blocked = new_hits(cols, &pre, pos, h_new).next().is_some();
	blocked
}

/// How far from the building's walls you can wander (0 = no limit). Set by the
/// map; the woods stop you here.
pub static WORLD_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn past_limit(
	from: Vec3,
	to: Vec3
) -> bool {
	// The backrooms are far off the map: the woods' limit means nothing there.
	if crate::backrooms::inside(to) || crate::journey::away() {
		return false;
	}
	let limit = f32::from_bits(WORLD_LIMIT.load(std::sync::atomic::Ordering::Relaxed));
	if limit <= 0.0 {
		return false;
	}
	let d = crate::outside::from_building(to.x, to.z);
	d > limit && d > crate::outside::from_building(from.x, from.z)
}

/// One collision substep. Returns true if the player touched down.
pub(super) fn step(
	p: &mut Player,
	cols: &[Aabb],
	dt: f32
) -> bool {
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
		p.pos[axis] = if d > 0.0 {
			p.pos[axis].max(moved[axis] - d)
		} else {
			p.pos[axis].min(moved[axis] - d)
		};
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
			let below = new_hits(cols, &pre, probe, h)
				.map(|c| c.max.y)
				.filter(|y| *y <= p.pos.y + 0.001)
				.fold(f32::MIN, f32::max);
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

	fn run(
		p: &mut Player,
		cols: &[Aabb],
		frames: usize,
		jump: bool,
		vx: f32
	) -> (f32, f32) {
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
			Aabb {
				min: Vec3::new(-10.0, -1.0, -10.0),
				max: Vec3::new(10.0, 0.0, 10.0)
			},
			// Wall sunk into the floor, like the map's walls.
			Aabb {
				min: Vec3::new(1.0, -0.45, -5.0),
				max: Vec3::new(1.3, 4.6, 5.0)
			},
			// Overlapping rubble and ramp slices.
			Aabb {
				min: Vec3::new(-2.0, -0.2, -0.5),
				max: Vec3::new(-1.6, 0.12, 0.5)
			},
			Aabb {
				min: Vec3::new(-1.8, -0.2, -0.5),
				max: Vec3::new(-1.3, 0.2, 0.5)
			},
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
