//! The mod menu: F8 opens it (the cursor comes free to click; arrows and Enter work
//! too). Your own cheats run on your machine; anything done to the guard goes to the
//! host, who runs him for everyone, so the menu works the same in co-op.

use crate::ui::button::Button;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::{
	prelude::*,
	window::{CursorGrabMode, PrimaryWindow}
};

use crate::{
	archives::{Archives, FileState},
	guard::{Guard, Order},
	hud::{Face, DIM, TEXT},
	maps::extension::{FLOORS, LEVEL},
	player::{Player, WorldCamera},
	story::{Outcome, Story},
	Controls
};

mod acts;
mod teleport;
use acts::*;
use teleport::*;

static OPEN: AtomicBool = AtomicBool::new(false);
static GOD: AtomicBool = AtomicBool::new(false);
static GHOST: AtomicBool = AtomicBool::new(false);
static FLY: AtomicBool = AtomicBool::new(false);

pub fn is_open() -> bool {
	OPEN.load(Ordering::Relaxed)
}
/// The guard can't take you down, and falls don't kill.
pub fn god() -> bool {
	GOD.load(Ordering::Relaxed)
}
/// The guard can't see you (or anyone else invisible, in co-op).
pub fn invisible() -> bool {
	GHOST.load(Ordering::Relaxed)
}
pub fn flying() -> bool {
	FLY.load(Ordering::Relaxed)
}

#[derive(Resource, Default)]
pub struct Mods {
	pub open:      bool,
	pub fly:       bool,
	pub god:       bool,
	pub invisible: bool,
	speed:         usize,
	light:         Option<Entity>,
	radio:         bool,
	sel:           usize,
	friend:        usize,
	/// What was asked for this frame, for `apply`.
	pending:       Vec<Act>,
	/// A line at the bottom saying what the last thing did.
	said:          String
}

impl Mods {
	pub fn speed_mult(&self) -> f32 {
		SPEEDS[self.speed]
	}
}

pub struct ModsPlugin;

impl Plugin for ModsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Mods>()
			.add_systems(Startup, build_ui)
			.add_systems(
				Update,
				(input, apply, guard_acts, show).chain().before(crate::cursor_lock)
			)
			.add_systems(
				Update,
				test.before(input)
					.run_if(|| std::env::args().any(|a| a == "--mods-test"))
			);
	}
}

#[derive(Component)]
struct Panel;
#[derive(Component)]
struct RowButton(usize);
#[derive(Component)]
struct RowText(usize);
#[derive(Component)]
struct Said;

fn build_ui(mut commands: Commands) {
	commands
		.spawn((
			Panel,
			Node {
				border_radius: BorderRadius::all(Val::Px(4.0)),
				position_type: PositionType::Absolute,
				right: Val::Px(28.0),
				top: Val::Px(28.0),
				width: Val::Px(360.0),
				flex_direction: FlexDirection::Column,
				padding: UiRect::all(Val::Px(14.0)),
				row_gap: Val::Px(2.0),
				display: Display::None,
				..default()
			},
			BackgroundColor(Color::srgba(0.03, 0.03, 0.035, 0.9)),
			
			GlobalZIndex(40)
		))
		.with_children(|p| {
			p.spawn((
				Text::new("MOD MENU"),
				TextFont {
					font_size: FontSize::Px(32.0),
					..default()
				},
				Face::Display,
				TextColor(TEXT),
				Node {
					margin: UiRect::bottom(Val::Px(6.0)),
					..default()
				}
			));
			for (i, (label, act)) in ROWS.iter().enumerate() {
				match act {
					None => {
						p.spawn((
							Text::new(*label),
							TextFont {
								font_size: FontSize::Px(12.0),
								..default()
							},
							Face::Semibold,
							TextColor(Color::srgba(0.93, 0.78, 0.5, 0.9)),
							Node {
								margin: UiRect::top(Val::Px(if label.is_empty() { 2.0 } else { 8.0 })),
								..default()
							}
						));
					}
					Some(_) => {
						p.spawn((
							Button::default(),
							RowButton(i),
							Node {
								border_radius: BorderRadius::all(Val::Px(3.0)),
								padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
								..default()
							},
							BackgroundColor(Color::NONE)
						))
						.with_children(|b| {
							b.spawn((
								RowText(i),
								Text::new(*label),
								TextFont {
									font_size: FontSize::Px(14.0),
									..default()
								},
								TextColor(TEXT)
							));
						});
					}
				}
			}
			p.spawn((
				Said,
				Text::new(""),
				TextFont {
					font_size: FontSize::Px(12.0),
					..default()
				},
				TextColor(DIM),
				Node {
					margin: UiRect::top(Val::Px(8.0)),
					..default()
				}
			));
		});
}

/// F8, the arrow keys, Enter, and clicks.
#[allow(clippy::too_many_arguments)]
fn input(
	keys: Res<ButtonInput<KeyCode>>,
	mut mods: ResMut<Mods>,
	mut controls: ResMut<Controls>,
	title: Res<crate::title::Title>,
	mut windows: Query<&mut bevy::window::CursorOptions, With<PrimaryWindow>>,
	clicks: Query<(&Interaction, &RowButton), Changed<Interaction>>
) {
	let mut set_open = |mods: &mut Mods, controls: &mut Controls, open: bool, relock: bool| {
		mods.open = open;
		OPEN.store(open, Ordering::Relaxed);
		if let Ok(mut w) = windows.single_mut() {
			let lock = !open && relock;
			if open || relock {
				w.grab_mode = if lock {
					CursorGrabMode::Locked
				} else {
					CursorGrabMode::None
				};
				w.visible = !lock;
				controls.locked = lock;
			}
		}
	};
	// The mod menu is switched off in the released game: F8 no longer opens it.
	if false && keys.just_pressed(KeyCode::F8) && !title.on {
		let open = !mods.open;
		set_open(&mut mods, &mut controls, open, true);
		return;
	}
	if !mods.open {
		return;
	}
	if keys.just_pressed(KeyCode::Escape) {
		// Out to the pause screen.
		set_open(&mut mods, &mut controls, false, false);
		return;
	}
	let rows = selectable();
	let at = rows.iter().position(|&r| r == mods.sel).unwrap_or(0);
	if keys.just_pressed(KeyCode::ArrowDown) {
		mods.sel = rows[(at + 1) % rows.len()];
	}
	if keys.just_pressed(KeyCode::ArrowUp) {
		mods.sel = rows[(at + rows.len() - 1) % rows.len()];
	}
	if !rows.contains(&mods.sel) {
		mods.sel = rows[0];
	}
	let row = ROWS[mods.sel].1.unwrap();
	if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::ArrowRight) {
		mods.pending.push(row);
	}
	if keys.just_pressed(KeyCode::ArrowLeft) {
		mods.pending
			.push(if row == Act::Speed(1) { Act::Speed(-1) } else { row });
	}
	for (i, b) in &clicks {
		if *i == Interaction::Pressed {
			mods.sel = b.0;
			mods.pending.push(ROWS[b.0].1.unwrap());
		}
	}
}

/// The cheats that hold from frame to frame: the radio's battery, and the light (gone with the old camera on a restart).
fn keep_standing_cheats(
	mods: &mut Mods,
	radio: &mut Option<ResMut<crate::voice::Radio>>,
	exists: &Query<()>
) {
	if mods.radio {
		if let Some(r) = radio.as_mut() {
			r.battery = crate::voice::RADIO_LIFE;
		}
	}
	// The light went with the old camera on a restart.
	if mods.light.is_some_and(|e| exists.get(e).is_err()) {
		mods.light = None;
	}
}

/// The flags the rest of the game reads through `god()`, `invisible()` and `flying()`.
fn publish_flags(mods: &Mods) {
	GOD.store(mods.god, Ordering::Relaxed);
	GHOST.store(mods.invisible, Ordering::Relaxed);
	FLY.store(mods.fly, Ordering::Relaxed);
}

/// Everything that happens on this machine.
#[allow(clippy::too_many_arguments)]
fn apply(
	mut commands: Commands,
	mut mods: ResMut<Mods>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut archives: ResMut<Archives>,
	mut inv: Option<ResMut<crate::items::Inventory>>,
	mut radio: Option<ResMut<crate::voice::Radio>>,
	mut menu: ResMut<crate::settings::Menu>,
	net: Res<crate::net::Net>,
	cam: Query<Entity, With<WorldCamera>>,
	exists: Query<()>
) {
	keep_standing_cheats(&mut mods, &mut radio, &exists);
	let acts: Vec<Act> = mods.pending.drain(..).collect();
	let mut keep = Vec::new();
	for a in acts {
		let say: String = match a {
			Act::Fly => {
				mods.fly = !mods.fly;
				player.vel = Vec3::ZERO;
				if mods.fly {
					"Flying: WASD, Space up, Ctrl down, Shift fast.".into()
				} else {
					"Back on your feet.".into()
				}
			}
			Act::Speed(d) => {
				mods.speed = (mods.speed as i32 + d).rem_euclid(SPEEDS.len() as i32) as usize;
				format!("Speed ×{}", SPEEDS[mods.speed])
			}
			Act::God => {
				mods.god = !mods.god;
				if mods.god {
					"He can't take you down, and falls won't kill you.".into()
				} else {
					"Mortal again.".into()
				}
			}
			Act::Invisible => {
				mods.invisible = !mods.invisible;
				if mods.invisible {
					"He can't see you.".into()
				} else {
					"Visible again.".into()
				}
			}
			Act::Light => toggle_light(&mut commands, &mut mods, &cam),
			Act::Radio => {
				mods.radio = !mods.radio;
				if mods.radio {
					"The radio won't run down.".into()
				} else {
					"The radio runs down again.".into()
				}
			}
			Act::Crackers => match inv.as_mut() {
				Some(i) => {
					i.crackers += 5;
					format!("{} firecrackers.", i.crackers)
				}
				None => "No inventory yet.".into()
			},
			Act::FloorUp | Act::FloorDown => change_floor(a == Act::FloorUp, &mut player, &mut story),
			Act::Outside => {
				let (s, y) = (player.spawn, player.spawn_yaw);
				player.set_spawn(s, y);
				"Outside.".into()
			}
			Act::NextFile => go_to_next_file(&archives, &mut player, &mut story),
			Act::Friend => go_to_friend(&net, &mut mods, &mut player),
			Act::PhotoAll => {
				for i in 0..archives.cabinets.len() {
					archives.mark_photographed(i);
				}
				"Every file photographed.".into()
			}
			Act::SkipIntro => {
				story.intro_done = true;
				story.intro_t = 10.0;
				"Opening skipped.".into()
			}
			Act::Ending => jump_to_ending(&mut mods, &mut player, &mut story, &mut archives),
			Act::Escape => {
				if story.outcome == Outcome::Playing {
					story.outcome = Outcome::Escaped;
				}
				mods.pending.push(Act::Close);
				"Escaped.".into()
			}
			Act::Restart => {
				menu.restart = true;
				mods.pending.push(Act::Close);
				"Restarting.".into()
			}
			// The guard's: see `guard_acts`.
			_ => {
				keep.push(a);
				continue;
			}
		};
		mods.said = say;
	}
	mods.pending.extend(keep);
	publish_flags(&mods);
}

/// The guard's rows: orders to whoever runs him. Also closes the menu when asked.
fn guard_acts(
	mut mods: ResMut<Mods>,
	player: Res<Player>,
	guards: Query<&Guard>,
	mut controls: ResMut<Controls>,
	mut windows: Query<&mut bevy::window::CursorOptions, With<PrimaryWindow>>
) {
	let g = guards.iter().next();
	let (held, blind) = g.map(|g| (g.held, g.blind)).unwrap_or_default();
	let mut close = false;
	for a in std::mem::take(&mut mods.pending) {
		let (o, say) = match a {
			Act::GuardHold => (
				Order::Hold(!held),
				if held { "He moves again." } else { "He's frozen." }
			),
			Act::GuardBlind => (
				Order::Blind(!blind),
				if blind {
					"He can see again."
				} else {
					"He can't see anyone."
				}
			),
			Act::GuardStun => (Order::Stun, "Out cold for ten seconds."),
			Act::GuardAway => (Order::SendAway(player.pos), "Sent to the far end of the building."),
			Act::GuardBring => (Order::Bring(player.pos), "He's here."),
			Act::GuardRefill => (Order::Refill, "His torch has new batteries."),
			Act::Close => {
				close = true;
				continue;
			}
			_ => continue
		};
		if g.is_none() {
			mods.said = "No guard here.".into();
			continue;
		}
		crate::net::send_order(o);
		mods.said = say.into();
	}
	if close && mods.open {
		mods.open = false;
		OPEN.store(false, Ordering::Relaxed);
		if let Ok(mut w) = windows.single_mut() {
			w.grab_mode = CursorGrabMode::Locked;
			w.visible = false;
			controls.locked = true;
		}
	}
}

fn show(
	mods: Res<Mods>,
	guards: Query<&Guard>,
	mut panel: Query<&mut Node, With<Panel>>,
	mut rows: Query<(&RowText, &mut Text, &mut TextColor), Without<Said>>,
	mut buttons: Query<(&RowButton, &Interaction, &mut BackgroundColor)>,
	mut said: Query<&mut Text, With<Said>>
) {
	for mut n in &mut panel {
		n.display = if mods.open { Display::Flex } else { Display::None };
	}
	if !mods.open {
		return;
	}
	let g = guards.iter().next();
	let on = |b: bool| {
		if b {
			"ON"
		} else {
			"off"
		}
	};
	for (r, mut t, mut c) in &mut rows {
		let (label, act) = ROWS[r.0];
		let state = match act.unwrap() {
			Act::Fly => Some(on(mods.fly).to_string()),
			Act::Speed(_) => Some(format!("×{}   < >", SPEEDS[mods.speed])),
			Act::God => Some(on(mods.god).to_string()),
			Act::Invisible => Some(on(mods.invisible).to_string()),
			Act::Light => Some(on(mods.light.is_some()).to_string()),
			Act::Radio => Some(on(mods.radio).to_string()),
			Act::GuardHold => g.map(|g| on(g.held).to_string()),
			Act::GuardBlind => g.map(|g| on(g.blind).to_string()),
			_ => None
		};
		let sel = r.0 == mods.sel;
		t.0 = match state {
			Some(s) => format!("{}{label}   {s}", if sel { "› " } else { "  " }),
			None => format!("{}{label}", if sel { "› " } else { "  " })
		};
		c.0 = if sel { Color::srgb(1.0, 0.92, 0.7) } else { TEXT };
	}
	for (_, i, mut bg) in &mut buttons {
		bg.0 = match i {
			Interaction::Pressed => Color::srgba(1.0, 1.0, 1.0, 0.18),
			Interaction::Hovered => Color::srgba(1.0, 1.0, 1.0, 0.09),
			Interaction::None => Color::NONE
		};
	}
	if let Ok(mut t) = said.single_mut() {
		t.0 = mods.said.clone();
	}
}

/// `--mods-test`: opens the menu, works through the rows, logs what happened.
#[allow(clippy::too_many_arguments)]
pub fn test(
	mut commands: Commands,
	time: Res<Time>,
	mut mods: ResMut<Mods>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	archives: Res<Archives>,
	guards: Query<&Guard>,
	mut step: Local<u32>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	let at = |s: f32, step: &mut Local<u32>, n: u32| {
		if **step == n && t > s {
			**step += 1;
			true
		} else {
			false
		}
	};
	if at(5.0, &mut step, 0) {
		mods.open = true;
		OPEN.store(true, Ordering::Relaxed);
		mods.pending
			.extend([Act::SkipIntro, Act::NextFile, Act::God, Act::Invisible, Act::Light]);
	}
	if at(7.0, &mut step, 1) {
		info!(
			"mods-test: at the next file {:?}, files {}/{}",
			player.pos,
			archives.photographed(),
			archives.total()
		);
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk("shots/mods_menu.png"));
		crate::struggle::tackled(&mut story, "test");
		info!("mods-test: god mode, tackled -> struggle {}", story.struggle.is_some());
		mods.pending.extend([Act::GuardBring, Act::GuardHold]);
	}
	if at(8.5, &mut step, 2) {
		let g = guards.iter().next();
		info!(
			"mods-test: guard {:.1} m away, held {:?}, blind {:?}",
			g.map_or(-1.0, |g| g.pos.distance(player.pos)),
			g.map(|g| g.held),
			g.map(|g| g.blind)
		);
		mods.pending.extend([Act::GuardAway, Act::Fly, Act::FloorUp]);
	}
	if at(9.5, &mut step, 3) {
		let g = guards.iter().next();
		info!(
			"mods-test: guard sent away, now {:.1} m; floor up -> {:?}",
			g.map_or(-1.0, |g| g.pos.distance(player.pos)),
			player.pos
		);
		player.pos.y += 3.0;
	}
	if at(11.0, &mut step, 4) {
		info!(
			"mods-test: flying, after 1.5 s in mid-air y {:.2} (should be the same)",
			player.pos.y
		);
		mods.pending.extend([Act::Fly, Act::PhotoAll, Act::Close]);
	}
	if at(12.5, &mut step, 5) {
		info!(
			"mods-test: files {}/{}, all_files {}, menu open {}",
			archives.photographed(),
			archives.total(),
			story.all_files,
			mods.open
		);
		exit.write(AppExit::Success);
	}
}
