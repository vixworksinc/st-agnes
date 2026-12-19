//! Firecracker effects: fuses, bangs, flashes and smoke, and thrown ones in flight.

use super::{models::spawn_thrown, *};

/// Placed crackers with a fuse running: bang, flash, smoke, and the noise.
#[allow(clippy::too_many_arguments)]
pub(super) fn fuses(
	mut commands: Commands,
	time: Res<Time>,
	mut q: Query<(Entity, &GlobalTransform, &mut Lifetime), With<Placed>>,
	echo: Query<(), With<Echo>>,
	thrown: Query<(), With<Thrown>>,
	mut noise: MessageWriter<Noise>,
	mut inv: ResMut<Inventory>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut smoke: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>)>>
) {
	let (puff, smoke_m, scorch_m) = smoke
		.get_or_insert_with(|| {
			(
				meshes.add(Sphere::new(0.25).mesh().ico(2).unwrap()),
				mats.add(StandardMaterial {
					base_color: Color::srgba(0.55, 0.55, 0.55, 0.35),
					alpha_mode: AlphaMode::Blend,
					perceptual_roughness: 1.0,
					..default()
				}),
				mats.add(StandardMaterial {
					base_color: Color::srgba(0.02, 0.02, 0.02, 0.8),
					alpha_mode: AlphaMode::Blend,
					perceptual_roughness: 1.0,
					..default()
				})
			)
		})
		.clone();
	let dt = time.delta_secs();
	for (e, gt, mut l) in &mut q {
		l.left -= dt;
		if l.left > 0.0 {
			continue;
		}
		let at = gt.translation();
		commands.entity(e).despawn();
		if echo.contains(e) {
			// Theirs: we only see it here; they make it heard.
		} else {
			noise.write(Noise(at, BANG_RADIUS));
			// (A thrown one is already in flight on their screens.)
			if !thrown.contains(e) {
				crate::net::share(crate::net::EV_BANG, at, 0.0);
			}
			// Right by him while he has someone down: he lets go.
			crate::net::send_order(crate::guard::Order::Firecracker(at));
		}
		inv.noise_mark = 1.2;
		// A string of cracks: three short flashes.
		for k in 0..3 {
			commands.spawn((
				PointLight {
					color: Color::srgb(1.0, 0.7, 0.35),
					intensity: 2_500_000.0,
					range: 12.0,
					shadow_maps_enabled: k == 0,
					..default()
				},
				Transform::from_translation(at + Vec3::new(0.0, 0.25, 0.0)),
				Visibility::Hidden,
				Lifetime {
					left: 0.06 + k as f32 * 0.18,
					grow: -1.0,
					rise: 0.0
				}
			));
		}
		for k in 0..7 {
			let off = Vec3::new(
				(k as f32 * 2.3).sin() * 0.2,
				0.1 + k as f32 * 0.05,
				(k as f32 * 1.7).cos() * 0.2
			);
			commands.spawn((
				Mesh3d(puff.clone()),
				MeshMaterial3d(smoke_m.clone()),
				Transform::from_translation(at + off).with_scale(Vec3::splat(0.4)),
				Lifetime {
					left: 2.5 + k as f32 * 0.3,
					grow: 0.9,
					rise: 0.25
				}
			));
		}
		commands.spawn((
			Mesh3d(meshes.add(Circle::new(0.35))),
			MeshMaterial3d(scorch_m.clone()),
			Transform::from_translation(at + Vec3::Y * 0.004)
				.with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
		));
	}
	inv.fuses.clear();
}

/// Flashes, smoke and other short-lived things.
pub(super) fn lifetimes(
	mut commands: Commands,
	time: Res<Time>,
	mut q: Query<(Entity, &mut Lifetime, &mut Transform, Option<&mut Visibility>), Without<Placed>>
) {
	let dt = time.delta_secs();
	for (e, mut l, mut t, vis) in &mut q {
		l.left -= dt;
		if l.grow < 0.0 {
			// A flash: on for its last 0.06 s.
			if let Some(mut v) = vis {
				*v = if l.left < 0.06 {
					Visibility::Inherited
				} else {
					Visibility::Hidden
				};
			}
		} else {
			t.scale += Vec3::splat(l.grow * dt);
			t.translation.y += l.rise * dt;
		}
		if l.left <= 0.0 {
			commands.entity(e).despawn();
		}
	}
}

/// Firecrackers the others set off where they'd placed them: the flash and smoke here too.
pub(super) fn others_bangs(mut commands: Commands) {
	for (at, _) in crate::net::take_events(crate::net::EV_BANG) {
		commands.spawn((
			Placed,
			Echo,
			Lifetime {
				left: 0.0,
				grow: 0.0,
				rise: 0.0
			},
			Transform::from_translation(at),
			Visibility::default()
		));
	}
}

/// Firecrackers the others threw: the same arc here.
pub(super) fn others_throws(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	for (from, vel) in crate::net::take_throws() {
		spawn_thrown(&mut commands, &mut meshes, &mut mats, from, vel, true);
	}
}

/// Thrown firecrackers in flight: gravity, and a dull bounce off whatever they hit.
pub(super) fn flight(
	time: Res<Time>,
	cols: Res<Colliders>,
	mut q: Query<(&mut Thrown, &mut Transform)>
) {
	let dt = time.delta_secs().min(0.05);
	for (mut th, mut t) in &mut q {
		th.vel.y -= 9.81 * dt;
		let step = th.vel * dt;
		let len = step.length();
		if len < 1e-5 {
			continue;
		}
		let dir = step / len;
		let from = t.translation;
		let hit = cols
			.0
			.iter()
			.filter_map(|b| b.ray(from, dir).map(|d| (d, b)))
			.filter(|(d, _)| *d >= 0.0 && *d <= len + 0.03)
			.min_by(|a, b| a.0.total_cmp(&b.0));
		match hit {
			Some((d, b)) => {
				let p = from + dir * (d - 0.03).max(0.0);
				// The face hit: the axis the point is closest to the box's edge on.
				let c = (b.min + b.max) * 0.5;
				let h = (b.max - b.min) * 0.5;
				let q = (p - c) / h.max(Vec3::splat(1e-3));
				let n = if q.x.abs() >= q.y.abs() && q.x.abs() >= q.z.abs() {
					Vec3::X * q.x.signum()
				} else if q.y.abs() >= q.z.abs() {
					Vec3::Y * q.y.signum()
				} else {
					Vec3::Z * q.z.signum()
				};
				let v = th.vel;
				th.vel = (v - n * 2.0 * v.dot(n)) * 0.35;
				if n.y > 0.5 && th.vel.y.abs() < 0.8 {
					th.vel.y = 0.0;
					th.vel *= 0.6;
				}
				t.translation = p;
			}
			None => t.translation = from + step
		}
		t.rotate_local_x(dt * 9.0);
	}
}
