//! The Backrooms: five procedurally generated levels of wrong places, kilometres off
//! the side of the map and invisible from it. You get in by going too far out (past the
//! woods' edge you slip through the ground and fall) into the yellow rooms, and out
//! through a green-lit exit room hidden somewhere in the maze. Stairwells, ladders, a
//! no-clip crack and a door that is not where it was lead to the garage, the pipe
//! tunnels, the flooded halls and the office floor (see `levels` for the graph).
//! Levels are generated and built on first entry. Wardens (`Stalker`s) live on every
//! level, and Siren Head roams some of them.
//!
//! * `gen`: the seeded layouts, one generator per style (pure logic, tested).
//! * `levels`: the level graph: transitions, guard counts, offsets (pure, tested).
//! * `build`: geometry, colliders, portals and the light pool.
//! * `materials`: textures, panels and the haze of each level.
//! * `spawn`: the fall in, the transitions, and building a level on first use (generated in
//!   the background as you approach, built in steps while the screen is black).
//! * `transition`: the look of every trip as pure logic (phases, easing, timings), and `fx`
//!   (veil, eyelids, wind, heartbeat, hums) and `materials::atmosphere` (fog, grading) play it.
//! * `guards`: the wardens: patrols, senses, chases, time-sliced.
//! * `siren`: Siren Head (see `siren` and `characters::siren`).
//! * `gentleman`: the rare one, who comes faster while you are not looking.
//! * `audio`: each level's hum, drips, and what is far away.
//! * `test`: `--backrooms-test`.
//!
//! Co-op: every level comes from one fixed seed (or `--backrooms-seed N`), so every
//! machine builds the same layout; each player travels on their own. The wardens and
//! Siren Head run on each machine against its own player: they are NOT synchronised
//! over the net (the host-authoritative guard channel is the main map's only).

use bevy::prelude::*;

use crate::world::MapChoice;

pub mod audio;
pub mod build;
pub mod fx;
pub mod gen;
pub mod gentleman;
pub mod goober;
pub mod guards;
pub mod levels;
pub mod materials;
pub mod real;
mod photos;
pub mod siren;
pub mod spawn;
mod test;
pub mod transition;

pub use guards::StalkerJoint;

/// Whether a point is in the backrooms region.
pub fn inside(p: Vec3) -> bool {
	levels::inside(p)
}

/// One generated level: pure layout and nav, plus the handles of what was built.
pub struct Level {
	pub id:     usize,
	pub maze:   gen::Maze,
	pub nav:    guards::BackNav,
	pub origin: Vec3,
	pub seed:   u64,
	/// Metres a grid cell.
	pub cell:   f32,
	/// It's the modelled one (`real`), not generated.
	pub plan:   Option<real::Plan>,
	pub looks:  Option<materials::Looks>,
	pub panels: Vec<build::Panel>
}

impl Level {
	/// Generate level `id` of the world seeded `seed` (no Bevy assets yet).
	pub fn new(
		id: usize,
		seed: u64
	) -> Self {
		let maze = gen::Maze::generate_style(levels::spec(id).style, levels::level_seed(seed, id));
		let origin = levels::origin(id);
		let nav = guards::BackNav::new(&maze, origin, gen::CELL);
		Level {
			id,
			maze,
			nav,
			origin,
			seed,
			cell: gen::CELL,
			plan: None,
			looks: None,
			panels: Vec::new()
		}
	}

	/// The level the game uses: the modelled rooms for level 0 if they're there, else `new`.
	pub fn make(
		id: usize,
		seed: u64
	) -> Self {
		let Some(plan) = (id == 0).then(real::load).flatten() else {
			return Level::new(id, seed);
		};
		let maze = plan.maze(levels::level_seed(seed, id));
		let origin = levels::origin(id);
		Level {
			id,
			nav: guards::BackNav::new(&maze, origin, plan.cell),
			maze,
			origin,
			seed,
			cell: plan.cell,
			plan: Some(plan),
			looks: None,
			panels: Vec::new()
		}
	}

	pub fn guards(&self) -> usize {
		if self.plan.is_some() { real::GUARDS } else { self.spec().guards }
	}

	pub fn spec(&self) -> &'static levels::Spec {
		levels::spec(self.id)
	}

	pub fn ceil(&self) -> f32 {
		if self.plan.is_some() { real::CEIL } else { self.maze.style.ceil() }
	}

	/// The world position of the middle of a grid cell.
	pub fn cell_pos(
		&self,
		x: usize,
		y: usize
	) -> Vec3 {
		self.origin + Vec3::new((x as f32 + 0.5) * self.cell, 0.0, (y as f32 + 0.5) * self.cell)
	}

	/// Where marked point `slot` is.
	pub fn point_pos(
		&self,
		slot: usize
	) -> Vec3 {
		let p = self.maze.point(slot);
		self.cell_pos(p.0, p.1)
	}

	/// A world position in (fractional) grid cells.
	pub fn to_cell(
		&self,
		p: Vec3
	) -> (f32, f32) {
		((p.x - self.origin.x) / self.cell, (p.z - self.origin.z) / self.cell)
	}

	/// Whether a world position is in the safe room.
	pub fn in_safe(
		&self,
		p: Vec3
	) -> bool {
		let (cx, cy) = self.to_cell(p);
		self.maze.in_safe(cx.floor() as i32, cy.floor() as i32)
	}

	/// The floor cell beside marked point `slot` where you arrive (never on the marker).
	pub fn arrival(
		&self,
		slot: usize
	) -> Vec3 {
		let (px, py) = self.maze.point(slot);
		// Three metres off, whatever the cells.
		let off = (gen::CELL / self.cell).round() as i32;
		for (dx, dy) in [
			(1i32, 0i32),
			(-1, 0),
			(0, 1),
			(0, -1),
			(1, 1),
			(-1, -1),
			(1, -1),
			(-1, 1)
		] {
			let (x, y) = (px as i32 + dx * off, py as i32 + dy * off);
			if self.maze.is_floor(x, y) {
				return self.cell_pos(x as usize, y as usize) + Vec3::Y * 0.05;
			}
		}
		self.cell_pos(px, py) + Vec3::Y * 0.05
	}
}

/// The levels built so far (they are generated on first entry).
#[derive(Resource)]
pub struct Backrooms {
	pub levels: Vec<Option<Level>>
}

impl Default for Backrooms {
	fn default() -> Self {
		Backrooms {
			levels: (0..levels::LEVELS).map(|_| None).collect()
		}
	}
}

impl Backrooms {
	pub fn level(
		&self,
		i: usize
	) -> Option<&Level> {
		self.levels.get(i).and_then(|l| l.as_ref())
	}

	/// The built level a world position is in.
	pub fn at(
		&self,
		p: Vec3
	) -> Option<&Level> {
		levels::level_at(p).and_then(|i| self.level(i))
	}
}

pub const SEED: u64 = 0x00BA_C0F5;

#[derive(Resource)]
pub struct Seed(pub u64);

impl Default for Seed {
	fn default() -> Self {
		let arg = std::env::args().skip_while(|a| a != "--backrooms-seed").nth(1);
		Seed(arg.and_then(|s| s.parse().ok()).unwrap_or(SEED))
	}
}

fn abandoned(map: Res<MapChoice>) -> bool {
	*map == MapChoice::Abandoned
}

/// The school has the yellow rooms under it too, and only those (see `links`).
fn under(map: Res<MapChoice>) -> bool {
	map.haunted()
}

pub struct BackroomsPlugin;

impl Plugin for BackroomsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<spawn::Presence>()
			.init_resource::<spawn::Prefetch>()
			.init_resource::<fx::Fx>()
			.init_resource::<Seed>()
			.init_resource::<Backrooms>()
			.add_event::<guards::Scream>()
			.add_systems(Startup, (audio::setup, fx::setup_veil).run_if(under))
			.add_systems(
				Update,
				(
					spawn::edge_watch,
					spawn::portal_watch,
					spawn::prefetch,
					spawn::build_world.run_if(spawn::needs_build),
					spawn::falling
				)
					.chain()
					.run_if(under)
			)
			.add_systems(
				Update,
				(
					materials::atmosphere,
					materials::drive_panels,
					build::drive_pool,
					audio::ambience,
					fx::veil_ui,
					fx::audio
				)
					.after(spawn::falling)
					.run_if(under)
			)
			.add_systems(
				Update,
				(
					guards::run,
					guards::struggle,
					guards::bodies,
					guards::tag_joints,
					guards::animate,
					guards::hop_sounds,
					siren::run,
					siren::animate,
					siren::woods.run_if(abandoned),
					siren::bodies,
					goober::run,
					(gentleman::run, gentleman::animate).chain()
				)
					.run_if(under)
			)
			.add_systems(
				PostUpdate,
				spawn::camera_sink.before(bevy::transform::TransformSystem::TransformPropagate)
			);
		if gentleman::testing() {
			app.add_systems(Update, gentleman::test.before(gentleman::run));
		}
		if std::env::args().any(|a| a == "--backrooms-test") {
			app.add_systems(Update, test::run);
		}
	}
}
