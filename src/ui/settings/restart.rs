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

/// A fresh run without closing the game: everything in the world is cleared, the
/// state reset and the world built again. The window, the settings and the ambient
/// track are left alone.
pub(super) fn restart_in_place(world: &mut World) {
	world.resource_mut::<Menu>().restart = false;
	world.resource_mut::<Menu>().settings_open = false;

	let doomed: Vec<Entity> = world
		.query_filtered::<Entity, (
			Or<(With<Transform>, With<Node>, With<Camera>, With<AudioPlayer>)>,
			Without<crate::audio::Ambience>,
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
		crate::backrooms::Backrooms,
		crate::backrooms::spawn::Presence,
		crate::backrooms::spawn::Prefetch,
		crate::backrooms::fx::Fx
	);
	world.remove_resource::<crate::world::Ladders>();
	world.remove_resource::<crate::story::Elevator>();
	world.remove_resource::<crate::guard::NavGraph>();
	world.remove_resource::<crate::security::Security>();
	world.remove_resource::<crate::security::Vents>();
	world.remove_resource::<crate::antitile::WallSwap>();
	{
		let mut c = world.resource_mut::<Controls>();
		c.frozen = false;
		c.walk_only = false;
	}
	{
		// No second opening scene: straight back in at the start, out of a dip to black.
		let mut s = world.resource_mut::<crate::story::Story>();
		s.intro_done = true;
		s.intro_t = 10.0;
		s.fade = 0.8;
	}
	world.run_schedule(PreStartup);
	world.run_schedule(Startup);
	world.run_schedule(PostStartup);
	let mut s = world.resource_mut::<crate::story::Story>();
	s.intro_done = true;
	s.intro_t = 10.0;
	s.fade = 0.8;
}
