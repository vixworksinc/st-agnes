//! The `--fall-test` and `--falldeath-test` scripts.

use super::*;

/// `--fall-test`: on the top floor with every file, he catches you; screenshots of each beat.
pub(super) fn test(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut taken: Local<usize>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if t < 6.0 {
		player.pos = Vec3::new(-8.0, (FLOORS - 1) as f32 * LEVEL, 2.6);
		return;
	}
	if story.fall.is_none() && story.outcome == Outcome::Playing {
		crate::struggle::tackled(&mut story, "test");
	}
	let f = story.fall.unwrap_or(0.0);
	let at = [1.2, 2.6, 3.6, 11.0, 13.5, 17.5, 21.5, 25.0, 28.5];
	if *taken < at.len() && f >= at[*taken] {
		info!("fall-test: shot {} at {:.1}s, eye {:?}", *taken, f, player.pos);
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!(
				"shots/fall_{}.png",
				*taken
			)));
		*taken += 1;
	}
	if story.outcome != Outcome::Playing && story.ended > 5.0 {
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk("shots/fall_end.png"));
		info!("fall-test: outcome {:?} fell {}", story.outcome, story.fell);
	}
	if story.ended > 5.5 {
		exit.write(AppExit::Success);
	}
}

/// `--falldeath-test`: an 8 m drop (lives), then a 16 m drop (dies).
pub fn falldeath_test(
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut st: Local<u32>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if t > 6.0 && *st == 0 {
		player.pos = Vec3::new(1.5, 8.0, -26.0);
		player.vel = Vec3::ZERO;
		*st = 1;
	}
	if t > 9.0 && *st == 1 {
		info!("falldeath-test: after 8 m, outcome {:?}", story.outcome);
		player.pos = Vec3::new(1.5, 16.0, -26.0);
		player.vel = Vec3::ZERO;
		*st = 2;
	}
	if t > 12.0 && *st == 2 {
		info!("falldeath-test: after 16 m, outcome {:?}", story.outcome);
		exit.write(AppExit::Success);
	}
}
