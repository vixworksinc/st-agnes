//! Things to read. Papers, pinned notices, charts, memos, diary pages, newspapers,
//! magazines, books (several pages, turned with A and D), maps, photographs,
//! posters, X-rays and evidence photos lie around the building, the grounds and the
//! backrooms. Look at one (it catches the torch beam), press E, and it fills the
//! screen; what you have found is kept in the journal, reachable from the pause
//! menu.
//!
//! * `catalogue`: the data (`assets/readables/*.ron`), its loader and validator.
//! * `image_gen`: the pictures, drawn in code (grain, halftone, silhouettes).
//! * `paper`: the sheets under the text (stains, folds, coffee rings, tape).
//! * `place`: where each item lies (seeded: the same for everyone in a co-op game).
//! * `objects`: the small 3D copies, with a PBR paper material.
//! * `nav`: page turning (pure).
//! * `reader`: the overlay; `journal`: the list.
//! * `shot`: `--readables-shot`.
//!
//! Co-op: the placement is shared (same seed), reading is local, and what you have
//! found is yours alone.

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;

use crate::{
	gameplay::backrooms::{self, Backrooms},
	story::RoomList,
	world::{Colliders, MapChoice}
};

pub mod catalogue;
pub mod image_gen;
mod journal;
mod nav;
mod objects;
pub mod paper;
pub mod place;
mod reader;
mod shot;

use catalogue::Catalogue;
use place::Placement;

static READING: AtomicBool = AtomicBool::new(false);

/// Something is open full-screen (Esc closes it rather than pausing).
pub fn reading() -> bool {
	READING.load(Ordering::Relaxed)
}

fn set_reading(on: bool) {
	READING.store(on, Ordering::Relaxed);
}

/// The catalogue, loaded once.
#[derive(Resource, Default)]
pub struct Library(pub Catalogue);

/// What you have found (catalogue indices, in order) and whether the journal is up.
#[derive(Resource, Default)]
pub struct Journal {
	pub found: Vec<usize>,
	pub open:  bool,
	pub page:  usize
}

/// Placement progress: the plan, and what is still to spawn.
#[derive(Resource, Default)]
pub struct Scatter {
	pub planned:        bool,
	pub plan:           Vec<Placement>,
	queue:              Vec<Placement>,
	backrooms:          [bool; catalogue::BACKROOMS_LEVELS],
	pub backrooms_plan: Vec<Placement>
}

impl Scatter {
	/// Everything of the main map is out.
	pub fn done(&self) -> bool {
		self.planned && self.queue.is_empty()
	}
}

#[derive(Resource)]
pub struct ReadFonts {
	pub nosifer: Handle<Font>
}

pub struct ReadablesPlugin;

impl Plugin for ReadablesPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Library>()
			.init_resource::<Journal>()
			.init_resource::<Scatter>()
			.init_resource::<reader::Reader>()
			.add_systems(PreStartup, load)
			.add_systems(Startup, (reader::spawn_root, journal::spawn_root))
			.add_systems(
				Update,
				(
					scatter,
					scatter_backrooms,
					(reader::begin, reader::keys, reader::build)
						.chain()
						.after(crate::cursor_lock),
					reader::nosifer_font,
					journal::input,
					journal::show
				)
					.chain()
					.run_if(|m: Res<MapChoice>| *m == MapChoice::Abandoned)
			);
		if std::env::args().any(|a| a == "--readables-shot") {
			app.add_systems(Update, shot::run);
		}
	}
}

fn load(
	mut commands: Commands,
	mut lib: ResMut<Library>,
	mut fonts: ResMut<Assets<Font>>
) {
	let dir = crate::photo::assets_dir().join("readables");
	match catalogue::load_dir(&dir) {
		Ok(c) => lib.0 = c,
		Err(errs) => {
			for e in errs {
				error!("readables: {e}");
			}
		}
	}
	let path = crate::photo::assets_dir().join("fonts").join("Nosifer-Regular.ttf");
	let nosifer = std::fs::read(path)
		.ok()
		.and_then(|b| Font::try_from_bytes(b).ok())
		.map(|f| fonts.add(f))
		.unwrap_or_default();
	commands.insert_resource(ReadFonts { nosifer });
}

/// The same seed for everyone in a game, so the papers lie in the same places.
fn seed() -> u64 {
	if std::env::args().any(|a| a == "--shots" || a == "--readables-shot") {
		7
	} else if crate::net::SEED.load(Ordering::Relaxed) != 0 {
		crate::net::SEED.load(Ordering::Relaxed)
	} else {
		std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.map(|d| d.as_nanos() as u64)
			.unwrap_or(7)
	}
}

/// Spawns up to this many per frame (the paper textures are drawn on the spot).
const PER_FRAME: usize = 4;

/// Plan the main map's items once the building exists, then spawn them a few a frame.
#[allow(clippy::too_many_arguments)]
fn scatter(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	cols: Res<Colliders>,
	rooms: Res<RoomList>,
	lib: Res<Library>,
	mut sc: ResMut<Scatter>,
	title: Res<crate::title::Title>,
	net: Res<crate::net::Net>
) {
	if !sc.planned {
		if rooms.0.is_empty() || title.on || (crate::net::is_client() && !net.ready) || lib.0.items.is_empty() {
			return;
		}
		sc.planned = true;
		let r = place::rooms_from(&rooms.0);
		sc.plan = place::plan(&lib.0, &r, cols.0.as_slice(), seed());
		sc.queue = sc.plan.clone();
		sc.queue.reverse();
	}
	for _ in 0..PER_FRAME {
		let Some(p) = sc.queue.pop() else { break };
		if let Some(r) = lib.0.items.get(p.index) {
			objects::spawn_item(&mut commands, &mut meshes, &mut mats, &mut images, r, &p);
		}
	}
}

/// Each backrooms level's items, once that level is built.
#[allow(clippy::too_many_arguments)]
fn scatter_backrooms(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	lib: Res<Library>,
	back: Res<Backrooms>,
	mut sc: ResMut<Scatter>
) {
	for lv in 0..catalogue::BACKROOMS_LEVELS {
		if sc.backrooms[lv] {
			continue;
		}
		let Some(level) = back.level(lv) else { continue };
		if level.looks.is_none() {
			continue;
		}
		sc.backrooms[lv] = true;
		let mut cells = Vec::new();
		for y in 1..backrooms::gen::H - 1 {
			for x in 1..backrooms::gen::W - 1 {
				if level.maze.is_floor(x as i32, y as i32) && !level.maze.in_safe(x as i32, y as i32) {
					cells.push(level.cell_pos(x, y));
				}
			}
		}
		let plan = place::plan_backrooms(&lib.0, lv, &cells, backrooms::SEED);
		for p in &plan {
			if let Some(r) = lib.0.items.get(p.index) {
				objects::spawn_item(&mut commands, &mut meshes, &mut mats, &mut images, r, p);
			}
		}
		sc.backrooms_plan.extend(plan);
	}
}
