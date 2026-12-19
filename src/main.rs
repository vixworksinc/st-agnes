// No console window behind the game in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod gameplay;
mod hospital;
mod journey;
mod maps;
mod mods;
mod multiplayer;
mod outside;
mod photo;
mod render;
mod scenery;
mod shots;
mod ui;
mod world;

// Re-export grouped modules at the crate root so `crate::guard::..` paths keep working.
use crate::ui::button::Button;
use bevy::{
	diagnostic::FrameTimeDiagnosticsPlugin,
	prelude::*,
	window::{CursorGrabMode, PrimaryWindow}
};
use gameplay::{
	archives, backrooms, bhop, blood, body, characters, customize, endgame, ending, escape, guard, hazards, interact, items,
	lift, party, player, power, pushable, security, severed, shove, slender, story, struggle, viewmodel
};
use multiplayer::{lobby, net, spectate, voice};
use render::{antitile, envmap, facade, film, footage, overgrowth, parallax, sky, textures};
use ui::{credits, hud, loading, lore, minimap, readables, settings, title, tv};

/// Mouse-lock state and look settings, shared by every system that reads input.
#[derive(Resource)]
pub struct Controls {
	pub locked:      bool,
	pub sensitivity: f32,
	/// Set when the run is over (caught or escaped): no moving, looking or interacting.
	pub frozen:      bool,
	/// The opening scene: walking only, no sprint.
	pub walk_only:   bool,
	/// Told to stay where you are (and, if so, down on your knees): looking only.
	pub held:        Option<bool>,
	/// And made to look this way (a yaw), give or take.
	pub gaze:        Option<f32>
}

impl Default for Controls {
	fn default() -> Self {
		Self {
			locked:      false,
			sensitivity: 0.0022,
			frozen:      false,
			walk_only:   false,
			held:        None,
			gaze:        None
		}
	}
}

/// Building a level can hold the window up for some seconds; Windows mustn't grey it out as
/// "not responding" meanwhile (a click would offer to close the game).
#[cfg(windows)]
fn no_ghosting() {
	#[link(name = "user32")]
	extern "system" {
		fn DisableProcessWindowsGhosting();
	}
	// SAFETY: takes nothing, returns nothing, and may be called at any time.
	unsafe { DisableProcessWindowsGhosting() }
}

fn main() {
	#[cfg(windows)]
	no_ghosting();
	// `--acoustics-test`: print what the sound model computes for a hall, a closet and a doorway.
	if std::env::args().any(|a| a == "--acoustics-test") {
		println!("{}", audio::acoustics::report());
		return;
	}
	let boot = settings::Settings::load();
	let shots = std::env::args().any(|a| {
		a == "--shots"
			|| a == "--story-test"
			|| a == "--restart-test"
			|| a == "--tackle-test"
			|| a == "--ambush-test"
			|| a == "--struggle-test"
			|| a == "--alert-test"
			|| a == "--burst-test"
			|| a == "--title-shot"
			|| a == "--climb-test"
			|| a == "--fall-test"
			|| a == "--falldeath-test"
			|| a == "--mods-test"
			|| a == "--settings-shot"
			|| a == "--tp-shot"
			|| a == "--shove-shot"
			|| a == "--net-host"
			|| a == "--net-join"
			|| a == "--ride-test"
			|| a == "--witness-test"
			|| a == "--leave-test" || a == "--reload-test"
			|| a == "--severed-test"
			|| a == "--school-test"
			|| a == "--power-test"
			|| a == "--escape-test"
			|| a == "--guitar-test"
			|| a == "--backrooms-test"
			|| a == "--party-test"
			|| a == "--endgame-test"
			|| a == "--edit"
			|| a == "--edit-shot"
			|| a == "--customize-shot"
			|| a == "--readables-shot"
			|| a == "--slender-test"
	});
	App::new()
		.add_plugins(
			DefaultPlugins
				.set(WindowPlugin {
					primary_window: Some(Window {
						title: "St. Agnes".into(),
						present_mode: boot.present_mode(),
						// One frame waiting for the screen, not two: what you do shows sooner.
						desired_maximum_frame_latency: std::num::NonZero::new(1),
						mode: if shots {
							bevy::window::WindowMode::Windowed
						} else {
							boot.window_mode()
						},
						..default()
					}),
					// The map editor asks before closing with unsaved changes.
					close_when_requested: !maps::editor::active(),
					..default()
				})
				.set(AssetPlugin {
					file_path: std::fs::canonicalize(photo::assets_dir())
						.unwrap_or_else(|_| photo::assets_dir())
						.to_string_lossy()
						.trim_start_matches(r"\\?\")
						.to_string(),
					..default()
				})
		)
		.add_plugins(film::FilmPlugin)
		.add_systems(
			Update,
			render::darkness::follow_ambient.run_if(world::haunted).run_if(journey::not_away)
		)
		.add_plugins(mods::ModsPlugin)
		.add_plugins(credits::CreditsPlugin)
		.add_plugins(tv::TvPlugin)
		// (TAA comes with the default plugins since 0.17.)
		.add_plugins(FrameTimeDiagnosticsPlugin::default())
		.add_systems(Update, fps_probe.run_if(|| std::env::args().any(|a| a == "--fps")))
		.add_systems(Update, fps_strip.run_if(|| std::env::args().any(|a| a == "--fps")))
		.add_systems(Update, window_icon)
		.add_plugins(|app: &mut App| {
			if std::env::args().any(|a| a == "--fps") {
				app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
			}
		})
		.insert_resource(bevy::pbr::DefaultOpaqueRendererMethod::deferred())
		.init_resource::<Controls>()
		.insert_resource(if maps::data::map_arg().is_some() {
			world::MapChoice::Custom
		} else if std::env::args().any(|a| a == "--test") {
			world::MapChoice::Test
		} else if std::env::args().any(|a| a == "--school") {
			world::note_level(world::MapChoice::School);
			world::MapChoice::School
		} else if std::env::args().any(|a| a == "--mall" || a == "--story-test") && !std::env::args().any(|a| a == "--hospital") {
			world::note_level(world::MapChoice::Mall);
			world::MapChoice::Mall
		} else {
			world::MapChoice::Abandoned
		})
		.add_plugins((
			(world::WorldPlugin, maps::school::SchoolPlugin, maps::mall::MallPlugin),
			player::PlayerPlugin,
			viewmodel::ViewmodelPlugin,
			(body::BodyPlugin, shove::ShovePlugin),
			story::StoryPlugin,
			guard::GuardPlugin,
			(sky::SkyPlugin, render::storm::StormPlugin),
			facade::FacadePlugin,
			archives::ArchivesPlugin,
			items::ItemsPlugin,
			interact::InteractPlugin,
			hud::HudPlugin,
			shots::ShotsPlugin,
			audio::AudioPlugin,
			(
				settings::SettingsPlugin,
				footage::FootagePlugin,
				antitile::AntiTilePlugin,
				(security::SecurityPlugin, severed::SeveredPlugin),
				minimap::MinimapPlugin,
				pushable::PushablePlugin,
				struggle::StrugglePlugin,
				hazards::HazardsPlugin,
				(title::TitlePlugin, ui::notes::NotesPlugin),
				lore::LorePlugin,
				loading::LoadingPlugin,
				net::NetPlugin,
				voice::VoicePlugin,
				overgrowth::OvergrowthPlugin,
				ending::EndingPlugin
			)
		))
		.add_plugins(parallax::ParallaxPlugin)
		.add_plugins(power::PowerPlugin)
		.add_plugins(lift::LiftPlugin)
		.add_plugins(party::PartyPlugin)
		.add_plugins(escape::EscapePlugin)
		.add_plugins(backrooms::BackroomsPlugin)
		.add_plugins(endgame::EndgamePlugin)
		.add_plugins(customize::CustomizePlugin)
		.add_plugins(readables::ReadablesPlugin)
		.add_plugins(slender::SlenderPlugin)
		.add_plugins(gameplay::smile::SmilePlugin)
		.add_plugins(gameplay::blood::BloodPlugin)
		.add_plugins(gameplay::guitar::GuitarPlugin)
		.init_resource::<spectate::Watching>()
		.add_plugins(spectate::SpectatePlugin)
		.add_plugins((render::vfx::VfxPlugin, render::gloss::plugin))
		.add_plugins(maps::editor::EditorPlugin)
		.add_plugins(render::zfight::ZFightPlugin)
		.add_plugins(journey::JourneyPlugin)
		.add_systems(Update, cursor_lock)
		.run();
}

/// Click to lock the mouse, Esc (or alt-tab) to release it. [ and ] change sensitivity.
pub fn cursor_lock(
	mut windows: Query<(&Window, &mut bevy::window::CursorOptions), With<PrimaryWindow>>,
	mouse: Res<ButtonInput<MouseButton>>,
	keys: Res<ButtonInput<KeyCode>>,
	mut controls: ResMut<Controls>,
	menu: Res<settings::Menu>,
	buttons: Query<&Interaction, With<Button>>,
	title: Res<title::Title>,
	mods: Res<mods::Mods>,
	customizer: Res<customize::Customizer>,
	journal: Res<readables::Journal>
) {
	let Ok((window, mut cursor)) = windows.single_mut() else { return };
	if std::env::args().any(|a| {
		a == "--shots"
			|| a == "--story-test"
			|| a == "--burst-test"
			|| a == "--climb-test"
			|| a == "--fall-test"
			|| a == "--falldeath-test"
			|| a == "--title-shot"
			|| a == "--tp-shot"
			|| a == "--net-host"
			|| a == "--net-join"
			|| a == "--ride-test"
			|| a == "--witness-test"
			|| a == "--leave-test" || a == "--reload-test"
			|| a == "--severed-test"
			|| a == "--school-test"
			|| a == "--power-test"
			|| a == "--escape-test"
			|| a == "--guitar-test"
			|| a == "--backrooms-test"
			|| a == "--party-test"
			|| a == "--endgame-test"
			|| a == "--edit"
			|| a == "--edit-shot"
			|| a == "--customize-shot"
			|| a == "--readables-shot"
			|| a == "--slender-test"
	}) {
		return;
	}

	let in_menu = menu.settings_open || mods.open || customizer.open || journal.open || settings::over_button(&buttons);
	let lock = if !controls.locked && !in_menu && !title.on && mouse.just_pressed(MouseButton::Left) && window.focused {
		Some(true)
	} else if controls.locked && ((keys.just_pressed(KeyCode::Escape) && !readables::reading()) || !window.focused) {
		Some(false)
	} else {
		None
	};
	if let Some(lock) = lock {
		cursor.grab_mode = if lock {
			CursorGrabMode::Locked
		} else {
			CursorGrabMode::None
		};
		cursor.visible = !lock;
		controls.locked = lock;
	}
}

/// `--fps`: average frame rate outside at the start (4-9 s), then in the floor-2
/// hall (12-17 s), then at the guard room's monitors (20-25 s), logged; then quits.
fn fps_probe(
	time: Res<Time>,
	diag: Res<bevy::diagnostic::DiagnosticsStore>,
	mut player: ResMut<player::Player>,
	mut story: ResMut<story::Story>,
	mut acc: Local<(f32, u32, f32, u32, f32, u32)>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	let fps = diag
		.get(&FrameTimeDiagnosticsPlugin::FPS)
		.and_then(|d| d.value())
		.unwrap_or(0.0) as f32;
	if t > 10.0 {
		player.pos = Vec3::new(-8.0, maps::extension::LEVEL * 2.0, -6.0);
		player.yaw = -2.5;
	}
	if t > 17.0 {
		player.pos = Vec3::new(-25.0, maps::extension::LEVEL * 2.0, -3.6);
		player.yaw = 0.0;
	}
	if (20.0..25.0).contains(&t) {
		acc.4 += fps;
		acc.5 += 1;
	}
	if (4.0..9.0).contains(&t) {
		acc.0 += fps;
		acc.1 += 1;
	}
	if (12.0..17.0).contains(&t) {
		acc.2 += fps;
		acc.3 += 1;
	}
	if t > 25.0 {
		info!(
			"fps-probe outside {:.0} inside {:.0} at the monitors {:.0}",
			acc.0 / acc.1.max(1) as f32,
			acc.2 / acc.3.max(1) as f32,
			acc.4 / acc.5.max(1) as f32
		);
		// What each pass costs the graphics card, dearest first.
		let mut passes: Vec<(f64, String)> = diag
			.iter()
			.filter(|d| d.path().as_str().ends_with("elapsed_gpu"))
			.filter_map(|d| Some((d.average()?, d.path().to_string())))
			.collect();
		passes.sort_by(|a, b| b.0.total_cmp(&a.0));
		for (ms, pass) in passes.iter().take(30) {
			info!("fps-probe {ms:.2} ms {pass}");
		}
		exit.write(AppExit::Success);
	}
}

/// The game's icon on the window and the taskbar (the exe's own icon is put in
/// by build.rs).
fn window_icon(
	// The windows live on the main thread (since 0.17, in a thread-local).
	_main: bevy::ecs::system::NonSendMarker,
	mut done: Local<bool>
) {
	if *done || bevy::winit::WINIT_WINDOWS.with_borrow(|w| w.windows.is_empty()) {
		return;
	}
	*done = true;
	let path = crate::photo::assets_dir().join("icon.png");
	let Some(img) = crate::photo::load_image(&path, true) else {
		return;
	};
	let (w, h) = (img.width(), img.height());
	let Some(data) = img.data.clone() else { return };
	let Ok(icon) = winit::window::Icon::from_rgba(data[..(w * h * 4) as usize].to_vec(), w, h) else {
		return;
	};
	bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
		for win in windows.windows.values() {
			win.set_window_icon(Some(icon.clone()));
		}
	});
}

/// `--fps` with FPS_OFF="a,b": switch effects off to see what each one costs.
fn fps_strip(
	mut commands: Commands,
	cam: Query<Entity, With<player::WorldCamera>>,
	mut dir: Query<&mut DirectionalLight>,
	mut spots: Query<&mut SpotLight>,
	mut points: Query<&mut PointLight>,
	mut meshes: Query<(&mut Visibility, &GlobalTransform), With<Mesh3d>>,
	mut done: Local<bool>,
	time: Res<Time>,
	mh: Query<(&Mesh3d, &GlobalTransform)>,
	mut knobs: (
		Query<(Entity, &bevy::camera::primitives::Aabb, &GlobalTransform), With<Mesh3d>>,
		Query<&mut bevy::light::CascadeShadowConfig>,
		ResMut<bevy::light::DirectionalLightShadowMap>,
		Query<&mut bevy::light::VolumetricFog>
	),
	casters: Query<(), (With<Mesh3d>, With<bevy::light::NotShadowCaster>)>
) {
	if *done || time.elapsed_secs() < 2.0 {
		return;
	}
	*done = true;
	let off = std::env::var("FPS_OFF").unwrap_or_default();
	let has = |k: &str| off.split(',').any(|s| s == k);
	for e in &cam {
		let mut c = commands.entity(e);
		if has("vfog") {
			c.remove::<bevy::light::VolumetricFog>();
		}
		if has("ssr") {
			c.remove::<bevy::pbr::ScreenSpaceReflections>();
		}
		if has("dof") {
			c.remove::<bevy::post_process::dof::DepthOfField>();
		}
		if has("ssao") {
			c.remove::<bevy::pbr::ScreenSpaceAmbientOcclusion>();
		}
		if has("taa") {
			c.remove::<bevy::anti_alias::taa::TemporalAntiAliasing>();
		}
		if has("film") {
			c.remove::<film::FilmUniform>();
		}
		if has("bloom") {
			c.remove::<bevy::post_process::bloom::Bloom>();
		}
	}
	if has("c3") || has("c2") {
		for mut c in &mut knobs.1 {
			*c = bevy::light::CascadeShadowConfigBuilder {
				num_cascades:            if has("c2") { 2 } else { 3 },
				minimum_distance:        0.1,
				first_cascade_far_bound: 8.0,
				maximum_distance:        60.0,
				overlap_proportion:      0.25
			}
			.build();
		}
	}
	if has("hard") {
		for mut d in &mut dir {
			d.soft_shadow_size = None;
		}
	}
	for mut f in &mut knobs.3 {
		if has("vf32") {
			f.step_count = 32;
		}
		if has("vf16") {
			f.step_count = 16;
		}
	}
	if has("m2k") {
		knobs.2.size = 2048;
	}
	if has("tiny") {
		let mut k = 0;
		for (e, a, t) in &knobs.0 {
			if (Vec3::from(a.half_extents) * t.scale()).max_element() < 0.35 {
				commands.entity(e).insert(bevy::light::NotShadowCaster);
				k += 1;
			}
		}
		info!("fps-strip: {k} tiny");
	}
	if has("sun") {
		for mut d in &mut dir {
			d.shadow_maps_enabled = false;
		}
	}
	if has("lights") {
		for mut s in &mut spots {
			s.shadow_maps_enabled = false;
		}
		for mut p in &mut points {
			p.shadow_maps_enabled = false;
		}
	}
	if has("far") {
		for (mut v, t) in &mut meshes {
			if t.translation().xz().length() > 150.0 {
				*v = Visibility::Hidden;
			}
		}
	}
	let n = meshes.iter().count();
	info!("fps-strip: off [{off}], {n} meshes");
	let mut by: std::collections::HashMap<AssetId<Mesh>, (u32, Vec3)> = default();
	for (m, t) in &mh {
		let e = by.entry(m.id()).or_insert((0, t.translation()));
		e.0 += 1;
	}
	let mut v: Vec<_> = by.into_iter().collect();
	v.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
	let sc = mh.iter().count() - casters.iter().count();
	info!("fps-strip: {} distinct meshes, {} shadow casters", v.len(), sc);
	for (id, (c, p)) in v.iter().take(25) {
		info!("fps-strip: {c} x {id:?} e.g. at {p:.1}");
	}
}
