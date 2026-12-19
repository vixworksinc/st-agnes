use super::*;

/// Your own footsteps, landings, the ladder.
#[allow(clippy::too_many_arguments)]
pub(super) fn player_sounds(
	mut commands: Commands,
	mut bank: ResMut<Bank>,
	player: Res<Player>,
	story: Res<Story>,
	ladders: Option<Res<Ladders>>,
	torch: Option<Res<FlashlightState>>,
	map: Res<MapChoice>,
	mut last: Local<Option<(f32, bool, f32, f32, bool)>>
) {
	let (prev_bob, was_ground, air, climbed, torch_on) =
		last.unwrap_or((player.bob_time, true, 0.0, player.pos.y, false));
	let inside = crate::story::inside_building(player.pos) || player.pos.y > 1.0;
	let _ = inside; // (Footsteps themselves are the looping recordings in `footsteps`.)
	let step = (player.bob_time / std::f32::consts::PI).floor() != (prev_bob / std::f32::consts::PI).floor();
	// Splashing through a puddle or the flooded back room: a splash every step.
	if step && player.on_ground && story.outcome == Outcome::Playing && wet(&player, &map) {
		let v = PUDDLE
			* if player.crouching {
				0.4
			} else if player.sprinting {
				1.2
			} else {
				1.0
			};
		let h = bank.files.puddle.clone();
		play_handle(&mut commands, &mut bank, h, v, None);
	}
	let air = if player.on_ground { 0.0 } else { air + 1.0 / 60.0 };
	if player.on_ground && !was_ground && air > 0.25 {
		play(&mut commands, &mut bank, Sfx::Land, (0.25 + air).min(0.8), None);
	}
	// Rungs: a clank every 30 cm climbed.
	let on_ladder = ladders.is_some_and(|l| l.0.iter().any(|z| z.contains(player.pos + Vec3::Y * 0.4)));
	let mut climbed = climbed;
	if on_ladder {
		// (Silent: no rung clanks.)
		if (player.pos.y - climbed).abs() > 0.3 {
			climbed = player.pos.y;
		}
	} else {
		climbed = player.pos.y;
	}
	let on = torch.as_ref().is_some_and(|t| t.on);
	if on != torch_on && last.is_some() {
		play(&mut commands, &mut bank, Sfx::Click, 0.35, None);
	}
	*last = Some((player.bob_time, player.on_ground, air, climbed, on));
}

/// One `Noise` event, played as the sound it stands for (picked out by its radius).
pub(super) fn noise_sound(
	commands: &mut Commands,
	bank: &mut Bank,
	at: &Vec3,
	radius: &f32,
	ear: Vec3
) {
	let here = |at: Vec3| {
		if at.distance(ear) < 6.0 {
			None
		} else {
			Some((at, ear, 8.0))
		}
	};
	let r = *radius;
	if (r - 22.5).abs() < 0.01 {
		// A window going in: right in front of you, so full and unpanned.
		let h = bank.files.window_smash.clone();
		play_handle(commands, bank, h, WINDOW_SMASH, here(*at));
	} else if (r - 31.0).abs() < 0.01 {
		// A body hitting the floor: the tackle, or throwing him off.
		play(commands, bank, Sfx::Land, 1.0, here(*at));
	} else if (r - 31.5).abs() < 0.01 {
		// Scuffling on the floor.
		play(commands, bank, Sfx::Land, 0.4, here(*at));
	} else if r >= 200.0 {
		// A camera tripping: silent (the beeping was too much).
	} else if (r - 27.0).abs() < 0.01 {
		// A pipe bursting right beside you.
		play(commands, bank, Sfx::Burst, 1.0, here(*at));
	} else if (r - 27.5).abs() < 0.01 {
		play(commands, bank, Sfx::Hiss, 0.7, Some((*at, ear, 6.0)));
	} else if (r - 0.31).abs() < 0.001 {
		// A strip light stuttering: only the recorded buzz looping on it (`flicker_buzz`);
		// the synthesised crack on top was a harsh burst of static.
	} else if (r - LADDER_NOISE).abs() < 0.001 {
		// Up or down the shaft ladder: the start of the recording, as long as the climb.
		let v = LADDER * bank.gain;
		commands.spawn((
			AudioPlayer::new(bank.files.ladder.clone()),
			PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v)),
			Clip {
				left:   CLIMB_SECS,
				volume: v
			}
		));
	} else if (r - 0.32).abs() < 0.001 {
		play(commands, bank, Sfx::Creak, 0.8, Some((*at, ear, 4.0)));
		play(commands, bank, Sfx::Clank, 0.5, Some((*at, ear, 4.0)));
	} else if (r - crate::ending::THUD).abs() < 0.01 {
		// Hitting the bottom of the shaft: the recorded crash.
		let h = bank.files.crash.clone();
		play_handle(commands, bank, h, CRASH, None);
	} else if (r - crate::ending::SIREN).abs() < 0.01 {
		let h = bank.files.police.clone();
		play_handle(commands, bank, h, POLICE, None);
	} else if (r - 14.0).abs() < 0.01 {
		// Prying the lift doors apart (story.rs).
		let h = bank.files.lift_doors.clone();
		play_handle(commands, bank, h, LIFT_DOORS, here(*at));
	} else if (r - 10.0).abs() < 0.01 {
		// Forcing the rusted hatch in the lift car roof open, just overhead.
		let h = bank.files.lift_hatch.clone();
		play_handle(commands, bank, h, LIFT_HATCH, here(*at));
	} else if (19.0..19.5).contains(&r) || (r - 6.5).abs() < 0.01 {
		// The generator slipping up or catching (power/): its own recordings play those
		// (power::systems::generator_sound); the guard still hears the noise.
	} else if (r - 48.0).abs() < 0.3 {
		play(commands, bank, Sfx::Bang, 1.0, Some((*at, ear, 18.0)));
	}
}

/// Things you do to the world: glass, drawers, the phone, firecrackers, the lift.
#[allow(clippy::too_many_arguments)]
pub(super) fn world_sounds(
	mut commands: Commands,
	mut bank: ResMut<Bank>,
	mut noise: MessageReader<Noise>,
	player: Res<Player>,
	archives: Res<Archives>,
	inv: Option<Res<Inventory>>,
	story: Res<Story>,
	lift: Option<Res<crate::story::Elevator>>,
	sec: Option<Res<crate::security::Security>>,
	mut powered: Local<Option<bool>>,
	mut last: Local<(Vec<FileState>, usize, f32, u32, bool, f32)>
) {
	// The cameras going dead: a relay clunk and a falling whine.
	let now_on = sec.as_ref().map(|s| s.powered);
	if *powered == Some(true) && now_on == Some(false) {
		let h = bank.files.cameras_off.clone();
		play_handle(&mut commands, &mut bank, h, CAMERAS_OFF, None);
	}
	*powered = now_on;
	let ear = player.pos + Vec3::Y * 1.6;
	// The one-off sounds below happen right beside whoever made them, so they play
	// full and unpanned. One from a teammate's machine (co-op) is somewhere else:
	// then it comes from there, fading with distance.
	for Noise(at, radius) in noise.read() {
		noise_sound(&mut commands, &mut bank, at, radius, ear);
	}
	let (ref mut files, ref mut placed, ref mut shutter, ref mut door, ref mut hatch, ref mut fade) = *last;
	// Drawers and files.
	let now: Vec<FileState> = archives.cabinets.iter().map(|c| c.state).collect();
	if files.len() == now.len() {
		for (i, c) in archives.cabinets.iter().enumerate() {
			match (files[i], c.state) {
				(FileState::Closed, FileState::Open) => {
					play(&mut commands, &mut bank, Sfx::Drawer, 0.7, Some((c.file_pos, ear, 6.0)))
				}
				(FileState::Open, FileState::Out) => {
					play(&mut commands, &mut bank, Sfx::Paper, 0.6, Some((c.file_pos, ear, 4.0)))
				}
				_ => {}
			}
		}
	}
	*files = now;
	// The phone and the firecrackers.
	if let Some(inv) = inv {
		if inv.shutter > *shutter + 0.05 {
			play(&mut commands, &mut bank, Sfx::Shutter, 0.5, None);
		}
		*shutter = inv.shutter;
		let n = inv.placed.len();
		if n > *placed {
			play(&mut commands, &mut bank, Sfx::Click, 0.5, None);
		} else if n == 0 && *placed > 0 {
			play(&mut commands, &mut bank, Sfx::Beep, 0.5, None);
		}
		*placed = n;
	}
	// Rattling the chained front door.
	*door = story.door_tries;
	// The lift hatch, and the thump of climbing through it.
	if let Some(lift) = lift {
		// (The hatch opening is the recording, on its noise above.)
		*hatch = lift.hatch_open;
	}
	*fade = story.fade;
}

/// The guard: his boots, his torch clicking, and his walkie every 30-50 seconds.
#[allow(clippy::too_many_arguments)]
pub(super) fn guard_sounds(
	time: Res<Time>,
	mut commands: Commands,
	mut bank: ResMut<Bank>,
	player: Res<Player>,
	guards: Query<&Guard>,
	mut who: Local<u8>,
	mut last: Local<Option<(Vec3, f32, bool, bool)>>,
	mut chirp_in: Local<Option<f32>>,
	mut close: Local<(bool, f32)>
) {
	// (Whatever walks the school carries no radio.)
	if crate::world::school() {
		return;
	}
	let Some(g) = crate::guard::nearest(guards.iter(), player.pos) else { return };
	if *who != g.id {
		*who = g.id;
		*last = None;
	}
	let dt = time.delta_secs();
	let ear = player.pos + Vec3::Y * 1.6;
	let src = g.pos + Vec3::Y * 1.2;
	// Every 30-50 seconds his walkie goes: the close take when he's near you on your
	// floor (panned and fading with distance), else the far take, which already sounds
	// distant, so it's only panned toward him and always heard. And when he comes near,
	// it crackles within a few seconds (if it hasn't for 15), so you hear him close by.
	if chirp_in.is_none() {
		*chirp_in = Some(30.0 + bank.rng.f() * 20.0);
	}
	let (ref mut was_near, ref mut since) = *close;
	*since += dt;
	let is_near = near(src, ear);
	let left = chirp_in.as_mut().unwrap();
	if is_near && !*was_near && *since > 15.0 {
		*left = left.min(1.0 + bank.rng.f() * 2.5);
	}
	*was_near = is_near;
	*left -= dt;
	if *left <= 0.0 {
		*chirp_in = Some(30.0 + bank.rng.f() * 20.0);
		*since = 0.0;
		if is_near {
			let h = bank.files.walkie_close.clone();
			play_handle(&mut commands, &mut bank, h, WALKIE_CLOSE, Some((src, ear, 14.0)));
		} else {
			let h = bank.files.walkie_far.clone();
			let pan = ear + (src - ear).normalize_or_zero();
			commands.spawn((
				AudioPlayer::new(h),
				PlaybackSettings::DESPAWN
					.with_spatial(true)
					.with_volume(Volume::Linear(WALKIE_FAR * bank.gain)),
				Transform::from_translation(pan)
			));
		}
	}
	let (prev, walked, light, investigating) = last.unwrap_or((g.pos, 0.0, g.light_on, false));
	let mut walked = walked + Vec2::new(g.pos.x - prev.x, g.pos.z - prev.z).length();
	if walked > 0.72 {
		// (His steps are the footsteps recording, looping in `guard_steps`.)
		walked = 0.0;
	}
	if g.light_on != light {
		play(
			&mut commands,
			&mut bank,
			Sfx::Click,
			0.6,
			Some((g.pos + Vec3::Y * 1.2, ear, 4.0))
		);
	}
	let now = matches!(g.mode, Mode::Investigate);
	let _ = investigating; // (No extra walkie when he heads for a noise: it's on its 30-50 s timer.)
	*last = Some((g.pos, walked, g.light_on, now));
}

/// The guard's footsteps: the indoor footsteps recording looping, a little slower and deeper
/// than yours, panned toward him and fading with distance (and through floors) while he moves.
pub(super) fn guard_steps(
	mut commands: Commands,
	time: Res<Time>,
	bank: Res<Bank>,
	player: Res<Player>,
	story: Res<Story>,
	guards: Query<&Guard>,
	mut sinks: Query<(&mut SpatialAudioSink, &mut Transform), With<super::GuardSteps>>,
	spawned: Query<(), With<super::GuardSteps>>,
	mut last: Local<Option<(u8, Vec3)>>,
	mut level: Local<f32>
) {
	let Some(g) = crate::guard::nearest(guards.iter(), player.pos) else {
		// Nobody about: no steps.
		*last = None;
		*level = 0.0;
		for (sink, _) in &sinks {
			sink.pause();
		}
		return;
	};
	let dt = time.delta_secs().max(1e-4);
	let speed = last.filter(|l| l.0 == g.id).map(|(_, p)| Vec2::new(g.pos.x - p.x, g.pos.z - p.z).length() / dt).unwrap_or(0.0);
	*last = Some((g.id, g.pos));
	let ear = player.pos + Vec3::Y * 1.6;
	let d = g.pos - ear;
	let mut v = super::GUARD_STEPS * bank.gain / (1.0 + (d.length() / 9.0).powi(2));
	if d.y.abs() > 2.5 {
		v *= 0.3;
	}
	let running = matches!(g.mode, Mode::Chase);
	let moving = speed > 0.4 && story.outcome == Outcome::Playing;
	let target = if moving { 1.0 } else { 0.0 };
	*level = if target > *level {
		(*level + dt / 0.08).min(1.0)
	} else {
		(*level - dt / 0.15).max(0.0)
	};
	let v = v * *level * if running { 1.3 } else { 1.0 };
	let pos = ear + d.normalize_or_zero();
	if spawned.is_empty() {
		if v > 0.0 {
			commands.spawn((
				AudioPlayer::new(bank.files.steps_indoor.clone()),
				PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)).with_spatial(true),
				Transform::from_translation(pos),
				super::GuardSteps
			));
		}
		return;
	}
	for (mut sink, mut t) in &mut sinks {
		t.translation = pos;
		sink.set_volume(Volume::Linear(v));
		sink.set_speed(if running { 1.15 } else { 0.85 });
		if v > 0.001 && sink.is_paused() {
			sink.play();
		} else if v <= 0.001 && !sink.is_paused() {
			sink.pause();
		}
	}
}

/// Is the guard near enough for the close walkie take: on your floor, within 12 m.
pub(super) fn near(
	src: Vec3,
	ear: Vec3
) -> bool {
	let d = src - ear;
	d.length() < 12.0 && d.y.abs() < 2.5
}

/// Feet in a puddle or wading in the flood (only the abandoned building has water).
pub(super) fn wet(
	player: &Player,
	map: &MapChoice
) -> bool {
	*map == MapChoice::Abandoned && crate::maps::abandoned::in_water(player.pos)
}

/// Your footsteps: the indoor or grass recording loops while you walk, faster when
/// you sprint, quieter crouched, and pauses the moment you stop. In water the
/// splashes take over (`player_sounds`).
#[allow(clippy::too_many_arguments)]
pub(super) fn footsteps(
	mut commands: Commands,
	time: Res<Time>,
	bank: Res<Bank>,
	player: Res<Player>,
	story: Res<Story>,
	map: Res<MapChoice>,
	ladders: Option<Res<Ladders>>,
	mut loops: Query<(&StepLoop, &mut AudioSink)>,
	spawned: Query<&StepLoop>,
	mut level: Local<[f32; 2]>
) {
	let indoor = crate::story::inside_building(player.pos) || player.pos.y > 1.0;
	let on_ladder = ladders.is_some_and(|l| l.0.iter().any(|z| z.contains(player.pos + Vec3::Y * 0.4)));
	let walking = story.outcome == Outcome::Playing
		&& player.on_ground
		&& player.speed > 0.6
		&& player.hide.is_none()
		&& !on_ladder
		&& !wet(&player, &map);
	let (vol, speed) = if player.crouching {
		(STEPS_CROUCH, 0.8)
	} else if player.sprinting {
		(STEPS_SPRINT, 1.3)
	} else {
		(STEPS_WALK, 1.0)
	};
	let dt = time.delta_secs();
	for (i, which) in [true, false].into_iter().enumerate() {
		let target = if walking && indoor == which { 1.0 } else { 0.0 };
		// A quick fade either way, so starting and stopping don't click.
		level[i] = if target > level[i] {
			(level[i] + dt / 0.06).min(1.0)
		} else {
			(level[i] - dt / 0.1).max(0.0)
		};
		if target > 0.0 && !spawned.iter().any(|s| s.indoor == which) {
			let h = if which {
				bank.files.steps_indoor.clone()
			} else {
				bank.files.steps_grass.clone()
			};
			commands.spawn((
				AudioPlayer::new(h),
				PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
				StepLoop { indoor: which }
			));
		}
	}
	for (s, mut sink) in &mut loops {
		let l = level[if s.indoor { 0 } else { 1 }];
		if l > 0.0 {
			sink.set_volume(Volume::Linear(vol * bank.gain * l));
			sink.set_speed(speed);
			if sink.is_paused() {
				sink.play();
			}
		} else if !sink.is_paused() {
			sink.set_volume(Volume::Linear(0.0));
			sink.pause();
		}
	}
}

/// The flickering strip lights: the recorded buzz and crackle loops, panned toward
/// the nearest one that still works and fading with distance (and through floors).
pub(super) fn flicker_buzz(
	mut commands: Commands,
	bank: Res<Bank>,
	player: Res<Player>,
	story: Res<Story>,
	lights: Query<(&Flicker, &GlobalTransform)>,
	mut buzz: Query<(&mut SpatialAudioSink, &mut Transform), With<FlickerBuzz>>,
	spawned: Query<(), With<FlickerBuzz>>
) {
	let ear = player.pos + Vec3::Y * 1.6;
	// The tubes hang just under their floor's ceiling, so a tube's storey is read
	// from a couple of metres below it; muffled only when it's on another floor.
	let storey = |y: f32| ((y + 0.6) / crate::maps::extension::LEVEL).floor();
	let loudness = |at: Vec3| {
		let mut v = FLICKER * bank.gain / (1.0 + ((at - ear).length() / 3.5).powi(2));
		if storey(at.y - 2.0) != storey(player.pos.y) {
			v *= 0.15;
		}
		v
	};
	// The loudest working tube (not just the nearest: one through the floor may be closer).
	let loudest = lights
		.iter()
		.filter(|(f, _)| !f.dead)
		.map(|(_, t)| t.translation())
		.map(|at| (at, loudness(at)))
		.max_by(|a, b| a.1.total_cmp(&b.1));
	let (mut v, mut pos) = (0.0, ear);
	if let Some((at, l)) = loudest {
		if l >= 0.004 {
			v = l;
			pos = ear + (at - ear).normalize_or_zero();
		}
	}
	if story.outcome != Outcome::Playing {
		v = 0.0;
	}
	if spawned.is_empty() {
		if v > 0.0 {
			commands.spawn((
				AudioPlayer::new(bank.files.flicker.clone()),
				PlaybackSettings::LOOP
					.with_volume(Volume::Linear(0.0))
					.with_spatial(true),
				Transform::from_translation(pos),
				FlickerBuzz
			));
		}
		return;
	}
	for (mut sink, mut t) in &mut buzz {
		t.translation = pos;
		sink.set_volume(Volume::Linear(v));
		if v > 0.0 && sink.is_paused() {
			sink.play();
		} else if v == 0.0 && !sink.is_paused() {
			sink.pause();
		}
	}
}
