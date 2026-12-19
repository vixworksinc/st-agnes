//! The customisation screen: a panel of tabs and controls on the left, a live 3D
//! preview on the right that flies in on whatever is being edited.

use crate::ui::button::Button;
use bevy::{asset::RenderAssetUsages, core_pipeline::tonemapping::Tonemapping, input::mouse::AccumulatedMouseMotion, input::mouse::AccumulatedMouseScroll, prelude::*, camera::ClearColorConfig, camera::Exposure, render::render_resource::Extent3d, render::render_resource::TextureDimension, render::render_resource::TextureFormat, render::render_resource::TextureUsages, camera::visibility::RenderLayers, ui::FocusPolicy, window::PrimaryWindow};

use super::{
	camera::{self, Focus, Rig},
	figure::spawn_figure,
	layout::{Control, Tab, TABS},
	presets,
	schema::{Hue, *},
	skeleton::Dims,
	store,
	widgets::*,
	Look
};
use crate::{
	body::{Gait, Part, PoseIn},
	hud::{Face, DIM, TEXT},
	ui::slider::{self, Slider}
};

pub const IMG: (u32, u32) = (840, 720);
const LAYER: usize = 5;

#[derive(Resource)]
pub struct Customizer {
	pub open:         bool,
	tab:              Tab,
	hue:              Hue,
	status:           String,
	rig:              Rig,
	pin:              Option<(Focus, f32)>,
	rebuild:          bool,
	rebuild_swatches: bool,
	preset:           usize,
	saved:            Vec<String>,
	saved_at:         usize,
	image:            Handle<Image>,
	dirty:            Option<f32>,
	press:            f32
}

impl Default for Customizer {
	fn default() -> Self {
		Customizer {
			open:             false,
			tab:              Tab::Body,
			hue:              Hue::Primary(Slot::Jacket),
			status:           String::new(),
			rig:              Rig::default(),
			pin:              None,
			rebuild:          true,
			rebuild_swatches: true,
			preset:           0,
			saved:            Vec::new(),
			saved_at:         0,
			image:            Handle::default(),
			dirty:            None,
			press:            0.0
		}
	}
}

#[derive(Component)]
struct CustomRoot;
#[derive(Component)]
struct PreviewCam;
#[derive(Component)]
struct PreviewStuff;

pub fn plugin(app: &mut App) {
	app.init_resource::<Customizer>()
		.add_systems(Startup, setup_preview)
		.add_systems(
			Update,
			(lifecycle, tab_rows, clicks, sliders, texts, autosave, pane_input)
				.chain()
				.after(slider::drag)
				.before(slider::visuals)
		)
		.add_systems(PostUpdate, preview.before(TransformSystems::Propagate))
		.add_systems(Update, beam_colour)
		.add_systems(
			Update,
			shot.run_if(|| std::env::args().any(|a| a == "--customize-shot"))
		);
}

// ---- the preview scene ----------------------------------------------------------

fn setup_preview(
	mut commands: Commands,
	mut images: ResMut<Assets<Image>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut cz: ResMut<Customizer>
) {
	let mut image = Image::new_fill(
		Extent3d {
			width:                 IMG.0,
			height:                IMG.1,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		&[0, 0, 0, 255],
		TextureFormat::Bgra8UnormSrgb,
		RenderAssetUsages::default()
	);
	image.texture_descriptor.usage =
		TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
	cz.image = images.add(image);
	let layers = RenderLayers::layer(LAYER);
	commands.spawn((
		PreviewCam,
		PreviewStuff,
		Camera3d::default(),
		Camera {
			order: -10,
			is_active: false,
			clear_color: ClearColorConfig::Custom(Color::srgb(0.045, 0.05, 0.06)),
			..default()
		},
		bevy::camera::RenderTarget::from(cz.image.clone()),
		Exposure { ev100: 9.8 },
		Tonemapping::TonyMcMapface,
		Msaa::Off,
		// The game renders deferred (see main.rs): every camera needs these.
		bevy::core_pipeline::prepass::DepthPrepass,
		bevy::core_pipeline::prepass::DeferredPrepass,
		Transform::from_xyz(0.0, 1.0, 4.0),
		layers.clone()
	));
	// A key light, a cool rim from behind and a low fill: the figure reads as solid.
	for (pos, lm, col) in [
		(Vec3::new(1.8, 2.6, 2.6), 1_300_000.0, Color::srgb(1.0, 0.95, 0.88)),
		(Vec3::new(-2.4, 2.2, -2.4), 800_000.0, Color::srgb(0.6, 0.75, 1.0)),
		(Vec3::new(-1.6, 0.6, 2.2), 450_000.0, Color::srgb(1.0, 0.8, 0.7))
	] {
		commands.spawn((
			PreviewStuff,
			PointLight {
				intensity: lm,
				color: col,
				range: 20.0,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_translation(pos),
			layers.clone()
		));
	}
	let floor = mats.add(StandardMaterial {
		base_color: Color::srgb(0.1, 0.1, 0.11),
		perceptual_roughness: 0.5,
		metallic: 0.3,
		..default()
	});
	commands.spawn((
		PreviewStuff,
		Mesh3d(meshes.add(Cylinder::new(0.75, 0.04))),
		MeshMaterial3d(floor),
		Transform::from_xyz(0.0, -0.02, 0.0),
		layers
	));
}

#[derive(Default)]
struct Built {
	look:  Option<Appearance>,
	parts: Vec<(Part, Entity)>,
	gait:  Gait,
	t:     f32,
	focus: Option<Focus>
}

#[allow(clippy::too_many_arguments)]
fn preview(
	time: Res<Time>,
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	look: Res<Look>,
	mut cz: ResMut<Customizer>,
	mut built: Local<Built>,
	mut cam: Query<(&mut Camera, &mut Transform, &mut Projection), With<PreviewCam>>,
	mut tf: Query<&mut Transform, Without<PreviewCam>>,
	hovered: Query<(&Interaction, &FocusOn)>
) {
	let Ok((mut camera, mut ct, mut proj)) = cam.single_mut() else {
		return;
	};
	if camera.is_active != cz.open {
		camera.is_active = cz.open;
	}
	if !cz.open {
		return;
	}
	let dt = time.delta_secs().min(0.05);
	if built.look.as_ref() != Some(&look.0) {
		for (_, e) in built.parts.drain(..) {
			commands.entity(e).despawn();
		}
		built.parts = spawn_figure(
			&mut commands,
			&mut meshes,
			&mut mats,
			&look.0,
			RenderLayers::layer(LAYER)
		);
		built.look = Some(look.0.clone());
	}
	// Where the camera should be: what the pointer is over, a moment ago what it
	// changed, otherwise the open tab.
	let hover = hovered.iter().find(|(i, _)| **i != Interaction::None).map(|(_, f)| f.0);
	if let Some((_, t)) = &mut cz.pin {
		*t -= dt;
	}
	if cz.pin.is_some_and(|(_, t)| t <= 0.0) {
		cz.pin = None;
	}
	let focus = hover.or(cz.pin.map(|(f, _)| f)).unwrap_or(cz.tab.focus());
	// Turn to face a new part straight away (the turntable is for idling).
	if built.focus != Some(focus) {
		built.focus = Some(focus);
		if camera::preferred_yaw(focus).is_some() {
			cz.rig.idle = camera::IDLE_AFTER + 0.01;
		}
	}
	let dims = Dims::from(&look.0);
	// The pose: standing, the torch held out, the head turned to the viewer.
	built.t += dt;
	let eye_h = dims.eye_height() + (built.t * 1.6).sin() * 0.002;
	let head = Vec3::new(0.0, eye_h, 0.0);
	// (The head follows where the camera was a frame ago.)
	let (yaw, pitch) = super::ik::look_at_clamped(head, cz.rig.eye().0, 0.0, 0.9, 0.45);
	let torch = Transform::from_translation(head).with_rotation(super::ik::look_rotation(-0.12, -0.18));
	let rig = crate::body::Rig {
		dims,
		ground: &|_| Some(0.0),
		head_look: Some(super::ik::look_rotation(yaw, pitch)),
		// Both hands on the torch, the way you hold it filming.
		off_hand: Some(torch.transform_point(Vec3::new(-0.02, -0.22, -0.36))),
		hands_up: 0.0
	};
	let p = PoseIn {
		pos: Vec3::ZERO,
		height: 1.75,
		on_ground: true,
		..default()
	};
	let mut gait = built.gait.clone();
	let posed = crate::body::solve_with(&torch, &p, &mut gait, dt, &rig);
	built.gait = gait;
	for (part, e) in &built.parts {
		if let (Some((_, t)), Ok(mut tr)) = (posed.iter().find(|(pp, _)| pp == part), tf.get_mut(*e)) {
			*tr = *t;
		}
	}
	// Fly to the part being edited, aimed at where it actually is in the pose.
	let at = |part: Part| {
		posed
			.iter()
			.find(|(p, _)| *p == part)
			.map(|(_, t)| t.translation)
			.unwrap_or(head)
	};
	let joints = camera::Joints {
		head:  at(Part::HeadRoot),
		chest: at(Part::ChestRoot),
		hips:  at(Part::Pelvis),
		hands: [at(Part::HandRoot(false)), at(Part::HandRoot(true))],
		feet:  [at(Part::FootRoot(false)), at(Part::FootRoot(true))]
	};
	let mut shot = camera::shot_for(focus, dims.scale);
	shot.target = camera::anchor_for(focus, &joints, dims.scale);
	cz.rig.update(shot, camera::preferred_yaw(focus), dt);
	let (eye, rot) = cz.rig.eye();
	*ct = Transform::from_translation(eye).with_rotation(rot);
	if let Projection::Perspective(p) = &mut *proj {
		p.fov = cz.rig.fov.to_radians();
	}
}

// ---- the panel -------------------------------------------------------------------

fn lifecycle(
	mut commands: Commands,
	mut cz: ResMut<Customizer>,
	look: Res<Look>,
	root: Query<Entity, With<CustomRoot>>,
	keys: Res<ButtonInput<KeyCode>>
) {
	if cz.open && keys.just_pressed(KeyCode::Escape) {
		cz.open = false;
		store::save(&look.0);
	}
	if cz.open && root.is_empty() {
		cz.saved = store::list_presets();
		cz.rebuild = true;
		cz.rebuild_swatches = true;
		spawn_ui(&mut commands, &cz);
	} else if !cz.open {
		for e in &root {
			commands.entity(e).despawn();
		}
	}
}

fn spawn_ui(
	commands: &mut Commands,
	cz: &Customizer
) {
	commands
		.spawn((
			CustomRoot,
			Interaction::default(),
			FocusPolicy::Block,
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(100.0),
				..default()
			},
			BackgroundColor(Color::srgb(0.03, 0.032, 0.038)),
			GlobalZIndex(120)
		))
		.with_children(|root| {
			root.spawn(Node {
				width: Val::Px(480.0),
				height: Val::Percent(100.0),
				flex_direction: FlexDirection::Column,
				padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
				row_gap: Val::Px(3.0),
				..default()
			})
			.with_children(|p| left_panel(p));
			root.spawn((
				PreviewPane,
				Button::default(),
				Node {
					height: Val::Percent(100.0),
					aspect_ratio: Some(IMG.0 as f32 / IMG.1 as f32),
					..default()
				},
				ImageNode::new(cz.image.clone())
			));
		});
}

fn left_panel(p: &mut ChildSpawnerCommands) {
	p.spawn((
		Text::new("CHARACTER"),
		TextFont {
			font_size: FontSize::Px(34.0),
			..default()
		},
		Face::Display,
		TextColor(TEXT)
	));
	p.spawn(Node {
		flex_wrap: FlexWrap::Wrap,
		column_gap: Val::Px(4.0),
		row_gap: Val::Px(4.0),
		margin: UiRect::vertical(Val::Px(4.0)),
		..default()
	})
	.with_children(|t| {
		for tab in TABS {
			button(t, tab.label(), 76.0, 24.0, TabBtn(tab));
		}
	});
	p.spawn((
		PanelBody,
		Node {
			flex_direction: FlexDirection::Column,
			row_gap: Val::Px(2.0),
			min_height: Val::Px(250.0),
			..default()
		}
	));
	picker(p);
	p.spawn(Node {
		align_items: AlignItems::Center,
		column_gap: Val::Px(6.0),
		margin: UiRect::top(Val::Px(6.0)),
		..default()
	})
	.with_children(|r| {
		text(r, "Preset", 14.0, DIM, 56.0);
		button(r, "<", 26.0, 24.0, Action::PresetPrev);
		r.spawn((
			PresetName,
			Text::new(""),
			TextFont {
				font_size: FontSize::Px(14.0),
				..default()
			},
			Face::Semibold,
			TextColor(TEXT),
			Node {
				width: Val::Px(150.0),
				justify_content: JustifyContent::Center,
				..default()
			}
		));
		button(r, ">", 26.0, 24.0, Action::PresetNext);
	});
	p.spawn(Node {
		column_gap: Val::Px(5.0),
		margin: UiRect::top(Val::Px(4.0)),
		..default()
	})
	.with_children(|r| {
		button(r, "Randomize", 92.0, 28.0, Action::Randomize);
		button(r, "Reset", 60.0, 28.0, Action::Reset);
		button(r, "Save preset", 98.0, 28.0, Action::SavePreset);
		button(r, "Load preset", 98.0, 28.0, Action::LoadPreset);
		button(r, "Done", 64.0, 28.0, Action::Done);
	});
	p.spawn((
		StatusLine,
		Text::new(""),
		TextFont {
			font_size: FontSize::Px(13.0),
			..default()
		},
		Face::Italic,
		TextColor(Color::srgb(1.0, 0.85, 0.6))
	));
}

/// Rebuilds the open tab's rows and the colour swatches when they changed.
fn tab_rows(
	mut commands: Commands,
	mut cz: ResMut<Customizer>,
	look: Res<Look>,
	body: Query<Entity, With<PanelBody>>,
	swatches: Query<Entity, With<SwatchRow>>
) {
	if !cz.open {
		return;
	}
	if cz.rebuild {
		if let Ok(b) = body.single() {
			cz.rebuild = false;
			commands.entity(b).despawn_related::<Children>();
			let controls = cz.tab.controls();
			// Keep the picker on a colour that exists on this tab.
			if let Some(Control::Color(h, _)) = controls.iter().find(|c| matches!(c, Control::Color(..))) {
				if !controls
					.iter()
					.any(|c| matches!(c, Control::Color(x, _) if *x == cz.hue))
				{
					cz.hue = *h;
				}
			}
			commands.entity(b).with_children(|p| {
				for c in controls {
					control_row(p, c, &look.0);
				}
			});
			cz.rebuild_swatches = true;
		}
	}
	if cz.rebuild_swatches {
		if let Ok(s) = swatches.single() {
			cz.rebuild_swatches = false;
			commands.entity(s).despawn_related::<Children>();
			let hue = cz.hue;
			commands.entity(s).with_children(|p| fill_swatches(p, hue));
		}
	}
}

#[allow(clippy::too_many_arguments)]
fn clicks(
	time: Res<Time>,
	mut cz: ResMut<Customizer>,
	mut look: ResMut<Look>,
	tabs: Query<(&Interaction, &TabBtn), Changed<Interaction>>,
	picks: Query<(&Interaction, &PickBtn), Changed<Interaction>>,
	hues: Query<(&Interaction, &HueBtn), Changed<Interaction>>,
	swatches: Query<(&Interaction, &Swatch), Changed<Interaction>>,
	actions: Query<(&Interaction, &Action), Changed<Interaction>>,
	mut buttons: Query<(&Interaction, &mut BackgroundColor), Or<(With<Action>, With<PickBtn>)>>
) {
	if !cz.open {
		return;
	}
	for (i, mut bg) in &mut buttons {
		let want = match i {
			Interaction::Pressed => Color::srgba(0.93, 0.78, 0.5, 0.5),
			Interaction::Hovered => Color::srgba(1.0, 1.0, 1.0, 0.16),
			Interaction::None => BTN
		};
		if bg.0 != want {
			bg.0 = want;
		}
	}
	for (i, t) in &tabs {
		if *i == Interaction::Pressed && cz.tab != t.0 {
			cz.tab = t.0;
			cz.rebuild = true;
		}
	}
	for (i, p) in &picks {
		if *i != Interaction::Pressed {
			continue;
		}
		let n = p.0.options().len() as i32;
		let v = (look.0.choice(p.0) as i32 + p.1).rem_euclid(n) as u8;
		look.0.set_choice(p.0, v);
		look.0.sanitize();
		cz.pin = p.0.focus_hint().map(|f| (f, 1.5));
	}
	for (i, h) in &hues {
		if *i == Interaction::Pressed && cz.hue != h.0 {
			cz.hue = h.0;
			cz.rebuild_swatches = true;
		}
	}
	for (i, s) in &swatches {
		if *i == Interaction::Pressed {
			let hue = cz.hue;
			look.0.set_hue(hue, s.0);
		}
	}
	for (i, a) in &actions {
		if *i == Interaction::Pressed {
			act(*a, &mut cz, &mut look, time.elapsed_secs());
		}
	}
}

trait FocusHint {
	fn focus_hint(self) -> Option<Focus>;
}

impl FocusHint for Choice {
	fn focus_hint(self) -> Option<Focus> {
		Control::Pick(self).focus()
	}
}

fn act(
	a: Action,
	cz: &mut Customizer,
	look: &mut Look,
	now: f32
) {
	let name = look.0.name.clone();
	match a {
		Action::Randomize => {
			look.0 = presets::random(
				(now * 1000.0) as u64
					^ std::time::UNIX_EPOCH
						.elapsed()
						.map(|d| d.as_nanos() as u64)
						.unwrap_or(1)
			);
			look.0.name = name;
			cz.status = "Randomised.".into();
		}
		Action::Reset => {
			look.0 = Appearance::default();
			look.0.name = name;
			cz.status = "Back to the stock look.".into();
		}
		Action::PresetPrev | Action::PresetNext => {
			let n = presets::PRESETS.len();
			cz.preset = if a == Action::PresetNext {
				(cz.preset + 1) % n
			} else {
				(cz.preset + n - 1) % n
			};
			look.0 = presets::preset(cz.preset);
			look.0.name = name;
		}
		Action::SavePreset => {
			let n = (1..).find(|n| !cz.saved.contains(&format!("Look {n}"))).unwrap_or(1);
			match store::save_preset(&format!("Look {n}"), &look.0) {
				Some(saved) => {
					cz.status = format!("Saved as {saved}.");
					cz.saved = store::list_presets();
				}
				None => cz.status = "Couldn't save the preset.".into()
			}
		}
		Action::LoadPreset => {
			cz.saved = store::list_presets();
			if cz.saved.is_empty() {
				cz.status = "No saved presets yet: press Save preset first.".into();
			} else {
				cz.saved_at = (cz.saved_at + 1) % cz.saved.len();
				let n = cz.saved[cz.saved_at].clone();
				if let Some(mut l) = store::load_preset(&n) {
					l.name = name;
					look.0 = l;
					cz.status = format!("Loaded {n}.");
				}
			}
		}
		Action::Done => {
			cz.open = false;
			store::save(&look.0);
		}
	}
	look.0.sanitize();
}

/// Sliders <-> the character: one the user moved writes its value, otherwise it follows.
fn sliders(
	mut cz: ResMut<Customizer>,
	mut look: ResMut<Look>,
	mut params: Query<(&mut Slider, &ParamSlider, &FocusOn)>,
	mut rgb: Query<(&mut Slider, &RgbSlider), Without<ParamSlider>>
) {
	if !cz.open {
		return;
	}
	for (mut s, p, f) in &mut params {
		if s.moved {
			s.moved = false;
			look.0.set(p.0, s.value);
			cz.pin = Some((f.0, 1.5));
		} else if !s.dragging {
			let v = look.0.get(p.0);
			if (s.value - v).abs() > 1e-6 {
				s.value = v;
			}
		}
	}
	let hue = cz.hue;
	let cur = look.0.hue(hue);
	for (mut s, c) in &mut rgb {
		if s.moved {
			s.moved = false;
			let mut n = cur;
			n[c.0] = s.value;
			look.0.set_hue(hue, n);
		} else if !s.dragging && (s.value - cur[c.0]).abs() > 1e-6 {
			s.value = cur[c.0];
		}
	}
}

#[allow(clippy::too_many_arguments)]
fn texts(
	cz: Res<Customizer>,
	look: Res<Look>,
	mut values: Query<
		(&ParamValue, &mut Text),
		(
			Without<PickValue>,
			Without<HueTitle>,
			Without<StatusLine>,
			Without<PresetName>
		)
	>,
	mut picks: Query<
		(&PickValue, &mut Text),
		(
			Without<ParamValue>,
			Without<HueTitle>,
			Without<StatusLine>,
			Without<PresetName>
		)
	>,
	mut misc: Query<
		(&mut Text, Option<&HueTitle>, Option<&StatusLine>, Option<&PresetName>),
		(Without<ParamValue>, Without<PickValue>)
	>,
	mut hues: Query<(&HueBtn, &mut BackgroundColor, &mut BorderColor), Without<TabBtn>>,
	mut tabs: Query<(&TabBtn, &mut BackgroundColor), Without<HueBtn>>
) {
	if !cz.open {
		return;
	}
	for (v, mut t) in &mut values {
		let s = v.0.show(look.0.get(v.0));
		if t.0 != s {
			t.0 = s;
		}
	}
	for (v, mut t) in &mut picks {
		let s = v.0.options()[look.0.choice(v.0) as usize % v.0.options().len()].to_string();
		if t.0 != s {
			t.0 = s;
		}
	}
	for (mut t, title, status, preset) in &mut misc {
		let want = if title.is_some() {
			format!("EDITING COLOUR: {}", hue_name(cz.hue))
		} else if status.is_some() {
			cz.status.clone()
		} else if preset.is_some() {
			presets::PRESETS[cz.preset % presets::PRESETS.len()].to_string()
		} else {
			continue;
		};
		if t.0 != want {
			t.0 = want;
		}
	}
	for (h, mut bg, mut border) in &mut hues {
		bg.0 = color(look.0.hue(h.0));
		border.set_all(if h.0 == cz.hue {
			ACCENT
		} else {
			Color::srgba(1.0, 1.0, 1.0, 0.3)
		});
	}
	for (t, mut bg) in &mut tabs {
		bg.0 = if t.0 == cz.tab { BTN_ON } else { BTN };
	}
}

fn hue_name(h: Hue) -> String {
	match h {
		Hue::Skin => "skin".into(),
		Hue::Eyes => "eyes".into(),
		Hue::Hair => "hair".into(),
		Hue::Primary(s) => s.label().to_lowercase(),
		Hue::Secondary(s) => format!("{} trim", s.label().to_lowercase()),
		Hue::Torch => "flashlight".into(),
		Hue::Beam => "beam".into(),
		Hue::PatchColor => "sticker".into()
	}
}

/// Writes the character a moment after the last change.
fn autosave(
	time: Res<Time>,
	mut cz: ResMut<Customizer>,
	look: Res<Look>
) {
	let now = time.elapsed_secs();
	if look.is_changed() && !look.is_added() {
		cz.dirty = Some(now);
	}
	if cz.dirty.is_some_and(|t| now - t > 1.0) {
		cz.dirty = None;
		store::save(&look.0);
	}
}

// ---- mouse on the preview --------------------------------------------------------

/// Drag to orbit, scroll to zoom, click a body part to jump to its tab.
#[allow(clippy::too_many_arguments)]
fn pane_input(
	mut cz: ResMut<Customizer>,
	motion: Res<AccumulatedMouseMotion>,
	scroll: Res<AccumulatedMouseScroll>,
	mouse: Res<ButtonInput<MouseButton>>,
	windows: Query<&Window, With<PrimaryWindow>>,
	pane: Query<(&Interaction, &ComputedNode, &GlobalTransform), With<PreviewPane>>,
	cam: Query<(&Camera, &GlobalTransform), With<PreviewCam>>,
	look: Res<Look>
) {
	let Ok((i, node, gt)) = pane.single() else { return };
	if !cz.open {
		return;
	}
	if *i != Interaction::None && scroll.delta.y != 0.0 {
		cz.rig.scroll(scroll.delta.y);
	}
	if *i == Interaction::Pressed {
		cz.press += motion.delta.length();
		if motion.delta != Vec2::ZERO {
			cz.rig.orbit(-motion.delta.x * 0.008, motion.delta.y * 0.005);
		}
	}
	if !mouse.just_released(MouseButton::Left) {
		return;
	}
	let travel = std::mem::take(&mut cz.press);
	if travel > 6.0 || *i == Interaction::None {
		return;
	}
	let (Ok(w), Ok((camera, cgt))) = (windows.single(), cam.single()) else {
		return;
	};
	let Some(cursor) = w.physical_cursor_position() else {
		return;
	};
	let size = node.size();
	let local = (cursor - (gt.translation().truncate() - size / 2.0)) / size * Vec2::new(IMG.0 as f32, IMG.1 as f32);
	let Ok(ray) = camera.viewport_to_world(cgt, local) else {
		return;
	};
	let dims = Dims::from(&look.0);
	if let Some(f) = camera::pick(ray.origin, *ray.direction, &camera::regions(dims.scale)) {
		cz.tab = Tab::for_focus(f);
		cz.rebuild = true;
		cz.pin = Some((f, 2.0));
	}
}

// ---- --customize-shot --------------------------------------------------------------

/// Opens the customiser, visits each tab and saves a screenshot of it, then quits.
fn shot(
	mut commands: Commands,
	time: Res<Time>,
	mut cz: ResMut<Customizer>,
	mut look: ResMut<Look>,
	mut story: ResMut<crate::story::Story>,
	mut step: Local<usize>,
	mut next: Local<f32>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	if t < 4.0 {
		return;
	}
	if !cz.open && *step == 0 {
		cz.open = true;
		look.0 = presets::preset(1);
		look.0.set(Param::NoseSize, 3.5);
		*next = t + 1.0;
	}
	if t < *next {
		return;
	}
	// Even steps go to a tab, odd steps photograph it after the camera settled.
	let tab = TABS[(*step / 2).min(TABS.len() - 1)];
	if *step / 2 >= TABS.len() {
		exit.write(AppExit::Success);
		return;
	}
	if *step % 2 == 0 {
		cz.tab = tab;
		cz.rebuild = true;
		cz.rig.idle = 0.0;
		*next = t + 2.4;
	} else {
		let name = format!("shots/custom_{}.png", tab.label().to_lowercase());
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(name));
		*next = t + 0.5;
	}
	*step += 1;
}

/// Your own torch beam takes the colour you picked.
fn beam_colour(
	look: Res<Look>,
	mut beams: Query<&mut SpotLight, With<crate::viewmodel::Flashlight>>
) {
	let c = look.0.gear.beam;
	let want = Color::srgb(c[0], c[1], c[2]);
	for mut b in &mut beams {
		if b.color != want {
			b.color = want;
		}
	}
}
