//! Everyone else's body and name tag.

use bevy::camera::visibility::RenderLayers;

use super::*;
use crate::characters::clips::{dying, DEATH_SECS};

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
	colliders: Option<Res<crate::world::Colliders>>,
	lift: Res<crate::lift::LiftState>
) {
	let dt = time.delta_secs().min(0.05);
	let boxes = colliders.as_deref().map(|c| c.0.as_slice()).unwrap_or(&[]);
	for x in net.remotes.iter_mut() {
		// (Re)spawn the body: first sight, after a restart cleared the world, or
		// when they changed how they look.
		let app = x.look.clone().unwrap_or_default();
		let lost = x.body.first().is_none_or(|(_, e)| alive.get(*e).is_err());
		let changed = x.look.is_some() && x.built != x.look;
		if lost || changed {
			if !lost {
				for (_, e) in &x.body {
					commands.entity(*e).despawn();
				}
				if let Some(t) = x.torch.take() {
					commands.entity(t).despawn();
				}
			}
			x.body =
				crate::customize::spawn_figure(&mut commands, &mut meshes, &mut mats, &app, RenderLayers::layer(0));
			for (_, e) in &x.body {
				commands.entity(*e).insert(RemoteBody);
			}
			x.built = x.look.clone();
			x.torch = Some(
				commands
					.spawn((
						RemoteBody,
						SpotLight {
							color: Color::srgb(app.gear.beam[0], app.gear.beam[1], app.gear.beam[2]),
							intensity: 300_000.0,
							range: 26.0,
							outer_angle: 0.38,
							inner_angle: 0.18,
							shadow_maps_enabled: false,
							..default()
						},
						Transform::default()
					))
					.id()
			);
			x.tag = None;
		}
		x.shown = x.shown.lerp(x.st.pos, (dt * 14.0).min(1.0));
		// In the lift they stand on its floor here, not where its floor was when they said.
		// (Ours can still be on its way when theirs has stopped.)
		let car_y = lift.car.pos * crate::maps::extension::LEVEL;
		let rides = match x.st.rides {
			crate::lift::Rides::No if lift.car.moving() && crate::lift::geom::in_cab(x.shown, car_y) => {
				crate::lift::Rides::Inside
			}
			r => r
		};
		if let Some(y) = lift.feet(rides) {
			x.shown.y = y;
		}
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
		let ground = crate::body::ground_under(boxes, x.shown.y);
		let rig = crate::body::Rig {
			dims:      crate::customize::skeleton::Dims::from(&app),
			ground:    &ground,
			head_look: None,
			off_hand:  None,
			hands_up:  0.0
		};
		let mut parts = crate::body::solve_with(&cam, &p, &mut x.gait, dt, &rig);
		// Dead: they go down, and stay where they fell for good.
		if s.caught {
			if x.dead.is_none() {
				// (A moment for the struggle and the death to arrive out of step.)
				x.acted = x.fought < 1.0;
			}
			let fell = x.top - s.pos.y > 6.0;
			let t = x.dead.map_or(if fell { DEATH_SECS } else { 0.0 }, |t| t + dt);
			x.dead = Some(t);
			parts = crate::body::dying(&dying(t), x.shown, s.yaw, &rig.dims);
		} else {
			x.dead = None;
			x.acted = false;
			x.fought = if s.struggling { 0.0 } else { x.fought + dt };
			x.top = if s.on_ground { s.pos.y } else { x.top.max(s.pos.y) };
		}
		// Shoved: over they go, about their feet (and back up).
		if let Some(turn) = crate::shove::tilt(x.id).filter(|_| !s.caught) {
			crate::shove::tip(&mut parts, x.shown, turn);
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
							font_size: FontSize::Px(18.0),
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
