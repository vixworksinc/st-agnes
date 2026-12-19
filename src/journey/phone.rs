//! What's on the screen in front of it all: the map in the corner with the next turn over it,
//! and the phone (T): the company's messages, and the same map bigger.

use bevy::prelude::*;

use super::{
	gps::{self, View},
	roads::Turn,
	scene::DashScreen,
	Journey, Stage
};
use crate::{hud::Face, Controls};

const CORNER: (usize, usize) = (330, 220);
const DASH: (usize, usize) = (520, 240);
const PAGE: (usize, usize) = (300, 400);

/// What the phone's showing.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Up {
	#[default]
	Away,
	Texts,
	Map
}

#[derive(Resource, Default)]
pub struct Phone {
	pub up:    Up,
	/// How many of the messages have come.
	pub got:   usize,
	/// Since the last one came.
	since:     f32,
	stage:     Option<Stage>,
	t:         f32,
	/// One came: the sound's to be made.
	pub ping:  bool,
	/// It comes up by itself for a new message, and goes away again.
	shown_for: f32
}

/// A message: which part of the story, after how long (or how far along), and what it says.
enum When {
	After(f32),
	Along(f32)
}

struct Text_ {
	stage: Stage,
	when:  When,
	says:  &'static str
}

const fn after(
	stage: Stage,
	t: f32,
	says: &'static str
) -> Text_ {
	Text_ { stage, when: When::After(t), says }
}

const fn along(
	stage: Stage,
	s: f32,
	says: &'static str
) -> Text_ {
	Text_ { stage, when: When::Along(s), says }
}

const TEXTS: &[Text_] = &[
	after(Stage::DriveStore, 3.0, "This is Halden & Pryce Recoveries. You answered the ad. Glad you made it."),
	after(Stage::DriveStore, 11.0, "Three buildings. A mall, a school, a hospital. All shut, all coming down by spring. Somebody left things behind in each one."),
	after(Stage::DriveStore, 21.0, "It's dirt. Mayor Whitlock, Councilman Tandy, Senator Ashby. They'd pay to see it burn. Our client would rather read it."),
	after(Stage::DriveStore, 32.0, "Stop at Hollis Hardware first, exit 41. Gloves, masks, torches. It's on our account. Follow the blue line."),
	along(Stage::DriveStore, 1000.0, "And keep to the limit. Tonight's not the night to get pulled over."),
	after(Stage::Store, 2.0, "Get what's on the list and get back in the van. From here on, nothing with your fingers on it."),
	after(Stage::DriveMall, 4.0, "Next: Wintergrove Mall. Eight security tapes. Whitlock shut the place in '99, then kept coming back at night with the contractor."),
	along(Stage::DriveMall, 700.0, "They took the signs down and tore up the exit. Watch for a gap in the rail on your right, then a dirt track. Stay on it, it's all trees down there."),
	along(Stage::DriveMall, 1150.0, "There's a private guard firm still paid to walk it. Ask yourself who by."),
	after(Stage::Mall, 2.0, "Once you're inside you're inside. The doors stay shut till all eight tapes are in the bag."),
	after(Stage::DriveSchool, 4.0, "Tapes are good. Very good. Holloway High now. It's a longer drive, back on 84."),
	along(Stage::DriveSchool, 1250.0, "Tandy ran the school board. Parents wrote to him for a year about what their kids were seeing. Eight of those pages never got filed."),
	along(Stage::DriveSchool, 2500.0, "The janitor who kept them said don't look at it for long. He didn't say what."),
	after(Stage::School, 2.0, "Same again. All eight pages, or the doors don't open."),
	after(Stage::DriveHospital, 4.0, "Last one. St. Agnes General. The Ashby family owned it. The patients were the product."),
	along(Stage::DriveHospital, 900.0, "Photograph every file. Leave the originals where they are."),
	along(Stage::DriveHospital, 2050.0, "You've done well. We'll have someone there to meet you when you come out."),
	after(Stage::Hospital, 2.0, "All the files. Then come out the front.")
];

#[derive(Component)]
pub struct Corner;
#[derive(Component)]
pub struct CornerMap;
#[derive(Component)]
pub struct Case;
#[derive(Component)]
pub struct Page(Up);
#[derive(Component)]
pub struct Bubbles;
#[derive(Component)]
pub struct PhoneMap;
/// A word on it that changes.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Word {
	Far,
	Onto,
	Place,
	Left,
	Speed,
	Limit,
	Clock,
	Note
}
#[derive(Component)]
pub struct Arrow;
#[derive(Component)]
pub struct Black;

#[derive(Resource)]
pub struct Pictures {
	corner: Handle<Image>,
	dash:   Handle<Image>,
	page:   Handle<Image>,
	arrow:  Handle<Image>
}

fn f(px: f32) -> TextFont {
	TextFont { font_size: FontSize::Px(px), ..default() }
}

const INK: Color = Color::srgb(0.10, 0.12, 0.16);
const BLUE: Color = Color::srgb(0.13, 0.42, 0.98);

pub fn setup(
	mut commands: Commands,
	mut images: ResMut<Assets<Image>>,
	mut phone: ResMut<Phone>
) {
	let p = Pictures {
		corner: gps::blank(&mut images, CORNER.0, CORNER.1),
		dash:   gps::blank(&mut images, DASH.0, DASH.1),
		page:   gps::blank(&mut images, PAGE.0, PAGE.1),
		arrow:  gps::blank(&mut images, 48, 48)
	};
	phone.up = Up::Away;
	let pale = TextColor(Color::srgb(0.96, 0.97, 0.98));
	// ---- the corner
	commands
		.spawn((
			Corner,
			Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(3.2),
				bottom: Val::Percent(4.5),
				width: Val::Px(CORNER.0 as f32),
				flex_direction: FlexDirection::Column,
				..default()
			},
			Visibility::Hidden
		))
		.with_children(|c| {
			// What to do next.
			c.spawn((
				Node {
					width: Val::Percent(100.0),
					height: Val::Px(58.0),
					align_items: AlignItems::Center,
					column_gap: Val::Px(12.0),
					padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
					border_radius: BorderRadius::top(Val::Px(12.0)),
					..default()
				},
				BackgroundColor(Color::srgba(0.09, 0.36, 0.90, 0.95))
			))
			.with_children(|b| {
				b.spawn((Arrow, ImageNode::new(p.arrow.clone()), Node { width: Val::Px(42.0), height: Val::Px(42.0), ..default() }));
				b.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
					t.spawn((Word::Far, Text::new(""), f(24.0), Face::Semibold, pale));
					t.spawn((Word::Onto, Text::new(""), f(15.0), Face::Regular, pale));
				});
			});
			c.spawn((CornerMap, ImageNode::new(p.corner.clone()), Node { width: Val::Px(CORNER.0 as f32), height: Val::Px(CORNER.1 as f32), ..default() }));
			c.spawn((
				Node {
					width: Val::Percent(100.0),
					height: Val::Px(34.0),
					align_items: AlignItems::Center,
					justify_content: JustifyContent::SpaceBetween,
					padding: UiRect::axes(Val::Px(12.0), Val::Px(0.0)),
					border_radius: BorderRadius::bottom(Val::Px(12.0)),
					..default()
				},
				BackgroundColor(Color::srgba(0.03, 0.04, 0.05, 0.92))
			))
			.with_children(|b| {
				b.spawn((Word::Place, Text::new(""), f(15.0), Face::Semibold, pale));
				b.spawn((Word::Left, Text::new(""), f(15.0), Face::Regular, TextColor(Color::srgb(0.62, 0.80, 1.0))));
				b.spawn((Word::Speed, Text::new(""), f(17.0), Face::Semibold, pale));
			});
		});
	// ---- the phone
	commands
		.spawn((
			Case,
			Node {
				position_type: PositionType::Absolute,
				right: Val::Percent(5.5),
				bottom: Val::Px(-700.0),
				width: Val::Px(320.0),
				height: Val::Px(610.0),
				border: UiRect::all(Val::Px(9.0)),
				border_radius: BorderRadius::all(Val::Px(44.0)),
				flex_direction: FlexDirection::Column,
				overflow: Overflow::clip(),
				..default()
			},
			BorderColor::all(Color::srgb(0.93, 0.94, 0.95)),
			BackgroundColor(Color::srgb(0.97, 0.975, 0.985)),
			GlobalZIndex(20)
		))
		.with_children(|c| {
			c.spawn(Node {
				width: Val::Percent(100.0),
				height: Val::Px(34.0),
				align_items: AlignItems::Center,
				justify_content: JustifyContent::SpaceBetween,
				padding: UiRect::axes(Val::Px(22.0), Val::Px(0.0)),
				..default()
			})
			.with_children(|b| {
				b.spawn((Word::Clock, Text::new("6:42"), f(14.0), Face::Semibold, TextColor(INK)));
				b.spawn((Node { width: Val::Px(78.0), height: Val::Px(20.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::BLACK)));
				b.spawn((Text::new("5G  81%"), f(13.0), Face::Semibold, TextColor(INK)));
			});
			// Messages.
			c.spawn((Page(Up::Texts), Node { width: Val::Percent(100.0), flex_grow: 1.0, flex_direction: FlexDirection::Column, ..default() })).with_children(|pg| {
				pg.spawn((
					Node {
						width: Val::Percent(100.0),
						height: Val::Px(62.0),
						flex_direction: FlexDirection::Column,
						align_items: AlignItems::Center,
						justify_content: JustifyContent::Center,
						border: UiRect::bottom(Val::Px(1.0)),
						..default()
					},
					BorderColor::all(Color::srgb(0.84, 0.85, 0.88))
				))
				.with_children(|h| {
					h.spawn((Text::new("Halden & Pryce"), f(18.0), Face::Semibold, TextColor(INK)));
					h.spawn((Text::new("Recoveries"), f(13.0), Face::Regular, TextColor(Color::srgb(0.45, 0.48, 0.54))));
				});
				pg.spawn((
					Bubbles,
					Node {
						width: Val::Percent(100.0),
						flex_grow: 1.0,
						flex_basis: Val::Px(0.0),
						flex_direction: FlexDirection::Column,
						justify_content: JustifyContent::FlexEnd,
						row_gap: Val::Px(8.0),
						padding: UiRect::all(Val::Px(14.0)),
						overflow: Overflow::clip(),
						..default()
					}
				));
				pg.spawn((
					Node {
						margin: UiRect::all(Val::Px(12.0)),
						height: Val::Px(34.0),
						padding: UiRect::axes(Val::Px(14.0), Val::Px(0.0)),
						align_items: AlignItems::Center,
						border: UiRect::all(Val::Px(1.0)),
						border_radius: BorderRadius::MAX,
						..default()
					},
					BorderColor::all(Color::srgb(0.80, 0.82, 0.85))
				))
				.with_child((Text::new("This number doesn't take replies"), f(13.0), Face::Regular, TextColor(Color::srgb(0.60, 0.62, 0.67))));
			});
			// The map.
			c.spawn((Page(Up::Map), Node { width: Val::Percent(100.0), flex_grow: 1.0, flex_direction: FlexDirection::Column, display: Display::None, ..default() })).with_children(|pg| {
				pg.spawn((
					Node {
						margin: UiRect::all(Val::Px(8.0)),
						height: Val::Px(66.0),
						align_items: AlignItems::Center,
						column_gap: Val::Px(12.0),
						padding: UiRect::axes(Val::Px(14.0), Val::Px(0.0)),
						border_radius: BorderRadius::all(Val::Px(16.0)),
						..default()
					},
					BackgroundColor(BLUE)
				))
				.with_children(|b| {
					b.spawn((Arrow, ImageNode::new(p.arrow.clone()), Node { width: Val::Px(40.0), height: Val::Px(40.0), ..default() }));
					b.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
						t.spawn((Word::Far, Text::new(""), f(23.0), Face::Semibold, TextColor(Color::WHITE)));
						t.spawn((Word::Onto, Text::new(""), f(14.0), Face::Regular, TextColor(Color::WHITE)));
					});
				});
				pg.spawn((PhoneMap, ImageNode::new(p.page.clone()), Node { width: Val::Percent(100.0), flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() }));
				pg.spawn((
					Node { width: Val::Percent(100.0), height: Val::Px(84.0), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, padding: UiRect::axes(Val::Px(20.0), Val::Px(0.0)), row_gap: Val::Px(3.0), ..default() },
					BackgroundColor(Color::WHITE)
				))
				.with_children(|b| {
					b.spawn((Word::Place, Text::new(""), f(20.0), Face::Semibold, TextColor(INK)));
					b.spawn((Word::Left, Text::new(""), f(15.0), Face::Regular, TextColor(BLUE)));
				});
			});
		});
	// ---- black, for when you've crashed
	commands.spawn((
		Black,
		Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
		BackgroundColor(Color::NONE),
		GlobalZIndex(40),
		Visibility::Hidden
	))
	.with_child((Word::Note, Text::new(""), f(64.0), Face::Display, TextColor(Color::srgb(0.86, 0.14, 0.10))));
	commands.insert_resource(p);
}

/// The messages come in when they're due, and T turns the phone over.
pub fn messages(
	mut commands: Commands,
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	title: Res<crate::title::Title>,
	j: Res<Journey>,
	mut p: ResMut<Phone>,
	list: Query<(Entity, Option<&Children>), With<Bubbles>>,
	mut case: Query<&mut Node, (With<Case>, Without<Page>)>,
	mut pages: Query<(&Page, &mut Node), Without<Case>>,
	mut bubbles: Query<&mut Node, (With<Bubbles>, Without<Case>, Without<Page>)>
) {
	let dt = time.delta_secs().min(0.1);
	if title.on {
		return;
	}
	if p.stage != Some(j.stage) {
		p.stage = Some(j.stage);
		p.t = 0.0;
		// (Anything from before that never came has come by now.)
		p.got = p.got.max(TEXTS.iter().filter(|t| t.stage < j.stage).count());
	}
	p.t += dt;
	p.since += dt;
	if let Some(t) = TEXTS.get(p.got) {
		let due = t.stage == j.stage
			&& p.since > 6.0
			&& match t.when {
				When::After(s) => p.t > s,
				When::Along(s) => j.s > s
			};
		if due {
			p.got += 1;
			p.since = 0.0;
			p.ping = true;
			if p.up == Up::Away {
				p.shown_for = 5.5;
				p.up = Up::Texts;
			} else if p.shown_for > 0.0 {
				p.shown_for = 5.5;
			}
		}
	}
	if p.shown_for > 0.0 {
		p.shown_for -= dt;
		if p.shown_for <= 0.0 && p.up == Up::Texts {
			p.up = Up::Away;
		}
	}
	if controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyT) {
		let driving = j.leg().is_some();
		p.up = match p.up {
			Up::Away => Up::Texts,
			// (Brought up by a message: T keeps it, then puts it away like any other.)
			Up::Texts if p.shown_for > 0.0 => Up::Away,
			Up::Texts if driving => Up::Map,
			_ => Up::Away
		};
		p.shown_for = 0.0;
	}
	// (And what's under the edge isn't where the latest goes.)
	let low = Val::Px(if p.shown_for > 0.0 { 120.0 } else { 14.0 });
	for mut n in &mut bubbles {
		if n.padding.bottom != low {
			n.padding.bottom = low;
		}
	}
	for mut n in &mut case {
		// (By itself it only looks over the edge, with the latest on it.)
		let to = if p.up == Up::Away { -700.0 } else if p.shown_for > 0.0 { -150.0 } else { 24.0 };
		if let Val::Px(now) = n.bottom {
			let next = now + (to - now) * (dt * 9.0).min(1.0);
			if (next - now).abs() > 0.05 {
				n.bottom = Val::Px(next);
			}
		}
	}
	if p.up != Up::Away {
		for (pg, mut n) in &mut pages {
			let d = if pg.0 == p.up { Display::Flex } else { Display::None };
			if n.display != d {
				n.display = d;
			}
		}
	}
	// The bubbles, whenever there's another (the last few: the rest have gone up off the top).
	let Ok((e, kids)) = list.single() else { return };
	let from = p.got.saturating_sub(if p.shown_for > 0.0 { 2 } else { 5 });
	if kids.map_or(0, |k| k.len()) != p.got - from || p.ping {
		commands.entity(e).despawn_related::<Children>();
		commands.entity(e).with_children(|c| {
			for t in &TEXTS[from..p.got] {
				c.spawn((
					Node { max_width: Val::Percent(88.0), padding: UiRect::axes(Val::Px(13.0), Val::Px(9.0)), border_radius: BorderRadius::all(Val::Px(17.0)), flex_shrink: 0.0, align_self: AlignSelf::FlexStart, ..default() },
					BackgroundColor(Color::srgb(0.895, 0.905, 0.925))
				))
				.with_child((Text::new(t.says), f(14.5), Face::Regular, TextColor(INK)));
			}
		});
	}
}

/// The maps, drawn afresh, and the words round them.
#[allow(clippy::too_many_arguments)]
pub fn maps(
	time: Res<Time>,
	j: Res<Journey>,
	p: Res<Phone>,
	title: Res<crate::title::Title>,
	pics: Option<Res<Pictures>>,
	mut images: ResMut<Assets<Image>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	dash: Query<&MeshMaterial3d<StandardMaterial>, With<DashScreen>>,
	mut corner: Query<&mut Visibility, (With<Corner>, Without<Black>)>,
	mut black: Query<(&mut Visibility, &mut BackgroundColor), With<Black>>,
	mut words: Query<(&Word, &mut Text)>,
	mut st: Local<(u32, Option<Turn>)>
) {
	let Some(pics) = pics else { return };
	let driving = !title.on && j.aboard && j.leg().is_some();
	for mut v in &mut corner {
		v.set_if_neq(if driving { Visibility::Inherited } else { Visibility::Hidden });
	}
	for (mut v, mut c) in &mut black {
		let a = j.crash.filter(|_| !title.on).map_or(0.0, |(t, _)| ((t - 0.25) / 0.35).clamp(0.0, 1.0));
		v.set_if_neq(if a > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
		c.0 = Color::srgba(0.0, 0.0, 0.0, a);
	}
	if !driving {
		return;
	}
	st.0 += 1;
	let t = time.elapsed_secs();
	let leg = j.leg().unwrap();
	// Further out the faster you go.
	let fast = (j.van.u.abs() / 30.0).clamp(0.0, 1.0);
	if st.0 % 2 == 0 {
		let v = View { w: CORNER.0, h: CORNER.1, zoom: 1.05 - 0.42 * fast, tilt: 0.0034 - 0.0008 * fast, foot: 0.76 };
		let mut c = gps::paint(&v, &gps::NIGHT, &j, t);
		// Fades away at the far edge.
		for y in 0..26 {
			for x in 0..CORNER.0 {
				let k = (y as f32 / 26.0).powf(0.8);
				let p = &mut c.px[y * CORNER.0 + x];
				p[3] *= 0.55 + 0.45 * k;
			}
		}
		gps::show(&mut images, &pics.corner, c.bytes());
	} else if st.0 % 4 == 1 {
		let v = View { w: DASH.0, h: DASH.1, zoom: 1.5 - 0.6 * fast, tilt: 0.0034 - 0.0008 * fast, foot: 0.74 };
		gps::show(&mut images, &pics.dash, gps::paint(&v, &gps::DAY, &j, t).bytes());
		// (Dimmed for the dark.)
		for h in &dash {
			if let Some(mut m) = mats.get_mut(&h.0) {
				let k = 0.16 + 0.34 * j.day();
				m.base_color = Color::BLACK;
				m.emissive = LinearRgba::rgb(k, k, k);
				m.emissive_texture = Some(pics.dash.clone());
			}
		}
	} else if p.up == Up::Map {
		let v = View { w: PAGE.0, h: PAGE.1, zoom: 1.15 - 0.45 * fast, tilt: 0.0022, foot: 0.72 };
		gps::show(&mut images, &pics.page, gps::paint(&v, &gps::DAY, &j, t).bytes());
	}
	let Some((d, turn, onto)) = gps::next_turn(&j) else { return };
	if st.1 != Some(turn) {
		st.1 = Some(turn);
		gps::show(&mut images, &pics.arrow, gps::sign(turn, 48));
	}
	if st.0 % 8 != 0 {
		return;
	}
	let left = leg.len() - j.s;
	let mins = (left / 17.0 / 60.0).ceil().max(1.0);
	for (w, mut tx) in &mut words {
		let s = match w {
			Word::Far => {
				if turn == Turn::Arrive && d < 12.0 {
					"Pull up here".into()
				} else {
					gps::far(d)
				}
			}
			Word::Onto => match turn {
				Turn::Left => format!("Turn left onto {onto}"),
				Turn::Right => format!("Turn right, {onto}"),
				Turn::KeepRight => format!("Keep right, {onto}"),
				Turn::Merge => format!("Merge onto {onto}"),
				Turn::Arrive => gps::place(j.stage).into()
			},
			Word::Place => gps::place(j.stage).into(),
			Word::Left => format!("{mins:.0} min  {}", gps::far(left)),
			Word::Speed => format!("{:.0} mph", j.van.speed() * 2.237),
			Word::Limit => format!("{:.0}", leg.limit_at(j.s) * 2.237),
			Word::Clock => {
				let m = 402.0 + j.t / 60.0 * 3.0 + [0.0, 14.0, 24.0, 40.0, 190.0, 205.0, 330.0, 345.0][j.stage as usize];
				format!("{}:{:02}", (m / 60.0) as u32 % 12, m as u32 % 60)
			}
			Word::Note => j.crash.map_or(String::new(), |c| c.1.into())
		};
		if tx.0 != s {
			tx.0 = s;
		}
	}
}
