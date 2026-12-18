//! The ambush after the last file: he springs out beside the door, then runs your trail.

use super::*;

/// After the last file: the moment you step out of that room, he's there, just
/// outside the door. Then he runs you down along the exact way you go - down
/// the stairs, the shaft, out of the window - until you reach the trees.
#[allow(clippy::too_many_arguments)]
pub(super) fn ambush(
	time: Res<Time>,
	targets: Res<crate::net::Targets>,
	archives: Res<crate::archives::Archives>,
	rooms: Res<crate::story::RoomList>,
	cols: Res<Colliders>,
	mut story: ResMut<Story>,
	mut subs: ResMut<crate::story::Subtitles>,
	mut guards: Query<(&mut Guard, &mut Transform)>,
	mut last: Local<(Vec3, f32)>
) {
	let player = &targets.0[0];
	if story.ambush.is_some() && story.outcome == Outcome::Playing {
		// The others are out of it: only one of them runs you down.
		for (mut g, _) in guards.iter_mut().filter(|(g, _)| g.id != 0 && !g.pinning && g.killing.is_none()) {
			g.gone = true;
			g.sees = false;
			g.mode = Mode::Patrol;
			g.pos = Vec3::new(0.0, -200.0, 0.0);
		}
	}
	let Some((mut g, mut tr)) = guards.iter_mut().find(|(g, _)| g.id == 0) else {
		return;
	};
	let t = time.elapsed_secs();
	if story.outcome != Outcome::Playing {
		if g.ambush && !story.tackled {
			// You made the trees: he stops at the edge, and stares after you.
			g.trail.clear();
		}
		return;
	}
	let here = player.pos + Vec3::Y * 0.5;
	let Some(since) = story.ambush else {
		let Some(room) = story.ambush_room else {
			if archives.all_done() {
				choose_ambush_room(&mut story, &rooms, player, here);
			}
			return;
		};
		let grown = Aabb::new(
			room.min - Vec3::new(0.15, 0.0, 0.15),
			room.max + Vec3::new(0.15, 0.0, 0.15)
		);
		if grown.contains(here) || player.hide.is_some() {
			return;
		}
		let spot = ambush_spot(player, &cols);
		spring(&mut g, &mut tr, player, &mut story, &mut subs, &mut last, t, spot);
		return;
	};
	story.ambush = Some(since + time.delta_secs());
	chase_trail(&mut g, player, &mut story, &mut last, t, since);
}

/// The room you're in as you photograph the last file.
fn choose_ambush_room(
	story: &mut Story,
	rooms: &crate::story::RoomList,
	player: &crate::net::Target,
	here: Vec3
) {
	let vol = |a: &Aabb| (a.max - a.min).element_product();
	let r = rooms
		.0
		.iter()
		.map(|(_, a)| *a)
		.filter(|a| a.contains(here))
		.min_by(|a, b| vol(a).total_cmp(&vol(b)));
	story.ambush_room = Some(r.unwrap_or(Aabb::new(
		player.pos - Vec3::new(3.0, 1.0, 3.0),
		player.pos + Vec3::new(3.0, 3.0, 3.0)
	)));
}

/// Spring it: in the corridor beside the door, on the side away from the
/// way out, close enough to make you jump.
fn ambush_spot(
	player: &crate::net::Target,
	cols: &Colliders
) -> Vec3 {
	let away = if player.pos.x < -13.0 { Vec3::NEG_X } else { Vec3::X };
	let eye = player.pos + Vec3::Y * 1.5;
	let clear = |p: Vec3| {
		let body = Aabb::new(p + Vec3::new(-0.3, 0.15, -0.3), p + Vec3::new(0.3, 2.1, 0.3));
		let to = p + Vec3::Y * 1.4 - eye;
		let d = to.length();
		!cols.0.iter().any(|c| c.intersects(&body))
			&& !cols.0.iter().filter_map(|c| c.ray(eye, to / d)).any(|x| x < d - 0.3)
	};
	[4.0, 3.4, 4.6, 2.8]
		.iter()
		.flat_map(|d| [player.pos + away * *d, player.pos - away * (*d + 0.8)])
		.find(|p| clear(*p))
		.unwrap_or(player.pos + away * 3.5)
}

#[allow(clippy::too_many_arguments)]
fn spring(
	g: &mut Guard,
	tr: &mut Transform,
	player: &crate::net::Target,
	story: &mut Story,
	subs: &mut crate::story::Subtitles,
	last: &mut (Vec3, f32),
	t: f32,
	spot: Vec3
) {
	g.pos = spot;
	let to = player.pos - spot;
	g.yaw = (-to.x).atan2(-to.z);
	g.look_yaw = g.yaw;
	tr.translation = spot;
	tr.rotation = Quat::from_rotation_y(g.yaw);
	g.mode = Mode::Chase;
	g.ambush = true;
	g.light_on = true;
	g.battery = 9999.0;
	g.hunt = 9999.0;
	g.path.clear();
	g.trail.clear();
	g.trail.push_back((player.pos, AMBUSH_RUN));
	*last = (player.pos, t);
	story.ambush = Some(0.0);
	subs.clear();
	subs.say("No. No no no -", 1.6);
	subs.say("RUN.", 1.4);
}

/// Leave a trail for him, and tackle you if he's caught up.
fn chase_trail(
	g: &mut Guard,
	player: &crate::net::Target,
	story: &mut Story,
	last: &mut (Vec3, f32),
	t: f32,
	since: f32
) {
	// Leave a trail for him: every 35 cm, with how fast you covered it.
	let d = player.pos.distance(last.0);
	if d > 0.35 {
		let seg = d / (t - last.1).max(0.01);
		g.trail.push_back((player.pos, seg));
		*last = (player.pos, t);
	}
	// Caught up with you.
	let flat = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z).length();
	if since > 1.1 && flat < 1.15 && (player.pos.y - g.pos.y).abs() < 1.3 && g.stun <= 0.0 && player.free(&story) {
		g.mode = Mode::Tackle(0.0);
		player.tackle(story, "He ran you down before you made it out.");
	}
}
