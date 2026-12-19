//! The lift shaft: the hatch, the ladder and the landing doors.

use super::*;

fn in_shaft(p: Vec3) -> bool {
	let s = crate::maps::extension::SHAFT;
	p.x > s.min.x && p.x < s.max.x && p.z > s.min.z && p.z < s.max.z
}

fn face(
	player: &mut Player,
	yaw: f32
) {
	player.yaw = yaw;
	player.vel = Vec3::ZERO;
}

/// Climbing through the hatch and on and off the ladder: a moment's fade, and you're there.
#[allow(clippy::too_many_arguments)]
pub(super) fn elevator(
	mut events: MessageReader<StoryAction>,
	lift: Option<ResMut<Elevator>>,
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut cols: ResMut<Colliders>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<Subtitles>,
	mut transforms: Query<&mut Transform>,
	mut prompts: Query<&mut crate::interact::Interactable>,
	car: Option<Res<crate::lift::LiftState>>
) {
	let Some(mut lift) = lift else { return };
	// The working car standing at the first floor fills the doorway: no way down past it.
	let car_here = car.is_some_and(|c| c.built.is_some() && (c.car.at == 1 || c.car.moving()));
	for ev in events.read() {
		let (ev, mate) = ev.split();
		match ev {
			// Already open here: a teammate's hatch never moves you.
			StoryAction::Hatch if mate && lift.hatch_open => {}
			StoryAction::Hatch if !lift.hatch_open => {
				open_hatch(&mut lift, &mut transforms, &mut cols, &mut noise, &mut subs, mate)
			}
			StoryAction::Hatch if player.pos.y < 1.5 => climb_onto_roof(&mut story, &mut player, &lift, &mut subs),
			StoryAction::Hatch => {
				story.fade = 0.7;
				player.pos = lift.car_floor;
			}
			StoryAction::ShaftLadder if in_shaft(player.pos) => {
				// Up the ladder in the dark, the rungs ringing, and out onto the landing.
				ladder_to(&mut story, &mut player, &mut noise, lift.landing);
			}
			StoryAction::ShaftLadder => ladder_to(&mut story, &mut player, &mut noise, lift.ladder_top),
			StoryAction::LiftDoors if !lift.doors_open && !story.seen_caved_stairs && !mate => {
				subs.say(
					"Jammed shut. Not worth the noise - there must be stairs somewhere.",
					3.2
				);
			}
			StoryAction::LiftDoors if !lift.doors_open => open_lift_doors(
				&mut lift,
				&mut transforms,
				&mut cols,
				&mut noise,
				&mut subs,
				&player,
				mate
			),
			_ => {}
		}
	}
	update_prompts(&lift, &player, &mut prompts, car_here);
}

fn open_hatch(
	lift: &mut Elevator,
	transforms: &mut Query<&mut Transform>,
	cols: &mut Colliders,
	noise: &mut MessageWriter<Noise>,
	subs: &mut Subtitles,
	mate: bool
) {
	lift.hatch_open = true;
	if let Ok(mut t) = transforms.get_mut(lift.hinge) {
		t.rotate_z(2.0);
	}
	cols.0[lift.hatch_col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
	noise.write(Noise(lift.roof, 10.0));
	if !mate {
		subs.say("Rusted solid... there. It gives.", 2.4);
	}
}

fn climb_onto_roof(
	story: &mut Story,
	player: &mut Player,
	lift: &Elevator,
	subs: &mut Subtitles
) {
	story.fade = 0.7;
	player.pos = lift.roof;
	face(player, std::f32::consts::FRAC_PI_2);
	if !story.seen_ladder {
		story.seen_ladder = true;
		subs.say(
			"A service ladder. Most of it's gone, but it reaches the next floor.",
			3.6
		);
	}
}

/// Up the ladder: a fade, the rungs ringing, and you're at `dest`.
fn ladder_to(
	story: &mut Story,
	player: &mut Player,
	noise: &mut MessageWriter<Noise>,
	dest: Vec3
) {
	story.fade = crate::audio::CLIMB_SECS;
	noise.write(Noise(player.pos, crate::audio::LADDER_NOISE));
	player.pos = dest;
	face(player, -std::f32::consts::FRAC_PI_2);
}

fn open_lift_doors(
	lift: &mut Elevator,
	transforms: &mut Query<&mut Transform>,
	cols: &mut Colliders,
	noise: &mut MessageWriter<Noise>,
	subs: &mut Subtitles,
	player: &Player,
	mate: bool
) {
	// Fingers in the gap, and they grind apart.
	lift.doors_open = true;
	for (i, e) in lift.doors.iter().enumerate() {
		if let Ok(mut t) = transforms.get_mut(*e) {
			t.translation.z += if i == 0 { -0.45 } else { 0.45 };
		}
	}
	cols.0[lift.door_col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
	if mate {
		// Heard from wherever you are: it comes from the lift.
		let at = lift
			.doors
			.first()
			.and_then(|e| transforms.get(*e).ok())
			.map_or(player.pos, |t| t.translation);
		noise.write(Noise(at, 14.0));
	} else {
		noise.write(Noise(player.pos, 14.0));
		subs.say("Come on... there. The car's still down here.", 3.0);
	}
}

/// Prompts follow where you are.
fn update_prompts(
	lift: &Elevator,
	player: &Player,
	prompts: &mut Query<&mut crate::interact::Interactable>,
	car_here: bool
) {
	if lift.doors_open {
		if let Ok(mut p) = prompts.get_mut(lift.door_prompt) {
			p.bounds = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9998.0));
		}
	}
	if let Ok(mut p) = prompts.get_mut(lift.hatch_prompt) {
		let want = if !lift.hatch_open {
			"Push the hatch open"
		} else if player.pos.y < 1.5 {
			"Climb through the hatch"
		} else {
			"Drop down into the lift"
		};
		if p.prompt != want {
			p.prompt = want.into();
		}
	}
	if let Ok(mut p) = prompts.get_mut(lift.ladder_prompt) {
		let want = if in_shaft(player.pos) {
			"Climb out"
		} else {
			"Climb down the ladder"
		};
		if p.prompt != want {
			p.prompt = want.into();
		}
		// Parked out of reach while the car's in the way (and back when it's gone).
		let off = car_here && !in_shaft(player.pos);
		let parked = p.bounds.min.x < -5000.0;
		if off && !parked {
			p.bounds = Aabb::new(p.bounds.min - Vec3::splat(20000.0), p.bounds.max - Vec3::splat(20000.0));
		} else if !off && parked {
			p.bounds = Aabb::new(p.bounds.min + Vec3::splat(20000.0), p.bounds.max + Vec3::splat(20000.0));
		}
	}
}
