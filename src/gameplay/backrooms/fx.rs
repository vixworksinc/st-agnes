//! What a transition does to the screen and the speakers (the numbers come from
//! `transition`): the veil and the eyelids over the picture, the wind and the heartbeat,
//! the old level's hum fading out while the new one fades in. Fog and grading are in
//! `materials::atmosphere` (it reads `Fx`), the camera in `spawn::camera_sink`.

use bevy::{
	audio::{AudioSink, AudioSinkPlayback, Volume},
	prelude::*
};

use super::{
	audio::{hum_volume, FxLoop, Hum, HumGain, Leaving, Sounds},
	levels,
	transition::Look
};

/// The look of the transition going on right now (neutral when there is none).
#[derive(Resource)]
pub struct Fx(pub Look);

impl Default for Fx {
	fn default() -> Self {
		Fx(neutral())
	}
}

pub fn neutral() -> Look {
	Look {
		speed: 1.0,
		hum: 1.0,
		..default()
	}
}

/// The black (or white) sheet over everything.
#[derive(Component)]
pub(super) struct Veil;
/// The upper and lower eyelid.
#[derive(Component)]
pub(super) struct Lid(bool);

pub(super) fn setup_veil(mut commands: Commands) {
	let cover = || Node {
		position_type: PositionType::Absolute,
		width: Val::Percent(100.0),
		height: Val::Percent(100.0),
		..default()
	};
	commands.spawn((
		Veil,
		cover(),
		BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
		GlobalZIndex(18),
		Pickable::IGNORE
	));
	for top in [true, false] {
		commands.spawn((
			Lid(top),
			Node {
				position_type: PositionType::Absolute,
				width: Val::Percent(100.0),
				height: Val::Percent(0.0),
				top: if top { Val::Px(0.0) } else { Val::Auto },
				bottom: if top { Val::Auto } else { Val::Px(0.0) },
				..default()
			},
			BackgroundColor(Color::BLACK),
			GlobalZIndex(19),
			Pickable::IGNORE
		));
	}
}

/// The veil and the lids, from the current look.
pub(super) fn veil_ui(
	fx: Res<Fx>,
	mut veil: Query<&mut BackgroundColor, With<Veil>>,
	mut lids: Query<(&Lid, &mut Node, &mut Visibility)>
) {
	let l = fx.0;
	if let Ok(mut bg) = veil.single_mut() {
		let w = l.glare.clamp(0.0, 1.0);
		bg.0 = Color::srgba(w, w * 0.97, w * 0.9, l.veil.clamp(0.0, 1.0));
	}
	for (lid, mut n, mut v) in &mut lids {
		let _ = lid.0;
		n.height = Val::Percent(50.0 * l.lids.clamp(0.0, 1.0));
		*v = if l.lids > 0.001 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
	}
}

/// Wind and heartbeat while it goes on; the hums' loudness (and speed, so the world
/// sounds warped); old hums fading out, new ones fading in.
#[allow(clippy::too_many_arguments)]
pub(super) fn audio(
	mut commands: Commands,
	time: Res<Time>,
	fx: Res<Fx>,
	sounds: Option<Res<Sounds>>,
	mut loops: Query<(Entity, &FxLoop, &mut AudioSink), (Without<Hum>, Without<Leaving>)>,
	mut hums: Query<(Entity, &Hum, &mut HumGain, &mut AudioSink, Option<&mut Leaving>)>
) {
	let Some(sounds) = sounds else { return };
	let dt = time.delta_secs().min(0.1);
	let l = fx.0;
	// Only the heartbeat: the wind loop (raw noise) was a loud scratching hiss.
	let active = l.heart > 0.01;
	if active && loops.is_empty() {
		for heart in [true] {
			commands.spawn((
				AudioPlayer::new(if heart {
					sounds.heart.clone()
				} else {
					sounds.wind.clone()
				}),
				PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
				FxLoop(heart)
			));
		}
	}
	for (e, which, mut sink) in &mut loops {
		if !active {
			commands.entity(e).despawn();
			continue;
		}
		if which.0 {
			sink.set_volume(Volume::Linear(0.8 * l.heart));
			// The heart quickens as the fall goes on.
			sink.set_speed(0.9 + 0.5 * l.heart);
		} else {
			sink.set_volume(Volume::Linear(0.9 * l.wind));
			sink.set_speed(0.7 + 0.6 * l.speed);
		}
	}
	for (e, hum, mut gain, mut sink, leaving) in &mut hums {
		let base = hum_volume(levels::spec(hum.0).style);
		if let Some(mut out) = leaving {
			out.0 += dt;
			let a = (1.0 - out.0 / 1.4).max(0.0);
			if a <= 0.0 {
				commands.entity(e).despawn();
			}
			sink.set_volume(Volume::Linear(base * a * gain.0 * l.hum));
		} else {
			gain.0 = (gain.0 + dt / 1.6).min(1.0);
			sink.set_volume(Volume::Linear(base * gain.0 * gain.0 * l.hum));
		}
		sink.set_speed(l.speed);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_neutral_fx_changes_nothing() {
		let n = neutral();
		assert_eq!((n.veil, n.lids, n.fog, n.tilt, n.sink), (0.0, 0.0, 0.0, 0.0, 0.0));
		assert_eq!((n.speed, n.hum), (1.0, 1.0));
	}
}
