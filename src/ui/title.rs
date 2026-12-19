//! The title screen: a storm coming in over the woods, the camera drifting low round the
//! building you've picked, lightning now and then, all of it through the camcorder. Click to
//! play and it's night, and you're arriving.

use crate::ui::button::Button;
use bevy::{pbr::DistanceFog, prelude::*, camera::Exposure, transform::TransformSystems};

use crate::{player::WorldCamera, sky::SkyMaterial, viewmodel::VmCamera};

pub struct TitlePlugin;

impl Plugin for TitlePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		// Tests and the screenshot tour go straight to the game.
		let on = !std::env::args()
			.skip(1)
			.any(|a| a.starts_with("--") && a != "--fps" && a != "--school" && a != "--mall" && a != "--reload-test" && a != "--no-ssr" && a != "--title-shot");
		app.insert_resource(Title {
			on,
			night: None,
			t: 0.0,
			hidden: Vec::new()
		})
		.add_systems(
			PostUpdate,
			title
				.before(TransformSystems::Propagate)
				.run_if(crate::world::haunted)
		)
		.add_systems(Update, (menu, dress).run_if(crate::world::haunted))
		.add_systems(Update, shot.run_if(|| std::env::args().any(|a| a == "--title-shot")));
	}
}

#[derive(Resource)]
pub struct Title {
	pub on: bool,
	/// The night settings, put back when you click play.
	night:  Option<Night>,
	t:      f32,
	/// What's hidden for the title, and how each was before: some of it wasn't showing anyway.
	hidden: Vec<(Entity, Visibility)>
}

impl Title {
	/// Back to it from a game: the night is taken afresh from the new world.
	pub fn reopen(&mut self) {
		*self = Title {
			on:     true,
			night:  None,
			t:      0.0,
			hidden: Vec::new()
		};
	}
}

struct Night {
	sun:     (f32, Color),
	ambient: (f32, Color),
	fog:     Option<DistanceFog>,
	ev:      f32
}

#[allow(clippy::too_many_arguments)]
fn title(
	time: Res<Time>,
	mut title: ResMut<Title>,
	controls: Res<crate::Controls>,
	mut cam: Query<(&mut Transform, Option<&mut DistanceFog>, Option<&mut Exposure>), With<WorldCamera>>,
	mut vm: Query<&mut bevy::camera::visibility::RenderLayers, (With<VmCamera>, Without<WorldCamera>)>,
	mut sun: Query<&mut DirectionalLight>,
	(mut ambient, storm): (ResMut<GlobalAmbientLight>, Res<crate::render::storm::Storm>),
	mut skies: ResMut<Assets<SkyMaterial>>,
	mut ui: Query<
		(Entity, &mut Visibility),
		(With<Node>, Without<ChildOf>, Without<GlobalZIndex>)
	>,
	mut pause_bg: Query<(&mut BackgroundColor, &mut Node), With<crate::hud::PauseScreen>>
) {
	if !title.on {
		return;
	}
	let Ok((mut t, fog, exposure)) = cam.single_mut() else {
		return;
	};
	let Some(mut light) = sun.iter_mut().max_by(|a, b| a.illuminance.total_cmp(&b.illuminance)) else {
		return;
	};

	if title.night.is_none() {
		title.night = Some(Night {
			sun:     (light.illuminance, light.color),
			ambient: (ambient.brightness, ambient.color),
			fog:     fog.as_deref().cloned(),
			ev:      exposure.as_deref().map(|e| e.ev100).unwrap_or(9.7)
		});
	}

	if controls.locked && !std::env::args().any(|a| a == "--title-shot") {
		// Play: back to the night, and to the player's own eyes.
		title.on = false;
		let n = title.night.take().unwrap();
		light.illuminance = n.sun.0;
		light.color = n.sun.1;
		ambient.brightness = n.ambient.0;
		ambient.color = n.ambient.1;
		if let (Some(mut f), Some(nf)) = (fog, n.fog) {
			*f = nf;
		}
		if let Some(mut e) = exposure {
			e.ev100 = n.ev;
		}
		for (_, m) in skies.iter_mut() {
			m.params.wind.w = 0.0;
		}
		for mut l in &mut vm {
			*l = bevy::camera::visibility::RenderLayers::layer(crate::viewmodel::VM_LAYER);
		}
		for (e, was) in title.hidden.drain(..) {
			if let Ok((_, mut v)) = ui.get_mut(e) {
				*v = was;
			}
		}
		for (mut bg, _) in &mut pause_bg {
			bg.0 = Color::srgba(0.02, 0.02, 0.02, 0.72);
		}
		return;
	}

	// The storm.
	set_storm(storm.flash, &mut light, &mut ambient, fog, exposure);
	for (_, m) in skies.iter_mut() {
		m.params.wind.w = 0.0;
	}
	// The torch camera still draws the menu text; it just shows nothing of the torch.
	for mut l in &mut vm {
		*l = bevy::camera::visibility::RenderLayers::layer(7);
	}
	// Only the title over it: no HUD, and just a soft shade behind the words.
	for (e, mut v) in &mut ui {
		if !title.hidden.iter().any(|(h, _)| *h == e) {
			title.hidden.push((e, *v));
		}
		*v = Visibility::Hidden;
	}
	// The pause menu's buttons have no place on the title.
	for (mut bg, mut n) in &mut pause_bg {
		bg.0 = Color::NONE;
		n.display = Display::None;
	}

	// Slowly round the building, up at the height of the treetops.
	title.t += time.delta_secs();
	drift_camera(&title, &mut t);
}

/// The title's light: the last cold grey of the evening, rain haze, and the lightning.
fn set_storm(
	l: f32,
	light: &mut DirectionalLight,
	ambient: &mut GlobalAmbientLight,
	fog: Option<Mut<DistanceFog>>,
	exposure: Option<Mut<Exposure>>
) {
	light.illuminance = 1_500.0 + 26_000.0 * l;
	light.color = Color::srgb(0.62, 0.74, 1.0);
	ambient.brightness = 120.0 + 700.0 * l;
	ambient.color = Color::srgb(0.5, 0.64, 0.95);
	if let Some(mut f) = fog {
		f.color = Color::srgb(0.035 + 0.22 * l, 0.05 + 0.26 * l, 0.075 + 0.34 * l);
		f.falloff = bevy::pbr::FogFalloff::Exponential { density: 0.011 };
	}
	if let Some(mut e) = exposure {
		e.ev100 = 9.7;
	}
}

/// The camera `title.t` seconds in: low in front of the building, drifting to and fro, the
/// building to the right of the words.
fn drift_camera(
	title: &Title,
	t: &mut Transform
) {
	let a = (title.t * 0.045).sin();
	let (eye, at) = if crate::world::mall() {
		(Vec3::new(3.0 + 8.0 * a, 1.9, -31.0 - 2.0 * a), Vec3::new(-5.0 + 3.0 * a, 5.4, -8.0))
	} else if crate::world::school() {
		(Vec3::new(-2.0 + 9.0 * a, 2.1, -33.5 - 2.0 * a), Vec3::new(-6.5 + 3.0 * a, 4.6, -8.0))
	} else {
		(Vec3::new(17.0 + 8.0 * a, 2.4, -38.0 + 3.0 * a), Vec3::new(4.0 + 4.0 * a, 11.0, -8.0))
	};
	// (Held in somebody's hands.)
	let s = title.t;
	let shake = Vec3::new((s * 0.83).sin() * 0.05, (s * 1.21).sin() * 0.03, 0.0);
	*t = Transform::from_translation(eye + shake).looking_at(at + shake * 0.4, Vec3::Y);
	t.rotate_local_z((s * 0.47).sin() * 0.006);
}

/// `--title-shot`: screenshots of the title at two points round its circle, then exits.
fn shot(
	time: Res<Time>,
	mut commands: Commands,
	mut n: Local<u32>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	for (i, at) in [12.0f32, 22.0, 30.0].into_iter().enumerate() {
		if *n == i as u32 && t > at {
			*n += 1;
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!(
					"shots/title{i}.png"
				)));
		}
	}
	if t > 32.0 {
		exit.write(AppExit::Success);
	}
}

// ---- the menu: name, play alone / host / join ------------------------------------------

#[derive(Component)]
pub(crate) struct MenuRoot;

#[derive(Component, Clone, Copy, PartialEq)]
enum MenuButton {
	Story,
	Name,
	Ip,
	Alone,
	Host,
	Join,
	Customize,
	Quit,
	Hospital,
	School,
	Mall
}

/// A line of the menu: its words slide out and go white under the mouse.
#[derive(Component)]
struct MenuLine;

/// The words of the title itself, and the red ghost behind them.
#[derive(Component)]
struct Glitch {
	x:     f32,
	ghost: bool
}

#[derive(Component)]
struct RecDot;

#[derive(Component)]
struct Clock;

#[derive(Component)]
struct FieldText(MenuButton);

#[derive(Component)]
struct StatusText;

#[derive(Default)]
struct Form {
	name:    String,
	ip:      String,
	focus:   Option<MenuButton>,
	joining: Option<f32>
}

fn name_file() -> std::path::PathBuf {
	std::env::current_exe()
		.ok()
		.and_then(|p| p.parent().map(|d| d.join("name.txt")))
		.unwrap_or_else(|| "name.txt".into())
}

/// Typing into the focused box.
fn type_into_form(
	f: &mut Form,
	keys: &mut MessageReader<bevy::input::keyboard::KeyboardInput>,
	held: &ButtonInput<KeyCode>
) {
	for k in keys.read() {
		if !k.state.is_pressed() {
			continue;
		}
		let Some(which) = f.focus else { continue };
		let s = if which == MenuButton::Name {
			&mut f.name
		} else {
			&mut f.ip
		};
		let max = if which == MenuButton::Name { 16 } else { 40 };
		// Paste: Ctrl+V or Shift+Insert. Spaces and line breaks round a copied code go.
		let ctrl = held.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
		let shift = held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
		if (ctrl && k.key_code == KeyCode::KeyV) || (shift && k.key_code == KeyCode::Insert) {
			if let Some(clip) = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()) {
				for ch in clip.trim().chars().filter(|ch| !ch.is_control()) {
					if s.chars().count() < max {
						s.push(ch);
					}
				}
			}
			continue;
		}
		// Ctrl+Backspace clears the box.
		if ctrl && k.key_code == KeyCode::Backspace {
			s.clear();
			continue;
		}
		if ctrl {
			continue;
		}
		match &k.logical_key {
			bevy::input::keyboard::Key::Backspace => {
				s.pop();
			}
			bevy::input::keyboard::Key::Character(c) => {
				for ch in c.chars().filter(|ch| !ch.is_control()) {
					if s.chars().count() < max {
						s.push(ch);
					}
				}
			}
			bevy::input::keyboard::Key::Tab => {
				f.focus = Some(if which == MenuButton::Name {
					MenuButton::Ip
				} else {
					MenuButton::Name
				})
			}
			_ => {}
		}
	}
}

/// The boxes' text (with a blinking cursor in the focused one) and their outlines.
fn update_fields(
	f: &Form,
	elapsed: f32,
	fields: &mut Query<(&FieldText, &mut Text), Without<StatusText>>,
	boxes: &mut Query<(&MenuButton, &mut BorderColor)>
) {
	let blink = (elapsed * 2.0).fract() < 0.5;
	for (ft, mut t) in fields.iter_mut() {
		let v = if ft.0 == MenuButton::Name { &f.name } else { &f.ip };
		let cursor = if f.focus == Some(ft.0) && blink { "_" } else { " " };
		let shown = if v.is_empty() && f.focus != Some(ft.0) && ft.0 == MenuButton::Ip {
			"type the game code".to_string()
		} else {
			format!("{v}{cursor}")
		};
		if t.0 != shown {
			t.0 = shown;
		}
	}
	for (b, mut c) in boxes.iter_mut() {
		if matches!(b, MenuButton::Name | MenuButton::Ip) {
			c.set_all(if f.focus == Some(*b) {
				Color::srgb(0.95, 0.85, 0.6)
			} else {
				Color::srgba(1.0, 1.0, 1.0, 0.35)
			});
		}
	}
}

#[allow(clippy::too_many_arguments)]
fn menu(
	mut commands: Commands,
	time: Res<Time>,
	title: Res<Title>,
	mut form: Local<Option<Form>>,
	mut keys: MessageReader<bevy::input::keyboard::KeyboardInput>,
	held: Res<ButtonInput<KeyCode>>,
	buttons: Query<(&Interaction, &MenuButton), Changed<Interaction>>,
	mut fields: Query<(&FieldText, &mut Text), Without<StatusText>>,
	mut status: Query<&mut Text, (With<StatusText>, Without<FieldText>)>,
	mut boxes: Query<(&MenuButton, &mut BorderColor)>,
	root: Query<Entity, With<MenuRoot>>,
	mut net: ResMut<crate::net::Net>,
	mut controls: ResMut<crate::Controls>,
	mut windows: Query<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
	mut exit: MessageWriter<AppExit>,
	(mut images, mut customizer, map, mut settings): (
		ResMut<Assets<Image>>,
		ResMut<crate::customize::Customizer>,
		Res<crate::world::MapChoice>,
		ResMut<crate::settings::Menu>
	)
) {
	if !title.on {
		for e in &root {
			commands.entity(e).despawn();
		}
		return;
	}
	let f = form.get_or_insert_with(|| Form {
		name: std::fs::read_to_string(name_file())
			.ok()
			.map(|s| s.trim().chars().take(16).collect())
			.filter(|s: &String| !s.is_empty())
			.unwrap_or_else(|| "Player".into()),
		..default()
	});
	if root.is_empty() {
		spawn_menu(&mut commands, &mut images, f, *map);
		return;
	}

	type_into_form(f, &mut keys, &held);
	update_fields(f, time.elapsed_secs(), &mut fields, &mut boxes);

	let mut say = |s: String, status: &mut Query<&mut Text, (With<StatusText>, Without<FieldText>)>| {
		if let Ok(mut t) = status.single_mut() {
			t.0 = s;
		}
	};
	let mut go = false;
	for (i, b) in &buttons {
		if *i != Interaction::Pressed {
			continue;
		}
		let name = if f.name.trim().is_empty() {
			"Player".to_string()
		} else {
			f.name.trim().to_string()
		};
		match b {
			MenuButton::Name | MenuButton::Ip => f.focus = Some(*b),
			MenuButton::Alone => go = true,
			MenuButton::Customize => customizer.open = true,
			MenuButton::Story => {
				if !crate::journey::on() && f.joining.is_none() {
					crate::journey::set(true);
					settings.level = Some(crate::world::MapChoice::Mall);
					settings.restart = true;
				}
			}
			MenuButton::Hospital | MenuButton::School | MenuButton::Mall => {
				let to = if *b == MenuButton::School {
					crate::world::MapChoice::School
				} else if *b == MenuButton::Mall {
					crate::world::MapChoice::Mall
				} else {
					crate::world::MapChoice::Abandoned
				};
				if (to != *map || crate::journey::on()) && f.joining.is_none() {
					crate::journey::set(false);
					settings.level = Some(to);
					settings.restart = true;
				}
			}
			MenuButton::Quit => {
				exit.write(AppExit::Success);
			}
			MenuButton::Host => match net.host(&name) {
				Ok(_) => go = true,
				Err(e) => say(e, &mut status)
			},
			MenuButton::Join => {
				if f.ip.trim().is_empty() {
					say("Type your friend's game code first.".into(), &mut status);
					f.focus = Some(MenuButton::Ip);
				} else if f.joining.is_none() {
					match net.join(&name, &f.ip) {
						Ok(()) => f.joining = Some(time.elapsed_secs()),
						Err(e) => say(e, &mut status)
					}
				}
			}
		}
		let _ = std::fs::write(name_file(), &name);
	}
	if let Some(t0) = f.joining {
		if net.ready {
			// Their level, if it isn't the one that's up.
			let theirs = net.level();
			if theirs != *map || net.story() != crate::journey::on() {
				crate::journey::set(net.story());
				say("Loading their level...".into(), &mut status);
				settings.level = Some(theirs);
				settings.restart = true;
				return;
			}
			go = true;
		} else if time.elapsed_secs() - t0 > 15.0 {
			say(
				"No game found with that code. Check it, and that your friend is still hosting.".into(),
				&mut status
			);
			f.joining = None;
		} else {
			say(net.status.clone(), &mut status);
		}
	}
	if go {
		f.joining = None;
		if let Ok(mut w) = windows.single_mut() {
			w.grab_mode = bevy::window::CursorGrabMode::Locked;
			w.visible = false;
		}
		controls.locked = true;
	}
}

const RED: Color = Color::srgb(0.78, 0.07, 0.05);
const INK: Color = Color::srgb(0.93, 0.92, 0.88);
const DIM: Color = Color::srgba(0.86, 0.88, 0.9, 0.62);

/// What moves on the title: the lines under the mouse, the flicker of the name, the tape's clock.
#[allow(clippy::type_complexity)]
fn dress(
	time: Res<Time>,
	title: Res<Title>,
	mut lines: Query<(&Interaction, &mut Node, &mut BorderColor, &mut BackgroundColor, &Children), With<MenuLine>>,
	mut inks: Query<&mut TextColor, (Without<Glitch>, Without<RecDot>)>,
	mut words: Query<(&Glitch, &mut Node, &mut TextColor), (Without<MenuLine>, Without<RecDot>)>,
	mut dot: Query<&mut TextColor, (With<RecDot>, Without<Glitch>)>,
	mut clock: Query<&mut Text, With<Clock>>,
	storm: Res<crate::render::storm::Storm>
) {
	if !title.on {
		return;
	}
	let k = 1.0 - (-time.delta_secs() * 14.0).exp();
	for (i, mut n, mut edge, mut bg, kids) in &mut lines {
		let on = *i != Interaction::None;
		let px = if let Val::Px(p) = n.padding.left { p } else { 0.0 };
		let to = if on { 26.0 } else { 14.0 };
		if (px - to).abs() > 0.05 {
			n.padding.left = Val::Px(px + (to - px) * k);
		}
		edge.set_all(if on { RED } else { Color::srgba(0.9, 0.9, 0.9, 0.16) });
		bg.0 = if on { Color::srgba(0.5, 0.03, 0.02, 0.28) } else { Color::NONE };
		for c in kids.iter() {
			if let Ok(mut t) = inks.get_mut(c) {
				t.0 = if on { Color::WHITE } else { INK };
			}
		}
	}
	let t = title.t;
	// A twitch every few seconds, and hard when the lightning goes.
	let hash = |x: f32| ((x * 12.9898).sin() * 43758.547).fract().abs();
	let bad = hash((t * 11.0).floor()) > 0.955 || storm.flash > 0.45;
	for (g, mut n, mut c) in &mut words {
		let jump = if bad { (hash((t * 24.0).floor()) - 0.5) * 22.0 } else { 0.0 };
		n.left = Val::Px(g.x + if g.ghost { jump } else { -jump * 0.25 });
		c.0 = if g.ghost {
			RED.with_alpha(if bad { 0.9 } else { 0.55 })
		} else {
			INK.with_alpha(if bad { 0.82 } else { 1.0 })
		};
	}
	if let Ok(mut c) = dot.single_mut() {
		c.0 = Color::srgba(0.95, 0.1, 0.08, if t.fract() < 0.55 { 1.0 } else { 0.0 });
	}
	if let Ok(mut c) = clock.single_mut() {
		let f = (t * 30.0) as u32;
		c.0 = format!("{:02}:{:02}:{:02}:{:02}", f / 108_000, f / 1800 % 60, f / 30 % 60, f % 30);
	}
}

/// The dark behind the words: thick at the left and along the bottom, clear over the building,
/// with the tape's lines across all of it.
fn shade(images: &mut Assets<Image>) -> Handle<Image> {
	const W: usize = 240;
	const H: usize = 540;
	let mut px = Vec::with_capacity(W * H * 4);
	for y in 0..H {
		for x in 0..W {
			let (u, v) = (x as f32 / W as f32, y as f32 / H as f32);
			let left = (1.0 - u / 0.62).clamp(0.0, 1.0).powf(0.85) * 0.93;
			let ends = ((v - 0.5).abs() * 2.0).powi(4) * 0.6;
			let right = ((u - 0.7) / 0.3).clamp(0.0, 1.0).powi(2) * 0.2;
			let line = if y % 3 == 0 { 0.1 } else { 0.0 };
			let a = 1.0 - (1.0 - left) * (1.0 - ends) * (1.0 - right) * (1.0 - line);
			px.extend([3, 4, 7, (a * 255.0) as u8]);
		}
	}
	images.add(Image::new(
		bevy::render::render_resource::Extent3d {
			width:                 W as u32,
			height:                H as u32,
			depth_or_array_layers: 1
		},
		bevy::render::render_resource::TextureDimension::D2,
		px,
		bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
		bevy::asset::RenderAssetUsages::RENDER_WORLD
	))
}

fn spawn_menu(
	commands: &mut Commands,
	images: &mut Assets<Image>,
	f: &Form,
	map: crate::world::MapChoice
) {
	use crate::hud::Face;
	let tale = crate::journey::on();
	let school = !tale && map == crate::world::MapChoice::School;
	let mall = !tale && map == crate::world::MapChoice::Mall;
	let words = |text: &str, size: f32, face: Face, ink: Color| {
		(
			Text::new(text),
			TextFont {
				font_size: FontSize::Px(size),
				..default()
			},
			face,
			TextColor(ink)
		)
	};
	let fixed = |left: Val, right: Val, top: Val, bottom: Val| Node {
		position_type: PositionType::Absolute,
		left,
		right,
		top,
		bottom,
		..default()
	};
	let line = |p: &mut ChildSpawnerCommands, label: &str, which: MenuButton, w: f32, size: f32| {
		p.spawn((
			Button::default(),
			MenuLine,
			which,
			Node {
				width: Val::Px(w),
				height: Val::Px(size * 1.42),
				align_items: AlignItems::Center,
				padding: UiRect::left(Val::Px(14.0)),
				border: UiRect::left(Val::Px(3.0)),
				..default()
			},
			BorderColor::all(Color::srgba(0.9, 0.9, 0.9, 0.16)),
			BackgroundColor(Color::NONE)
		))
		.with_children(|b| {
			b.spawn(words(label, size, Face::Caption, INK));
		});
	};
	let field = |p: &mut ChildSpawnerCommands, which: MenuButton, text: &str, w: f32| {
		p.spawn((
			Button::default(),
			which,
			Node {
				width: Val::Px(w),
				height: Val::Px(38.0),
				align_items: AlignItems::Center,
				padding: UiRect::horizontal(Val::Px(12.0)),
				border: UiRect::bottom(Val::Px(2.0)),
				overflow: Overflow::clip(),
				..default()
			},
			BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.35)),
			BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5))
		))
		.with_children(|b| {
			b.spawn((FieldText(which), words(text, 19.0, Face::Osd, Color::srgb(0.95, 0.95, 0.9))));
		});
	};
	// One of the two places to go: the one that's up is lit.
	let place = |p: &mut ChildSpawnerCommands, name: &str, what: &str, which: MenuButton, on: bool| {
		p.spawn((
			Button::default(),
			which,
			Node {
				width: Val::Px(222.0),
				height: Val::Px(66.0),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::Center,
				padding: UiRect::left(Val::Px(14.0)),
				border: UiRect::bottom(Val::Px(3.0)),
				..default()
			},
			BorderColor::all(if on { RED } else { Color::srgba(1.0, 1.0, 1.0, 0.14) }),
			BackgroundColor(if on { Color::srgba(0.36, 0.03, 0.02, 0.5) } else { Color::srgba(0.0, 0.0, 0.0, 0.4) })
		))
		.with_children(|b| {
			b.spawn(words(name, 27.0, Face::Caption, if on { Color::WHITE } else { DIM }));
			b.spawn(words(what, 14.0, Face::Osd, if on { Color::srgb(0.95, 0.62, 0.55) } else { DIM }));
		});
	};
	let px = Val::Px;
	let auto = Val::Auto;
	commands
		.spawn((
			MenuRoot,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				..default()
			},
			GlobalZIndex(50)
		))
		.with_children(|p| {
			p.spawn((
				ImageNode::new(shade(images)).with_mode(NodeImageMode::Stretch),
				Node {
					position_type: PositionType::Absolute,
					width: Val::Percent(100.0),
					height: Val::Percent(100.0),
					..default()
				}
			));
			// The camcorder's corners and its writing.
			for (l, t) in [(true, true), (true, false), (false, true), (false, false)] {
				let side = |on: bool| if on { px(28.0) } else { auto };
				let w = |on: bool| if on { px(2.0) } else { px(0.0) };
				p.spawn((
					Node {
						width: px(44.0),
						height: px(44.0),
						border: UiRect::new(w(l), w(!l), w(t), w(!t)),
						..fixed(side(l), side(!l), side(t), side(!t))
					},
					BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.5))
				));
			}
			p.spawn(Node {
				column_gap: px(10.0),
				..fixed(auto, px(52.0), px(46.0), auto)
			})
			.with_children(|r| {
				r.spawn((RecDot, words("O", 24.0, Face::Osd, RED)));
				r.spawn(words("REC", 24.0, Face::Osd, INK));
				r.spawn((Clock, words("00:00:00:00", 24.0, Face::Osd, INK)));
			});
			p.spawn((words("TAPE 03    SP    BATT 41%", 18.0, Face::Osd, DIM), fixed(auto, px(52.0), auto, px(46.0))));
			// The menu.
			p.spawn(Node {
				position_type: PositionType::Absolute,
				left: Val::Percent(6.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				justify_content: JustifyContent::Center,
				row_gap: px(4.0),
				..default()
			})
			.with_children(|p| {
				p.spawn(Node {
					width: px(760.0),
					height: px(138.0),
					..default()
				})
				.with_children(|t| {
					for (x, y, ghost) in [(5.0, 4.0, true), (0.0, 0.0, false)] {
						t.spawn((
							Glitch { x, ghost },
							words("ST. AGNES", 104.0, Face::Display, if ghost { RED.with_alpha(0.55) } else { INK }),
							TextLayout::no_wrap(),
							fixed(px(x), auto, px(y), auto)
						));
					}
				});
				let tag = if tale {
					"ONE VAN.  THREE BUILDINGS.  DON'T ASK WHO'S PAYING."
				} else if mall {
					"WINTERGROVE MALL.  EIGHT TAPES.  THREE OF THEM ON SHIFT."
				} else if school {
					"HOLLOWAY HIGH.  EIGHT PAGES.  HE IS ALREADY INSIDE."
				} else {
					"EVERY FILE.  ONE NIGHT.  DON'T LET HIM HEAR YOU."
				};
				p.spawn((words(tag, 19.0, Face::Osd, Color::srgb(0.88, 0.42, 0.36)), Node {
					margin: UiRect::bottom(px(16.0)),
					..default()
				}));
				p.spawn(Node {
					column_gap: px(8.0),
					margin: UiRect::bottom(px(18.0)),
					..default()
				})
				.with_children(|r| {
					place(r, "STORY MODE", "Drive. Break in. Get out.", MenuButton::Story, tale);
					place(r, "THE HOSPITAL", "Photograph the files", MenuButton::Hospital, !tale && !school && !mall);
					place(r, "THE SCHOOL", "Find eight pages", MenuButton::School, school);
					place(r, "THE MALL", "Find eight tapes", MenuButton::Mall, mall);
				});
				line(p, "PLAY ALONE", MenuButton::Alone, 452.0, 36.0);
				line(p, "HOST CO-OP", MenuButton::Host, 452.0, 36.0);
				line(p, "CUSTOMIZE", MenuButton::Customize, 452.0, 36.0);
				line(p, "QUIT", MenuButton::Quit, 452.0, 36.0);
				p.spawn(Node {
					column_gap: px(22.0),
					margin: UiRect::top(px(20.0)),
					..default()
				})
				.with_children(|r| {
					let col = || Node {
						flex_direction: FlexDirection::Column,
						row_gap: px(6.0),
						..default()
					};
					r.spawn(col()).with_children(|c| {
						c.spawn(words("YOUR NAME", 16.0, Face::Osd, DIM));
						field(c, MenuButton::Name, &f.name, 196.0);
					});
					r.spawn(col()).with_children(|c| {
						c.spawn(words("GOT A FRIEND'S CODE?", 16.0, Face::Osd, DIM));
						c.spawn(Node {
							column_gap: px(8.0),
							..default()
						})
						.with_children(|j| {
							field(j, MenuButton::Ip, "", 214.0);
							line(j, "JOIN", MenuButton::Join, 96.0, 27.0);
						});
					});
				});
				p.spawn((
					StatusText,
					words("", 17.0, Face::Osd, Color::srgb(1.0, 0.82, 0.55)),
					Node {
						margin: UiRect::top(px(6.0)),
						min_height: px(22.0),
						max_width: px(560.0),
						..default()
					}
				));
				p.spawn((
					words(
						"Hosting gives you a 5-letter code, top right in the game. In co-op your mic is open to anyone near you: M mutes it. B turns your radio on, hold V to talk.",
						15.0,
						Face::Osd,
						DIM
					),
					Node {
						max_width: px(520.0),
						..default()
					}
				));
			});
		});
}
