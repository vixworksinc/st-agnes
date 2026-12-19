//! Dying from a long fall, and the shared ending in co-op.

use super::*;

/// Falling three floors or more is the end: the moment you hit the ground, black.
/// Tracks the top of each fall; climbing, the scripted shaft fall and teleports
/// (the hatch, the ladder, restarts) never count.
pub(super) fn fall_death(
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut noise: MessageWriter<Noise>,
	mut st: Local<(f32, Vec3, bool)>
) {
	let (ref mut top, ref mut last, ref mut was_ground) = *st;
	let p = player.pos;
	let teleported = (p - *last).length() > 2.5;
	*last = p;
	if story.outcome != Outcome::Playing
		|| story.fall.is_some()
		|| teleported
		|| crate::mods::god()
		|| crate::mods::flying()
	{
		*top = p.y;
		*was_ground = player.on_ground;
		return;
	}
	if player.on_ground && !*was_ground && *top - p.y >= 3.0 * LEVEL - 0.6 {
		noise.write(Noise(p, 31.0));
		story.fade = 4.0;
		story.outcome = Outcome::Caught(format!(
			"You fell {:.0} metres. The camera kept recording for a while after you stopped moving.",
			*top - p.y
		));
		info!("fall-death: dropped {:.1} m", *top - p.y);
	}
	// Standing, climbing, or only just stepped off an edge: the fall starts here.
	*top = if player.on_ground || player.vel.y > -2.0 {
		p.y
	} else {
		top.max(p.y)
	};
	*was_ground = player.on_ground;
}

/// Co-op: when it ends for one of you, it ends for all of you, together. Whoever
/// goes down the shaft first, everyone else is put where they were and sees the same
/// fall, the same car, the same police lights (the dead too: the tape plays out).
pub(super) fn team_fall(
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut st: Local<(bool, bool)>
) {
	let (ref mut was, ref mut theirs) = *st;
	if let Some((at, _)) = crate::net::take_events(crate::net::EV_FALL).pop() {
		if story.fall.is_none() && story.outcome != Outcome::Escaped {
			player.pos = at;
			player.vel = Vec3::ZERO;
			player.hide = None;
			story.struggle = None;
			story.tackled = false;
			story.outcome = Outcome::Playing;
			story.fall = Some(0.0);
			*theirs = true;
			info!("ending: a teammate went down the shaft - the same ending here");
		}
	}
	let on = story.fall.is_some();
	if on && !*was && !*theirs {
		crate::net::share(crate::net::EV_FALL, player.pos, 0.0);
	}
	if !on {
		*theirs = false;
	}
	*was = on;
}
