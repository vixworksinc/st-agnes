//! The camcorder look. The game is the tape: grain, scanlines, a rolling tracking
//! band, head-switching noise at the bottom, a little colour fringing, and the
//! viewfinder's own display (REC, the counter, battery, date and time). It
//! interferes when the guard is onto you.
//!
//! Also: being tackled (the camera hits the floor) and the end of the tape (the
//! win and lose screens).

use bevy::prelude::*;

use crate::{
	film::Vhs,
	hud::Face,
	player::{Player, WorldCamera},
	settings::Settings,
	story::{Detection, Outcome, Story, DETECT_LIMIT},
	world::MapChoice
};

pub struct FootagePlugin;

/// The tackle camera (spectating runs after it).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TackleCam;

impl Plugin for FootagePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Glitch>()
			.add_systems(Startup, setup)
			.add_systems(
				Update,
				(drive_vhs, osd, end_screen).run_if(crate::world::haunted)
			)
			.add_systems(
				Update,
				ambush_test.run_if(|| std::env::args().any(|a| a == "--ambush-test"))
			)
			.add_systems(
				Update,
				tackle_test.run_if(|| std::env::args().any(|a| a == "--tackle-test"))
			)
			.add_systems(
				PostUpdate,
				tackle_cam
					.in_set(TackleCam)
					.before(TransformSystems::Propagate)
					.run_if(crate::world::haunted)
			);
	}
}

/// Seconds from losing the struggle to the end card: long enough to see it all.
pub const CARD: f32 = 5.4;

/// Interference: bumps up on a hit, dies away.
#[derive(Resource, Default)]
pub struct Glitch(pub f32);

#[derive(Component)]
struct Osd;
#[derive(Component)]
struct RecDot;
#[derive(Component)]
struct Counter;
#[derive(Component)]
struct Clock;

#[derive(Component)]
struct EndRoot;
/// One layer of the title: 0 red, 1 cyan, 2 white.
#[derive(Component)]
struct EndTitle(u8);
#[derive(Component)]
struct EndLine(u8);

const RED: Color = Color::srgb(0.95, 0.16, 0.12);
const OSD: Color = Color::srgba(0.94, 0.94, 0.9, 0.88);

fn setup(
	mut commands: Commands,
	map: Res<MapChoice>
) {
	if !map.haunted() {
		return;
	}
	spawn_viewfinder(&mut commands);

	spawn_end_card(&mut commands);
}

/// The viewfinder display: corner brackets, REC, the tape counter, the date.
fn spawn_viewfinder(commands: &mut Commands) {
	let text = |s: &str, size: f32| {
		(
			Text::new(s),
			TextFont {
				font_size: FontSize::Px(size * 1.35),
				..default()
			},
			Face::Osd,
			TextColor(OSD)
		)
	};
	// The viewfinder display.
	commands
		.spawn((
			Osd,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				..default()
			},
			GlobalZIndex(11),
			Pickable::IGNORE
		))
		.with_children(|p| {
			// Corner brackets.
			for (l, t) in [(true, true), (false, true), (true, false), (false, false)] {
				let mut n = Node {
					position_type: PositionType::Absolute,
					width: Val::Px(46.0),
					height: Val::Px(30.0),
					..default()
				};
				let edge = Val::Percent(3.2);
				if l {
					n.left = edge
				} else {
					n.right = edge
				}
				if t {
					n.top = Val::Percent(4.5)
				} else {
					n.bottom = Val::Percent(4.5)
				}
				n.border = UiRect {
					left:   Val::Px(if l { 2.0 } else { 0.0 }),
					right:  Val::Px(if l { 0.0 } else { 2.0 }),
					top:    Val::Px(if t { 2.0 } else { 0.0 }),
					bottom: Val::Px(if t { 0.0 } else { 2.0 })
				};
				p.spawn((n, BorderColor::all(Color::srgba(0.94, 0.94, 0.9, 0.55))));
			}
			// REC and the tape counter, top right.
			p.spawn(Node {
				position_type: PositionType::Absolute,
				right: Val::Percent(5.2),
				top: Val::Percent(7.0),
				flex_direction: FlexDirection::Column,
				align_items: AlignItems::FlexEnd,
				row_gap: Val::Px(2.0),
				..default()
			})
			.with_children(|c| {
				c.spawn(Node {
					column_gap: Val::Px(8.0),
					align_items: AlignItems::Center,
					..default()
				})
				.with_children(|r| {
					r.spawn((
						RecDot,
						Node {
							border_radius: BorderRadius::MAX,
							width: Val::Px(12.0),
							height: Val::Px(12.0),
							..default()
						},
						BackgroundColor(RED)
					));
					r.spawn(text("REC", 22.0));
				});
				c.spawn((Counter, text("0:00:00", 17.0)));
				c.spawn(text("SP  [|||| ]", 14.0));
				// Date and time, a little gap under the counter, in the same column
				// so it lines up at any resolution.
				c.spawn((
					Clock,
					text("AM 2:13:00", 19.0),
					Node {
						margin: UiRect::top(Val::Px(12.0)),
						..default()
					}
				));
				c.spawn(text("DEC.16.1999", 17.0));
			});
		});
}

/// The end of the tape: the card's lines, empty until `end_screen` types them.
fn spawn_end_card(commands: &mut Commands) {
	commands
		.spawn((
			EndRoot,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::Center,
				padding: UiRect::left(Val::Percent(10.0)),
				row_gap: Val::Px(6.0),
				..default()
			},
			BackgroundColor(Color::NONE),
			Visibility::Hidden,
			GlobalZIndex(13),
			Pickable::IGNORE
		))
		.with_children(|p| {
			p.spawn((
				EndLine(0),
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(18.0),
					..default()
				},
				Face::Regular,
				TextColor(Color::NONE)
			));
			// The title: red and cyan copies under the white, split apart and jittering.
			p.spawn(Node {
				margin: UiRect::vertical(Val::Px(6.0)),
				..default()
			})
			.with_children(|t| {
				for layer in 0..3u8 {
					let mut n = Node::default();
					if layer < 2 {
						n.position_type = PositionType::Absolute;
					}
					t.spawn((
						EndTitle(layer),
						Text::new(""),
						TextFont {
							font_size: FontSize::Px(120.0),
							..default()
						},
						Face::Display,
						TextColor(Color::NONE),
						n
					));
				}
			});
			p.spawn((
				EndLine(1),
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(22.0),
					..default()
				},
				Face::Regular,
				TextColor(Color::NONE),
				Node {
					max_width: Val::Px(760.0),
					..default()
				}
			));
			p.spawn((
				EndLine(2),
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(18.0),
					..default()
				},
				Face::Regular,
				TextColor(Color::NONE),
				Node {
					margin: UiRect::top(Val::Px(22.0)),
					..default()
				}
			));
			p.spawn((
				EndLine(3),
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(18.0),
					..default()
				},
				Face::Regular,
				TextColor(Color::NONE),
				Node {
					margin: UiRect::top(Val::Px(30.0)),
					..default()
				}
			));
		});
}

fn enabled(settings: &Settings) -> bool {
	settings.footage && !std::env::args().any(|a| a == "--clean")
}

/// How hard the tape is on: more when he's onto you, a burst when you hit the floor.
fn drive_vhs(
	time: Res<Time>,
	settings: Res<Settings>,
	story: Res<Story>,
	detection: Res<Detection>,
	mut glitch: ResMut<Glitch>,
	mut vhs: ResMut<Vhs>
) {
	let dt = time.delta_secs();
	glitch.0 = (glitch.0 - dt * 2.2).max(0.0);
	let tension = if story.outcome == Outcome::Playing {
		(detection.seconds / DETECT_LIMIT).powi(2) * 0.1
	} else {
		0.0
	};
	// The tape ending: static fills the screen as the end card comes up.
	let ending = if story.outcome != Outcome::Playing {
		let start = if story.tackled { CARD - 0.15 } else { 0.1 };
		let e = story.ended - start;
		if (0.0..0.5).contains(&e) {
			1.0 - e / 0.5
		} else {
			0.0
		}
	} else {
		0.0
	};
	let clean = std::env::args().any(|a| a == "--clean");
	vhs.strength = if enabled(&settings) {
		settings.vhs_intensity
	} else {
		0.0
	};
	vhs.glitch = if clean {
		0.0
	} else {
		(glitch.0 + tension + ending).min(1.0)
	};
}

/// The viewfinder display: REC blinks, the counter runs, the clock ticks.
#[allow(clippy::type_complexity)]
fn osd(
	time: Res<Time>,
	settings: Res<Settings>,
	story: Res<Story>,
	controls: Res<crate::Controls>,
	mut run: Local<f32>,
	mut root: Query<&mut Visibility, With<Osd>>,
	mut dot: Query<&mut BackgroundColor, With<RecDot>>,
	mut counter: Query<&mut Text, (With<Counter>, Without<Clock>)>,
	mut clock: Query<&mut Text, (With<Clock>, Without<Counter>)>
) {
	if story.outcome == Outcome::Playing && story.intro_t < 0.1 {
		*run = 0.0;
	}
	if story.outcome == Outcome::Playing {
		*run += time.delta_secs();
	}
	let show = enabled(&settings)
		&& story.outcome == Outcome::Playing
		&& (controls.locked || std::env::args().any(|a| a == "--shots" || a == "--tackle-test"));
	for mut v in &mut root {
		*v = if show {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
	let blink = (time.elapsed_secs() * 1.1).fract() < 0.55;
	for mut c in &mut dot {
		c.0 = RED.with_alpha(if blink { 1.0 } else { 0.0 });
	}
	let s = *run as u32;
	for mut t in &mut counter {
		let v = format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60);
		if t.0 != v {
			t.0 = v;
		}
	}
	let c = 2 * 3600 + 13 * 60 + s;
	for mut t in &mut clock {
		let v = format!("AM {}:{:02}:{:02}", c / 3600, (c / 60) % 60, c % 60);
		if t.0 != v {
			t.0 = v;
		}
	}
}

/// The little light your dropped phone gives off.
#[derive(Component)]
struct Fallen;

/// Where the phone lands: off to the side of the two of them, as far back as the room
/// allows (at most a few metres), and what it's left pointing at.
fn landing(
	victim: Vec3,
	guard: Vec3,
	boxes: &[crate::world::Aabb]
) -> Transform {
	let to = Vec3::new(guard.x - victim.x, 0.0, guard.z - victim.z).normalize_or(Vec3::X);
	let scene = victim + to * 0.45;
	let from = scene + Vec3::Y * 0.5;
	const FAR: f32 = 2.9;
	let (mut best, mut score) = ((to.cross(Vec3::Y), 1.0), f32::MIN);
	for i in 0..24 {
		let a = i as f32 / 24.0 * std::f32::consts::TAU;
		let dir = Quat::from_rotation_y(a) * to;
		let clear = boxes
			.iter()
			.filter_map(|b| b.ray(from, dir))
			.fold(FAR + 0.25, f32::min)
			- 0.25;
		// From the side is best; a little behind you, so he's facing it, is nearly as good.
		let s = clear - dir.dot(to).abs() * 1.3 - dir.dot(to).max(0.0) * 0.5;
		if s > score {
			(best, score) = ((dir, clear.max(0.5)), s);
		}
	}
	let (dir, d) = best;
	// In a tight spot it ends up propped higher, or it would see only legs.
	let up = 0.34 + (FAR - d) * 0.3;
	let at = scene + dir * d + Vec3::Y * up;
	let mut t = Transform::from_translation(at).looking_at(scene + Vec3::Y * 0.92, Vec3::Y);
	t.rotate_local_z(0.16);
	t
}

/// He's beaten you: the phone is knocked out of your hand, lands on the floor and goes
/// on filming him and you.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn tackle_cam(
	mut commands: Commands,
	time: Res<Time>,
	story: Res<Story>,
	player: Res<Player>,
	cols: Res<crate::world::Colliders>,
	mut glitch: ResMut<Glitch>,
	guards: Query<&crate::guard::Guard>,
	mut cam: Query<&mut Transform, With<WorldCamera>>,
	mut vm: Query<&mut Visibility, With<crate::viewmodel::ViewmodelRoot>>,
	lamp: Query<Entity, With<Fallen>>,
	mut state: Local<Option<(Transform, Transform, f32, bool)>>
) {
	if !story.tackled {
		if state.take().is_some() {
			for e in &lamp {
				commands.entity(e).despawn();
			}
		}
		for mut v in &mut vm {
			if *v == Visibility::Hidden {
				*v = Visibility::Inherited;
			}
		}
		return;
	}
	let Ok(mut t) = cam.single_mut() else { return };
	let Some(g) = crate::guard::yours(guards.iter(), player.pos) else { return };
	if state.is_none() {
		let end = landing(player.pos, g.pos, &cols.0);
		commands.spawn((
			Fallen,
			PointLight {
				color: Color::srgb(0.85, 0.92, 1.0),
				intensity: 230_000.0,
				range: 9.0,
				radius: 0.05,
				shadow_maps_enabled: true,
				..default()
			},
			Transform::from_translation(end.translation + Vec3::Y * 0.45)
		));
		*state = Some((*t, end, 0.0, false));
	}
	let Some((start, end, el, landed)) = state.as_mut() else { return };
	*el += time.delta_secs();
	let e = *el;
	// (Only the hands and torch: the UI draws through the viewmodel camera.)
	for mut v in &mut vm {
		*v = Visibility::Hidden;
	}
	const FALL: f32 = 0.42;
	let k = (e / FALL).clamp(0.0, 1.0);
	// Thrown out flat and dropping faster and faster, tumbling.
	let mut pos = start.translation.lerp(end.translation, k);
	pos.y = start.translation.y + (end.translation.y - start.translation.y) * k * k;
	let spin = Quat::from_rotation_x(-(k * 3.0).sin() * 0.9) * Quat::from_rotation_z(k * 2.2);
	let mut rot = start.rotation.slerp(end.rotation, (k * 1.2).min(1.0)) * Quat::IDENTITY.slerp(spin, (1.0 - k) * k * 2.0);
	if e >= FALL {
		if !*landed {
			*landed = true;
			glitch.0 = 0.55;
		}
		// Bounce and settle.
		let b = e - FALL;
		pos.y += (b * 18.0).sin().abs() * 0.05 * (-b * 7.0).exp();
		rot = end.rotation * Quat::from_rotation_x((b * 23.0).sin() * 0.04 * (-b * 5.0).exp());
	}
	t.translation = pos;
	t.rotation = rot;
}

/// The end of the tape: a burst of static, then the card, glitching in, typed out.
#[allow(clippy::type_complexity)]
fn end_screen(
	time: Res<Time>,
	story: Res<Story>,
	archives: Res<crate::archives::Archives>,
	pages: Res<crate::slender::Slender>,
	mut root: Query<(&mut Visibility, &mut BackgroundColor), With<EndRoot>>,
	mut titles: Query<(&EndTitle, &mut Text, &mut TextColor, &mut Node), Without<EndLine>>,
	mut lines: Query<(&EndLine, &mut Text, &mut TextColor), Without<EndTitle>>
) {
	let Ok((mut v, mut bg)) = root.single_mut() else { return };
	if story.outcome == Outcome::Playing || crate::spectate::active() {
		*v = Visibility::Hidden;
		return;
	}
	let start = if story.tackled { CARD } else { 0.25 };
	let e = story.ended - start;
	if e < 0.0 {
		*v = Visibility::Hidden;
		return;
	}
	*v = Visibility::Inherited;
	bg.0 = Color::srgba(0.0, 0.0, 0.0, (e * 2.0).min(0.9));

	let school = crate::world::pages();
	let (done, total) = if school {
		(pages.count(), crate::slender::PAGES)
	} else {
		(archives.photographed(), archives.total())
	};
	let caught = matches!(story.outcome, Outcome::Caught(_));
	let why = match &story.outcome {
        Outcome::Caught(w) => w.clone(),
        _ if story.fell && crate::world::school() => "There was a body under one of the pages, and its blood was all over you. You put your hands up. One of them fired anyway. Nobody went in to look for the tall man.".into(),
        _ if story.arrested && crate::world::mall() => "You put your hands up. One of them fired anyway. Eight tapes went into evidence that night, and every one of them came back blank.".into(),
        _ if story.arrested => "You put your hands up. One of them fired anyway. The phone went into an evidence bag, and the bag went missing.".into(),
        _ if story.fell => "You fell seven floors down the lift shaft with every file on your phone. The police found you crawling out of it.".into(),
        _ if story.ambush.is_some() => "You didn't stop running until the building was gone behind the trees. He stopped at the treeline.".into(),
        _ => "You walked out with every file on your phone. Nobody saw a thing.".into(),
    };
	let title = if story.arrested {
		"DECEASED"
	} else if caught {
		"SIGNAL LOST"
	} else {
		"TAPE RECOVERED"
	};
	let header = if story.arrested {
		"|| TAPE 03   EVIDENCE"
	} else if caught {
		"|| TAPE 03   CAMERA DAMAGED"
	} else {
		"[] TAPE 03   STOP"
	};
	let bar: String = (0..total).map(|i| if i < done { '#' } else { '.' }).collect();
	let mins = (story.run_time / 60.0) as u32;
	let secs = story.run_time as u32 % 60;
	let what = if crate::world::mall() { "TAPES" } else if school { "PAGES" } else { "FILES" };
	let stats = format!("{what}  [{bar}]  {done}/{total}      TIME  {mins}:{secs:02}");
	let hint = "<< PRESS R TO REWIND";

	// Typewriter: characters revealed over time.
	let typed = |s: &str, from: f32, cps: f32| -> String {
		let n = (((e - from) * cps).max(0.0) as usize).min(s.chars().count());
		let mut out: String = s.chars().take(n).collect();
		if n < s.chars().count() && n > 0 {
			out.push('_');
		}
		out
	};
	let t = time.elapsed_secs();
	// The title glitches in: random letters settling into the word.
	let settle = ((e - 0.15) / 0.7).clamp(0.0, 1.0);
	let scrambled = scramble_title(title, t, settle);
	let shown = if e < 0.15 { String::new() } else { scrambled };
	// Jitter: big at first, then a twitch now and then.
	let twitch = if ((t * 7.0).sin() * 43758.5).fract() > 0.93 {
		1.0
	} else {
		0.0
	};
	let jit = (1.0 - settle) * 9.0 + twitch * 4.0 + 2.0;
	let accent = if caught { RED } else { Color::srgb(0.98, 0.84, 0.45) };
	update_titles(&mut titles, &shown, jit, twitch, accent);
	let blink = (t * 1.6).fract() < 0.6;
	update_lines(&mut lines, &typed, e, &why, &stats, header, hint, accent, blink);
}

/// The title glitching in: random letters settling into the word.
fn scramble_title(
	title: &str,
	t: f32,
	settle: f32
) -> String {
	title
		.chars()
		.enumerate()
		.map(|(i, c)| {
			let seed = ((t * 30.0) as u32).wrapping_mul(2654435761).wrapping_add(i as u32 * 97);
			if c == ' ' || (i as f32 / title.len() as f32) < settle * 1.05 {
				c
			} else {
				b"#%&@$X0/\\"[(seed % 9) as usize] as char
			}
		})
		.collect()
}

/// The title's three layers: red and cyan copies split either side of the white one.
#[allow(clippy::type_complexity)]
fn update_titles(
	titles: &mut Query<(&EndTitle, &mut Text, &mut TextColor, &mut Node), Without<EndLine>>,
	shown: &str,
	jit: f32,
	twitch: f32,
	accent: Color
) {
	for (layer, mut text, mut color, mut node) in titles.iter_mut() {
		if text.0 != *shown {
			text.0 = shown.to_string();
		}
		let (dx, c) = match layer.0 {
			0 => (-jit, Color::srgba(1.0, 0.1, 0.15, 0.75)),
			1 => (jit, Color::srgba(0.1, 0.9, 1.0, 0.6)),
			_ => (0.0, accent)
		};
		node.left = Val::Px(dx);
		node.top = Val::Px(if layer.0 == 0 { twitch * 2.0 } else { 0.0 });
		color.0 = c;
	}
}

/// The card's lines under the title, typed out one after the other.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_lines(
	lines: &mut Query<(&EndLine, &mut Text, &mut TextColor), Without<EndTitle>>,
	typed: &dyn Fn(&str, f32, f32) -> String,
	e: f32,
	why: &str,
	stats: &str,
	header: &str,
	hint: &str,
	accent: Color,
	blink: bool
) {
	for (l, mut text, mut color) in lines.iter_mut() {
		let (s, c) = match l.0 {
			0 => (typed(header, 0.0, 40.0), Color::srgba(0.94, 0.94, 0.9, 0.6)),
			1 => (typed(&why, 0.9, 45.0), Color::srgba(0.94, 0.94, 0.9, 0.95)),
			2 => (
				typed(&stats, 0.9 + why.len() as f32 / 45.0 + 0.2, 60.0),
				Color::srgba(0.94, 0.94, 0.9, 0.75)
			),
			_ => {
				let at = 0.9 + why.len() as f32 / 45.0 + 0.4 + stats.len() as f32 / 60.0;
				(
					if e > at { hint.to_string() } else { String::new() },
					accent.with_alpha(if blink { 0.95 } else { 0.25 })
				)
			}
		};
		if text.0 != s {
			text.0 = s;
		}
		color.0 = c;
	}
}

/// `--tackle-test`: stand in a ward, have the guard take you down, screenshot
/// the fall and the end card into `shots/tackle_N.png`, then quit. Before that, he is
/// thrown off once and shakes it off in front of you (`shots/stun_N.png`).
#[allow(clippy::too_many_arguments)]
fn tackle_test(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut guards: Query<&mut crate::guard::Guard>,
	mut taken: Local<usize>,
	mut controls: ResMut<crate::Controls>,
	mut lamp: Query<&mut PointLight>,
	mut frames: Local<u32>,
	mut since: Local<f32>,
	mut exit: MessageWriter<AppExit>
) {
	*frames += 1;
	controls.locked = true;
	if *frames == 1 {
		commands.spawn((
			PointLight {
				intensity: 90_000.0,
				range: 8.0,
				..default()
			},
			Transform::from_xyz(-30.3, 4.95 + 2.1, 4.2)
		));
	}
	if *frames < 300 {
		story.intro_done = true;
		story.intro_t = 10.0;
		player.pos = Vec3::new(-30.0, 4.95, 5.0);
		player.yaw = std::f32::consts::FRAC_PI_2;
		return;
	}
	*since += time.delta_secs();
	let t = *since - 5.0;
	if t < 0.0 {
		let s = *since;
		player.yaw = std::f32::consts::FRAC_PI_2;
		player.pitch = -0.1;
		player.pos = Vec3::new(-28.4, 4.95, 5.0);
		if let Ok(mut g) = guards.single_mut() {
			g.pos = Vec3::new(-30.5, 4.95, 5.0);
			g.yaw = -std::f32::consts::FRAC_PI_2;
			g.blind = true;
			if s < 0.5 {
				g.stun = 4.0;
			}
		}
		let n = *frames as usize;
		if s > 0.5 && (s * 2.0).floor() != ((s - time.delta_secs()) * 2.0).floor() {
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/stun_{}.png", (s * 2.0) as usize)));
			info!("tackle-test: dazed, frame {n}");
		}
		return;
	}
	if story.outcome == Outcome::Playing {
		player.pos = Vec3::new(-30.0, 4.95, 5.0);
		// (From here on, only the light the game gives it.)
		for mut l in &mut lamp {
			if l.range == 8.0 {
				l.intensity = 0.0;
			}
		}
		if let Ok(mut g) = guards.single_mut() {
			g.pos = player.pos + Vec3::new(-1.0, 0.0, 0.0);
		}
		story.outcome = Outcome::Caught("He came out of the dark and put you on the floor.".into());
		story.tackled = true;
	}
	let marks = [0.25, 0.7, 1.0, 1.3, 1.7, 2.1, 2.6, 3.1, 3.6, 3.8, 4.2, 5.2, 6.6];
	if *taken < marks.len() && t > marks[*taken] {
		std::fs::create_dir_all("shots").ok();
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!(
				"shots/tackle_{}.png",
				*taken
			)));
		*taken += 1;
	}
	if t > 7.4 {
		exit.write(AppExit::Success);
	}
}

/// `--ambush-test`: all files done, step out of a floor-1 room, screenshot the
/// guard's reveal, sprint east down the corridor, then stop: log the gap and
/// whether he catches you. Saves `shots/ambush_N.png`.
#[allow(clippy::too_many_arguments)]
fn ambush_test(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut archives: ResMut<crate::archives::Archives>,
	guards: Query<&crate::guard::Guard>,
	mut frames: Local<u32>,
	mut since: Local<f32>,
	mut taken: Local<usize>,
	mut exit: MessageWriter<AppExit>
) {
	*frames += 1;
	let y = crate::maps::extension::LEVEL;
	if *frames < 300 {
		story.intro_done = true;
		story.intro_t = 10.0;
		story.been_inside = true;
		player.pos = Vec3::new(-42.0, y, -4.0);
		player.yaw = 0.0;
		return;
	}
	for c in archives.cabinets.iter_mut() {
		c.state = crate::archives::FileState::Photographed;
	}
	let dt = time.delta_secs();
	*since += dt;
	let t = *since;
	if t < 0.5 {
		// Photographing the last file, in the room.
		player.pos = Vec3::new(-42.0, y, -4.0);
		return;
	}
	if t < 1.5 {
		// Out through the door into the corridor, looking west.
		player.pos = Vec3::new(-42.0, y, -0.2);
		player.yaw = std::f32::consts::FRAC_PI_2;
	} else if t < 5.5 {
		// Sprint east.
		player.pos.x += 6.8 * dt;
		player.yaw = -std::f32::consts::FRAC_PI_2;
	}
	let marks = [0.6, 1.0, 2.5];
	if *taken < marks.len() && t > marks[*taken] {
		std::fs::create_dir_all("shots").ok();
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!(
				"shots/ambush_{}.png",
				*taken
			)));
		*taken += 1;
	}
	if (t * 4.0).floor() != ((t - dt) * 4.0).floor() {
		if let Ok(g) = guards.single() {
			info!(
				"ambush t={t:.2} ambush={:?} gap={:.2} guard={:.1?} mode={:?} outcome={:?}",
				story.ambush.map(|a| (a * 100.0).round() / 100.0),
				g.pos.distance(player.pos),
				g.pos,
				g.mode,
				story.outcome
			);
		}
	}
	if t > 9.0 {
		exit.write(AppExit::Success);
	}
}
