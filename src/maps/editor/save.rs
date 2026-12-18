//! The open map as text: every file of the map read into memory, edited there, and written back
//! as the same text with only the changed values replaced. Also the file list.

use std::{
	collections::{BTreeMap, BTreeSet, HashSet},
	fmt,
	path::{Path, PathBuf}
};

use super::{
	backup,
	edit::{diff, splice, History},
	problems::{self, Problem},
	select::{build_prims, FileScan, ItemKey, Prim, Scans}
};
use crate::maps::data::{
	consts,
	parse::{self, parse_str, scan_spans, FsSource, Source},
	validate::validate
};

/// Why a save did not happen, in words for the user.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveError {
	pub problem: Problem,
	/// The whole explanation for a dialog.
	pub text:    String
}

impl fmt::Display for SaveError {
	fn fmt(
		&self,
		f: &mut fmt::Formatter<'_>
	) -> fmt::Result {
		f.write_str(&self.text)
	}
}

/// The map's files as they are in memory, then as they are on disk.
struct DocSource<'a> {
	dir:   &'a Path,
	texts: &'a BTreeMap<String, String>
}

impl Source for DocSource<'_> {
	fn read(
		&self,
		path: &str
	) -> Result<String, String> {
		match self.texts.get(path) {
			Some(t) => Ok(t.clone()),
			None => FsSource(self.dir.to_path_buf()).read(path)
		}
	}
}

/// A map being edited: its files as text in memory, what is on disk, undo history, and the
/// items found in the text.
pub struct Doc {
	pub dir:        PathBuf,
	/// The root file, relative to `dir`.
	pub root:       String,
	pub texts:      BTreeMap<String, String>,
	/// What each file held when last read or written (to spot outside changes and unsaved edits).
	pub disk:       BTreeMap<String, String>,
	pub scans:      Scans,
	pub prims:      Vec<Prim>,
	pub hist:       History,
	pub materials:  Vec<String>,
	/// Each material's colour, to draw swatches.
	pub mat_colors: BTreeMap<String, [f32; 3]>,
	/// Problems from loading (syntax errors, missing includes).
	pub errors:     Vec<String>
}

impl Doc {
	/// Read `path` and everything it includes.
	pub fn load(path: &Path) -> Doc {
		let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
		let root = path
			.file_name()
			.map(|f| f.to_string_lossy().to_string())
			.unwrap_or_default();
		let (set, errs) = parse::load(&FsSource(dir.clone()), &root);
		let mut texts = BTreeMap::new();
		for name in set.files.keys().chain(std::iter::once(&root)) {
			if let Ok(t) = std::fs::read_to_string(dir.join(name)) {
				texts.insert(name.clone(), t);
			}
		}
		let mut materials: Vec<String> = set.files.values().flat_map(|f| f.materials.keys().cloned()).collect();
		materials.sort();
		materials.dedup();
		let mat_colors = set
			.files
			.values()
			.flat_map(|f| {
				f.materials
					.iter()
					.map(|(k, m)| (k.clone(), [m.color.0, m.color.1, m.color.2]))
			})
			.collect();
		let mut d = Doc {
			dir,
			root,
			disk: texts.clone(),
			texts,
			scans: BTreeMap::new(),
			prims: Vec::new(),
			hist: History::default(),
			materials,
			mat_colors,
			errors: errs.iter().map(|e| e.to_string()).collect()
		};
		d.reindex();
		d
	}

	/// Scan the text again (after any change).
	pub fn reindex(&mut self) {
		let src = FsSource(self.dir.clone());
		let mut ex_texts = BTreeMap::new();
		self.scans.clear();
		for (k, v) in &self.texts {
			let ex = consts::expand(&src, k, v).unwrap_or_else(|_| v.clone());
			let scan = scan_spans(v).and_then(|raw| scan_spans(&ex).map(|ex| FileScan { raw, ex }));
			self.scans.insert(k.clone(), scan);
			ex_texts.insert(k.clone(), ex);
		}
		self.prims = build_prims(&self.root, &ex_texts, &self.scans);
	}

	/// Would this text still be a valid map file (named numbers filled in)?
	fn parses(
		&self,
		file: &str,
		text: &str
	) -> Result<(), String> {
		let ex = consts::expand(&FsSource(self.dir.clone()), file, text)?;
		parse_str(file, &ex).map(|_| ()).map_err(|e| e.to_string())
	}

	pub fn dirty_files(&self) -> Vec<&str> {
		self.texts
			.iter()
			.filter(|(k, v)| self.disk.get(*k) != Some(v))
			.map(|(k, _)| k.as_str())
			.collect()
	}

	/// The index of the `nth` instance of the item `key`.
	pub fn find(
		&self,
		key: &ItemKey,
		nth: usize
	) -> Option<usize> {
		let it = self.prims.iter().enumerate().filter(|(_, p)| &p.key == key);
		it.clone().nth(nth).or_else(|| it.clone().next()).map(|(i, _)| i)
	}

	/// Which instance of its key `idx` is (0 for the first).
	pub fn nth(
		&self,
		idx: usize
	) -> usize {
		let k = &self.prims[idx].key;
		self.prims[..idx].iter().filter(|p| &p.key == k).count()
	}

	/// Replace a file's whole text, if the result still parses. Recorded for undo.
	pub fn set_text(
		&mut self,
		file: &str,
		new: String
	) -> Result<(), String> {
		let old = self.texts.get(file).ok_or("no such file")?;
		if let Err(e) = self.parses(file, &new) {
			if self.parses(file, old).is_ok() {
				return Err(format!(
					"That change would have broken the file, so it was not made. {}",
					problems::explain(&e).text
				));
			}
		}
		self.hist.record(diff(file, old, &new));
		self.texts.insert(file.into(), new);
		self.reindex();
		Ok(())
	}

	/// Rewrite one item's text through `f` (which returns `None` for "nothing to do here").
	pub fn edit_item(
		&mut self,
		idx: usize,
		f: impl FnOnce(&str) -> Option<String>
	) -> Result<(), String> {
		let p = self.prims.get(idx).ok_or("nothing selected")?;
		let text = self.texts.get(&p.key.file).ok_or("no such file")?;
		let new_item = f(&text[p.span.clone()]).ok_or_else(|| format!("{} has nothing to change that way", p.kind))?;
		let new = splice(text, p.span.clone(), &new_item);
		let file = p.key.file.clone();
		self.set_text(&file, new)
	}

	pub fn undo(&mut self) -> Option<String> {
		let f = self.hist.undo(&mut self.texts)?;
		self.reindex();
		Some(f)
	}

	pub fn redo(&mut self) -> Option<String> {
		let f = self.hist.redo(&mut self.texts)?;
		self.reindex();
		Some(f)
	}

	/// Write every changed file, after copying what is on disk into a `.backups` folder. Nothing is
	/// written when the map would be broken, or when a file changed on disk since it was read.
	pub fn save(&mut self) -> Result<Vec<String>, SaveError> {
		let dirty: Vec<String> = self.dirty_files().iter().map(|s| s.to_string()).collect();
		let refuse = |p: Problem| SaveError {
			text:    problems::save_refused(&p),
			problem: p
		};
		for f in &dirty {
			let now = std::fs::read_to_string(self.dir.join(f)).unwrap_or_default();
			if Some(&now) != self.disk.get(f) {
				return Err(refuse(Problem {
					text: format!(
						"{f} was changed by another program since you opened it. Saving would overwrite that. Use \
						 Reload to read it again (this drops your changes)."
					),
					file: Some(f.clone()),
					..Default::default()
				}));
			}
		}
		if !dirty.is_empty() {
			// Only problems that are new count: a file that was already broken may still be mended.
			let before: BTreeSet<String> = {
				let src = DocSource {
					dir:   &self.dir,
					texts: &self.disk
				};
				let (set, mut e) = parse::load(&src, &self.root);
				if e.is_empty() {
					e = validate(&set, &crate::maps::data::host_material_names());
				}
				e.iter().map(|e| e.to_string()).collect()
			};
			let src = DocSource {
				dir:   &self.dir,
				texts: &self.texts
			};
			let (set, mut e) = parse::load(&src, &self.root);
			if e.is_empty() {
				e = validate(&set, &crate::maps::data::host_material_names());
			}
			if let Some(new) = e.iter().find(|e| !before.contains(&e.to_string())) {
				return Err(refuse(problems::explain(&new.to_string())));
			}
		}
		for f in &dirty {
			let path = self.dir.join(f);
			if path.exists() {
				backup::copy(&path, backup::now()).map_err(|e| {
					refuse(Problem {
						text: format!("A backup of {f} could not be made ({e}), so nothing was written."),
						file: Some(f.clone()),
						..Default::default()
					})
				})?;
			}
			backup::write_atomic(&path, &self.texts[f]).map_err(|e| {
				refuse(Problem {
					text: format!("{f} could not be written ({e}). Is the folder read-only or the disk full?"),
					file: Some(f.clone()),
					..Default::default()
				})
			})?;
			self.disk.insert(f.clone(), self.texts[f].clone());
		}
		Ok(dirty)
	}

	/// Pick up outside changes to files with no unsaved edits. Returns (reloaded, conflicting).
	pub fn poll_disk(&mut self) -> (Vec<String>, Vec<String>) {
		let (mut reloaded, mut conflicts) = (Vec::new(), Vec::new());
		let names: Vec<String> = self.texts.keys().cloned().collect();
		for f in names {
			let Ok(now) = std::fs::read_to_string(self.dir.join(&f)) else {
				continue;
			};
			if self.disk.get(&f) == Some(&now) {
				continue;
			}
			if self.texts.get(&f) == self.disk.get(&f) {
				self.texts.insert(f.clone(), now.clone());
				self.disk.insert(f.clone(), now);
				self.hist.clear();
				reloaded.push(f);
			} else {
				conflicts.push(f);
			}
		}
		if !reloaded.is_empty() {
			self.reindex();
		}
		(reloaded, conflicts)
	}
}

/// Every `.ron` file below `dir`, as `a/b.ron`, sorted.
pub fn list_ron(dir: &Path) -> Vec<String> {
	fn walk(
		base: &Path,
		dir: &Path,
		out: &mut Vec<String>
	) {
		let Ok(rd) = std::fs::read_dir(dir) else { return };
		for e in rd.flatten() {
			let p = e.path();
			if p.is_dir() {
				if !e.file_name().to_string_lossy().starts_with('.') {
					walk(base, &p, out);
				}
			} else if p.extension().is_some_and(|x| x == "ron") {
				if let Ok(r) = p.strip_prefix(base) {
					out.push(r.to_string_lossy().replace('\\', "/"));
				}
			}
		}
	}
	let mut out = Vec::new();
	walk(dir, dir, &mut out);
	out.sort();
	out
}

#[cfg(test)]
mod tests {
	use std::sync::atomic::{AtomicU32, Ordering};

	use super::*;
	use crate::maps::editor::edit::{nudge, resize};

	static N: AtomicU32 = AtomicU32::new(0);

	fn temp(files: &[(&str, &str)]) -> PathBuf {
		let d = std::env::temp_dir().join(format!(
			"st-agnes-edit-{}-{}",
			std::process::id(),
			N.fetch_add(1, Ordering::SeqCst)
		));
		std::fs::create_dir_all(&d).unwrap();
		for (n, t) in files {
			if let Some((sub, _)) = n.rsplit_once('/') {
				std::fs::create_dir_all(d.join(sub)).unwrap();
			}
			std::fs::write(d.join(n), t).unwrap();
		}
		d
	}

	const MAIN: &str = "// my map\n(\n\tmaterials: { \"m\": (color: (1, 1, 1)) },\n\titems: [\n\t\tWall(min: (0, 0, 0), max: (2, 3, 0.2), mat: \"m\"), // north\n\t\tInclude(file: \"r/a.ron\", at: (10, 0, 0)),\n\t],\n)\n";
	const ROOM: &str = "(\n\titems: [\n\t\tSolid(min: (0, 0, 0), max: (1, 1, 1), mat: \"m\"),\n\t],\n)\n";

	#[test]
	fn edits_land_in_the_file_that_defines_the_item_and_keep_the_rest() {
		let dir = temp(&[("main.ron", MAIN), ("r/a.ron", ROOM)]);
		let mut d = Doc::load(&dir.join("main.ron"));
		assert_eq!(d.prims.len(), 3, "{:?}", d.errors);
		assert_eq!(d.materials, ["m"]);
		let solid = d.prims.iter().position(|p| p.kind == "Solid").unwrap();
		assert_eq!(d.prims[solid].key.file, "r/a.ron");
		assert_eq!(d.prims[solid].line, 3);
		d.edit_item(solid, |t| nudge(t, bevy::math::Vec3::X)).unwrap();
		let wall = d
			.prims
			.iter()
			.position(|p| p.kind == "Wall" || p.kind == "Solid")
			.unwrap();
		d.edit_item(wall, |t| resize(t, 0, true, 1.0)).unwrap();
		assert_eq!(d.dirty_files(), ["main.ron", "r/a.ron"]);
		assert_eq!(d.save().unwrap().len(), 2);
		assert_eq!(
			std::fs::read_to_string(dir.join("main.ron")).unwrap(),
			MAIN.replace("max: (2, 3, 0.2)", "max: (3, 3, 0.2)")
		);
		assert_eq!(
			std::fs::read_to_string(dir.join("r/a.ron")).unwrap(),
			ROOM.replace("(0, 0, 0), max: (1, 1, 1)", "(1, 0, 0), max: (2, 1, 1)")
		);
		assert!(d.dirty_files().is_empty());
		std::fs::remove_dir_all(dir).ok();
	}

	#[test]
	fn undo_redo_and_conflicts() {
		let dir = temp(&[("main.ron", MAIN), ("r/a.ron", ROOM)]);
		let mut d = Doc::load(&dir.join("main.ron"));
		let wall = d
			.prims
			.iter()
			.position(|p| p.kind == "Wall" || p.kind == "Solid")
			.unwrap();
		d.edit_item(wall, |t| nudge(t, bevy::math::Vec3::Y)).unwrap();
		assert!(d.undo().is_some());
		assert_eq!(d.texts["main.ron"], MAIN);
		assert!(d.redo().is_some());
		assert_ne!(d.texts["main.ron"], MAIN);
		// Someone else edits the file: saving refuses, nothing is overwritten.
		std::fs::write(dir.join("main.ron"), format!("{MAIN}// other\n")).unwrap();
		assert!(d.save().unwrap_err().to_string().contains("another program"));
		assert!(d.poll_disk().1.contains(&"main.ron".to_string()));
		std::fs::remove_dir_all(dir).ok();
	}

	#[test]
	fn clean_files_pick_up_outside_changes_and_bad_edits_are_refused() {
		let dir = temp(&[("main.ron", MAIN), ("r/a.ron", ROOM)]);
		let mut d = Doc::load(&dir.join("main.ron"));
		std::fs::write(dir.join("r/a.ron"), ROOM.replace("max: (1, 1, 1)", "max: (5, 1, 1)")).unwrap();
		assert_eq!(d.poll_disk().0, ["r/a.ron"]);
		assert!(d.texts["r/a.ron"].contains("(5, 1, 1)"));
		assert!(d.set_text("main.ron", "( items: [ Wall(".into()).is_err());
		assert_eq!(d.texts["main.ron"], MAIN);
		assert_eq!(list_ron(&dir), ["main.ron", "r/a.ron"]);
		std::fs::remove_dir_all(dir).ok();
	}

	#[test]
	fn the_real_test_map_scans_and_edits_cleanly() {
		let path = crate::maps::data::maps_dir().join("test.ron");
		let mut d = Doc::load(&path);
		assert!(d.errors.is_empty(), "{:?}", d.errors);
		assert!(d.prims.len() > 50, "{}", d.prims.len());
		// Every item the editor found parses back to the same count the real parser sees.
		let set = crate::maps::data::parse::load(&FsSource(d.dir.clone()), "test.ron").0;
		for (name, f) in &set.files {
			let sp = &d.scans[name].as_ref().unwrap().raw;
			assert_eq!(sp.items.len(), f.items.len(), "{name}");
			assert_eq!(sp.prefabs.len(), f.prefabs.len(), "{name}");
		}
		let w = d
			.prims
			.iter()
			.position(|p| p.kind == "Wall" || p.kind == "Solid")
			.unwrap();
		d.edit_item(w, |t| nudge(t, bevy::math::Vec3::X)).unwrap();
		d.undo();
		assert!(d.dirty_files().is_empty());
	}
}
