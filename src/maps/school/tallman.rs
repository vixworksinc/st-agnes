//! What walks the school: the Hollow Gentleman, up out of the backrooms, by the same rules
//! (`backrooms::gentleman`). There are eight pages on the walls. He's not there until you take
//! the first; then he's out of a wall somewhere and on his rounds, like a guard, drifting to
//! whatever floor you're on, but only knowing of you what he sees and hears (`senses`). After
//! you, he comes slowly while you watch him and much faster when you look away. Now and then he
//! goes through a wall and comes out of another (`portal`), sooner the more pages you have. When he reaches you he has you the way the guard does
//! (`struggle`): he carries a `Guard`, so the grab, the screamer, the chase music, the steps and
//! the dread are all the guard's. In a locker (`hide`) he can't find you at all.
//!
//! Co-op: the pages are everyone's (`Shared::Page`); he is each player's own, as below.

use std::{
	collections::VecDeque,
	f32::consts::{PI, TAU}
};

use bevy::render::mesh::skinning::SkinnedMeshInverseBindposes;

use super::{
	dress::Pinned,
	plan::*,
	portal,
	senses::{Senses, Through, You},
	*
};
use crate::{
	backrooms::gentleman::{self, Above, Gentleman, Model},
	guard::{Guard, Mode, NavGraph},
	player::WorldCamera,
	slender::{
		logic::{self, View, PAGES},
		spawn::{self as paper, Page},
		Slender
	},
	story::{Noise, RoomList, StoryAction}
};

/// Metres per second while you watch him, and while you don't: far quicker than in the
/// backrooms. You walk at 5.4 and sprint at 7.8, so sprinting only just gets you away.
const STALK: f32 = 5.0;
const SPEED: f32 = 7.4;
/// Looking about for you, and standing still before he first moves (seconds).
const WANDER: f32 = 2.1;
/// Going to see what that was, and searching round a place.
const LOOK: f32 = 3.8;
const HURRY: f32 = 2.9;
const FIRST_WAIT: f32 = 1.0;
/// His steps, against his usual, and the walk cycle per metre that keeps his feet planted.
const WIDE: f32 = 1.35;
const STRIDE: f32 = 1.9;
/// He comes out of a wall no nearer to you than this.
const NEAR: f32 = 10.0;
/// Seconds he's gone between one wall and the next, and stepping through one.
const BETWEEN: f32 = 2.5;
const STEP: f32 = 1.5;
/// Out of the world, between walls.
const DEEP: f32 = 60.0;
/// How often the next leg of his rounds is on your floor because you're on it.
const DRIFT: f32 = 0.55;
/// A noise this loud brings him to its floor from anywhere in the school.
const LOUD: f32 = 8.0;

/// Seconds from one time he goes through a wall to the next, by pages taken.
pub fn gap(pages: usize) -> f32 {
	match pages {
		0 => f32::MAX,
		_ if std::env::args().any(|a| a == "--school-test") => 3.0,
		PAGES.. => 20.0,
		n => 64.0 - 5.0 * n as f32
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
	/// Seconds since the first page.
	away:   f32,
	rng:    Option<Rng>,
	warned: bool,
	unseen: bool,
	/// He had hold of you last frame.
	held:   bool,
	/// The waypoint he's making for.
	at:     usize
}

/// A wall for him to come out of, not right by you.
fn way_out(
	cols: &[Aabb],
	rooms: &RoomList,
	nav: &NavGraph,
	you: Vec3,
	rng: &mut Rng
) -> Option<(Vec3, Vec3)> {
	(0..8).find_map(|_| {
		let room = &rooms.0[rng.below(rooms.0.len())].1;
		let seed = rng.below(1 << 30) as u64;
		portal::spot(cols, room, nav, seed).filter(|(p, _)| p.distance(you) > NEAR)
	})
}

/// Somewhere to go next on his rounds: round about somewhere, or somewhere on the floor at
/// this height, or else along the floor he's on and now and then another.
fn next_stop(
	nav: &NavGraph,
	from: Vec3,
	round: Option<Vec3>,
	floor: Option<f32>,
	rng: &mut Rng
) -> usize {
	let here = nav.nearest(from);
	let stairs = rng.chance(0.2);
	let on = |p: Vec3, y: f32| (p.y - y).abs() < 1.0;
	(0..120)
		.map(|_| rng.below(nav.nodes.len()))
		.find(|n| {
			let p = nav.nodes[*n];
			let fits = match (round, floor) {
				(Some(c), _) => on(p, c.y) && p.distance(c) < 13.0 && p.distance(from) > 2.0,
				(None, Some(y)) => on(p, y) && p.distance(from) > 6.0,
				(None, None) => (stairs || on(p, from.y)) && (8.0..45.0).contains(&p.distance(from))
			};
			fits && !nav.path(here, *n).is_empty()
		})
		.unwrap_or_else(|| rng.below(nav.nodes.len()))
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
	mut him: Query<(Entity, &mut Gentleman, &mut Guard, &mut Senses, &mut Transform), With<Above>>,
	(rooms, torch, mut noise): (Res<RoomList>, Option<Res<crate::viewmodel::FlashlightState>>, EventReader<Noise>)
) {
	// (Read from disk while you're still on your way in.)
	let built = model.poll(&mut meshes, &mut mats, &mut images, &mut binds);
	let noises: Vec<Noise> = noise.read().copied().collect();
	let (Some(built), Some(nav), Ok((gt, Projection::Perspective(lens)))) = (built, nav, cam.single()) else {
		return;
	};
	if rooms.0.is_empty() {
		return;
	}
	let dt = time.delta_secs().min(0.05);
	let pages = slender.count();
	let view = view(gt, lens);
	let home = crate::story::inside_building(player.pos);
	let playing = story.outcome == Outcome::Playing && story.intro_done;
	let mind = &mut *mind;
	let rng = mind.rng.get_or_insert_with(|| Rng::new(crate::archives::file_seed() ^ 0x7A11));
	if him.is_empty() {
		if !playing || !home || pages == 0 {
			mind.away = 0.0;
			return;
		}
		// The first page: he's here, out of a wall somewhere, and he stays.
		mind.away += dt;
		if mind.away < 4.0 {
			return;
		}
		mind.away = 0.0;
		let at = nav.nodes[0] - Vec3::Y * DEEP;
		let mut guard = crate::guard::new_guard(at, 0, 0, Rng::new(1));
		guard.gone = true;
		let senses = Senses {
			through: Through::Away(0.0),
			next: gap(pages),
			..default()
		};
		let him = Gentleman {
			wide: WIDE,
			wait: FIRST_WAIT,
			..Gentleman::at(at)
		};
		gentleman::build(&mut commands, &built, him, (Above, guard, senses));
		return;
	}
	for (e, mut g, mut body, mut s, mut tr) in &mut him {
		// All eight, and you're out: it's the police's now.
		if !home && pages >= PAGES {
			commands.entity(e).despawn();
			continue;
		}
		// He has you (or had you): struggle.rs holds him in your face.
		if story.struggle.is_some() || story.tackled && matches!(story.outcome, Outcome::Caught(_)) {
			g.pace = 0.0;
			g.path.clear();
			tr.translation = body.pos;
			let to = player.pos - body.pos;
			let bow = if story.struggle.is_some() { 0.12 } else { 0.0 };
			tr.rotation = Quat::from_rotation_y(to.x.atan2(to.z)) * Quat::from_rotation_x(bow);
			g.pos = body.pos;
			s.face = (-to.x).atan2(-to.z);
			body.mode = Mode::Tackle(0.0);
			body.sees = true;
			mind.held = true;
			continue;
		}
		if mind.held {
			// Thrown off: back on his feet, where he was flung, and he knows where you are.
			mind.held = false;
			body.sunk = 0.0;
			g.pos = Vec3::new(body.pos.x, player.pos.y, body.pos.z);
			tr.translation = g.pos;
			s.hunt(player.pos);
		}
		body.stun = (body.stun - dt).max(0.0);
		g.wait -= dt;
		if !playing {
			body.sees = false;
			continue;
		}
		// In and out of the walls.
		match s.through {
			Through::In(t, foot, n) => {
				let k = ((t - portal::OPEN) / STEP).clamp(0.0, 1.0);
				g.pos = foot + n * (0.8 - 1.7 * k);
				g.pace = if k > 0.0 && k < 1.0 { 1.7 / STEP } else { 0.0 };
				s.face = n.x.atan2(n.z);
				s.through = if k >= 1.0 { Through::Away(0.0) } else { Through::In(t + dt, foot, n) };
				through_wall(&mut g, &mut body, &mut tr, s.face, dt);
				continue;
			}
			Through::Away(t) => {
				s.forget();
				body.gone = true;
				body.sees = false;
				body.mode = Mode::Patrol;
				g.pos.y = -DEEP;
				g.pace = 0.0;
				body.pos = g.pos;
				tr.translation = g.pos;
				s.through = Through::Away(t + dt);
				if t > BETWEEN {
					if let Some((foot, n)) = way_out(&cols.0, &rooms, &nav, player.pos, rng) {
						portal::open(&mut commands, &mut meshes, &mut mats, &mut images, foot, n);
						info!("school: he comes out of a wall at {foot:.1}, {:.0} m off", foot.distance(player.pos));
						s.through = Through::Out(0.0, foot, n);
					}
				}
				continue;
			}
			Through::Out(t, foot, n) => {
				let k = ((t - portal::OPEN) / STEP).clamp(0.0, 1.0);
				g.pos = foot + n * (-0.9 + 1.7 * k);
				g.pace = if k > 0.0 && k < 1.0 { 1.7 / STEP } else { 0.0 };
				s.face = (-n.x).atan2(-n.z);
				body.gone = k <= 0.0;
				s.through = Through::Out(t + dt, foot, n);
				if k >= 1.0 {
					s.through = Through::No;
					s.next = gap(pages) * rng.range(0.8, 1.3);
					s.roam = None;
					g.path.clear();
					g.replan = 0.0;
				}
				through_wall(&mut g, &mut body, &mut tr, s.face, dt);
				continue;
			}
			_ => {}
		}
		body.gone = false;
		let going = g.wait <= 0.0 && body.stun <= 0.0;
		// What he sees and hears. (In a locker, or outside, you're gone.)
		if going {
			let you = (home && player.hide.is_none() && !crate::mods::invisible()).then(|| You {
				pos:       player.pos,
				height:    player.height,
				crouching: player.crouching,
				torch:     torch.as_ref().is_some_and(|t| t.on),
				sprinting: player.sprinting,
				speed:     player.speed
			});
			// (Not your own struggling, nor the hiss of the pipes.)
			let real = noises.iter().filter(|n| !(31.0..=31.5).contains(&n.1));
			let (heard, far): (Vec<Noise>, Vec<Noise>) =
				real.partition(|n| crate::guard::hears(g.pos, n.0, n.1));
			let heard: Vec<Vec3> = heard.iter().map(|n| n.0).collect();
			let was = s.known.is_some();
			s.update(g.pos, you, &heard, &cols.0, rng, dt);
			if let Some(n) = far.iter().find(|n| n.1 >= LOUD && crate::story::inside_building(n.0)) {
				s.rumour(n.0, rng);
			}
			if s.known.is_some() != was || s.check.is_some() && s.roam.is_some() {
				s.roam = None;
				g.path.clear();
				g.replan = 0.0;
			}
		}
		let after = s.known.is_some();
		if after || s.check.is_some() {
			s.through = Through::No;
		}
		let watched = logic::observed(&view, &cols.0, g.pos, 1.0);
		if watched && g.pos.distance(player.pos) < 18.0 {
			if after && !mind.warned {
				mind.warned = true;
				subs.say("...Don't look away from him.", 3.0);
			} else if !after && !mind.unseen && s.meter == 0.0 {
				mind.unseen = true;
				subs.say("He hasn't seen me. Stay low. Stay behind him.", 3.5);
			}
		}
		// With eyes on you: the chase.
		body.sees = going && after && s.sees;
		body.mode = if after { Mode::Chase } else { Mode::Patrol };
		// The tape tears as he gets near.
		let near = logic::static_level(player.pos.distance(g.pos), watched, pages) * 0.3;
		if near > 0.0 {
			glitch.0 = glitch.0.max(near);
		}
		// Time to be somewhere else: to a wall near here.
		if going && !after && s.check.is_none() && s.looking <= 0.0 && s.through == Through::No {
			s.next -= dt;
			if s.next <= 0.0 {
				s.next = 1.0;
				let i = rng.below(rooms.0.len());
				let seed = rng.below(1 << 30) as u64;
				let wall = portal::spot(&cols.0, &rooms.0[i].1, &nav, seed)
					.filter(|(p, _)| (p.y - g.pos.y).abs() < 0.3 && p.distance(g.pos) < 25.0);
				if let Some((foot, n)) = wall {
					s.through = Through::Going(foot, n);
					g.path.clear();
					g.replan = 0.0;
				}
			}
		}
		// Where to.
		let quarry = if let Some(p) = s.known.or(s.check) {
			p
		} else if let Through::Going(foot, n) = s.through {
			foot + n * 0.8
		} else {
			if s.roam.is_none() {
				let round = s.near.map(|n| n.0);
				s.near = s.near.and_then(|(c, n)| (n > 1).then(|| (c, n - 1)));
				// (Loosely after you all the while: the floor, never the room.)
				let drift = (home && rng.chance(DRIFT)).then_some(player.pos.y);
				s.roam = Some(next_stop(&nav, g.pos, round, drift, rng));
				g.path.clear();
				g.replan = 0.0;
			}
			nav.nodes[s.roam.unwrap_or(0)]
		};
		let to = quarry - g.pos;
		let flat = Vec2::new(to.x, to.z);
		let there = flat.length() < 0.5 && to.y.abs() < 1.0;
		// Something's there: he stops, and stares.
		let staring = !after && s.sees;
		s.looking = (s.looking - dt).max(0.0);
		let looking = s.looking > 0.0 && !after;
		let want = match (going, after) {
			(false, _) => 0.0,
			_ if staring || looking => 0.0,
			(_, true) if watched => STALK,
			(_, true) => SPEED,
			_ if s.check.is_some() => LOOK,
			_ if s.near.is_some() => HURRY,
			_ => WANDER
		};
		g.pace += (want - g.pace) * (1.0 - (-dt * 8.0).exp());
		if !going {
			body.pos = g.pos;
			continue;
		}
		let mut face = s.face;
		if staring || after && s.sees {
			let d = player.pos - g.pos;
			face = (-d.x).atan2(-d.z);
		} else if looking {
			// Slowly, one way and then the other.
			face = s.face + (s.looking * 1.6).sin() * 0.5;
		}
		if !staring && !looking {
			let straight = open(&cols.0, g.pos, quarry);
			if straight {
				g.path.clear();
				g.replan = 0.0;
			}
			g.replan -= dt;
			if !straight && g.replan <= 0.0 {
				g.replan = 0.5;
				// On from the waypoint he's making for, so he never dithers between two.
				mind.at = g.path.front().copied().unwrap_or_else(|| nav.nearest(g.pos));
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
			if !(after && s.sees) && Vec2::new(aim.x, aim.z).length() > 0.05 {
				face = (-aim.x).atan2(-aim.z);
			}
			if s.known.is_some() || s.check.is_some() {
				s.arrive(g.pos, there);
			} else if there {
				if let Through::Going(foot, n) = s.through {
					portal::open(&mut commands, &mut meshes, &mut mats, &mut images, foot, n);
					info!("school: he goes into a wall at {foot:.1}");
					s.through = Through::In(0.0, foot, n);
				} else {
					// The end of this leg: he has a look round, some of the time.
					s.roam = None;
					if rng.chance(0.35) {
						s.looking = rng.range(1.5, 3.5);
					}
				}
			}
		}
		// Turning takes him a moment, unless he's after you.
		let rate = if after { 12.0 } else { 3.5 };
		let turn = (face - s.face + PI).rem_euclid(TAU) - PI;
		s.face += turn * (dt * rate).min(1.0);
		stand(&mut g, &mut body, &mut tr, s.face);
		let you = player.pos - g.pos;
		if after && home && player.hide.is_none() && Vec2::new(you.x, you.z).length() < 0.95 && you.y.abs() < 1.2 {
			crate::struggle::tackled(&mut story, "The tall man reached you.");
		}
	}
}

/// Put him where he is, legs and all.
fn stand(
	g: &mut Gentleman,
	body: &mut Guard,
	tr: &mut Transform,
	face: f32
) {
	body.pos = g.pos;
	// (The arrow on the map.)
	body.yaw = face;
	body.look_yaw = face;
	// Legs that far apart bring his hips down.
	let dip = 0.95 * (1.0 - (g.swing() * g.phase.sin()).cos());
	tr.translation = g.pos - Vec3::Y * dip;
	tr.rotation = Quat::from_rotation_y(face + PI);
}

fn through_wall(
	g: &mut Gentleman,
	body: &mut Guard,
	tr: &mut Transform,
	face: f32,
	dt: f32
) {
	g.phase += g.pace * dt * STRIDE;
	body.sees = false;
	body.mode = Mode::Patrol;
	stand(g, body, tr, face);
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
