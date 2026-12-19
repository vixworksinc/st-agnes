//! Outlines and name tags drawn over the map: the selection box, what the mouse is over, the
//! top view's grid and footprints.

use bevy::{prelude::*, window::PrimaryWindow};

use super::{theme::EditorUi, Editor};
use crate::player::WorldCamera;

#[derive(Component)]
pub struct MapLabel(usize);

const MAX_LABELS: usize = 80;

/// Name tags for the top view and the L key.
pub fn spawn_labels(commands: &mut Commands) {
	for i in 0..MAX_LABELS {
		commands.spawn((
			EditorUi,
			MapLabel(i),
			Node {
				position_type: PositionType::Absolute,
				padding: UiRect::axes(Val::Px(3.0), Val::Px(1.0)),
				..default()
			},
			BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
			Visibility::Hidden,
			GlobalZIndex(90),
			children![(
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(12.0),
					..default()
				},
				TextColor(Color::srgb(1.0, 0.95, 0.7))
			)]
		));
	}
}

/// Lines show through walls and are a little thick.
pub fn gizmo_style(mut store: ResMut<GizmoConfigStore>) {
	let (cfg, _) = store.config_mut::<DefaultGizmoConfigGroup>();
	if cfg.depth_bias != -1.0 {
		cfg.depth_bias = -1.0;
		cfg.line.width = 4.0;
	}
}

/// Boxes round the selection and what is under the mouse, the spawn point, and in the map view
/// every item's footprint and a metre grid.
pub fn draw(
	mut gizmos: Gizmos,
	ed: Res<Editor>
) {
	let d = &ed.doc;
	let cuboid = |g: &mut Gizmos, lo: Vec3, hi: Vec3, c: Color| {
		let size = (hi - lo).max(Vec3::splat(0.04));
		g.cube(Transform::from_translation((lo + hi) * 0.5).with_scale(size), c);
	};
	if ed.map_view {
		let (cx, cz) = (ed.focus.x.round(), ed.focus.y.round());
		let r = (ed.zoom * 1.1).min(120.0).ceil();
		let faint = Color::srgba(1.0, 1.0, 1.0, 0.07);
		let y = ed.cut - 0.05;
		let mut k = -r;
		while k <= r {
			gizmos.line(Vec3::new(cx + k, y, cz - r), Vec3::new(cx + k, y, cz + r), faint);
			gizmos.line(Vec3::new(cx - r, y, cz + k), Vec3::new(cx + r, y, cz + k), faint);
			k += if ed.zoom > 80.0 { 5.0 } else { 1.0 };
		}
		for p in d.prims.iter().filter(|p| !p.container && p.first) {
			if let Some((lo, hi)) = p.bounds {
				let c = Color::srgba(0.4, 0.8, 1.0, 0.5);
				let top = hi.y.min(ed.cut - 0.06);
				let (a, b, c2, d2) = (
					Vec3::new(lo.x, top, lo.z),
					Vec3::new(hi.x, top, lo.z),
					Vec3::new(hi.x, top, hi.z),
					Vec3::new(lo.x, top, hi.z)
				);
				gizmos.linestrip([a, b, c2, d2, a], c);
			}
		}
	}
	let sel = ed.sel_idx();
	if let Some(h) = ed.hover.filter(|h| Some(*h) != sel) {
		if let Some((lo, hi)) = d.prims[h].bounds {
			cuboid(&mut gizmos, lo, hi, Color::srgba(1.0, 1.0, 1.0, 0.6));
		}
	}
	if let Some(s) = sel {
		let key = &d.prims[s].key;
		for (i, p) in d.prims.iter().enumerate() {
			if &p.key == key && i != s {
				if let Some((lo, hi)) = p.bounds {
					cuboid(&mut gizmos, lo, hi, Color::srgba(1.0, 0.5, 0.1, 0.6));
				}
			}
		}
		if let Some((lo, hi)) = d.prims[s].bounds {
			cuboid(&mut gizmos, lo, hi, Color::srgb(1.0, 0.85, 0.1));
		}
		if let Some(par) = d.prims[s].parent {
			if let Some((lo, hi)) = d.prims[par].bounds {
				cuboid(&mut gizmos, lo, hi, Color::srgba(0.6, 0.6, 1.0, 0.5));
			}
		}
	}
}

/// Name tags: rooms and prefab instances (every named or `Use`/`Include`d item) in the map view,
/// or with L in the world.
pub fn labels(
	ed: Res<Editor>,
	windows: Query<&Window, With<PrimaryWindow>>,
	cams: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
	mut tags: Query<(&MapLabel, &mut Node, &mut Visibility, &Children)>,
	mut texts: Query<&mut Text>
) {
	let show = ed.map_view || ed.labels;
	let (Ok(w), Ok((cam, gt))) = (windows.single(), cams.single()) else {
		return;
	};
	let mut shown: Vec<(Vec2, String)> = Vec::new();
	if show {
		for p in ed.doc.prims.iter().filter(|p| p.container) {
			let (Some(l), Some((lo, hi))) = (&p.label, p.bounds) else {
				continue;
			};
			let at = (lo + hi) * 0.5;
			let Ok(px) = cam.world_to_viewport(gt, at) else {
				continue;
			};
			if px.x < 0.0
				|| px.y < 0.0
				|| px.x > w.width() - super::chrome::PANEL_W * ed.ui_scale
				|| px.y > w.height() - 30.0
			{
				continue;
			}
			shown.push((px, format!("{} {l}", p.kind)));
			if shown.len() >= MAX_LABELS {
				break;
			}
		}
	}
	for (tag, mut node, mut vis, kids) in &mut tags {
		match shown.get(tag.0) {
			Some((px, s)) => {
				node.left = Val::Px(px.x / ed.ui_scale);
				node.top = Val::Px(px.y / ed.ui_scale);
				*vis = Visibility::Inherited;
				for k in kids.iter() {
					if let Ok(mut t) = texts.get_mut(k) {
						if &t.0 != s {
							t.0 = s.clone();
						}
					}
				}
			}
			None => *vis = Visibility::Hidden
		}
	}
}
