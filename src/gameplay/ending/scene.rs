//! The set pieces: the torn car roof, the police cars and their flashing lights.

use super::*;

/// Torn sheet steel hanging into the car round the hole, and what came down with you.
pub(super) fn broken_roof(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>
) {
	let steel = mats.add(StandardMaterial {
		base_color: Color::srgb(0.3, 0.3, 0.29),
		perceptual_roughness: 0.55,
		metallic: 0.8,
		double_sided: true,
		cull_mode: None,
		..default()
	});
	let rusty = mats.add(StandardMaterial {
		base_color: Color::srgb(0.28, 0.16, 0.08),
		perceptual_roughness: 0.9,
		..default()
	});
	let dark = mats.add(StandardMaterial {
		base_color: Color::srgb(0.01, 0.01, 0.01),
		unlit: true,
		..default()
	});
	// What's left of the roof, round a hole you went through.
	let (x0, x1, z0, z1) = (-14.95, -12.4, 1.4, 3.85);
	let (hx0, hx1, hz0, hz1) = (HOLE.x - 0.6, HOLE.x + 0.6, HOLE.z - 0.55, HOLE.z + 0.55);
	for (a, c) in [
		((x0, z0), (hx0, z1)),
		((hx1, z0), (x1, z1)),
		((hx0, z0), (hx1, hz0)),
		((hx0, hz1), (hx1, z1))
	] {
		let size = Vec3::new(c.0 - a.0, 0.06, c.1 - a.1);
		commands.spawn((
			Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
			MeshMaterial3d(steel.clone()),
			Transform::from_xyz((a.0 + c.0) * 0.5, HOLE.y + 0.03, (a.1 + c.1) * 0.5)
		));
	}
	let _ = dark;
	// Flaps bent down round the edge.
	for (i, (dx, dz, ax)) in [
		(0.6, 0.0, Vec3::Z),
		(-0.6, 0.0, Vec3::Z),
		(0.0, 0.55, Vec3::X),
		(0.0, -0.55, Vec3::X)
	]
	.into_iter()
	.enumerate()
	{
		let out = Vec3::new(dx, 0.0, dz).normalize();
		let bend = Quat::from_axis_angle(ax, if dx + dz > 0.0 { -1.0 } else { 1.0 } * (1.0 + i as f32 * 0.15));
		let hinge = HOLE + Vec3::new(dx, -0.02, dz);
		commands.spawn((
			Mesh3d(meshes.add(Cuboid::new(
				if dx != 0.0 { 0.03 } else { 1.0 },
				0.5,
				if dz != 0.0 { 0.03 } else { 0.9 }
			))),
			MeshMaterial3d(steel.clone()),
			Transform::from_translation(hinge - Vec3::Y * 0.24 - out * 0.08).with_rotation(bend)
		));
	}
	// A dangling cable, ceiling panels and grit on the floor.
	commands.spawn((
		Mesh3d(meshes.add(Cylinder::new(0.008, 1.3))),
		MeshMaterial3d(rusty.clone()),
		Transform::from_translation(HOLE + Vec3::new(0.2, -0.6, 0.3)).with_rotation(Quat::from_rotation_z(0.2))
	));
	for i in 0..9 {
		let f = i as f32;
		let at = Vec3::new(
			-14.6 + (f * 1.7).sin().abs() * 1.9,
			0.1 + (i % 3) as f32 * 0.02,
			1.6 + (f * 2.3).cos().abs() * 2.0
		);
		let size = if i < 3 {
			Vec3::new(0.7, 0.03, 0.5)
		} else {
			Vec3::new(0.12 + f * 0.02, 0.06, 0.1)
		};
		commands.spawn((
			Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
			MeshMaterial3d(if i < 3 { steel.clone() } else { rusty.clone() }),
			Transform::from_translation(at)
				.with_rotation(Quat::from_rotation_y(f) * Quat::from_rotation_x(if i < 3 { 0.15 } else { 0.0 }))
		));
	}
	// A little cold light from far above.
	commands.spawn((
		PointLight {
			color: Color::srgb(0.55, 0.6, 0.8),
			intensity: 9000.0,
			range: 9.0,
			shadow_maps_enabled: false,
			..default()
		},
		Transform::from_translation(HOLE + Vec3::Y * 1.2)
	));
}

/// Police cars outside the south windows: light bars, and beams through the glass into the dust.
pub fn police(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>
) {
	for (i, x) in [-7.0f32, 2.0, 8.0].into_iter().enumerate() {
		let src = Vec3::new(x, 2.0, 15.5 + i as f32);
		let aim = Vec3::new(x - 3.0, 0.4, 1.0);
		commands.spawn((
			crate::endgame::Prop,
			Police(i as f32 * 0.5),
			SpotLight {
				color: Color::srgb(1.0, 0.1, 0.1),
				intensity: 6_000_000.0,
				range: 40.0,
				outer_angle: 0.55,
				inner_angle: 0.15,
				shadow_maps_enabled: true,
				..default()
			},
			VolumetricLight,
			Transform::from_translation(src).looking_at(aim, Vec3::Y)
		));
		let bar = mats.add(StandardMaterial {
			base_color: Color::BLACK,
			emissive: LinearRgba::rgb(40.0, 2.0, 2.0),
			..default()
		});
		commands.spawn((
			crate::endgame::Prop,
			Police(i as f32 * 0.5 + 100.0),
			Mesh3d(meshes.add(Cuboid::new(1.2, 0.12, 0.3))),
			MeshMaterial3d(bar),
			Transform::from_translation(src - Vec3::Y * 0.4),
			NotShadowCaster
		));
	}
}

/// Red, blue, red, blue.
pub(super) fn flash(
	time: Res<Time>,
	mut lights: Query<(
		&Police,
		Option<&mut SpotLight>,
		Option<&MeshMaterial3d<StandardMaterial>>
	)>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let t = time.elapsed_secs();
	for (p, light, mat) in &mut lights {
		let phase = p.0 % 100.0;
		let red = ((t * 2.6 + phase) % 2.0) < 1.0;
		let pulse = 0.55 + 0.45 * ((t * 16.0 + phase * 3.0).sin() * 0.5 + 0.5);
		let c = if red {
			Color::srgb(1.0, 0.08, 0.06)
		} else {
			Color::srgb(0.1, 0.2, 1.0)
		};
		if let Some(mut l) = light {
			l.color = c;
			l.intensity = 6_000_000.0 * pulse;
		}
		if let Some(mut m) = mat.and_then(|m| mats.get_mut(&m.0)) {
			m.emissive = if red {
				LinearRgba::rgb(40.0, 2.0, 1.5)
			} else {
				LinearRgba::rgb(2.0, 5.0, 45.0)
			} * pulse;
		}
	}
}
