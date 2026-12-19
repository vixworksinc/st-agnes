//! `--slender-test`: a page up close, the page being read, the figure far off in the
//! beam, and the figure close with static; screenshots in `shots/slender/`.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{logic, pages::ReaderRoot, spawn::Page, Slender, Take};
use crate::{player::Player, story::Story, Controls};

fn shot(
	commands: &mut Commands,
	name: &str
) {
	commands
		.spawn(Screenshot::primary_window())
		.observe(save_to_disk(format!("shots/slender/{name}.png")));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut controls: ResMut<Controls>,
	mut story: ResMut<Story>,
	mut slender: ResMut<Slender>,
	pages: Query<(&Page, &Transform)>,
	readers: Query<Entity, With<ReaderRoot>>,
	mut take: MessageWriter<Take>,
	mut exit: MessageWriter<AppExit>,
	mut st: Local<(usize, u32)>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	story.run_time = story.run_time.max(400.0);
	controls.locked = true;
	slender.hold = true;
	if t < 7.0 {
		let _ = std::fs::create_dir_all("shots/slender");
		return;
	}
	st.1 += 1;
	let frames = st.1;
	match st.0 {
		0 => {
			let n = pages.iter().count();
			if frames == 1 {
				for (p, tr) in &pages {
					info!("slender-test: page {} at {:.2}", p.index, tr.translation);
				}
				info!("slender-test: {n} pages placed");
			}
			let want = std::env::var("SLENDER_PAGE")
				.ok()
				.and_then(|v| v.parse().ok())
				.unwrap_or(0usize);
			let Some((_, tr)) = pages.iter().find(|(p, _)| p.index == want) else {
				if frames > 120 {
					info!("slender-test: page {want} never appeared");
					exit.write(AppExit::Success);
				}
				return;
			};
			let n = tr.rotation * Vec3::Z;
			let stand = tr.translation + n * 0.9;
			player.vel = Vec3::ZERO;
			player.pos = Vec3::new(stand.x, stand.y - 1.45 + 0.02, stand.z);
			player.yaw = logic::yaw_to(player.pos, tr.translation);
			player.pitch = 0.0;
			if frames == 50 {
				shot(&mut commands, "page");
			}
			if frames > 56 {
				st.0 = 1;
				st.1 = 0;
			}
		}
		1 => {
			if frames == 1 {
				take.write(Take(5));
			}
			if frames == 25 {
				shot(&mut commands, "read");
			}
			if frames > 30 {
				for e in &readers {
					commands.entity(e).despawn();
				}
				st.0 = 2;
				st.1 = 0;
			}
		}
		2 | 3 => {
			let far = st.0 == 2;
			let at = Vec3::new(0.0, 0.02, 16.0);
			player.pos = at;
			player.yaw = std::f32::consts::PI;
			player.pitch = 0.0;
			let d = if far { 15.0 } else { 3.6 };
			let p = Vec3::new(at.x, at.y, at.z + d);
			slender.pos = Some(p);
			slender.yaw = logic::yaw_to(p, player.pos);
			slender.got = [true, true, true, true, false, false, false, false];
			slender.observed = true;
			if frames == 50 {
				shot(&mut commands, if far { "far" } else { "near" });
			}
			if frames > 56 {
				st.0 += 1;
				st.1 = 0;
			}
		}
		_ => {
			if frames > 10 {
				exit.write(AppExit::Success);
			}
		}
	}
}
