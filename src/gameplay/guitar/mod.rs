//! Easter egg: a plastic toy guitar controller left leaning against the desk in
//! the guard's station (the security office, floor 2). Look at it and press E and a
//! full-screen rhythm game opens: five coloured lanes, three songs charted and
//! synthesised in code (chart.rs, synth.rs), timing windows and streaks (judge.rs,
//! score.rs), the screens (ui.rs) and the glue (systems.rs).
//!
//! Safety: it can't be picked up while the guard is after you, is chasing you or
//! has you; while you play he is stunned where he stands and you can't move. Esc
//! puts the guitar down at any time. Local only: not while anyone else is in the
//! game.
//!
//! Keys: lanes A S D F G (or 1 2 3 4 5, or the arrow keys for the first four and
//! Right Ctrl for orange); tap the key at the right moment, or hold frets and
//! strum with Space/Enter. Tab or Backspace: star power. `,` and `.` on the song
//! list: audio latency calibration (saved).
//!
//! `--guitar-test`: opens it and plays a scripted run, saving screenshots to shots/.

use bevy::prelude::*;

use crate::world::Aabb;

mod bottleneck;
pub mod chart;
pub mod judge;
pub mod score;
mod song;
mod synth;
mod systems;
mod test;
mod ui;

pub use systems::{stems, Run};

pub struct GuitarPlugin;

impl Plugin for GuitarPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		bevy::audio::AddAudioSource::add_audio_source::<song::Song>(app);
		app.init_resource::<Guitar>()
			.add_systems(Startup, (spawn_prop, systems::load_latency))
			.add_systems(
				Update,
				(
					test::run.run_if(|| std::env::args().any(|a| a == "--guitar-test")),
					systems::pickup
						.after(crate::interact::interact)
						.run_if(not(crate::world::school)),
					put_away.run_if(resource_changed::<crate::world::MapChoice>),
					systems::drive.after(crate::cursor_lock),
					(
						ui::gems,
						ui::lines,
						ui::frets,
						ui::sils,
						ui::shimmer,
						ui::meters,
						ui::hud,
						ui::stars
					)
				)
					.chain()
			);
	}
}

/// Where the guitar is hidden, for the docs and for anyone who wants to move it:
/// the floor in front of the desk in the security office (floor 2, the north-east
/// wing room: the guard's station), leaning on the desk's front. Feet position.
pub fn hiding_place() -> (&'static str, Vec3) {
	(
		"Security office (the guard's station), floor 2, leaning on the desk",
		Vec3::new(-27.2, crate::maps::extension::CONTROL_ROOM.min.y + 0.5, -6.62)
	)
}

/// The box the crosshair has to hit to pick it up.
pub fn bounds() -> Aabb {
	Aabb::from_center_size(hiding_place().1 + Vec3::Y * 0.5, Vec3::new(0.5, 1.1, 0.45))
}

#[derive(Component)]
pub struct Prop;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Screen {
	#[default]
	Off,
	Menu,
	Play,
	Result
}

#[derive(Resource)]
pub struct Guitar {
	pub screen:     Screen,
	/// Song picked on the list.
	pub sel:        usize,
	/// How late the sound reaches you, milliseconds; both the notes and your hits
	/// are judged this much later than the clock.
	pub latency_ms: i32,
	pub run:        Option<Run>,
	/// Best score per song this session.
	pub best:       [u32; chart::SONGS.len()],
	pub root:       Option<Entity>,
	pub scale:      f32,
	/// Screen needs rebuilding.
	pub dirty:      bool,
	/// Seconds since the screen opened (for little animations).
	pub age:        f32
}

impl Default for Guitar {
	fn default() -> Self {
		Guitar {
			screen:     Screen::Off,
			sel:        0,
			latency_ms: 0,
			run:        None,
			best:       [0; chart::SONGS.len()],
			root:       None,
			scale:      1.0,
			dirty:      false,
			age:        0.0
		}
	}
}

/// It stays at the hospital.
fn put_away(mut prop: Query<&mut Visibility, With<Prop>>) {
	for mut v in &mut prop {
		*v = if crate::world::school() { Visibility::Hidden } else { Visibility::default() };
	}
}

/// The toy: a red plastic Strat-alike with five coloured fret buttons, a strum bar
/// and a strap, leaning against the desk.
fn spawn_prop(
	mut commands: Commands,
	map: Res<crate::world::MapChoice>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	if *map != crate::world::MapChoice::Abandoned {
		return;
	}
	let (_, feet) = hiding_place();
	let mut plastic = |c: Color, glow: f32| {
		mats.add(StandardMaterial {
			base_color: c,
			emissive: c.to_linear() * glow,
			perceptual_roughness: 0.3,
			reflectance: 0.6,
			..default()
		})
	};
	let body = plastic(Color::srgb(0.72, 0.05, 0.07), 0.0);
	let dark = plastic(Color::srgb(0.04, 0.04, 0.05), 0.0);
	let cream = plastic(Color::srgb(0.85, 0.8, 0.65), 0.0);
	let fret_colours = [
		Color::srgb(0.1, 0.9, 0.2),
		Color::srgb(0.95, 0.1, 0.1),
		Color::srgb(0.98, 0.88, 0.1),
		Color::srgb(0.15, 0.4, 1.0),
		Color::srgb(1.0, 0.5, 0.05)
	];
	let part = |meshes: &mut Assets<Mesh>, size: Vec3| Mesh3d(meshes.add(Cuboid::from_size(size)));
	// Leaning against the desk, which is to the north (-Z): the top tips that way.
	commands
		.spawn((
			Prop,
			Transform::from_translation(feet).with_rotation(Quat::from_rotation_x(-0.2)),
			Visibility::default()
		))
		.with_children(|p| {
			let mut add = |p: &mut ChildSpawnerCommands, size: Vec3, at: Vec3, m: &Handle<StandardMaterial>| {
				p.spawn((
					part(&mut meshes, size),
					MeshMaterial3d(m.clone()),
					Transform::from_translation(at)
				));
			};
			add(p, Vec3::new(0.36, 0.34, 0.05), Vec3::new(0.0, 0.22, 0.0), &body);
			add(p, Vec3::new(0.2, 0.18, 0.05), Vec3::new(0.0, 0.45, 0.0), &body);
			add(p, Vec3::new(0.065, 0.62, 0.035), Vec3::new(0.0, 0.8, 0.0), &cream);
			add(p, Vec3::new(0.1, 0.14, 0.03), Vec3::new(0.0, 1.17, 0.0), &dark);
			// The strum bar and the whammy.
			add(p, Vec3::new(0.13, 0.045, 0.02), Vec3::new(0.0, 0.2, 0.035), &dark);
			add(p, Vec3::new(0.05, 0.05, 0.02), Vec3::new(0.12, 0.3, 0.035), &dark);
			// Five fret buttons up the neck, each a little proud of it.
			for (i, c) in fret_colours.iter().enumerate() {
				let m = plastic(*c, 0.35);
				add(
					p,
					Vec3::new(0.05, 0.028, 0.02),
					Vec3::new(0.0, 0.58 + i as f32 * 0.075, 0.03),
					&m
				);
			}
		});
}
