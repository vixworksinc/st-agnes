//! The 3D handles on the selection: arrows to move, square handles on the faces to resize, a ring
//! to turn. Drawing, picking a handle under the mouse, and the drag itself.

use bevy::prelude::*;

use super::{
	actions::Tool,
	edit,
	gizmo_math::{angle_deg, line_param, ray_plane_y, seg_dist, snap_step, snap_to, snapped_delta, turn_step, Turn},
	state::{Drag, Handle, HandleKind},
	theme::ACCENT,
	tour::Event,
	Editor
};
use crate::player::WorldCamera;

const AXIS: [Color; 3] = [
	Color::srgb(1.0, 0.28, 0.25),
	Color::srgb(0.35, 1.0, 0.35),
	Color::srgb(0.4, 0.6, 1.0)
];
const NAMES: [&str; 3] = ["sideways (x)", "up (y)", "forwards (z)"];
const GRAB: f32 = 15.0;

/// Where the selection is and how big its handles are.
pub struct Geo {
	pub lo:     Vec3,
	pub hi:     Vec3,
	pub centre: Vec3,
	pub len:    f32,
	pub dot:    f32,
	pub ring_r: f32
}

pub fn geo(
	ed: &Editor,
	eye: Vec3
) -> Option<Geo> {
	let (lo, hi) = ed.doc.prims[ed.sel_idx()?].bounds?;
	let centre = (lo + hi) * 0.5;
	let dist = eye.distance(centre).max(1.0);
	Some(Geo {
		lo,
		hi,
		centre,
		len: (dist * 0.17).clamp(0.8, 25.0),
		dot: (dist * 0.02).clamp(0.07, 1.0),
		ring_r: ((hi.x - lo.x).max(hi.z - lo.z) * 0.5 + 0.5).max(0.9)
	})
}

/// Every grabbable segment (a point has start == end) of the tool's handles.
pub fn handles(
	g: &Geo,
	tool: Tool
) -> Vec<(Handle, Vec3, Vec3)> {
	let mut out = Vec::new();
	let half = (g.hi - g.lo) * 0.5;
	match tool {
		Tool::Move => {
			for a in 0..3 {
				let mut d = Vec3::ZERO;
				d[a] = 1.0;
				let start = g.centre + d * half[a];
				out.push((
					Handle {
						kind: HandleKind::Arrow,
						axis: a,
						sign: 1.0
					},
					start,
					start + d * g.len
				));
			}
		}
		Tool::Resize => {
			for a in 0..3 {
				for sign in [1.0, -1.0] {
					let mut p = g.centre;
					p[a] += sign * half[a];
					out.push((
						Handle {
							kind: HandleKind::Face,
							axis: a,
							sign
						},
						p,
						p
					));
				}
			}
		}
		_ => {}
	}
	out
}

fn ring_points(g: &Geo) -> Vec<Vec3> {
	(0..=64)
		.map(|i| {
			let t = i as f32 / 64.0 * std::f32::consts::TAU;
			Vec3::new(
				g.centre.x + t.cos() * g.ring_r,
				g.lo.y + 0.05,
				g.centre.z + t.sin() * g.ring_r
			)
		})
		.collect()
}

/// The handle under the mouse, if any.
pub fn hit(
	ed: &Editor,
	cam: &Camera,
	gt: &GlobalTransform,
	cursor: Vec2
) -> Option<Handle> {
	let g = geo(ed, gt.translation())?;
	let px = |p: Vec3| cam.world_to_viewport(gt, p).ok();
	let mut best: Option<(f32, Handle)> = None;
	let mut consider = |d: f32, h: Handle| {
		if d < GRAB && best.is_none_or(|(b, _)| d < b) {
			best = Some((d, h));
		}
	};
	for (h, a, b) in handles(&g, ed.tool) {
		if let (Some(pa), Some(pb)) = (px(a), px(b)) {
			consider(seg_dist(cursor, pa, pb), h);
		}
	}
	if ed.tool == Tool::Rotate {
		let pts: Vec<Option<Vec2>> = ring_points(&g).into_iter().map(px).collect();
		for w in pts.windows(2) {
			if let [Some(a), Some(b)] = w {
				consider(
					seg_dist(cursor, *a, *b) + 4.0,
					Handle {
						kind: HandleKind::Ring,
						axis: 1,
						sign: 1.0
					}
				);
			}
		}
	}
	best.map(|b| b.1)
}

pub fn draw(
	mut gizmos: Gizmos,
	ed: Res<Editor>,
	cams: Query<&GlobalTransform, With<WorldCamera>>
) {
	if ed.walk.is_some() {
		return;
	}
	let Ok(cam) = cams.single() else { return };
	let eye = cam.translation();
	if let (Some(p), Some(g)) = (ed.placing, ed.ghost) {
		if let Some(pl) = ed.placeable(p) {
			let c = Color::srgba(0.4, 0.9, 1.0, 0.9);
			let size = pl.size;
			gizmos.cuboid(
				Transform::from_translation(g + Vec3::new(size.x * 0.5, size.y * 0.5, size.z * 0.5)).with_scale(size),
				c
			);
			gizmos.line(g, g + Vec3::Y * (size.y + 0.6), c);
			gizmos.circle(
				Isometry3d::new(g + Vec3::Y * 0.02, Quat::from_rotation_arc(Vec3::Z, Vec3::Y)),
				0.3,
				c
			);
		}
		return;
	}
	if ed.map_view {
		return;
	}
	let Some(g) = geo(&ed, eye) else { return };
	let busy = ed.drag.as_ref().map(|d| d.handle);
	let lit = |h: &Handle| busy.map_or(ed.hover_handle == Some(*h), |b| b == *h);
	for (h, a, b) in handles(&g, ed.tool) {
		let base = AXIS[h.axis];
		let c = if lit(&h) { Color::srgb(1.0, 0.95, 0.4) } else { base };
		match h.kind {
			HandleKind::Arrow => {
				gizmos.arrow(a, b, c).with_tip_length(g.len * 0.22);
			}
			_ => {
				gizmos.cuboid(Transform::from_translation(a).with_scale(Vec3::splat(g.dot * 2.0)), c);
			}
		}
	}
	if ed.tool == Tool::Rotate {
		let h = Handle {
			kind: HandleKind::Ring,
			axis: 1,
			sign: 1.0
		};
		let c = if lit(&h) { Color::srgb(1.0, 0.95, 0.4) } else { ACCENT };
		gizmos
			.circle(
				Isometry3d::new(
					Vec3::new(g.centre.x, g.lo.y + 0.05, g.centre.z),
					Quat::from_rotation_arc(Vec3::Z, Vec3::Y)
				),
				g.ring_r,
				c
			)
			.resolution(64);
	}
}

impl Editor {
	/// Where the preview of a new object goes: on the first thing the mouse ray meets, else the ground.
	pub fn placing_spot(
		&self,
		ro: Vec3,
		rd: Vec3,
		eye: Vec3
	) -> Option<Vec3> {
		if let Some(i) = super::select::pick(&self.doc.prims, ro, rd) {
			if let Some((lo, hi)) = self.doc.prims[i].bounds {
				if let Some(t) = super::select::ray_aabb(ro, rd, lo, hi) {
					let p = ro + rd * t;
					return Some(Vec3::new(p.x, if p.y > hi.y - 0.05 { hi.y } else { 0.0 }, p.z));
				}
			}
		}
		ray_plane_y(ro, rd, 0.0).filter(|p| p.distance(eye) < 80.0).or_else(|| {
			let f = Vec3::new(rd.x, 0.0, rd.z).normalize_or_zero();
			Some(eye + f * 6.0).map(|p| Vec3::new(p.x, 0.0, p.z))
		})
	}

	/// Grab a handle at the mouse ray.
	pub fn drag_start(
		&mut self,
		h: Handle,
		ro: Vec3,
		rd: Vec3
	) {
		let Some(i) = self.sel_idx() else { return };
		let Some((lo, hi)) = self.doc.prims[i].bounds else {
			return;
		};
		let centre = (lo + hi) * 0.5;
		let mut axis = Vec3::ZERO;
		axis[h.axis] = 1.0;
		let free_turn = self.item_text(i).is_some_and(edit::turns_freely);
		let (origin, start_param, reference, turn) = match h.kind {
			HandleKind::Arrow => (centre, line_param(centre, axis, ro, rd), lo[h.axis], Turn::default()),
			HandleKind::Face => {
				let mut p = centre;
				p[h.axis] = if h.sign > 0.0 { hi[h.axis] } else { lo[h.axis] };
				(p, line_param(p, axis, ro, rd), p[h.axis], Turn::default())
			}
			HandleKind::Ring => {
				let o = Vec3::new(centre.x, lo.y + 0.05, centre.z);
				let a = ray_plane_y(ro, rd, o.y).map(|p| angle_deg(o, p));
				(o, a, 0.0, Turn::start(a.unwrap_or(0.0)))
			}
		};
		let Some(start_param) = start_param else { return };
		self.begin_group();
		self.drag = Some(Drag {
			handle: h,
			origin,
			start_param,
			reference,
			applied: 0.0,
			turn,
			free_turn,
			label: String::new()
		});
	}

	/// The mouse moved with a handle held.
	pub fn drag_update(
		&mut self,
		ro: Vec3,
		rd: Vec3,
		fine: bool
	) {
		let Some(mut d) = self.drag.clone() else { return };
		let h = d.handle;
		let step = snap_step(self.grid, self.snap, fine);
		let mut axis = Vec3::ZERO;
		axis[h.axis] = 1.0;
		match h.kind {
			HandleKind::Arrow | HandleKind::Face => {
				let Some(s) = line_param(d.origin, axis, ro, rd) else {
					return;
				};
				let total = snapped_delta(d.reference, s - d.start_param, step);
				let inc = total - d.applied;
				if inc.abs() > 1e-4 {
					let ok = if h.kind == HandleKind::Arrow {
						self.nudge_exact(axis * inc)
					} else {
						self.resize_world(h.axis, h.sign > 0.0, h.sign * inc)
					};
					if ok {
						d.applied = total;
					}
				}
				let what = if h.kind == HandleKind::Arrow { "Move" } else { "Size" };
				d.label = format!(
					"{what} {} {:+.2} m   snap {} m{}",
					NAMES[h.axis],
					d.applied * if h.kind == HandleKind::Face { h.sign } else { 1.0 },
					fmt_step(step),
					if fine { " (fine)" } else { "" }
				);
			}
			HandleKind::Ring => {
				let Some(p) = ray_plane_y(ro, rd, d.origin.y) else {
					return;
				};
				let total = d.turn.update(angle_deg(d.origin, p));
				let target = if d.free_turn {
					// Snap off: any angle (whole degrees).
					snap_to(total, if self.snap { turn_step(fine) } else { 1.0 })
				} else {
					snap_to(total, 90.0)
				};
				let inc = target - d.applied;
				if inc.abs() >= 0.5 && self.rotate_by(inc) {
					d.applied = target;
				}
				d.label = format!(
					"Turn {:+.0} degrees{}",
					d.applied,
					if d.free_turn { "" } else { " (quarter turns)" }
				);
			}
		}
		self.drag_label = Some(d.label.clone());
		self.drag = Some(d);
	}

	pub fn drag_end(&mut self) {
		let Some(d) = self.drag.take() else { return };
		let name = self.sel_idx().map(|i| self.kind_name(i)).unwrap_or("object");
		let what = match d.handle.kind {
			HandleKind::Arrow => format!("Moved {name}"),
			HandleKind::Face => format!("Resized {name}"),
			HandleKind::Ring => format!("Turned {name}")
		};
		self.end_group(&what);
		self.drag_label = None;
		if d.applied != 0.0 {
			self.tour_event(Event::Moved);
		}
	}
}

fn fmt_step(s: f32) -> String {
	edit::fmt_num(s)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::maps::editor::save::Doc;

	const MAP: &str = "(\n\tmaterials: {\"m\": (color: (1, 1, 1))},\n\titems: [\n\t\tWall(min: (0, 0, 0), max: (2, 3, 0.5), mat: \"m\"),\n\t],\n)\n";

	fn editor() -> (Editor, std::path::PathBuf) {
		static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
		let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
		let d = std::env::temp_dir().join(format!("st-agnes-gizmo-{}-{n}", std::process::id()));
		std::fs::create_dir_all(&d).unwrap();
		std::fs::write(d.join("m.ron"), MAP).unwrap();
		let doc = Doc::load(&d.join("m.ron"));
		let mut ed = Editor::new(doc, d.clone());
		let i = ed.doc.prims.iter().position(|p| p.kind == "Wall").unwrap();
		ed.select(Some(i));
		(ed, d)
	}

	/// A mouse ray looking straight down at ground position (x, z).
	fn ray(
		x: f32,
		z: f32
	) -> (Vec3, Vec3) {
		(Vec3::new(x, 20.0, z), Vec3::NEG_Y)
	}

	#[test]
	fn dragging_an_arrow_moves_along_the_grid_and_is_one_undo_step() {
		let (mut ed, dir) = editor();
		let arrow = handles(&geo(&ed, Vec3::new(0.0, 10.0, 10.0)).unwrap(), Tool::Move)[0].0;
		assert_eq!((arrow.kind, arrow.axis), (HandleKind::Arrow, 0));
		let (ro, rd) = ray(3.0, 0.2);
		ed.drag_start(arrow, ro, rd);
		for x in [3.2, 3.9, 4.3, 4.1] {
			let (ro, rd) = ray(x, 0.2);
			ed.drag_update(ro, rd, false);
		}
		assert!(ed.drag.as_ref().unwrap().label.contains("+1.00 m"), "{:?}", ed.drag);
		ed.drag_end();
		assert!(
			ed.doc.texts["m.ron"].contains("min: (1, 0, 0), max: (3, 3, 0.5)"),
			"{}",
			ed.doc.texts["m.ron"]
		);
		assert_eq!(ed.doc.hist.depth().0, 1);
		assert_eq!(ed.log.entries().len(), 1);
		ed.undo();
		assert_eq!(ed.doc.texts["m.ron"], MAP);
		std::fs::remove_dir_all(dir).ok();
	}

	#[test]
	fn shift_gives_fine_steps_and_a_face_handle_resizes() {
		let (mut ed, dir) = editor();
		let g = geo(&ed, Vec3::new(0.0, 10.0, 10.0)).unwrap();
		let face = handles(&g, Tool::Resize)
			.into_iter()
			.find(|(h, ..)| h.axis == 0 && h.sign > 0.0)
			.unwrap()
			.0;
		let (ro, rd) = ray(2.0, 0.2);
		ed.drag_start(face, ro, rd);
		let (ro, rd) = ray(2.33, 0.2);
		ed.drag_update(ro, rd, true); // fine: 0.1 m steps
		ed.drag_end();
		assert!(
			ed.doc.texts["m.ron"].contains("max: (2.3, 3, 0.5)"),
			"{}",
			ed.doc.texts["m.ron"]
		);
		// The min face pulls outwards the other way.
		let face = handles(&g, Tool::Resize)
			.into_iter()
			.find(|(h, ..)| h.axis == 0 && h.sign < 0.0)
			.unwrap()
			.0;
		let (ro, rd) = ray(0.0, 0.2);
		ed.drag_start(face, ro, rd);
		let (ro, rd) = ray(-1.0, 0.2);
		ed.drag_update(ro, rd, false);
		ed.drag_end();
		assert!(
			ed.doc.texts["m.ron"].contains("min: (-1, 0, 0)"),
			"{}",
			ed.doc.texts["m.ron"]
		);
		std::fs::remove_dir_all(dir).ok();
	}

	#[test]
	fn the_ring_turns_a_box_in_quarter_turns() {
		let (mut ed, dir) = editor();
		let ring = Handle {
			kind: HandleKind::Ring,
			axis: 1,
			sign: 1.0
		};
		// Centre is (1, _, 0.25); start east of it, end north (-z) of it: a quarter turn.
		let (ro, rd) = ray(3.0, 0.25);
		ed.drag_start(ring, ro, rd);
		for (x, z) in [(2.4, -0.7), (1.0, -1.75)] {
			let (ro, rd) = ray(x, z);
			ed.drag_update(ro, rd, false);
		}
		ed.drag_end();
		assert!(
			ed.doc.texts["m.ron"].contains("min: (0.75, 0, -0.75), max: (1.25, 3, 1.25)"),
			"{}",
			ed.doc.texts["m.ron"]
		);
		std::fs::remove_dir_all(dir).ok();
	}
}
