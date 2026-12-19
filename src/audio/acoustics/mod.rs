//! Geometry-aware sound: occlusion, doorway routing, traced room reverb and echo.
//!
//! The design is a reimplementation of the ideas in the vaudio acoustic raytracing
//! library (cached bounce paths with seeded scatter that are revalidated rather than
//! re-traced; a two-band energy model; echograms turned into reverb parameters;
//! per-source occlusion and permeation filters; reverb simulations shared by a cluster
//! of emitters; batched work harvested on the owner thread). Nothing is copied from it:
//! the code and names are this project's own.
//!
//! * [`materials`]: two-band absorption / scatter / transmission tables, air
//!   absorption, room tags.
//! * [`trace`]: the box world and grid, line-of-sight bundles, doorway routing,
//!   persistent ray paths and the echogram they write. No Bevy.
//! * [`reverb`]: echogram to reverb parameters, and the DSP (low-pass, delay, damped
//!   Schroeder reverb, echo). No Bevy.
//! * [`systems`]: the [`Acoustics`] resource, the compute-pool tasks and the emitter
//!   component.
//!
//! How it reaches the speakers. Bevy 0.16's `bevy_audio` has no filters or reverb, but
//! a sound's asset only has to be `Decodable`. [`AcousticSource`] wraps a normal
//! `AudioSource` and decodes it through [`FxSource`], a rodio `Source` that runs
//! [`reverb::ChannelFx`] on every sample, reading its parameters from a
//! [`reverb::SharedParams`] block of atomics the game thread rewrites a few times a
//! second (the audio thread never locks). No new dependency: rodio is already one. Bevy
//! gives every sound its own sink, so there is no shared reverb bus; each sound runs
//! its own small reverb, driven by the *shared simulation* of its cluster, and keeps
//! ringing (the tail) for a moment after the sound itself ends.

// A toolbox with tests and a headless report: not every accessor is called by the game.
#![allow(dead_code)]

use std::sync::Arc;

use bevy::{
	audio::{AddAudioSource, Decodable},
	prelude::*
};

pub mod materials;
pub mod reverb;
pub mod systems;
pub mod trace;

use reverb::{ChannelFx, FxParams, SharedParams};
pub use systems::{AcousticEmitter, Acoustics, Mode};

pub struct AcousticsPlugin;

impl Plugin for AcousticsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Acoustics>()
			.add_audio_source::<AcousticSource>()
			.add_systems(
				Update,
				(systems::sync_settings, systems::rebuild_world, systems::drive_groups).chain()
			)
			.add_systems(
				PostUpdate,
				systems::drive_emitters.before(bevy::transform::TransformSystems::Propagate)
			);
	}
}

/// A sound that plays through the acoustic filter chain.
#[derive(Asset, TypePath)]
pub struct AcousticSource {
	pub inner:  AudioSource,
	pub shared: Arc<SharedParams>
}

impl Decodable for AcousticSource {
	type Decoder = FxSource<<AudioSource as Decodable>::Decoder>;

	fn decoder(&self) -> Self::Decoder {
		FxSource::new(self.inner.decoder(), self.shared.clone())
	}
}

/// Runs [`ChannelFx`] over a decoded sound. Silent until the game thread has primed
/// the parameters (a fraction of a frame), so a sound never starts at the wrong
/// volume; rings on for the tail time after the sound ends.
pub struct FxSource<S> {
	inner:  S,
	shared: Arc<SharedParams>,
	ch:     usize,
	fs:     f32,
	fx:     Vec<ChannelFx>,
	idx:    usize,
	ready:  bool,
	waited: usize,
	count:  usize,
	ended:  bool,
	tail:   usize,
	quiet:  usize
}

impl<S: bevy::audio::Source<Item = f32>> FxSource<S> {
	pub fn new(
		inner: S,
		shared: Arc<SharedParams>
	) -> Self {
		let ch = inner.channels().get().max(1) as usize;
		let fs = inner.sample_rate().get().max(8000) as f32;
		let start = shared.load();
		FxSource {
			inner,
			shared,
			ch,
			fs,
			fx: (0..ch.min(2)).map(|_| ChannelFx::new(fs, start)).collect(),
			idx: 0,
			ready: false,
			waited: 0,
			count: 0,
			ended: false,
			tail: 0,
			quiet: 0
		}
	}
}

impl<S: bevy::audio::Source<Item = f32>> Iterator for FxSource<S> {
	type Item = f32;

	fn next(&mut self) -> Option<f32> {
		let at_frame_start = self.idx == 0;
		if !self.ready {
			// Wait (silently, on whole frames) for the first parameters; never forever.
			if at_frame_start && (self.shared.is_primed() || self.waited > (self.fs * 0.4) as usize) {
				let p = self.shared.load();
				for f in &mut self.fx {
					f.set_target(p);
					f.snap();
				}
				self.ready = true;
			} else {
				self.waited += 1;
				self.idx = (self.idx + 1) % self.ch;
				return Some(0.0);
			}
		}
		if at_frame_start && self.count % 512 == 0 {
			let p: FxParams = self.shared.load();
			for f in &mut self.fx {
				f.set_target(p);
			}
		}
		let x = if !self.ended {
			match self.inner.next() {
				Some(s) => s,
				None => {
					self.ended = true;
					self.tail = (self.shared.tail() * self.fs) as usize * self.ch;
					0.0
				}
			}
		} else {
			if self.tail == 0 || self.quiet > 2048 {
				return None;
			}
			self.tail -= 1;
			0.0
		};
		let c = self.idx;
		self.idx = (self.idx + 1) % self.ch;
		if self.idx == 0 {
			self.count += 1;
		}
		let last = self.fx.len() - 1;
		let y = self.fx[c.min(last)].process(x);
		if self.ended {
			if y.abs() < 1e-4 {
				self.quiet += 1;
			} else {
				self.quiet = 0;
			}
		}
		Some(y)
	}
}

impl<S: bevy::audio::Source<Item = f32>> bevy::audio::Source for FxSource<S> {
	fn current_span_len(&self) -> Option<usize> {
		None
	}
	fn channels(&self) -> std::num::NonZeroU16 {
		std::num::NonZeroU16::new(self.ch as u16).unwrap_or(std::num::NonZeroU16::MIN)
	}
	fn sample_rate(&self) -> std::num::NonZeroU32 {
		std::num::NonZeroU32::new(self.fs as u32).unwrap_or(std::num::NonZeroU32::MIN)
	}
	fn total_duration(&self) -> Option<std::time::Duration> {
		None
	}
}

// ---------------------------------------------------------------------------
// `--acoustics-test`
// ---------------------------------------------------------------------------

/// Headless table of what the model says about a hall, a closet and a doorway.
pub fn report() -> String {
	use std::fmt::Write;

	use bevy::math::Vec3;

	use self::{
		materials::{Material as M, RoomTag},
		reverb::{derive, measure_rt60},
		trace::{evaluate_source, find_route, Box3, PathCfg, RayPaths, SourceOpts}
	};

	let b = |lo: [f32; 3], hi: [f32; 3], m: M| Box3::new(Vec3::from(lo), Vec3::from(hi), m);
	let room = |at: Vec3, w: f32, h: f32, d: f32, wall: M, floor: M, ceil: M| {
		let (x0, x1, z0, z1, t) = (at.x - w / 2.0, at.x + w / 2.0, at.z - d / 2.0, at.z + d / 2.0, 0.3);
		vec![
			b([x0 - t, -t, z0 - t], [x1 + t, 0.0, z1 + t], floor),
			b([x0 - t, h, z0 - t], [x1 + t, h + t, z1 + t], ceil),
			b([x0 - t, 0.0, z0 - t], [x0, h, z1 + t], wall),
			b([x1, 0.0, z0 - t], [x1 + t, h, z1 + t], wall),
			b([x0, 0.0, z0 - t], [x1, h, z0], wall),
			b([x0, 0.0, z1], [x1, h, z1 + t], wall),
		]
	};
	let mut out = String::new();

	// ---- rooms
	let mut w = String::new();
	writeln!(w, "ROOMS (48 rays, 14 bounces, echogram 10 ms x 512)").ok();
	writeln!(
		w,
		"{:<26} {:>9} {:>9} {:>8} {:>8} {:>7} {:>8} {:>7}",
		"room", "RT60 low", "RT60 high", "reflect", "wet", "echo ms", "size m", "outside"
	)
	.ok();
	let cases: Vec<(&str, Vec<Box3>, Vec3, RoomTag)> = vec![
		(
			"hall 30x18x8 polished",
			room(
				Vec3::ZERO,
				30.0,
				8.0,
				18.0,
				M::PolishedConcrete,
				M::PolishedConcrete,
				M::PolishedConcrete
			),
			Vec3::new(0.0, 1.6, 0.0),
			RoomTag::None
		),
		(
			"hall, tagged `hall`",
			room(Vec3::ZERO, 30.0, 8.0, 18.0, M::Concrete, M::Concrete, M::Concrete),
			Vec3::new(0.0, 1.6, 0.0),
			RoomTag::Hall
		),
		(
			"stairwell 3x12x6",
			room(Vec3::ZERO, 3.0, 12.0, 6.0, M::Concrete, M::Concrete, M::Concrete),
			Vec3::new(0.0, 1.6, 0.0),
			RoomTag::Stairwell
		),
		(
			"garage 40x3x25",
			room(Vec3::ZERO, 40.0, 3.0, 25.0, M::Concrete, M::Concrete, M::Concrete),
			Vec3::new(0.0, 1.6, 0.0),
			RoomTag::Garage
		),
		(
			"office 5x2.7x4 carpet",
			room(Vec3::ZERO, 5.0, 2.7, 4.0, M::Drywall, M::Cloth, M::Cloth),
			Vec3::new(0.0, 1.6, 0.0),
			RoomTag::None
		),
		(
			"closet 2x2.4x2.4 carpet",
			room(Vec3::ZERO, 2.0, 2.4, 2.4, M::Drywall, M::Cloth, M::Cloth),
			Vec3::new(0.0, 1.2, 0.0),
			RoomTag::None
		),
		(
			"outdoors (ground only)",
			vec![b([-200.0, -1.0, -200.0], [200.0, 0.0, 200.0], M::Dirt)],
			Vec3::new(0.0, 1.6, 0.0),
			RoomTag::None
		),
	];
	for (name, boxes, at, tag) in cases {
		let world = trace::AcousticWorld::new(boxes, 1);
		let mut p = RayPaths::new(PathCfg::default(), at);
		p.update(&world, at, 48);
		let r = derive(&p.echogram()).tagged(tag);
		writeln!(
			w,
			"{:<26} {:>8.2}s {:>8.2}s {:>6.0}ms {:>8.2} {:>7.0} {:>8.1} {:>7.2}",
			name,
			r.decay_lf,
			r.decay_hf,
			r.reflections_delay * 1000.0,
			r.wet,
			r.echo_delay * 1000.0,
			r.room_size,
			r.outside
		)
		.ok();
	}
	out += &w;

	// ---- sources: two rooms with a doorway
	let mut v = room(Vec3::ZERO, 16.0, 3.0, 16.0, M::Concrete, M::Concrete, M::Concrete);
	v.push(b([-0.15, 0.0, -8.0], [0.15, 3.0, -0.6], M::Concrete));
	v.push(b([-0.15, 0.0, 0.6], [0.15, 3.0, 8.0], M::Concrete));
	v.push(b([-0.15, 2.1, -0.6], [0.15, 3.0, 0.6], M::Concrete));
	let world = trace::AcousticWorld::new(v, 1);
	writeln!(
		out,
		"\nSOURCES (listener in the west room at (-6, 1.6, -4); reach 10 m; doorway at x = 0, z = -0.6..0.6)"
	)
	.ok();
	writeln!(
		out,
		"{:<34} {:>6} {:>8} {:>9} {:>9} {:>8} {:>8} {:>8}",
		"source", "gain", "gain dB", "cutoff Hz", "dir->door", "path m", "delay ms", "routed"
	)
	.ok();
	let ear = Vec3::new(-6.0, 1.6, -4.0);
	let door = Vec3::new(0.0, 1.6, 0.0);
	let sources = [
		("same room, 4 m away", Vec3::new(-2.0, 1.6, -4.0)),
		("through the open doorway (line)", Vec3::new(6.0, 1.6, 4.0)),
		("east room, wall between", Vec3::new(6.0, 1.6, -4.0)),
		("east room, far corner", Vec3::new(7.0, 1.6, -7.5)),
		("floor above (+3.2 m)", Vec3::new(-6.0, 4.8, -4.0))
	];
	for (name, src) in sources {
		let fx = evaluate_source(&world, src, ear, &SourceOpts::traced(10.0));
		let ang = fx
			.dir
			.dot((door - ear).normalize())
			.clamp(-1.0, 1.0)
			.acos()
			.to_degrees();
		writeln!(
			out,
			"{:<34} {:>6.3} {:>8.1} {:>9.0} {:>8.0}° {:>8.1} {:>8.1} {:>8.2}",
			name,
			fx.gain,
			20.0 * fx.gain.max(1e-4).log10(),
			fx.cutoff_hz,
			ang,
			fx.path_len,
			fx.extra_delay * 1000.0,
			fx.routed
		)
		.ok();
	}
	if let Some(r) = find_route(&world, Vec3::new(6.0, 1.6, -4.0), ear) {
		writeln!(
			out,
			"route east->west: {:.1} m with {} bends, turning {:.0} degrees; corners: {:?}",
			r.len,
			r.bends,
			r.turn.to_degrees(),
			r.pts.iter().map(|p| (p.x.round(), p.z.round())).collect::<Vec<_>>()
		)
		.ok();
	}

	// ---- DSP impulse decay
	writeln!(
		out,
		"\nREVERB DSP (impulse -> Schroeder backward integration, 44.1 kHz and the 16 kHz voice rate)"
	)
	.ok();
	writeln!(
		out,
		"{:>10} {:>10} {:>10} {:>10}",
		"set RT60", "HF ratio", "meas 44.1k", "meas 16k"
	)
	.ok();
	for (rt, hf) in [(0.3, 0.7), (0.8, 0.7), (1.5, 0.5), (3.0, 0.5), (6.0, 0.4)] {
		writeln!(
			out,
			"{:>9.1}s {:>10.1} {:>9.2}s {:>9.2}s",
			rt,
			hf,
			measure_rt60(rt, hf, 44_100.0),
			measure_rt60(rt, hf, 16_000.0)
		)
		.ok();
	}
	out
}
