//! Menus and messages that sit in front of the map: Add, materials, files, history, help, the
//! welcome, errors and confirmations. Also the tour card.

/// Models on one page of the object library.
const MODELS_PER_PAGE: usize = 24;

use crate::ui::button::Button;
use bevy::{prelude::*, ui::FocusPolicy};

use super::{
	actions::Action,
	ops::{MATS_PER_PAGE, PER_PAGE},
	state::{Cmd, Modal, Pending},
	templates::{PALETTE, PREFABS},
	theme::*,
	tour::STEPS,
	Editor
};

#[derive(Component)]
pub struct ModalRoot;
#[derive(Component)]
pub struct TourRoot;

pub fn sync(
	mut commands: Commands,
	ed: Res<Editor>,
	mut modal: Query<(Entity, &mut Sig, &mut Node), (With<ModalRoot>, Without<TourRoot>)>,
	mut tour: Query<(Entity, &mut Sig, &mut Visibility), (With<TourRoot>, Without<ModalRoot>)>
) {
	let Ok((m, mut msig, mut mnode)) = modal.single_mut() else {
		commands.spawn((
			EditorUi,
			ModalRoot,
			Sig(String::from("?")),
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				display: Display::None,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				..default()
			},
			BackgroundColor(SCRIM),
			Interaction::None,
			FocusPolicy::Block,
			GlobalZIndex(300)
		));
		commands.spawn((
			EditorUi,
			TourRoot,
			Sig(String::from("?")),
			Node {
				position_type: PositionType::Absolute,
				bottom: Val::Px(52.0),
				left: Val::Percent(50.0),
				margin: UiRect::left(Val::Px(-250.0)),
				width: Val::Px(500.0),
				..default()
			},
			Visibility::Hidden,
			GlobalZIndex(250)
		));
		return;
	};
	let walking = ed.walk.is_some();
	let open = ed.modal != Modal::None && !walking;
	let want = if open {
		format!(
			"{:?}|{}|{:?}|{:?}|{}|{}|{:?}|{}",
			ed.modal,
			ed.page,
			ed.name_input,
			ed.log.depth(),
			ed.files.len(),
			ed.dirty(),
			ed.sel_material(),
			ed.doc.root
		)
	} else {
		String::new()
	};
	let disp = if open { Display::Flex } else { Display::None };
	if mnode.display != disp {
		mnode.display = disp;
	}
	if msig.0 != want {
		msig.0 = want;
		commands.entity(m).despawn_related::<Children>();
		if open {
			commands.entity(m).with_children(|p| build_modal(p, &ed));
		}
	}
	let Ok((t, mut tsig, mut tvis)) = tour.single_mut() else {
		return;
	};
	let show = ed.tour.active && ed.modal == Modal::None && !walking;
	let want = if show { format!("{:?}", ed.tour) } else { String::new() };
	let v = if show {
		Visibility::Inherited
	} else {
		Visibility::Hidden
	};
	if *tvis != v {
		*tvis = v;
	}
	if tsig.0 != want {
		tsig.0 = want;
		commands.entity(t).despawn_related::<Children>();
		if show {
			commands.entity(t).with_children(|p| build_tour(p, &ed));
		}
	}
}

fn card(
	p: &mut ChildSpawnerCommands,
	width: f32,
	f: impl FnOnce(&mut ChildSpawnerCommands)
) {
	p.spawn((
		Node {
			border_radius: BorderRadius::all(Val::Px(8.0)),
			width: Val::Px(width),
			max_width: Val::Percent(96.0),
			max_height: Val::Percent(94.0),
			flex_direction: FlexDirection::Column,
			row_gap: Val::Px(10.0),
			padding: UiRect::all(Val::Px(18.0)),
			border: UiRect::all(Val::Px(1.0)),
			overflow: Overflow::clip_y(),
			..default()
		},
		BackgroundColor(Color::srgb(0.085, 0.09, 0.11)),
		BorderColor::all(Color::srgb(0.3, 0.33, 0.4)),
		
		Interaction::None,
		FocusPolicy::Block
	))
	.with_children(f);
}

fn buttons(
	p: &mut ChildSpawnerCommands,
	f: impl FnOnce(&mut ChildSpawnerCommands)
) {
	p.spawn(Node {
		column_gap: Val::Px(8.0),
		flex_wrap: FlexWrap::Wrap,
		row_gap: Val::Px(8.0),
		justify_content: JustifyContent::FlexEnd,
		margin: UiRect::top(Val::Px(6.0)),
		..default()
	})
	.with_children(f);
}

fn btn(
	p: &mut ChildSpawnerCommands,
	cmd: Cmd,
	label: &str,
	tip: &str,
	look: Look
) {
	button(p, cmd, label, "", tip, look, 90.0);
}

const GO: Look = Look {
	base:  Color::srgb(0.14, 0.42, 0.28),
	hover: Color::srgb(0.2, 0.55, 0.37),
	press: Color::srgb(0.25, 0.65, 0.42)
};

fn close_btn(
	p: &mut ChildSpawnerCommands,
	label: &str
) {
	btn(
		p,
		Cmd::Close,
		label,
		"Close this and go back to the map. (Esc)",
		Look::NORMAL
	);
}

fn build_modal(
	p: &mut ChildSpawnerCommands,
	ed: &Editor
) {
	match &ed.modal {
		Modal::None => {}
		Modal::Welcome => card(p, 560.0, |c| {
			c.spawn(heading("Welcome to the map editor", 34.0, ACCENT));
			c.spawn(text(
				"Build and change maps with the mouse. Nothing you do here can break anything: every change can be undone, and Save keeps a backup of the old file.",
				BODY + 1.0,
				TEXT
			));
			c.spawn(text(
				"Hover over any button to see what it does. Press the ? button any time for a cheat sheet.",
				BODY + 1.0,
				DIM
			));
			c.spawn(text(
				"Would you like a one-minute guided tour? It has five small steps.",
				BODY + 1.0,
				TEXT
			));
			buttons(c, |b| {
				btn(
					b,
					Cmd::SkipTour,
					"Skip, I'll explore",
					"Close this. You can start the tour later with the Tour button.",
					Look::NORMAL
				);
				btn(
					b,
					Cmd::StartTour,
					"Start the tour",
					"Five small steps: click, drag, add, undo, save.",
					GO
				);
			});
		}),
		Modal::Help => card(p, 820.0, |c| {
			c.spawn(heading("Cheat sheet", 32.0, ACCENT));
			c.spawn(Node {
				column_gap: Val::Px(30.0),
				..default()
			})
			.with_children(|cols| {
				for (title, rows) in [
					(
						"With the mouse",
						&[
							("Click an object", "select it"),
							("Click empty space", "deselect"),
							("Drag an arrow", "move it that way"),
							("Drag a square handle", "make it bigger or smaller"),
							("Drag the ring", "turn it"),
							("Hold Shift while dragging", "tiny steps"),
							("Right mouse + W A S D", "fly around (Shift = faster)"),
							("Scroll wheel", "zoom in and out"),
							("Hover a button", "read what it does"),
							("Click a number, type", "set an exact value"),
							("Drag across a number", "change it by sliding")
						][..]
					),
					(
						"Keys (all optional)",
						&[
							("Ctrl+S", "save"),
							("Ctrl+Z / Ctrl+Y", "undo / redo"),
							("Ctrl+D", "duplicate"),
							("Delete", "delete"),
							("Insert  or  N", "add something"),
							("F", "fly to the selection"),
							("Home", "overview of the map"),
							("F2", "top view"),
							("F4", "walk around the map"),
							("G / H", "snap on-off / grid size"),
							("T", "next tool"),
							("R / Shift+R", "turn right / left"),
							("Arrow keys", "nudge by one grid step"),
							("Esc", "cancel, close, deselect"),
							("F1", "this sheet")
						][..]
					)
				] {
					cols.spawn(Node {
						flex_direction: FlexDirection::Column,
						row_gap: Val::Px(4.0),
						flex_basis: Val::Px(0.0),
						flex_grow: 1.0,
						..default()
					})
					.with_children(|col| {
						col.spawn(heading(title, 22.0, TEXT));
						for (k, d) in rows {
							col.spawn(Node {
								column_gap: Val::Px(8.0),
								..default()
							})
							.with_children(|r| {
								r.spawn((
									text(*k, SMALL + 1.0, ACCENT),
									Node {
										min_width: Val::Px(200.0),
										..default()
									}
								));
								r.spawn(text(*d, SMALL + 1.0, TEXT));
							});
						}
					});
				}
			});
			c.spawn(text(
				"Safe to try anything: Undo takes back every change, and Save always keeps a backup copy in a .backups folder next to the map.",
				SMALL + 1.0,
				DIM
			));
			buttons(c, |b| {
				btn(
					b,
					Cmd::StartTour,
					"Play the tour",
					"Five small steps that teach the basics.",
					Look::NORMAL
				);
				close_btn(b, "Close");
			});
		}),
		Modal::Add => card(p, 560.0, |c| {
			c.spawn(heading("What do you want to add?", 30.0, ACCENT));
			c.spawn(text(
				"Pick one, then move the mouse into the 3D view. A see-through preview shows where it will go. Click to place it.",
				BODY,
				DIM
			));
			for (title, list, prefab) in [
				("Building blocks", PALETTE, false),
				("Ready-made things", PREFABS, true)
			] {
				c.spawn(heading(title, 22.0, TEXT));
				c.spawn(Node {
					flex_wrap: FlexWrap::Wrap,
					column_gap: Val::Px(6.0),
					row_gap: Val::Px(6.0),
					align_content: AlignContent::FlexStart,
					..default()
				})
				.with_children(|g| {
					for (i, pl) in list.iter().enumerate() {
						button(
							g,
							Cmd::Place(prefab, i),
							pl.label,
							"",
							&format!("{}\n{}", pl.label, pl.tip),
							Look::NORMAL,
							100.0
						);
					}
				});
			}
			buttons(c, |b| {
				btn(
					b,
					Cmd::OpenLibrary,
					"Object library...",
					"Every model in the game (furniture, lamps, boxes, plants, cars...): pick one and place it.",
					GO
				);
				close_btn(b, "Cancel");
			});
		}),
		Modal::Library => card(p, 760.0, |c| {
			c.spawn(heading("Object library", 30.0, ACCENT));
			c.spawn(text(
				format!(
					"{} models. Click one, then click in the 3D view to place it. Turn it with the ring or type an angle.",
					ed.models.len()
				),
				BODY,
				DIM
			));
			c.spawn(Node {
				flex_wrap: FlexWrap::Wrap,
				column_gap: Val::Px(6.0),
				row_gap: Val::Px(6.0),
				align_content: AlignContent::FlexStart,
				..default()
			})
			.with_children(|g| {
				for (i, m) in ed.models.iter().enumerate().skip(ed.page * MODELS_PER_PAGE).take(MODELS_PER_PAGE) {
					let name = super::templates::pretty_model(m);
					button(
						g,
						Cmd::PlaceModel(i),
						&name,
						"",
						&format!("{name}
models/{m}"),
						Look::NORMAL,
						170.0
					);
				}
			});
			pager(c, ed.page, ed.pages(ed.models.len(), MODELS_PER_PAGE));
			buttons(c, |b| close_btn(b, "Cancel"));
		}),
		Modal::Materials => card(p, 640.0, |c| {
			c.spawn(heading("Pick a material", 30.0, ACCENT));
			let cur = ed.sel_material();
			let pages = ed.pages(ed.doc.materials.len(), MATS_PER_PAGE);
			c.spawn(text(
				format!(
					"A material is what a surface looks like. {} in this map. Click one to use it.",
					ed.doc.materials.len()
				),
				BODY,
				DIM
			));
			c.spawn(Node {
				flex_wrap: FlexWrap::Wrap,
				column_gap: Val::Px(8.0),
				row_gap: Val::Px(8.0),
				align_content: AlignContent::FlexStart,
				align_items: AlignItems::FlexStart,
				..default()
			})
			.with_children(|g| {
				for name in ed
					.doc
					.materials
					.iter()
					.skip(ed.page * MATS_PER_PAGE)
					.take(MATS_PER_PAGE)
				{
					let col = ed
						.doc
						.mat_colors
						.get(name)
						.map(|c| Color::srgb(c[0], c[1], c[2]))
						.unwrap_or(Color::srgb(0.5, 0.5, 0.5));
					let mine = cur.as_deref() == Some(name);
					g.spawn((
						Button::default(),
						Btn(Cmd::Material(name.clone())),
						Tip(format!(
							"{name}\nClick to use this material{}.",
							if mine { " (it is the current one)" } else { "" }
						)),
						Look::NORMAL,
						Node {
							border_radius: BorderRadius::all(Val::Px(4.0)),
							width: Val::Px(92.0),
							height: Val::Px(86.0),
							overflow: Overflow::clip(),
							flex_direction: FlexDirection::Column,
							align_items: AlignItems::Center,
							padding: UiRect::all(Val::Px(4.0)),
							row_gap: Val::Px(3.0),
							border: UiRect::all(Val::Px(2.0)),
							..default()
						},
						BackgroundColor(BTN),
						BorderColor::all(if mine { ACCENT } else { PANEL_EDGE })
					))
					.with_children(|s| {
						s.spawn((
							Node {
								width: Val::Px(80.0),
								height: Val::Px(46.0),
								border: UiRect::all(Val::Px(1.0)),
								..default()
							},
							BackgroundColor(col),
							BorderColor::all(Color::srgb(0.7, 0.7, 0.7))
						));
						s.spawn((
							text(name.clone(), SMALL, TEXT),
							Node {
								max_width: Val::Px(84.0),
								..default()
							},
							TextLayout::linebreak(LineBreak::AnyCharacter)
						));
					});
				}
			});
			pager(c, ed.page, pages);
			buttons(c, |b| close_btn(b, "Cancel"));
		}),
		Modal::Files => card(p, 600.0, |c| {
			c.spawn(heading("Open a map", 30.0, ACCENT));
			c.spawn(text(
				format!("Every map file under {}. Click one to open it.", ed.base.display()),
				SMALL + 1.0,
				DIM
			));
			let root = ed.doc.dir.join(&ed.doc.root);
			for (i, name) in ed.files_page() {
				let path = ed.base.join(name);
				let tag = if path == root {
					"  (open now)"
				} else if ed.doc.texts.keys().any(|k| ed.doc.dir.join(k) == path) {
					"  (part of this map: jumps to it)"
				} else {
					""
				};
				let look = if path == root {
					Look {
						base: BTN_ACTIVE,
						..Look::NORMAL
					}
				} else {
					Look::NORMAL
				};
				c.spawn((
					Button::default(),
					Btn(Cmd::OpenFile(i)),
					Tip(format!("{name}\nOpen this map in the editor.")),
					look,
					Node {
						border_radius: BorderRadius::all(Val::Px(4.0)),
						padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
						..default()
					},
					BackgroundColor(look.base)
				))
				.with_child(text(format!("{name}{tag}"), BODY, TEXT));
			}
			pager(c, ed.page, ed.pages(ed.files.len(), PER_PAGE));
			buttons(c, |b| {
				btn(
					b,
					Cmd::Act(Action::NewMap),
					"New map...",
					"Make a new map from a template: an empty room with a floor and four walls.",
					GO
				);
				close_btn(b, "Cancel");
			});
		}),
		Modal::History => card(p, 560.0, |c| {
			c.spawn(heading("Your changes", 30.0, ACCENT));
			c.spawn(text(
				"Newest at the bottom. Click a step to go back (or forward) to just after it. Greyed steps are undone and can come back.",
				BODY,
				DIM
			));
			let all = ed.log.entries();
			let skip = all.len().saturating_sub(14);
			if skip > 0 {
				c.spawn(text(format!("... {skip} older changes"), SMALL + 1.0, DIM));
			}
			if all.is_empty() {
				c.spawn(text("Nothing changed yet.", BODY, DIM));
			}
			for (i, (what, applied)) in all.iter().enumerate().skip(skip) {
				c.spawn((
					Button::default(),
					Btn(Cmd::HistoryTo(i + 1)),
					Tip(format!(
						"Go to this point\nUndoes or redoes changes until \"{what}\" is the last one done."
					)),
					Look::NORMAL,
					Node {
						border_radius: BorderRadius::all(Val::Px(4.0)),
						padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)),
						..default()
					},
					BackgroundColor(BTN)
				))
				.with_child(text(
					format!("{}.  {what}", i + 1),
					BODY,
					if *applied { TEXT } else { OFF_TEXT }
				));
			}
			buttons(c, |b| {
				super::chrome::act_button(b, Action::Undo);
				super::chrome::act_button(b, Action::Redo);
				close_btn(b, "Close");
			});
		}),
		Modal::NewMap => card(p, 540.0, |c| {
			c.spawn(heading("New map from template", 30.0, ACCENT));
			c.spawn(text(
				"You get an empty 10 by 10 m room with a floor, four walls and a light. Type a name for it (letters and numbers).",
				BODY,
				DIM
			));
			let name = ed.name_input.clone().unwrap_or_default();
			c.spawn((
				Node {
					border_radius: BorderRadius::all(Val::Px(4.0)),
					padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
					border: UiRect::all(Val::Px(1.0)),
					..default()
				},
				BackgroundColor(Color::srgb(0.05, 0.055, 0.07)),
				BorderColor::all(ACCENT)
			))
			.with_child(text(format!("{name}|"), BODY + 3.0, TEXT));
			let file = super::templates::map_file_name(&name);
			c.spawn(text(
				match file {
					Some(f) => format!("It will be saved as assets/maps/{f}"),
					None => "Start typing a name...".into()
				},
				SMALL + 1.0,
				DIM
			));
			buttons(c, |b| {
				close_btn(b, "Cancel");
				btn(
					b,
					Cmd::CreateMap,
					"Create map",
					"Make the file and open it. (Enter)",
					GO
				);
			});
		}),
		Modal::Error { title, problem } => card(p, 580.0, |c| {
			c.spawn(heading(title.clone(), 30.0, BAD));
			c.spawn(text(problem.text.clone(), BODY + 1.0, TEXT));
			buttons(c, |b| {
				if problem.file.is_some() || !problem.path.is_empty() {
					btn(
						b,
						Cmd::JumpToProblem,
						"Jump to the problem",
						"Select the object this is about and fly the camera to it.",
						GO
					);
				}
				close_btn(b, "OK");
			});
		}),
		Modal::ConfirmDelete { count } => card(p, 500.0, |c| {
			c.spawn(heading(format!("Delete {count} things?"), 30.0, BAD));
			c.spawn(text(
				format!(
					"This removes {count} objects at once (everything inside it, and every copy). You can still bring them back with Undo."
				),
				BODY + 1.0,
				TEXT
			));
			buttons(c, |b| {
				btn(b, Cmd::Close, "Keep them", "Cancel and keep everything. (Esc)", GO);
				btn(
					b,
					Cmd::ConfirmDelete,
					&format!("Delete {count}"),
					"Remove them. Undo brings them back.",
					Look::DANGER
				);
			});
		}),
		Modal::Unsaved(p2) => card(p, 540.0, |c| {
			let (title, what) = match p2 {
				Pending::Quit => ("Quit the editor?", "quit"),
				Pending::Open(_) => ("Open another map?", "open the other map"),
				Pending::Reload => ("Read the file again?", "read the file again")
			};
			c.spawn(heading(title, 30.0, ACCENT));
			let files = ed.doc.dirty_files().join(", ");
			c.spawn(text(
				format!("You have changes that are not saved yet, in: {files}."),
				BODY + 1.0,
				TEXT
			));
			c.spawn(text(
				format!("Save them first, or {what} and lose them. (Save keeps a backup of the old file either way.)"),
				BODY,
				DIM
			));
			buttons(c, |b| {
				btn(b, Cmd::Close, "Cancel", "Go back to editing. (Esc)", Look::NORMAL);
				btn(
					b,
					Cmd::DiscardThen,
					"Don't save",
					"Throw the unsaved changes away and continue.",
					Look::DANGER
				);
				btn(
					b,
					Cmd::SaveThen,
					"Save, then continue",
					"Write the changes to the file (with a backup), then continue.",
					GO
				);
			});
		})
	}
}

fn pager(
	p: &mut ChildSpawnerCommands,
	page: usize,
	pages: usize
) {
	if pages <= 1 {
		return;
	}
	p.spawn(Node {
		column_gap: Val::Px(10.0),
		align_items: AlignItems::Center,
		justify_content: JustifyContent::Center,
		..default()
	})
	.with_children(|r| {
		if page > 0 {
			btn(r, Cmd::Page(-1), "Previous", "Show the previous page.", Look::NORMAL);
		}
		r.spawn(text(format!("Page {} of {pages}", page + 1), BODY, DIM));
		if page + 1 < pages {
			btn(r, Cmd::Page(1), "Next", "Show the next page.", Look::NORMAL);
		}
	});
}

fn build_tour(
	p: &mut ChildSpawnerCommands,
	ed: &Editor
) {
	let Some(step) = ed.tour.current() else { return };
	p.spawn((
		Node {
			border_radius: BorderRadius::all(Val::Px(8.0)),
			width: Val::Percent(100.0),
			flex_direction: FlexDirection::Column,
			row_gap: Val::Px(6.0),
			padding: UiRect::all(Val::Px(14.0)),
			border: UiRect::all(Val::Px(2.0)),
			..default()
		},
		BackgroundColor(Color::srgba(0.07, 0.075, 0.095, 0.97)),
		BorderColor::all(ACCENT),
		
		Interaction::None,
		FocusPolicy::Block
	))
	.with_children(|c| {
		c.spawn(heading(
			format!("Step {} of {}: {}", ed.tour.step + 1, STEPS.len(), step.title),
			26.0,
			ACCENT
		));
		c.spawn(text(step.text, BODY, TEXT));
		buttons(c, |b| {
			btn(
				b,
				Cmd::SkipTour,
				"Skip tour",
				"Close the tour. The Tour button starts it again.",
				Look::NORMAL
			);
			btn(
				b,
				Cmd::NextTourStep,
				"Next step",
				"Skip this step and show the next one.",
				Look::NORMAL
			);
		});
	});
}
