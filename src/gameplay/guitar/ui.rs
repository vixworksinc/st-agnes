//! The screens: the song list, the highway and the result card. Built once per
//! screen by `rebuild`; the systems at the bottom move the notes and update the
//! numbers every frame. Sizes are design pixels for a 720p window, times `Guitar.scale`.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::{
	chart::{LEAD, SONGS},
	judge::NoteState,
	score::{multiplier, STAR_MIN},
	systems::Flash,
	Guitar, Screen
};
use crate::hud::Face;

pub const LANE_W: f32 = 84.0;
pub const HW_W: f32 = LANE_W * 5.0;
pub const HW_H: f32 = 600.0;
pub const STRUM_Y: f32 = 492.0;
const GEM_W: f32 = 68.0;
const GEM_H: f32 = 24.0;
const FRET_D: f32 = 62.0;
const BEAT_LINES: usize = 18;
const GUARDS: usize = 5;

pub const LANE_COLOURS: [Color; 5] = [
	Color::srgb(0.12, 0.88, 0.25),
	Color::srgb(0.95, 0.12, 0.14),
	Color::srgb(0.98, 0.86, 0.1),
	Color::srgb(0.2, 0.48, 1.0),
	Color::srgb(1.0, 0.54, 0.08)
];
const KEY_LABELS: [&str; 5] = ["A", "S", "D", "F", "G"];
const GOLD: Color = Color::srgb(1.0, 0.82, 0.25);
const DIM: Color = Color::srgb(0.62, 0.6, 0.7);
const WHITE: Color = Color::srgb(0.95, 0.94, 0.98);

#[derive(Component)]
pub struct Gem {
	note: usize,
	lane: usize
}
#[derive(Component)]
pub struct BeatLine(usize);
#[derive(Component)]
pub struct Fret(usize);
#[derive(Component)]
pub struct Sil(f32);
#[derive(Component)]
pub enum Shimmer {
	Bg,
	Lane(usize)
}
#[derive(Component, PartialEq)]
pub enum Meter {
	Rock,
	Star
}
#[derive(Component, PartialEq)]
pub enum Hud {
	Score,
	Mult,
	Streak,
	Accuracy,
	Flash,
	Crowd,
	Hint
}
#[derive(Component)]
pub struct ResultStar(usize);

fn tint(
	c: Color,
	k: f32
) -> Color {
	let l = c.to_srgba();
	Color::srgba(l.red * k, l.green * k, l.blue * k, l.alpha)
}

fn px(
	v: f32,
	s: f32
) -> Val {
	Val::Px(v * s)
}

fn label<'a>(
	p: &'a mut ChildSpawnerCommands,
	s: &str,
	size: f32,
	colour: Color,
	face: Face,
	scale: f32
) -> EntityCommands<'a> {
	p.spawn((
		Text::new(s),
		TextFont {
			font_size: FontSize::Px(size * scale),
			..default()
		},
		TextColor(colour),
		face
	))
}

fn abs_rect<'a>(
	p: &'a mut ChildSpawnerCommands,
	rect: [f32; 4],
	colour: Color,
	s: f32
) -> EntityCommands<'a> {
	p.spawn((
		Node {
			position_type: PositionType::Absolute,
			left: px(rect[0], s),
			top: px(rect[1], s),
			width: px(rect[2], s),
			height: px(rect[3], s),
			..default()
		},
		BackgroundColor(colour)
	))
}

pub fn rebuild(
	commands: &mut Commands,
	g: &mut Guitar
) {
	if let Some(e) = g.root.take() {
		commands.entity(e).try_despawn();
	}
	let s = g.scale;
	let root = commands
		.spawn((
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Row,
				justify_content: JustifyContent::Center,
				align_items: AlignItems::Center,
				column_gap: px(26.0, s),
				..default()
			},
			BackgroundColor(Color::srgb(0.02, 0.012, 0.03)),
			GlobalZIndex(60)
		))
		.id();
	match g.screen {
		Screen::Menu => commands.entity(root).with_children(|p| menu(p, g)),
		Screen::Play => commands.entity(root).with_children(|p| play(p, g)),
		Screen::Result => commands.entity(root).with_children(|p| result(p, g)),
		Screen::Off => &mut commands.entity(root)
	};
	g.root = Some(root);
}

fn menu(
	p: &mut ChildSpawnerCommands,
	g: &Guitar
) {
	let s = g.scale;
	p.spawn(Node {
		flex_direction: FlexDirection::Column,
		align_items: AlignItems::Center,
		width: px(760.0, s),
		row_gap: px(6.0, s),
		..default()
	})
	.with_children(|c| {
		label(c, "TOY GUITAR", 68.0, GOLD, Face::Display, s);
		label(
			c,
			"ROCK HERO (not that one)  -  batteries not included",
			24.0,
			DIM,
			Face::Italic,
			s
		);
		c.spawn(Node {
			height: px(6.0, s),
			..default()
		});
		for (i, song) in SONGS.iter().enumerate() {
			let on = i == g.sel;
			c.spawn((
				Node {
					width: Val::Percent(100.0),
					padding: UiRect::axes(px(12.0, s), px(5.0, s)),
					justify_content: JustifyContent::SpaceBetween,
					align_items: AlignItems::Center,
					border: UiRect::all(px(2.0, s)),
					..default()
				},
				BackgroundColor(if on {
					Color::srgb(0.16, 0.1, 0.24)
				} else {
					Color::srgb(0.06, 0.04, 0.09)
				}),
				BorderColor::all(if on { GOLD } else { Color::srgb(0.16, 0.14, 0.22) })
			))
			.with_children(|r| {
				r.spawn(Node {
					flex_direction: FlexDirection::Column,
					..default()
				})
				.with_children(|l| {
					label(l, song.title, 40.0, if on { WHITE } else { DIM }, Face::Display, s);
					label(l, song.blurb, 20.0, DIM, Face::Italic, s);
				});
				r.spawn(Node {
					flex_direction: FlexDirection::Column,
					align_items: AlignItems::End,
					..default()
				})
				.with_children(|l| {
					// (By what it says, not its place on the list: a fourth song crashed this.)
					let hue = match song.difficulty {
						"EASY" => Color::srgb(0.3, 0.9, 0.4),
						"MEDIUM" => Color::srgb(0.95, 0.8, 0.2),
						_ => Color::srgb(0.95, 0.2, 0.25)
					};
					label(
						l,
						&format!("{}  {:.0} BPM", song.difficulty, song.bpm),
						26.0,
						hue,
						Face::Osd,
						s
					);
					let best = if g.best[i] > 0 {
						format!("BEST {}", g.best[i])
					} else {
						"NO SCORE YET".into()
					};
					label(l, &best, 22.0, DIM, Face::Osd, s);
				});
			});
		}
		c.spawn(Node {
			height: px(6.0, s),
			..default()
		});
		label(
			c,
			"UP / DOWN  choose        ENTER  play        ESC  put it down",
			22.0,
			WHITE,
			Face::Osd,
			s
		);
		label(
			c,
			"Frets: A S D F G  (or 1-5, or arrows).  Tap on the beat, or hold frets and strum with SPACE.  TAB: star power.",
			18.0,
			DIM,
			Face::Osd,
			s
		);
		let lat = format!(
			"AUDIO LATENCY {:+} ms   (, / .  adjusts by 5, hold SHIFT for 1)",
			g.latency_ms
		);
		label(c, &lat, 20.0, Color::srgb(0.5, 0.8, 0.9), Face::Osd, s);
	});
}

fn play(
	p: &mut ChildSpawnerCommands,
	g: &Guitar
) {
	let s = g.scale;
	let Some(run) = &g.run else { return };
	let def = SONGS[run.song];
	let panel = |s: f32| Node {
		flex_direction: FlexDirection::Column,
		width: px(250.0, s),
		row_gap: px(6.0, s),
		..default()
	};

	// ---- left: score, multiplier ------------------------------------------------
	p.spawn(panel(s)).with_children(|c| {
		label(c, def.title, 44.0, WHITE, Face::Display, s);
		label(
			c,
			&format!("{}  -  {:.0} BPM", def.difficulty, def.bpm),
			22.0,
			DIM,
			Face::Osd,
			s
		);
		c.spawn(Node {
			height: px(14.0, s),
			..default()
		});
		label(c, "SCORE", 20.0, DIM, Face::Osd, s);
		label(c, "0", 72.0, WHITE, Face::Display, s).insert(Hud::Score);
		label(c, "x1", 120.0, WHITE, Face::Display, s).insert(Hud::Mult);
		label(c, "STREAK 0", 28.0, GOLD, Face::Osd, s).insert(Hud::Streak);
		label(c, "ACCURACY 100%", 28.0, WHITE, Face::Osd, s).insert(Hud::Accuracy);
	});

	// ---- the highway --------------------------------------------------------------
	p.spawn((
		Node {
			width: px(HW_W, s),
			height: px(HW_H, s),
			overflow: Overflow::clip(),
			border: UiRect::all(px(3.0, s)),
			..default()
		},
		BackgroundColor(Color::srgb(0.05, 0.04, 0.09)),
		BorderColor::all(Color::srgb(0.35, 0.3, 0.45)),
		Shimmer::Bg
	))
	.with_children(|h| {
		// The guards in the dark at the far end, who came to see the show.
		for i in 0..GUARDS {
			let x = 14.0 + i as f32 * 82.0;
			silhouette(h, x, s, i as f32 * 0.37);
		}
		// Lanes, over the figures so they show through.
		for lane in 0..5 {
			let base = if lane % 2 == 0 {
				Color::srgba(0.06, 0.05, 0.12, 0.72)
			} else {
				Color::srgba(0.09, 0.07, 0.16, 0.72)
			};
			abs_rect(h, [lane as f32 * LANE_W, 0.0, LANE_W, HW_H], base, s).insert(Shimmer::Lane(lane));
		}
		for lane in 0..=5 {
			abs_rect(
				h,
				[lane as f32 * LANE_W - 1.0, 0.0, 2.0, HW_H],
				Color::srgba(0.7, 0.65, 0.9, 0.22),
				s
			);
		}
		for i in 0..BEAT_LINES {
			abs_rect(h, [0.0, -10.0, HW_W, 2.0], Color::srgba(1.0, 1.0, 1.0, 0.1), s)
				.insert((BeatLine(i), Visibility::Inherited));
		}
		// The strum line.
		abs_rect(h, [0.0, STRUM_Y - 2.0, HW_W, 4.0], Color::srgba(1.0, 1.0, 1.0, 0.55), s);
		// The notes.
		for (i, n) in run.judge.notes.iter().enumerate() {
			for lane in 0..5 {
				if n.mask & (1 << lane) != 0 {
					h.spawn((
						Node {
							border_radius: BorderRadius::all(px(7.0, s)),
							position_type: PositionType::Absolute,
							left: px(lane as f32 * LANE_W + (LANE_W - GEM_W) / 2.0, s),
							top: px(-100.0, s),
							width: px(GEM_W, s),
							height: px(GEM_H, s),
							border: UiRect::all(px(2.0, s)),
							display: Display::None,
							..default()
						},
						BackgroundColor(LANE_COLOURS[lane]),
						BorderColor::all(Color::srgb(1.0, 1.0, 1.0)),
						
						Gem { note: i, lane }
					));
				}
			}
		}
		// The fret buttons.
		for lane in 0..5 {
			let cx = lane as f32 * LANE_W + LANE_W / 2.0;
			h.spawn((
				Node {
					border_radius: BorderRadius::MAX,
					position_type: PositionType::Absolute,
					left: px(cx - FRET_D / 2.0, s),
					top: px(STRUM_Y - FRET_D / 2.0, s),
					width: px(FRET_D, s),
					height: px(FRET_D, s),
					border: UiRect::all(px(4.0, s)),
					justify_content: JustifyContent::Center,
					align_items: AlignItems::Center,
					..default()
				},
				BackgroundColor(tint(LANE_COLOURS[lane], 0.3)),
				BorderColor::all(tint(LANE_COLOURS[lane], 0.8)),
				
				Fret(lane)
			))
			.with_children(|f| {
				label(f, KEY_LABELS[lane], 30.0, WHITE, Face::Osd, s);
			});
		}
		// PERFECT! / MISS / ...
		h.spawn((
			Node {
				position_type: PositionType::Absolute,
				left: px(0.0, s),
				top: px(330.0, s),
				width: px(HW_W, s),
				justify_content: JustifyContent::Center,
				..default()
			},
			Visibility::Inherited
		))
		.with_children(|f| {
			label(f, "", 52.0, WHITE, Face::Display, s).insert(Hud::Flash);
		});
	});

	// ---- right: the crowd and star power ------------------------------------------
	p.spawn(panel(s)).with_children(|c| {
		label(c, "THE CROWD", 24.0, DIM, Face::Osd, s);
		c.spawn((
			Node {
				width: px(60.0, s),
				height: px(280.0, s),
				border: UiRect::all(px(3.0, s)),
				..default()
			},
			BackgroundColor(Color::srgb(0.08, 0.06, 0.12)),
			BorderColor::all(Color::srgb(0.4, 0.36, 0.5))
		))
		.with_children(|m| {
			m.spawn((
				Node {
					position_type: PositionType::Absolute,
					bottom: px(0.0, s),
					width: Val::Percent(100.0),
					height: Val::Percent(50.0),
					..default()
				},
				BackgroundColor(Color::srgb(0.9, 0.8, 0.1)),
				Meter::Rock
			));
		});
		label(c, "", 22.0, WHITE, Face::Italic, s).insert(Hud::Crowd);
		c.spawn(Node {
			height: px(8.0, s),
			..default()
		});
		label(c, "STAR POWER", 24.0, DIM, Face::Osd, s);
		c.spawn((
			Node {
				width: px(220.0, s),
				height: px(26.0, s),
				border: UiRect::all(px(3.0, s)),
				..default()
			},
			BackgroundColor(Color::srgb(0.08, 0.06, 0.12)),
			BorderColor::all(Color::srgb(0.4, 0.36, 0.5))
		))
		.with_children(|m| {
			m.spawn((
				Node {
					height: Val::Percent(100.0),
					width: Val::Percent(0.0),
					..default()
				},
				BackgroundColor(Color::srgb(0.3, 0.85, 1.0)),
				Meter::Star
			));
		});
		label(c, "", 22.0, Color::srgb(0.4, 0.9, 1.0), Face::Osd, s).insert(Hud::Hint);
		c.spawn(Node {
			height: px(10.0, s),
			..default()
		});
		label(c, "A S D F G / 1-5 / arrows", 17.0, DIM, Face::Osd, s);
		label(c, "SPACE strum   TAB star power", 17.0, DIM, Face::Osd, s);
		label(c, "ESC put the guitar down", 17.0, DIM, Face::Osd, s);
	});
}

/// A guard seen from behind, torch in hand, nodding along. `phase` offsets the bob.
fn silhouette(
	h: &mut ChildSpawnerCommands,
	x: f32,
	s: f32,
	phase: f32
) {
	let ink = Color::srgb(0.015, 0.012, 0.025);
	h.spawn((
		Node {
			position_type: PositionType::Absolute,
			left: px(x, s),
			top: px(60.0, s),
			width: px(70.0, s),
			height: px(150.0, s),
			..default()
		},
		Sil(phase)
	))
	.with_children(|f| {
		// Torch beam, pointing at the stage.
		abs_rect(f, [50.0, 20.0, 8.0, 40.0], Color::srgba(0.9, 0.85, 0.5, 0.18), s);
		abs_rect(f, [15.0, 18.0, 28.0, 28.0], ink, s).entry::<Node>().and_modify({ let r = BorderRadius::MAX; move |mut n| n.border_radius = r });
		// The cap.
		abs_rect(f, [11.0, 10.0, 36.0, 12.0], ink, s).entry::<Node>().and_modify({ let r = BorderRadius::top(px(8.0, s)); move |mut n| n.border_radius = r });
		abs_rect(f, [9.0, 44.0, 40.0, 70.0], ink, s).entry::<Node>().and_modify({ let r = BorderRadius::top(px(14.0, s)); move |mut n| n.border_radius = r });
		abs_rect(f, [49.0, 56.0, 7.0, 34.0], ink, s);
		// Eyes, because they should not be too comfortable to look at.
		abs_rect(f, [22.0, 27.0, 4.0, 4.0], Color::srgba(0.9, 0.9, 0.6, 0.55), s);
		abs_rect(f, [32.0, 27.0, 4.0, 4.0], Color::srgba(0.9, 0.9, 0.6, 0.55), s);
	});
}

fn star_shape(
	p: &mut ChildSpawnerCommands,
	i: usize,
	s: f32
) {
	p.spawn(Node {
		width: px(78.0, s),
		height: px(78.0, s),
		justify_content: JustifyContent::Center,
		align_items: AlignItems::Center,
		..default()
	})
	.with_children(|c| {
		for k in 0..2 {
			c.spawn((
				Node {
					position_type: PositionType::Absolute,
					width: px(46.0, s),
					height: px(46.0, s),
					..default()
				},
				Transform::from_rotation(Quat::from_rotation_z(k as f32 * PI / 4.0)),
				BackgroundColor(Color::srgb(0.16, 0.14, 0.2)),
				ResultStar(i)
			));
		}
	});
}

/// The silly caption under the stars.
pub fn caption(
	stars: u8,
	passed: bool
) -> &'static str {
	if !passed {
		return "The crowd has gone home. The crowd was one guard, and he is pretending to be asleep.";
	}
	match stars {
		5 => "FIVE STARS! A guard asks for an autograph. You say no. He cries into his torch.",
		4 => "Four stars. The guard nods along against his will.",
		3 => "Three stars. Respectable. The torch flickered in time.",
		2 => "Two stars. A clap from somewhere upstairs. Possibly a door.",
		_ => "One star. It was out of pity. Nobody has ever played worse in a hospital."
	}
}

fn result(
	p: &mut ChildSpawnerCommands,
	g: &Guitar
) {
	let s = g.scale;
	let Some(run) = &g.run else { return };
	let sc = &run.score;
	let def = SONGS[run.song];
	let stars = if run.passed { sc.stars() } else { 0 };
	p.spawn((
		Node {
			flex_direction: FlexDirection::Column,
			align_items: AlignItems::Center,
			width: px(700.0, s),
			padding: UiRect::all(px(24.0, s)),
			row_gap: px(10.0, s),
			border: UiRect::all(px(4.0, s)),
			..default()
		},
		BackgroundColor(Color::srgb(0.07, 0.045, 0.11)),
		BorderColor::all(if run.passed { GOLD } else { Color::srgb(0.8, 0.15, 0.18) })
	))
	.with_children(|c| {
		let (head, hue) = if run.passed {
			("SONG CLEARED!", GOLD)
		} else {
			("BOOED OFF STAGE", Color::srgb(0.95, 0.2, 0.22))
		};
		label(c, head, 76.0, hue, Face::Display, s);
		label(
			c,
			&format!("{}  ({})", def.title, def.difficulty),
			26.0,
			DIM,
			Face::Osd,
			s
		);
		c.spawn(Node {
			column_gap: px(8.0, s),
			..default()
		})
		.with_children(|row| {
			for i in 0..5 {
				star_shape(row, i, s);
			}
		});
		label(
			c,
			&if run.passed {
				format!("{stars} / 5 STARS")
			} else {
				"0 STARS".into()
			},
			34.0,
			WHITE,
			Face::Display,
			s
		);
		c.spawn(Node {
			width: px(600.0, s),
			justify_content: JustifyContent::Center,
			..default()
		})
		.with_children(|t| {
			label(t, caption(stars, run.passed), 25.0, WHITE, Face::Italic, s)
				.insert(TextLayout::justify(Justify::Center));
		});
		c.spawn(Node {
			height: px(6.0, s),
			..default()
		});
		let new_best = run.passed && sc.score >= g.best[run.song] && sc.score > 0;
		label(
			c,
			&format!("SCORE {}{}", sc.score, if new_best { "   NEW BEST!" } else { "" }),
			34.0,
			GOLD,
			Face::Osd,
			s
		);
		label(
			c,
			&format!("ACCURACY {:.0}%    BEST STREAK {}", sc.accuracy() * 100.0, sc.best),
			28.0,
			WHITE,
			Face::Osd,
			s
		);
		label(
			c,
			&format!(
				"PERFECT {}   GOOD {}   MISSED {}   WRONG KEYS {}",
				sc.perfect, sc.good, sc.miss, sc.overstrum
			),
			24.0,
			WHITE,
			Face::Osd,
			s
		);
		if let Some(e) = sc.mean_error() {
			let ms = e * 1000.0;
			let word = if ms.abs() < 8.0 {
				"dead on".to_string()
			} else if ms > 0.0 {
				format!("{:.0} ms late", ms)
			} else {
				format!("{:.0} ms early", -ms)
			};
			label(
				c,
				&format!("YOUR TIMING: {word}   (latency setting {:+} ms)", g.latency_ms),
				20.0,
				Color::srgb(0.5, 0.8, 0.9),
				Face::Osd,
				s
			);
		}
		c.spawn(Node {
			height: px(6.0, s),
			..default()
		});
		label(
			c,
			"ENTER  song list        ESC  put the guitar down",
			24.0,
			DIM,
			Face::Osd,
			s
		);
	});
}

// ---- per-frame --------------------------------------------------------------------

pub fn gems(
	g: Res<Guitar>,
	mut q: Query<(&Gem, &mut Node, &mut BackgroundColor, &mut BorderColor)>
) {
	let (Screen::Play, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	let s = g.scale;
	let speed = SONGS[run.song].speed;
	for (gem, mut n, mut bg, mut bd) in &mut q {
		let note = run.judge.notes[gem.note];
		let top = STRUM_Y - (note.t - run.now) * speed - GEM_H / 2.0;
		let state = run.judge.state[gem.note];
		let hidden = matches!(state, NoteState::Hit(_)) || top < -GEM_H || top > HW_H;
		n.display = if hidden { Display::None } else { Display::Flex };
		if hidden {
			continue;
		}
		n.top = px(top, s);
		if state == NoteState::Missed {
			bg.0 = Color::srgba(0.3, 0.3, 0.34, 0.6);
			bd.set_all(Color::srgba(0.5, 0.5, 0.55, 0.6));
		} else {
			bg.0 = LANE_COLOURS[gem.lane];
			bd.set_all(if run.score.star_on {
				Color::srgb(0.6, 1.0, 1.0)
			} else {
				Color::srgb(1.0, 1.0, 1.0)
			});
		}
	}
}

pub fn lines(
	g: Res<Guitar>,
	mut q: Query<(&BeatLine, &mut Node, &mut BackgroundColor)>
) {
	let (Screen::Play, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	let def = SONGS[run.song];
	let s = g.scale;
	let beat = def.beat_secs();
	let b0 = ((run.now - LEAD) / beat).floor() as i32 - 1;
	for (l, mut n, mut bg) in &mut q {
		let b = b0 + l.0 as i32;
		let t = LEAD + b as f32 * beat;
		let top = STRUM_Y - (t - run.now) * def.speed;
		let show = b >= 0 && (0.0..HW_H).contains(&top);
		n.display = if show { Display::Flex } else { Display::None };
		n.top = px(top, s);
		bg.0 = Color::srgba(1.0, 1.0, 1.0, if b % 4 == 0 { 0.22 } else { 0.08 });
	}
}

pub fn frets(
	g: Res<Guitar>,
	mut q: Query<(&Fret, &mut BackgroundColor, &mut BorderColor)>
) {
	let (Screen::Play, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	for (f, mut bg, mut bd) in &mut q {
		let flare = run.now - run.fret_hit[f.0] < 0.12;
		let held = run.held & (1 << f.0) != 0;
		let c = LANE_COLOURS[f.0];
		bg.0 = if flare {
			Color::WHITE
		} else if held {
			c
		} else {
			tint(c, 0.3)
		};
		bd.set_all(if held || flare { Color::WHITE } else { tint(c, 0.85) });
	}
}

pub fn sils(
	g: Res<Guitar>,
	mut q: Query<(&Sil, &mut Node)>
) {
	let (Screen::Play, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	let beat = SONGS[run.song].beat_secs();
	let hype = if run.score.star_on { 1.8 } else { 1.0 } * (0.5 + run.score.rock);
	for (sil, mut n) in &mut q {
		let bob = (PI * (run.now / beat + sil.0)).sin().abs() * 16.0 * hype;
		n.top = px(60.0 - bob, g.scale);
	}
}

pub fn shimmer(
	g: Res<Guitar>,
	mut q: Query<(&Shimmer, &mut BackgroundColor, Option<&mut BorderColor>)>
) {
	let (Screen::Play, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	let t = run.now;
	for (sh, mut bg, bd) in &mut q {
		match sh {
			Shimmer::Bg => {
				if run.score.star_on {
					let k = 0.5 + 0.5 * (t * 12.0).sin();
					bg.0 = Color::srgb(0.06 + 0.06 * k, 0.12 + 0.12 * k, 0.2 + 0.14 * k);
					if let Some(mut b) = bd {
						b.set_all(Color::srgb(0.3 + 0.6 * k, 0.9, 1.0));
					}
				} else {
					bg.0 = Color::srgb(0.05, 0.04, 0.09);
					if let Some(mut b) = bd {
						b.set_all(Color::srgb(0.35, 0.3, 0.45));
					}
				}
			}
			Shimmer::Lane(lane) => {
				let base = if lane % 2 == 0 { 0.06 } else { 0.09 };
				if run.score.star_on {
					let wave = ((t * 7.0 - *lane as f32 * 0.9).sin() * 0.5 + 0.5).powi(2);
					bg.0 = Color::srgba(0.1 + 0.2 * wave, 0.25 + 0.4 * wave, 0.35 + 0.45 * wave, 0.72);
				} else {
					bg.0 = Color::srgba(base, base - 0.01, base * 2.0, 0.72);
				}
			}
		}
	}
}

pub fn meters(
	g: Res<Guitar>,
	mut q: Query<(&Meter, &mut Node, &mut BackgroundColor)>
) {
	let (Screen::Play, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	for (m, mut n, mut bg) in &mut q {
		match m {
			Meter::Rock => {
				n.height = Val::Percent(run.score.rock * 100.0);
				bg.0 = if run.score.rock < 0.25 {
					Color::srgb(0.9, 0.12, 0.12)
				} else if run.score.rock < 0.55 {
					Color::srgb(0.95, 0.8, 0.1)
				} else {
					Color::srgb(0.2, 0.85, 0.3)
				};
			}
			Meter::Star => {
				n.width = Val::Percent(run.score.star * 100.0);
				bg.0 = if run.score.star_on {
					Color::srgb(0.7, 1.0, 1.0)
				} else if run.score.star >= STAR_MIN {
					Color::srgb(0.3, 0.85, 1.0)
				} else {
					Color::srgb(0.2, 0.45, 0.6)
				};
			}
		}
	}
}

fn crowd_line(rock: f32) -> &'static str {
	match rock {
		r if r > 0.85 => "The crowd is losing its mind. A guard is crying.",
		r if r > 0.6 => "The crowd is into it. Someone upstairs is stomping.",
		r if r > 0.35 => "The crowd is waiting. It is mostly a mop.",
		r if r > 0.15 => "The crowd is restless. Faint boos from the vents.",
		_ => "Boos. Real boos. One of them has a torch."
	}
}

pub fn hud(
	g: Res<Guitar>,
	mut q: Query<(&Hud, &mut Text, &mut TextColor)>
) {
	let (Screen::Play, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	let sc = &run.score;
	let resolved = sc.perfect + sc.good + sc.miss;
	let acc = if resolved == 0 {
		100.0
	} else {
		(sc.perfect + sc.good) as f32 / resolved as f32 * 100.0
	};
	for (h, mut t, mut c) in &mut q {
		match h {
			Hud::Score => t.0 = sc.score.to_string(),
			Hud::Mult => {
				let m = multiplier(sc.streak) * if sc.star_on { 2 } else { 1 };
				t.0 = format!("x{m}");
				c.0 = match m {
					1 => WHITE,
					2 => Color::srgb(0.6, 0.9, 1.0),
					3 => Color::srgb(1.0, 0.85, 0.3),
					_ => Color::srgb(1.0, 0.45, 0.2)
				};
			}
			Hud::Streak => t.0 = format!("STREAK {}", sc.streak),
			Hud::Accuracy => t.0 = format!("ACCURACY {acc:.0}%"),
			Hud::Crowd => t.0 = crowd_line(sc.rock).to_string(),
			Hud::Hint => {
				t.0 = if sc.star_on {
					"STAR POWER!".into()
				} else if sc.star >= STAR_MIN {
					"PRESS TAB!".into()
				} else {
					String::new()
				};
			}
			Hud::Flash => {
				let Some((f, at)) = run.flash else {
					t.0.clear();
					continue;
				};
				let age = run.now - at;
				let (text, col) = match f {
					Flash::Perfect => ("PERFECT!", GOLD),
					Flash::Good => ("GOOD", Color::srgb(0.5, 1.0, 0.6)),
					Flash::Miss => ("MISS", Color::srgb(1.0, 0.25, 0.25)),
					Flash::Ouch => ("WRONG KEY", Color::srgb(1.0, 0.45, 0.3)),
					Flash::Star => ("STAR POWER!", Color::srgb(0.5, 1.0, 1.0)),
					Flash::Fail => ("BOOED OFF!", Color::srgb(1.0, 0.2, 0.2))
				};
				if age > 0.7 {
					t.0.clear();
				} else {
					t.0 = text.into();
					c.0 = col.with_alpha((1.0 - age / 0.7).clamp(0.0, 1.0));
				}
			}
		}
	}
}

pub fn stars(
	g: Res<Guitar>,
	mut q: Query<(&ResultStar, &mut BackgroundColor)>
) {
	let (Screen::Result, Some(run)) = (g.screen, &g.run) else {
		return;
	};
	let n = if run.passed { run.score.stars() as usize } else { 0 };
	for (st, mut bg) in &mut q {
		let on = st.0 < n && g.age > 0.4 + 0.3 * st.0 as f32;
		bg.0 = if on { GOLD } else { Color::srgb(0.16, 0.14, 0.2) };
	}
}
