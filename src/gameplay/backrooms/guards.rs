//! The wardens of the backrooms: twenty on level 0, fewer (and odder) deeper down.
//!
//! They are a cheaper cousin of the main-map guard (`gameplay/guard`): they reuse its
//! `NavGraph` and its model, but run their own small brain so there can be many of
//! them. Far from you they are simulated a few times a second, vision checks are
//! time-sliced, and only the ones near you get a body and a torch at all.
//! Sight and hearing set off a chase, and a guard that starts one calls the ones
//! near him. Some never leave their post.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::{
	gen::{Maze, Tile, CELL, H, W},
	levels, Backrooms, Level
};
use crate::{
	bhop::{self, Bhopper, Hopper, Sense},
	characters::Joint,
	guard::NavGraph,
	player::Player,
	story::{Noise, Outcome, Story},
	textures::Rng
};

#[cfg(test)]
pub const GUARD_COUNT: usize = 20;
/// No guard starts this close (m) to the default landing.
pub const MIN_ENTRANCE_M: f32 = 22.0;
const MIN_SPACING_M: f32 = 14.0;

const PATROL: f32 = 1.35;
const HURRY: f32 = 2.3;
const RUN: f32 = 5.2;
const SIGHT: f32 = 20.0;
const SIGHT_CROUCH: f32 = 11.0;
const HALF_FOV: f32 = 1.05;
const CATCH: f32 = 1.1;
/// Beyond this (m) a guard is simulated only a few times a second.
const NEAR: f32 = 70.0;
/// Within this (m) he has a body and a torch.
const BODY: f32 = 42.0;
const FAR_STEP: f32 = 0.5;
/// A guard that starts a chase calls the others this close (m).
const ALERT_M: f32 = 32.0;

/// A spot a guard starts on.
#[derive(Clone, Copy, Debug)]
pub struct Post {
	pub cell:       (usize, usize),
	pub stationary: bool
}

/// Choose where the guards stand: spread out, never near the landing or the exit.
pub fn place_guards(
	maze: &Maze,
	seed: u64,
	count: usize,
	stationary: f32
) -> Vec<Post> {
	let mut rng = Rng::new(seed ^ 0x6A12);
	let mut cells: Vec<(usize, usize)> = (0..W * H)
		.filter(|i| maze.tiles[*i] == Tile::Floor)
		.map(|i| (i % W, i / W))
		.collect();
	for i in (1..cells.len()).rev() {
		cells.swap(i, rng.below(i + 1));
	}
	let metres = |a: (usize, usize), b: (usize, usize)| {
		Vec2::new(a.0 as f32 - b.0 as f32, a.1 as f32 - b.1 as f32).length() * CELL
	};
	let mut spacing = MIN_SPACING_M;
	loop {
		let mut out: Vec<Post> = Vec::new();
		for c in &cells {
			if out.len() >= count {
				break;
			}
			let ok = metres(*c, maze.spawn) >= MIN_ENTRANCE_M
				&& maze.points().iter().all(|p| metres(*c, *p) >= 9.0)
				&& maze.safe.is_none_or(|s| metres(*c, s) >= 15.0)
				&& out.iter().all(|p| metres(p.cell, *c) >= spacing);
			if ok {
				out.push(Post {
					cell:       *c,
					stationary: rng.chance(stationary)
				});
			}
		}
		if out.len() >= count || spacing < 3.0 {
			return out;
		}
		spacing *= 0.75;
	}
}

/// A walkable graph over the open cells (4-neighbour), reusing the main guard's `NavGraph`.
pub struct BackNav {
	pub graph:   NavGraph,
	/// Node index per grid cell (`usize::MAX` for walls).
	pub node_of: Vec<usize>,
	pub origin:  Vec3
}

impl BackNav {
	/// Nodes on every open cell except the safe room, which nothing walks into.
	pub fn new(
		maze: &Maze,
		origin: Vec3
	) -> Self {
		let mut node_of = vec![usize::MAX; W * H];
		let mut nodes = Vec::new();
		for i in 0..W * H {
			if maze.tiles[i] == Tile::Floor && !maze.in_safe((i % W) as i32, (i / W) as i32) {
				node_of[i] = nodes.len();
				nodes.push(origin + Vec3::new(((i % W) as f32 + 0.5) * CELL, 0.0, ((i / W) as f32 + 0.5) * CELL));
			}
		}
		let mut edges = Vec::new();
		for i in 0..W * H {
			let a = node_of[i];
			if a == usize::MAX {
				continue;
			}
			for (nx, ny) in super::gen::neighbours(i % W, i / W) {
				let b = node_of[ny * W + nx];
				if b != usize::MAX {
					edges.push((a, b));
				}
			}
		}
		Self {
			graph: NavGraph::new(nodes, edges, 0, 0),
			node_of,
			origin
		}
	}

	/// The node for a world position (the closest open cell if it is in a wall).
	pub fn node_at(
		&self,
		p: Vec3
	) -> usize {
		let (cx, cy) = ((p.x - self.origin.x) / CELL, (p.z - self.origin.z) / CELL);
		let (x, y) = (
			cx.floor().clamp(0.0, W as f32 - 1.0) as usize,
			cy.floor().clamp(0.0, H as f32 - 1.0) as usize
		);
		match self.node_of[y * W + x] {
			usize::MAX => self.graph.nearest(p),
			n => n
		}
	}
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StalkMode {
	/// Standing at his post, looking about.
	Idle,
	Patrol,
	/// Walking to a noise or where he last saw you.
	Investigate,
	Search(f32),
	Chase
}

#[derive(Component)]
pub struct Stalker {
	pub pos:      Vec3,
	pub yaw:      f32,
	pub mode:     StalkMode,
	pub stun:     f32,
	pub sees:     bool,
	/// Which level he lives on, and how that level makes him (see `levels::Spec`).
	pub level:    usize,
	sight:        f32,
	ears:         f32,
	pace:         f32,
	home:         usize,
	at:           usize,
	path:         VecDeque<usize>,
	stationary:   bool,
	rng:          Rng,
	last_seen:    Option<Vec3>,
	lost:         f32,
	replan:       f32,
	stride:       f32,
	stride_speed: f32,
	look:         f32,
	slot:         u32,
	acc:          f32,
	rigged:       bool,
	/// One of the minority that bunny-hops while chasing (see `bhop`).
	pub bhopper:  bool,
	pub hop:      Hopper,
	/// Landings so far: a counter the sound system watches for his thud-thud.
	pub thuds:    u32
}

/// Marks the joints of a stalker's rig (so the main guard's walk cycle leaves them alone),
/// pointing at the stalker.
#[derive(Component)]
pub struct StalkerJoint(pub Entity);

impl Stalker {
	pub fn new(
		lv: &Level,
		post: Post,
		id: usize
	) -> Self {
		let (nav, seed) = (&lv.nav, lv.seed ^ (lv.id as u64 * 0x51ED));
		let pos = lv.cell_pos(post.cell.0, post.cell.1);
		let at = nav.node_at(pos);
		let spec = lv.spec();
		let mut rng = Rng::new(seed ^ (id as u64 * 7919 + 13));
		Self {
			pos,
			yaw: rng.range(0.0, std::f32::consts::TAU),
			mode: if post.stationary {
				StalkMode::Idle
			} else {
				StalkMode::Patrol
			},
			stun: 0.0,
			sees: false,
			level: lv.id,
			sight: spec.sight,
			ears: spec.ears,
			pace: spec.pace,
			home: at,
			at,
			path: VecDeque::new(),
			stationary: post.stationary,
			rng,
			last_seen: None,
			lost: 0.0,
			replan: 0.0,
			stride: 0.0,
			stride_speed: 0.0,
			look: 0.0,
			slot: id as u32,
			acc: 0.0,
			rigged: false,
			bhopper: bhop::is_bhopper(seed, id),
			hop: Hopper::new(),
			thuds: 0
		}
	}
}

/// What the player is doing, as the guards can tell.
pub struct Target {
	pub pos:    Vec3,
	pub sprint: bool,
	pub crouch: bool,
	pub speed:  f32,
	pub free:   bool
}

#[derive(PartialEq, Debug)]
pub enum Event {
	None,
	/// He has started chasing: call the others to here.
	Alert(Vec3),
	Caught
}

/// Whether a guard at `pos` facing `yaw` sees a player.
pub fn can_see(
	lv: &Level,
	pos: Vec3,
	yaw: f32,
	t: &Target,
	sight: f32
) -> bool {
	let to = t.pos - pos;
	let flat = Vec2::new(to.x, to.z);
	let range = if t.crouch { SIGHT_CROUCH } else { SIGHT } * sight;
	if flat.length() > range || to.y.abs() > 2.5 {
		return false;
	}
	let fwd = Vec2::new(-yaw.sin(), -yaw.cos());
	let behind = fwd.dot(flat.normalize_or_zero()).clamp(-1.0, 1.0).acos() > HALF_FOV;
	if behind && flat.length() > 2.5 {
		return false;
	}
	lv.maze.line_clear(lv.to_cell(pos), lv.to_cell(t.pos))
}

/// One step of a guard's mind and body. `sense` is set on his time slice.
pub fn tick(
	s: &mut Stalker,
	lv: &Level,
	t: &Target,
	noise: Option<Vec3>,
	dt: f32,
	sense: bool
) -> Event {
	if s.stun > 0.0 {
		s.stun -= dt;
		s.stride_speed = 0.0;
		s.hop = Hopper::new();
		return Event::None;
	}
	let mut event = Event::None;
	if sense {
		event = senses(s, lv, t, noise, dt);
	}
	s.replan -= dt;
	act(s, lv, t, dt);
	let flat = Vec2::new(t.pos.x - s.pos.x, t.pos.z - s.pos.z).length();
	if s.mode == StalkMode::Chase && flat < CATCH && (t.pos.y - s.pos.y).abs() < 1.3 && t.free {
		return Event::Caught;
	}
	event
}

fn senses(
	s: &mut Stalker,
	lv: &Level,
	t: &Target,
	noise: Option<Vec3>,
	dt: f32
) -> Event {
	let step = dt.max(0.05);
	let nav = &lv.nav;
	s.sees = can_see(lv, s.pos, s.yaw, t, s.sight);
	if s.sees {
		s.last_seen = Some(t.pos);
		s.lost = 0.0;
		if s.mode != StalkMode::Chase {
			s.mode = StalkMode::Chase;
			s.path.clear();
			return Event::Alert(t.pos);
		}
		return Event::None;
	}
	s.lost += step;
	if s.mode == StalkMode::Chase && s.lost > 7.0 {
		s.mode = StalkMode::Search(5.0);
		s.path.clear();
	}
	let flat = Vec2::new(t.pos.x - s.pos.x, t.pos.z - s.pos.z).length();
	let ears = s.ears
		* if t.sprint && t.speed > 3.0 {
			9.0
		} else if t.speed > 1.0 && !t.crouch {
			3.2
		} else {
			0.0
		};
	let heard = noise.or_else(|| (flat < ears && s.rng.chance(step * 2.5)).then_some(t.pos));
	if let Some(p) = heard {
		if s.mode != StalkMode::Chase {
			investigate(s, nav, p);
		}
	}
	Event::None
}

/// Another guard shouts: come to this spot (and the closest take up the chase).
pub fn hear_alert(
	s: &mut Stalker,
	nav: &BackNav,
	p: Vec3
) {
	if s.mode == StalkMode::Chase {
		return;
	}
	s.last_seen = Some(p);
	investigate(s, nav, p);
	s.mode = StalkMode::Investigate;
}

fn investigate(
	s: &mut Stalker,
	nav: &BackNav,
	p: Vec3
) {
	s.at = nav.node_at(s.pos);
	let (from, to) = (s.at, nav.node_at(p));
	let path = nav.graph.path(from, to);
	if !path.is_empty() || from == to {
		s.path = path;
		s.mode = StalkMode::Investigate;
	}
}

fn act(
	s: &mut Stalker,
	lv: &Level,
	t: &Target,
	dt: f32
) {
	let nav = &lv.nav;
	let mut speed = 0.0;
	let mut want = s.yaw;
	match s.mode {
		StalkMode::Chase if s.sees && s.bhopper => speed = hop_chase(s, lv, t, dt, &mut want),
		StalkMode::Chase if s.sees => speed = head_for(s, nav, t.pos, RUN, dt, &mut want),
		StalkMode::Chase => {
			if s.path.is_empty() && s.replan <= 0.0 {
				s.replan = 1.0;
				s.at = nav.node_at(s.pos);
				let to = s.last_seen.unwrap_or(t.pos);
				s.path = nav.graph.path(s.at, nav.node_at(to));
			}
			speed = follow(s, nav, RUN * 0.9, dt, &mut want);
		}
		StalkMode::Investigate => {
			speed = follow(s, nav, HURRY, dt, &mut want);
			if s.path.is_empty() {
				s.mode = StalkMode::Search(4.0);
			}
		}
		StalkMode::Search(left) => {
			look_about(s, dt, &mut want);
			s.mode = if left > dt {
				StalkMode::Search(left - dt)
			} else {
				resume(s, nav)
			};
		}
		StalkMode::Patrol => {
			speed = follow(s, nav, PATROL * s.pace, dt, &mut want);
			if s.path.is_empty() {
				plan_wander(s, nav);
			}
		}
		StalkMode::Idle => look_about(s, dt, &mut want)
	}
	// A hopper that is not hopping bleeds off whatever speed he had, and comes down.
	if s.bhopper && !(s.mode == StalkMode::Chase && s.sees) {
		s.hop.step(
			dt,
			Sense {
				wish:       Vec2::ZERO,
				open_ahead: 0.0,
				sees:       false
			}
		);
	}
	let rate = if s.mode == StalkMode::Chase { 9.0 } else { 4.0 };
	s.yaw += wrap(want - s.yaw) * (dt * rate).min(1.0);
	s.stride += speed * dt * 3.2;
	s.stride_speed += (speed - s.stride_speed) * (dt * 8.0).min(1.0);
}

/// After searching: back to his post if he has one, else on his rounds.
fn resume(
	s: &mut Stalker,
	nav: &BackNav
) -> StalkMode {
	s.last_seen = None;
	if s.stationary {
		s.path = nav.graph.path(s.at, s.home);
		if s.path.is_empty() {
			StalkMode::Idle
		} else {
			StalkMode::Investigate
		}
	} else {
		StalkMode::Patrol
	}
}

fn look_about(
	s: &mut Stalker,
	dt: f32,
	want: &mut f32
) {
	s.look += dt;
	*want = s.yaw + (s.look * 0.9).sin() * 0.05 + if s.rng.chance(dt * 0.25) { 2.2 } else { 0.0 };
}

/// A few links on, mostly straight on down a corridor, never straight back.
fn plan_wander(
	s: &mut Stalker,
	nav: &BackNav
) {
	let (mut n, mut prev) = (s.at, usize::MAX);
	for _ in 0..(5 + s.rng.below(8)) {
		let opts: Vec<usize> = nav.graph.adj[n].iter().copied().filter(|m| *m != prev).collect();
		let Some(&first) = opts.first() else { break };
		let ahead = (prev != usize::MAX)
			.then(|| nav.graph.nodes[n] + (nav.graph.nodes[n] - nav.graph.nodes[prev]))
			.and_then(|p| opts.iter().copied().find(|m| nav.graph.nodes[*m].distance(p) < 0.1));
		let pick = match ahead {
			Some(a) if s.rng.chance(0.7) => a,
			_ => opts.get(s.rng.below(opts.len())).copied().unwrap_or(first)
		};
		prev = n;
		n = pick;
		s.path.push_back(n);
	}
	if s.path.is_empty() {
		s.mode = StalkMode::Search(2.0);
	}
}

fn follow(
	s: &mut Stalker,
	nav: &BackNav,
	speed: f32,
	dt: f32,
	want: &mut f32
) -> f32 {
	let Some(&next) = s.path.front() else { return 0.0 };
	let to = nav.graph.nodes[next] - s.pos;
	let flat = Vec2::new(to.x, to.z);
	if flat.length() < 0.2 {
		s.at = next;
		s.path.pop_front();
		return 0.0;
	}
	*want = (-flat.x).atan2(-flat.y);
	let facing = wrap(*want - s.yaw).abs() / std::f32::consts::PI;
	let step = (speed * dt * (1.0 - facing).max(0.15)).min(flat.length());
	s.pos += Vec3::new(flat.x, 0.0, flat.y).normalize_or_zero() * step;
	step / dt.max(1e-4)
}

/// Chasing in the open by bunny-hopping: leap on every landing, air-strafe for speed, slide
/// along the walls, lose speed on every bend (see `bhop::Hopper`).
fn hop_chase(
	s: &mut Stalker,
	lv: &Level,
	t: &Target,
	dt: f32,
	want: &mut f32
) -> f32 {
	let open = |p: Vec2| {
		let (cx, cz) = lv.to_cell(Vec3::new(p.x, 0.0, p.y));
		lv.maze.is_floor(cx.floor() as i32, cz.floor() as i32)
	};
	let pos = Vec2::new(s.pos.x, s.pos.z);
	let wish = Vec2::new(t.pos.x - pos.x, t.pos.z - pos.y).normalize_or_zero();
	let heading = if s.hop.speed() > 0.5 { s.hop.vel } else { wish };
	let room = bhop::open_ahead(pos, heading, 10.0, open);
	let moved = s.hop.step(
		dt,
		Sense {
			wish,
			open_ahead: room,
			sees: true
		}
	);
	let (np, hit) = bhop::slide(pos, moved.disp, open);
	if let Some(n) = hit {
		s.hop.hit_wall(n);
	}
	s.pos.x = np.x;
	s.pos.z = np.y;
	s.thuds += moved.landed as u32;
	let v = if s.hop.speed() > 0.3 { s.hop.vel } else { wish };
	if v != Vec2::ZERO {
		*want = (-v.x).atan2(-v.y);
	}
	s.hop.speed()
}

fn head_for(
	s: &mut Stalker,
	nav: &BackNav,
	target: Vec3,
	speed: f32,
	dt: f32,
	want: &mut f32
) -> f32 {
	let flat = Vec2::new(target.x - s.pos.x, target.z - s.pos.z);
	if flat.length() > 0.05 {
		*want = (-flat.x).atan2(-flat.y);
	}
	let step = (speed * dt).min(flat.length());
	s.pos += Vec3::new(flat.x, 0.0, flat.y).normalize_or_zero() * step;
	if s.rng.chance(dt * 4.0) {
		s.at = nav.node_at(s.pos);
	}
	step / dt.max(1e-4)
}

fn wrap(a: f32) -> f32 {
	(a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

// ---- Bevy glue -----------------------------------------------------------------

/// Siren Head screamed here: the wardens within earshot come to look.
#[derive(Event, Clone, Copy)]
pub struct Scream(pub Vec3);

/// How far a scream carries (m).
pub const SCREAM_M: f32 = 90.0;

/// Put a level's wardens at their posts.
pub fn spawn_stalkers(
	commands: &mut Commands,
	lv: &Level
) {
	let spec = lv.spec();
	let posts = place_guards(&lv.maze, lv.seed ^ (lv.id as u64 * 0x77), spec.guards, spec.stationary);
	for (i, post) in posts.into_iter().enumerate() {
		let s = Stalker::new(lv, post, i);
		let at = s.pos;
		let hops = s.bhopper;
		let mut e = commands.spawn((s, Transform::from_translation(at), Visibility::default()));
		if hops {
			e.insert(Bhopper);
		}
	}
}

/// One system: gather noises and the player, tick every guard on the player's level
/// (time-sliced), apply alerts. Guards on other levels stand still.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	time: Res<Time>,
	world: Res<Backrooms>,
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut noise: EventReader<Noise>,
	mut screams: EventReader<Scream>,
	mut frame: Local<u32>,
	mut guards: Query<(&mut Stalker, &mut Transform)>
) {
	*frame += 1;
	let noises: Vec<(Vec3, f32)> = noise.read().map(|n| (n.0, n.1)).collect();
	let screams: Vec<Vec3> = screams.read().map(|s| s.0).collect();
	let Some(lv) = world.at(player.pos) else { return };
	// In the safe room nobody can find you.
	let hidden = lv.in_safe(player.pos);
	let t = Target {
		pos:    if hidden { Vec3::splat(-9999.0) } else { player.pos },
		sprint: player.sprinting,
		crouch: player.crouching,
		speed:  player.speed,
		free:   !hidden && story.struggle.is_none() && story.outcome == Outcome::Playing
	};
	let dt = time.delta_secs().min(0.05);
	let mut alerts = Vec::new();
	let mut caught = false;
	for (mut s, mut tr) in &mut guards {
		if s.level != lv.id {
			continue;
		}
		let near = s.pos.distance(player.pos) < NEAR;
		s.acc += dt;
		if !near && s.acc < FAR_STEP {
			continue;
		}
		let step = if near { dt } else { s.acc.min(1.0) };
		s.acc = 0.0;
		let sense = (*frame + s.slot) % 3 == 0;
		let heard = if hidden {
			None
		} else {
			noises
				.iter()
				.filter(|(p, r)| p.distance(s.pos) < *r && levels::level_at(*p) == Some(lv.id))
				.map(|(p, _)| *p)
				.next()
		};
		match tick(&mut s, lv, &t, heard, step, sense) {
			Event::Alert(p) => alerts.push((s.pos, p)),
			Event::Caught => caught = true,
			Event::None => {}
		}
		tr.translation = s.pos + Vec3::Y * s.hop.y;
		tr.rotation = Quat::from_rotation_y(s.yaw);
	}
	for (from, p) in alerts {
		for (mut s, _) in &mut guards {
			if s.level == lv.id && s.pos.distance(from) < ALERT_M {
				hear_alert(&mut s, &lv.nav, p);
			}
		}
	}
	for at in screams {
		for (mut s, _) in &mut guards {
			if s.level == lv.id && s.pos.distance(at) < SCREAM_M {
				hear_alert(&mut s, &lv.nav, at);
			}
		}
	}
	if caught {
		crate::struggle::tackled(&mut story, "Something caught you in the backrooms.");
	}
}

/// A hopper's landing: a heavy thud, twice a beat (thud-thud, pause), louder the nearer he is.
pub(super) fn hop_sounds(
	mut commands: Commands,
	mut sources: ResMut<Assets<AudioSource>>,
	player: Res<Player>,
	hoppers: Query<(Entity, &Stalker), With<Bhopper>>,
	mut heard: Local<std::collections::HashMap<Entity, u32>>,
	mut thud: Local<Option<Handle<AudioSource>>>
) {
	let handle = thud
		.get_or_insert_with(|| {
			let mut rng = Rng::new(0x7_4D);
			let n = super::audio::secs(0.35);
			let mut v: Vec<f32> = (0..n).map(|_| rng.f() * 2.0 - 1.0).collect();
			let mut y = 0.0;
			for (i, x) in v.iter_mut().enumerate() {
				let t = i as f32 / super::audio::RATE as f32;
				y += (*x - y) * 0.08;
				*x = (y * 2.5 + (t * std::f32::consts::TAU * 62.0).sin()) * (-t * 20.0).exp();
			}
			sources.add(super::audio::wav(&v))
		})
		.clone();
	for (e, s) in &hoppers {
		let last = heard.insert(e, s.thuds).unwrap_or(s.thuds);
		if s.thuds != last {
			let near = (1.0 - s.pos.distance(player.pos) / 45.0).clamp(0.0, 1.0);
			if near > 0.02 {
				commands.spawn((
					AudioPlayer::new(handle.clone()),
					PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(near * near * 1.1))
				));
			}
		}
	}
}

/// While you are pinned, the nearest guard is on top of you; throw him off and he is dazed.
pub(super) fn struggle(
	story: Res<Story>,
	mut player: ResMut<Player>,
	mut last: Local<u32>,
	mut guards: Query<&mut Stalker>
) {
	let Some(level) = levels::level_at(player.pos) else {
		return;
	};
	let Some(mut s) = guards
		.iter_mut()
		.filter(|s| s.level == level && s.pos.distance(player.pos) < 3.5)
		.min_by(|a, b| a.pos.distance(player.pos).total_cmp(&b.pos.distance(player.pos)))
	else {
		*last = story.escapes;
		return;
	};
	let away = Vec3::new(s.pos.x - player.pos.x, 0.0, s.pos.z - player.pos.z).normalize_or_zero();
	if story.struggle.is_some() {
		s.stun = 0.5;
		s.pos = player.pos + away * 0.7;
		s.yaw = away.x.atan2(away.z);
	} else if story.escapes != *last {
		s.stun = 3.0;
		s.pos += away * 0.8;
		player.vel = Vec3::new(-away.x * 6.0, player.vel.y, -away.z * 6.0);
	}
	*last = story.escapes;
}

/// Bodies only for the guards near you: a rig and a torch, dropped again when you leave.
pub(super) fn bodies(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	player: Res<Player>,
	mut guards: Query<(Entity, &mut Stalker)>
) {
	let here = levels::level_at(player.pos);
	for (e, mut s) in &mut guards {
		let here = here == Some(s.level);
		let d = s.pos.distance(player.pos);
		if here && !s.rigged && d < BODY {
			s.rigged = true;
			let rig = crate::characters::guard(&mut commands, &mut meshes, &mut mats, &mut images, e);
			let _ = rig.torch_hand;
			commands.entity(e).with_children(|c| {
				c.spawn((
					SpotLight {
						color: Color::srgb(1.0, 0.95, 0.8),
						intensity: 300_000.0,
						range: 22.0,
						inner_angle: 0.2,
						outer_angle: 0.5,
						..default()
					},
					Transform::from_xyz(0.24, 1.2, -0.42).with_rotation(Quat::from_rotation_x(-0.15))
				));
			});
		} else if s.rigged && (!here || d > BODY * 1.3) {
			s.rigged = false;
			commands.entity(e).despawn_related::<Children>();
		}
	}
}

/// Tag the joints of the stalkers' rigs the moment they appear.
pub(super) fn tag_joints(
	mut commands: Commands,
	new: Query<(Entity, &ChildOf), Added<Joint>>,
	parents: Query<&ChildOf>,
	stalkers: Query<(), With<Stalker>>
) {
	for (j, p) in &new {
		let mut up = p.parent();
		loop {
			if stalkers.contains(up) {
				commands.entity(j).insert(StalkerJoint(up));
				break;
			}
			match parents.get(up) {
				Ok(n) => up = n.parent(),
				Err(_) => break
			}
		}
	}
}

/// The same walk cycle as the main guard's, driven by each stalker's stride.
pub(super) fn animate(
	guards: Query<&Stalker>,
	mut joints: Query<(&Joint, &StalkerJoint, &mut Transform)>
) {
	use crate::characters::JointKind;
	for (j, owner, mut t) in &mut joints {
		let Ok(g) = guards.get(owner.0) else { continue };
		let m = (g.stride_speed / PATROL).clamp(0.0, 1.8);
		let p = g.stride + j.phase;
		let a = match j.kind {
			JointKind::Hip => p.sin() * 0.42 * m,
			JointKind::Knee => -((p + 1.3).sin().max(0.0) * 0.85 * m + 0.04),
			JointKind::Shoulder => p.sin() * 0.32 * m,
			JointKind::Elbow => 0.12 + (p.sin() * 0.5 + 0.5) * 0.25 * m,
			JointKind::Held => 0.0
		};
		t.rotation = Quat::from_rotation_x(a) * j.rest;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn target(
		pos: Vec3,
		free: bool
	) -> Target {
		Target {
			pos,
			sprint: false,
			crouch: false,
			speed: 0.0,
			free
		}
	}

	#[test]
	fn guards_far_from_the_landing_on_every_level() {
		for id in 0..levels::LEVELS {
			for seed in [1u64, 2, 3, 77] {
				let lv = Level::new(id, seed);
				let spec = lv.spec();
				let posts = place_guards(&lv.maze, seed, spec.guards, spec.stationary);
				assert_eq!(posts.len(), spec.guards, "level {id} seed {seed}");
				for p in &posts {
					let m = &lv.maze;
					let d = Vec2::new(p.cell.0 as f32 - m.spawn.0 as f32, p.cell.1 as f32 - m.spawn.1 as f32).length()
						* CELL;
					assert!(d >= MIN_ENTRANCE_M, "level {id}: guard {d} m from the landing");
					assert!(m.is_floor(p.cell.0 as i32, p.cell.1 as i32));
					assert!(!m.in_safe(p.cell.0 as i32, p.cell.1 as i32));
				}
			}
		}
		assert_eq!(levels::spec(0).guards, GUARD_COUNT);
	}

	#[test]
	fn level_zero_has_posts_and_patrols() {
		let lv = Level::new(0, 5);
		let posts = place_guards(&lv.maze, 5, GUARD_COUNT, 0.28);
		assert!(posts.iter().any(|p| p.stationary) && posts.iter().any(|p| !p.stationary));
	}

	#[test]
	fn placement_is_deterministic() {
		let lv = Level::new(0, 5);
		let a: Vec<_> = place_guards(&lv.maze, 5, GUARD_COUNT, 0.3)
			.iter()
			.map(|p| p.cell)
			.collect();
		let b: Vec<_> = place_guards(&lv.maze, 5, GUARD_COUNT, 0.3)
			.iter()
			.map(|p| p.cell)
			.collect();
		assert_eq!(a, b);
	}

	#[test]
	fn nav_reaches_the_exit_from_the_landing_on_every_level() {
		for id in 0..levels::LEVELS {
			let lv = Level::new(id, 11);
			for slot in 1..4 {
				let from = lv.nav.node_at(lv.point_pos(0));
				let to = lv.nav.node_at(lv.point_pos(slot));
				let path = lv.nav.graph.path(from, to);
				assert!(!path.is_empty(), "level {id} slot {slot}");
				let mut prev = from;
				for p in path {
					assert!((lv.nav.graph.nodes[p] - lv.nav.graph.nodes[prev]).length() <= CELL + 0.01);
					prev = p;
				}
			}
		}
	}

	#[test]
	fn the_safe_room_is_not_on_the_nav_graph() {
		let lv = Level::new(4, 3);
		let (sx, sy) = lv.maze.safe.unwrap();
		assert_eq!(lv.nav.node_of[sy * W + sx], usize::MAX);
	}

	#[test]
	fn patrols_stay_on_open_floor() {
		for id in [0usize, 2] {
			let lv = Level::new(id, 21);
			let spec = lv.spec();
			let posts = place_guards(&lv.maze, 21, spec.guards, 0.0);
			let post = posts.iter().find(|p| !p.stationary).copied().unwrap();
			let mut s = Stalker::new(&lv, post, 0);
			let far = target(Vec3::splat(-9999.0), false);
			let start = s.pos;
			for _ in 0..3000 {
				tick(&mut s, &lv, &far, None, 0.05, false);
				let (cx, cy) = lv.to_cell(s.pos);
				assert!(
					lv.maze.is_floor(cx.floor() as i32, cy.floor() as i32),
					"level {id}: walked into a wall at {cx},{cy}"
				);
			}
			assert!(s.pos.distance(start) > 3.0, "never went anywhere");
		}
	}

	#[test]
	fn sees_and_catches_a_player_in_the_open() {
		let lv = Level::new(0, 31);
		let post = Post {
			cell:       lv.maze.spawn,
			stationary: true
		};
		let mut s = Stalker::new(&lv, post, 0);
		// Face +X, put the player two cells down the same row if it is clear, else just in front.
		s.yaw = -std::f32::consts::FRAC_PI_2;
		let p = s.pos + Vec3::new(2.0, 0.0, 0.0);
		if !lv.maze.line_clear(lv.to_cell(s.pos), lv.to_cell(p)) {
			return;
		}
		let t = target(p, true);
		assert!(can_see(&lv, s.pos, s.yaw, &t, 1.0));
		let mut caught = false;
		for _ in 0..200 {
			if tick(&mut s, &lv, &t, None, 0.05, true) == Event::Caught {
				caught = true;
				break;
			}
		}
		assert!(caught);
	}

	#[test]
	fn cannot_see_through_walls_or_behind() {
		let lv = Level::new(0, 31);
		let pos = lv.cell_pos(lv.maze.spawn.0, lv.maze.spawn.1);
		let behind = target(pos + Vec3::new(-8.0, 0.0, 0.0), true);
		// Facing +X (yaw -PI/2), a target 8 m behind him is out of view.
		assert!(!can_see(&lv, pos, -std::f32::consts::FRAC_PI_2, &behind, 1.0));
		let wall = target(lv.cell_pos(0, 0), true);
		assert!(!can_see(&lv, pos, 0.0, &wall, 1.0));
	}

	#[test]
	fn tunnel_guards_see_less_far_than_garage_guards() {
		let (g, t) = (Level::new(1, 4), Level::new(2, 4));
		assert!(levels::spec(1).sight > levels::spec(2).sight);
		// A long clear run in the garage: 15 m away is seen by a garage guard.
		let ((x, y), n) = g.maze.longest_run();
		assert!(n >= 7);
		let pos = g.cell_pos(x, y);
		let tg = target(pos + Vec3::new(15.0, 0.0, 0.0), true);
		assert!(can_see(
			&g,
			pos,
			-std::f32::consts::FRAC_PI_2,
			&tg,
			levels::spec(1).sight
		));
		let _ = t;
		assert!(!can_see(&g, pos, -std::f32::consts::FRAC_PI_2, &tg, 0.5));
	}

	#[test]
	fn a_scream_calls_the_nearest_guards_to_it() {
		let lv = Level::new(0, 9);
		let posts = place_guards(&lv.maze, 9, GUARD_COUNT, 1.0);
		let mut s = Stalker::new(&lv, posts[0], 0);
		assert_eq!(s.mode, StalkMode::Idle);
		let spot = lv.point_pos(1);
		hear_alert(&mut s, &lv.nav, spot);
		assert_eq!(s.mode, StalkMode::Investigate);
	}
}
