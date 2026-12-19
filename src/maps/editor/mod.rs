//! The map editor: `cargo run --release -- --edit assets/maps/test.ron`. The map is built as in
//! `--map` (and rebuilt on save by the hot reload); over it a free camera, a toolbar, click
//! selection, 3D handles and a property panel that write back into the RON text.
//! See docs/map-editor.md.
//!
//! Pure logic, unit-tested without a window: `edit` (text edits, undo records), `gizmo_math`,
//! `problems` (plain-English errors), `tour`, `templates`, `backup`, `log`, `typing`, `tips`,
//! `actions` (what buttons exist), `state` (the interface's data).
//! With the world: `select` (items placed, picking), `save` (files in memory), `ops` (what a
//! button does), `input` (keys and mouse), `gizmo` (handles), `chrome` (toolbar, status bar),
//! `panel` (properties), `dialogs` (menus and messages), `walk` (test-walking), `ui` (outlines, labels).

pub mod actions;
pub mod backup;
mod chrome;
mod dialogs;
pub mod edit;
mod gizmo;
pub mod gizmo_math;
mod input;
pub mod log;
mod ops;
mod panel;
pub mod problems;
pub mod save;
pub mod select;
mod shots;
pub mod state;
pub mod templates;
mod theme;
pub mod tips;
pub mod tour;
pub mod typing;
mod ui;
mod walk;

use std::{
	path::{Path, PathBuf},
	sync::Mutex
};

use actions::Tool;
use bevy::{app::AppExit, input::mouse::AccumulatedMouseMotion, input::mouse::AccumulatedMouseScroll, prelude::*, camera::OrthographicProjection, camera::PerspectiveProjection, camera::ScalingMode, transform::TransformSystems, window::CursorGrabMode, window::PrimaryWindow};
use save::Doc;
use select::ItemKey;
use state::{Cmd, Drag, FieldState, Group, Handle, Modal, Placing, WalkSave};

use crate::{player::WorldCamera, Controls};

/// A map file picked in the file list (replaces `--edit`'s file once the editor runs).
static OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn flag(name: &str) -> bool {
	std::env::args().any(|a| a == name)
}

/// Is the editor on (`--edit`, or `--edit-shot` for the screenshot run)?
pub fn active() -> bool {
	flag("--edit") || flag("--edit-shot")
}

/// The map file the editor opens: a file picked in its list, else `--edit <file>`, else the test map.
pub fn target() -> Option<PathBuf> {
	if !active() {
		return None;
	}
	if let Some(p) = OVERRIDE.lock().ok().and_then(|o| o.clone()) {
		return Some(p);
	}
	let mut args = std::env::args();
	while let Some(a) = args.next() {
		if a == "--edit" {
			if let Some(p) = args.next().filter(|p| !p.starts_with("--")) {
				return Some(PathBuf::from(p));
			}
		} else if let Some(p) = a.strip_prefix("--edit=") {
			return Some(PathBuf::from(p));
		}
	}
	Some(crate::maps::data::maps_dir().join("test.ron"))
}

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		let Some(path) = target() else { return };
		let doc = Doc::load(&path);
		let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
		app.insert_resource(Editor::new(doc, base))
			.add_systems(
				Update,
				(
					(
						hold_controls,
						theme::scale,
						chrome::ensure_ui,
						input::buttons,
						keys,
						input::typing
					)
						.chain(),
					(
						input::pointer,
						input::fields,
						look_grab,
						poll_disk,
						process,
						walk::apply
					)
						.chain(),
					(
						theme::button_look,
						chrome::update,
						chrome::tooltip,
						panel::sync,
						dialogs::sync,
						ui::gizmo_style,
						gizmo::draw,
						ui::draw,
						ui::labels,
						tune_camera
					)
						.chain()
				)
					.chain()
			)
			.add_systems(PostUpdate, fly.before(TransformSystems::Propagate));
		if flag("--edit-shot") {
			app.add_systems(Update, shots::run);
		}
	}
}

/// Everything the editor knows about the session.
#[derive(Resource)]
pub struct Editor {
	pub doc:          Doc,
	/// The folder the file list shows.
	pub base:         PathBuf,
	pub files:        Vec<String>,
	/// The selected instance: its item and which copy of it.
	pub sel:          Option<(ItemKey, usize)>,
	pub hover:        Option<usize>,
	pub grid:         f32,
	pub snap:         bool,
	pub map_view:     bool,
	pub labels:       bool,
	/// Write to disk shortly after every edit, so the world follows.
	pub live:         bool,
	/// Seconds since the last edit (for `live`).
	pub idle:         f32,
	pub status:       String,
	pub status_age:   f32,
	pub cam_pos:      Vec3,
	pub yaw:          f32,
	pub pitch:        f32,
	/// Map view: the metres shown top to bottom, the point in the middle, the height of the cut.
	pub zoom:         f32,
	pub focus:        Vec2,
	pub cut:          f32,
	pub cam_ready:    bool,
	/// The mouse is over a panel (clicks do not select, the wheel does not fly).
	pub over_ui:      bool,
	// --- the interface ---
	pub tool:         Tool,
	pub modal:        Modal,
	pub cmds:         Vec<Cmd>,
	pub log:          log::HistoryLog,
	pub tour:         tour::Tour,
	pub placing:      Option<Placing>,
	/// The model the object library is placing (a `Prop` with this model).
	pub place_model:  Option<String>,
	/// Every model in assets/models, for the object library (read when it opens).
	pub models:       Vec<String>,
	/// Where the see-through preview of what is being added sits.
	pub ghost:        Option<Vec3>,
	pub drag:         Option<Drag>,
	pub hover_handle: Option<Handle>,
	pub field:        Option<FieldState>,
	/// The free-text box of the New map dialog.
	pub name_input:   Option<String>,
	pub advanced:     bool,
	pub group:        Option<Group>,
	pub walk:         Option<WalkSave>,
	/// The page of the file list or material picker.
	pub page:         usize,
	pub ui_scale:     f32,
	pub cursor:       Vec2,
	pub want_restart: bool,
	pub want_exit:    bool,
	pub want_walk:    Option<bool>,
	pub drag_label:   Option<String>,
	/// A screenshot script is holding a handle (no mouse button is down).
	pub scripted:     bool
}

pub const GRIDS: [f32; 5] = [0.05, 0.1, 0.25, 0.5, 1.0];

impl Editor {
	fn new(
		doc: Doc,
		base: PathBuf
	) -> Self {
		let path = doc.dir.join(&doc.root);
		let _ = base;
		let mut e = Editor {
			doc,
			base: PathBuf::new(),
			files: Vec::new(),
			sel: None,
			hover: None,
			grid: 0.5,
			snap: true,
			map_view: false,
			labels: false,
			live: true,
			idle: 0.0,
			status: String::new(),
			status_age: 0.0,
			cam_pos: Vec3::new(0.0, 8.0, 14.0),
			yaw: 0.0,
			pitch: -0.5,
			zoom: 40.0,
			focus: Vec2::ZERO,
			cut: 3.0,
			cam_ready: false,
			over_ui: false,
			tool: Tool::Move,
			modal: Modal::None,
			cmds: Vec::new(),
			log: default(),
			tour: tour::Tour::new(false),
			placing: None,
			place_model: None,
			models: Vec::new(),
			ghost: None,
			drag: None,
			hover_handle: None,
			field: None,
			name_input: None,
			advanced: false,
			group: None,
			walk: None,
			page: 0,
			ui_scale: 1.0,
			cursor: Vec2::ZERO,
			want_restart: false,
			want_exit: false,
			want_walk: None,
			drag_label: None,
			scripted: false
		};
		e.refresh_files(&path);
		if !flag("--edit-shot") && !tour::seen_before() {
			e.modal = Modal::Welcome;
		}
		let (n, files) = (e.doc.prims.len(), e.doc.texts.len());
		if let Some(first) = e.doc.errors.first() {
			let p = problems::explain(first);
			e.say(format!(
				"This map has {} problem(s) already: {}",
				e.doc.errors.len(),
				p.text
			));
		} else {
			e.say(format!(
				"Opened {} ({n} objects in {files} file(s)). Click an object to select it.",
				e.doc.root
			));
		}
		e
	}

	pub fn say(
		&mut self,
		s: impl Into<String>
	) {
		self.status = s.into();
		self.status_age = 0.0;
	}

	pub fn sel_idx(&self) -> Option<usize> {
		let (k, n) = self.sel.as_ref()?;
		self.doc.find(k, *n)
	}

	pub fn select(
		&mut self,
		idx: Option<usize>
	) {
		self.sel = idx.map(|i| (self.doc.prims[i].key.clone(), self.doc.nth(i)));
	}

	pub fn step(
		&self,
		big: bool
	) -> f32 {
		(if self.snap { self.grid } else { 0.05 }) * if big { 4.0 } else { 1.0 }
	}

	/// Is a number or a name being typed (so shortcuts must stay out of the way)?
	pub fn typing(&self) -> bool {
		self.field.as_ref().is_some_and(|f| f.typing.is_some())
			|| (self.name_input.is_some() && self.modal == Modal::NewMap)
	}

	/// A world direction as seen by an item placed under its parent's transform.
	fn local_dir(
		&self,
		idx: usize,
		world: Vec3
	) -> Vec3 {
		let xf = &self.doc.prims[idx].xf;
		let o = xf.point(Vec3::ZERO);
		Vec3::new(
			(xf.point(Vec3::X) - o).dot(world),
			(xf.point(Vec3::Y) - o).dot(world),
			(xf.point(Vec3::Z) - o).dot(world)
		)
	}

	/// Arrow keys: move by a grid step, bending onto the grid when snapping.
	pub fn nudge(
		&mut self,
		world: Vec3
	) {
		let Some(i) = self.sel_idx() else {
			return self.say("Nothing is selected. Click an object first.");
		};
		let local = self.local_dir(i, world);
		let (snap, grid) = (self.snap, self.grid);
		let r = self.doc.edit_item(i, |t| {
			let d = match (snap, edit::anchor(t)) {
				(true, Some(a)) => edit::snap_delta(a, local, grid),
				_ => local
			};
			edit::nudge(t, d)
		});
		let w = format!("Moved {}", self.kind_name(i));
		self.finish(r, w);
	}

	fn finish(
		&mut self,
		r: Result<(), String>,
		what: String
	) {
		match r {
			Ok(()) => {
				self.idle = 0.0;
				self.log.push(what.clone());
				self.say(what);
			}
			Err(e) => self.say(e)
		}
	}

	pub fn cycle_material(
		&mut self,
		dir: i32
	) {
		let Some(i) = self.sel_idx() else {
			return self.say("Nothing is selected. Click an object first.");
		};
		let mats = self.doc.materials.clone();
		if mats.is_empty() {
			return self.say("This map defines no materials.");
		}
		let r = self.doc.edit_item(i, |t| {
			let cur = edit::material(t).and_then(|m| mats.iter().position(|x| *x == m));
			let next = match cur {
				Some(c) => (c as i32 + dir).rem_euclid(mats.len() as i32) as usize,
				None => 0
			};
			edit::set_material(t, &mats[next])
		});
		let w = format!("Changed the material of {}", self.kind_name(i));
		self.finish(r, w);
	}

	pub fn duplicate(&mut self) {
		let Some(i) = self.sel_idx() else {
			return self.say("Nothing is selected. Click an object first.");
		};
		let name = self.kind_name(i);
		let p = &self.doc.prims[i];
		let (key, file, span) = (p.key.clone(), p.key.file.clone(), p.span.clone());
		let off = self.local_dir(i, Vec3::X * self.step(false));
		let text = &self.doc.texts[&file];
		let item = &text[span.clone()];
		let copy = edit::nudge(item, off).unwrap_or_else(|| item.to_string());
		let (at, ins) = edit::insert_after(text, span, &copy);
		let new = edit::splice(text, at..at, &ins);
		let r = self.doc.set_text(&file, new);
		if r.is_ok() {
			let mut k = key;
			if let Some(l) = k.path.last_mut() {
				*l += 1;
			}
			self.sel = Some((k, 0));
		}
		self.finish(r, format!("Duplicated {name}"));
	}

	/// Put the camera where it can see instance `i`.
	pub fn focus_on(
		&mut self,
		i: usize
	) {
		let Some((lo, hi)) = self.doc.prims[i].bounds else {
			return;
		};
		let c = (lo + hi) * 0.5;
		self.focus = Vec2::new(c.x, c.z);
		let dist = (hi - lo).length().max(1.0) * 1.2 + 3.0;
		let pos = c + Vec3::new(0.4, 0.5, 1.0).normalize() * dist;
		let fwd = (c - pos).normalize();
		self.cam_pos = pos;
		self.yaw = (-fwd.x).atan2(-fwd.z);
		self.pitch = fwd.y.asin();
		self.cam_ready = true;
	}

	/// The first camera: at the spawn point if the map has one, else over the middle of the items.
	fn home(&mut self) {
		self.cam_ready = true;
		let root = self.doc.texts.get(&self.doc.root).cloned().unwrap_or_default();
		let spawn = crate::maps::data::parse::item_fields(&format!("R{root}"))
			.into_iter()
			.find(|(k, _)| k == "spawn")
			.and_then(|(_, r)| {
				let v = format!("R{root}")[r].to_string();
				crate::maps::data::parse::item_fields(&format!("R{v}"))
					.into_iter()
					.find(|(k, _)| k == "pos")
					.and_then(|(_, r)| edit::parse_v3(&format!("R{v}")[r]))
			});
		let boxes: Vec<_> = self
			.doc
			.prims
			.iter()
			.filter(|p| !p.container)
			.filter_map(|p| p.bounds)
			.collect();
		let centre = if boxes.is_empty() {
			Vec3::ZERO
		} else {
			boxes.iter().map(|b| (b.0 + b.1) * 0.5).sum::<Vec3>() / boxes.len() as f32
		};
		match spawn {
			Some(s) => {
				self.cam_pos = s + Vec3::new(0.0, 4.0, 6.0);
				self.pitch = -0.4;
				self.yaw = 0.0;
				self.focus = Vec2::new(s.x, s.z);
			}
			None => {
				self.cam_pos = centre + Vec3::new(0.0, 10.0, 16.0);
				self.pitch = -0.5;
				self.focus = Vec2::new(centre.x, centre.z);
			}
		}
	}
}

/// Hands the screen over: no pause menu, no player input, free cursor (unless walking round).
fn hold_controls(
	mut controls: ResMut<Controls>,
	ed: Res<Editor>
) {
	let walking = ed.walk.is_some();
	controls.frozen = !walking;
	controls.locked = walking;
}

/// The world camera does without what assumes a perspective view or hides the geometry (depth of
/// field, ambient occlusion, reflections, fog), is lit evenly, and the hands and torch are put away.
fn tune_camera(
	mut commands: Commands,
	cams: Query<Entity, (With<WorldCamera>, Without<Tuned>)>,
	mut vm: Query<&mut bevy::camera::visibility::RenderLayers, (With<crate::viewmodel::VmCamera>, Without<WorldCamera>)>
) {
	for e in &cams {
		commands
			.entity(e)
			.insert((
				Tuned,
				AmbientLight {
					color: Color::WHITE,
					brightness: 2500.0,
					..default()
				}
			))
			.remove::<(
				bevy::post_process::dof::DepthOfField,
				bevy::pbr::ScreenSpaceAmbientOcclusion,
				bevy::pbr::ScreenSpaceReflections,
				bevy::pbr::DistanceFog
			)>()
			.with_children(|c| {
				// A torch that is always on, wherever the editor looks.
				c.spawn((
					EditorTorch,
					SpotLight {
						intensity: TORCH_LUMENS,
						range: 60.0,
						radius: 0.05,
						outer_angle: 0.7,
						inner_angle: 0.25,
						shadow_maps_enabled: false,
						..default()
					},
					Transform::default()
				));
			});
	}
	// (That camera draws the interface too: it stays on, looking at a layer nothing is on.)
	for mut l in &mut vm {
		if *l != bevy::camera::visibility::RenderLayers::layer(7) {
			*l = bevy::camera::visibility::RenderLayers::layer(7);
		}
	}
}

#[derive(Component)]
struct Tuned;

/// The editor camera's always-on torch.
#[derive(Component)]
struct EditorTorch;

/// How bright that torch is.
const TORCH_LUMENS: f32 = 600_000.0;

/// Held keys repeat after a moment.
#[derive(Default)]
struct Repeat(std::collections::HashMap<KeyCode, f32>);

impl Repeat {
	fn fire(
		&mut self,
		keys: &ButtonInput<KeyCode>,
		k: KeyCode,
		dt: f32
	) -> bool {
		if keys.just_pressed(k) {
			self.0.insert(k, 0.35);
			true
		} else if keys.pressed(k) {
			let t = self.0.entry(k).or_insert(0.35);
			*t -= dt;
			if *t <= 0.0 {
				*t = 0.06;
				true
			} else {
				false
			}
		} else {
			false
		}
	}
}

/// Carry out what the buttons and keys asked for.
fn process(
	mut ed: ResMut<Editor>,
	mut menu: ResMut<crate::settings::Menu>,
	mut exit: MessageWriter<AppExit>,
	mut closes: MessageReader<bevy::window::WindowCloseRequested>
) {
	if closes.read().count() > 0 {
		ed.act(actions::Action::Quit);
	}
	let cmds = std::mem::take(&mut ed.cmds);
	for c in cmds {
		ed.run(c);
	}
	if std::mem::take(&mut ed.want_restart) {
		menu.restart = true;
	}
	if ed.want_exit {
		exit.write(AppExit::Success);
	}
}

fn keys(
	keys: Res<ButtonInput<KeyCode>>,
	time: Res<Time<Real>>,
	mut ed: ResMut<Editor>,
	mut rep: Local<Repeat>
) {
	let dt = time.delta_secs();
	let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
	let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
	let just = |k| keys.just_pressed(k);
	ed.status_age += dt;
	ed.idle += dt;
	use actions::Action as A;
	let send = |ed: &mut Editor, c: Cmd| ed.cmds.push(c);

	if ed.walk.is_some() {
		if just(KeyCode::Escape) || just(KeyCode::F4) {
			ed.want_walk = Some(false);
		}
		return;
	}
	if ed.typing() {
		return; // the keys belong to the text box
	}
	if just(KeyCode::Escape) {
		if ed.modal != Modal::None {
			send(&mut ed, Cmd::Close);
		} else if ed.placing.is_some() {
			send(&mut ed, Cmd::CancelPlace);
		} else if ed.drag.is_none() {
			ed.sel = None;
		}
		return;
	}
	if just(KeyCode::F1) || (shift && just(KeyCode::Slash)) {
		let c = if ed.modal == Modal::Help {
			Cmd::Close
		} else {
			Cmd::Act(A::Help)
		};
		send(&mut ed, c);
	}
	if ed.modal != Modal::None || ed.drag.is_some() {
		return;
	}
	if ctrl {
		for (k, c) in [
			(KeyCode::KeyZ, if shift { A::Redo } else { A::Undo }),
			(KeyCode::KeyY, A::Redo),
			(KeyCode::KeyS, A::Save),
			(KeyCode::KeyD, A::Duplicate),
			(KeyCode::KeyO, A::Open),
			(KeyCode::KeyN, A::NewMap)
		] {
			if just(k) {
				send(&mut ed, Cmd::Act(c));
			}
		}
		return;
	}
	for (k, c) in [
		(KeyCode::F5, A::Reload),
		(KeyCode::F2, A::TopView),
		(KeyCode::F4, A::Walk),
		(KeyCode::Home, A::Home),
		(KeyCode::KeyF, A::Focus),
		(KeyCode::Delete, A::Delete),
		(KeyCode::Insert, A::Add),
		(KeyCode::KeyG, A::Snap),
		(KeyCode::KeyH, A::Grid)
	] {
		if just(k) {
			send(&mut ed, Cmd::Act(c));
		}
	}
	if just(KeyCode::F3) {
		send(&mut ed, Cmd::ToggleLive);
	}
	if just(KeyCode::KeyL) {
		send(&mut ed, Cmd::ToggleLabels);
	}
	if just(KeyCode::KeyT) {
		ed.tool = ed.tool.next();
		let s = format!("Tool: {}", ed.tool.action().label());
		ed.say(s);
	}
	if just(KeyCode::KeyN) {
		send(&mut ed, Cmd::Place(false, 0));
	}
	if just(KeyCode::Tab) {
		let n = ed.doc.prims.len() as isize;
		let start = ed.sel_idx().map(|c| c as isize).unwrap_or(if shift { 0 } else { -1 });
		let next = (1..=n)
			.map(|k| (start + if shift { -k } else { k }).rem_euclid(n.max(1)) as usize)
			.find(|i| ed.doc.prims[*i].first);
		if next.is_some() {
			ed.select(next);
		}
	}
	if just(KeyCode::KeyU) {
		let parent = ed.sel_idx().and_then(|i| ed.doc.prims[i].parent);
		if parent.is_some() {
			ed.select(parent);
		}
	}
	if ed.map_view {
		return; // read only
	}
	let step = ed.step(shift);
	for (k, d) in [
		(KeyCode::ArrowLeft, Vec3::NEG_X),
		(KeyCode::ArrowRight, Vec3::X),
		(KeyCode::ArrowUp, Vec3::NEG_Z),
		(KeyCode::ArrowDown, Vec3::Z),
		(KeyCode::PageUp, Vec3::Y),
		(KeyCode::PageDown, Vec3::NEG_Y)
	] {
		if rep.fire(&keys, k, dt) {
			ed.nudge(d * step);
		}
	}
	for (k, a) in [(KeyCode::BracketRight, 1.0), (KeyCode::BracketLeft, -1.0)] {
		if rep.fire(&keys, k, dt) {
			let axis = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
				.iter()
				.position(|d| keys.pressed(*d))
				.unwrap_or(0);
			ed.resize_world(axis, true, a * step);
		}
	}
	if just(KeyCode::KeyR) {
		send(&mut ed, Cmd::Act(if shift { A::TurnLeft } else { A::TurnRight }));
	}
	if just(KeyCode::KeyM) {
		ed.cycle_material(if shift { -1 } else { 1 });
	}
}

/// Holding the right button grabs the mouse for looking round.
fn look_grab(
	mut windows: Query<&mut bevy::window::CursorOptions, With<PrimaryWindow>>,
	buttons: Res<ButtonInput<MouseButton>>,
	ed: Res<Editor>
) {
	if ed.walk.is_some() {
		return;
	}
	let Ok(mut w) = windows.single_mut() else { return };
	let want = buttons.pressed(MouseButton::Right) && !ed.map_view && ed.modal == Modal::None;
	let (mode, vis) = if want {
		(CursorGrabMode::Locked, false)
	} else {
		(CursorGrabMode::None, true)
	};
	if w.grab_mode != mode {
		w.grab_mode = mode;
		w.visible = vis;
	}
}

/// Pick up changes made to the files by something else; save when `live` and idle.
fn poll_disk(
	time: Res<Time<Real>>,
	mut ed: ResMut<Editor>,
	mut t: Local<f32>
) {
	*t += time.delta_secs();
	if ed.live && ed.idle > 0.6 && !ed.doc.dirty_files().is_empty() && ed.drag.is_none() && ed.group.is_none() {
		ed.save();
		ed.idle = 0.0;
		if matches!(ed.modal, Modal::Error { .. }) {
			ed.live = false; // do not keep trying while a problem is on screen
		}
	}
	if *t < 0.5 {
		return;
	}
	*t = 0.0;
	let (reloaded, conflicts) = ed.doc.poll_disk();
	if !reloaded.is_empty() {
		ed.say(format!(
			"{} was changed by another program, so it was read again.",
			reloaded.join(", ")
		));
	} else if !conflicts.is_empty() && ed.status_age > 4.0 {
		ed.say(format!(
			"{} changed on disk and has unsaved edits (F5 drops yours)",
			conflicts.join(", ")
		));
	}
}

/// The camera: free flight, or the top-down map view.
#[allow(clippy::too_many_arguments)]
fn fly(
	time: Res<Time<Real>>,
	keys: Res<ButtonInput<KeyCode>>,
	buttons: Res<ButtonInput<MouseButton>>,
	motion: Res<AccumulatedMouseMotion>,
	scroll: Res<AccumulatedMouseScroll>,
	mut ed: ResMut<Editor>,
	mut cams: Query<(&mut Transform, &mut Projection), With<WorldCamera>>
) {
	if ed.walk.is_some() {
		return; // the player's camera
	}
	if !ed.cam_ready {
		ed.home();
	}
	let dt = time.delta_secs().min(0.1);
	let held = |k| keys.pressed(k);
	let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
	let fast = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
		3.0
	} else {
		1.0
	};
	let axis = |neg: KeyCode, pos: KeyCode| (!ctrl && held(pos)) as i32 as f32 - (!ctrl && held(neg)) as i32 as f32;
	let (side, fwd, up) = (
		axis(KeyCode::KeyA, KeyCode::KeyD),
		axis(KeyCode::KeyS, KeyCode::KeyW),
		axis(KeyCode::KeyQ, KeyCode::KeyE)
	);
	let Ok((mut t, mut proj)) = cams.single_mut() else {
		return;
	};
	let wheel = if ed.over_ui { 0.0 } else { scroll.delta.y };

	if ed.map_view {
		let speed = ed.zoom * 0.6 * fast;
		ed.focus += Vec2::new(side, -fwd) * speed * dt;
		ed.cut = (ed.cut + up * 4.0 * dt).clamp(0.2, 60.0);
		ed.zoom = (ed.zoom * 0.85f32.powf(wheel)).clamp(4.0, 600.0);
		let want = OrthographicProjection {
			near: 0.0,
			far: ed.cut + 60.0,
			scaling_mode: ScalingMode::FixedVertical {
				viewport_height: ed.zoom
			},
			..OrthographicProjection::default_3d()
		};
		*proj = Projection::Orthographic(want);
		*t =
			Transform::from_translation(Vec3::new(ed.focus.x, ed.cut, ed.focus.y)).looking_to(Vec3::NEG_Y, Vec3::NEG_Z);
		return;
	}

	if !matches!(*proj, Projection::Perspective(_)) {
		*proj = Projection::Perspective(PerspectiveProjection {
			fov: crate::player::FOV_DEGREES.to_radians(),
			near: 0.05,
			far: 4000.0,
			..default()
		});
	}
	if buttons.pressed(MouseButton::Right) {
		ed.yaw -= motion.delta.x * 0.003;
		ed.pitch = (ed.pitch - motion.delta.y * 0.003).clamp(-1.55, 1.55);
	}
	let rot = Quat::from_euler(EulerRot::YXZ, ed.yaw, ed.pitch, 0.0);
	let speed = 8.0 * fast;
	let wish = rot * Vec3::new(side, 0.0, -fwd) + Vec3::Y * up;
	let pos = ed.cam_pos + wish * speed * dt + rot * Vec3::NEG_Z * wheel * 1.5 * fast;
	ed.cam_pos = pos;
	*t = Transform::from_translation(pos).with_rotation(rot);
}
