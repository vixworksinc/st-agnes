//! What the editor does when asked: every button and shortcut ends up here as a `Cmd`.

use bevy::{math::Vec3, prelude::*};

use super::{
	actions::{Action, Tool},
	edit::{self, diff},
	problems::Problem,
	select::ItemKey,
	state::{Cmd, Field, Group, Modal, Pending, Placing},
	templates::{self, PALETTE, PREFABS},
	tour::{self, Event},
	Editor
};

/// Rows of the file list per page.
pub const PER_PAGE: usize = 12;
/// Materials per page of the picker.
pub const MATS_PER_PAGE: usize = 24;

/// What a kind of item is called to someone who has never seen the file format.
pub fn friendly_kind(kind: &str) -> &'static str {
	match kind {
		"Wall" => "Wall",
		"Solid" => "Block",
		"Invisible" => "Invisible barrier",
		"Slope" => "Ramp",
		"Stairs" => "Stairs",
		"SplitWall" => "Two-sided wall",
		"HoledWall" => "Wall with openings",
		"Slab" => "Floor or ceiling",
		"Piece" => "Turned block",
		"Deco" => "Decoration",
		"Rod" => "Rod or pipe",
		"Polyline" => "Bent pipe",
		"Text" => "Sign lettering",
		"Part" => "Model part",
		"Mark" => "Marker",
		"Prop" => "Prop (3D object)",
		"Point" => "Light",
		"Spot" => "Spotlight",
		"Node" => "Hinged group",
		"Group" => "Group of objects",
		"Use" => "Prefab copy",
		"Include" => "Room from another file",
		_ => "Object"
	}
}

impl Editor {
	pub fn kind_name(
		&self,
		i: usize
	) -> &'static str {
		friendly_kind(&self.doc.prims[i].kind)
	}

	pub fn item_text(
		&self,
		i: usize
	) -> Option<&str> {
		let p = self.doc.prims.get(i)?;
		self.doc.texts.get(&p.key.file)?.get(p.span.clone())
	}

	pub fn dirty(&self) -> bool {
		!self.doc.dirty_files().is_empty()
	}

	pub fn show_error(
		&mut self,
		title: &str,
		text: impl Into<String>
	) {
		self.modal = Modal::Error {
			title:   title.into(),
			problem: Problem {
				text: text.into(),
				..default()
			}
		};
	}

	pub fn tour_event(
		&mut self,
		e: Event
	) {
		if self.tour.event(e) && !self.tour.active {
			tour::mark_seen();
			self.say("Tour finished. You know everything you need. The ? button shows the cheat sheet any time.");
		}
	}

	// ---- undo, redo, history -------------------------------------------------------------

	pub fn undo(&mut self) {
		match self.doc.undo() {
			Some(_) => {
				let w = self.log.undo().unwrap_or_default();
				self.say(format!("Undone: {w}"));
				self.tour_event(Event::Undone);
			}
			None => self.say("Nothing to undo yet.")
		}
		self.idle = 0.0;
	}

	pub fn redo(&mut self) {
		match self.doc.redo() {
			Some(_) => {
				let w = self.log.redo().unwrap_or_default();
				self.say(format!("Done again: {w}"));
			}
			None => self.say("Nothing to redo.")
		}
		self.idle = 0.0;
	}

	/// Go back (or forward) until `n` edits are applied.
	pub fn history_to(
		&mut self,
		n: usize
	) {
		while self.log.len() > n && self.doc.undo().is_some() {
			self.log.undo();
		}
		while self.log.len() < n && self.doc.redo().is_some() {
			self.log.redo();
		}
		self.say(format!("Back at step {n} of your changes."));
	}

	/// Start folding edits into one undo step (a drag, a scrub).
	pub fn begin_group(&mut self) {
		if self.group.is_some() {
			return;
		}
		let Some(i) = self.sel_idx() else { return };
		let file = self.doc.prims[i].key.file.clone();
		self.group = Some(Group {
			before: self.doc.texts.get(&file).cloned().unwrap_or_default(),
			hist_mark: self.doc.hist.depth().0,
			log_mark: self.log.len(),
			file
		});
	}

	pub fn end_group(
		&mut self,
		label: &str
	) {
		let Some(g) = self.group.take() else { return };
		self.doc.hist.truncate_done(g.hist_mark);
		let now = self.doc.texts.get(&g.file).cloned().unwrap_or_default();
		if now == g.before {
			self.log.truncate(g.log_mark);
		} else {
			self.doc.hist.record(diff(&g.file, &g.before, &now));
			self.log.fold_after(g.log_mark, label);
		}
	}

	// ---- editing the selection -----------------------------------------------------------

	fn done_as(
		&mut self,
		r: Result<(), String>,
		what: String
	) -> bool {
		match r {
			Ok(()) => {
				self.idle = 0.0;
				self.log.push(what.clone());
				self.say(what);
				true
			}
			Err(e) => {
				self.say(e);
				false
			}
		}
	}

	fn need_selection(&mut self) -> Option<usize> {
		let i = self.sel_idx();
		if i.is_none() {
			self.say("Nothing is selected. Click an object first.");
		}
		i
	}

	/// Move by `world` metres exactly (the caller did any snapping).
	pub fn nudge_exact(
		&mut self,
		world: Vec3
	) -> bool {
		let Some(i) = self.need_selection() else {
			return false;
		};
		let local = self.local_dir(i, world);
		let r = self.doc.edit_item(i, |t| edit::nudge(t, local));
		let w = format!("Moved {}", self.kind_name(i));
		self.done_as(r, w)
	}

	/// Grow along world `axis` by `amount` on its positive (or negative) face.
	pub fn resize_world(
		&mut self,
		axis: usize,
		positive: bool,
		amount: f32
	) -> bool {
		let Some(i) = self.need_selection() else {
			return false;
		};
		let mut world = Vec3::ZERO;
		world[axis] = 1.0;
		let local = self.local_dir(i, world);
		let a = (0..3)
			.max_by(|x, y| local[*x].abs().total_cmp(&local[*y].abs()))
			.unwrap_or(0);
		let grow_max = (local[a] >= 0.0) == positive;
		let r = self.doc.edit_item(i, |t| edit::resize(t, a, grow_max, amount));
		let w = format!("Resized {}", self.kind_name(i));
		self.done_as(r, w)
	}

	pub fn rotate_by(
		&mut self,
		deg: f32
	) -> bool {
		let Some(i) = self.need_selection() else {
			return false;
		};
		let r = self.doc.edit_item(i, |t| edit::rotate_deg(t, deg));
		let w = format!("Turned {}", self.kind_name(i));
		self.done_as(r, w)
	}

	pub fn set_material(
		&mut self,
		name: &str
	) {
		let Some(i) = self.need_selection() else { return };
		let r = self.doc.edit_item(i, |t| edit::set_material(t, name));
		let w = format!("Set material of {} to {name}", self.kind_name(i));
		self.done_as(r, w);
	}

	/// The material of the selection, if it has one.
	pub fn sel_material(&self) -> Option<String> {
		edit::material(self.item_text(self.sel_idx()?)?)
	}

	/// The world position a Position field shows: a box's low corner, else the base centre.
	fn pos_ref(
		&self,
		i: usize
	) -> Option<Vec3> {
		let (lo, hi) = self.doc.prims[i].bounds?;
		let boxy = self.item_text(i).is_some_and(|t| edit::field(t, "min").is_some());
		Some(if boxy {
			lo
		} else {
			Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5)
		})
	}

	/// Can the size be typed? Boxes, pieces, slabs and walls with openings.
	pub fn has_size(
		&self,
		i: usize
	) -> bool {
		let Some(t) = self.item_text(i) else { return false };
		let kind = &self.doc.prims[i].kind;
		self.doc.prims[i].bounds.is_some()
			&& ((edit::field(t, "min").is_some() && edit::field(t, "max").is_some())
				|| matches!(kind.as_str(), "Piece" | "Slab" | "HoledWall"))
	}

	pub fn field_value(
		&self,
		f: Field
	) -> Option<f32> {
		let i = self.sel_idx()?;
		if f == Field::Angle {
			return self.item_text(i).and_then(edit::yaw_of);
		}
		let (lo, hi) = self.doc.prims[i].bounds?;
		match f {
			Field::Pos(a) => self.pos_ref(i).map(|p| p[a]),
			Field::Size(a) => self.has_size(i).then(|| (hi - lo)[a]),
			Field::Angle => None
		}
	}

	pub fn set_field(
		&mut self,
		f: Field,
		v: f32
	) -> bool {
		let Some(cur) = self.field_value(f) else {
			return false;
		};
		let d = v - cur;
		if d.abs() < 1e-5 {
			return true;
		}
		match f {
			Field::Pos(a) => {
				let mut w = Vec3::ZERO;
				w[a] = d;
				self.nudge_exact(w)
			}
			Field::Size(a) => self.resize_world(a, true, d),
			Field::Angle => self.rotate_by(d)
		}
	}

	/// Items inside the selection (children of a group, room or prefab), and how many copies of the
	/// selected item exist.
	pub fn delete_scope(&self) -> Option<(usize, usize)> {
		let i = self.sel_idx()?;
		let inside = self
			.doc
			.prims
			.iter()
			.enumerate()
			.filter(|(j, p)| {
				p.first && {
					let mut q = p.parent;
					let mut hit = false;
					while let Some(k) = q {
						if k == i {
							hit = true;
							break;
						}
						q = self.doc.prims[k].parent;
					}
					hit && *j != i
				}
			})
			.count();
		let copies = self.doc.prims.iter().filter(|p| p.key == self.doc.prims[i].key).count();
		Some((inside, copies))
	}

	/// Delete, asking first when more than one thing goes.
	pub fn request_delete(&mut self) {
		let Some((inside, copies)) = self.delete_scope() else {
			return self.say("Nothing is selected. Click an object first.");
		};
		let count = (1 + inside) * copies.max(1);
		if count > 1 {
			self.modal = Modal::ConfirmDelete { count };
		} else {
			self.delete_selected();
		}
	}

	pub fn delete_selected(&mut self) {
		let Some(i) = self.sel_idx() else { return };
		let name = self.kind_name(i);
		let (file, span) = (self.doc.prims[i].key.file.clone(), self.doc.prims[i].span.clone());
		let text = &self.doc.texts[&file];
		let new = edit::splice(text, edit::delete_range(text, span), "");
		let r = self.doc.set_text(&file, new);
		if r.is_ok() {
			self.sel = None;
		}
		self.done_as(r, format!("Deleted {name}"));
	}

	// ---- adding --------------------------------------------------------------------------

	pub fn placeable(
		&self,
		p: Placing
	) -> Option<&'static templates::Placeable> {
		(if p.prefab { PREFABS } else { PALETTE }).get(p.index)
	}

	/// The material new things get: the selection's, else the map's first, else "grey".
	pub fn default_material(&self) -> String {
		self.sel_material()
			.or_else(|| self.doc.materials.first().cloned())
			.unwrap_or_else(|| "grey".into())
	}

	/// Insert the item being placed at `at` (end of the root file's list) and select it.
	pub fn place_at(
		&mut self,
		at: Vec3
	) {
		let Some(p) = self.placing.and_then(|p| self.placeable(p)) else {
			return;
		};
		let mut text = (p.make)(at, &self.default_material());
		// From the object library: the Prop, with the chosen model.
		let model = self.place_model.take();
		let label = match &model {
			Some(m) if p.label == "Prop" => {
				text = text.replace("wooden_crate_01", m);
				super::templates::pretty_model(m)
			}
			_ => p.label.to_string()
		};
		let root = self.doc.root.clone();
		let Some(Ok(sp)) = self.doc.scans.get(&root).map(|s| s.as_ref().map(|f| &f.raw)) else {
			return self.show_error(
				"Cannot add here",
				"The map file has a typing mistake right now, so there is nowhere to add things. Press Undo, or Reload."
			);
		};
		let (Some(close), n) = (sp.items_close, sp.items.len()) else {
			return self.show_error(
				"Cannot add here",
				"This map file has no list of objects to add to. Open a map made with \"New map\" or a map with an \"items\" list."
			);
		};
		let t = &self.doc.texts[&root];
		let (pos, ins) = edit::insert_last(t, close, &text);
		let new = edit::splice(t, pos..pos, &ins);
		match self.doc.set_text(&root, new) {
			Ok(()) => {
				self.sel = Some((
					ItemKey {
						file: root,
						list: "items".into(),
						path: vec![n]
					},
					0
				));
				self.log.push(format!("Added {label}"));
				self.say(format!(
					"Added {label}. Drag its arrows to fine-tune, or type an angle to turn it. Click Add to put down another."
				));
				self.idle = 0.0;
				self.placing = None;
				self.tour_event(Event::Added);
			}
			Err(e) => self.show_error("Could not add that", e)
		}
	}

	// ---- files ---------------------------------------------------------------------------

	pub fn files_page(&self) -> Vec<(usize, &String)> {
		self.files
			.iter()
			.enumerate()
			.skip(self.page * PER_PAGE)
			.take(PER_PAGE)
			.collect()
	}

	pub fn pages(
		&self,
		total: usize,
		per: usize
	) -> usize {
		total.div_ceil(per).max(1)
	}

	/// Open another map file, asking first about unsaved changes.
	pub fn open_path(
		&mut self,
		path: std::path::PathBuf
	) {
		if self.dirty() {
			self.modal = Modal::Unsaved(Pending::Open(path));
		} else {
			self.load_map(path);
		}
	}

	pub fn load_map(
		&mut self,
		path: std::path::PathBuf
	) {
		if let Ok(mut o) = super::OVERRIDE.lock() {
			*o = Some(path.clone());
		}
		self.doc = super::save::Doc::load(&path);
		self.refresh_files(&path);
		self.sel = None;
		self.log.clear();
		self.placing = None;
		self.cam_ready = false;
		self.want_restart = true;
		self.modal = Modal::None;
		self.say(format!(
			"Opened {}.",
			path.file_name().map(|f| f.to_string_lossy()).unwrap_or_default()
		));
	}

	pub fn refresh_files(
		&mut self,
		path: &std::path::Path
	) {
		let maps = crate::maps::data::maps_dir();
		self.base = if path.starts_with(&maps) {
			maps
		} else {
			path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
		};
		self.files = super::save::list_ron(&self.base);
	}

	pub fn create_map(&mut self) {
		let typed = self.name_input.clone().unwrap_or_default();
		let Some(name) = templates::map_file_name(&typed) else {
			return self.show_error(
				"Pick a name",
				"Type a name for the new map using letters and numbers, for example \"my room\"."
			);
		};
		let dir = crate::maps::data::maps_dir();
		let path = dir.join(&name);
		if path.exists() {
			return self.show_error(
				"That name is taken",
				format!("A map called {name} already exists. Pick another name, or open it with Open...")
			);
		}
		let title = name.trim_end_matches(".ron");
		match std::fs::write(&path, templates::new_map(title)) {
			Ok(()) => {
				self.name_input = None;
				self.open_path(path);
			}
			Err(e) => self.show_error(
				"Could not create the map",
				format!("{name} could not be written ({e}).")
			)
		}
	}

	// ---- saving --------------------------------------------------------------------------

	pub fn save(&mut self) {
		match self.doc.save() {
			Ok(f) if f.is_empty() => self.say("Nothing to save: everything is already saved."),
			Ok(f) => {
				self.say(format!(
					"Saved {}. A backup of the old file is in the .backups folder. The game rebuilds the map now.",
					f.join(", ")
				));
				self.tour_event(Event::Saved);
			}
			Err(e) => {
				self.modal = Modal::Error {
					title:   "Could not save".into(),
					problem: Problem {
						text: e.text.clone(),
						..e.problem.clone()
					}
				};
			}
		}
	}

	/// Drop edits and read the files again.
	pub fn reload(&mut self) {
		let path = self.doc.dir.join(&self.doc.root);
		self.doc = super::save::Doc::load(&path);
		self.refresh_files(&path);
		self.log.clear();
		if self.sel_idx().is_none() {
			self.sel = None;
		}
		self.want_restart = true;
		self.say("Read the file again. Your unsaved changes were dropped.");
	}

	/// Select the item a problem points at and fly there.
	pub fn jump_to(
		&mut self,
		p: &Problem
	) {
		let Some(file) = p.file.clone().or_else(|| Some(self.doc.root.clone())) else {
			return;
		};
		let by_line = p.line.and_then(|l| {
			self.doc
				.prims
				.iter()
				.enumerate()
				.filter(|(_, q)| q.key.file == file && q.line <= l && q.bounds.is_some())
				.max_by_key(|(_, q)| q.line)
				.map(|(i, _)| i)
		});
		let by_path = (!p.path.is_empty())
			.then(|| {
				self.doc
					.prims
					.iter()
					.position(|q| q.key.file == file && q.key.list == "items" && q.key.path == p.path && q.first)
			})
			.flatten();
		match by_line.or(by_path) {
			Some(i) => {
				self.select(Some(i));
				if self.doc.prims[i].bounds.is_some() {
					self.focus_on(i);
				}
				self.say("This is the object the problem is about.");
			}
			None => self.say(match p.line {
				Some(l) => format!("The problem is at line {l} of {file}. Open it in a text editor to see it."),
				None => format!("The problem is somewhere in {file}.")
			})
		}
		self.modal = Modal::None;
	}

	// ---- one entry point for buttons and keys --------------------------------------------

	pub fn run(
		&mut self,
		cmd: Cmd
	) {
		match cmd {
			Cmd::Act(a) => self.act(a),
			Cmd::Close => {
				if self.modal == Modal::Welcome {
					tour::mark_seen();
				}
				self.modal = Modal::None;
				self.name_input = None;
			}
			Cmd::Place(prefab, index) => {
				self.placing = Some(Placing { prefab, index });
				self.modal = Modal::None;
				self.tool = if self.tool == Tool::Select {
					Tool::Move
				} else {
					self.tool
				};
				self.say("Move the mouse to where it should go and click. Esc cancels.");
			}
			Cmd::OpenLibrary => {
				if self.models.is_empty() {
					self.models = super::templates::list_models();
				}
				self.page = 0;
				self.modal = Modal::Library;
			}
			Cmd::PlaceModel(i) => {
				let Some(m) = self.models.get(i).cloned() else { return };
				let Some(index) = PALETTE.iter().position(|p| p.label == "Prop") else { return };
				self.place_model = Some(m.clone());
				self.placing = Some(Placing { prefab: false, index });
				self.modal = Modal::None;
				self.tool = if self.tool == Tool::Select {
					Tool::Move
				} else {
					self.tool
				};
				self.say(format!(
					"{}: move the mouse to where it should go and click. Esc cancels.",
					super::templates::pretty_model(&m)
				));
			}
			Cmd::CancelPlace => {
				self.placing = None;
				self.place_model = None;
				self.say("Cancelled.");
			}
			Cmd::Material(m) => {
				self.set_material(&m);
				self.modal = Modal::None;
			}
			Cmd::OpenMaterials => {
				if self.sel_material().is_some() {
					self.page = 0;
					self.modal = Modal::Materials;
				}
			}
			Cmd::OpenFile(i) => {
				let Some(name) = self.files.get(i).cloned() else { return };
				let path = self.base.join(&name);
				let inside = self.doc.texts.keys().find(|k| self.doc.dir.join(k) == path).cloned();
				match inside {
					Some(k) if self.doc.dir.join(&self.doc.root) != path => {
						let first = self
							.doc
							.prims
							.iter()
							.position(|p| p.key.file == k && p.bounds.is_some() && p.first);
						self.modal = Modal::None;
						match first {
							Some(p) => {
								self.select(Some(p));
								self.focus_on(p);
								self.say(format!("{k} is part of this map. Jumped to its first object."));
							}
							None => self.say(format!("{k} has no objects to show."))
						}
					}
					Some(_) => {
						self.modal = Modal::None;
						self.say("That map is already open.");
					}
					None => self.open_path(path)
				}
			}
			Cmd::Page(d) => self.page = (self.page as i32 + d).max(0) as usize,
			Cmd::HistoryTo(n) => self.history_to(n),
			Cmd::JumpToProblem => {
				if let Modal::Error { problem, .. } = self.modal.clone() {
					self.jump_to(&problem);
				}
			}
			Cmd::ConfirmDelete => {
				self.modal = Modal::None;
				self.delete_selected();
			}
			Cmd::SaveThen => {
				let pending = if let Modal::Unsaved(p) = &self.modal {
					Some(p.clone())
				} else {
					None
				};
				self.save();
				if self.dirty() {
					return; // refused: the error dialog is up
				}
				self.modal = Modal::None;
				if let Some(p) = pending {
					self.then(p);
				}
			}
			Cmd::DiscardThen => {
				if let Modal::Unsaved(p) = self.modal.clone() {
					self.modal = Modal::None;
					for f in self.doc.dirty_files().iter().map(|s| s.to_string()).collect::<Vec<_>>() {
						if let Some(d) = self.doc.disk.get(&f).cloned() {
							self.doc.texts.insert(f, d);
						}
					}
					self.doc.reindex();
					self.then(p);
				}
			}
			Cmd::StartTour => {
				self.tour.restart();
				self.modal = Modal::None;
			}
			Cmd::SkipTour => {
				self.tour.skip();
				self.modal = Modal::None;
				tour::mark_seen();
				self.say("Tour skipped. The ? button shows the cheat sheet, and Tour in the top bar starts it again.");
			}
			Cmd::NextTourStep => {
				self.tour.next();
				if !self.tour.active {
					tour::mark_seen();
				}
			}
			Cmd::CreateMap => self.create_map(),
			Cmd::ToggleAdvanced => self.advanced = !self.advanced,
			Cmd::ToggleLive => {
				self.live = !self.live;
				self.say(if self.live {
					"Live preview on: every change is saved at once (with a backup) so the world follows."
				} else {
					"Live preview off: press Save to see changes in the world."
				});
			}
			Cmd::ToggleLabels => self.labels = !self.labels,
			Cmd::Field(_) => {}
		}
	}

	fn then(
		&mut self,
		p: Pending
	) {
		match p {
			Pending::Open(path) => self.load_map(path),
			Pending::Quit => self.want_exit = true,
			Pending::Reload => self.reload()
		}
	}

	pub fn act(
		&mut self,
		a: Action
	) {
		if a.needs_selection() && self.sel_idx().is_none() {
			return self.say("Click an object first, then use that button.");
		}
		match a {
			Action::Open => {
				self.page = 0;
				self.modal = Modal::Files;
			}
			Action::NewMap => {
				self.name_input = Some(String::new());
				self.modal = Modal::NewMap;
			}
			Action::Save => self.save(),
			Action::Reload => {
				if self.dirty() {
					self.modal = Modal::Unsaved(Pending::Reload);
				} else {
					self.reload();
				}
			}
			Action::Undo => self.undo(),
			Action::Redo => self.redo(),
			Action::History => self.modal = Modal::History,
			Action::Select => self.tool = Tool::Select,
			Action::Move => self.tool = Tool::Move,
			Action::Resize => self.tool = Tool::Resize,
			Action::Rotate => self.tool = Tool::Rotate,
			Action::Add => {
				self.modal = Modal::Add;
				self.placing = None;
			}
			Action::Duplicate => self.duplicate(),
			Action::Delete => self.request_delete(),
			Action::TopView => {
				self.map_view = !self.map_view;
				let s = if self.map_view {
					"Top view. W A S D pan, scroll zooms, Q and E cut away roofs. Click an object to select it."
				} else {
					"Back in the 3D view."
				};
				self.say(s);
			}
			Action::Home => {
				self.map_view = false;
				self.cam_ready = false;
				self.say("Flew back to an overview of the map.");
			}
			Action::Focus => {
				if let Some(i) = self.sel_idx() {
					self.focus_on(i);
				}
			}
			Action::Walk => self.want_walk = Some(self.walk.is_none()),
			Action::Snap => {
				self.snap = !self.snap;
				let s = if self.snap {
					format!("Snap on: things jump to a {} m grid.", self.grid)
				} else {
					"Snap off: free placement in 1 cm steps.".into()
				};
				self.say(s);
			}
			Action::Grid => {
				let i = super::GRIDS
					.iter()
					.position(|g| (*g - self.grid).abs() < 1e-4)
					.unwrap_or(3);
				self.grid = super::GRIDS[(i + 1) % super::GRIDS.len()];
				self.snap = true;
				self.say(format!("Grid is now {} m.", self.grid));
			}
			Action::Help => self.modal = Modal::Help,
			Action::Tour => {
				self.tour.restart();
				self.modal = Modal::None;
			}
			Action::Quit => {
				if self.dirty() {
					self.modal = Modal::Unsaved(Pending::Quit);
				} else {
					self.want_exit = true;
				}
			}
			Action::TurnLeft => {
				self.rotate_by(-90.0);
			}
			Action::TurnRight => {
				self.rotate_by(90.0);
			}
		}
	}

	/// Whether a toolbar action can do anything right now, and whether it is switched on.
	pub fn state_of(
		&self,
		a: Action
	) -> (bool, bool) {
		let (undo, redo) = self.log.depth();
		let enabled = match a {
			Action::Undo => undo > 0,
			Action::Redo => redo > 0,
			Action::History => undo + redo > 0,
			x if x.needs_selection() => self.sel_idx().is_some(),
			Action::Save => true,
			_ => true
		};
		let active = match a {
			Action::Select => self.tool == Tool::Select,
			Action::Move => self.tool == Tool::Move,
			Action::Resize => self.tool == Tool::Resize,
			Action::Rotate => self.tool == Tool::Rotate,
			Action::TopView => self.map_view,
			Action::Walk => self.walk.is_some(),
			Action::Snap => self.snap,
			Action::Add => self.placing.is_some() || self.modal == Modal::Add,
			Action::Save => self.dirty(),
			_ => false
		};
		(enabled, active)
	}
}
