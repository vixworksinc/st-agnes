//! The `--burst-test` and `--climb-test` scripts.

use super::*;

/// `--burst-test`: stand in the floor 1 corridor, let a pipe go, screenshot the
/// steam, turn both valves, log and exit.
#[allow(clippy::too_many_arguments)]
pub(super) fn test(
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	b: Res<Burst>,
	mut events: MessageWriter<StoryAction>,
	mut shot: Commands,
	mut st: Local<(f32, u32, bool)>,
	mut exit: MessageWriter<AppExit>,
	lights: Query<&Flicker>,
	dbg: Query<
		(
			Entity,
			&GlobalTransform,
			Option<&Name>,
			Option<&bevy::pbr::MeshMaterial3d<StandardMaterial>>,
			Option<&super::Puff>,
			Option<&bevy::camera::primitives::Aabb>
		),
		With<Mesh3d>
	>,
	mats: Res<Assets<StandardMaterial>>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if t < 5.0 {
		return;
	}
	if st.0 == 0.0 {
		player.pos = Vec3::new(
			std::env::var("BURST_X")
				.ok()
				.and_then(|v| v.parse().ok())
				.unwrap_or(-30.0),
			crate::maps::extension::LEVEL,
			0.0
		);
		player.yaw = std::env::var("BURST_YAW")
			.ok()
			.and_then(|v| v.parse().ok())
			.unwrap_or(std::f32::consts::FRAC_PI_2);
		player.pitch = -0.05;
		st.0 = t;
		info!("burst-test: {} flickering lights", lights.iter().count());
		return;
	}
	if let Some(l) = &b.active {
		if l.t
			> std::env::var("BURST_T")
				.ok()
				.and_then(|v| v.parse().ok())
				.unwrap_or(1.2)
			&& !st.2
		{
			st.2 = true;
			shot.spawn((
				PointLight {
					intensity: 3_000_000.0,
					range: 30.0,
					shadow_maps_enabled: false,
					..default()
				},
				Transform::from_xyz(-30.5, 6.3, 0.0)
			));
			for (e, g, n, m, p, a) in &dbg {
				let Some(a) = a else { continue };
				let mt = g.affine().matrix3;
				let h = Vec3::from(a.half_extents);
				let ex = Vec3::new(
					mt.x_axis.x.abs() * h.x + mt.y_axis.x.abs() * h.y + mt.z_axis.x.abs() * h.z,
					mt.x_axis.y.abs() * h.x + mt.y_axis.y.abs() * h.y + mt.z_axis.y.abs() * h.z,
					mt.x_axis.z.abs() * h.x + mt.y_axis.z.abs() * h.y + mt.z_axis.z.abs() * h.z
				);
				let c = g.transform_point(Vec3::from(a.center));
				if p.is_none()
					&& ex.y < 0.3
					&& (ex.x > 0.7 || ex.z > 0.7)
					&& (-45.0..-15.0).contains(&c.x)
					&& (5.0..8.0).contains(&c.y)
				{
					let am = m
						.and_then(|m| mats.get(&m.0))
						.map(|m| format!("{:?} {:?} unlit={}", m.alpha_mode, m.base_color, m.unlit))
						.unwrap_or_default();
					info!("DBG {e:?} {:?} c={:?} ex={:?} {am}", n, c, ex);
				}
			}
			shot.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk("shots/burst.png"));
			info!("burst-test: burst at {} ", l.at);
		}
		if l.t > 2.5 && t - st.0 > 0.4 {
			st.0 = t;
			events.write(StoryAction::Valve((st.1 / TURNS) as usize % 2));
			st.1 += 1;
		}
	} else if st.2 {
		info!("burst-test: shut after {} turns", st.1);
		exit.write(AppExit::Success);
	}
	if t > 40.0 {
		info!("burst-test: timed out");
		exit.write(AppExit::Success);
	}
}

/// `--climb-test`: walk up every flight from floor 1 to the top, logging where you get to.
pub fn climb_test(
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut st: Local<(u32, f32)>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if t < 5.0 {
		return;
	}
	if st.0 == 0 {
		player.pos = Vec3::new(-15.75, crate::maps::extension::LEVEL * 2.0, 0.6);
		st.0 = 1;
		st.1 = t;
	}
	// Each flight: up the west half facing north, across, up the east half facing south.
	let phase = ((t - st.1) / 3.0) as u32;
	let flight = phase / 3;
	if flight >= (crate::maps::extension::FLOORS - 3) as u32 {
		info!(
			"climb-test: ended at {:?} (top floor is y {})",
			player.pos,
			(crate::maps::extension::FLOORS - 1) as f32 * crate::maps::extension::LEVEL
		);
		exit.write(AppExit::Success);
		return;
	}
	player.yaw = match phase % 3 {
		0 => 0.0,
		1 => -std::f32::consts::FRAC_PI_2,
		_ => std::f32::consts::PI
	};
	if phase % 3 == 1 && (t - st.1) % 3.0 > 1.2 {
		keys.release(KeyCode::KeyW);
	} else {
		keys.press(KeyCode::KeyW);
	}
	if ((t - st.1) % 3.0) < 0.02 {
		info!("climb-test: phase {phase} at {:?}", player.pos);
	}
	if phase % 3 == 2 && (t - st.1) % 3.0 > 2.5 {
		// Off the top landing and back to the west half of the next flight.
		player.pos.x = -16.7;
	}
}

#[test]
fn puff_alpha_is_soft_and_zero_at_the_rim() {
	use super::burst::puff_alpha;
	assert_eq!(puff_alpha(1.0), 0.0);
	assert_eq!(puff_alpha(1.5), 0.0);
	assert_eq!(puff_alpha(0.0), 1.0);
	assert!(puff_alpha(0.5) > puff_alpha(0.8));
}
