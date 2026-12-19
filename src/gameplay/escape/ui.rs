//! The panel on screen while an escape minigame is open: a dark plate with the
//! puzzle drawn in text, the chase pressure as a bar, and a red flash on a slip.

use bevy::prelude::*;

use super::{
	barricade::{self, Barricade},
	hide::{self, Hide},
	lock::Lock,
	machine::CALM_GAP,
	radio::Radio,
	vent::{self, Vent},
	wires::{self, Wires},
	EscapeState, Machine, Mini, Phase
};
use crate::hud::Face;

const AMBER: Color = Color::srgb(1.0, 0.72, 0.15);
const PAPER: Color = Color::srgba(0.93, 0.92, 0.89, 0.9);
const RED: Color = Color::srgb(1.0, 0.2, 0.15);
const STEEL: Color = Color::srgb(0.20, 0.23, 0.22);
/// Seconds of gap the pressure bar is full at.
const BAR_FULL: f32 = 20.0;

#[derive(Component)]
pub(super) struct PanelRoot;

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Label {
	Title,
	Body,
	Hint,
	Gap
}

#[derive(Component)]
pub(super) struct GapFill;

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
			Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(50.0),
				margin: UiRect::left(Val::Px(-290.0)),
				bottom: Val::Px(96.0),
				width: Val::Px(580.0),
				padding: UiRect::all(Val::Px(14.0)),
				border: UiRect::all(Val::Px(3.0)),
				flex_direction: FlexDirection::Column,
				row_gap: Val::Px(8.0),
				..default()
			},
			BackgroundColor(Color::srgba(0.03, 0.04, 0.04, 0.92)),
			BorderColor::all(STEEL),
			GlobalZIndex(40)
		))
		.with_children(|p| {
			p.spawn(text(Label::Title, 20.0, AMBER));
			p.spawn(text(Label::Body, 19.0, PAPER));
			p.spawn(text(Label::Hint, 14.0, Color::srgba(0.93, 0.92, 0.89, 0.75)));
			p.spawn((
				Node {
					width: Val::Percent(100.0),
					height: Val::Px(12.0),
					border: UiRect::all(Val::Px(2.0)),
					..default()
				},
				BackgroundColor(Color::srgb(0.06, 0.07, 0.07)),
				BorderColor::all(STEEL)
			))
			.with_children(|b| {
				b.spawn((
					GapFill,
					Node {
						width: Val::Percent(100.0),
						height: Val::Percent(100.0),
						..default()
					},
					BackgroundColor(Color::srgb(0.25, 0.85, 0.35))
				));
			});
			p.spawn(text(Label::Gap, 14.0, Color::srgb(0.6, 0.8, 0.65)));
		});
}

fn bar(
	frac: f32,
	width: usize
) -> String {
	let n = (frac.clamp(0.0, 1.0) * width as f32).round() as usize;
	format!("[{}{}]", "=".repeat(n), ".".repeat(width - n))
}

fn lock_text(l: &Lock) -> (String, String) {
	let wheels: Vec<String> = l
		.dial
		.iter()
		.enumerate()
		.map(|(i, d)| if i == l.sel { format!(">{d}<") } else { format!(" {d} ") })
		.collect();
	let status = if l.jammed() {
		format!("JAMMED  {:.0}s", l.jam.ceil())
	} else if l.wrong > 0 {
		format!("{} wrong", l.wrong)
	} else {
		"Read the note on the wall".to_string()
	};
	(
		format!("[ {} ]\n\n{status}", wheels.join(" | ")),
		"A / D choose wheel   W / S turn   E pull   (the note is a few metres along the wall)".into()
	)
}

fn wires_text(w: &Wires) -> (String, String) {
	let mut s = String::from("   WIRES                 TERMINALS\n");
	for i in 0..wires::N {
		let left = format!(
			"{} {:<7}{}",
			i + 1,
			wires::NAMES[w.left[i] as usize],
			if w.linked[i] {
				"  [linked]"
			} else if w.picked == Some(i) {
				"  <- in hand"
			} else {
				""
			}
		);
		s.push_str(&format!("{left:<26}{} {}\n", i + 1, wires::NAMES[w.right[i] as usize]));
	}
	s.push_str(&format!("\nloose terminals swap in {:.0}s", w.shuffle.ceil()));
	(
		s,
		"1-5: take a wire, then 1-5: push it onto the terminal of the same colour. A wrong one shorts the lot.".into()
	)
}

fn barricade_text(b: &Barricade) -> (String, String) {
	let cells = 36usize;
	let at = |x: f32| ((x / barricade::TRACK) * (cells - 1) as f32).round() as usize;
	let mut track = vec!['.'; cells];
	for p in &b.pieces {
		let gap = at(p.target);
		if track[gap] == '.' {
			track[gap] = ':';
		}
	}
	for (i, p) in b.pieces.iter().enumerate() {
		let c = if p.placed {
			'#'
		} else if i == b.cur {
			'@'
		} else {
			'o'
		};
		track[at(p.x)] = c;
	}
	let line: String = track.into_iter().collect();
	let cur = b.pieces.get(b.cur);
	(
		format!(
			"|{line}|\nhauling: {}   placed {}/{}\ndoor {}",
			cur.map(|p| p.name).unwrap_or("-"),
			b.placed(),
			b.pieces.len(),
			bar(b.door, 16)
		),
		"Hold A / D to haul it along. It slides. Brake, then E to set it down inside a gap ( : ).".into()
	)
}

fn hide_text(h: &Hide) -> (String, String) {
	let torch = if h.sweeping() {
		"TORCH ON THE LOCKER"
	} else {
		match h.next_sweep() {
			Some(d) if d < 1.2 => "light under the door...",
			Some(_) => "dark",
			None => "dark. quiet."
		}
	};
	(
		format!(
			"breath {}\nnoise  {}\n\n{torch}{}\n{:.0}s to go",
			bar(h.breath, 20),
			bar(h.heard, 20),
			if h.gasp > 0.0 { "   *GASP*" } else { "" },
			(hide::TOTAL - h.t).max(0.0).ceil()
		),
		"Hold SPACE to hold your breath. Hold it while the torch is on you, breathe while it is not.".into()
	)
}

fn vent_text(v: &Vent) -> (String, String) {
	let n = 24usize;
	let pos = (v.phase() * n as f32) as usize;
	let line: String = (0..=n)
		.map(|i| {
			if i == pos {
				'*'
			} else if i == n {
				'|'
			} else {
				'-'
			}
		})
		.collect();
	let beat = if v.phase() > 0.8 || v.phase() < 0.1 {
		"NOW"
	} else {
		"   "
	};
	(
		format!(
			"screw {}/{}   ratchet {}/{}   next: {}\n{line} {beat}",
			(v.screw + 1).min(vent::SCREWS),
			vent::SCREWS,
			v.streak,
			vent::PRESSES,
			if v.side == 0 { "LEFT (A)" } else { "RIGHT (D)" }
		),
		"Press A, D, A to the beat. Off the beat, or a missed beat, and the cover rattles.".into()
	)
}

fn radio_text(r: &Radio) -> (String, String) {
	let n = 40usize;
	let at = (r.dial * (n - 1) as f32).round() as usize;
	let line: String = (0..n).map(|i| if i == at { 'V' } else { '-' }).collect();
	let pulses = match r.pulses() {
		Some(p) => format!("{} pulse(s), repeating", p),
		None => "static".into()
	};
	(
		format!(
			"{line}\nsignal {}\n{pulses}\nlock   {}",
			bar(r.strength(), 20),
			bar(r.lock, 20)
		),
		"Hold A / D to tune, SPACE for fine tuning. The safe channel pulses THREE times. The others scream.".into()
	)
}

pub(super) fn body_of(m: &Machine) -> (String, String) {
	match &m.mini {
		Mini::Lock(l) => lock_text(l),
		Mini::Wires(w) => wires_text(w),
		Mini::Barricade(b) => barricade_text(b),
		Mini::Hide(h) => hide_text(h),
		Mini::Vent(v) => vent_text(v),
		Mini::Radio(r) => radio_text(r)
	}
}

#[allow(clippy::type_complexity)]
pub(super) fn panel(
	mut commands: Commands,
	state: Res<EscapeState>,
	root: Query<Entity, With<PanelRoot>>,
	mut border: Query<&mut BorderColor, With<PanelRoot>>,
	mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
	mut fill: Query<(&mut Node, &mut BackgroundColor), With<GapFill>>
) {
	let Some(a) = &state.active else {
		for e in &root {
			commands.entity(e).despawn();
		}
		return;
	};
	if root.is_empty() {
		build(&mut commands);
		return;
	}
	let m = &a.m;
	let (body, hint) = body_of(m);
	let slipped = m.flash > 0.0;
	for mut b in &mut border {
		*b = BorderColor::all(if slipped { RED } else { STEEL });
	}
	for (l, mut t, mut c) in &mut labels {
		match l {
			Label::Title => {
				t.0 = format!("{}  /  fails {}", m.kind().title(), m.fails);
				c.0 = if slipped { RED } else { AMBER };
			}
			Label::Body => {
				t.0 = body.clone();
				c.0 = if slipped { RED } else { PAPER };
			}
			Label::Hint => t.0 = format!("{hint}   (Esc: let go)"),
			Label::Gap => {
				t.0 = if m.gap >= CALM_GAP - 1.0 {
					"Nothing chasing you.".into()
				} else if m.phase == Phase::Playing {
					format!("Nearest guard: {:.0}s away", m.gap.max(0.0))
				} else {
					String::new()
				}
			}
		}
	}
	for (mut n, mut bg) in &mut fill {
		let f = (m.gap / BAR_FULL).clamp(0.0, 1.0);
		n.width = Val::Percent(f * 100.0);
		bg.0 = Color::srgb(1.0 - f * 0.75, 0.2 + f * 0.65, 0.2);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::escape::{Kind, KINDS};

	#[test]
	fn every_minigame_draws_something_and_a_hint() {
		for k in KINDS {
			let m = Machine::new(k, 1);
			let (body, hint) = body_of(&m);
			assert!(!body.is_empty() && !hint.is_empty(), "{k:?}");
			assert!(body.lines().count() >= 1);
		}
		let _ = Kind::Lock;
	}

	#[test]
	fn bars_fill_in_proportion() {
		assert_eq!(bar(0.0, 4), "[....]");
		assert_eq!(bar(1.0, 4), "[====]");
		assert_eq!(bar(0.5, 4), "[==..]");
		assert_eq!(bar(9.0, 4), "[====]");
	}
}
