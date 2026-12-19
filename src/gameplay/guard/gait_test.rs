//! `--gait-test`: walk him down the top corridor at his patrol and his chase speed, then
//! stand him still, with the camera going along in front of him: six pictures of each
//! (`shots/gait`), a sixth of a stride apart. Then quit.

use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use super::*;

pub(super) fn testing() -> bool {
	std::env::args().any(|a| a == "--gait-test")
}

const SPEEDS: [f32; 3] = [WALK, RUN, 0.0];

#[allow(clippy::too_many_arguments)]
pub(super) fn test(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	mut guards: Query<&mut Guard>,
	mut lamp: Query<&mut Transform, (With<GaitLamp>, Without<Guard>)>,
	mut st: Local<(usize, f32, usize)>,
	mut exit: MessageWriter<AppExit>
) {
	let Ok(mut g) = guards.single_mut() else { return };
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	if lamp.is_empty() {
		commands.spawn((
			GaitLamp,
			PointLight {
				intensity: 120_000.0,
				range: 14.0,
				..default()
			},
			Transform::default()
		));
	}
	if time.elapsed_secs() < 4.0 {
		return;
	}
	let (stage, t, shots) = &mut *st;
	let Some(&v) = SPEEDS.get(*stage) else {
		exit.write(AppExit::Success);
		return;
	};
	let dt = time.delta_secs();
	if *t == 0.0 {
		g.pos = Vec3::new(-46.0, 3.0 * crate::maps::extension::LEVEL, 0.0);
	}
	*t += dt;
	g.held = true;
	g.blind = true;
	g.light_on = false;
	g.yaw = -std::f32::consts::FRAC_PI_2;
	g.look_yaw = g.yaw;
	g.pos.x += v * dt;
	let eye = g.pos + Vec3::new(2.7, 0.0, 0.55);
	player.pos = eye;
	player.vel = Vec3::ZERO;
	let to = g.pos - eye;
	player.yaw = (-to.x).atan2(-to.z);
	player.pitch = -0.2;
	if let Ok(mut l) = lamp.single_mut() {
		l.translation = eye + Vec3::new(-0.6, 2.1, 0.2);
	}
	let gap = if v > 0.0 { gait::stride_len(v) / v / 6.0 } else { 0.7 };
	if *t > 1.5 + gap * *shots as f32 {
		let _ = std::fs::create_dir_all("shots/gait");
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(format!("shots/gait/{stage}_{shots}.png")));
		*shots += 1;
		if *shots == 6 {
			(*stage, *t, *shots) = (*stage + 1, 0.0, 0);
		}
	}
}

#[derive(Component)]
pub(super) struct GaitLamp;
