//! Siren Head's mind: a listening monster. Pure logic over a `Level` (no ECS), tested.
//!
//! It is nearly blind (a few metres, straight ahead) and hears well. Roaming, it walks
//! long slow legs between stops where it stands and listens; when you are silent and
//! still it stays a statue with its head cocked. Noise (footsteps, the game's `Noise`
//! events) makes it scream, which calls the wardens, then stalk to where it heard you.
//! It is slower than you walk, and it gives up if it hears nothing for a while.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::super::{
	gen::{Maze, CELL, H, W},
	Level
};
use crate::{
	characters::{frame_for, step_of, stride_rate},
	textures::Rng
};

/// Roaming and stalking speeds (m/s). Walking is 5.4 m/s, so it never catches a mover.
pub const WALK: f32 = 1.6;
pub const STALK: f32 = 3.4;
/// Within this (m) of you, stalking, it has you.
pub const CATCH: f32 = 2.6;
/// It sees this far (m), and only inside this half-angle straight ahead.
pub const SIGHT: f32 = 7.0;
pub const SIGHT_HALF_FOV: f32 = 0.7;
/// Hears you walking this far (m); sprinting; creeping.
pub const EARS_WALK: f32 = 18.0;
pub const EARS_SPRINT: f32 = 38.0;
pub const EARS_CREEP: f32 = 4.0;
/// Seconds between screams, and the longest it chases without hearing anything.
pub const SCREAM_EVERY: f32 = 28.0;
pub const GIVE_UP: f32 = 12.0;
/// Seconds between faint tells (distant wails) while roaming.
const WAIL_EVERY: (f32, f32) = (30.0, 65.0);
/// Never closer than this (m) to where the player arrives.
pub const KEEP_CLEAR_M: f32 = 30.0;
/// Turn rate (rad/s): it swings round slowly.
const TURN: f32 = 1.3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
	Roam,
	/// Standing still, head cocked.
	Listen,
	Scream,
	Hunt,
	Search
}

/// What it can tell about the player this frame.
pub struct Senses {
	pub player: Vec3,
	pub speed:  f32,
	pub sprint: bool,
	pub crouch: bool,
	/// Could be caught (not already pinned, the run still going).
	pub free:   bool,
	/// In the safe room: nothing can find you.
	pub hidden: bool,
	/// The loudest `Noise` event this frame: where and how far it carries.
	pub noise:  Option<(Vec3, f32)>
}

#[derive(PartialEq, Debug)]
pub enum Out {
	None,
	/// It screamed, from here.
	Scream(Vec3),
	/// A faint wail from afar.
	Wail,
	/// It has started to listen to you: the hint "it is listening".
	Tell,
	Caught
}

#[derive(Component)]
pub struct Siren {
	pub pos:         Vec3,
	pub yaw:         f32,
	pub mode:        Mode,
	pub level:       usize,
	/// Seconds left in this mode.
	pub timer:       f32,
	/// 0..1: how far the head is cocked (eases toward the goal).
	pub listen:      f32,
	/// Walk-cycle phase and the speed it is walking at (m/s).
	pub stride:      f32,
	pub speed:       f32,
	/// Step length of this body (it is folded under low ceilings).
	pub step:        f32,
	pub stoop:       f32,
	/// Held still (the screenshot test).
	pub frozen:      bool,
	/// Seconds since it last heard anything.
	pub since_heard: f32,
	target:          Option<Vec3>,
	path:            VecDeque<usize>,
	at:              usize,
	scream_cd:       f32,
	tell_cd:         f32,
	wail_cd:         f32,
	replan:          f32,
	rng:             Rng
}

fn wrap(a: f32) -> f32 {
	(a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// A floor cell at least 30 m from every marked point (and the safe room), by seed.
pub fn place_siren(
	maze: &Maze,
	seed: u64,
	level: usize
) -> (usize, usize) {
	let mut rng = Rng::new(seed ^ 0x5173 ^ (level as u64 * 0x9E37));
	let metres = |a: (usize, usize), b: (usize, usize)| {
		Vec2::new(a.0 as f32 - b.0 as f32, a.1 as f32 - b.1 as f32).length() * CELL
	};
	let cells: Vec<(usize, usize)> = (0..W * H)
		.map(|i| (i % W, i / W))
		.filter(|c| maze.is_floor(c.0 as i32, c.1 as i32))
		.collect();
	let clearance = |c: (usize, usize)| {
		maze.points()
			.iter()
			.map(|p| metres(c, *p))
			.chain(maze.safe.map(|s| metres(c, s) * 2.0))
			.fold(f32::MAX, f32::min)
	};
	for _ in 0..600 {
		let c = cells[rng.below(cells.len())];
		if clearance(c) >= KEEP_CLEAR_M {
			return c;
		}
	}
	cells
		.iter()
		.copied()
		.max_by(|a, b| clearance(*a).total_cmp(&clearance(*b)))
		.unwrap_or(maze.spawn)
}

impl Siren {
	pub fn new(
		lv: &Level,
		cell: (usize, usize)
	) -> Self {
		let pos = lv.cell_pos(cell.0, cell.1);
		let frame = frame_for(lv.ceil());
		let mut rng = Rng::new(lv.seed ^ 0x51_4E ^ lv.id as u64);
		Siren {
			pos,
			yaw: rng.range(0.0, std::f32::consts::TAU),
			mode: Mode::Listen,
			level: lv.id,
			timer: rng.range(2.0, 5.0),
			listen: 0.0,
			stride: 0.0,
			speed: 0.0,
			step: step_of(&frame).0,
			stoop: frame.stoop,
			frozen: false,
			since_heard: 99.0,
			target: None,
			path: VecDeque::new(),
			at: lv.nav.node_at(pos),
			scream_cd: 0.0,
			tell_cd: 0.0,
			wail_cd: rng.range(WAIL_EVERY.0, WAIL_EVERY.1) * 0.4,
			replan: 0.0,
			rng
		}
	}

	/// Where the head is cocked: 1 while it listens or stands screaming.
	fn listening(&self) -> bool {
		matches!(self.mode, Mode::Listen | Mode::Search | Mode::Scream)
	}

	/// Move out of the way of someone arriving at `from`: at least `min` m from it.
	pub fn keep_clear(
		&mut self,
		lv: &Level,
		from: Vec3,
		min: f32
	) {
		if Vec2::new(self.pos.x - from.x, self.pos.z - from.z).length() >= min {
			return;
		}
		let far: Vec<usize> = (0..lv.nav.graph.nodes.len())
			.filter(|i| {
				let n = lv.nav.graph.nodes[*i];
				Vec2::new(n.x - from.x, n.z - from.z).length() >= min * 1.3
			})
			.collect();
		if far.is_empty() {
			return;
		}
		let n = far[self.rng.below(far.len())];
		self.pos = lv.nav.graph.nodes[n];
		self.at = n;
		self.path.clear();
		self.target = None;
		self.mode = Mode::Listen;
		self.timer = 4.0;
	}

	/// What it hears of the player this instant: where it thinks the noise came from.
	pub fn hear(
		&mut self,
		lv: &Level,
		s: &Senses
	) -> Option<Vec3> {
		if s.hidden {
			return None;
		}
		if let Some((p, r)) = s.noise {
			if Vec2::new(p.x - self.pos.x, p.z - self.pos.z).length() < (r * 1.6).min(90.0) {
				return Some(p);
			}
		}
		let flat = Vec2::new(s.player.x - self.pos.x, s.player.z - self.pos.z);
		let d = flat.length();
		if (s.player.y - self.pos.y).abs() < 4.0 {
			let range = if s.sprint && s.speed > 3.0 {
				EARS_SPRINT
			} else if s.crouch && s.speed > 0.5 {
				EARS_CREEP
			} else if s.speed > 1.0 && !s.crouch {
				EARS_WALK
			} else {
				0.0
			};
			if d < range {
				// Hearing is fuzzy: it is a few metres out.
				let off = Vec3::new(self.rng.range(-3.0, 3.0), 0.0, self.rng.range(-3.0, 3.0));
				return Some(s.player + off);
			}
			// Nearly blind: straight ahead, close, and nothing in the way.
			let fwd = Vec2::new(-self.yaw.sin(), -self.yaw.cos());
			if d < SIGHT
				&& fwd.dot(flat / d.max(1e-3)).clamp(-1.0, 1.0).acos() < SIGHT_HALF_FOV
				&& lv.maze.line_clear(lv.to_cell(self.pos), lv.to_cell(s.player))
			{
				return Some(s.player);
			}
		}
		None
	}

	fn hear_it(
		&mut self,
		lv: &Level,
		at: Vec3
	) -> Out {
		self.target = Some(at);
		self.since_heard = 0.0;
		if self.mode == Mode::Hunt {
			if self.replan <= 0.0 {
				self.plan_to(lv, at);
			}
			return Out::None;
		}
		if self.scream_cd <= 0.0 && self.mode != Mode::Scream {
			self.mode = Mode::Scream;
			self.timer = 3.4;
			self.scream_cd = SCREAM_EVERY;
			self.path.clear();
			return Out::Scream(self.pos);
		}
		if self.mode != Mode::Scream {
			self.mode = Mode::Hunt;
			self.plan_to(lv, at);
		}
		Out::None
	}

	fn plan_to(
		&mut self,
		lv: &Level,
		p: Vec3
	) {
		self.at = lv.nav.node_at(self.pos);
		self.path = lv.nav.graph.path(self.at, lv.nav.node_at(p));
		self.replan = 1.0;
	}

	/// Walk the path; returns the speed actually walked.
	fn follow(
		&mut self,
		lv: &Level,
		speed: f32,
		dt: f32
	) -> f32 {
		let Some(&next) = self.path.front() else { return 0.0 };
		let to = lv.nav.graph.nodes[next] - self.pos;
		let flat = Vec2::new(to.x, to.z);
		if flat.length() < 0.3 {
			self.at = next;
			self.path.pop_front();
			return 0.0;
		}
		let want = (-flat.x).atan2(-flat.y);
		let diff = wrap(want - self.yaw);
		self.yaw += diff.clamp(-TURN * dt, TURN * dt);
		// Walks only roughly toward where it faces: a long slow turn at every corner.
		let facing = (1.0 - diff.abs() / std::f32::consts::PI).max(0.0).powi(2);
		let step = (speed * dt * facing).min(flat.length());
		self.pos += Vec3::new(flat.x, 0.0, flat.y).normalize_or_zero() * step;
		step / dt.max(1e-4)
	}

	fn pick_destination(
		&mut self,
		lv: &Level
	) {
		self.at = lv.nav.node_at(self.pos);
		for _ in 0..6 {
			let n = self.rng.below(lv.nav.graph.nodes.len());
			let to = lv.nav.graph.nodes[n];
			if Vec2::new(to.x - self.pos.x, to.z - self.pos.z).length() < 24.0 {
				continue;
			}
			let path = lv.nav.graph.path(self.at, n);
			if !path.is_empty() {
				self.path = path;
				return;
			}
		}
		self.mode = Mode::Listen;
		self.timer = 3.0;
	}

	pub fn tick(
		&mut self,
		lv: &Level,
		s: &Senses,
		dt: f32
	) -> Out {
		self.scream_cd -= dt;
		self.tell_cd -= dt;
		self.replan -= dt;
		self.since_heard += dt;
		if self.frozen {
			return Out::None;
		}
		let mut out = Out::None;
		if let Some(at) = self.hear(lv, s) {
			out = self.hear_it(lv, at);
		}
		let mut want = 0.0;
		match self.mode {
			Mode::Roam => {
				if self.path.is_empty() {
					self.pick_destination(lv);
				}
				want = self.follow(lv, WALK, dt);
				self.wail_cd -= dt;
				if self.wail_cd <= 0.0 {
					self.wail_cd = self.rng.range(WAIL_EVERY.0, WAIL_EVERY.1);
					if out == Out::None {
						out = Out::Wail;
					}
				}
				let near = Vec2::new(s.player.x - self.pos.x, s.player.z - self.pos.z).length() < 40.0 && !s.hidden;
				// Now and then it stops to listen: more often when you are close.
				if self.path.is_empty() || self.rng.chance(dt * if near { 0.12 } else { 0.03 }) {
					self.mode = Mode::Listen;
					self.timer = self.rng.range(4.0, 8.0);
					self.path.clear();
					if near && self.tell_cd <= 0.0 && out == Out::None {
						self.tell_cd = 45.0;
						out = Out::Tell;
					}
				}
			}
			Mode::Listen => {
				self.timer -= dt;
				if self.timer <= 0.0 {
					self.mode = Mode::Roam;
				}
			}
			Mode::Scream => {
				self.timer -= dt;
				if self.timer <= 0.0 {
					self.mode = Mode::Hunt;
					if let Some(t) = self.target {
						self.plan_to(lv, t);
					}
				}
			}
			Mode::Hunt => {
				if self.replan <= 0.0 && self.path.is_empty() {
					if let Some(t) = self.target {
						self.plan_to(lv, t);
					}
				}
				want = self.follow(lv, STALK, dt);
				let reached = self.path.is_empty() && self.replan < 0.5;
				if self.since_heard > GIVE_UP || reached {
					self.mode = Mode::Search;
					self.timer = 6.0;
					self.path.clear();
				}
				let flat = Vec2::new(s.player.x - self.pos.x, s.player.z - self.pos.z).length();
				if flat < CATCH && (s.player.y - self.pos.y).abs() < 3.0 && s.free && !s.hidden {
					return Out::Caught;
				}
			}
			Mode::Search => {
				self.timer -= dt;
				self.yaw += (self.timer * 0.9).sin() * 0.4 * dt;
				if self.timer <= 0.0 {
					self.mode = Mode::Roam;
					self.target = None;
				}
			}
		}
		// Ease the speed, the head, and the stride.
		self.speed += (want - self.speed) * (dt * 3.0).min(1.0);
		let goal = if self.listening() { 1.0 } else { 0.0 };
		self.listen += (goal - self.listen) * (dt * 1.5).min(1.0);
		self.stride += stride_rate(self.speed, self.step) * dt;
		out
	}
}

/// How loud a sound at distance `d` is, 0..1 (the wail carries a long way).
pub fn falloff(d: f32) -> f32 {
	(1.0 - d / 170.0).clamp(0.0, 1.0).powf(1.5).max(0.04)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::gameplay::backrooms::levels;

	fn quiet(p: Vec3) -> Senses {
		Senses {
			player: p,
			speed:  0.0,
			sprint: false,
			crouch: false,
			free:   true,
			hidden: false,
			noise:  None
		}
	}

	fn setup(level: usize) -> (Level, Siren) {
		let lv = Level::new(level, 17);
		let cell = place_siren(&lv.maze, 17, level);
		let s = Siren::new(&lv, cell);
		(lv, s)
	}

	#[test]
	fn it_never_spawns_within_thirty_metres_of_a_way_in_or_out() {
		for level in 0..3 {
			for seed in 0..8u64 {
				let lv = Level::new(level, seed);
				let c = place_siren(&lv.maze, seed, level);
				let p = lv.cell_pos(c.0, c.1);
				for slot in 0..4 {
					let d = Vec2::new(p.x - lv.point_pos(slot).x, p.z - lv.point_pos(slot).z).length();
					assert!(d >= KEEP_CLEAR_M, "level {level} seed {seed}: {d} m from point {slot}");
				}
			}
		}
	}

	#[test]
	fn it_is_slower_than_a_walking_player() {
		// The player walks at 5.4 m/s.
		assert!(STALK < 5.4 * 0.7 && WALK < STALK);
	}

	#[test]
	fn a_silent_still_player_is_never_found_but_it_listens_and_freezes() {
		let (lv, mut s) = setup(1);
		let player = s.pos + Vec3::new(0.0, 0.0, 30.0);
		let mut listened = 0.0;
		let mut roamed = 0.0;
		let mut still_for = 0.0;
		let mut moved = false;
		let start = s.pos;
		for _ in 0..(60.0 * 20.0) as usize {
			let out = s.tick(&lv, &quiet(player), 0.05);
			assert!(!matches!(out, Out::Scream(_) | Out::Caught), "found a silent player");
			if s.mode == Mode::Listen {
				listened += 0.05;
				still_for += 0.05;
				if still_for > 2.0 {
					assert!(s.speed < 0.3, "walking while listening ({})", s.speed);
				}
			} else {
				still_for = 0.0;
			}
			if s.mode == Mode::Roam {
				roamed += 0.05;
			}
			moved |= s.pos.distance(start) > 6.0;
			assert!(s.mode != Mode::Hunt && s.mode != Mode::Scream);
		}
		assert!(
			listened > 20.0 && roamed > 20.0,
			"listened {listened} s, roamed {roamed} s"
		);
		assert!(moved, "it never roamed anywhere");
		assert!(s.listen >= 0.0);
	}

	#[test]
	fn the_head_cocks_while_it_listens() {
		let (lv, mut s) = setup(0);
		s.mode = Mode::Listen;
		s.timer = 100.0;
		for _ in 0..100 {
			s.tick(&lv, &quiet(Vec3::splat(-9999.0)), 0.05);
		}
		assert!(s.listen > 0.9);
		s.mode = Mode::Roam;
		for _ in 0..100 {
			s.tick(&lv, &quiet(Vec3::splat(-9999.0)), 0.05);
			if s.mode != Mode::Roam {
				break;
			}
		}
	}

	#[test]
	fn a_noise_makes_it_scream_once_then_hunt_toward_it() {
		let (lv, mut s) = setup(0);
		s.mode = Mode::Roam;
		let at = s.pos + Vec3::new(10.0, 0.0, 0.0);
		let mut p = quiet(Vec3::splat(-9999.0));
		p.noise = Some((at, 30.0));
		let mut screams = 0;
		let first = s.tick(&lv, &p, 0.05);
		assert_eq!(first, Out::Scream(s.pos));
		assert_eq!(s.mode, Mode::Scream);
		screams += 1;
		// Standing still while it screams.
		let was = s.pos;
		for _ in 0..40 {
			if let Out::Scream(_) = s.tick(&lv, &p, 0.05) {
				screams += 1;
			}
			assert!(s.pos.distance(was) < 0.01, "moved while screaming");
		}
		// The scream is over: it hunts, and a second noise does not scream again (cooldown).
		for _ in 0..40 {
			if let Out::Scream(_) = s.tick(&lv, &p, 0.05) {
				screams += 1;
			}
		}
		assert_eq!(screams, 1);
		assert!(matches!(s.mode, Mode::Hunt | Mode::Search));
	}

	#[test]
	fn a_walking_player_in_earshot_is_heard_but_a_creeping_one_is_not() {
		let (lv, mut s) = setup(1);
		let near = s.pos + Vec3::new(0.0, 0.0, 10.0);
		let mut walk = quiet(near);
		walk.speed = 5.4;
		assert!(s.hear(&lv, &walk).is_some());
		let mut creep = quiet(near);
		creep.crouch = true;
		creep.speed = 1.5;
		assert!(s.hear(&lv, &creep).is_none());
		assert!(s.hear(&lv, &quiet(near)).is_none());
		let mut far = quiet(s.pos + Vec3::new(0.0, 0.0, 60.0));
		far.speed = 5.4;
		assert!(s.hear(&lv, &far).is_none());
		let mut hidden = quiet(near);
		hidden.speed = 5.4;
		hidden.hidden = true;
		assert!(s.hear(&lv, &hidden).is_none());
	}

	#[test]
	fn it_is_nearly_blind() {
		let (lv, mut s) = setup(1);
		// A still player 12 m ahead in a long clear row is not seen; 4 m ahead is.
		let ((x, y), n) = lv.maze.longest_run();
		assert!(n >= 8);
		s.pos = lv.cell_pos(x, y);
		s.yaw = -std::f32::consts::FRAC_PI_2; // facing +X
		assert!(s.hear(&lv, &quiet(s.pos + Vec3::new(12.0, 0.0, 0.0))).is_none());
		assert!(s.hear(&lv, &quiet(s.pos + Vec3::new(4.0, 0.0, 0.0))).is_some());
		// Behind it, even close, nothing.
		assert!(s.hear(&lv, &quiet(s.pos - Vec3::new(4.0, 0.0, 0.0))).is_none());
	}

	#[test]
	fn it_catches_only_a_hunted_player_in_reach_and_loses_one_that_goes_quiet() {
		let (lv, mut s) = setup(0);
		s.mode = Mode::Hunt;
		let p = s.pos + Vec3::new(1.5, 0.0, 0.0);
		assert_eq!(s.tick(&lv, &quiet(p), 0.05), Out::Caught);
		// Not when the player is in the safe room (or not free).
		let mut hidden = quiet(p);
		hidden.hidden = true;
		s.mode = Mode::Hunt;
		assert_ne!(s.tick(&lv, &hidden, 0.05), Out::Caught);
		// A quiet player far away: it gives up and goes back to roaming.
		let (lv, mut s) = setup(0);
		s.mode = Mode::Hunt;
		s.target = Some(s.pos + Vec3::new(30.0, 0.0, 0.0));
		let far = Vec3::splat(-9999.0);
		for _ in 0..(40.0 / 0.05) as usize {
			s.tick(&lv, &quiet(far), 0.05);
		}
		assert!(
			matches!(s.mode, Mode::Roam | Mode::Listen | Mode::Search),
			"{:?}",
			s.mode
		);
		assert!(s.since_heard > GIVE_UP);
	}

	#[test]
	fn stalking_follows_the_nav_graph_and_stays_on_floor() {
		let (lv, mut s) = setup(2);
		let goal = lv.point_pos(1);
		s.mode = Mode::Hunt;
		s.target = Some(goal);
		s.since_heard = 0.0;
		let mut p = quiet(Vec3::splat(-9999.0));
		p.noise = None;
		let mut max_speed: f32 = 0.0;
		for _ in 0..4000 {
			let before = s.pos;
			s.tick(&lv, &p, 0.05);
			max_speed = max_speed.max(s.pos.distance(before) / 0.05);
			s.since_heard = 0.0;
			let (cx, cy) = lv.to_cell(s.pos);
			assert!(
				lv.maze.is_floor(cx.floor() as i32, cy.floor() as i32),
				"walked into a wall"
			);
		}
		assert!(max_speed <= STALK + 0.01, "too fast: {max_speed}");
		assert!(s.pos.distance(goal) < 25.0 || s.mode != Mode::Hunt);
	}

	#[test]
	fn keep_clear_moves_it_away_from_an_arrival() {
		let (lv, mut s) = setup(0);
		let from = s.pos + Vec3::new(3.0, 0.0, 0.0);
		s.keep_clear(&lv, from, KEEP_CLEAR_M);
		assert!(Vec2::new(s.pos.x - from.x, s.pos.z - from.z).length() >= KEEP_CLEAR_M);
		let (cx, cy) = lv.to_cell(s.pos);
		assert!(lv.maze.is_floor(cx.floor() as i32, cy.floor() as i32));
	}

	#[test]
	fn sound_dies_off_with_distance() {
		assert!(falloff(5.0) > falloff(40.0) && falloff(40.0) > falloff(150.0));
		assert!(falloff(0.0) <= 1.0 && falloff(500.0) > 0.0);
		let _ = levels::LEVELS;
	}

	#[test]
	fn it_is_folded_to_fit_a_low_ceiling_but_stands_tall_in_the_open() {
		let (_, tunnels) = setup(2);
		let (_, pools) = (0, Siren::new(&Level::new(3, 1), (40, 40)));
		assert!(tunnels.stoop > pools.stoop);
		assert!(tunnels.stoop > 0.5);
	}
}
