//! The Bevy side: the [`Acoustics`] resource (the scene snapshot, the reverb groups,
//! the settings mode), the systems that keep it fresh, and the emitter component that
//! carries a playing sound's parameters to the audio thread.
//!
//! Work is amortised: the scene is rebuilt from `Colliders` at most once a second;
//! every reverb group's ray paths are updated by a task on the async compute pool and
//! harvested here on the main thread when the task is done; sources are evaluated a
//! few per frame and their results glide into place.

use std::sync::Arc;

use bevy::{
	prelude::*,
	tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task}
};

use super::{
	materials::{classify, Material, RoomTag},
	reverb::{derive, FxParams, ReverbParams, SharedParams},
	trace::{evaluate_source, falloff, hearing_penalty, AcousticWorld, Box3, PathCfg, RayPaths, SourceFx, SourceOpts}
};
use crate::{player::Player, story::RoomList, world::Colliders};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
	/// The old fixed-distance sounds, exactly.
	Off,
	/// Walls muffle and quieten (one line of sight, no doorway routing, no room).
	Simple,
	/// Everything: occlusion bundle, doorway routing, traced room reverb and echo.
	#[default]
	Traced
}

impl Mode {
	pub fn from_index(i: u8) -> Mode {
		match i {
			0 => Mode::Off,
			1 => Mode::Simple,
			_ => Mode::Traced
		}
	}
	pub const NAMES: [&'static str; 3] = ["Off", "Simple", "Traced"];
}

/// Ear height above the feet, as the rest of the audio uses it.
pub const EAR: f32 = 1.6;
/// Source clusters beyond the listener's own group.
const MAX_SOURCE_GROUPS: usize = 3;
/// Sources closer than this (and in sight of each other) share a reverb simulation.
const CLUSTER_RADIUS: f32 = 6.0;

struct Group {
	center:    Vec3,
	listener:  bool,
	paths:     Option<RayPaths>,
	task:      Option<Task<(RayPaths, ReverbParams)>>,
	target:    ReverbParams,
	smooth:    ReverbParams,
	have:      bool,
	since_run: f32,
	idle:      f32,
	tag:       RoomTag
}

impl Group {
	fn new(
		center: Vec3,
		listener: bool
	) -> Self {
		Group {
			center,
			listener,
			paths: Some(RayPaths::new(PathCfg::default(), center)),
			task: None,
			target: ReverbParams::DRY,
			smooth: ReverbParams::DRY,
			have: false,
			since_run: 1.0,
			idle: 0.0,
			tag: RoomTag::None
		}
	}
}

#[derive(Resource)]
pub struct Acoustics {
	pub mode:         Mode,
	pub voice_reverb: bool,
	world:            Arc<AcousticWorld>,
	generation:       u64,
	last_len:         usize,
	since_build:      f32,
	zones:            Vec<(Vec3, Vec3, RoomTag)>,
	ear:              Vec3,
	groups:           Vec<Group>
}

impl Default for Acoustics {
	fn default() -> Self {
		Acoustics {
			mode:         Mode::Traced,
			voice_reverb: true,
			world:        Arc::new(AcousticWorld::new(Vec::new(), 0)),
			generation:   0,
			last_len:     usize::MAX,
			since_build:  10.0,
			zones:        Vec::new(),
			ear:          Vec3::ZERO,
			groups:       vec![Group::new(Vec3::ZERO, true)]
		}
	}
}

impl Acoustics {
	pub fn on(&self) -> bool {
		self.mode != Mode::Off
	}

	/// Replace the scene (used by the headless test and by the rebuild system).
	pub fn set_world(
		&mut self,
		boxes: Vec<Box3>
	) {
		self.generation += 1;
		self.world = Arc::new(AcousticWorld::new(boxes, self.generation));
	}

	pub fn world(&self) -> &AcousticWorld {
		&self.world
	}

	pub fn set_zones(
		&mut self,
		zones: Vec<(Vec3, Vec3, RoomTag)>
	) {
		self.zones = zones;
	}

	fn tag_at(
		&self,
		p: Vec3
	) -> RoomTag {
		if crate::gameplay::backrooms::inside(p) {
			return RoomTag::Backrooms;
		}
		self.zones
			.iter()
			.filter(|(lo, hi, _)| p.cmpge(*lo).all() && p.cmple(*hi).all())
			.min_by(|a, b| {
				let v = |z: &(Vec3, Vec3, RoomTag)| {
					let s = z.1 - z.0;
					s.x * s.y * s.z
				};
				v(a).total_cmp(&v(b))
			})
			.map(|z| z.2)
			.unwrap_or_default()
	}

	/// The group a source at `p` belongs to: an existing cluster within a few metres
	/// and in sight, else a new one (up to a few), else the nearest.
	fn group_for(
		&mut self,
		p: Vec3
	) -> usize {
		let near = |g: &Group, w: &AcousticWorld| {
			Vec2::new(g.center.x - p.x, g.center.z - p.z).length() < CLUSTER_RADIUS
				&& (g.center.y - p.y).abs() < 2.5
				&& w.clear(g.center, p, 0.9)
		};
		for i in 1..self.groups.len() {
			if near(&self.groups[i], &self.world) {
				self.groups[i].idle = 0.0;
				return i;
			}
		}
		if self.groups.len() <= MAX_SOURCE_GROUPS {
			let mut g = Group::new(p, false);
			g.tag = self.tag_at(p);
			self.groups.push(g);
			return self.groups.len() - 1;
		}
		let i = (1..self.groups.len())
			.min_by(|a, b| {
				self.groups[*a]
					.center
					.distance(p)
					.total_cmp(&self.groups[*b].center.distance(p))
			})
			.unwrap_or(0);
		self.groups[i].idle = 0.0;
		i
	}

	/// The room a sound at `src` plays in: its own cluster's room, blended with the
	/// room the listener is standing in.
	pub fn room_for(
		&mut self,
		src: Vec3
	) -> ReverbParams {
		if self.mode != Mode::Traced {
			return ReverbParams::DRY;
		}
		let i = self.group_for(src);
		let (a, b) = (self.groups[i].smooth, self.groups[0].smooth);
		if i == 0 {
			b
		} else {
			a.lerp(&b, 0.4)
		}
	}

	pub fn listener_room(&self) -> ReverbParams {
		self.groups[0].smooth
	}

	pub fn evaluate(
		&self,
		src: Vec3,
		ear: Vec3,
		reach: f32
	) -> SourceFx {
		let o = match self.mode {
			Mode::Traced => SourceOpts::traced(reach),
			_ => SourceOpts::simple(reach)
		};
		evaluate_source(&self.world, src, ear, &o)
	}

	/// Extra metres a noise has to cover to reach `ear` (0 when acoustics are off or
	/// nothing is in the way).
	pub fn hearing_penalty(
		&self,
		src: Vec3,
		ear: Vec3,
		radius: f32
	) -> f32 {
		if self.mode == Mode::Off || self.world.is_empty() {
			return 0.0;
		}
		hearing_penalty(&self.world, src, ear, radius)
	}

	/// The DSP parameters for a game sound: volume, distance law, occlusion, the
	/// room. `base` is the volume before distance; `reach` the old half-volume
	/// distance. Returns them with the direction the sound seems to come from.
	pub fn sound_params(
		&mut self,
		src: Vec3,
		ear: Vec3,
		reach: f32,
		base: f32
	) -> (FxParams, SourceFx) {
		let fx = self.evaluate(src, ear, reach);
		let d = src.distance(ear);
		let mut p = FxParams {
			gain: base * falloff(d, reach) * fx.gain,
			cutoff_hz: fx.cutoff_hz,
			delay_s: if self.mode == Mode::Traced { fx.extra_delay } else { 0.0 },
			..Default::default()
		};
		if self.mode == Mode::Traced {
			let room = self.room_for(src);
			room_into(&mut p, &room, fx.path_len, 1.0);
		}
		(p, fx)
	}
}

/// Fill a source's room fields from a room.
pub fn room_into(
	p: &mut FxParams,
	room: &ReverbParams,
	dist: f32,
	amount: f32
) {
	// Farther from the source the room is more of what you hear (critical distance).
	let weight = dist / (dist + 0.4 * room.room_size.max(1.0));
	// Short, dead rooms (closets, carpeted offices) stay dry whatever the echogram's level.
	let lively = (room.decay() / 0.6).clamp(0.15, 1.0);
	p.send = (room.wet * 0.55 * (0.4 + 0.6 * weight) * lively * amount).clamp(0.0, 0.8);
	p.rt60 = room.decay_lf;
	p.rt60_hf = (room.decay_hf / room.decay_lf.max(0.05)).clamp(0.1, 1.0);
	p.pre_s = room.reflections_delay.min(0.1);
	p.diffusion = room.diffusion;
	p.echo_delay = room.echo_delay;
	p.echo_gain = room.echo_gain * amount;
}

// ---------------------------------------------------------------------------
// Systems
// ---------------------------------------------------------------------------

pub fn sync_settings(
	settings: Res<crate::settings::Settings>,
	mut ac: ResMut<Acoustics>
) {
	let mode = Mode::from_index(settings.acoustics);
	if ac.mode != mode {
		ac.mode = mode;
	}
	if ac.voice_reverb != settings.voice_reverb {
		ac.voice_reverb = settings.voice_reverb;
	}
}

/// Rebuild the scene from the colliders (at most once a second) and the room tags.
pub fn rebuild_world(
	time: Res<Time>,
	cols: Res<Colliders>,
	rooms: Option<Res<RoomList>>,
	mut ac: ResMut<Acoustics>
) {
	ac.since_build += time.delta_secs();
	if ac.mode == Mode::Off || ac.since_build < 1.0 {
		return;
	}
	let changed = cols.is_changed() || cols.0.len() != ac.last_len || rooms.as_ref().is_some_and(|r| r.is_changed());
	if !changed {
		return;
	}
	ac.since_build = 0.0;
	ac.last_len = cols.0.len();
	let zones: Vec<(Vec3, Vec3, RoomTag)> = rooms
		.map(|r| r.0.iter().map(|(n, a)| (a.min, a.max, RoomTag::from_name(n))).collect())
		.unwrap_or_default();
	let carpet = |lo: Vec3, hi: Vec3| {
		let c = (lo + hi) * 0.5;
		zones
			.iter()
			.any(|(a, b, t)| *t == RoomTag::Dry && c.cmpge(*a).all() && c.cmple(*b).all())
	};
	let boxes: Vec<Box3> = cols
		.0
		.iter()
		.filter(|a| a.min.is_finite() && a.max.is_finite())
		.map(|a| {
			let mut m = classify(a.min, a.max);
			// Carpeted, tiled offices: their slabs soak sound up.
			if m == Material::PolishedConcrete && carpet(a.min, a.max) {
				m = Material::Cloth;
			}
			Box3::new(a.min, a.max, m)
		})
		.collect();
	ac.set_zones(zones);
	ac.set_world(boxes);
}

/// Run the reverb groups: harvest finished tasks, start new ones, smooth, retire idle ones.
pub fn drive_groups(
	time: Res<Time>,
	player: Option<Res<Player>>,
	mut ac: ResMut<Acoustics>
) {
	let dt = time.delta_secs().min(0.1);
	if let Some(p) = player {
		ac.ear = p.pos + Vec3::Y * EAR;
	}
	let ear = ac.ear;
	let mode = ac.mode;
	let world = ac.world.clone();
	let tag0 = ac.tag_at(ear);
	ac.groups[0].center = ear;
	ac.groups[0].tag = tag0;
	for g in ac.groups.iter_mut() {
		g.since_run += dt;
		g.idle += dt;
		if let Some(t) = g.task.as_mut() {
			if let Some((paths, params)) = block_on(future::poll_once(t)) {
				g.paths = Some(paths);
				g.task = None;
				if params.sane() {
					g.target = params.tagged(g.tag);
					if !g.have {
						g.smooth = g.target;
						g.have = true;
					}
				}
			}
		}
		if mode == Mode::Traced
			&& g.task.is_none()
			&& !world.is_empty()
			&& g.since_run > if g.listener { 0.2 } else { 0.5 }
		{
			if let Some(mut paths) = g.paths.take() {
				g.since_run = 0.0;
				let origin = if g.listener { ear } else { g.center };
				let w = world.clone();
				g.task = Some(AsyncComputeTaskPool::get().spawn(async move {
					paths.update(&w, origin, 12);
					let params = derive(&paths.echogram());
					(paths, params)
				}));
			}
		}
		if g.have {
			g.smooth = g.smooth.lerp(&g.target, 1.0 - (-dt / 0.5).exp());
		}
	}
	// Source groups nobody has used for a while go (never mid-task).
	ac.groups.retain(|g| g.listener || g.task.is_some() || g.idle < 20.0);
}

/// A playing sound whose parameters follow the scene.
#[derive(Component)]
pub struct AcousticEmitter {
	pub src:    Vec3,
	pub base:   f32,
	pub reach:  f32,
	pub shared: Arc<SharedParams>,
	due:        f32,
	started:    bool,
	dir:        Vec3,
	target:     Vec3
}

impl AcousticEmitter {
	pub fn new(
		src: Vec3,
		base: f32,
		reach: f32,
		shared: Arc<SharedParams>
	) -> Self {
		AcousticEmitter {
			src,
			base,
			reach,
			shared,
			due: 0.0,
			started: false,
			dir: Vec3::ZERO,
			target: Vec3::ZERO
		}
	}
}

/// Evaluate emitters (new ones at once, the rest a few per frame), glide the
/// apparent direction, and hand the numbers to the audio thread.
pub fn drive_emitters(
	time: Res<Time>,
	mut ac: ResMut<Acoustics>,
	mut q: Query<(&mut AcousticEmitter, &mut Transform)>
) {
	let dt = time.delta_secs();
	let ear = ac.ear;
	let mut budget = 6;
	let smooth = 1.0 - (-dt / 0.2).exp();
	for (mut e, mut tr) in &mut q {
		e.due -= dt;
		if !e.started || (e.due <= 0.0 && budget > 0) {
			if e.started {
				budget -= 1;
			}
			let (p, fx) = ac.sound_params(e.src, ear, e.reach, e.base);
			e.shared.store(&p);
			e.shared
				.set_tail(if p.send > 0.02 { (p.rt60 * 0.7).min(2.5) } else { 0.0 });
			e.target = fx.dir;
			if !e.started {
				e.dir = fx.dir;
				e.started = true;
				e.shared.prime();
			}
			e.due = 0.2 + 0.1 * (e.src.x.abs().fract());
		}
		e.dir = (e.dir + (e.target - e.dir) * smooth).normalize_or(e.target);
		// Pan only: the emitter sits a metre from the ear, in the apparent direction.
		tr.translation = ear + e.dir;
	}
}

#[allow(dead_code)]
fn _assert_send() {
	fn is<T: Send + Sync>() {}
	is::<Arc<AcousticWorld>>();
}
