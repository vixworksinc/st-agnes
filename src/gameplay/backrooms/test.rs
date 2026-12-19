//! `--backrooms-test`: a silhouette in the woods, then walk off the edge of the map and
//! fall in, then visit every level (one screenshot each, `shots/backrooms/*.png`: the
//! yellow rooms' corridor, big room, a guard and exit; the garage, tunnels, flooded
//! halls and offices; the safe room; Siren Head), then quit. The levels are entered the
//! way a player enters them: through `Presence`, so they are generated and built lazily.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{
	gen::CELL,
	guards::Stalker,
	levels::{self, Dest},
	siren::{self, Mode, Siren},
	spawn::{Fall, Presence},
	Backrooms, Level
};
use crate::{player::Player, story::Story, Controls};

const SETTLE: u32 = 70;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shot {
	/// Views 0 to 3 of the yellow rooms: corridor, big room, guard, exit.
	Yellow(usize),
	/// The long view down a level.
	Level(usize),
	Safe,
	Siren
}

const SCRIPT: [Shot; 10] = [
	Shot::Yellow(0),
	Shot::Yellow(1),
	Shot::Yellow(2),
	Shot::Yellow(3),
	Shot::Level(1),
	Shot::Level(2),
	Shot::Level(3),
	Shot::Level(4),
	Shot::Safe,
	Shot::Siren
];

impl Shot {
	fn level(self) -> usize {
		match self {
			Shot::Yellow(_) => 0,
			Shot::Level(k) => k,
			Shot::Safe => 4,
			Shot::Siren => 1
		}
	}

	fn file(self) -> String {
		match self {
			Shot::Yellow(i) => format!("shots/backrooms/{i}.png"),
			Shot::Level(k) => format!("shots/backrooms/L{k}.png"),
			Shot::Safe => "shots/backrooms/safe.png".into(),
			Shot::Siren => "shots/backrooms/siren.png".into()
		}
	}
}

#[derive(Default)]
pub(super) struct State {
	step:       usize,
	frames:     u32,
	walked:     f32,
	fall_shot:  bool,
	pre_shot:   bool,
	woods:      Option<Entity>,
	woods_wait: u32,
	woods_done: bool,
	/// Frames spent waiting on a warp.
	warping:    u32
}

/// Yaw 0 faces -Z; facing (dx, dy) in the grid is yaw = atan2(-dx, -dy).
fn facing(
	dx: f32,
	dy: f32
) -> f32 {
	(-dx).atan2(-dy)
}

/// (feet position, yaw, pitch) of a shot, and where Siren Head stands for the last one.
fn view(
	lv: &Level,
	shot: Shot
) -> (Vec3, f32, f32) {
	let maze = &lv.maze;
	match shot {
		Shot::Yellow(0) => {
			let (c, d, _) = maze.longest_corridor();
			(lv.cell_pos(c.0, c.1), facing(d.0 as f32, d.1 as f32), 0.0)
		}
		Shot::Yellow(1) => {
			let r = maze.biggest_room();
			(lv.cell_pos(r.x, r.y + r.h / 2), facing(1.0, 0.0), 0.0)
		}
		Shot::Yellow(2) => {
			let c = guard_spot(lv);
			(lv.cell_pos(c.0, c.1), facing(1.0, 0.0), 0.0)
		}
		Shot::Yellow(_) => {
			let p = lv.point_pos(1);
			(p + Vec3::new(-4.0, 0.0, 0.0), facing(1.0, 0.0), 0.15)
		}
		Shot::Safe => {
			let p = lv.cell_pos(maze.safe.unwrap_or(maze.spawn).0, maze.safe.unwrap_or(maze.spawn).1);
			(p + Vec3::new(-3.6, 0.0, 0.5), facing(1.0, 0.0), -0.05)
		}
		Shot::Siren => {
			let ((x, y), _) = maze.longest_run();
			(lv.cell_pos(x, y), facing(1.0, 0.0), 0.32)
		}
		Shot::Level(4) => {
			// Stand a few cells west of the first desk (cubicles ahead).
			let desk = (0..super::gen::W * super::gen::H)
				.map(|i| (i % super::gen::W, i / super::gen::W))
				.find(|(x, y)| {
					maze.at(*x, *y) == super::gen::Tile::Desk
						&& *x > 6
						&& (1..=4).all(|k| maze.is_floor(*x as i32 - k, *y as i32))
				});
			let (x, y) = desk.map(|(x, y)| (x - 4, y)).unwrap_or(maze.spawn);
			(lv.cell_pos(x, y), facing(1.0, 0.0), 0.0)
		}
		Shot::Level(_) => {
			let ((x, y), _) = maze.longest_run();
			(lv.cell_pos(x, y), facing(1.0, 0.0), 0.0)
		}
	}
}

/// A cell with five clear cells to its east.
fn guard_spot(lv: &Level) -> (usize, usize) {
	(0..super::gen::W * super::gen::H)
		.map(|i| (i % super::gen::W, i / super::gen::W))
		.find(|(x, y)| (0..=5).all(|k| lv.maze.is_floor(*x as i32 + k, *y as i32)))
		.unwrap_or(lv.maze.spawn)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut controls: ResMut<Controls>,
	mut story: ResMut<Story>,
	mut pres: ResMut<Presence>,
	world: Res<Backrooms>,
	mut guards: Query<(&mut Stalker, &mut Transform), Without<Siren>>,
	mut sirens: Query<(&mut Siren, &mut Transform), Without<Stalker>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut st: Local<State>,
	mut exit: MessageWriter<AppExit>
) {
	let _ = std::fs::create_dir_all("shots/backrooms");
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	let t = time.elapsed_secs();
	let dt = time.delta_secs().min(0.05);
	pres.cool = pres.cool.max(5.0);
	if t < 1.0 {
		player.pos = Vec3::new(49.0, 0.0, 0.0);
		player.yaw = -std::f32::consts::FRAC_PI_2;
		return;
	}
	if !super::inside(player.pos) {
		player.yaw = -std::f32::consts::FRAC_PI_2;
		// First, a silhouette far off in the woods.
		if !st.woods_done {
			if st.woods.is_none() {
				let at = Vec3::new(86.0, 0.0, 3.0);
				let e = siren::spawn_woods(&mut commands, &mut meshes, &mut mats, at, Vec3::new(49.0, 0.0, 0.0));
				st.woods = Some(e);
			}
			player.pos = Vec3::new(49.0, 0.0, 0.0);
			st.woods_wait += 1;
			if st.woods_wait == 90 {
				commands
					.spawn(Screenshot::primary_window())
					.observe(save_to_disk("shots/backrooms/siren_woods.png"));
			}
			if st.woods_wait > 96 {
				if let Some(e) = st.woods.take() {
					commands.entity(e).despawn();
				}
				st.woods_done = true;
			}
			return;
		}
		// Walk out past the edge of the woods, as a player would.
		if pres.fall.is_none() {
			st.walked += dt * 2.5;
			if st.walked > 0.3 && !st.pre_shot {
				st.pre_shot = true;
				commands
					.spawn(Screenshot::primary_window())
					.observe(save_to_disk("shots/backrooms/pre.png"));
			}
			player.pos = Vec3::new((49.0 + st.walked).min(52.0), 0.0, 0.0);
		} else if !st.fall_shot && matches!(pres.fall, Some(Fall::Down(f)) if f > 1.0) {
			st.fall_shot = true;
			commands
				.spawn(Screenshot::primary_window())
				.observe(save_to_disk("shots/backrooms/fall.png"));
		}
		return;
	}
	if st.step >= SCRIPT.len() {
		st.frames += 1;
		if st.frames > 20 {
			exit.write(AppExit::Success);
		}
		return;
	}
	let shot = SCRIPT[st.step];
	let want = shot.level();
	let Some(lv) = world.level(want) else {
		// Not built yet: go there the way a player does.
		warp(&mut pres, want, &mut st);
		return;
	};
	if levels::level_at(player.pos) != Some(want) || pres.fall.is_some() {
		if pres.fall.is_none() {
			warp(&mut pres, want, &mut st);
		}
		st.frames = 0;
		return;
	}
	st.warping = 0;
	for (mut g, _) in &mut guards {
		g.stun = 1000.0;
	}
	let (pos, yaw, pitch) = view(lv, shot);
	if shot == Shot::Yellow(2) {
		// The nearest guard goes four cells down the row from the player, facing him.
		let at = pos + Vec3::X * CELL * 4.0;
		if let Some((mut g, mut tr)) = guards
			.iter_mut()
			.filter(|(g, _)| g.level == 0)
			.min_by(|a, b| a.0.pos.distance(at).total_cmp(&b.0.pos.distance(at)))
		{
			g.pos = at;
			g.yaw = std::f32::consts::FRAC_PI_2;
			tr.translation = at;
			tr.rotation = Quat::from_rotation_y(g.yaw);
		}
	}
	for (mut s, mut tr) in &mut sirens {
		s.frozen = true;
		s.mode = Mode::Listen;
		if shot == Shot::Siren && s.level == want {
			// Siren Head stands four cells down the row, facing the player, head cocked.
			let at = pos + Vec3::X * CELL * 4.0;
			s.pos = at;
			s.yaw = std::f32::consts::FRAC_PI_2;
			s.listen = 1.0;
			tr.translation = at;
			tr.rotation = Quat::from_rotation_y(s.yaw);
		}
	}
	player.pos = pos;
	player.vel = Vec3::ZERO;
	player.yaw = yaw;
	player.pitch = pitch;
	st.frames += 1;
	let settle = if matches!(shot, Shot::Yellow(0)) || st.step >= 4 {
		SETTLE + 120
	} else {
		SETTLE
	};
	if st.frames == settle {
		info!("backrooms-test: {shot:?} at {pos:?} yaw {yaw}");
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(shot.file()));
	}
	if st.frames > settle + 3 {
		st.frames = 0;
		st.step += 1;
	}
}

/// Start the fall to the arrival of `level`.
fn warp(
	pres: &mut Presence,
	level: usize,
	st: &mut State
) {
	if pres.fall.is_some() {
		return;
	}
	st.warping += 1;
	pres.goto = Some(Dest::Level(level, 0));
	pres.fall = Some(Fall::Warp(0.0));
}
