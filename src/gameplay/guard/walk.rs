//! Moving the guard: following paths, chasing, the ambush run, and turning.

use super::*;

/// Walk along the path, turning smoothly. In a chase, straight at you while he can see you.
pub(super) fn walk(
	time: Res<Time>,
	nav: Option<Res<NavGraph>>,
	targets: Res<crate::net::Targets>,
	story: Res<Story>,
	cols: Res<Colliders>,
	mut guards: Query<(&mut Guard, &mut Transform)>
) {
	let Some(nav) = nav else { return };
	let dt = time.delta_secs().min(0.05);
	for (mut g, mut t) in &mut guards {
	if g.gone {
		t.translation = g.pos;
		continue;
	}
	let player = &targets.0[g.id as usize];
	if stands_still(&mut g, &mut t, &story, dt) {
		continue;
	}
	let mut speed = 0.0;
	let mut want_yaw = g.yaw;

	let mut direct = lunge_target(&mut g, player, dt);
	if g.ambush {
		direct = ambush_target(&mut g, player, &story, &mut want_yaw);
	}

	// The mall's full of railings with a drop behind them: straight at you only if the way's clear.
	if crate::world::mall() && !matches!(g.mode, Mode::Tackle(_)) && !g.ambush {
		if let Some((target, _)) = direct.filter(|(t, _)| !way_clear(g.pos, *t, &cols)) {
			if go_round(&mut g, &nav, target, &cols) {
				direct = None;
			}
		}
		if g.errand.is_some_and(|to| g.path.is_empty() && !way_clear(g.pos, to, &cols)) {
			g.errand = None;
		}
	}

	if let Some((target, s)) = direct {
		speed = step_toward(&mut g, &nav, target, s, dt, &mut want_yaw);
	} else if g.mode == Mode::Watching && g.path.is_empty() || matches!(g.mode, Mode::Tackle(_)) {
		// Turned toward the player in `vision`.
	} else if !g.path.is_empty() {
		// Back to the waypoint he left first, not through the wall to the next one.
		if g.strayed {
			g.strayed = false;
			let at = g.at;
			g.path.push_front(at);
		}
		let next = g.path[0];
		speed = follow_path(&mut g, &nav, next, dt, &mut want_yaw);
	} else if let (Some(to), Mode::Investigate) = (g.errand, g.mode) {
		// The last few steps, off the waypoints.
		g.strayed = true;
		let d = to - g.pos;
		if d.length() < 0.2 {
			g.errand = None;
		} else {
			want_yaw = (-d.x).atan2(-d.z);
			speed = if g.called { CALLED } else { HURRY };
			g.pos += d.normalize() * (speed * dt).min(d.length());
		}
	} else if matches!(g.mode, Mode::Pause(_) | Mode::Search(_)) {
		look_around(&mut g, dt, &mut want_yaw);
	}
	settle(&mut g, &mut t, speed, want_yaw, dt);
	}
}

/// Could he walk straight there, with nothing in his way above the knee?
fn way_clear(
	from: Vec3,
	to: Vec3,
	cols: &Colliders
) -> bool {
	let d = to - from;
	let far = d.length();
	if far < 0.3 {
		return true;
	}
	if d.y.abs() > 0.7 {
		return false;
	}
	let dir = d / far;
	let side = Vec3::new(-dir.z, 0.0, dir.x) * 0.25;
	[(0.6, 1.0f32), (1.05, -1.0), (0.6, -1.0), (1.05, 1.0)].into_iter().all(|(h, s)| {
		let eye = from + Vec3::Y * h + side * s;
		!cols.0.iter().filter_map(|c| c.ray(eye, dir)).any(|x| x < far - 0.25)
	})
}

/// Set him on the way round to you. False when he's as near as the ways go.
fn go_round(
	g: &mut Guard,
	nav: &NavGraph,
	target: Vec3,
	cols: &Colliders
) -> bool {
	let goal = nav.nearest(target);
	if g.path.back() == Some(&goal) {
		return true;
	}
	if nav.nodes[goal].distance(g.pos) < 0.4 {
		return false;
	}
	// From wherever he can get to from here, the one nearest you first.
	let from = (0..nav.nodes.len())
		.filter(|n| nav.nodes[*n].distance(g.pos) < 6.0 && way_clear(g.pos, nav.nodes[*n], cols))
		.min_by_key(|n| nav.path(*n, goal).len())
		.unwrap_or(g.at);
	g.at = from;
	g.strayed = false;
	g.path = nav.path(from, goal);
	g.path.push_front(from);
	true
}

/// Cases where he doesn't walk at all: the screenshot post, held, pinning you, dazed.
fn stands_still(
	g: &mut Guard,
	t: &mut Transform,
	story: &Story,
	dt: f32
) -> bool {
	// Screenshot tour: he stands at his post, facing down the corridor.
	if std::env::args().any(|a| a == "--shots") {
		g.path.clear();
		g.yaw = std::f32::consts::FRAC_PI_2;
		t.translation = g.pos;
		t.rotation = Quat::from_rotation_y(g.yaw);
		return true;
	}
	// (Only while there is a struggle: never left stuck if it ends some other way.)
	if g.pinning && story.struggle.is_none() {
		g.pinning = false;
	}
	// Back up off his knees after a struggle (struggle.rs put his face down at yours).
	if !g.pinning && g.sunk != 0.0 {
		let up = if g.sunk.abs() < 0.005 { g.sunk } else { g.sunk * (1.0 - (-dt * 12.0).exp()) };
		g.pos.y += up;
		g.sunk -= up;
	}
	if g.killing.is_some() {
		// Finishing someone off: `acting` moves him.
		return true;
	}
	if g.held || g.pinning {
		// Frozen, or holding you (struggle.rs puts him in your face and turns him to you).
		t.translation = g.pos;
		t.rotation = if g.hang {
			// Head first down through the hatch: feet up at his position, face below.
			Quat::from_rotation_y(g.yaw) * Quat::from_rotation_x(std::f32::consts::PI)
		} else {
			Quat::from_rotation_y(g.yaw)
		};
		return true;
	}
	if g.stun > 0.0 {
		// Thrown off: dazed where he landed, then straight back after you.
		g.stun -= dt;
		t.translation = g.pos;
		t.rotation = Quat::from_rotation_y(g.yaw);
		g.look_yaw = g.yaw;
		if g.stun <= 0.0 {
			g.mode = Mode::Chase;
			g.hunt = 60.0;
			g.path.clear();
		}
		return true;
	}
	false
}

/// Straight at you while he can see you (the lunge, a chase, a cautious approach).
fn lunge_target(
	g: &mut Guard,
	player: &crate::net::Target,
	dt: f32
) -> Option<(Vec3, f32)> {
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
	direct
}

/// The ambush: along your trail point by point, or standing there for the reveal.
fn ambush_target(
	g: &mut Guard,
	player: &crate::net::Target,
	story: &Story,
	want_yaw: &mut f32
) -> Option<(Vec3, f32)> {
	let gpos = g.pos;
	let mut direct: Option<(Vec3, f32)> = None;
	let since = story.ambush.unwrap_or(9.0);
	if since < 1.1 || story.outcome != Outcome::Playing && !story.tackled {
		// The reveal: he just stands there, torch in your face.
		let to = player.pos - gpos;
		*want_yaw = (-to.x).atan2(-to.z);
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
	direct
}

/// One step straight toward `target` at speed `s`; returns the speed he actually covered.
fn step_toward(
	g: &mut Guard,
	nav: &NavGraph,
	target: Vec3,
	s: f32,
	dt: f32,
	want_yaw: &mut f32
) -> f32 {
	let to = target - g.pos;
	let flat = Vec2::new(to.x, to.z);
	if flat.length() > 0.05 {
		*want_yaw = (-flat.x).atan2(-flat.y);
	}
	let step = (s * dt).min(to.length());
	g.pos += to.normalize_or_zero() * step;
	// Stay on the floor he's on unless he's on the stairs.
	let speed = step / dt.max(1e-4);
	if g.rng.chance(dt * 4.0) {
		g.at = nav.nearest(g.pos);
		g.strayed = false;
		g.path.clear();
	}
	speed
}

/// Follow the path to its next waypoint; returns the speed he actually covered.
fn follow_path(
	g: &mut Guard,
	nav: &NavGraph,
	next: usize,
	dt: f32,
	want_yaw: &mut f32
) -> f32 {
	let mut speed = 0.0;
	let target = nav.nodes[next];
	let to = target - g.pos;
	let flat = Vec2::new(to.x, to.z);
	let s = match g.mode {
		Mode::Chase => RUN,
		Mode::Investigate if g.called => CALLED,
		Mode::Investigate | Mode::ToOffice => HURRY * if g.hunt > 0.0 { 0.95 } else { 0.75 },
		_ if g.hunt > 0.0 => WALK * 1.35,
		_ => WALK
	};
	if to.length() < 0.15 {
		g.at = next;
		g.path.pop_front();
	} else {
		if flat.length() > 0.05 {
			*want_yaw = (-flat.x).atan2(-flat.y);
		}
		// Only walk once roughly facing the way.
		let turn = wrap(*want_yaw - g.yaw).abs();
		let step = (s * dt * (1.0 - turn / PI).max(0.15)).min(to.length());
		g.pos += to.normalize() * step;
		speed = step / dt.max(1e-4);
	}
	speed
}

/// Look around: proper head turns, checking over his shoulder now and then.
fn look_around(
	g: &mut Guard,
	dt: f32,
	want_yaw: &mut f32
) {
	g.look += dt;
	let k = if matches!(g.mode, Mode::Search(_)) { 1.4 } else { 0.9 };
	*want_yaw = g.yaw + (g.look * k).sin() * 0.06 + if g.rng.chance(dt * 0.3) { PI * 0.7 } else { 0.0 };
}

/// Turn toward `want_yaw`, sweep the torch and move the transform.
fn settle(
	g: &mut Guard,
	t: &mut Transform,
	speed: f32,
	want_yaw: f32,
	dt: f32
) {
	let turn_rate = if matches!(g.mode, Mode::Chase | Mode::Tackle(_)) {
		9.0
	} else {
		4.0
	};
	g.yaw += wrap(want_yaw - g.yaw) * (dt * turn_rate).min(1.0);
	// His torch (and his eyes) sweep side to side as he walks a room.
	g.sweep += dt;
	let sweep = if matches!(g.mode, Mode::Patrol | Mode::Investigate | Mode::Search(_)) && g.light_on {
		(g.sweep * 0.8).sin() * 0.38
	} else {
		0.0
	};
	g.look_yaw = g.yaw + sweep;
	t.translation = g.pos;
	t.rotation = Quat::from_rotation_y(g.yaw);
}
