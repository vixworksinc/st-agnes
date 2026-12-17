//! The party's sound: the synthesised track (made on first use), Siren Head's wail on the
//! beat, the heartbeat and warped music of the trip, the munch and the sparkle chime.

use std::sync::Arc;

use bevy::{
	audio::{AudioSinkPlayback, Volume},
	prelude::*
};

use super::{dance, music, Party};
use crate::{audio::MusicDuck, settings::Settings};

/// The short one-shots, made at start-up (they are tiny); the track is made when first needed.
#[derive(Resource)]
pub struct Sounds {
	pub wail:    Handle<AudioSource>,
	pub heart:   Handle<AudioSource>,
	pub munch:   Handle<AudioSource>,
	pub sparkle: Handle<AudioSource>,
	pub track:   Option<Handle<AudioSource>>
}

pub fn make_sounds(
	mut commands: Commands,
	mut sources: ResMut<Assets<AudioSource>>
) {
	let mut add = |s: Vec<f32>| {
		sources.add(AudioSource {
			bytes: Arc::from(music::to_wav(&s).as_slice())
		})
	};
	commands.insert_resource(Sounds {
		wail:    add(music::wail()),
		heart:   add(music::heartbeat()),
		munch:   add(music::munch()),
		sparkle: add(music::sparkle()),
		track:   None
	});
}

#[derive(Component)]
pub struct PartyMusic;
#[derive(Component)]
pub struct Heartbeat;

/// The track, made now if it has not been.
pub fn ensure_track(
	sounds: &mut Sounds,
	sources: &mut Assets<AudioSource>
) -> Handle<AudioSource> {
	if let Some(t) = &sounds.track {
		return t.clone();
	}
	let h = sources.add(AudioSource {
		bytes: Arc::from(music::to_wav(&music::render(dance::BPM, 8)).as_slice())
	});
	sounds.track = Some(h.clone());
	h
}

/// A one-shot, at the volume settings.
pub fn play_once(
	commands: &mut Commands,
	settings: &Settings,
	handle: &Handle<AudioSource>,
	gain: f32
) {
	commands.spawn((
		AudioPlayer::new(handle.clone()),
		PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain * settings.master * settings.effects))
	));
}

/// Keep the music and the heartbeat playing while there is a party or a trip, duck the
/// game's own track under them, and let the trip warp the pitch.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
	mut commands: Commands,
	party: Res<Party>,
	settings: Res<Settings>,
	mut sounds: ResMut<Sounds>,
	mut sources: ResMut<Assets<AudioSource>>,
	mut duck: ResMut<MusicDuck>,
	mut music: Query<(Entity, Option<&mut AudioSink>), (With<PartyMusic>, Without<Heartbeat>)>,
	mut heart: Query<(Entity, Option<&mut AudioSink>), (With<Heartbeat>, Without<PartyMusic>)>
) {
	let level = party.trip.level();
	let partying = party.partying();
	let want_music = partying || level > 0.03;
	let vol = settings.master * (0.2 + settings.music) * 1.3;
	// The game's own music steps aside.
	let under = if partying { 1.0 } else { level };
	let want_duck = 1.0 - 0.9 * under;
	if (duck.0 - want_duck).abs() > 1e-3 {
		duck.0 = want_duck;
	}
	if want_music && music.is_empty() {
		let track = ensure_track(&mut sounds, &mut sources);
		commands.spawn((
			AudioPlayer::new(track),
			PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
			PartyMusic
		));
	}
	for (e, sink) in &mut music {
		if !want_music {
			commands.entity(e).despawn();
			continue;
		}
		if let Some(mut s) = sink {
			let gain = if partying { 0.9 } else { 0.55 * level };
			s.set_volume(Volume::Linear(gain * vol));
			// Warped: slowed and wobbling with the trip; true speed at the party.
			let speed = if partying {
				1.0
			} else {
				1.0 - 0.16 * level + 0.05 * level * (party.clock * 0.35).sin()
			};
			s.set_speed(speed);
		}
	}
	let want_heart = !partying && level > 0.05;
	if want_heart && heart.is_empty() {
		commands.spawn((
			AudioPlayer::new(sounds.heart.clone()),
			PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
			Heartbeat
		));
	}
	for (e, sink) in &mut heart {
		if !want_heart {
			commands.entity(e).despawn();
			continue;
		}
		if let Some(mut s) = sink {
			s.set_volume(Volume::Linear(0.8 * level * settings.master * settings.effects));
			s.set_speed(1.0 + 0.3 * level);
		}
	}
}
