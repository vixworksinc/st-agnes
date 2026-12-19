//! The player's movement: Source-style ground and air physics, stance, jumping,
//! ladders and the mod-menu fly mode, then collision with the world.

use super::{
	collide::{head_blocked, new_hits, overlapping, step},
	*
};

pub fn movement(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	cols: Res<Colliders>,
	ladders: Option<Res<Ladders>>,
	mods: Res<crate::mods::Mods>,
	settings: Res<crate::settings::Settings>,
	mut p: ResMut<Player>,
	mut cam: Query<&mut Transform, With<WorldCamera>>
) {
	if let Some(s) = p.seat {
		p.vel = Vec3::ZERO;
		p.speed = 0.0;
		p.sprinting = false;
		p.crouching = false;
		p.on_ground = true;
		p.wish = Vec2::ZERO;
		if let Ok(mut t) = cam.single_mut() {
			t.translation = s.eye;
			t.rotation = s.turn * Quat::from_euler(EulerRot::YXZ, p.yaw - s.yaw, p.pitch, 0.0);
		}
		return;
	}
	if let Some(h) = p.hide {
		hide_pose(&mut p, h, &mut cam);
		return;
	}
	let on_ladder = ladders.is_some_and(|l| l.0.iter().any(|z| z.contains(p.pos + Vec3::Y * 0.4)));
	let dt = time.delta_secs().min(0.05);
	let active = controls.locked && !controls.frozen && controls.held.is_none();
	let key = |k: KeyCode| active && keys.pressed(k);
	let cols = &cols.0;

	// --- intent -----------------------------------------------------------
	let fwd = key(KeyCode::KeyW) as i32 as f32 - key(KeyCode::KeyS) as i32 as f32;
	let strafe = key(KeyCode::KeyD) as i32 as f32 - key(KeyCode::KeyA) as i32 as f32;
	let input = Vec2::new(strafe, fwd);
	p.wish = input;
	let moving = input.length_squared() > 0.0;
	let want_crouch = key(KeyCode::KeyC) || key(KeyCode::ControlLeft) || controls.held == Some(true);
	let in_air = !p.on_ground && !on_ladder;

	update_stance(&mut p, cols, want_crouch, mods.fly, in_air, dt);
	let ducking = want_crouch || p.crouching;

	// --- sprint: ramps up and down, any direction, slower going backwards ----
	let want_sprint = key(KeyCode::ShiftLeft) && moving && !controls.walk_only;
	let max_speed = top_speed(&mut p, input, moving, ducking, want_sprint, mods.speed_mult(), dt);

	// Wished direction on the flat (pitch never makes you fly or sink).
	let (s, c) = p.yaw.sin_cos();
	let forward = Vec3::new(-s, 0.0, -c);
	let right = Vec3::new(c, 0.0, -s);
	let wish_dir = (forward * fwd + right * strafe).normalize_or_zero();
	let wish_speed = if moving {
		max_speed * input.length().min(1.0)
	} else {
		0.0
	};

	// --- jump (with a moment's grace after walking off an edge) -------------
	let grounded = p.on_ground || (p.air_time < COYOTE && !p.jumped);
	if !on_ladder && !mods.fly && active && jump_wanted(&keys, settings.auto_hop) && grounded {
		start_jump(&mut p);
	}

	accelerate(&mut p, cols, wish_dir, wish_speed, moving, on_ladder, dt);
	climb_or_fall(&mut p, on_ladder, fwd, dt);

	// --- mod menu: fly through everything --------------------------------
	if mods.fly {
		fly(&mut p, &key, strafe, fwd, mods.speed_mult(), dt);
	}
	// Held where they are: feet planted, whatever was pushing them.
	if controls.held.is_some() {
		p.vel.x = 0.0;
		p.vel.z = 0.0;
		p.sprinting = false;
	}
	move_with_collision(&mut p, cols, mods.fly, dt);

	// Fell out of the world: respawn.
	if p.pos.y < -30.0 && !mods.fly {
		let (s, y) = (p.spawn, p.spawn_yaw);
		p.set_spawn(s, y);
		FALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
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

/// Tucked into a vent: no moving, the view from inside the duct.
fn hide_pose(
	p: &mut Player,
	h: Hide,
	cam: &mut Query<&mut Transform, With<WorldCamera>>
) {
	p.vel = Vec3::ZERO;
	p.speed = 0.0;
	p.sprinting = false;
	p.crouching = true;
	p.height = CROUCH_HEIGHT;
	if let Ok(mut t) = cam.single_mut() {
		t.translation = h.eye;
		t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
	}
}

/// Stance: ducking takes DUCK_TIME on the ground, is instant in the air.
fn update_stance(
	p: &mut Player,
	cols: &[Aabb],
	want_crouch: bool,
	fly: bool,
	in_air: bool,
	dt: f32
) {
	let old_h = p.height;
	if want_crouch && !fly {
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
}

/// Sprint ramps up and down, any direction, slower going backwards. Returns the top speed.
fn top_speed(
	p: &mut Player,
	input: Vec2,
	moving: bool,
	ducking: bool,
	want_sprint: bool,
	speed_mult: f32,
	dt: f32
) -> f32 {
	p.sprint = if want_sprint {
		(p.sprint + dt / SPRINT_UP).min(1.0)
	} else {
		(p.sprint - dt / SPRINT_DOWN).max(0.0)
	};
	let dir_t = if moving {
		(input.y / input.length() + 1.0) * 0.5
	} else {
		1.0
	};
	let max_speed = WALK_SPEED
		* if ducking {
			DUCK_MULT + (CROUCH_SPRINT_BACK + (CROUCH_SPRINT_FWD - CROUCH_SPRINT_BACK) * dir_t - DUCK_MULT) * p.sprint
		} else {
			1.0 + (SPRINT_BACK + (SPRINT_FWD - SPRINT_BACK) * dir_t - 1.0) * p.sprint
		}
		* speed_mult;
	p.sprinting = p.sprint > 0.5 && moving && !ducking;
	max_speed
}

/// Jump pressed this frame, or (auto hop) still held so you hop again on landing.
fn jump_wanted(
	keys: &ButtonInput<KeyCode>,
	auto_hop: bool
) -> bool {
	if auto_hop {
		keys.pressed(KeyCode::Space)
	} else {
		keys.just_pressed(KeyCode::Space)
	}
}

/// The jump: an impulse, never lowering a faster upward speed.
fn start_jump(p: &mut Player) {
	let impulse = JUMP_SPEED * if p.crouching { CROUCH_JUMP } else { 1.0 };
	if p.vel.y < impulse {
		p.vel.y = impulse;
	}
	p.on_ground = false;
	p.jumped = true;
	p.air_time = COYOTE;
}

/// Friction and acceleration: on the ground (or a ladder), or in the air.
fn accelerate(
	p: &mut Player,
	cols: &[Aabb],
	wish_dir: Vec3,
	wish_speed: f32,
	moving: bool,
	on_ladder: bool,
	dt: f32
) {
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
				let floor = cols
					.iter()
					.filter_map(|b| b.ray(from, Vec3::NEG_Y))
					.any(|d| d <= 0.1 + EDGE_DOWN);
				if !floor {
					drop += speed * EDGE_FRICTION * dt;
				}
			}
			let k = (speed - drop).max(0.0) / speed;
			p.vel.x *= k;
			p.vel.z *= k;
		}
		// --- ground acceleration -------------------------------------------------
		p.vel = crate::bhop::ground_accel(p.vel, wish_dir, wish_speed, GROUND_ACCEL, dt);
	} else {
		// --- air acceleration: strafe to turn, but no free speed in a straight line
		p.vel = crate::bhop::air_accel(p.vel, wish_dir, wish_speed, AIR_ACCEL, AIR_MAX_SPEED, dt);
	}
}

fn climb_or_fall(
	p: &mut Player,
	on_ladder: bool,
	fwd: f32,
	dt: f32
) {
	if on_ladder {
		// Climbing: forward/back go up/down, hardly any sideways drift.
		p.vel.y = fwd * LADDER_SPEED;
		p.vel.x *= 0.2;
		p.vel.z *= 0.2;
		p.sprinting = false;
	} else {
		p.vel.y = (p.vel.y - GRAVITY * dt).max(-MAX_FALL);
	}
}

/// Mod menu: fly through everything.
fn fly(
	p: &mut Player,
	key: &impl Fn(KeyCode) -> bool,
	strafe: f32,
	fwd: f32,
	speed_mult: f32,
	dt: f32
) {
	let look = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
	let mut v = look * Vec3::new(strafe, 0.0, -fwd);
	if key(KeyCode::Space) {
		v.y += 1.0;
	}
	if key(KeyCode::KeyC) || key(KeyCode::ControlLeft) {
		v.y -= 1.0;
	}
	let fast = if key(KeyCode::ShiftLeft) { 3.0 } else { 1.0 };
	p.vel = v.normalize_or_zero() * 9.0 * fast * speed_mult;
	let step = p.vel * dt;
	p.pos += step;
	p.on_ground = false;
	p.crouching = false;
	p.height = STAND_HEIGHT;
}

/// Move with collision, in small substeps, then landing, stairs and the step-offset easing.
/// Times you've fallen out of the world and been put back (see `fall_hint`).
pub static FALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The game's files missing (run from inside the zip) or mixed with an old copy: the map
/// loads without its floors and you fall forever. Say so, plainly.
pub(super) fn fall_hint(
	mut subs: ResMut<crate::story::Subtitles>,
	time: Res<Time>,
	mut next: Local<f32>
) {
	let missing = !crate::photo::assets_dir().join("maps/outside/ground.ron").is_file();
	let falls = FALLS.load(std::sync::atomic::Ordering::Relaxed);
	if (missing || falls >= 2) && time.elapsed_secs() >= *next {
		*next = time.elapsed_secs() + 12.0;
		subs.say(
			if missing {
				"[The game's files weren't found. Extract the WHOLE zip into a new, empty folder and run St. Agnes.exe from there - not from inside the zip.]"
			} else {
				"[You keep falling out of the world: the game's files are missing or mixed with an old version. Close it and start it with the St. Agnes launcher, which puts them right.]"
			},
			10.0
		);
	}
}

fn move_with_collision(
	p: &mut Player,
	cols: &[Aabb],
	fly: bool,
	dt: f32
) {
	let start_y = p.pos.y;
	let was_ground = p.on_ground;
	// Small enough steps that even a fast bunny-hop can't tunnel through a wall.
	let steps = if fly {
		0
	} else {
		(dt / 0.01).max(p.vel.length() * dt / 0.1).ceil().max(1.0) as u32
	};
	let sdt = dt / steps.max(1) as f32;
	let fall_speed = p.vel.y;
	let mut landed = false;
	for _ in 0..steps {
		landed |= step(p, cols, sdt);
	}
	if landed && fall_speed < -4.0 {
		p.land_impact = ((-fall_speed - 4.0) / 8.0).min(1.0);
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
}

#[cfg(test)]
mod tests {
	use super::*;

	fn held() -> ButtonInput<KeyCode> {
		let mut k = ButtonInput::<KeyCode>::default();
		k.press(KeyCode::Space);
		k.clear_just_pressed(KeyCode::Space);
		k
	}

	#[test]
	fn auto_hop_rejumps_while_held() {
		assert!(jump_wanted(&held(), true));
	}

	#[test]
	fn without_auto_hop_a_held_key_does_not_rejump() {
		assert!(!jump_wanted(&held(), false));
	}

	#[test]
	fn a_fresh_press_always_jumps() {
		let mut k = ButtonInput::<KeyCode>::default();
		k.press(KeyCode::Space);
		assert!(jump_wanted(&k, false));
		assert!(jump_wanted(&k, true));
	}
}
