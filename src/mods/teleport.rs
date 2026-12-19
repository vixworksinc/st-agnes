//! The menu's ways of moving you about and into the story.

use super::*;

/// Light on or off: a lamp on the camera.
pub(super) fn toggle_light(
	commands: &mut Commands,
	mods: &mut Mods,
	cam: &Query<Entity, With<WorldCamera>>
) -> String {
	match mods.light.take() {
		Some(e) => {
			commands.entity(e).despawn();
			"Light off.".into()
		}
		None => {
			if let Ok(c) = cam.single() {
				let l = commands
					.spawn((
						PointLight {
							intensity: 400_000.0,
							range: 30.0,
							color: Color::srgb(1.0, 0.97, 0.9),
							shadow_maps_enabled: false,
							..default()
						},
						Transform::from_xyz(0.0, 0.3, 0.0)
					))
					.id();
				commands.entity(c).add_child(l);
				mods.light = Some(l);
			}
			"Light on.".into()
		}
	}
}

/// One floor up or down.
pub(super) fn change_floor(
	up: bool,
	player: &mut Player,
	story: &mut Story
) -> String {
	let k = ((player.pos.y + 1.0) / LEVEL).floor() as i32;
	let k = (k + if up { 1 } else { -1 }).clamp(0, FLOORS as i32 - 1);
	story.been_inside = true;
	// The main hall, just east of the lift: on every floor.
	let yaw = player.yaw;
	player.set_spawn(Vec3::new(-8.0, k as f32 * LEVEL + 0.05, 2.6), yaw);
	if k == 0 {
		"Ground floor.".into()
	} else {
		format!("Floor {k}.")
	}
}

/// In front of the first cabinet not yet photographed.
pub(super) fn go_to_next_file(
	archives: &Archives,
	player: &mut Player,
	story: &mut Story
) -> String {
	match archives.cabinets.iter().find(|c| c.state != FileState::Photographed) {
		Some(c) => {
			let base = c.file_pos - Vec3::Y * 1.325;
			let front = Vec3::new(c.front.x, 0.0, c.front.z).normalize_or(Vec3::NEG_Z);
			let stand = base + front * 1.1;
			let floor = base.y;
			let yaw = front.x.atan2(front.z);
			let spawn = player.spawn;
			player.set_spawn(Vec3::new(stand.x, floor + 0.05, stand.z), yaw);
			player.spawn = spawn;
			story.been_inside = true;
			"In front of the next cabinet.".into()
		}
		None => "Every file's photographed.".into()
	}
}

/// Next to the next teammate.
pub(super) fn go_to_friend(
	net: &crate::net::Net,
	mods: &mut Mods,
	player: &mut Player
) -> String {
	if net.remotes.is_empty() {
		"Nobody else is here.".into()
	} else {
		mods.friend = (mods.friend + 1) % net.remotes.len();
		let r = &net.remotes[mods.friend];
		let (spawn, yaw) = (player.spawn, player.yaw);
		player.set_spawn(r.st.pos + Vec3::new(0.6, 0.05, 0.6), yaw);
		player.spawn = spawn;
		format!("Next to {}.", r.name)
	}
}

/// Every file photographed and the player on the top floor, the fall about to start.
pub(super) fn jump_to_ending(
	mods: &mut Mods,
	player: &mut Player,
	story: &mut Story,
	archives: &mut Archives
) -> String {
	story.intro_done = true;
	story.intro_t = 10.0;
	story.been_inside = true;
	for i in 0..archives.cabinets.len() {
		archives.mark_photographed(i);
	}
	story.all_files = true;
	story.struggle = None;
	let yaw = player.yaw;
	let spawn = player.spawn;
	player.set_spawn(Vec3::new(-8.0, (FLOORS - 1) as f32 * LEVEL, 2.6), yaw);
	player.spawn = spawn;
	mods.fly = false;
	story.fall = Some(0.0);
	mods.pending.push(Act::Close);
	"The ending.".into()
}
