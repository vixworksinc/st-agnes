//! What walks the school: the Hollow Gentleman, up out of the backrooms, by the same rules
//! (`backrooms::gentleman`). Watched, he comes slowly; look away and he comes much faster.
//! There are eight pages on the walls. He's not there until you take the first, and each one
//! after that brings him back sooner. When he reaches you he has you the way the guard does
//! (`struggle`): he carries a `Guard`, so the grab, the screamer, the chase music, the steps and
//! the dread are all the guard's. In a locker (`hide`) he can't find you at all. With all eight he doesn't leave again: get out.
//!
//! Co-op: the pages are everyone's (`Shared::Page`); he is each player's own, as below.

use std::collections::VecDeque;

use bevy::render::mesh::skinning::SkinnedMeshInverseBindposes;

use super::{dress::Pinned, plan::*, *};
use crate::{
	backrooms::gentleman::{self, Above, Gentleman, Model},
	guard::{Guard, Mode, NavGraph},
	player::WorldCamera,
	slender::{
		logic::{self, View, PAGES},
		spawn::{self as paper, Page},
		Slender
	},
	story::{RoomList, StoryAction}
};

/// Metres per second while you watch him, and while you don't: far quicker than in the
/// backrooms. You walk at 5.4 and sprint at 7.8, so sprinting only just gets you away.
const STALK: f32 = 5.0;
const SPEED: f32 = 7.4;
/// Looking about for you, and standing still before he first moves (seconds).
const WANDER: f32 = 2.3;
const FIRST_WAIT: f32 = 1.0;
/// His steps, against his usual, and the walk cycle per metre that keeps his feet planted.
const WIDE: f32 = 1.35;
const STRIDE: f32 = 1.9;
/// He turns up this far off.
const NEAR: f32 = 12.0;
const FAR: f32 = 30.0;
const LOSE: f32 = 40.0;
/// Seconds he looks about for you once you're in a locker.
const SEARCH: f32 = 12.0;
/// Seconds he stays about, if he can't get to you.
const STAY: f32 = 75.0;

/// Seconds between his visits, by pages taken.
pub fn gap(pages: usize) -> f32 {
	match pages {
		0 => f32::MAX,
		_ if std::env::args().any(|a| a == "--school-test") => 3.0,
		PAGES.. => 2.0,
		n => 34.0 - 4.0 * n as f32
	}
}

/// The eight pages, each on a wall of its own room, the same for everyone in the game.
#[allow(clippy::too_many_arguments)]
pub fn pages(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	cols: Res<Colliders>,
	rooms: Res<RoomList>,
	title: Res<crate::title::Title>,
	net: Res<crate::net::Net>,
	there: Query<(), With<Page>>,
	posters: Query<&Transform, With<Pinned>>
) {
	if !there.is_empty() || title.on || rooms.0.is_empty() || (crate::net::is_client() && !net.ready) {
		return;
	}
	let mut rng = Rng::new(crate::archives::file_seed());
	let mut order: Vec<usize> = (0..rooms.0.len()).collect();
	for i in (1..order.len()).rev() {
		order.swap(i, rng.below(i + 1));
	}
	let mut on = [0usize; FLOORS];
	let mut n = 0;
	let mut up = Vec::new();
	for i in order {
		let (name, room) = &rooms.0[i];
		let floor = ((room.min.y / LEVEL).round() as usize).min(FLOORS - 1);
		if n == PAGES || on[floor] >= 3 {
			continue;
		}
		let spot = (0..24).find_map(|_| {
			let seed = rng.below(1 << 30) as u64;
			paper::room_spot(&cols.0, room, room.min.y, 1.5, seed)
				.filter(|(at, _)| posters.iter().all(|t| t.translation.distance(*at) > 0.75))
		});
		let Some((at, normal)) = spot else { continue };
		info!("school: page {n} in {name} at {at:.1}");
		paper::spawn_page(&mut commands, &mut meshes, &mut mats, &mut images, n, at, normal);
		up.push((n, at, normal));
		on[floor] += 1;
		n += 1;
	}
	super::dead::spawn(&mut commands, &mut meshes, &mut mats, &cols.0, &up, &mut rng);
	if n < PAGES {
		error!("school: only {n} pages found a wall");
	}
}

/// A page someone else took is gone from here too, and counts.
pub fn shared_pages(
	mut events: EventReader<StoryAction>,
	mut slender: ResMut<Slender>,
	mut subs: ResMut<Subtitles>,
	mut pages: Query<(&mut Page, &mut Visibility)>
) {
	for e in events.read() {
		let (StoryAction::Page(i), _) = e.split() else { continue };
		let i = i % PAGES;
		if slender.got[i] {
			continue;
		}
		slender.got[i] = true;
		slender.counter = 8.0;
		for (mut p, mut v) in &mut pages {
			if p.index == i {
				p.taken = true;
				*v = Visibility::Hidden;
			}
		}
		subs.say(&format!("They've found a page. {} of {PAGES}.", slender.count()), 3.0);
	}
}

pub fn view(
	gt: &GlobalTransform,
	p: &PerspectiveProjection
) -> View {
	View {
		eye:     gt.translation(),
		forward: gt.forward().as_vec3(),
		right:   gt.right().as_vec3(),
		up:      gt.up().as_vec3(),
		tan_v:   (p.fov * 0.5).tan(),
		tan_h:   (p.fov * 0.5).tan() * p.aspect_ratio
	}
}

#[derive(Default)]
pub struct Mind {
	/// Seconds since he was last about.
	away:   f32,
	rng:    Option<Rng>,
	warned: bool,
	/// He had hold of you last frame.
	held:   bool,
	/// Seconds you've been hidden from him, and the waypoint he wanders to meanwhile.
	lost:   f32,
	roam:   usize,
	/// The waypoint he's making for.
	at:     usize
}

/// Can he walk straight from one to the other? Knee high, the width of him.
fn open(
	cols: &[Aabb],
	a: Vec3,
	b: Vec3
) -> bool {
	if (a.y - b.y).abs() > 0.5 {
		return false;
	}
	let side = (b - a).normalize_or_zero().cross(Vec3::Y) * 0.3;
	[side, -side]
		.iter()
		.all(|s| !logic::blocked(cols, a + *s + Vec3::Y * 0.55, b + *s + Vec3::Y * 0.55))
}

#[allow(clippy::too_many_arguments)]
pub fn walk(
	mut commands: Commands,
	time: Res<Time>,
	nav: Option<Res<NavGraph>>,
	cols: Res<Colliders>,
	player: Res<Player>,
	slender: Res<Slender>,
	cam: Query<(&GlobalTransform, &Projection), With<WorldCamera>>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut glitch: ResMut<crate::footage::Glitch>,
	(mut meshes, mut mats, mut images, mut binds): (
		ResMut<Assets<Mesh>>,
		ResMut<Assets<StandardMaterial>>,
		ResMut<Assets<Image>>,
		ResMut<Assets<SkinnedMeshInverseBindposes>>
	),
	mut model: Local<Model>,
	mut mind: Local<Mind>,
	mut him: Query<(Entity, &mut Gentleman, &mut Guard, &mut Transform), With<Above>>
) {
	// (Read from disk while you're still on your way in.)
	let built = model.poll(&mut meshes, &mut mats, &mut images, &mut binds);
	let (Some(built), Some(nav), Ok((gt, Projection::Perspective(lens)))) = (built, nav, cam.single()) else {
		return;
	};
	let dt = time.delta_secs().min(0.05);
	let pages = slender.count();
	let view = view(gt, lens);
	let home = crate::story::inside_building(player.pos);
	let playing = story.outcome == Outcome::Playing && story.intro_done && home;
	let mind = &mut *mind;
	if him.is_empty() {
		// (Nor does he turn up while you're in a locker.)
		if !playing || pages == 0 || player.hide.is_some() {
			mind.away = 0.0;
			return;
		}
		mind.away += dt;
		if mind.away < gap(pages) {
			return;
		}
		let rng = mind.rng.get_or_insert_with(|| Rng::new(crate::archives::file_seed() ^ 0x7A11));
		let spot = (0..40).map(|_| rng.below(nav.nodes.len())).find(|n| {
			let p = nav.nodes[*n];
			let d = p.distance(player.pos);
			(NEAR..FAR).contains(&d)
				&& (p.y / LEVEL).fract() < 0.01
				&& (p.y - player.pos.y).abs() < LEVEL * 1.2
				&& !logic::observed(&view, &cols.0, p, 1.0)
		});
		// Nowhere out of sight just now: try again in a moment.
		let Some(n) = spot else {
			mind.away -= 0.5;
			return;
		};
		mind.away = 0.0;
		mind.at = n;
		info!("school: he is here, {:.0} m off", nav.nodes[n].distance(player.pos));
		let guard = crate::guard::new_guard(nav.nodes[n], n, 0, Rng::new(n as u64 + 1));
		gentleman::build(&mut commands, &built, Gentleman { wide: WIDE, wait: FIRST_WAIT, ..Gentleman::at(nav.nodes[n]) }, (Above, guard));
		return;
	}
	for (e, mut g, mut body, mut tr) in &mut him {
		g.age += dt;
		// He has you (or had you): struggle.rs holds him in your face.
		if story.struggle.is_some() || story.tackled && matches!(story.outcome, Outcome::Caught(_)) {
			g.pace = 0.0;
			g.path.clear();
			tr.translation = body.pos;
			let to = player.pos - body.pos;
			let bow = if story.struggle.is_some() { 0.12 } else { 0.0 };
			tr.rotation = Quat::from_rotation_y(to.x.atan2(to.z)) * Quat::from_rotation_x(bow);
			g.pos = body.pos;
			body.mode = Mode::Tackle(0.0);
			body.sees = true;
			mind.held = true;
			continue;
		}
		if mind.held {
			// Thrown off: back on his feet, where he was flung.
			mind.held = false;
			body.sunk = 0.0;
			g.pos = Vec3::new(body.pos.x, player.pos.y, body.pos.z);
			g.age = 0.0;
			tr.translation = g.pos;
		}
		body.stun = (body.stun - dt).max(0.0);
		// In a locker you're gone: he wanders off down the corridors instead.
		let hidden = player.hide.is_some();
		if hidden {
			if mind.lost == 0.0 || g.pos.distance(nav.nodes[mind.roam]) < 1.0 {
				let rng = mind.rng.get_or_insert_with(|| Rng::new(0x10CCE5));
				let floor = (g.pos.y / LEVEL).round() * LEVEL;
				let far = (0..60).map(|_| rng.below(nav.nodes.len())).find(|n| {
					let p = nav.nodes[*n];
					(p.y - floor).abs() < 0.2 && (8.0..40.0).contains(&p.distance(g.pos))
				});
				mind.roam = far.unwrap_or_else(|| rng.below(nav.nodes.len()));
				g.path.clear();
				g.replan = 0.0;
			}
			mind.lost += dt;
		} else if mind.lost > 0.0 {
			mind.lost = 0.0;
			g.path.clear();
			g.replan = 0.0;
		}
		let quarry = if hidden { nav.nodes[mind.roam] } else { player.pos };
		let to = quarry - g.pos;
		let flat = Vec2::new(to.x, to.z);
		let watched = logic::observed(&view, &cols.0, g.pos, 1.0);
		if !home || !watched && (mind.lost > SEARCH || to.length() > LOSE || g.age > STAY && pages < PAGES) {
			commands.entity(e).despawn();
			continue;
		}
		if watched && !hidden && !mind.warned && to.length() < 18.0 {
			mind.warned = true;
			subs.say("...Don't look away from him.", 3.0);
		}
		g.wait -= dt;
		let going = playing && g.wait <= 0.0 && body.stun <= 0.0;
		// Coming, with nothing between you: the chase.
		body.sees = going
			&& !hidden
			&& to.length() < 24.0
			&& !logic::blocked(&cols.0, g.pos + Vec3::Y * 1.8, player.pos + Vec3::Y * 1.4);
		body.mode = if body.sees { Mode::Chase } else { Mode::Patrol };
		body.pos = g.pos;
		let want = match (going, watched) {
			(false, _) => 0.0,
			_ if hidden => WANDER,
			(true, true) => STALK,
			(true, false) => SPEED
		};
		g.pace += (want - g.pace) * (1.0 - (-dt * 8.0).exp());
		// The tape tears as he gets near.
		let near = logic::static_level(player.pos.distance(g.pos), watched, pages) * 0.3;
		if playing && near > 0.0 {
			glitch.0 = glitch.0.max(near);
		}
		if !going {
			continue;
		}
		let straight = open(&cols.0, g.pos, quarry);
		if straight {
			g.path.clear();
			g.replan = 0.0;
		}
		g.replan -= dt;
		if !straight && g.replan <= 0.0 {
			g.replan = 0.5;
			// On from the waypoint he's making for, so he never dithers between two.
			if g.path.is_empty() {
				mind.at = nav.nearest(g.pos);
			} else {
				mind.at = g.path[0];
			}
			let mut path: VecDeque<usize> = nav.path(mind.at, nav.nearest(quarry));
			if path.front() != Some(&mind.at) {
				path.push_front(mind.at);
			}
			g.path = path;
		}
		let aim = match g.path.front() {
			Some(n) => nav.nodes[*n] - g.pos,
			None => Vec3::new(to.x, 0.0, to.z)
		};
		if !g.path.is_empty() && aim.length() < 0.25 {
			g.path.pop_front();
		}
		let step = aim.normalize_or_zero() * (g.pace * dt).min(aim.length());
		g.pos += step;
		g.phase += step.length() * STRIDE;
		body.pos = g.pos;
		// Legs that far apart bring his hips down.
		let dip = 0.95 * (1.0 - (g.swing() * g.phase.sin()).cos());
		tr.translation = g.pos - Vec3::Y * dip;
		let face = if hidden { Vec2::new(aim.x, aim.z) } else { flat };
		if face.length() > 0.05 {
			let want = Quat::from_rotation_y(face.x.atan2(face.y));
			// (The arrow on the map.)
			body.yaw = (-face.x).atan2(-face.y);
			body.look_yaw = body.yaw;
			tr.rotation = if hidden { tr.rotation.slerp(want, 1.0 - (-dt * 6.0).exp()) } else { want };
		}
		if !hidden && flat.length() < 0.95 && to.y.abs() < 1.2 {
			crate::struggle::tackled(&mut story, "The tall man reached you.");
		}
	}
}

/// Once in a very long while the floor isn't there: into the yellow rooms, beside the way
/// out of them, which puts you back where you went through.
pub fn noclip(
	time: Res<Time>,
	player: Res<Player>,
	story: Res<Story>,
	controls: Res<crate::Controls>,
	mut pres: ResMut<crate::backrooms::spawn::Presence>,
	mut rng: Local<Option<Rng>>
) {
	/// Seconds of walking about inside, on average, for it to happen once.
	const EVERY: f32 = 3000.0;
	if pres.fall.is_some()
		|| story.outcome != Outcome::Playing
		|| !story.intro_done
		|| !controls.locked
		|| controls.frozen
		|| Vec2::new(player.vel.x, player.vel.z).length() < 1.0
		|| !crate::story::inside_building(player.pos)
		|| std::env::args().any(|a| a == "--school-test")
	{
		return;
	}
	let rng = rng.get_or_insert_with(|| {
		let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
		Rng::new(now.map(|d| d.as_nanos() as u64).unwrap_or(7))
	});
	if rng.chance(time.delta_secs().min(0.1) / EVERY) {
		through(&mut pres, player.pos);
	}
}

/// Start the trip from `from`.
pub fn through(
	pres: &mut crate::backrooms::spawn::Presence,
	from: Vec3
) {
	use crate::backrooms::{levels::Dest, spawn::Fall};
	info!("school: through the floor at {from:.1}");
	pres.came_from = from;
	pres.goto = Some(Dest::Level(0, 1));
	pres.swap_at = None;
	pres.fall = Some(Fall::Down(0.0));
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn he_waits_for_a_page_and_then_comes_sooner_with_each() {
		assert_eq!(gap(0), f32::MAX);
		for n in 1..=PAGES {
			assert!(gap(n) < gap(n - 1) && gap(n) > 0.0);
		}
	}
}
