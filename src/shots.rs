//! `--shots`: fly through a fixed list of viewpoints, save a screenshot at
//! each to `shots/N.png`, then quit. For checking the look without playing.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use crate::{player::Player, Controls};

/// (feet position, yaw, pitch). Yaw 0 faces -Z, PI faces +Z, PI/2 faces -X.
const VIEWS: &[(Vec3, f32, f32)] = &[
	// Outside: the start, looking at the building, then up at the clouds.
	(Vec3::new(1.5, 0.0, -24.0), 3.047, 0.12),
	(Vec3::new(-24.0, 0.0, -17.0), 2.5, 0.05),
	(Vec3::new(1.0, 0.0, -10.5), 3.14159, -0.05),
	// The shed behind the building.
	(Vec3::new(-20.5, 0.0, 19.5), 3.0, -0.05),
	// In the forest, looking back at the building.
	(Vec3::new(30.0, 0.0, 38.0), 2.45, 0.08),
	// Ground floor hall.
	(Vec3::new(0.0, 0.0, -6.6), 3.14159, 0.05),
	// The wing's corridor, the stairwell, an upper ward.
	(Vec3::new(-44.0, 0.0, 0.0), -1.5708, 0.0),
	(Vec3::new(-16.8, 0.0, -2.0), 0.0, 0.25),
	(Vec3::new(-30.0, 4.95, 5.0), 1.5708, 0.0),
	// Top floor by the collapse, and looking up through it from the ground.
	(Vec3::new(-6.0, 14.85, -5.0), 2.6, -0.2),
	(Vec3::new(-0.6, 0.0, 2.9), 3.14159, 1.25),
	// An archive cabinet (fixed placement in --shots), and the guard upstairs.
	(Vec3::new(-34.5, 9.9, -5.8), -0.91, -0.3),
	(Vec3::new(-33.9, 9.9, -0.9), -2.1, -0.18),
	// The buried stairs, the lift from the corridor, and up the shaft from the car roof.
	(Vec3::new(-6.0, 0.0, 2.6), 1.5708, 0.0),
	(Vec3::new(-15.3, 4.95, 0.2), 0.0, 0.0),
	(Vec3::new(-16.8, 4.95, -2.0), 0.0, 0.25),
	(Vec3::new(-14.0, 9.9, -1.8), 0.0, -0.35),
	// Inside a furnished room on floor 1, and the floor 2 hall.
	(Vec3::new(-50.5, 4.95, -7.0), -2.4, -0.25),
	(Vec3::new(-8.0, 9.9, -6.0), -2.5, -0.2),
	// The nurses' station in the middle of the floor 1 hall, and the stairwell's blind north wall.
	(Vec3::new(0.5, 4.95, -5.5), -2.46, -0.22),
	(Vec3::new(-16.8, 11.0, -3.4), 0.0, -0.3),
	// The car park: covered cars and junk.
	(Vec3::new(-31.0, 0.0, -17.0), 2.6, -0.15),
	// Floor 1 corridor and its vents; the security office; a hall camera.
	(Vec3::new(-30.0, 4.95, 0.0), 1.5708, -0.05),
	(Vec3::new(-25.0, 9.9, -2.4), 0.0, -0.12),
	(Vec3::new(2.0, 4.95, 2.0), -2.356, 0.22),
	// Ducts and pipes under a corridor ceiling; the air-con units outside the wing.
	(Vec3::new(-24.0, 4.95, 0.0), 1.5708, 0.5),
	(Vec3::new(-36.0, 0.0, 13.0), 0.0, -0.08),
	// The rooms by what they were for: a ward, the nurses' station, the operating
	// theatre, the chapel, the records room, the ward in the floor 1 hall.
	(Vec3::new(-36.0, 4.95, -1.8), 0.9, -0.22),
	(Vec3::new(-21.0, 4.95, -1.8), 0.7, -0.22),
	(Vec3::new(-36.0, 9.9, -1.8), 0.8, -0.25),
	(Vec3::new(-33.0, 14.85, -4.6), 1.5708, -0.12),
	(Vec3::new(-21.0, 0.0, -1.8), 0.7, -0.2),
	(Vec3::new(4.0, 4.95, -2.5), 0.6, -0.25),
	// The stairs: floor 2 going up, the half landing, and arriving on floor 3.
	(Vec3::new(-16.7, 9.9, -1.8), 0.0, 0.25),
	(Vec3::new(-13.9, 12.4, -7.0), 3.14, 0.25),
	(Vec3::new(-15.3, 14.85, -1.6), 0.0, -0.1),
	// Standing in a sun patch, looking down at your own shadow.
	(Vec3::new(3.3, 0.0, 3.6), 0.35, -0.6),
	// The road: from the spur looking along it, at a grazing angle, and from the car park.
	(Vec3::new(-6.0, 0.0, -36.0), 0.0, 0.0),
	(Vec3::new(-14.0, 0.0, -45.0), 4.71239, -0.02),
	(Vec3::new(-6.0, 0.0, -30.0), 0.0, -0.1),
	(Vec3::new(30.0, 0.0, -44.0), 1.2, -0.05),
	// The car park: from the spur looking at the lot, from the front door along the bays and into the lot, and low along the lot from its far corner.
	(Vec3::new(-6.0, 0.0, -41.0), 3.14159, -0.1),
	(Vec3::new(-2.0, 0.0, -10.5), 1.5708, -0.12),
	(Vec3::new(0.0, 0.0, -10.5), 0.0, -0.25),
	(Vec3::new(22.0, 0.0, -32.5), 1.35, -0.02),
	// Down the bays from the aisle's west end, the aisle's far end looking west, and the booth and barrier.
	(Vec3::new(-41.0, 0.0, -17.1), 4.712, -0.45),
	(Vec3::new(-12.0, 0.0, -18.0), 1.5708, -0.7),
	(Vec3::new(-8.0, 0.0, -27.0), -1.0, -0.05)
];
const SETTLE_FRAMES: u32 = 45;

#[derive(Resource, Default)]
pub struct ShotPlan {
	index:  usize,
	frames: u32
}

pub struct ShotsPlugin;

impl Plugin for ShotsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		if std::env::args().any(|a| a == "--shots") {
			let _ = std::fs::create_dir_all("shots");
			app.init_resource::<ShotPlan>()
				.add_systems(Update, run.after(crate::cursor_lock));
		}
	}
}

fn run(
	mut commands: Commands,
	mut plan: ResMut<ShotPlan>,
	mut player: ResMut<Player>,
	mut controls: ResMut<Controls>,
	mut exit: MessageWriter<AppExit>,
	mut beam: Query<&mut Visibility, With<crate::gameplay::viewmodel::Flashlight>>
) {
	// SHOT_LIGHT: with the flashlight on.
	if std::env::var("SHOT_LIGHT").is_ok() {
		for mut v in &mut beam {
			*v = Visibility::Inherited;
		}
	}
	controls.locked = true; // hides the pause screen
							// SHOT_ONLY=N: just that one view.
	if let Some(n) = std::env::var("SHOT_ONLY").ok().and_then(|v| v.parse::<usize>().ok()) {
		if plan.index < n {
			plan.index = n;
		} else if plan.index > n {
			plan.index = VIEWS.len();
		}
	}
	if plan.index >= VIEWS.len() {
		plan.frames += 1;
		if plan.frames > 120 {
			exit.write(AppExit::Success);
		}
		return;
	}
	// SHOT_AT="x,y,z,yaw,pitch": that one view instead of the list.
	let at = std::env::var("SHOT_AT").ok().and_then(|v| {
		let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
		(n.len() == 5).then(|| (Vec3::new(n[0], n[1], n[2]), n[3], n[4]))
	});
	if at.is_some() && plan.index > 0 {
		plan.index = VIEWS.len();
		return;
	}
	let (pos, yaw, pitch) = at.unwrap_or(VIEWS[plan.index]);
	player.set_spawn(pos, yaw);
	player.pitch = pitch;
	plan.frames += 1;
	let settle = if plan.index == 0 { 240 } else { SETTLE_FRAMES };
	if plan.frames == settle {
		let path = format!("shots/{}.png", plan.index);
		commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
	}
	if plan.frames > settle + 3 {
		plan.frames = 0;
		plan.index += 1;
	}
}
