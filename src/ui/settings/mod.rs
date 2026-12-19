//! Settings: display mode, vsync, motion blur, depth of field, field of view, mouse
//! sensitivity and volumes. Changed from the pause menu, saved to
//! %APPDATA%\StAgnes\settings.txt. Also the pause menu's buttons, and restarting a
//! run in place (the world is rebuilt; the window and the music carry on).

use crate::ui::button::Button;
use bevy::{audio::AudioSink, audio::GlobalVolume, audio::Volume, post_process::dof::DepthOfField, post_process::dof::DepthOfFieldMode, post_process::motion_blur::MotionBlur, prelude::*, camera::Projection, window::CursorGrabMode, window::MonitorSelection, window::PresentMode, window::PrimaryWindow, window::WindowMode};

use crate::{
	hud::{Face, DIM, TEXT},
	player::WorldCamera,
	ui::slider::{self, Slider},
	Controls
};

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.insert_resource(Settings::load())
			.init_resource::<Menu>()
			.add_systems(Startup, build_ui)
			.add_systems(
				Update,
				(
					buttons,
					keys,
					slider::drag,
					slider_sync,
					apply,
					graphics,
					moon_shadows,
					show,
					slider::visuals
				)
					.chain()
					.before(crate::cursor_lock)
			)
			// (Between frames: in the middle of one, things already let run would find the level gone.)
			.add_systems(First, restart_in_place.run_if(|m: Res<Menu>| m.restart))
			.add_systems(
				Update,
				settings_shot.run_if(|| std::env::args().any(|a| a == "--settings-shot"))
			)
			.add_systems(
				Update,
				reload_test
					.run_if(|| std::env::args().any(|a| a == "--reload-test"))
					.before(crate::cursor_lock)
			)
			.add_systems(
				Update,
				restart_test.run_if(|| std::env::args().any(|a| a == "--restart-test"))
			)
			.add_systems(
				Update,
				leave_test
					.run_if(|| std::env::args().any(|a| a == "--leave-test"))
					.before(crate::cursor_lock)
			);
	}
}

mod graphics;
mod restart;
mod rows;
mod store;
pub use graphics::ShadowQuality;
use graphics::*;
use restart::*;
use rows::*;
pub use store::Settings;

const ACCENT: Color = Color::srgba(0.93, 0.78, 0.5, 0.9);
const BLUR: [&str; 4] = ["Off", "Low", "Medium", "High"];
const QUALITY: [&str; 4] = ["Low", "Medium", "High", "Ultra"];

/// What the pause menu is showing, and whether a restart was asked for.
#[derive(Resource, Default)]
pub struct Menu {
	pub settings_open: bool,
	pub restart:       bool,
	/// With `restart`: not straight back in, but out to the title screen.
	pub to_title:      bool,
	/// With `restart`: build this level instead, and stay on the title screen.
	pub level:         Option<crate::world::MapChoice>,
	/// With `level`: straight into it, the story going on.
	pub onward:        bool,
	/// Frames the loading screen has been up before the level's torn down.
	pub covered:   u8,
	/// The settings tab showing (an index into `TABS`).
	pub tab:           usize
}

#[derive(Component, Clone, Copy)]
enum Click {
	Adjust(Row, i32),
	Tab(usize),
	OpenSettings,
	Customize,
	Journal,
	Back,
	Resume,
	Restart,
	Leave,
	Quit
}

#[derive(Component)]
struct ValueText(Row);

/// Marks a slider track as the control for this setting row.
#[derive(Component)]
struct SliderRow(Row);

#[derive(Component)]
struct SettingsPanel;

/// A settings row, on this tab.
#[derive(Component)]
struct OnTab(usize);

/// A tab's label along the top of the settings page.
#[derive(Component)]
struct TabLabel(usize);

/// The underline under a tab's label.
#[derive(Component)]
struct TabLine(usize);

/// The buttons on the pause screen (Resume, Settings, Restart, Leave, Quit).
#[derive(Component)]
pub struct PauseButtons;

fn button(
	p: &mut ChildSpawnerCommands,
	label: &str,
	click: Click,
	size: f32,
	width: f32
) {
	p.spawn((
		Button::default(),
		click,
		Node {
			border_radius: BorderRadius::all(Val::Px(3.0)),
			width: Val::Px(width),
			height: Val::Px(size * 2.1),
			justify_content: JustifyContent::Center,
			align_items: AlignItems::Center,
			..default()
		},
		BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06))
	))
	.with_children(|b| {
		b.spawn((
			Text::new(label),
			TextFont {
				font_size: FontSize::Px(size),
				..default()
			},
			Face::Semibold,
			TextColor(TEXT)
		));
	});
}

fn build_ui(
	mut commands: Commands,
	existing: Query<(), With<SettingsPanel>>
) {
	if !existing.is_empty() {
		return;
	}
	// Buttons on the pause screen, bottom left.
	commands
		.spawn((
			PauseButtons,
			Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(9.0),
				bottom: Val::Percent(9.0),
				column_gap: Val::Px(10.0),
				..default()
			},
			GlobalZIndex(20)
		))
		.with_children(|p| {
			button(p, "Resume", Click::Resume, 16.0, 130.0);
			button(p, "Settings", Click::OpenSettings, 16.0, 130.0);
			button(p, "Customize", Click::Customize, 16.0, 130.0);
			button(p, "Journal", Click::Journal, 16.0, 130.0);
			button(p, "Restart", Click::Restart, 16.0, 130.0);
			button(p, "Leave to main menu", Click::Leave, 16.0, 190.0);
			button(p, "Quit", Click::Quit, 16.0, 130.0);
		});

	// The settings panel.
	commands
		.spawn((
			SettingsPanel,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::FlexStart,
				padding: UiRect {
					left: Val::Percent(9.0),
					top: Val::Percent(11.0),
					..default()
				},
				row_gap: Val::Px(8.0),
				display: Display::None,
				..default()
			},
			BackgroundColor(Color::srgba(0.02, 0.02, 0.02, 0.86)),
			GlobalZIndex(21)
		))
		.with_children(|p| {
			p.spawn((
				Text::new("SETTINGS"),
				TextFont {
					font_size: FontSize::Px(40.0),
					..default()
				},
				Face::Display,
				TextColor(TEXT)
			));
			p.spawn((
				Node {
					width: Val::Px(40.0),
					height: Val::Px(2.0),
					margin: UiRect::bottom(Val::Px(18.0)),
					..default()
				},
				BackgroundColor(ACCENT)
			));
			// The tabs.
			p.spawn(Node {
				column_gap: Val::Px(6.0),
				margin: UiRect::bottom(Val::Px(22.0)),
				..default()
			})
			.with_children(|t| {
				for (i, name) in TABS.iter().enumerate() {
					t.spawn((
						Button::default(),
						Click::Tab(i),
						Node {
							border_radius: BorderRadius::all(Val::Px(3.0)),
							width: Val::Px(116.0),
							height: Val::Px(36.0),
							flex_direction: FlexDirection::Column,
							justify_content: JustifyContent::Center,
							align_items: AlignItems::Center,
							row_gap: Val::Px(5.0),
							..default()
						},
						BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06))
					))
					.with_children(|b| {
						b.spawn((
							TabLabel(i),
							Text::new(*name),
							TextFont {
								font_size: FontSize::Px(15.0),
								..default()
							},
							Face::Semibold,
							TextColor(DIM)
						));
						b.spawn((
							TabLine(i),
							Node {
								width: Val::Px(28.0),
								height: Val::Px(2.0),
								..default()
							},
							BackgroundColor(Color::NONE)
						));
					});
				}
			});
			// The rows: a fixed-height block, so switching tabs does not move the Back button.
			p.spawn(Node {
				flex_direction: FlexDirection::Column,
				row_gap: Val::Px(8.0),
				height: Val::Px(400.0),
				..default()
			})
			.with_children(|p| {
			for (row, label, tab) in ROWS {
				let labelled = slider_def(row).is_some_and(|d| !d.ticks.is_empty());
				p.spawn((
					OnTab(tab),
					Node {
						align_items: AlignItems::Center,
						column_gap: Val::Px(10.0),
						margin: UiRect::bottom(Val::Px(if labelled { 16.0 } else { 0.0 })),
						display: if tab == 0 { Display::Flex } else { Display::None },
						..default()
					}
				))
				.with_children(|r| {
					r.spawn((
						Text::new(label),
						TextFont {
							font_size: FontSize::Px(16.0),
							..default()
						},
						TextColor(DIM),
						Node {
							width: Val::Px(190.0),
							..default()
						}
					));
					let def = slider_def(row);
					if let Some(d) = &def {
						let mut sl = Slider::new(d.min, d.max, d.step, d.log);
						sl.value = (d.get)(&Settings::default());
						slider::spawn_slider(r, sl, 190.0, d.ticks).insert(SliderRow(row));
					} else {
						button(r, "<", Click::Adjust(row, -1), 15.0, 34.0);
					}
					r.spawn((
						ValueText(row),
						Text::new(""),
						TextFont {
							font_size: FontSize::Px(16.0),
							..default()
						},
						Face::Semibold,
						TextColor(TEXT),
						TextLayout::justify(Justify::Center),
						Node {
							width: Val::Px(if def.is_some() { 70.0 } else { 130.0 }),
							justify_content: JustifyContent::Center,
							..default()
						}
					));
					if def.is_none() {
						button(r, ">", Click::Adjust(row, 1), 15.0, 34.0);
					}
				});
			}
			});
			p.spawn(Node {
				margin: UiRect::top(Val::Px(22.0)),
				..default()
			})
			.with_children(|r| {
				button(r, "Back", Click::Back, 16.0, 130.0);
			});
		});
}

#[allow(clippy::type_complexity)]
fn buttons(
	mut q: Query<(&Interaction, &Click, &mut BackgroundColor), (Changed<Interaction>, With<Button>)>,
	mut settings: ResMut<Settings>,
	mut menu: ResMut<Menu>,
	mut controls: ResMut<Controls>,
	mut windows: Query<&mut bevy::window::CursorOptions, With<PrimaryWindow>>,
	mut exit: MessageWriter<AppExit>,
	mut customizer: ResMut<crate::customize::Customizer>,
	mut journal: ResMut<crate::readables::Journal>
) {
	for (i, click, mut bg) in &mut q {
		bg.0 = match i {
			Interaction::Pressed => Color::srgba(0.93, 0.78, 0.5, 0.35),
			Interaction::Hovered => Color::srgba(1.0, 1.0, 1.0, 0.14),
			Interaction::None => Color::srgba(1.0, 1.0, 1.0, 0.06)
		};
		if *i != Interaction::Pressed {
			continue;
		}
		match *click {
			Click::Adjust(row, d) => adjust(&mut settings, row, d),
			Click::Tab(t) => menu.tab = t,
			Click::OpenSettings => menu.settings_open = true,
			Click::Customize => customizer.open = true,
			Click::Journal => journal.open = true,
			Click::Back => menu.settings_open = false,
			Click::Quit => {
				exit.write(AppExit::Success);
			}
			Click::Restart => menu.restart = true,
			Click::Leave => {
				menu.restart = true;
				menu.to_title = true;
			}
			Click::Resume => {
				if let Ok(mut w) = windows.single_mut() {
					w.grab_mode = CursorGrabMode::Locked;
					w.visible = false;
					controls.locked = true;
				}
			}
		}
	}
}

/// Keyboard: Esc backs out of the settings panel; [ and ] still change sensitivity.
fn keys(
	keys: Res<ButtonInput<KeyCode>>,
	mut settings: ResMut<Settings>,
	mut menu: ResMut<Menu>,
	controls: Res<Controls>
) {
	if menu.settings_open && !controls.locked && keys.just_pressed(KeyCode::Escape) {
		menu.settings_open = false;
	}
	if keys.just_pressed(KeyCode::BracketLeft) {
		adjust(&mut settings, Row::Sensitivity, -1);
	}
	if keys.just_pressed(KeyCode::BracketRight) {
		adjust(&mut settings, Row::Sensitivity, 1);
	}
}

/// Slider <-> settings: a slider the user moved writes its setting; otherwise it
/// follows the setting (loaded values, arrow-less [ ] keys, restarts).
fn slider_sync(
	mut sliders: Query<(&mut Slider, &SliderRow)>,
	mut settings: ResMut<Settings>
) {
	for (mut s, SliderRow(row)) in &mut sliders {
		let Some(def) = slider_def(*row) else { continue };
		if s.moved {
			s.moved = false;
			let v = s.value;
			if ((def.get)(&settings) - v).abs() > f32::EPSILON {
				(def.set)(&mut settings, v);
			}
		} else if !s.dragging {
			let v = (def.get)(&settings);
			if (s.value - v).abs() > f32::EPSILON {
				s.value = v;
			}
		}
	}
}

/// Pushes the settings into the window, camera, controls and audio.
#[allow(clippy::too_many_arguments)]
fn apply(
	mut commands: Commands,
	settings: Res<Settings>,
	mut controls: ResMut<Controls>,
	mut windows: Query<&mut Window, With<PrimaryWindow>>,
	mut cams: Query<(Entity, &mut Projection, Has<DepthOfField>, Has<MotionBlur>), With<WorldCamera>>,
	mut global: ResMut<GlobalVolume>,
	mut music: Query<&mut AudioSink, With<crate::audio::Ambience>>,
	mut last: Local<Option<Settings>>,
	new_cam: Query<(), Added<WorldCamera>>
) {
	if std::env::args().any(|a| a == "--shots" || a == "--restart-test" || a == "--tackle-test" || a == "--ambush-test")
	{
		return;
	}
	// (The music volume itself is set every frame in audio.rs, under the chase track.)
	let _ = &mut music;
	if last.as_ref() == Some(&*settings) && new_cam.is_empty() {
		return;
	}
	if last.is_some() {
		settings.save();
	}
	*last = Some(settings.clone());

	controls.sensitivity = settings.sensitivity;
	global.volume = Volume::Linear(settings.master);
	if let Ok(mut w) = windows.single_mut() {
		if w.mode != settings.window_mode() {
			w.mode = settings.window_mode();
		}
		if w.present_mode != settings.present_mode() {
			w.present_mode = settings.present_mode();
		}
	}
	for (e, mut proj, has_dof, has_blur) in &mut cams {
		if let Projection::Perspective(p) = &mut *proj {
			p.fov = settings.fov.to_radians();
		}
		if settings.depth_of_field && !has_dof {
			commands.entity(e).insert(DepthOfField {
				mode: DepthOfFieldMode::Bokeh,
				focal_distance: 10.0,
				sensor_height: 0.07,
				aperture_f_stops: 2.0,
				max_circle_of_confusion_diameter: 48.0,
				..default()
			});
		} else if !settings.depth_of_field && has_dof {
			commands.entity(e).remove::<DepthOfField>();
		}
		// Per-pixel motion-vector blur, like RSMB: camera turns and moving things smear.
		match settings.motion_blur {
			0 if has_blur => {
				commands.entity(e).remove::<MotionBlur>();
			}
			0 => {}
			n => {
				let (shutter_angle, samples) = [(0.0, 0), (0.25, 2), (0.5, 3), (1.0, 4)][n as usize];
				commands.entity(e).insert(MotionBlur { shutter_angle, samples });
			}
		}
	}
}

/// Shows the settings panel and the pause buttons when they belong on screen.
fn show(
	menu: Res<Menu>,
	controls: Res<Controls>,
	settings: Res<Settings>,
	mut panel: Query<&mut Node, (With<SettingsPanel>, Without<PauseButtons>)>,
	mut pause_buttons: Query<&mut Node, (With<PauseButtons>, Without<SettingsPanel>)>,
	mut values: Query<(&ValueText, &mut Text)>,
	mut rows: Query<(&OnTab, &mut Node), (Without<SettingsPanel>, Without<PauseButtons>)>,
	mut labels: Query<(&TabLabel, &mut TextColor)>,
	mut lines: Query<(&TabLine, &mut BackgroundColor)>,
	title: Res<crate::title::Title>,
	mods: Res<crate::mods::Mods>
) {
	let paused = !controls.locked && !controls.frozen && !title.on && !mods.open;
	let shots = std::env::args().any(|a| a == "--shots");
	for mut n in &mut panel {
		n.display = if menu.settings_open && !controls.locked && !shots {
			Display::Flex
		} else {
			Display::None
		};
	}
	for mut n in &mut pause_buttons {
		n.display = if paused && !menu.settings_open && !shots {
			Display::Flex
		} else {
			Display::None
		};
	}
	if menu.is_changed() {
		for (on, mut n) in &mut rows {
			n.display = if on.0 == menu.tab { Display::Flex } else { Display::None };
		}
		for (l, mut c) in &mut labels {
			c.0 = if l.0 == menu.tab { TEXT } else { DIM };
		}
		for (l, mut c) in &mut lines {
			c.0 = if l.0 == menu.tab { ACCENT } else { Color::NONE };
		}
	}
	if settings.is_changed() || menu.is_changed() {
		for (v, mut t) in &mut values {
			t.0 = value_of(&settings, v.0);
		}
	}
}

/// True while the pointer is over any menu button: clicks there don't start the game.
pub fn over_button(q: &Query<&Interaction, With<Button>>) -> bool {
	q.iter().any(|i| *i != Interaction::None)
}

/// --settings-shot: the settings page, saved to shots/settings.png.
fn settings_shot(
	mut commands: Commands,
	time: Res<Time>,
	mut menu: ResMut<Menu>,
	mut controls: ResMut<Controls>,
	mut story: ResMut<crate::story::Story>,
	mut n: Local<u32>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	if t > 6.0 {
		controls.locked = false;
		menu.settings_open = true;
	}
	if t > 8.0 && *n == 0 {
		*n = 1;
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk("shots/settings.png"));
	}
	if t > 9.5 {
		exit.write(AppExit::Success);
	}
}
