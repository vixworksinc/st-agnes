//! How it ends, at the school and at the hospital. Everything found, then sirens. You walk out
//! to the police, and they stay by their cars, four torches in your face, shouting at you to
//! get down. (At the school there's a body, and its blood is all over you.) You don't leave that spot
//! again: you look at them, you put your hands up over your head, and one of them fires.

use bevy::prelude::*;

use super::{Endgame, Phase};
use crate::{
	characters::officer::Cop,
	player::Player,
	story::{Outcome, Story, Subtitles}
};

/// Where the two cars stand, and which way they face.
pub const CARS: [(Vec2, f32); 2] = [(Vec2::new(-4.4, -23.6), 1.05), (Vec2::new(6.6, -24.2), -1.0)];
/// And the four of them, beside the cars.
pub const POSTS: [Vec2; 4] = [
	Vec2::new(-1.3, -21.6),
	Vec2::new(3.5, -21.9),
	Vec2::new(-6.6, -20.9),
	Vec2::new(8.7, -21.5)
];
/// Come this near the middle of them and they stop you.
pub const CENTRE: Vec2 = Vec2::new(1.0, -22.0);
pub const STOP: f32 = 9.6;

/// What's said once they have you, and for how long each line is up.
pub const LINES: [(&str, f32); 8] = [
	("POLICE! DON'T MOVE!", 2.0),
	("Thank God. Thank God you're here, there's something in there...", 3.2),
	("GET DOWN ON THE GROUND! HANDS WHERE WE CAN SEE THEM!", 3.0),
	("What? No, I'm the one who...", 2.0),
	("THERE'S BLOOD ALL OVER THEM!", 2.4),
	("It's not mine. No, no. There was a body. It wasn't me.", 3.4),
	("GET DOWN ON THE GROUND! NOW!", 2.4),
	("Please. It's still in there.", 2.6)
];
/// The same at the hospital, beat for beat: it's the phone they don't like the look of.
pub const HOSPITAL: [(&str, f32); 8] = [
	("POLICE! DON'T MOVE!", 2.0),
	("Thank God. Thank God you're here, there's a man in there...", 3.2),
	("GET DOWN ON THE GROUND! HANDS WHERE WE CAN SEE THEM!", 3.0),
	("What? No, I've got proof. I've got...", 2.0),
	("WHAT'S IN YOUR HAND? DROP IT!", 2.4),
	("It's a phone. It's only a phone. Look what they did here.", 3.4),
	("GET DOWN ON THE GROUND! NOW!", 2.4),
	("Please. He's still in there.", 2.6)
];
/// And at the mall: a burglar, with a bag of something.
pub const MALL: [(&str, f32); 8] = [
	("POLICE! DON'T MOVE!", 2.0),
	("It's all right! I've got the tapes. It's all on the tapes.", 3.2),
	("GET DOWN ON THE GROUND! HANDS WHERE WE CAN SEE THEM!", 3.0),
	("No, you want to see these. The guards, they...", 2.0),
	("WHAT'S IN THE BAG? PUT IT DOWN!", 2.4),
	("Tapes. Just tapes. Look at what they did to those people.", 3.4),
	("GET DOWN ON THE GROUND! NOW!", 2.4),
	("Please. They work for them, don't they.", 2.6)
];
/// And the end of the story: the tapes, the pages, the files, and who they were really for.
pub const STORY: [(&str, f32); 8] = [
	("POLICE! DON'T MOVE!", 2.0),
	("We were hired! Halden and Pryce. It's all on my phone!", 3.2),
	("THERE IS NO HALDEN AND PRYCE! ON THE GROUND!", 3.0),
	("No. No, they texted us. They paid us.", 2.0),
	("THE MAYOR SAID YOU'D SAY THAT!", 2.4),
	("The tapes, the pages, the files... it was his dirt. We fetched it for him.", 3.4),
	("GET DOWN ON THE GROUND! NOW!", 2.4),
	("Please. There's nobody left who knows but us.", 2.6)
];
/// When it cuts away to you, to your hands going up from in front, to the same from behind you
/// with them in front of you; when one of them fires; and when it goes to black.
pub const CUT: f32 = 18.4;
pub const BEHIND: f32 = CUT + 4.4;
pub const SHOT: f32 = BEHIND + 3.1;
pub const END: f32 = SHOT + 1.0;
/// The one who does it, and when he gets his pistol up.
const SHOOTER: usize = 1;
const DRAWS: f32 = BEHIND + 1.3;
/// Where they keep you: on the crossing, the cars in front of you.
pub const SPOT: Vec2 = Vec2::new(1.2, -12.9);

/// How far up your hands are, `t` into it.
pub fn hands(t: f32) -> f32 {
	let k = ((t - CUT - 0.8) / 2.1).clamp(0.0, 1.0);
	k * k * (3.0 - 2.0 * k)
}

/// Whether the cameras are on you and not behind your eyes.
fn cut(eg: &Endgame, story: &Story) -> bool {
	// (And a moment after, until the black's up.)
	eg.held.is_some_and(|t| t > CUT && (story.outcome == Outcome::Playing || t < END + 0.4))
}

/// Whether somebody standing at `at` has walked out to them.
pub fn reached(at: Vec3) -> bool {
	Vec2::new(at.x, at.z).distance(CENTRE) < STOP && crate::outside::from_building(at.x, at.z) > 0.3
}

/// Every officer's eyes, torch and hand; and you, held where you are.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	time: Res<Time>,
	mut eg: ResMut<Endgame>,
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut subs: ResMut<Subtitles>,
	mut cops: Query<(&mut Cop, &mut Transform)>,
	mut him: Query<&mut crate::backrooms::gentleman::Gentleman>,
	mut guards: Query<&mut crate::guard::Guard>,
	(mut up, mut torch, mut shot): (
		ResMut<crate::body::HandsUp>,
		Option<ResMut<crate::viewmodel::FlashlightState>>,
		ResMut<crate::blood::Shot>
	)
) {
	let dt = time.delta_secs().min(0.1);
	let playing = story.outcome == Outcome::Playing;
	if eg.held.is_none() && eg.phase == Phase::Police && eg.spawned && playing && player.hide.is_none() && reached(player.pos) {
		eg.held = Some(0.0);
		eg.from = player.pos;
		subs.clear();
		for (line, secs) in if crate::journey::on() {
			STORY
		} else if crate::world::mall() {
			MALL
		} else if crate::world::school() {
			LINES
		} else {
			HOSPITAL
		} {
			subs.say(line, secs);
		}
	}
	if eg.held.is_none() && shot.0.is_some() {
		shot.0 = None;
	}
	super::HELD.store(eg.held.is_some(), std::sync::atomic::Ordering::Relaxed);
	if let (Some(torch), true) = (torch.as_mut(), eg.held.is_some()) {
		// (Dropped, the moment they say not to move.)
		if torch.on {
			torch.on = false;
		}
	}
	// Held from the first shout until the level's left: there's no walking away from this, not
	// in the scene and not under the credits. (On your knees once it's over.)
	controls.held = eg.held.map(|t| t > END);
	let facing = CENTRE - SPOT;
	let facing = (-facing.x).atan2(-facing.y);
	controls.gaze = eg.held.map(|_| facing);
	if let Some(t) = eg.held {
		// A few steps onto the crossing, if you stopped short of it; then not an inch.
		let from = Vec2::new(eg.from.x, eg.from.z);
		let k = (t / (0.4 + from.distance(SPOT) * 0.45)).min(1.0);
		let at = from.lerp(SPOT, k * k * (3.0 - 2.0 * k));
		player.pos.x = at.x;
		player.pos.z = at.y;
		player.vel.x = 0.0;
		player.vel.z = 0.0;
	}
	if let (Some(t), false, true) = (eg.held, playing, story.arrested) {
		// The black's up: your own eyes again, behind it.
		eg.held = Some(t + dt);
		if t < END + 0.4 && t + dt >= END + 0.4 {
			player.third_person = false;
			controls.frozen = false;
		}
	}
	if let (Some(t), true) = (eg.held, playing) {
		eg.held = Some(t + dt);
		// (He's still in there, and he stays in there.)
		for mut g in &mut him {
			g.wait = 99.0;
		}
		for mut g in &mut guards {
			g.held = true;
		}
		let on = t + dt > CUT;
		up.0 = hands(t + dt);
		if on {
			player.yaw = facing;
			player.pitch = 0.0;
			if let (Some(torch), true) = (torch.as_mut(), up.0 > 0.0) {
				torch.on = false;
			}
		}
		if t <= CUT && on {
			player.third_person = true;
			controls.frozen = true;
		}
		if t <= SHOT && t + dt > SHOT {
			let fwd = Quat::from_rotation_y(facing) * Vec3::NEG_Z;
			let head = player.pos + Vec3::Y * (player.height - 0.09) - fwd * 0.18;
			shot.0 = Some((0.0, head, -fwd));
		}
		if t + dt > END {
			story.arrested = true;
			// (The credits, and the Interlude under them.)
			story.fell = true;
			story.outcome = Outcome::Escaped;
		}
	}
	let held = eg.held;
	let chest = player.pos + Vec3::Y * (1.35 - 0.55 * player.duck);
	for (mut c, mut t) in &mut cops {
		let i = c.idx as f32;
		let near = t.translation.distance(player.pos) < 30.0 && crate::outside::from_building(player.pos.x, player.pos.z) > 0.0;
		// Before you come out they've their torches on the doors.
		let look = if held.is_some() || near { chest } else { Vec3::new(1.5 + (i - 1.5) * 0.7, 1.2, -8.0) };
		let k = 1.0 - (-dt * 5.0).exp();
		c.target = c.target.lerp(look, k);
		let to = c.target - t.translation;
		let turn = Quat::from_rotation_y((-to.x).atan2(-to.z));
		t.rotation = t.rotation.slerp(turn, 1.0 - (-dt * 2.2).exp());
		c.aim = (c.aim + dt / 0.9).min(1.0);
		let t = held.unwrap_or(0.0);
		let draws = c.idx == SHOOTER && t > DRAWS;
		c.gun = (c.gun + if draws { dt } else { -dt } / 0.45).clamp(0.0, 1.0);
		if draws && shot.0.is_some_and(|s| s.0 == 0.0) && c.fired == 0.0 && t < END {
			c.fired = 1.0;
		} else {
			c.fired = (c.fired - dt / 0.25).max(0.0);
		}
		// Two of them do the telling, one after the other; the others keep their hands down.
		let on = held.is_some_and(|h| match c.idx {
			0 => (4.6..9.5).contains(&h) || h > 14.6,
			3 => (9.8..14.0).contains(&h) || h > 15.4,
			_ => false
		});
		c.order = (c.order + if on { dt } else { -dt } / 0.8).clamp(0.0, 1.0);
	}
}

/// The two shots of you.
pub(super) fn scene(
	time: Res<Time>,
	eg: Res<Endgame>,
	story: Res<Story>,
	player: Res<Player>,
	mut cam: Query<(&mut Transform, &mut Projection), With<crate::player::WorldCamera>>,
	mut fov: Local<Option<f32>>
) {
	let Ok((mut t, mut proj)) = cam.single_mut() else { return };
	let Projection::Perspective(p) = proj.as_mut() else { return };
	let Some(h) = eg.held.filter(|_| cut(&eg, &story)) else {
		if let Some(f) = fov.take() {
			p.fov = f;
			crate::tv::set_focus(None);
		}
		return;
	};
	fov.get_or_insert(p.fov);
	let rot = Quat::from_rotation_y(player.yaw);
	let (fwd, right, up) = (rot * Vec3::NEG_Z, rot * Vec3::X, Vec3::Y);
	let feet = player.pos;
	let (at, look, deg) = if h < BEHIND {
		// From over by the cars: the blood, the face, the hands going up.
		let k = (h - CUT) / (BEHIND - CUT);
		(
			feet + fwd * (3.3 - 0.5 * k) + right * (0.85 - 0.25 * k) + up * (1.15 + 0.1 * k),
			feet + up * (1.3 + 0.12 * k),
			44.0
		)
	} else {
		// And from low down behind: them, and what you look like to them.
		let k = ((h - BEHIND) / (END - BEHIND)).min(1.0);
		(
			feet - fwd * (2.7 + 0.5 * k) + right * (0.8 - 0.2 * k) + up * 0.95,
			feet + fwd * 2.5 + up * 1.45,
			50.0
		)
	};
	p.fov = f32::to_radians(deg);
	// (Somebody's holding it.)
	let s = time.elapsed_secs();
	let jolt = if h > SHOT { 5.0 * (-(h - SHOT) / 0.16).exp() } else { 0.0 };
	let shake = Vec3::new((s * 1.3).sin(), (s * 1.9 + 1.0).sin() * 0.7, (s * 0.9 + 2.0).sin()) * 0.012
		+ Vec3::new((s * 61.0).sin(), (s * 73.0).sin(), 0.0) * 0.006 * jolt;
	*t = Transform::from_translation(at + shake).looking_at(look - shake * 1.4, up);
	crate::tv::set_focus(Some(at.distance(feet + up * 1.4)));
}

/// Nothing on the screen during it but what's being said.
#[allow(clippy::type_complexity)]
pub(super) fn clear_screen(
	mut commands: Commands,
	eg: Res<Endgame>,
	story: Res<Story>,
	mut roots: Query<
		(Entity, &mut Visibility),
		(With<Node>, Without<ChildOf>, Without<GlobalZIndex>, Without<crate::hud::PauseScreen>)
	>,
	words: Query<Entity, With<crate::story::ui::SubtitleText>>,
	parents: Query<&ChildOf>,
	mut hidden: Local<Vec<(Entity, Visibility)>>
) {
	if !cut(&eg, &story) {
		for (e, v) in hidden.drain(..) {
			if let Ok(mut c) = commands.get_entity(e) {
				c.try_insert(v);
			}
		}
		return;
	}
	let keep: Vec<Entity> = words.iter().flat_map(|e| parents.iter_ancestors(e).chain(std::iter::once(e))).collect();
	for (e, mut v) in &mut roots {
		if *v != Visibility::Hidden && !keep.contains(&e) {
			if !hidden.iter().any(|(h, _)| *h == e) {
				hidden.push((e, *v));
			}
			*v = Visibility::Hidden;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn they_stand_off_and_the_words_fit_the_scene() {
		for p in POSTS {
			assert!(p.distance(CENTRE) < STOP - 1.0);
			for (c, _) in CARS {
				assert!(p.distance(c) > 1.6, "{p} is in the car at {c}");
			}
		}
		// Nobody is nearer than a few metres to wherever you're stopped on the way from the doors.
		let stopped = SPOT;
		assert!(reached(Vec3::new(SPOT.x, 0.0, SPOT.y)));
		// Hands down at the cut, up well before the other shot, and still up at the end.
		assert!(hands(CUT) == 0.0 && hands(BEHIND - 0.5) == 1.0 && hands(SHOT) == 1.0);
		// The gun's up before it goes off, and there's hardly any of what comes after.
		assert!(DRAWS + 0.5 < SHOT && DRAWS > BEHIND && END - SHOT <= 1.2);
		assert!(POSTS.iter().all(|p| p.distance(stopped) > 7.0));
		assert!(LINES.iter().zip(HOSPITAL).all(|(a, b)| a.1 == b.1));
		assert!(LINES.iter().map(|l| l.1).sum::<f32>() <= END + 0.1);
	}
}
