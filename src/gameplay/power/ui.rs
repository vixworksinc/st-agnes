//! The panel on screen while a power box is open: a scuffed steel face with
//! indicator lamps, a gauge and bars, in the camcorder's tint. It flickers with
//! the dead building's power, flashes red when you slip, and shows a walkie
//! read-out of how close the guard is.

use bevy::prelude::*;

use super::{
	logic::{self, Frame, Mini},
	spawn::BOXES,
	systems::KEYS,
	PowerState
};
use crate::hud::Face;

/// Palette for wire colours (index = colour id in logic.rs).
const WIRE_COLOURS: [Color; logic::WIRE_PALETTE] = [
	Color::srgb(0.90, 0.12, 0.10),
	Color::srgb(0.95, 0.55, 0.08),
	Color::srgb(0.95, 0.90, 0.15),
	Color::srgb(0.15, 0.80, 0.25),
	Color::srgb(0.15, 0.80, 0.85),
	Color::srgb(0.20, 0.30, 0.95),
	Color::srgb(0.70, 0.25, 0.90),
	Color::srgb(0.95, 0.95, 0.95)
];
const DARK: Color = Color::srgb(0.06, 0.07, 0.07);
const AMBER: Color = Color::srgb(1.0, 0.72, 0.15);
const STEEL: Color = Color::srgb(0.20, 0.23, 0.22);
const PIPS: usize = 8;

#[derive(Component)]
pub(super) struct PanelRoot;

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Part {
	Root,
	Lamp(usize),
	Pip(usize),
	SlotsRow,
	PipsRow,
	Gauge,
	Band,
	Needle,
	ProgFill,
	AuxBox,
	AuxFill
}

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Label {
	Title,
	Hint,
	Walkie,
	Clock,
	Key(usize)
}

fn text(
	label: Label,
	size: f32,
	colour: Color
) -> impl Bundle {
	(
		label,
		Text::new(""),
		TextFont {
			font_size: FontSize::Px(size),
			..default()
		},
		TextColor(colour),
		Face::Osd
	)
}

fn build(commands: &mut Commands) {
	commands
		.spawn((
			PanelRoot,
			Part::Root,
			Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(50.0),
				margin: UiRect::left(Val::Px(-270.0)),
				bottom: Val::Px(96.0),
				width: Val::Px(540.0),
				padding: UiRect::all(Val::Px(14.0)),
				border: UiRect::all(Val::Px(3.0)),
				flex_direction: FlexDirection::Column,
				row_gap: Val::Px(8.0),
				..default()
			},
			BackgroundColor(Color::srgba(0.03, 0.04, 0.04, 0.92)),
			BorderColor::all(STEEL)
		))
		.with_children(|p| {
			p.spawn(text(Label::Title, 20.0, AMBER));
			p.spawn(text(Label::Hint, 14.0, Color::srgba(0.93, 0.92, 0.89, 0.8)));
			// The lamps or terminals, each over its key.
			p.spawn((
				Part::SlotsRow,
				Node {
					justify_content: JustifyContent::SpaceBetween,
					margin: UiRect::vertical(Val::Px(4.0)),
					..default()
				}
			))
			.with_children(|row| {
				for i in 0..logic::SLOTS {
					row.spawn(Node {
						flex_direction: FlexDirection::Column,
						align_items: AlignItems::Center,
						row_gap: Val::Px(4.0),
						..default()
					})
					.with_children(|c| {
						c.spawn((
							Part::Lamp(i),
							Node {
								width: Val::Px(70.0),
								height: Val::Px(54.0),
								border: UiRect::all(Val::Px(3.0)),
								..default()
							},
							BackgroundColor(DARK),
							BorderColor::all(STEEL)
						));
						c.spawn(text(Label::Key(i), 15.0, Color::srgba(0.93, 0.92, 0.89, 0.7)));
					});
				}
			});
			// Progress pips: the pattern length, or the wires to connect.
			p.spawn((
				Part::PipsRow,
				Node {
					column_gap: Val::Px(6.0),
					..default()
				}
			))
			.with_children(|row| {
				for i in 0..PIPS {
					row.spawn((
						Part::Pip(i),
						Node {
							width: Val::Px(26.0),
							height: Val::Px(12.0),
							border: UiRect::all(Val::Px(2.0)),
							..default()
						},
						BackgroundColor(DARK),
						BorderColor::all(STEEL)
					));
				}
			});
			// The tuning gauge: a band to hold the needle in.
			p.spawn((
				Part::Gauge,
				Node {
					width: Val::Percent(100.0),
					height: Val::Px(30.0),
					border: UiRect::all(Val::Px(2.0)),
					..default()
				},
				BackgroundColor(DARK),
				BorderColor::all(STEEL)
			))
			.with_children(|g| {
				g.spawn((
					Part::Band,
					Node {
						position_type: PositionType::Absolute,
						height: Val::Percent(100.0),
						..default()
					},
					BackgroundColor(Color::srgba(0.1, 0.8, 0.3, 0.55))
				));
				g.spawn((
					Part::Needle,
					Node {
						position_type: PositionType::Absolute,
						width: Val::Px(4.0),
						height: Val::Percent(100.0),
						..default()
					},
					BackgroundColor(Color::srgb(1.0, 0.2, 0.15))
				));
			});
			bar(p, Part::ProgFill, None, Color::srgb(0.25, 0.85, 0.35));
			bar(p, Part::AuxFill, Some(Part::AuxBox), Color::srgb(0.95, 0.6, 0.1));
			p.spawn(text(Label::Clock, 14.0, Color::srgba(0.93, 0.92, 0.89, 0.8)));
			p.spawn(text(Label::Walkie, 14.0, Color::srgb(0.6, 0.8, 0.65)));
		});
}

fn bar(
	p: &mut ChildSpawnerCommands,
	fill: Part,
	outer: Option<Part>,
	colour: Color
) {
	let mut b = p.spawn((
		Node {
			width: Val::Percent(100.0),
			height: Val::Px(12.0),
			border: UiRect::all(Val::Px(2.0)),
			..default()
		},
		BackgroundColor(DARK),
		BorderColor::all(STEEL)
	));
	if let Some(o) = outer {
		b.insert(o);
	}
	b.with_children(|c| {
		c.spawn((
			fill,
			Node {
				width: Val::Percent(0.0),
				height: Val::Percent(100.0),
				..default()
			},
			BackgroundColor(colour)
		));
	});
}

/// Panel flicker 0.55..1: the dead building's power, flaring and sagging.
fn flicker(t: f32) -> f32 {
	let a = (t * 23.0).sin() * (t * 7.1).cos();
	let b = ((t * 3.7).sin() * 40.0).sin();
	(0.82 + 0.13 * a + if b > 0.97 { -0.3 } else { 0.0 }).clamp(0.5, 1.0)
}

fn show(visible: bool) -> Display {
	if visible {
		Display::Flex
	} else {
		Display::None
	}
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn panel(
	mut commands: Commands,
	power: Res<PowerState>,
	time: Res<Time>,
	root: Query<Entity, With<PanelRoot>>,
	mut parts: Query<(&Part, &mut Node, &mut BackgroundColor, &mut BorderColor)>,
	mut labels: Query<(&Label, &mut Text, &mut TextColor)>
) {
	let Some(s) = &power.session else {
		for e in &root {
			commands.entity(e).despawn();
		}
		return;
	};
	if root.is_empty() {
		build(&mut commands);
		return;
	}
	let spec = &BOXES[s.box_i];
	let fl = flicker(time.elapsed_secs());
	let lit = |c: Color, k: f32| {
		let l = c.to_linear();
		Color::linear_rgb(l.red * k * fl, l.green * k * fl, l.blue * k * fl)
	};
	let dim = |c: Color| lit(c, 0.18);

	// What the lamps and pips show for this minigame.
	let mut lamp: [(Color, bool); logic::SLOTS] = [(DARK, true); logic::SLOTS];
	let mut pips: Vec<(Color, bool)> = Vec::new();
	let (mut gauge, mut aux) = (None::<(f32, f32, f32)>, None::<f32>);
	let (title, hint, clock);
	let mut lamp_keys = true;
	match &s.mini {
		Mini::Sequence(q) => {
			let f: Frame = q.frame();
			for (i, l) in lamp.iter_mut().enumerate() {
				l.0 = if f.lit == Some(i) {
					lit(AMBER, 1.0)
				} else if f.ghost == Some(i) {
					lit(AMBER, 0.28)
				} else {
					dim(AMBER)
				};
			}
			if let Some((i, _, ok)) = s.pressed {
				lamp[i].0 = if ok {
					lit(Color::srgb(0.2, 0.9, 0.3), 1.0)
				} else {
					lit(Color::srgb(1.0, 0.15, 0.1), 1.0)
				};
			}
			pips = (0..q.pattern().len())
				.map(|i| {
					(
						if i < q.done {
							lit(Color::srgb(0.2, 0.9, 0.3), 1.0)
						} else {
							dim(AMBER)
						},
						true
					)
				})
				.collect();
			aux = (!q.playing()).then(|| q.time_left() / logic::SEQ_INPUT_SECS[spec.tier]);
			title = format!("{}  /  {}", s.mini.kind().name(), spec.name);
			hint = if q.playing() {
				"WATCH. Dim lights are decoys.".to_string()
			} else {
				"Flip them in the order shown. A slip trips it and replays.".to_string()
			};
			clock = format!("Trips: {}   Breaker {}/{}", q.trips, q.done, q.pattern().len());
		}
		Mini::Wires(w) => {
			let seen = w.lit();
			for (i, l) in lamp.iter_mut().enumerate() {
				l.1 = i < w.right.len();
				l.0 = if i >= w.right.len() {
					DARK
				} else if seen {
					lit(WIRE_COLOURS[w.right[i]], 1.0)
				} else {
					lit(Color::srgb(0.25, 0.25, 0.25), 0.4)
				};
			}
			if let Some((i, _, ok)) = s.pressed {
				if i < w.right.len() && !ok {
					lamp[i].0 = lit(Color::srgb(1.0, 0.15, 0.1), 1.0);
				}
			}
			pips = w
				.left
				.iter()
				.enumerate()
				.map(|(i, c)| {
					let col = if i < w.done {
						lit(WIRE_COLOURS[*c], 0.25)
					} else if seen || i == w.done && fl > 0.7 {
						lit(WIRE_COLOURS[*c], 1.0)
					} else {
						lit(Color::srgb(0.25, 0.25, 0.25), 0.4)
					};
					(col, true)
				})
				.collect();
			aux = Some((w.left_s / logic::WIRE_SECS[spec.tier]).clamp(0.0, 1.0));
			title = format!("{}  /  {}", s.mini.kind().name(), spec.name);
			hint = "Left to right: plug each wire (first one lit) into the terminal of its colour.".to_string();
			clock = format!(
				"Round {}/{}   {:.0}s   {}",
				w.round + 1,
				logic::WIRE_ROUNDS[spec.tier],
				w.left_s.max(0.0),
				if seen { "" } else { "LIGHTS OUT - remember" }
			);
		}
		Mini::Tuning(t) => {
			lamp_keys = false;
			gauge = Some((t.centre - t.band() * 0.5, t.band(), t.needle));
			title = format!("{}  /  {}", s.mini.kind().name(), spec.name);
			hint =
				"HOLD RIGHT MOUSE to wind the dial up; let go and it falls. Keep the needle in the green.".to_string();
			clock = format!(
				"Locked {:.1}/{:.1}s   {}",
				t.progress,
				logic::TUNE_NEED[spec.tier],
				"|".repeat((t.closeness() * 8.0) as usize)
					+ if t.in_band() { " SIGNAL" } else { "" }.to_string().as_str()
			);
		}
		Mini::Crank(c) => {
			for (i, l) in lamp.iter_mut().enumerate() {
				l.1 = i < 2;
				// The pad to hit next glows.
				let next = c.last.map(|l| 1 - l).unwrap_or(0);
				l.0 = if i == next { lit(AMBER, 1.0) } else { dim(AMBER) };
			}
			if let Some((i, _, ok)) = s.pressed {
				if !ok {
					lamp[i.min(1)].0 = lit(Color::srgb(1.0, 0.15, 0.1), 1.0);
				}
			}
			aux = Some(c.stamina);
			title = format!("{}  /  {}", s.mini.kind().name(), spec.name);
			hint = "Alternate the two pads. The same one twice slips. Mash and you tire.".to_string();
			clock = format!("Crank {:.0}%   stamina {:.0}%", c.progress * 100.0, c.stamina * 100.0);
		}
	}
	let walkie = if s.seen {
		"WALKIE: \"...contact. I see you.\"  HE SEES YOU".to_string()
	} else if s.guard > 0.7 {
		"WALKIE: boots, very close...".to_string()
	} else if s.guard > 0.35 {
		"WALKIE: footsteps, getting louder".to_string()
	} else if s.guard > 0.05 {
		"WALKIE: static... far off".to_string()
	} else {
		"WALKIE: quiet".to_string()
	};

	for (part, mut node, mut bg, mut border) in &mut parts {
		match *part {
			Part::Root => {
				let red = s.flash / 0.45;
				bg.0 = Color::srgba(0.03 + red * 0.5, 0.04, 0.04, 0.92);
				border.set_all(if red > 0.0 {
					Color::srgb(1.0, 0.15, 0.1)
				} else {
					lit(STEEL, 1.3)
				});
			}
			Part::SlotsRow => node.display = show(lamp_keys),
			Part::Lamp(i) => {
				node.display = show(lamp[i].1 && lamp_keys);
				bg.0 = lamp[i].0;
			}
			Part::PipsRow => node.display = show(!pips.is_empty()),
			Part::Pip(i) => {
				node.display = show(i < pips.len());
				if let Some((c, _)) = pips.get(i) {
					bg.0 = *c;
				}
			}
			Part::Gauge => node.display = show(gauge.is_some()),
			Part::Band => {
				if let Some((lo, w, _)) = gauge {
					node.left = Val::Percent(lo * 100.0);
					node.width = Val::Percent(w * 100.0);
				}
			}
			Part::Needle => {
				if let Some((_, _, n)) = gauge {
					node.left = Val::Percent(n * 100.0 - 0.5);
				}
			}
			Part::ProgFill => node.width = Val::Percent(s.mini.progress() * 100.0),
			Part::AuxBox => node.display = show(aux.is_some()),
			Part::AuxFill => node.width = Val::Percent(aux.unwrap_or(0.0) * 100.0)
		}
	}
	for (label, mut t, mut col) in &mut labels {
		let want = match *label {
			Label::Title => title.clone(),
			Label::Hint => hint.clone(),
			Label::Clock => clock.clone(),
			Label::Walkie => walkie.clone(),
			Label::Key(i) if !lamp[i].1 || !lamp_keys => String::new(),
			Label::Key(i) => match (&s.mini, i) {
				(Mini::Crank(_), 0) => "[Y] left".to_string(),
				(Mini::Crank(_), 1) => "[U] right".to_string(),
				_ => format!("[{}]", key_name(i))
			}
		};
		if t.0 != want {
			t.0 = want;
		}
		if matches!(*label, Label::Walkie) {
			col.0 = if s.seen {
				Color::srgb(1.0, 0.3, 0.2)
			} else if s.guard > 0.35 {
				Color::srgb(1.0, 0.75, 0.3)
			} else {
				Color::srgb(0.6, 0.8, 0.65)
			};
		}
	}
	let _ = KEYS;
}

fn key_name(i: usize) -> &'static str {
	["Y", "U", "I", "O", "P"][i]
}
