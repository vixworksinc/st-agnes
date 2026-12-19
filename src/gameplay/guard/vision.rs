//! What the guard can see: the detection meter, the torch beam, losing track of you.

use super::{think::go_near, *};

/// Can he see you? The meter fills faster the closer and better lit you are; full,
/// and he comes for you. Catch up and he tackles you.
#[allow(clippy::too_many_arguments)]
pub(super) fn vision(
	time: Res<Time>,
	targets: Res<crate::net::Targets>,
	cols: Res<Colliders>,
	mut story: ResMut<Story>,
	nav: Option<Res<NavGraph>>,
	mut detection: ResMut<Detection>,
	mut guards: Query<(Entity, &mut Guard)>,
	mut torch: Query<
		(&mut SpotLight, &mut Visibility, &mut Transform, &ChildOf),
		(With<GuardTorch>, Without<WorldCamera>)
	>
) {
	let dt = time.delta_secs().min(0.05);
	// Who already has one of them after him: the others leave that one to it.
	let mut after: Vec<(u8, Option<u8>)> = guards
		.iter()
		.filter(|(_, g)| matches!(g.mode, Mode::Chase | Mode::Tackle(_)))
		.map(|(_, g)| (g.id, targets.0[g.id as usize].remote))
		.collect();
	for (e, mut g) in &mut guards {
	if g.gone {
		g.sees = false;
		continue;
	}
	let player = &targets.0[g.id as usize];
	if let Some((l, v, t, _)) = torch.iter_mut().find(|(.., of)| of.parent() == e) {
		update_torch(&mut g, l, v, t);
	}
	// Done for us here. In co-op he keeps going for whoever's still in the building.
	if story.outcome != Outcome::Playing && player.remote.is_none() {
		g.sees = false;
		continue;
	}
	release_after_tackle(&mut g, player, &story);

	let best = sight(&g, player, &cols).filter(|_| !super::think::just_come(&g, player.pos));
	g.sees = best.is_some();
	let mut eyes = std::mem::take(&mut g.eyes);
	eyes.seen = g.sees;
	let free = !after.iter().any(|(id, who)| *id != g.id && *who == player.remote);
	let chased = matches!(g.mode, Mode::Chase);

	if let Some((near, angle)) = best {
		notice_you(&mut g, player, &mut story, &mut eyes, near, angle, free, dt);
	} else {
		lose_track(&mut g, nav.as_deref(), &mut eyes, dt);
	}
	g.eyes = eyes;
	if !chased && matches!(g.mode, Mode::Chase) {
		after.push((g.id, player.remote));
	}
	}
	// The meter on screen: whoever's nearest to having you.
	detection.seconds = guards.iter().map(|(_, g)| g.eyes.seconds).fold(0.0, f32::max);
	detection.seen = guards.iter().any(|(_, g)| g.sees);
}

/// Torch: flickers in its last seconds, dark while dead; it follows his sweep.
fn update_torch(
	g: &mut Guard,
	mut l: Mut<SpotLight>,
	mut v: Mut<Visibility>,
	mut tt: Mut<Transform>
) {
	{
		let flicker = g.light_on && g.battery < 5.0 && g.rng.chance(0.25);
		*v = if g.light_on && !flicker {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
		l.intensity = 650_000.0
			* if g.battery < 10.0 {
				(0.4 + g.battery / 16.0).max(0.25)
			} else {
				1.0
			};
		tt.rotation = Quat::from_rotation_y(wrap(g.look_yaw - g.yaw)) * Quat::from_rotation_x(-0.2);
	}
}

/// The one he had is gone (dead, or thrown him off): up, and after the next one.
fn release_after_tackle(
	g: &mut Guard,
	player: &crate::net::Target,
	story: &Story
) {
	if let Mode::Tackle(tt) = g.mode {
		if tt > 1.5 && player.free(story) && g.stun <= 0.0 && g.killing.is_none() {
			g.mode = Mode::Chase;
			g.hunt = 60.0;
			g.last_seen = Some(player.pos);
			g.path.clear();
			g.pinning = false;
			// Gets his breath back first: 4 s before he can go for anyone else.
			g.stun = 4.0;
			g.winded = true;
			info!("guard: done with that one - after the next");
		}
	}
}

/// How well he sees you this frame: (nearness 0..1, angle off his gaze) of the best-seen part of you.
fn sight(
	g: &Guard,
	player: &crate::net::Target,
	cols: &Colliders
) -> Option<(f32, f32)> {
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
	// Kept low, only his torch finds you. (Once he's after you he knows what to look for.)
	let wide = if player.crouching && !matches!(g.mode, Mode::Chase) { BEAM } else { HALF_FOV };
	let half_fov = if your_torch { wide * 1.3 } else { wide };
	let targets = [player.eye, player.pos + Vec3::Y * (player.height * 0.55)];
	let mut best: Option<(f32, f32)> = None;
	// Tucked in a vent: invisible, unless he watched you crawl in.
	let hidden = player.hide;
	let targets: &[Vec3] = if hidden.is_some() || player.ghost || g.blind || g.held {
		&[]
	} else {
		&targets
	};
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
	best
}

/// How fast he twigs: close, lit, moving, dead ahead, already on edge.
fn twig_rate(
	g: &Guard,
	player: &crate::net::Target,
	near: f32,
	angle: f32
) -> f32 {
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
	rate
}

#[allow(clippy::too_many_arguments)]
/// He can see you: the meter fills, he stares, then chases, then tackles.
fn notice_you(
	g: &mut Guard,
	player: &crate::net::Target,
	story: &mut Story,
	detection: &mut Detection,
	near: f32,
	angle: f32,
	free: bool,
	dt: f32
) {
	let hidden = player.hide;
	let rate = twig_rate(g, player, near, angle);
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
			player.tackle(
				story,
				if g.ambush {
					"He ran you down before you made it out."
				} else if hidden.is_some() {
					"He saw you crawl in. He dragged you out by the ankles."
				} else {
					"He came out of the dark and put you on the floor."
				}
			);
		}
	} else if free && (detection.seconds >= DETECT_LIMIT || (g.hunt > 0.0 && dist < 5.0)) {
		// That's someone. He goes for you.
		g.mode = Mode::Chase;
		g.hunt = 60.0;
		detection.seconds = DETECT_LIMIT;
	} else if !matches!(g.mode, Mode::ToOffice | Mode::Changing(_)) || dist < 6.0 {
		g.mode = Mode::Watching;
	}
	if matches!(g.mode, Mode::Watching) {
		let to = player.pos - g.pos;
		let want = (-to.x).atan2(-to.z);
		g.yaw += wrap(want - g.yaw) * (dt * 3.0).min(1.0);
	}
}

/// He can't see you: the meter drains and he goes to where you were.
fn lose_track(
	g: &mut Guard,
	nav: Option<&NavGraph>,
	detection: &mut Detection,
	dt: f32
) {
	g.lost_for += dt;
	let decay = if g.hunt > 0.0 { 0.25 } else { 0.5 };
	if !matches!(g.mode, Mode::Chase) {
		detection.seconds = (detection.seconds - dt * decay).max(0.0);
	}
	if g.ambush {
		return;
	}
	match g.mode {
		Mode::Watching => {
			// Lost you: go to where you were.
			g.mode = Mode::Investigate;
			g.hunt = g.hunt.max(45.0);
			if let (Some(p), Some(nav)) = (g.last_seen, nav) {
				go_near(g, nav, p);
			}
		}
		Mode::Chase if g.path.is_empty() => {
			if g.lost_for < 0.2 {
				// Just lost sight: run to where you were heading, not where you were.
				if let (Some(p), Some(nav)) = (g.last_seen, nav) {
					let ahead = g.last_vel.clamp_length_max(5.0) * 0.9;
					go_near(g, nav, p + ahead);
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

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn keeping_low_only_his_torch_finds_you() {
		// He's at 0, looking along -Z.
		let g = super::super::spawn::new_guard(Vec3::ZERO, 0, 0, Rng::new(7));
		let seen = |x: f32, z: f32, crouching: bool| {
			let height = if crouching { 1.1 } else { 1.75 };
			let pos = Vec3::new(x, 0.0, z);
			let you = crate::net::Target {
				pos,
				height,
				crouching,
				eye: pos + Vec3::Y * (height - 0.12),
				..default()
			};
			sight(&g, &you, &Colliders(Vec::new())).is_some()
		};
		assert!(seen(0.0, -8.0, true) && seen(0.0, -8.0, false), "in the beam");
		assert!(!seen(0.0, 2.0, true) && !seen(0.0, 2.0, false), "behind him");
		assert!(!seen(4.0, -5.0, true) && seen(4.0, -5.0, false), "out of the corner of his eye");
	}
}
