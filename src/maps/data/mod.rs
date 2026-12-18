//! Maps as data: levels and rooms described in `assets/maps/*.ron` and built at
//! run time through `world::Builder`. See docs/maps.md for the format.
//!
//! - `schema`: the file format as types.
//! - `consts`: `//@const` names and `$NAME` / `$(expr)` numbers, expanded before parsing.
//! - `parse`: text to `MapFile`, includes loaded, cycles refused.
//! - `validate`: names, references and numbers checked before anything is built.
//! - `build`: the interpreter that drives the `Builder`.
//!
//! Files are read when the map is built, so a restart picks up edits; `Watch` does
//! that restart by itself when a file under the maps directory changes.

pub mod build;
pub mod consts;
pub mod parse;
pub mod schema;
pub mod validate;

#[cfg(test)]
pub mod testutil;

use std::{
	collections::HashSet,
	path::{Path, PathBuf},
	time::{Duration, SystemTime}
};

use bevy::prelude::*;
pub use build::{Built, Host};
pub use parse::{MapError, MapSet};

use crate::{
	player::{Player, WorldCamera},
	world::{Builder, Colliders}
};

/// `assets/maps`.
pub fn maps_dir() -> PathBuf {
	crate::photo::assets_dir().join("maps")
}

/// A map file given on the command line: `--map <path>`.
pub fn map_arg() -> Option<PathBuf> {
	// `--edit` opens the map in the editor, which builds it like `--map`.
	if let Some(p) = super::editor::target() {
		return Some(p);
	}
	let mut args = std::env::args();
	while let Some(a) = args.next() {
		if a == "--map" {
			return args.next().map(PathBuf::from);
		}
		if let Some(p) = a.strip_prefix("--map=") {
			return Some(PathBuf::from(p));
		}
	}
	None
}

/// Read `root` (relative to `dir`) and everything it includes, and check it. Every
/// problem found comes back, none of them a panic.
pub fn load_checked(
	dir: &Path,
	root: &str,
	host_mats: &HashSet<String>
) -> Result<MapSet, Vec<MapError>> {
	let (set, mut errors) = parse::load(&parse::FsSource(dir.to_path_buf()), root);
	if errors.is_empty() {
		errors = validate::validate(&set, host_mats);
	}
	if errors.is_empty() {
		Ok(set)
	} else {
		Err(errors)
	}
}

fn report(
	what: &Path,
	errors: &[MapError]
) {
	error!(
		"map {}: {} problem(s), building nothing from it:",
		what.display(),
		errors.len()
	);
	for e in errors {
		error!("  {e}");
	}
}

/// Build one area of a Rust-built map from `dir/file`. Problems are logged and give `None`.
pub fn build_area(
	b: &mut Builder,
	host: &mut Host,
	dir: &Path,
	file: &str
) -> Option<Built> {
	let keys: HashSet<String> = host.lib.keys().cloned().collect();
	let set = match load_checked(dir, file, &keys) {
		Ok(s) => s,
		Err(e) => {
			report(&dir.join(file), &e);
			return None;
		}
	};
	let built = build::build(b, host, &set);
	for e in &built.errors {
		error!("map {}: {e}", dir.join(file).display());
	}
	Some(built)
}

/// Materials the other parts of the story map get from the game (the wing, the grounds, the car
/// park, the shed), and the hall material that stands in for each in the editor.
const STAND_INS: &[(&str, &str)] = &[
	("metal", "galv"),
	("duct", "galv"),
	("gravel", "raw"),
	("ground_scan", "floor_back"),
	("planks", "wood"),
	("roof", "rust"),
	("door", "desk_wood")
];
/// The wing's interior walls (`wall_0` .. `wall_13`), shown with the hall's wall surfaces.
const WALLS: [&str; 6] = ["wall_hall", "wall_office", "wall_back", "wall_white", "wall_grey", "dado"];
const WALL_COUNT: usize = 14;

fn with_stand_ins(mut lib: std::collections::HashMap<String, crate::world::Mat>) -> std::collections::HashMap<String, crate::world::Mat> {
	let extra: Vec<(String, &str)> = STAND_INS
		.iter()
		.map(|(n, s)| (n.to_string(), *s))
		.chain((0..WALL_COUNT).map(|i| (format!("wall_{i}"), WALLS[i % WALLS.len()])))
		.collect();
	for (name, src) in extra {
		if let Some(m) = lib.get(src).cloned() {
			lib.entry(name).or_insert(m);
		}
	}
	lib
}

/// Every material name the game supplies to some part of the story map: what the editor's save
/// check accepts besides a file's own materials.
pub fn host_material_names() -> HashSet<String> {
	super::abandoned::LIBRARY_NAMES
		.iter()
		.copied()
		.chain(STAND_INS.iter().map(|(n, _)| *n))
		.map(str::to_string)
		.chain((0..WALL_COUNT).map(|i| format!("wall_{i}")))
		.collect()
}

/// Build a whole level from one file: spawn point, sky, fog, items, sun. The test level and `--map`.
#[allow(clippy::too_many_arguments)]
pub fn build_level(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	colliders: &mut Colliders,
	player: &mut Player,
	cam: &Query<Entity, With<WorldCamera>>,
	assets: &AssetServer,
	path: &Path
) {
	let started = std::time::Instant::now();
	let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
	let root = path
		.file_name()
		.map(|f| f.to_string_lossy().to_string())
		.unwrap_or_default();
	// The building's file names the game's own materials; give it them (a plain map needs none).
	// Baked once and kept: the textures never change between rebuilds, and baking them is most
	// of a rebuild's time (the editor rebuilds on every save).
	let lib = if root == "abandoned.ron" || root == "whole.ron" {
		static LIB: std::sync::Mutex<Option<std::collections::HashMap<String, crate::world::Mat>>> =
			std::sync::Mutex::new(None);
		let mut cache = LIB.lock().unwrap_or_else(|e| e.into_inner());
		if cache.is_some() {
			// Kept materials: the walls' upgrade (tiles, brick, grime) was removed by the restart.
			if let Some(w) = crate::antitile::remembered() {
				commands.insert_resource(w);
			}
		}
		cache
			.get_or_insert_with(|| with_stand_ins(super::abandoned::editor_library(commands, mats, images, assets)))
			.clone()
	} else {
		Default::default()
	};
	let keys: HashSet<String> = lib.keys().cloned().collect();
	let set = match load_checked(&dir, &root, &keys) {
		Ok(s) => s,
		Err(e) => {
			report(path, &e);
			return;
		}
	};
	let root_file = &set.files[&set.root];
	if let Some(s) = &root_file.spawn {
		player.set_spawn(Vec3::new(s.pos.0, s.pos.1, s.pos.2), s.yaw.to_radians());
	}
	if let Some(env) = &root_file.environment {
		build::environment(commands, cam.single().ok(), env);
	}
	let mut b = Builder {
		commands,
		meshes,
		colliders: &mut colliders.0
	};
	let mut host = Host {
		mats,
		images,
		assets,
		lib
	};
	let built = build::build(&mut b, &mut host, &set);
	for e in &built.errors {
		error!("map {}: {e}", path.display());
	}
	if let Some(env) = &root_file.environment {
		build::sun(commands, env);
	}
	info!(
		"map {} built in {:.2}s ({} files)",
		path.display(),
		started.elapsed().as_secs_f32(),
		set.files.len()
	);
}

/// Rebuild the map (the same path Restart uses) when a `.ron` file under `dir` changes.
pub struct WatchPlugin {
	pub dir: PathBuf
}

#[derive(Resource)]
struct Watch {
	dir:   PathBuf,
	seen:  Vec<(PathBuf, SystemTime)>,
	timer: Timer
}

impl WatchPlugin {
	/// Watch in dev builds, with `--map`, or with `--watch-maps`.
	pub fn wanted() -> bool {
		cfg!(debug_assertions) || map_arg().is_some() || std::env::args().any(|a| a == "--watch-maps")
	}
}

impl Plugin for WatchPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.insert_resource(Watch {
			seen:  snapshot(&self.dir),
			dir:   self.dir.clone(),
			timer: Timer::new(Duration::from_millis(400), TimerMode::Repeating)
		})
		.add_systems(Update, watch);
	}
}

/// Every `.ron` file below `dir` with its modification time, sorted.
fn snapshot(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
	fn walk(
		dir: &Path,
		out: &mut Vec<(PathBuf, SystemTime)>
	) {
		let Ok(rd) = std::fs::read_dir(dir) else { return };
		for e in rd.flatten() {
			let p = e.path();
			if p.is_dir() {
				walk(&p, out);
			} else if p.extension().is_some_and(|x| x == "ron") {
				if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
					out.push((p, t));
				}
			}
		}
	}
	let mut out = Vec::new();
	walk(dir, &mut out);
	out.sort();
	out
}

fn watch(
	time: Res<Time<Real>>,
	mut w: ResMut<Watch>,
	mut menu: ResMut<crate::settings::Menu>
) {
	if !w.timer.tick(time.delta()).just_finished() {
		return;
	}
	let now = snapshot(&w.dir);
	if now != w.seen {
		w.seen = now;
		info!("maps changed under {}: rebuilding", w.dir.display());
		menu.restart = true;
	}
}

#[cfg(test)]
mod whole_map {
	use super::*;

	/// The editor's whole-map file loads and passes every check with the game's materials.
	#[test]
	fn the_whole_map_loads_and_checks_clean() {
		let set = load_checked(&maps_dir(), "whole.ron", &host_material_names());
		if let Err(e) = &set {
			panic!("{e:#?}");
		}
		assert!(set.unwrap().files.len() > 40);
	}
}
