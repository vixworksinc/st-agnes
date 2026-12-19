//! `--edit-shot`: a scripted run that drives the editor through its screens, saves a picture of
//! each into `shots/`, and quits. Drags are simulated with mouse rays; nothing is written to disk.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{
	actions::Tool,
	gizmo,
	problems::Problem,
	select::Prim,
	state::{Field, FieldState, Modal},
	Editor
};

fn snap(
	commands: &mut Commands,
	name: &str
) {
	commands
		.spawn(Screenshot::primary_window())
		.observe(save_to_disk(format!("shots/{name}.png")));
}

pub fn run(
	mut commands: Commands,
	mut ed: ResMut<Editor>,
	mut frame: Local<u32>,
	mut exit: MessageWriter<AppExit>
) {
	*frame += 1;
	let _ = std::fs::create_dir_all("shots");
	let f = *frame;
	// One scene every 40 frames after a warm-up.
	let scene = f.saturating_sub(100) / 40;
	let phase = f.saturating_sub(100) % 40;
	if f < 100 {
		return;
	}
	if phase == 0 {
		ed.modal = Modal::None;
		ed.tour.skip();
		match scene {
			0 => {
				let small = |p: &Prim| p.bounds.is_some_and(|(lo, hi)| (hi - lo).max_element() < 12.0);
				let first = ed.doc.prims.iter().position(|p| p.kind == "Wall" && small(p));
				let first = first.or_else(|| ed.doc.prims.iter().position(|p| p.kind == "Solid" && small(p)));
				if let Some(i) = first {
					ed.select(Some(i));
					ed.focus_on(i);
				}
				ed.tool = Tool::Move;
			}
			1 => {
				ed.tool = Tool::Resize;
			}
			2 => {
				ed.tool = Tool::Rotate;
			}
			3 => {
				ed.tool = Tool::Move;
				ed.tour.restart();
				ed.tour.next();
			}
			4 => ed.modal = Modal::Add,
			5 => ed.modal = Modal::Materials,
			6 => {
				// A real refused save: an unknown material is a mistake the checker finds.
				if let Some(i) = ed.sel_idx() {
					let _ = ed
						.doc
						.edit_item(i, |t| super::edit::set_material(t, "no such material"));
				}
				ed.save();
			}
			7 => {
				let _ = ed.doc.undo();
				ed.modal = Modal::Help;
			}
			8 => {
				ed.modal = Modal::Files;
				ed.page = 0;
			}
			9 => ed.modal = Modal::Welcome,
			10 => {
				// A scripted drag with mouse rays: the arrow along x, one metre, held for the picture.
				if let Some(i) = ed.sel_idx() {
					if let Some((lo, hi)) = ed.doc.prims[i].bounds {
						let g = gizmo::Geo {
							lo,
							hi,
							centre: (lo + hi) * 0.5,
							len: 1.0,
							dot: 0.1,
							ring_r: 1.0
						};
						let h = gizmo::handles(&g, Tool::Move)[0].0;
						let c = g.centre;
						ed.scripted = true;
						ed.drag_start(h, Vec3::new(c.x, c.y + 10.0, c.z), Vec3::NEG_Y);
						ed.drag_update(Vec3::new(c.x + 1.0, c.y + 10.0, c.z), Vec3::NEG_Y, false);
					}
				}
			}
			11 => {
				ed.scripted = false;
				ed.drag_end();
				info!(
					"edit-shot: scripted drag changed the file: {}, log {:?}",
					ed.dirty(),
					ed.log.entries()
				);
				ed.field = Some(FieldState {
					field:   Field::Size(1),
					start_x: 0.0,
					start:   0.0,
					down:    false,
					scrub:   false,
					typing:  Some("3.5".into()),
					fresh:   false
				});
				ed.commit_field();
				info!("edit-shot: typed height now {:?}", ed.field_value(Field::Size(1)));
			}
			12 => ed.modal = Modal::History,
			13 => {
				ed.modal = Modal::None;
				ed.want_walk = Some(true);
			}
			14 => {
				ed.want_walk = Some(false);
				ed.map_view = true;
				ed.labels = true;
				ed.zoom = 110.0;
			}
			_ => {
				exit.write(AppExit::Success);
				return;
			}
		}
	}
	if phase == 30 {
		let name = [
			"edit",
			"edit_resize",
			"edit_rotate",
			"edit_tour",
			"edit_add",
			"edit_materials",
			"edit_error",
			"edit_help",
			"edit_files",
			"edit_welcome",
			"edit_dragging",
			"edit_drag_done",
			"edit_history",
			"edit_walk",
			"edit_map"
		]
		.get(scene as usize);
		if let Some(n) = name {
			snap(&mut commands, n);
		}
	}
	let _ = Problem::default();
}
