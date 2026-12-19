//! What you carry, in motion: footstep noise and raising or lowering each item.

use super::*;

/// Running and hard landings are heard; walking and crouching aren't.
pub(super) fn footsteps(
	time: Res<Time>,
	player: Res<Player>,
	mut noise: MessageWriter<Noise>,
	mut inv: ResMut<Inventory>,
	mut last: Local<(f32, f32)>,
	story: Res<Story>
) {
	if !story.intro_done || !crate::story::inside_building(player.pos) && player.pos.y < 1.0 && !player.sprinting {
		last.0 = player.bob_time;
		return;
	}
	let (prev_bob, air) = *last;
	// A footfall every half bob cycle.
	let step = (player.bob_time / std::f32::consts::PI).floor() != (prev_bob / std::f32::consts::PI).floor();
	if step && player.sprinting && player.on_ground {
		noise.write(Noise(player.pos, 11.0));
		inv.noise_mark = 0.6;
	}
	let air = if player.on_ground {
		if air > 0.45 {
			noise.write(Noise(player.pos, 8.0));
			inv.noise_mark = 0.6;
		}
		0.0
	} else {
		air + time.delta_secs()
	};
	*last = (player.bob_time, air);
	inv.noise_mark = (inv.noise_mark - time.delta_secs()).max(0.0);
}

/// Raise what's selected, lower the rest; the flashlight beam dims to the
/// phone's own light while you're not holding the torch.
pub(super) fn animate(
	time: Res<Time>,
	mut inv: ResMut<Inventory>,
	mut phone: Query<(&mut Transform, &mut Visibility), (With<PhoneModel>, Without<CrackerModel>)>,
	mut cracker: Query<(&mut Transform, &mut Visibility), (With<CrackerModel>, Without<PhoneModel>)>,
	mut beam: Query<&mut SpotLight, With<Flashlight>>
) {
	let dt = time.delta_secs();
	let sel = slot(inv.selected);
	for (i, r) in inv.raise.iter_mut().enumerate() {
		// Put the old thing away before the new one comes up.
		let others_down = true;
		let want = if i == sel && others_down { 1.0 } else { 0.0 };
		*r = (*r + (want - *r).signum() * dt * 4.0).clamp(0.0, 1.0);
	}
	let ease = |x: f32| x * x * (3.0 - 2.0 * x);
	if let Ok((mut t, mut v)) = phone.single_mut() {
		let r = ease(inv.raise[1]);
		// Comes up into view, then (fully up) the screen fills your view.
		*v = if r > 0.01 && r < 0.97 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
		t.translation = Vec3::new(0.02, -0.42 + r * 0.33, -0.22);
		t.rotation = Quat::from_rotation_x(-0.9 * (1.0 - r)) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2 * r);
	}
	if let Ok((mut t, mut v)) = cracker.single_mut() {
		let r = ease(inv.raise[2]);
		*v = if r > 0.01 && inv.crackers > 0 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
		t.translation = Vec3::new(0.15, -0.42 + r * 0.24, -0.32);
		t.rotation = Quat::from_euler(EulerRot::YXZ, 0.5, -0.3, 0.1);
	}
	if let Ok(mut l) = beam.single_mut() {
		l.intensity = crate::viewmodel::BEAM_LUMENS * (0.35 + 0.65 * inv.raise[0]);
	}
	inv.shutter = (inv.shutter - dt).max(0.0);
}
