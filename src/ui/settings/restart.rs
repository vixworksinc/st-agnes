use super::*;

/// --restart-test: restart twice and report, to check nothing piles up.
pub(super) fn restart_test(
	mut commands: Commands,
	time: Res<Time>,
	mut menu: ResMut<Menu>,
	mut n: Local<u32>,
	all: Query<()>,
	guards: Query<(), With<crate::guard::Guard>>,
	cams: Query<(), With<WorldCamera>>,
	music: Query<(), With<crate::audio::Ambience>>
) {
	let t = time.elapsed_secs();
	let due = [6.0, 12.0, 16.0];
	if *n < 3 && t > due[*n as usize] {
		info!(
			"restart-test {}: {} entities, {} guards, {} cameras, {} music",
			*n,
			all.iter().count(),
			guards.iter().count(),
			cams.iter().count(),
			music.iter().count()
		);
		if *n < 2 {
			menu.restart = true;
		}
		if *n >= 1 {
			menu.settings_open = *n == 2;
			let path = format!("shots/restart{}.png", *n);
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(path));
		}
		*n += 1;
	}
}

/// --reload-test: from the title to the other level, into it, out, back, in, and twice round
/// again: how long each holds everything up, how it runs after, and what piles up.
#[allow(clippy::too_many_arguments)]
pub(super) fn reload_test(
	mut commands: Commands,
	time: Res<Time<Real>>,
	mut menu: ResMut<Menu>,
	mut controls: ResMut<Controls>,
	mut s: Local<(usize, f32, f32, u32, f32)>,
	(title, map, meshes, images, story): (
		Res<crate::title::Title>,
		Res<crate::world::MapChoice>,
		Res<Assets<Mesh>>,
		Res<Assets<Image>>,
		Res<crate::story::Story>
	),
	all: Query<()>,
	loading: Query<(), With<crate::loading::Loading>>,
	(menu_music, tracks): (Res<crate::audio::MenuLevel>, Query<&AudioSink, With<crate::audio::MenuMusic>>),
	mut exit: MessageWriter<AppExit>
) {
	use crate::world::MapChoice::{Abandoned, Mall, School};
	let dt = time.delta_secs();
	s.2 = s.2.max(dt);
	if menu.restart || !loading.is_empty() {
		return;
	}
	s.1 += dt;
	if s.1 > 1.5 {
		s.3 += 1;
		s.4 = s.4.max(dt);
	}
	if s.1 < 4.0 {
		return;
	}
	info!("reload-test {}: menu music {:.2}, {} playing", s.0, menu_music.0, tracks.iter().count());
	info!(
		"reload-test {}: {:?} title {} outcome {:?}, longest hold {:.1} s, then {:.0} fps (worst {:.0} ms), {} entities, {} meshes, {} images",
		s.0,
		*map,
		title.on,
		story.outcome,
		s.2,
		s.3 as f32 / 2.5,
		s.4 * 1000.0,
		all.iter().len(),
		meshes.len(),
		images.len()
	);
	commands
		.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
		.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/reload{}.png", s.0)));
	match s.0 {
		0 | 8 => (menu.restart, menu.level) = (true, Some(School)),
		1 | 4 | 9 => controls.locked = true,
		2 | 7 => (menu.restart, menu.to_title) = (true, true),
		3 => (menu.restart, menu.level) = (true, Some(Abandoned)),
		5 => (menu.restart, menu.level) = (true, Some(Mall)),
		6 => menu.restart = true,
		_ => {
			exit.write(AppExit::Success);
		}
	}
	*s = (s.0 + 1, 0.0, 0.0, 0, 0.0);
}

/// --leave-test: out to the title screen, and into a new game from there.
pub(super) fn leave_test(
	mut commands: Commands,
	time: Res<Time>,
	mut menu: ResMut<Menu>,
	mut n: Local<usize>,
	mut controls: ResMut<Controls>,
	title: Res<crate::title::Title>,
	guards: Query<(), With<crate::guard::Guard>>,
	mut exit: MessageWriter<AppExit>
) {
	let due = [7.0, 8.0, 14.0, 15.0, 21.0, 23.0];
	// (A test starts in the game; keep it there until it leaves, and once it's back.)
	controls.locked = *n < 1 || *n >= 4;
	if *n >= due.len() || time.elapsed_secs() < due[*n] {
		return;
	}
	info!("leave-test {}: title {}, {} guards", *n, title.on, guards.iter().count());
	match *n {
		1 => {
			menu.restart = true;
			menu.to_title = true;
		}
		5 => {
			exit.write(AppExit::Success);
		}
		i => {
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/leave{i}.png")));
		}
	}
	*n += 1;
}

/// A fresh run without closing the game: everything in the world is cleared, the
/// state reset and the world built again. The window, the settings and the ambient
/// track are left alone.
pub(super) fn restart_in_place(world: &mut World) {
	// Building a level holds everything up for a moment: the loading screen goes up first, and
	// is let onto the monitor, so that's what's there meanwhile and not a frozen game.
	if world.contains_resource::<crate::loading::Covers>() {
		let n = world.resource::<Menu>().covered;
		if n == 0 {
			if let Err(e) = world.run_system_cached(crate::loading::spawn) {
				warn!("no loading screen: {e}");
			}
		}
		if n < 4 {
			world.resource_mut::<Menu>().covered = n + 1;
			return;
		}
		world.resource_mut::<Menu>().covered = 0;
	}
	let began = std::time::Instant::now();
	world.resource_mut::<Menu>().restart = false;
	let leaving = std::mem::take(&mut world.resource_mut::<Menu>().to_title);
	if leaving {
		world.resource_mut::<crate::net::Net>().leave();
	}
	let onward = std::mem::take(&mut world.resource_mut::<Menu>().onward);
	let mut level = world.resource_mut::<Menu>().level.take();
	if crate::journey::on() && !onward && (leaving || level.is_some()) {
		// The story from its beginning, whenever it's the title you're going to.
		level = level.or(Some(crate::world::MapChoice::Mall));
		crate::journey::share::forget();
		world.insert_resource(crate::journey::Journey::default());
		world.insert_resource(crate::journey::store::Basket::default());
		world.insert_resource(crate::journey::phone::Phone::default());
	}
	if let Some(map) = level {
		info!("level: {map:?}");
		world.insert_resource(map);
		crate::world::note_level(map);
	}
	let leaving = leaving || (level.is_some() && !onward);
	world.resource_mut::<Menu>().settings_open = false;

	let doomed: Vec<Entity> = world
		.query_filtered::<Entity, (
			Or<(With<Transform>, With<Node>, With<Camera>, With<AudioPlayer>)>,
			Without<crate::audio::Ambience>,
			Without<crate::audio::MenuMusic>,
			Without<ChildOf>
		)>()
		.iter(world)
		.collect();
	for e in doomed {
		if let Ok(em) = world.get_entity_mut(e) {
			em.despawn();
		}
	}

	macro_rules! reset {
        ($($t:ty),*) => {$(
            world.remove_resource::<$t>();
            world.init_resource::<$t>();
        )*};
    }
	reset!(
		crate::player::Player,
		crate::story::Story,
		crate::story::Windows,
		crate::story::Detection,
		crate::story::StoryProps,
		crate::story::RoomList,
		crate::story::Subtitles,
		crate::archives::Archives,
		crate::readables::Scatter,
		crate::interact::InteractState,
		crate::items::Inventory,
		crate::world::Colliders,
		crate::endgame::Endgame,
		crate::body::HandsUp,
		crate::blood::Shot,
		crate::backrooms::Backrooms,
		crate::backrooms::spawn::Presence,
		crate::backrooms::spawn::Prefetch,
		crate::backrooms::fx::Fx,
		crate::slender::Slender,
		crate::slender::Truce,
		crate::power::PowerState,
		crate::escape::EscapeState,
		crate::hazards::Burst,
		crate::readables::Journal,
		crate::spectate::Watching
	);
	{
		// The guitar game stops; its best scores stay.
		let best = world.resource::<crate::gameplay::guitar::Guitar>().best;
		world.insert_resource(crate::gameplay::guitar::Guitar { best, ..default() });
	}
	// Things of the old level's that only one of the levels has.
	world.remove_resource::<crate::endgame::BackDoor>();
	world.remove_resource::<crate::maps::school::ways::FrontDoors>();
	world.remove_resource::<crate::maps::school::hide::Spots>();
	world.remove_resource::<crate::maps::mall::Tapes>();
	world.remove_resource::<crate::world::Ladders>();
	world.remove_resource::<crate::story::Elevator>();
	world.remove_resource::<crate::guard::NavGraph>();
	world.remove_resource::<crate::security::Security>();
	world.remove_resource::<crate::severed::Floor>();
	world.remove_resource::<crate::security::Vents>();
	world.remove_resource::<crate::photo::Surfaces>();
	world.remove_resource::<crate::antitile::WallSwap>();
	{
		let mut c = world.resource_mut::<Controls>();
		c.frozen = false;
		c.walk_only = false;
		c.held = None;
		c.gaze = None;
		if leaving {
			c.locked = false;
		}
	}
	// (From the title a run begins like the very first one.)
	if !leaving {
		// No second opening scene: straight back in at the start, out of a dip to black.
		let mut s = world.resource_mut::<crate::story::Story>();
		s.intro_done = true;
		s.intro_t = 10.0;
		s.fade = 0.8;
	}
	world.run_schedule(PreStartup);
	world.run_schedule(Startup);
	world.run_schedule(PostStartup);
	info!("level up in {:.1} s", began.elapsed().as_secs_f32());
	if leaving {
		world.resource_mut::<crate::title::Title>().reopen();
		return;
	}
	let mut s = world.resource_mut::<crate::story::Story>();
	s.intro_done = true;
	s.intro_t = 10.0;
	s.fade = 0.8;
}
