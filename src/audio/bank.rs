use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Sfx {
	StepConcrete,
	StepGrass,
	Land,
	BootStep,
	Glass,
	Bang,
	Shutter,
	Drawer,
	Paper,
	Creak,
	Clank,
	Chain,
	Click,
	Beep,
	Radio,
	/// The axe through a window: thump, crash, a long fall of glass.
	Smash,
	/// A pipe letting go: a bang and a roar of steam.
	Burst,
	/// The steam still screaming out.
	Hiss,
	/// A dying strip light snapping on.
	Zap,
	/// The guard's radio chirping on his belt.
	Chirp,
	/// A body coming down through a lift car roof from seven floors up.
	Thud,
	/// A police siren, out past the windows.
	Siren
}

#[derive(Resource)]
pub(super) struct Bank {
	pub(super) sounds:    Vec<(Sfx, Vec<Handle<AudioSource>>)>,
	pub(super) music:     Handle<AudioSource>,
	pub(super) jumpscare: Handle<AudioSource>,
	pub(super) chase:     Handle<AudioSource>,
	/// The main menu's.
	pub(super) menu:      Handle<AudioSource>,
	pub(super) files:     Files,
	pub(super) rng:       Rng,
	/// The effects volume from the settings.
	pub(super) gain:      f32,
	/// The bytes behind the positional effects, for the acoustic filter chain.
	pub(super) raw:       std::collections::HashMap<AssetId<AudioSource>, AudioSource>
}

/// The recorded effects.
pub(super) struct Files {
	pub(super) steps_indoor: Handle<AudioSource>,
	pub(super) steps_grass:  Handle<AudioSource>,
	pub(super) puddle:       Handle<AudioSource>,
	pub(super) walkie_close: Handle<AudioSource>,
	pub(super) walkie_far:   Handle<AudioSource>,
	pub(super) flicker:      Handle<AudioSource>,
	pub(super) police:       Handle<AudioSource>,
	/// Hitting the bottom of the lift shaft at the end.
	pub(super) crash:        Handle<AudioSource>,
	pub(super) lift_doors:   Handle<AudioSource>,
	pub(super) lift_hatch:   Handle<AudioSource>,
	pub(super) cameras_off:  Handle<AudioSource>,
	pub(super) window_smash: Handle<AudioSource>,
	pub(super) ladder:       Handle<AudioSource>,
	pub(super) inside:       Handle<AudioSource>,
	pub(super) screamer:     Handle<AudioSource>
}

impl Bank {
	pub(super) fn pick(
		&mut self,
		s: Sfx
	) -> Handle<AudioSource> {
		let v = &self
			.sounds
			.iter()
			.find(|(k, _)| *k == s)
			.expect("every sound is baked")
			.1;
		v[self.rng.below(v.len())].clone()
	}
}

/// Plays sound `s`. With a position it's panned toward it and fades with distance
/// (`reach` = metres at which it's at half volume); sounds through a floor are muffled down.
pub(super) fn play(
	commands: &mut Commands,
	bank: &mut Bank,
	s: Sfx,
	volume: f32,
	at: Option<(Vec3, Vec3, f32)>
) {
	let handle = bank.pick(s);
	play_handle(commands, bank, handle, volume, at);
}

/// [`play`] for any sound, e.g. one of the recordings.
pub(super) fn play_handle(
	commands: &mut Commands,
	bank: &mut Bank,
	handle: Handle<AudioSource>,
	volume: f32,
	at: Option<(Vec3, Vec3, f32)>
) {
	let speed = 1.0 + (bank.rng.f() - 0.5) * 0.12;
	let mut settings = PlaybackSettings::DESPAWN.with_speed(speed);
	let mut v = volume * bank.gain;
	let mut transform = Transform::default();
	if let Some((src, ear, reach)) = at {
		let d = src - ear;
		let dist = d.length();
		v *= 1.0 / (1.0 + (dist / reach).powi(2));
		// With acoustics the walls and floors in the way do this job; without, the old
		// rule: a floor between is a factor of 0.3.
		let v_free = v;
		if d.y.abs() > 2.5 {
			v *= 0.3;
		}
		// Pan only: the emitter sits a metre from the listener in the sound's direction.
		transform.translation = ear + d.normalize_or_zero() * 1.0;
		settings = settings.with_spatial(true);
		if v_free >= 0.004 {
			if let Some(raw) = bank.raw.get(&handle.id()).cloned() {
				let base = volume * bank.gain;
				commands.queue(move |world: &mut World| {
					use super::acoustics::{
						reverb::{FxParams, SharedParams},
						AcousticEmitter, AcousticSource, Acoustics, Mode
					};
					let on = world.get_resource::<Acoustics>().is_some_and(|a| a.mode != Mode::Off);
					if !on {
						if v >= 0.004 {
							world.spawn((
								AudioPlayer::new(handle),
								settings.with_volume(Volume::Linear(v)),
								transform
							));
						}
						return;
					}
					let shared = std::sync::Arc::new(SharedParams::new(FxParams {
						gain: 0.0,
						..Default::default()
					}));
					let h = world.resource_mut::<Assets<AcousticSource>>().add(AcousticSource {
						inner:  raw,
						shared: shared.clone()
					});
					world.spawn((
						AudioPlayer::<AcousticSource>(h),
						settings,
						transform,
						AcousticEmitter::new(src, base, reach, shared)
					));
				});
				return;
			}
		}
		if v < 0.004 {
			return;
		}
	}
	commands.spawn((
		AudioPlayer::new(handle),
		settings.with_volume(Volume::Linear(v)),
		transform
	));
}
