use super::*;

/// Keeps the ambient track going. Being caught by the guard: jumpscare, the track
/// cuts, then starts again from the beginning.
pub(super) fn music(
	mut commands: Commands,
	time: Res<Time>,
	story: Res<Story>,
	settings: Res<crate::settings::Settings>,
	mut bank: ResMut<Bank>,
	tracks: Query<Entity, With<Ambience>>,
	mut state: Local<(bool, f32)>
) {
	if std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test") {
		return;
	}
	let (ref mut dead, ref mut restart_in) = *state;
	bank.gain = settings.effects;
	// A new run after being caught: ready for the next one.
	if *dead && story.outcome == Outcome::Playing {
		*dead = false;
		*restart_in = 0.0;
	}
	if matches!(story.outcome, Outcome::Caught(_)) && !*dead {
		*dead = true;
		for e in &tracks {
			commands.entity(e).despawn();
		}
		if story.tackled {
			commands.spawn((
				AudioPlayer::new(bank.jumpscare.clone()),
				PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.effects))
			));
		} else {
			let h = bank.files.walkie_close.clone();
			commands.spawn((
				AudioPlayer::new(h),
				PlaybackSettings::DESPAWN.with_volume(Volume::Linear(WALKIE * settings.effects))
			));
		}
		*restart_in = 2.2;
	}
	if *dead && *restart_in > 0.0 {
		*restart_in -= time.delta_secs();
		if *restart_in <= 0.0 {
			commands.spawn((
				AudioPlayer::new(bank.music.clone()),
				PlaybackSettings::LOOP.with_volume(Volume::Linear(MUSIC_VOLUME)),
				Ambience
			));
		}
	}
	// Belt and braces: if the track ever ended up missing while playing, bring it back.
	if !*dead && tracks.is_empty() {
		commands.spawn((
			AudioPlayer::new(bank.music.clone()),
			PlaybackSettings::LOOP.with_volume(Volume::Linear(MUSIC_VOLUME)),
			Ambience
		));
	}
	bank.rng.f();
}

/// The chase track. Up fast when the guard has eyes on you and is coming for you
/// (or jumps you); down within a second once you're out of his sight. Picks up
/// where it left off if he finds you again soon, else starts again from the top.
/// The ambience ducks underneath it.
#[allow(clippy::too_many_arguments)]
pub(super) fn chase_music(
	mut commands: Commands,
	time: Res<Time>,
	story: Res<Story>,
	settings: Res<crate::settings::Settings>,
	bank: Res<Bank>,
	mut level: ResMut<ChaseLevel>,
	duck: Res<MusicDuck>,
	guards: Query<&Guard>,
	mut chase: Query<(Entity, &mut AudioSink), (With<ChaseMusic>, Without<Ambience>)>,
	mut ambience: Query<&mut AudioSink, With<Ambience>>,
	mut silent: Local<f32>,
	mut sting: Local<bool>,
	mut was_playing: Local<bool>
) {
	let dt = time.delta_secs();
	let hunted = guards
		.single()
		.is_ok_and(|g| g.sees && matches!(g.mode, Mode::Chase | Mode::Tackle(_)));
	let playing = story.outcome == Outcome::Playing;
	// The ambush: a jumpscare as he steps out.
	let ambushed = story.ambush.is_some();
	if ambushed && !*sting && playing {
		commands.spawn((
			AudioPlayer::new(bank.jumpscare.clone()),
			PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.effects * 0.9))
		));
	}
	*sting = ambushed;
	let caught = matches!(story.outcome, Outcome::Caught(_));
	// Back to the start (restart / respawn): the chase music stops dead.
	if playing && !*was_playing {
		level.0 = 0.0;
		for (e, _) in &chase {
			commands.entity(e).despawn();
		}
	}
	*was_playing = playing;
	let target = if (playing && hunted) || (caught && level.0 > 0.0) {
		1.0
	} else {
		0.0
	};
	if caught && level.0 > 0.0 {
		// Caught: the chase music keeps going under the jumpscare.
		level.0 = 1.0;
	} else if target > level.0 {
		level.0 = (level.0 + dt / 0.25).min(1.0);
	} else {
		level.0 = (level.0 - dt / 0.9).max(0.0);
	}
	let vol = MUSIC_VOLUME * settings.music * 2.0 * duck.0;
	for mut s in &mut ambience {
		s.set_volume(Volume::Linear(vol * (1.0 - 0.85 * level.0)));
	}
	if level.0 > 0.0 {
		*silent = 0.0;
		match chase.single_mut() {
			Ok((_, mut s)) => {
				s.set_volume(Volume::Linear(vol * 1.1 * level.0));
				if s.is_paused() {
					s.play();
				}
			}
			Err(_) if target > 0.0 => {
				commands.spawn((
					AudioPlayer::new(bank.chase.clone()),
					PlaybackSettings::LOOP.with_volume(Volume::Linear(vol * 1.1 * level.0)),
					ChaseMusic
				));
			}
			Err(_) => {}
		}
	} else {
		*silent += dt;
		for (e, mut s) in &mut chase {
			s.set_volume(Volume::Linear(0.0));
			if !s.is_paused() {
				s.pause();
			}
			if *silent > 8.0 {
				commands.entity(e).despawn();
			}
		}
	}
}

/// The inside-the-building ambience: one loop, faded up while you're in the
/// building (any floor, the basement, the shaft) and down when you're outside.
pub(super) fn inside_ambience(
	mut commands: Commands,
	time: Res<Time>,
	bank: Res<Bank>,
	player: Res<Player>,
	settings: Res<crate::settings::Settings>,
	duck: Res<MusicDuck>,
	mut sinks: Query<&mut AudioSink, With<InsideAmbience>>,
	spawned: Query<(), With<InsideAmbience>>,
	mut level: Local<f32>
) {
	if std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test") {
		return;
	}
	if spawned.is_empty() {
		commands.spawn((
			AudioPlayer::new(bank.files.inside.clone()),
			PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
			InsideAmbience
		));
		*level = 0.0;
		return;
	}
	let inside = crate::story::inside_building(player.pos) || player.pos.y > 1.0 || player.pos.y < -0.5;
	let target = if inside { 1.0 } else { 0.0 };
	let step = time.delta_secs() / 1.5;
	*level = if target > *level {
		(*level + step).min(1.0)
	} else {
		(*level - step).max(0.0)
	};
	for mut s in &mut sinks {
		s.set_volume(Volume::Linear(INSIDE_AMB * settings.music * 2.0 * duck.0 * *level));
	}
}

/// The moment he grabs you (each time the struggle starts): the screamer.
pub(super) fn screamer(
	mut commands: Commands,
	story: Res<Story>,
	bank: Res<Bank>,
	mut was: Local<bool>
) {
	let grabbed = story.struggle.is_some();
	if grabbed && !*was {
		let v = SCREAMER * bank.gain;
		// The first couple of seconds of it, then it fades: the struggle has its own sounds.
		commands.spawn((
			AudioPlayer::new(bank.files.screamer.clone()),
			PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v)),
			Clip { left: 2.5, volume: v }
		));
	}
	*was = grabbed;
}
