//! The permanent parts of the screen: toolbar on top, status bar at the bottom, the hover tooltip,
//! and the label that follows the mouse during a drag.

use bevy::{prelude::*, ui::FocusPolicy, window::PrimaryWindow};

use super::{
	actions::{Action, TOOLBAR},
	state::Cmd,
	theme::*,
	tips::{self, Situation},
	ui, Editor
};
use crate::ui::hud::Face;

#[derive(Component)]
pub struct MainRoot;
#[derive(Component)]
pub struct PanelRoot;
#[derive(Component)]
pub struct StatusTip;
#[derive(Component)]
pub struct HoverInfo;
#[derive(Component)]
pub struct SaveChip;
#[derive(Component)]
pub struct SaveChipText;
#[derive(Component)]
pub struct FileChip;
#[derive(Component)]
pub struct TooltipNode;
#[derive(Component)]
pub struct TooltipText;
#[derive(Component)]
pub struct DragTag;
#[derive(Component)]
pub struct WalkBanner;

fn tip_for(a: Action) -> String {
	let k = a.key();
	if k.is_empty() {
		format!("{}\n{}", a.label(), a.tip())
	} else {
		format!("{} ({k})\n{}", a.label(), a.tip())
	}
}

pub fn act_button(
	p: &mut ChildSpawnerCommands,
	a: Action
) {
	let look = if a == Action::Delete {
		Look::DANGER
	} else {
		Look::NORMAL
	};
	let label = if a == Action::Help { "?" } else { a.label() };
	button(
		p,
		Cmd::Act(a),
		label,
		a.key(),
		&tip_for(a),
		look,
		if a == Action::Help { 36.0 } else { 56.0 }
	);
}

/// Build the interface. It lives in parentless roots, which a restart clears, so this runs every
/// frame and builds again when they are gone.
pub fn ensure_ui(
	mut commands: Commands,
	have: Query<(), With<MainRoot>>
) {
	if !have.is_empty() {
		return;
	}
	commands
		.spawn((
			MainRoot,
			EditorUi,
			Node {
				position_type: PositionType::Absolute,
				left: Val::Px(0.0),
				top: Val::Px(0.0),
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				..default()
			},
			GlobalZIndex(100)
		))
		.with_children(|root| {
			// Toolbar.
			root.spawn(panel(Node {
				width: Val::Percent(100.0),
				flex_wrap: FlexWrap::Wrap,
				align_items: AlignItems::Center,
				padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
				column_gap: Val::Px(14.0),
				row_gap: Val::Px(6.0),
				border: UiRect::bottom(Val::Px(1.0)),
				..default()
			}))
			.with_children(|bar| {
				for (_, group) in TOOLBAR {
					bar.spawn(Node {
						column_gap: Val::Px(4.0),
						..default()
					})
					.with_children(|g| {
						for a in *group {
							act_button(g, *a);
						}
					});
				}
				bar.spawn(Node {
					flex_grow: 1.0,
					justify_content: JustifyContent::FlexEnd,
					align_items: AlignItems::Center,
					column_gap: Val::Px(10.0),
					..default()
				})
				.with_children(|r| {
					r.spawn((FileChip, text("", BODY, TEXT)));
					r.spawn((
						SaveChip,
						Node {
 border_radius: BorderRadius::all(Val::Px(10.0)),
							padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
							..default()
						},
						BackgroundColor(BTN)
					))
					.with_child((SaveChipText, text("", SMALL + 1.0, TEXT)));
					act_button(r, Action::Tour);
					act_button(r, Action::Help);
					act_button(r, Action::Quit);
				});
			});
			// The middle: the property panel hangs on the right.
			root.spawn(Node {
				flex_grow: 1.0,
				width: Val::Percent(100.0),
				justify_content: JustifyContent::FlexEnd,
				align_items: AlignItems::FlexStart,
				..default()
			})
			.with_children(|mid| {
				mid.spawn((
					PanelRoot,
					super::theme::Sig::default(),
					panel(Node {
						width: Val::Px(PANEL_W),
						max_height: Val::Percent(100.0),
						flex_direction: FlexDirection::Column,
						row_gap: Val::Px(7.0),
						padding: UiRect::all(Val::Px(12.0)),
						border: UiRect::left(Val::Px(1.0)),
						overflow: Overflow::clip_y(),
						..default()
					})
				));
			});
			// The status bar.
			root.spawn(panel(Node {
				width: Val::Percent(100.0),
				padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
				column_gap: Val::Px(16.0),
				justify_content: JustifyContent::SpaceBetween,
				border: UiRect::top(Val::Px(1.0)),
				..default()
			}))
			.with_children(|bar| {
				bar.spawn((
					StatusTip,
					text("", BODY, TEXT),
					Node {
						flex_shrink: 1.0,
						flex_basis: Val::Px(0.0),
						flex_grow: 1.0,
						..default()
					}
				));
				bar.spawn((HoverInfo, text("", BODY, DIM), Node::default()));
			});
		});
	// Tooltip.
	commands
		.spawn((
			EditorUi,
			TooltipNode,
			Node {
 border_radius: BorderRadius::all(Val::Px(4.0)),
				position_type: PositionType::Absolute,
				max_width: Val::Px(330.0),
				padding: UiRect::all(Val::Px(8.0)),
				border: UiRect::all(Val::Px(1.0)),
				..default()
			},
			BackgroundColor(Color::srgba(0.05, 0.055, 0.07, 0.97)),
			BorderColor::all(ACCENT),
			
			GlobalZIndex(500),
			Visibility::Hidden
		))
		.with_child((TooltipText, text("", SMALL + 1.0, TEXT)));
	// Next to the mouse during a drag: how far, and the snap.
	commands
		.spawn((
			EditorUi,
			DragTag,
			Node {
 border_radius: BorderRadius::all(Val::Px(4.0)),
				position_type: PositionType::Absolute,
				padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
				..default()
			},
			BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
			
			GlobalZIndex(450),
			Visibility::Hidden
		))
		.with_child(text("", BODY + 1.0, ACCENT));
	// Walk mode.
	commands
		.spawn((
			EditorUi,
			WalkBanner,
			Node {
 border_radius: BorderRadius::all(Val::Px(5.0)),
				position_type: PositionType::Absolute,
				top: Val::Px(8.0),
				left: Val::Percent(50.0),
				margin: UiRect::left(Val::Px(-230.0)),
				width: Val::Px(460.0),
				padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
				justify_content: JustifyContent::Center,
				..default()
			},
			BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
			
			GlobalZIndex(450),
			Visibility::Hidden
		))
		.with_child((
			text("WALK MODE: press Esc or F4 to go back to editing", BODY, ACCENT),
			Face::Regular
		));
	ui::spawn_labels(&mut commands);
}

pub const PANEL_W: f32 = 318.0;

#[allow(clippy::too_many_arguments)]
pub fn update(
	ed: Res<Editor>,
	mut windows: Query<&mut Window, With<PrimaryWindow>>,
	mut root: Query<&mut Visibility, (With<MainRoot>, Without<WalkBanner>)>,
	mut banner: Query<&mut Visibility, (With<WalkBanner>, Without<MainRoot>)>,
	mut status: Query<&mut Text, (With<StatusTip>, Without<HoverInfo>)>,
	mut hover: Query<&mut Text, (With<HoverInfo>, Without<StatusTip>)>,
	mut chip: Query<(&mut BackgroundColor, &Children), With<SaveChip>>,
	mut chip_text: Query<(&mut Text, &mut TextColor), (With<SaveChipText>, Without<StatusTip>, Without<HoverInfo>)>,
	mut file: Query<
		&mut Text,
		(
			With<FileChip>,
			Without<SaveChipText>,
			Without<StatusTip>,
			Without<HoverInfo>
		)
	>,
	mut labels: Query<
		(&BtnLabel, &mut Text),
		(
			Without<BtnHint>,
			Without<FileChip>,
			Without<StatusTip>,
			Without<HoverInfo>,
			Without<SaveChipText>
		)
	>,
	mut hints: Query<
		(&BtnHint, &mut Text),
		(
			Without<BtnLabel>,
			Without<FileChip>,
			Without<StatusTip>,
			Without<HoverInfo>,
			Without<SaveChipText>
		)
	>,
	mut drag_tag: Query<
		(&mut Node, &mut Visibility, &Children),
		(With<DragTag>, Without<MainRoot>, Without<WalkBanner>)
	>,
	mut drag_text: Query<
		&mut Text,
		(
			Without<BtnLabel>,
			Without<BtnHint>,
			Without<FileChip>,
			Without<StatusTip>,
			Without<HoverInfo>,
			Without<SaveChipText>,
			Without<TooltipText>
		)
	>
) {
	let walking = ed.walk.is_some();
	for mut v in &mut root {
		let want = if walking {
			Visibility::Hidden
		} else {
			Visibility::Inherited
		};
		if *v != want {
			*v = want;
		}
	}
	for mut v in &mut banner {
		let want = if walking {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
		if *v != want {
			*v = want;
		}
	}
	let dirty = ed.doc.dirty_files();
	if let Ok(mut w) = windows.single_mut() {
		let t = format!(
			"Map editor - {}{}",
			ed.doc.root,
			if dirty.is_empty() { "" } else { " (unsaved changes)" }
		);
		if w.title != t {
			w.title = t;
		}
	}
	let sit = Situation {
		walking,
		modal: ed.modal != super::state::Modal::None,
		typing: ed.typing(),
		dragging: ed.drag.is_some(),
		placing: ed.placing.is_some(),
		map_view: ed.map_view,
		selected: ed.sel_idx().is_some(),
		tool: ed.tool as u8
	};
	let want = if ed.status_age < 7.0 && !ed.status.is_empty() {
		ed.status.clone()
	} else {
		tips::tip(sit).to_string()
	};
	for mut t in &mut status {
		if t.0 != want {
			t.0 = want.clone();
		}
	}
	let info = match ed.hover.and_then(|h| ed.doc.prims.get(h)) {
		Some(p) => format!(
			"Pointing at: {} ({} line {})",
			ed.kind_name(ed.hover.unwrap_or(0)),
			p.key.file,
			p.line
		),
		None => String::new()
	};
	for mut t in &mut hover {
		if t.0 != info {
			t.0 = info.clone();
		}
	}
	for mut t in &mut file {
		if t.0 != ed.doc.root {
			t.0 = ed.doc.root.clone();
		}
	}
	for (mut bg, kids) in &mut chip {
		let (label, col, fg) = if dirty.is_empty() {
			(tips::save_state(0), Color::srgb(0.1, 0.3, 0.16), GOOD)
		} else {
			(
				tips::save_state(dirty.len()),
				Color::srgb(0.5, 0.2, 0.08),
				Color::srgb(1.0, 0.85, 0.5)
			)
		};
		if bg.0 != col {
			bg.0 = col;
		}
		for k in kids.iter() {
			if let Ok((mut t, mut c)) = chip_text.get_mut(k) {
				if t.0 != label {
					t.0 = label.into();
				}
				c.0 = fg;
			}
		}
	}
	let (undo, redo) = ed.log.depth();
	for (l, mut t) in &mut labels {
		let s = match &l.0 {
			Cmd::Act(Action::Save) if !dirty.is_empty() => "Save *".to_string(),
			Cmd::Act(Action::Walk) if walking => "Editing".to_string(),
			Cmd::Act(a) => a.label().to_string(),
			_ => continue
		};
		let s = if matches!(l.0, Cmd::Act(Action::Help)) {
			"?".to_string()
		} else {
			s
		};
		if t.0 != s {
			t.0 = s;
		}
	}
	for (h, mut t) in &mut hints {
		let s = match &h.0 {
			Cmd::Act(Action::Undo) => format!("Ctrl+Z  {undo}"),
			Cmd::Act(Action::Redo) => format!("Ctrl+Y  {redo}"),
			Cmd::Act(Action::Snap) => {
				if ed.snap {
					format!("G  {} m", ed.grid)
				} else {
					"G  off".into()
				}
			}
			Cmd::Act(Action::Grid) => format!("H  {} m", ed.grid),
			Cmd::Act(a) => a.key().to_string(),
			_ => continue
		};
		if t.0 != s {
			t.0 = s;
		}
	}
	for (mut n, mut v, kids) in &mut drag_tag {
		match &ed.drag_label {
			Some(l) if ed.drag.is_some() || ed.placing.is_some() => {
				n.left = Val::Px(ed.cursor.x / ed.ui_scale + 18.0);
				n.top = Val::Px(ed.cursor.y / ed.ui_scale + 18.0);
				*v = Visibility::Inherited;
				for k in kids.iter() {
					if let Ok(mut t) = drag_text.get_mut(k) {
						if &t.0 != l {
							t.0 = l.clone();
						}
					}
				}
			}
			_ => *v = Visibility::Hidden
		}
	}
}

/// The explanation of whatever the mouse rests on.
pub fn tooltip(
	ed: Res<Editor>,
	time: Res<Time<Real>>,
	tips: Query<(&Interaction, &Tip)>,
	mut node: Query<(&mut Node, &mut Visibility), With<TooltipNode>>,
	mut text: Query<&mut Text, With<TooltipText>>,
	windows: Query<&Window, With<PrimaryWindow>>,
	mut rest: Local<(f32, Vec2)>
) {
	let Ok(win) = windows.single() else { return };
	let hovered = tips
		.iter()
		.find(|(i, _)| **i == Interaction::Hovered)
		.map(|(_, t)| t.0.clone());
	if ed.cursor.distance(rest.1) > 3.0 || hovered.is_none() {
		rest.0 = 0.0;
		rest.1 = ed.cursor;
	} else {
		rest.0 += time.delta_secs();
	}
	let show = rest.0 > 0.35 && ed.drag.is_none() && ed.field.as_ref().is_none_or(|f| !f.down);
	let (Ok((mut n, mut v)), Ok(mut t)) = (node.single_mut(), text.single_mut()) else {
		return;
	};
	match (show, hovered) {
		(true, Some(h)) => {
			if t.0 != h {
				t.0 = h;
			}
			let s = ed.ui_scale;
			let (w, hgt) = (win.width() / s, win.height() / s);
			let (cx, cy) = (ed.cursor.x / s, ed.cursor.y / s);
			n.left = Val::Px(if cx > w - 350.0 {
				(cx - 340.0).max(4.0)
			} else {
				cx + 12.0
			});
			n.top = Val::Px(if cy > hgt - 140.0 {
				(cy - 90.0).max(4.0)
			} else {
				cy + 22.0
			});
			*v = Visibility::Inherited;
		}
		_ => *v = Visibility::Hidden
	}
	let _ = FocusPolicy::Pass;
}
