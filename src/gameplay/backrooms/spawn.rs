//! The way in, the way out, and the ways between levels.
//!
//! In: nothing in the map shows it. Past the woods, 40 m out from the building, the
//! invisible edge holds you back; stand against it for a moment and the ground gives
//! way: you fall for a couple of seconds (the picture tears) and land in a random
//! cell of the yellow rooms, away from the guards and Siren Head. Out: the green-lit
//! room lifts you back to just inside the edge you fell through. Every other
//! transition (`levels::links`) is a marker you walk into; the picture tears and you
//! are beside its twin on the next level, which is generated and built on first entry
//! (the tear hides the hitch).

use std::collections::HashMap;

use bevy::{
	prelude::*,
	tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task}
};

use super::{
	audio::Sounds,
	build,
	fx::Fx,
	gen::{H, W},
	guards::{self, Stalker, MIN_ENTRANCE_M},
	levels::{self, Dest},
	materials, siren, transition, Backrooms, Level, Seed
};
use crate::{
	endgame::Endgame,
	footage::Glitch,
	player::{Player, WorldCamera},
	story::{Outcome, Story, Subtitles},
	textures::Rng,
	world::Colliders,
	Controls
};

/// How far from the building the woods stop you (`WORLD_LIMIT`, set in atmosphere.rs).
pub const WORLD_EDGE: f32 = 40.0;
/// Within this much of the edge counts as pressed against it.
const BAND: f32 = 0.7;
/// Seconds against the edge before the ground goes (the easter egg).
const HOLD: f32 = 0.8;
/// Seconds after arriving that the markers ignore you (so you can step away).
const COOL: f32 = 2.0;
/// Arrive at a random cell, not beside a marker.
pub const RANDOM: usize = usize::MAX;
/// Where in the middle of the clearing "inward" points to.
const CLEARING: Vec2 = Vec2::new(-20.0, 0.0);
/// A level is generated in the background once you come this close to the marker that leads to it (m).
const PREFETCH_M: f32 = 45.0;

/// A trip, and how long it has run (the look comes from `transition`).
#[derive(Clone, Copy, Debug)]
pub enum Fall {
	/// Through the ground at the edge of the woods.
	Down(f32),
	/// Out to the surface.
	Up(f32),
	/// Between levels.
	Warp(f32)
}

impl Fall {
	pub fn kind(self) -> transition::Kind {
		match self {
			Fall::Down(_) => transition::Kind::Edge,
			Fall::Up(_) => transition::Kind::Rise,
			Fall::Warp(_) => transition::Kind::Descend
		}
	}
	pub fn t(self) -> f32 {
		match self {
			Fall::Down(t) | Fall::Up(t) | Fall::Warp(t) => t
		}
	}
	fn at(
		self,
		t: f32
	) -> Fall {
		match self {
			Fall::Down(_) => Fall::Down(t),
			Fall::Up(_) => Fall::Up(t),
			Fall::Warp(_) => Fall::Warp(t)
		}
	}
}

#[derive(Resource, Default)]
pub struct Presence {
	/// Seconds spent pressed against the edge.
	pub edge:      f32,
	pub fall:      Option<Fall>,
	/// When (on the fall's clock) the player was moved: the second half of the trip runs from there.
	pub swap_at:   Option<f32>,
	/// Where you went through.
	pub came_from: Vec3,
	pub falls:     u32,
	/// Where the current fall ends.
	pub goto:      Option<Dest>,
	/// Seconds the markers stay quiet after an arrival.
	pub cool:      f32
}

/// Levels being generated in the background (maze and nav are plain data), by index.
#[derive(Resource, Default)]
pub struct Prefetch(HashMap<usize, Task<Level>>);

/// The entrance, as a rule: pressed against the 40 m ring around the building.
pub fn at_edge(p: Vec3) -> bool {
	crate::outside::from_building(p.x, p.z) > WORLD_EDGE - BAND
}

/// Where the exit sends you: 4 m in from where you fell, toward the clearing.
pub fn return_point(came: Vec3) -> Vec3 {
	let inward = (CLEARING - Vec2::new(came.x, came.z)).normalize_or_zero();
	Vec3::new(came.x + inward.x * 4.0, 0.05, came.z + inward.y * 4.0)
}

/// A random floor cell, each at least its own distance (m) from every `avoid` point
/// (guards `MIN_ENTRANCE_M`, Siren Head 30 m), and 12 m from the exit.
pub fn landing_cell(
	lv: &Level,
	avoid: &[(Vec3, f32)],
	rng: &mut Rng
) -> (usize, usize) {
	let maze = &lv.maze;
	let far = |c: (usize, usize), scale: f32| {
		let p = lv.cell_pos(c.0, c.1);
		avoid
			.iter()
			.all(|(a, m)| Vec2::new(a.x - p.x, a.z - p.z).length() >= m * scale)
	};
	for scale in [1.0, 0.8, 0.0] {
		for _ in 0..400 {
			let c = (1 + rng.below(W - 2), 1 + rng.below(H - 2));
			let to_exit = Vec2::new(c.0 as f32 - maze.exit.0 as f32, c.1 as f32 - maze.exit.1 as f32).length() * lv.cell;
			let to_safe = maze.in_safe(c.0 as i32, c.1 as i32);
			if maze.is_floor(c.0 as i32, c.1 as i32) && to_exit > 12.0 && !to_safe && far(c, scale) {
				return c;
			}
		}
	}
	maze.spawn
}

pub(super) fn edge_watch(
	time: Res<Time>,
	player: Res<Player>,
	story: Res<Story>,
	controls: Res<Controls>,
	eg: Res<Endgame>,
	mut pres: ResMut<Presence>
) {
	let dt = time.delta_secs().min(0.1);
	// (The school has its own way down there.)
	if crate::world::pages() || crate::journey::away() {
		return;
	}
	let ready = pres.fall.is_none()
		&& !super::inside(player.pos)
		&& story.outcome == Outcome::Playing
		&& controls.locked
		&& !controls.frozen
		&& crate::endgame::logic::edge_gives(eg.phase)
		&& !crate::mods::flying();
	if ready && at_edge(player.pos) {
		pres.edge += dt;
		if pres.edge > HOLD {
			pres.edge = 0.0;
			pres.came_from = player.pos;
			pres.goto = Some(Dest::Level(0, RANDOM));
			pres.swap_at = None;
			pres.fall = Some(Fall::Down(0.0));
		}
	} else {
		pres.edge = (pres.edge - dt * 2.0).max(0.0);
	}
}

/// Walk into a marker and the stairs, the ladder or the light takes you.
pub(super) fn portal_watch(
	time: Res<Time>,
	player: Res<Player>,
	world: Res<Backrooms>,
	mut pres: ResMut<Presence>
) {
	pres.cool = (pres.cool - time.delta_secs()).max(0.0);
	if pres.fall.is_some() || pres.cool > 0.0 {
		return;
	}
	let Some(lv) = world.at(player.pos) else { return };
	for k in levels::links(lv.id) {
		let at = lv.point_pos(k.slot);
		if Vec2::new(at.x - player.pos.x, at.z - player.pos.z).length() < 1.3 && (at.y - player.pos.y).abs() < 1.5 {
			// Under the school there's one level, and every way out of it goes back up.
			let to = if crate::world::pages() { Dest::Surface } else { k.to };
			pres.goto = Some(to);
			pres.swap_at = None;
			pres.fall = Some(match to {
				Dest::Surface => Fall::Up(0.0),
				Dest::Level(..) => Fall::Warp(0.0)
			});
			return;
		}
	}
}

/// Start generating the levels you are heading for on a background thread (a maze and its
/// navigation are plain data), so by the time you take the stairs it is ready.
pub(super) fn prefetch(
	time: Res<Time>,
	player: Res<Player>,
	world: Res<Backrooms>,
	seed: Res<Seed>,
	mut tasks: ResMut<Prefetch>,
	mut next: Local<f32>
) {
	*next -= time.delta_secs();
	if *next > 0.0 {
		return;
	}
	*next = 0.5;
	let want: Vec<usize> = match world.at(player.pos) {
		Some(_) if crate::world::pages() => Vec::new(),
		Some(lv) => levels::links(lv.id)
			.iter()
			.filter_map(|k| match k.to {
				Dest::Level(n, _)
					if Vec2::new(
						lv.point_pos(k.slot).x - player.pos.x,
						lv.point_pos(k.slot).z - player.pos.z
					)
					.length()
						< PREFETCH_M =>
				{
					Some(n)
				}
				_ => None
			})
			.collect(),
		None if !super::inside(player.pos) && !crate::world::pages() && crate::outside::from_building(player.pos.x, player.pos.z) > 24.0 => {
			vec![0]
		}
		None => Vec::new()
	};
	for n in want {
		if world.level(n).is_none() && !tasks.0.contains_key(&n) {
			let sd = seed.0;
			tasks
				.0
				.insert(n, AsyncComputeTaskPool::get().spawn(async move { Level::make(n, sd) }));
		}
	}
}

/// The level a fall is heading for, if it is not built yet.
fn missing(
	pres: &Presence,
	world: &Backrooms
) -> Option<usize> {
	match pres.goto {
		Some(Dest::Level(k, _)) if world.level(k).is_none() => Some(k),
		_ => None
	}
}

pub fn needs_build(
	pres: Res<Presence>,
	world: Res<Backrooms>
) -> bool {
	(pres.fall.is_some() && missing(&pres, &world).is_some())
		|| (world.level(0).is_none() && std::env::args().any(|a| a == "--backrooms-test"))
}

/// A level on its way up, one step per frame.
pub(super) struct Staged {
	k:      usize,
	stage:  u8,
	lv:     Level,
	looks:  Option<materials::Looks>,
	panels: Vec<build::Panel>,
	first:  bool
}

/// Generate a level and build it, with its wardens, Siren Head if the seed puts him there, and
/// the radio of the safe room. It is built in steps, one a frame, and only once the screen has
/// gone black (the fall hides it): generation was already done in the background if there was time.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_world(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut colliders: ResMut<Colliders>,
	seed: Res<Seed>,
	pres: Res<Presence>,
	fx: Res<Fx>,
	sounds: Option<Res<Sounds>>,
	mut tasks: ResMut<Prefetch>,
	mut world: ResMut<Backrooms>,
	mut staged: Local<Option<Staged>>,
	assets: Res<AssetServer>,
	mut scene: Local<Option<Handle<WorldAsset>>>,
	mut waited: Local<f32>,
	time: Res<Time>
) {
	// Without a fall (the test) build at once; in a fall, wait for the dark.
	let testing = pres.fall.is_none();
	// (The model comes off the disk while you fall.)
	let modelled = missing(&pres, &world).unwrap_or(0) == 0;
	if modelled && scene.is_none() && crate::photo::assets_dir().join(super::real::SCENE).exists() {
		*scene = Some(assets.load(GltfAssetLabel::Scene(0).from_asset(super::real::SCENE)));
	}
	if !testing && pres.swap_at.is_none() && fx.0.veil < 0.9 {
		return;
	}
	loop {
		if staged.is_none() {
			let k = missing(&pres, &world).unwrap_or(0);
			let lv = match tasks.0.remove(&k) {
				Some(mut t) => match block_on(future::poll_once(&mut t)) {
					Some(lv) => lv,
					None if testing => block_on(t),
					None => {
						tasks.0.insert(k, t);
						return;
					}
				},
				None => Level::make(k, seed.0)
			};
			if !lv.maze.connected() {
				warn!("backrooms: level {k} (seed {}) is not fully connected", seed.0);
			}
			*staged = Some(Staged {
				k,
				stage: 1,
				lv,
				looks: None,
				panels: Vec::new(),
				first: world.levels.iter().all(|l| l.is_none())
			});
		} else if let Some(st) = staged.as_mut() {
			match st.stage {
				1 => st.looks = Some(materials::make(st.lv.maze.style, &mut mats, &mut images)),
				2 => {
					let looks = st.looks.as_ref().expect("made in stage 1");
					if let (Some(plan), Some(h)) = (&st.lv.plan, &*scene) {
						*waited += time.delta_secs();
						if !testing && *waited < 12.0 && !assets.is_loaded_with_dependencies(h) {
							return;
						}
						*waited = 0.0;
						st.panels = plan.build(&mut commands, &mut colliders.0, h.clone(), st.lv.origin);
						build::markers(&mut commands, &mut meshes, &st.lv, looks);
					} else {
						st.panels = build::build(&mut commands, &mut meshes, &mut colliders.0, &st.lv, looks);
					}
					if st.first {
						build::spawn_pool(&mut commands);
					}
				}
				_ => {
					let mut st = staged.take().expect("some");
					info!(
						"backrooms: level {} ({:?}), seed {}, {} floor cells, {} panels, points {:?}",
						st.k,
						st.lv.maze.style,
						seed.0,
						st.lv.maze.floor_count(),
						st.panels.len(),
						st.lv.maze.points()
					);
					st.lv.looks = st.looks.take();
					st.lv.panels = std::mem::take(&mut st.panels);
					guards::spawn_stalkers(&mut commands, &st.lv);
					let force = std::env::args().any(|a| a == "--backrooms-test") && st.k < 3;
					// (He wouldn't fit under a real ceiling.)
					if st.lv.plan.is_none() {
						siren::spawn(&mut commands, &mut meshes, &mut mats, &st.lv, force);
					}
					super::goober::spawn(&mut commands, &mut meshes, &mut mats, &mut images, &st.lv);
					if let (Some(c), Some(snd)) = (st.lv.maze.safe, &sounds) {
						super::audio::spawn_radio(
							&mut commands,
							snd,
							st.lv.cell_pos(c.0, c.1) + Vec3::new(1.5, 0.8, -1.4)
						);
					}
					world.levels[st.k] = Some(st.lv);
					return;
				}
			}
			if let Some(st) = staged.as_mut() {
				st.stage += 1;
			}
			if !testing {
				return;
			}
		}
	}
}

/// The trip: the look builds (tilt, fog, a long fall into black), the player is moved while
/// the screen is black and the destination is built, then it opens slowly (`transition`).
#[allow(clippy::too_many_arguments)]
pub(super) fn falling(
	mut commands: Commands,
	time: Res<Time>,
	mut pres: ResMut<Presence>,
	mut player: ResMut<Player>,
	story: Res<Story>,
	mut controls: ResMut<Controls>,
	mut glitch: ResMut<Glitch>,
	mut subs: ResMut<Subtitles>,
	mut fx: ResMut<Fx>,
	eg: Res<Endgame>,
	world: Res<Backrooms>,
	sounds: Option<Res<super::audio::Sounds>>,
	guards: Query<&Stalker>,
	mut sirens: Query<&mut siren::Siren>
) {
	let Some(fall) = pres.fall else {
		if fx.0 != super::fx::neutral() {
			fx.0 = super::fx::neutral();
		}
		return;
	};
	let dt = time.delta_secs().min(0.05);
	let (kind, t) = (fall.kind(), fall.t() + dt);
	pres.fall = Some(fall.at(t));
	let Some(swapped) = pres.swap_at else {
		// Before the swap: lean, fall, fade out.
		fx.0 = transition::pre(kind, t);
		controls.frozen = true;
		player.vel = Vec3::ZERO;
		glitch.0 = glitch.0.max(fx.0.glitch);
		if t >= transition::swap_time(kind) && missing(&pres, &world).is_none() {
			pres.swap_at = Some(t);
			pres.cool = COOL;
			pres.falls += 1;
			arrive(&mut pres, &mut player, &mut subs, &world, &guards, &mut sirens, &eg);
			// No whoosh: the burst of noise was harsh and far too loud.
		}
		return;
	};
	let u = t - swapped;
	fx.0 = transition::post(kind, u);
	glitch.0 = glitch.0.max(fx.0.glitch);
	player.vel = Vec3::ZERO;
	controls.frozen = u < transition::move_after(kind) || story.outcome != Outcome::Playing;
	if u >= transition::total_after(kind) {
		pres.fall = None;
		pres.swap_at = None;
		fx.0 = super::fx::neutral();
	}
}

/// Put the player where the trip ends (the screen is black).
fn arrive(
	pres: &mut Presence,
	player: &mut Player,
	subs: &mut Subtitles,
	world: &Backrooms,
	guards: &Query<&Stalker>,
	sirens: &mut Query<&mut siren::Siren>,
	eg: &Endgame
) {
	match pres.goto.take() {
		Some(Dest::Level(k, slot)) if world.level(k).is_some() => {
			let lv = world.level(k).expect("checked");
			let who = crate::net::MY_ID.load(std::sync::atomic::Ordering::Relaxed) as u64;
			let mut rng = Rng::new(lv.seed ^ (who << 8) ^ (pres.falls as u64 * 0x9E37));
			if slot == RANDOM {
				let mut avoid: Vec<(Vec3, f32)> = guards
					.iter()
					.filter(|g| g.level == k)
					.map(|g| (g.pos, MIN_ENTRANCE_M))
					.collect();
				avoid.extend(
					sirens
						.iter()
						.filter(|s| s.level == k)
						.map(|s| (s.pos, siren::brain::KEEP_CLEAR_M))
				);
				let cell = landing_cell(lv, &avoid, &mut rng);
				player.pos = lv.cell_pos(cell.0, cell.1) + Vec3::Y * 0.05;
				info!("backrooms: landed in cell {cell:?}");
				player.yaw = rng.range(0.0, std::f32::consts::TAU);
			} else {
				player.pos = lv.arrival(slot);
				let away = player.pos - lv.point_pos(slot);
				player.yaw = (-away.x).atan2(-away.z);
				info!("backrooms: arrived on level {k} beside point {slot}");
			}
			player.pitch = 0.0;
			for mut s in sirens.iter_mut() {
				if s.level == k {
					s.keep_clear(lv, player.pos, siren::brain::KEEP_CLEAR_M);
				}
			}
			subs.say(levels::spec(k).name, 3.5);
		}
		_ => {
			// The green exit.
			if crate::world::pages() {
				// Back exactly where the floor gave way.
				player.pos = pres.came_from + Vec3::Y * 0.05;
				player.pitch = 0.0;
				return;
			}
			player.pos = return_point(pres.came_from);
			let inward = CLEARING - Vec2::new(player.pos.x, player.pos.z);
			player.yaw = (-inward.x).atan2(-inward.y);
			player.pitch = 0.0;
		}
	}
}

/// While the trip goes on the camera drops, leans and shakes (`Fx`).
pub(super) fn camera_sink(
	time: Res<Time>,
	fx: Res<Fx>,
	mut cam: Query<&mut Transform, With<WorldCamera>>
) {
	let l = fx.0;
	if l.sink == 0.0 && l.tilt == 0.0 && l.shake == 0.0 {
		return;
	}
	let t = time.elapsed_secs();
	let shake = Vec3::new((t * 47.0).sin(), (t * 61.0 + 1.3).sin(), (t * 53.0 + 2.1).sin()) * l.shake;
	for mut c in &mut cam {
		c.translation.y -= l.sink;
		c.translation += shake;
		c.rotate_local_z(l.tilt);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::gameplay::backrooms::guards::place_guards;

	#[test]
	fn landing_keeps_clear_of_guards_and_siren() {
		let lv = Level::new(0, 3);
		let mut avoid: Vec<(Vec3, f32)> = place_guards(&lv.maze, 3, 20, 0.28)
			.iter()
			.map(|p| (lv.cell_pos(p.cell.0, p.cell.1), MIN_ENTRANCE_M))
			.collect();
		let sc = siren::brain::place_siren(&lv.maze, 3, 0);
		avoid.push((lv.cell_pos(sc.0, sc.1), siren::brain::KEEP_CLEAR_M));
		for s in 0..30 {
			let c = landing_cell(&lv, &avoid, &mut Rng::new(s));
			let p = lv.cell_pos(c.0, c.1);
			assert!(lv.maze.is_floor(c.0 as i32, c.1 as i32));
			assert!(
				avoid.iter().all(|(g, m)| g.distance(p) >= m * 0.8),
				"landed beside something"
			);
		}
	}

	#[test]
	fn edge_and_return_points() {
		assert!(at_edge(Vec3::new(12.3 + 39.6, 0.0, 0.0)));
		assert!(!at_edge(Vec3::new(10.0, 0.0, 0.0)));
		let back = return_point(Vec3::new(52.0, 0.0, 0.0));
		assert!(!at_edge(back) && back.x < 52.0);
	}

	#[test]
	fn an_unbuilt_level_is_reported_missing_and_a_built_one_is_not() {
		let mut world = Backrooms::default();
		let mut pres = Presence::default();
		assert_eq!(missing(&pres, &world), None);
		pres.goto = Some(Dest::Level(2, 0));
		assert_eq!(missing(&pres, &world), Some(2));
		world.levels[2] = Some(Level::new(2, 1));
		assert_eq!(missing(&pres, &world), None);
		pres.goto = Some(Dest::Surface);
		assert_eq!(missing(&pres, &world), None);
	}
}
