//! The lift. The shaft of the wing's south-east room runs through all eight floors and
//! the car in it rides between them once the building's mains is live (half the power
//! boxes on). Until then it is the derelict the story knows: jammed doors, a roof hatch,
//! a ladder with its top torn off. The moment the power comes on `build` clears the wreck
//! away and puts in steel doors with a call button and a floor indicator on every floor,
//! and a lit car with a panel of floor buttons.
//!
//! * `logic`: the car as a pure state machine: floors, doors, timing, the failsafes that
//!   keep anyone from being shut in.
//! * `geom`: where the car, doorway and lobby are; the same on every floor.
//! * `build`: the working parts, spawned at the moment the power comes on.
//! * `music` and `sfx`: the synthesised elevator music and the chime, door and motor sounds.
//! * `test`: `--lift-test`.
//!
//! The car is local to each machine (in co-op a teammate's rides are not shown to you).

use std::sync::{Arc, Mutex};

use bevy::{
	audio::{AudioSinkPlayback, Volume},
	prelude::*,
	transform::TransformSystem
};

use crate::{
	interact::Interactable,
	maps::extension::{FLOORS, LEVEL, SH_DOOR, SH_X0, SH_X1, SH_Z0, SH_Z1, X0},
	player::{Player, WorldCamera},
	power::PowerState,
	settings::Settings,
	story::{Outcome, Story, StoryAction, Subtitles},
	world::{Aabb, Colliders, Ladders, MapChoice}
};

pub mod build;
pub mod geom;
pub mod logic;
pub mod music;
pub mod sfx;
mod test;

use build::{gone, CarBound};
use geom::*;
use logic::{Car, Event, Input};
use sfx::LiftSounds;

/// The root the car's parts hang from.
#[derive(Component)]
pub struct CarRoot;

/// What the map builds for the lift (see `maps::extension::elevator`).
#[derive(Resource)]
pub struct Shaft {
	pub car:       Entity,
	/// The car's colliders: index and car-local box (car at the ground floor).
	pub car_cols:  Vec<(usize, Aabb)>,
	/// Hoist cables: entity and their length at the ground floor.
	pub cables:    Vec<(Entity, f32)>,
	/// The derelict bits that go when the lift comes alive, and the colliders among them.
	pub junk:      Vec<Entity>,
	pub junk_cols: Vec<usize>
}

pub struct Mats {
	pub steel: Handle<StandardMaterial>,
	pub plate: Handle<StandardMaterial>,
	pub lit:   Handle<StandardMaterial>,
	pub off:   Handle<StandardMaterial>,
	pub lamp:  Handle<StandardMaterial>,
	pub label: Handle<StandardMaterial>
}

pub struct Landing {
	pub leaves: [Entity; 2],
	pub col:    usize
}

pub struct Built {
	pub mats:       Mats,
	pub landings:   Vec<Landing>,
	pub car_leaves: [Entity; 2],
	pub car_gate:   (usize, Aabb),
	/// The floor indicators: one per floor, then the one in the car.
	pub displays:   Vec<build::Display>,
	pub buttons:    Vec<(Entity, u8)>
}

type TuneSlot = Arc<Mutex<Option<(Vec<f32>, Vec<f32>)>>>;

#[derive(Component)]
struct Tune {
	dark: bool
}

#[derive(Component)]
struct RideHum;

#[derive(Resource)]
pub struct LiftState {
	pub car:    Car,
	pub built:  Option<Built>,
	shown:      usize,
	selected:   u32,
	last_y:     f32,
	slot:       TuneSlot,
	tune_ready: bool,
	/// The ending has the car for itself.
	parked:     bool
}

impl LiftState {
	fn new() -> Self {
		LiftState {
			car:        Car::new(FLOORS, 0),
			built:      None,
			shown:      0,
			selected:   0,
			last_y:     0.0,
			slot:       Arc::new(Mutex::new(None)),
			tune_ready: false,
			parked:     false
		}
	}
}

impl Default for LiftState {
	fn default() -> Self {
		Self::new()
	}
}

pub fn testing() -> bool {
	std::env::args().any(|a| a == "--lift-test")
}

/// The mains is live: at least half of the power boxes are on (always, in the test).
pub fn powered(power: &PowerState) -> bool {
	testing() || (power.total() > 0 && power.count() * 2 >= power.total())
}

pub struct LiftPlugin;

impl Plugin for LiftPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<LiftState>()
			.add_systems(Startup, sfx::make)
			.add_systems(
				Update,
				(fresh, live, drive, tune)
					.chain()
					.after(crate::interact::interact)
					.run_if(resource_equals(MapChoice::Abandoned))
			)
			.add_systems(PreUpdate, carry.run_if(resource_equals(MapChoice::Abandoned)))
			.add_systems(
				PostUpdate,
				shake
					.before(TransformSystem::TransformPropagate)
					.run_if(resource_equals(MapChoice::Abandoned))
			);
		if testing() {
			app.add_systems(Update, test::run.before(drive));
		}
	}
}

/// A new building (first build, restart, hot reload): a new lift.
fn fresh(
	shaft: Option<Res<Shaft>>,
	mut state: ResMut<LiftState>
) {
	if shaft.is_some_and(|s| s.is_changed()) {
		*state = LiftState::new();
	}
}

/// The power is on: the wreck goes and the working lift goes in.
#[allow(clippy::too_many_arguments)]
fn live(
	mut commands: Commands,
	shaft: Option<Res<Shaft>>,
	power: Res<PowerState>,
	mut state: ResMut<LiftState>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut cols: ResMut<Colliders>,
	mut ladders: Option<ResMut<Ladders>>,
	story: Option<Res<crate::story::Elevator>>
) {
	let Some(shaft) = shaft else { return };
	if state.built.is_some() || !powered(&power) {
		return;
	}
	let built = build::go_live(
		&mut commands,
		&mut meshes,
		&mut materials,
		&mut images,
		&mut cols,
		ladders.as_deref_mut(),
		story.as_deref(),
		&shaft
	);
	state.built = Some(built);
	// The music takes a moment to write; it is made off to the side.
	let slot = state.slot.clone();
	std::thread::spawn(move || {
		let bright = music::render(&music::arrangement());
		let dark = music::darken(&bright);
		if let Ok(mut s) = slot.lock() {
			*s = Some((bright, dark));
		}
	});
	info!("lift: the power is on, the lift is working");
}

/// Spatial one-shot with its own fall-off: the emitter sits a metre from your ear in the
/// sound's direction (pan only).
fn play(
	commands: &mut Commands,
	handle: Handle<AudioSource>,
	volume: f32,
	src: Vec3,
	ear: Vec3,
	reach: f32
) {
	let d = src - ear;
	let mut v = volume / (1.0 + (d.length() / reach).powi(2));
	if d.y.abs() > 3.0 {
		v *= 0.3;
	}
	if v < 0.004 {
		return;
	}
	commands.spawn((
		AudioPlayer::new(handle),
		PlaybackSettings::DESPAWN
			.with_spatial(true)
			.with_volume(Volume::Linear(v)),
		Transform::from_translation(ear + d.normalize_or_zero())
	));
}

fn landing_point(floor: usize) -> Vec3 {
	Vec3::new(X0, floor_y(floor) + 1.4, DOOR_MID)
}

fn cab_point(car_y: f32) -> Vec3 {
	Vec3::new((CAB_X0 + CAB_X1) * 0.5, car_y + 1.4, DOOR_MID)
}

/// Buttons, the clock, the doors' sounds and the displays.
#[allow(clippy::too_many_arguments)]
fn drive(
	mut commands: Commands,
	time: Res<Time>,
	mut state: ResMut<LiftState>,
	mut events: EventReader<StoryAction>,
	player: Res<Player>,
	story: Res<Story>,
	power: Res<PowerState>,
	sounds: Option<Res<LiftSounds>>,
	settings: Res<Settings>,
	mut subs: ResMut<Subtitles>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut mats: Query<&mut MeshMaterial3d<StandardMaterial>>,
	hum: Query<Entity, With<RideHum>>
) {
	let presses: Vec<u8> = events
		.read()
		.filter_map(|e| match e.split() {
			(StoryAction::Lift(c), false) => Some(c),
			_ => None
		})
		.collect();
	let state = &mut *state;
	if state.built.is_none() {
		return;
	}
	let powered = powered(&power);
	// The ending takes the car: it waits at the ground floor with its doors open.
	if story.fall.is_some() || story.outcome != Outcome::Playing {
		if !state.parked {
			state.parked = true;
			state.car.park(0, 1.0);
		}
		return;
	}
	let ear = cam
		.single()
		.map(|c| c.translation())
		.unwrap_or(player.pos + Vec3::Y * 1.6);
	let vol = settings.master * settings.effects;
	let car_y = state.car.pos * LEVEL;
	let mut ev: Vec<Event> = Vec::new();
	for code in presses {
		if !powered {
			ev.push(Event::Dead);
			continue;
		}
		let e = match code {
			8 => state.car.open_button(powered),
			9 => state.car.close_button(),
			f => state.car.press(f as usize, powered)
		};
		if let Some(s) = &sounds {
			play(&mut commands, s.click.clone(), 0.7 * vol, ear + Vec3::Y * 0.1, ear, 3.0);
		}
		ev.extend(e);
	}
	let inside = in_cab(player.pos, car_y);
	let y0 = floor_y(state.car.at);
	let blocked = !state.car.moving() && (in_doorway(player.pos, y0) || (inside && in_doorway(player.pos, car_y)));
	ev.extend(state.car.step(
		time.delta_secs().min(0.1),
		Input {
			powered,
			inside,
			blocked
		}
	));
	if let Some(s) = &sounds {
		let door_at = if state.car.moving() {
			cab_point(state.car.pos * LEVEL)
		} else {
			landing_point(state.car.at)
		};
		for e in &ev {
			match e {
				Event::Ding(f) => play(&mut commands, s.ding.clone(), 0.9 * vol, landing_point(*f), ear, 7.0),
				Event::DoorsOpening | Event::DoorsClosing => {
					play(&mut commands, s.doors.clone(), 0.7 * vol, door_at, ear, 5.0)
				}
				Event::Depart => play(&mut commands, s.start.clone(), 0.8 * vol, cab_point(car_y), ear, 6.0),
				Event::Arrive(_) => play(
					&mut commands,
					s.stop.clone(),
					0.8 * vol,
					cab_point(state.car.pos * LEVEL),
					ear,
					6.0
				),
				Event::Dead => play(&mut commands, s.buzz.clone(), 0.7 * vol, ear + Vec3::Y * 0.1, ear, 3.0),
				Event::Blocked | Event::Failsafe => {}
			}
		}
	}
	for e in &ev {
		match e {
			Event::Dead => subs.say("The panel is dead.", 1.8),
			Event::Failsafe => info!("lift: shut in for too long, the doors open again"),
			_ => {}
		}
	}
	// The cable hum while it rides.
	if let Some(s) = &sounds {
		let riding = hum.iter().next();
		if state.car.moving() && riding.is_none() {
			commands.spawn((
				AudioPlayer::new(s.hum.clone()),
				PlaybackSettings::LOOP
					.with_spatial(true)
					.with_volume(Volume::Linear(0.0)),
				Transform::from_translation(ear),
				RideHum
			));
		} else if !state.car.moving() {
			for e in &hum {
				commands.entity(e).despawn();
			}
		}
	}
	// The displays and the buttons' lights.
	let built = state.built.as_ref().expect("checked");
	let shown = state.car.shown();
	let mut sel = 0u32;
	for f in &state.car.queue {
		sel |= 1 << f;
	}
	if let Some(t) = state.car.target() {
		sel |= 1 << t;
	}
	if shown != state.shown || state.selected != sel || time.elapsed_secs() < 0.5 {
		state.shown = shown;
		state.selected = sel;
		let lit = build::glyph(shown);
		for d in &built.displays {
			for (i, e) in d.segs.iter().enumerate() {
				if let Ok(mut m) = mats.get_mut(*e) {
					m.0 = if lit[i] {
						built.mats.lit.clone()
					} else {
						built.mats.off.clone()
					};
				}
			}
		}
		for (e, f) in &built.buttons {
			if let Ok(mut m) = mats.get_mut(*e) {
				m.0 = if sel & (1 << f) != 0 {
					built.mats.lit.clone()
				} else {
					built.mats.off.clone()
				};
			}
		}
	}
}

/// Every frame, before anyone moves: the car, its doors, its colliders, and you in it.
#[allow(clippy::too_many_arguments)]
fn carry(
	mut state: ResMut<LiftState>,
	shaft: Option<Res<Shaft>>,
	mut cols: ResMut<Colliders>,
	mut player: ResMut<Player>,
	mut tf: Query<&mut Transform>,
	mut bounds: Query<(&CarBound, &mut Interactable)>
) {
	let (Some(shaft), Some(built)) = (shaft, state.built.as_ref()) else {
		return;
	};
	let car = &state.car;
	let y = car.pos * LEVEL;
	if let Ok(mut t) = tf.get_mut(shaft.car) {
		t.translation.y = y;
	}
	for (i, local) in &shaft.car_cols {
		if cols.0[*i].min.x < -5000.0 {
			continue; // taken away on purpose (the roof hatch)
		}
		cols.0[*i] = Aabb::new(local.min + Vec3::Y * y, local.max + Vec3::Y * y);
	}
	// The doors: the car's, and the landing's of the floor it stands at.
	let k = car.door;
	let shift = leaf_shift(k);
	for (i, e) in built.car_leaves.iter().enumerate() {
		if let Ok(mut t) = tf.get_mut(*e) {
			t.translation.z = leaf_centres()[i] + if i == 0 { -shift } else { shift };
		}
	}
	let (gc, gl) = built.car_gate;
	cols.0[gc] = if car.passable() {
		gone()
	} else {
		Aabb::new(gl.min + Vec3::Y * y, gl.max + Vec3::Y * y)
	};
	for (f, l) in built.landings.iter().enumerate() {
		let here = car.at == f && !car.moving();
		let ks = if here { k } else { 0.0 };
		for (i, e) in l.leaves.iter().enumerate() {
			if let Ok(mut t) = tf.get_mut(*e) {
				t.translation.z = leaf_centres()[i] + if i == 0 { -leaf_shift(ks) } else { leaf_shift(ks) };
			}
		}
		let y0 = floor_y(f);
		cols.0[l.col] = if here && car.passable() {
			gone()
		} else {
			Aabb::new(
				Vec3::new(X0 - 0.3, y0, SH_DOOR.0),
				Vec3::new(X0 - 0.02, y0 + 2.2, SH_DOOR.1)
			)
		};
	}
	// The cables run from the car's roof to the top of the shaft.
	let top = LEVEL * FLOORS as f32 - 0.5;
	for (e, len) in &shaft.cables {
		if let Ok(mut t) = tf.get_mut(*e) {
			let a = y + CAB_TOP + 0.2;
			t.translation.y = (a + top) * 0.5;
			t.scale.y = ((top - a).max(0.05)) / len;
		}
	}
	for (b, mut i) in &mut bounds {
		i.bounds = Aabb::new(b.0.min + Vec3::Y * y, b.0.max + Vec3::Y * y);
	}
	// Riding: you go where the car goes, and stay inside it.
	if car.moving() {
		let p = player.pos;
		let was = state.last_y;
		if in_cab(Vec3::new(p.x, p.y - (y - was), p.z), was) {
			let kept = keep_in_cab(p);
			player.pos = Vec3::new(kept.x, y + 0.081, kept.z);
			player.vel = Vec3::ZERO;
			player.on_ground = true;
		} else if p.x > SH_X0
			&& p.x < SH_X1
			&& p.z > SH_Z0
			&& p.z < SH_Z1
			&& p.y > was + CAB_TOP - 0.2
			&& p.y < was + CAB_TOP + 1.5
		{
			player.pos.y = y + CAB_TOP + 0.081;
			player.vel = Vec3::ZERO;
			player.on_ground = true;
		}
	}
	state.last_y = y;
}

/// The music: made off to the side, then two copies (clear and muffled) loop at the car,
/// heard by where you stand.
#[allow(clippy::too_many_arguments)]
fn tune(
	mut commands: Commands,
	time: Res<Time>,
	mut state: ResMut<LiftState>,
	mut sources: ResMut<Assets<AudioSource>>,
	player: Res<Player>,
	settings: Res<Settings>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut tunes: Query<
		(
			&Tune,
			&mut Transform,
			Option<&mut AudioSink>,
			Option<&mut SpatialAudioSink>
		),
		Without<RideHum>
	>,
	mut hum: Query<
		(&mut Transform, Option<&mut AudioSink>, Option<&mut SpatialAudioSink>),
		(With<RideHum>, Without<Tune>)
	>
) {
	if state.built.is_none() {
		return;
	}
	if !state.tune_ready {
		let got = state.slot.lock().ok().and_then(|mut s| s.take());
		if let Some((bright, dark)) = got {
			for (samples, is_dark) in [(bright, false), (dark, true)] {
				let h = sources.add(AudioSource {
					bytes: Arc::from(sfx::to_wav(&samples).as_slice())
				});
				commands.spawn((
					AudioPlayer::new(h),
					PlaybackSettings::LOOP
						.with_spatial(true)
						.with_volume(Volume::Linear(0.0)),
					Transform::default(),
					Tune { dark: is_dark }
				));
			}
			state.tune_ready = true;
		}
		return;
	}
	let ear = cam
		.single()
		.map(|c| c.translation())
		.unwrap_or(player.pos + Vec3::Y * 1.6);
	let car = &state.car;
	let car_y = car.pos * LEVEL;
	let src = cab_point(car_y);
	let in_car = in_cab(player.pos, car_y);
	let y0 = floor_y(car.at);
	let doors = if car.moving() { 0.0 } else { car.door };
	let lobby = !car.moving() && in_lobby(player.pos, y0);
	let l = music::Listen {
		dist: (src - ear).length(),
		dy: src.y - ear.y,
		in_car,
		doors,
		in_lobby: lobby,
		eerie: music::eerie(car.pos, FLOORS, car.progress()),
		t: time.elapsed_secs()
	};
	let m = music::mix(l);
	let gain = settings.master * settings.music * 1.6;
	let at = ear + (src - ear).normalize_or_zero() * 1.0;
	for (t, mut tr, a, b) in &mut tunes {
		tr.translation = at;
		let v = Volume::Linear((if t.dark { m.dark } else { m.bright }) * gain);
		if let Some(mut s) = a {
			s.set_volume(v);
			s.set_speed(m.speed);
		}
		if let Some(mut s) = b {
			s.set_volume(v);
			s.set_speed(m.speed);
		}
	}
	// The ride's hum: loud in the car, a murmur in the shaft's lobbies.
	for (mut tr, a, b) in &mut hum {
		tr.translation = at;
		let level = if in_car {
			0.45
		} else {
			0.5 / (1.0 + (l.dist / 4.0).powi(2))
		};
		let v = Volume::Linear(level * settings.master * settings.effects);
		if let Some(mut s) = a {
			s.set_volume(v);
		}
		if let Some(mut s) = b {
			s.set_volume(v);
		}
	}
}

/// The car shudders a little as it rides.
fn shake(
	state: Res<LiftState>,
	player: Res<Player>,
	time: Res<Time>,
	mut cam: Query<&mut Transform, With<WorldCamera>>
) {
	if !state.car.moving() || !in_cab(player.pos, state.car.pos * LEVEL) {
		return;
	}
	let t = time.elapsed_secs();
	let k = (state.car.progress() * std::f32::consts::PI).sin().sqrt();
	let amp = 0.004 + 0.006 * k;
	for mut c in &mut cam {
		c.translation += Vec3::new(
			(t * 53.0).sin() * amp * 0.6,
			(t * 37.0).sin() * amp,
			(t * 29.0).cos() * amp * 0.4
		);
	}
}

#[cfg(test)]
mod tests;
