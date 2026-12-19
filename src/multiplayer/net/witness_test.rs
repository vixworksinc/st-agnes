//! `--witness-test`: one copy, with a make-believe teammate in the room. The guard has
//! them, they lose, and you watch it happen. Pictures in `shots/witness_N.png`.

use super::*;

pub(super) fn witness_test(
	mut commands: Commands,
	time: Res<Time>,
	mut net: ResMut<Net>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut guards: Query<&mut Guard>,
	mut st: Local<(f32, usize)>,
	mut voice: MessageWriter<VoiceIn>,
	drops: Query<&Mesh3d, With<crate::blood::Drop>>,
	mut exit: MessageWriter<AppExit>
) {
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	let floor = 4.95;
	let them = Vec3::new(-29.4, floor, 5.0);
	// Pushed along the wall, looking at them from the side.
	player.pos = Vec3::new(-29.7, floor, 2.4);
	player.vel = Vec3::ZERO;
	player.yaw = std::f32::consts::PI;
	player.pitch = -0.3;
	if st.0 > 6.6 {
		// Closer, for what's on the floor.
		player.pos = Vec3::new(-30.6, floor, 3.5);
		player.pitch = -0.75;
	}
	if time.elapsed_secs() < 6.0 {
		return;
	}
	st.0 += time.delta_secs();
	let t = st.0 - 1.5;
	if net.remotes.is_empty() {
		ROLE.store(1, Ordering::Relaxed);
		net.ready = true;
		commands.spawn((
			PointLight {
				intensity: 60_000.0,
				range: 8.0,
				..default()
			},
			Transform::from_xyz(-29.6, floor + 2.2, 3.2)
		));
		net.remotes.push(Remote {
			id:     9,
			name:   "Sam".into(),
			st:     RemoteState {
				pos: them,
				yaw: std::f32::consts::FRAC_PI_2,
				height: 1.75,
				on_ground: true,
				struggling: true,
				..default()
			},
			shown:  them,
			last:   0.0,
			body:   Vec::new(),
			tag:    None,
			torch:  None,
			dead:   None,
			acted:  false,
			fought: 99.0,
			top:    floor,
			gait:   Gait::default(),
			look:   None,
			built:  None
		});
	}
	if t < 0.0 {
		for mut g in &mut guards {
			g.pos = them - Vec3::X;
			g.blind = true;
			g.mode = Mode::Tackle(0.0);
		}
	} else if !net.remotes[0].st.caught {
		net.remotes[0].st.struggling = false;
		net.remotes[0].st.caught = true;
	}
	// They never stop talking (silence, so the test is quiet): the name has to go by itself.
	voice.write(VoiceIn {
		id:      9,
		pos:     them,
		chan:    1,
		samples: vec![0; 160]
	});
	let marks = [-0.6, 0.5, 0.75, 1.0, 1.4, 1.8, 2.3, 2.9, 3.4, 3.8, 4.4, 6.0, 12.0];
	if st.1 < marks.len() && t > marks[st.1] {
		let _ = std::fs::create_dir_all("shots");
		info!("witness: t {t:.2}, {} drops in the air", drops.iter().count());
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/witness_{}.png", st.1)));
		st.1 += 1;
	}
	if t > 13.0 {
		exit.write(AppExit::Success);
	}
}
