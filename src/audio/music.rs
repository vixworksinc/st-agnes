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

/// How far up the main menu's music is, 0 to 1; everything else sits under it by as much.
#[derive(Resource, Default)]
pub struct MenuLevel(pub f32);

/// The main menu's track playing: how long it has been.
#[derive(Component)]
pub struct MenuMusic(f32);

/// How long the menu's track is, and how much of its end plays under its own beginning (so
/// it goes round without a gap).
const MENU_SECS: f32 = 56.0;
const MENU_LAP: f32 = 2.5;

/// The main menu's music: round and round while the title's up, through any loading; pressing
/// play fades it out as the game's own comes in.
pub(super) fn menu_music(
	mut commands: Commands,
	time: Res<Time<Real>>,
	title: Res<crate::title::Title>,
	settings: Res<crate::settings::Settings>,
	bank: Res<Bank>,
	mut level: ResMut<MenuLevel>,
	mut tracks: Query<(Entity, &mut MenuMusic, Option<&mut AudioSink>)>
) {
	let dt = time.delta_secs();
	// (A long frame is a level being built: no jump in the fade for it.)
	let step = dt.min(0.1);
	level.0 = if title.on { (level.0 + step / 1.5).min(1.0) } else { (level.0 - step / 3.0).max(0.0) };
	let mut newest = f32::MAX;
	for (e, mut m, sink) in &mut tracks {
		m.0 += dt;
		newest = newest.min(m.0);
		if level.0 <= 0.0 || m.0 > MENU_SECS + 1.0 {
			commands.entity(e).despawn();
		} else if let Some(mut s) = sink {
			let lap = (m.0 / MENU_LAP).min((MENU_SECS - m.0) / MENU_LAP).clamp(0.0, 1.0);
			s.set_volume(Volume::Linear(MUSIC_VOLUME * settings.music * 2.0 * level.0 * lap.sqrt()));
		}
	}
	if title.on && newest > MENU_SECS - MENU_LAP {
		commands.spawn((
			AudioPlayer::new(bank.menu.clone()),
			PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0)),
			MenuMusic(0.0)
		));
	}
}

/// Seconds the chase track takes to die away once you're dead.
const DEATH_FADE: f32 = 3.0;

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
	(duck, menu): (Res<MusicDuck>, Res<MenuLevel>),
	guards: Query<&Guard>,
	mut chase: Query<(Entity, &mut AudioSink), (With<ChaseMusic>, Without<Ambience>)>,
	mut ambience: Query<&mut AudioSink, With<Ambience>>,
	mut silent: Local<f32>,
	mut sting: Local<bool>,
	mut was_playing: Local<bool>
) {
	let dt = time.delta_secs();
	let hunted = guards
		.iter()
		.any(|g| g.sees && matches!(g.mode, Mode::Chase | Mode::Tackle(_)));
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
	let target = if playing && hunted {
		1.0
	} else {
		0.0
	};
	if caught {
		// Dead: it fades away under the jumpscare.
		level.0 = (level.0 - dt / DEATH_FADE).max(0.0);
	} else if target > level.0 {
		level.0 = (level.0 + dt / 0.25).min(1.0);
	} else {
		level.0 = (level.0 - dt / 0.9).max(0.0);
	}
	let vol = MUSIC_VOLUME * settings.music * 2.0 * duck.0 * (1.0 - menu.0);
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
	(duck, menu): (Res<MusicDuck>, Res<MenuLevel>),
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
		s.set_volume(Volume::Linear(INSIDE_AMB * settings.music * 2.0 * duck.0 * (1.0 - menu.0) * *level));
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
