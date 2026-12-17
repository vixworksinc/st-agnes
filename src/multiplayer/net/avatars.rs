//! Everyone else's body and name tag.

use bevy::render::view::RenderLayers;

use super::*;

#[derive(Component)]
pub(super) struct RemoteBody;

#[derive(Component)]
pub(super) struct NameTag;

/// Everyone else's body, posed from what they sent, with a torch if theirs is on.
pub(super) fn avatars(
	mut commands: Commands,
	time: Res<Time>,
	mut net: ResMut<Net>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	alive: Query<(), With<RemoteBody>>,
	bodies: Query<Entity, With<RemoteBody>>,
	mut tf: Query<&mut Transform>,
	mut vis: Query<&mut Visibility>,
	mut cloth: Local<Option<Handle<StandardMaterial>>>
) {
	let dt = time.delta_secs().min(0.05);
	let cloth = cloth
		.get_or_insert_with(|| {
			mats.add(StandardMaterial {
				base_color: Color::srgb(0.09, 0.09, 0.1),
				perceptual_roughness: 0.9,
				..default()
			})
		})
		.clone();
	for x in net.remotes.iter_mut() {
		// (Re)spawn the body: first sight, or after a restart cleared the world.
		if x.body.first().is_none_or(|(_, e)| alive.get(*e).is_err()) {
			x.body = crate::body::part_meshes(&mut meshes)
				.into_iter()
				.map(|(part, mesh)| {
					(
						part,
						commands
							.spawn((
								RemoteBody,
								Mesh3d(mesh),
								MeshMaterial3d(cloth.clone()),
								Transform::default(),
								RenderLayers::layer(0)
							))
							.id()
					)
				})
				.collect();
			x.torch = Some(
				commands
					.spawn((
						RemoteBody,
						SpotLight {
							color: Color::srgb(1.0, 0.92, 0.8),
							intensity: 300_000.0,
							range: 26.0,
							outer_angle: 0.38,
							inner_angle: 0.18,
							shadows_enabled: false,
							..default()
						},
						Transform::default()
					))
					.id()
			);
			x.tag = None;
		}
		x.shown = x.shown.lerp(x.st.pos, (dt * 14.0).min(1.0));
		let s = x.st;
		let eye_h = (s.height - 0.1).max(0.9);
		let look = Quat::from_euler(EulerRot::YXZ, s.yaw, s.pitch, 0.0);
		let cam = Transform::from_translation(x.shown + Vec3::Y * eye_h).with_rotation(look);
		let p = PoseIn {
			pos:       x.shown,
			yaw:       s.yaw,
			height:    s.height,
			speed:     s.speed,
			on_ground: s.on_ground,
			sprinting: s.sprinting,
			bob_time:  s.bob
		};
		let mut parts = crate::body::solve(&cam, &p, &mut x.gait, dt);
		// Dead: on their back on the floor where they went down, for good.
		if s.caught {
			let right = Quat::from_rotation_y(s.yaw) * Vec3::X;
			let tip = Quat::from_axis_angle(right, std::f32::consts::FRAC_PI_2);
			let pivot = x.shown;
			for (_, t) in parts.iter_mut() {
				t.translation = pivot + tip * (t.translation - pivot) + Vec3::Y * 0.14;
				t.rotation = tip * t.rotation;
			}
		}
		let hidden = s.hidden;
		for (part, e) in &x.body {
			if let Some((_, t)) = parts.iter().find(|(pp, _)| pp == part) {
				if let Ok(mut tr) = tf.get_mut(*e) {
					*tr = *t;
				}
			}
			if let Ok(mut v) = vis.get_mut(*e) {
				*v = if hidden {
					Visibility::Hidden
				} else {
					Visibility::Inherited
				};
			}
		}
		if let Some(e) = x.torch {
			if let Ok(mut tr) = tf.get_mut(e) {
				*tr = cam.with_translation(cam.transform_point(Vec3::new(0.17, -0.2, -0.45)));
			}
			if let Ok(mut v) = vis.get_mut(e) {
				*v = if s.torch && !hidden && !s.caught {
					Visibility::Inherited
				} else {
					Visibility::Hidden
				};
			}
		}
	}
	// Bodies (and torches) of people who left: gone with them.
	let keep: Vec<Entity> = net
		.remotes
		.iter()
		.flat_map(|x| x.body.iter().map(|(_, e)| *e).chain(x.torch))
		.collect();
	for e in &bodies {
		if !keep.contains(&e) {
			commands.entity(e).despawn();
		}
	}
}

/// Names floating over everyone else's head.
pub(super) fn tags(
	mut commands: Commands,
	mut net: ResMut<Net>,
	cam: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
	mut nodes: Query<(&mut Node, &mut Text, &mut Visibility), With<NameTag>>,
	title: Res<crate::title::Title>,
	all_tags: Query<Entity, With<NameTag>>
) {
	// Name tags of people who left.
	let keep: Vec<Entity> = net.remotes.iter().filter_map(|x| x.tag).collect();
	for e in &all_tags {
		if !keep.contains(&e) {
			commands.entity(e).despawn();
		}
	}
	let Ok((camera, cam_t)) = cam.single() else { return };
	for x in net.remotes.iter_mut() {
		if x.tag.is_none_or(|e| nodes.get(e).is_err()) {
			x.tag = Some(
				commands
					.spawn((
						NameTag,
						Text::new(x.name.clone()),
						TextFont {
							font_size: 18.0,
							..default()
						},
						crate::hud::Face::Osd,
						TextColor(Color::srgb(0.95, 0.95, 0.9)),
						TextShadow {
							offset: Vec2::new(1.0, 1.0),
							color:  Color::srgba(0.0, 0.0, 0.0, 0.9)
						},
						Node {
							position_type: PositionType::Absolute,
							..default()
						},
						GlobalZIndex(5)
					))
					.id()
			);
			continue;
		}
		let Ok((mut n, mut t, mut v)) = nodes.get_mut(x.tag.unwrap()) else {
			continue;
		};
		if t.0 != x.name {
			t.0 = x.name.clone();
		}
		let head = x.shown + Vec3::Y * (x.st.height + 0.35);
		let d = cam_t.translation().distance(head);
		match camera.world_to_viewport(cam_t, head) {
			Ok(px) if d < 40.0 && !title.on && !x.st.hidden => {
				*v = Visibility::Inherited;
				n.left = Val::Px(px.x - x.name.len() as f32 * 4.6);
				n.top = Val::Px(px.y - 10.0);
			}
			_ => *v = Visibility::Hidden
		}
	}
}
