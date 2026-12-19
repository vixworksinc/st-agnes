//! The cameras at work: panning, watching you, tripping.

use super::*;

/// Pan, look, trip.
#[allow(clippy::too_many_arguments)]
pub(super) fn cameras(
	time: Res<Time>,
	player: Res<Player>,
	story: Res<Story>,
	cols: Res<Colliders>,
	controls: Res<crate::Controls>,
	cam: Query<&Transform, With<WorldCamera>>,
	sec: Option<ResMut<Security>>,
	mut heads: Query<&mut Transform, Without<WorldCamera>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<Subtitles>
) {
	// Gone for a frame while the map is rebuilt (restart).
	let Some(mut sec) = sec else { return };
	let live = controls.locked || std::env::args().any(|a| a == "--shots");
	let dt = if live { time.delta_secs().min(0.05) } else { 0.0 };
	let t = time.elapsed_secs();
	let eye = cam
		.single()
		.map(|c| c.translation)
		.unwrap_or(player.pos + Vec3::Y * 1.6);
	let powered = sec.powered;
	for c in &mut sec.cams {
		if powered {
			c.yaw = c.base_yaw + (t * 0.42 + c.phase).sin() * c.sweep;
		}
		if let Ok(mut h) = heads.get_mut(c.head) {
			h.rotation = Quat::from_euler(
				EulerRot::YXZ,
				c.yaw,
				if powered { c.pitch } else { c.pitch - 0.25 },
				0.0
			);
		}
		c.tripped = (c.tripped - dt).max(0.0);
		let mut sees = false;
		if powered
			&& story.outcome == Outcome::Playing
			&& player.hide.is_none()
			&& (player.pos.y - c.floor as f32 * LEVEL).abs() < 2.5
		{
			let fwd = forward(c.yaw);
			for p in [eye, player.pos + Vec3::Y * player.height * 0.55] {
				let to = p - c.pos;
				let dist = to.length();
				if dist > c.range || dist < 0.3 {
					continue;
				}
				let flat = Vec3::new(to.x, 0.0, to.z).normalize_or_zero();
				if flat.dot(fwd).clamp(-1.0, 1.0).acos() > c.half_fov {
					continue;
				}
				let dir = to / dist;
				if cols
					.0
					.iter()
					.filter_map(|b| b.ray(c.pos + dir * 0.25, dir))
					.any(|d| d < dist - 0.55)
				{
					continue;
				}
				sees = true;
				let near = 1.0 - dist / c.range;
				c.meter += dt * (0.85 + 1.6 * near);
				break;
			}
		}
		if !sees {
			c.meter = (c.meter - dt * 0.6).max(0.0);
		}
		if c.meter >= 1.0 && c.tripped <= 0.0 {
			c.meter = 0.0;
			c.tripped = 10.0;
			noise.write(Noise(player.pos, 250.0));
			subs.say("Its light's gone red. He'll know where I am.", 2.8);
		}
		// The light: off, red when tripped, amber while it's looking at you, else a slow green blink.
		if let Some(mut m) = mats.get_mut(&c.led) {
			m.emissive = if !powered {
				LinearRgba::BLACK
			} else if c.tripped > 0.0 {
				LinearRgba::rgb(60.0, 1.0, 0.5)
			} else if c.meter > 0.02 {
				LinearRgba::rgb(50.0, 18.0, 0.0) * if (t * 8.0).sin() > 0.0 { 1.0 } else { 0.25 }
			} else if (t * 1.3 + c.phase).fract() < 0.12 {
				LinearRgba::rgb(0.0, 30.0, 3.0)
			} else {
				LinearRgba::rgb(0.0, 3.0, 0.3)
			}
		}
	}
}
