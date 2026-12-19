//! The police officers at the end of the school: a scanned, rigged man in uniform with motion
//! captured standing about (Microsoft Rocketbox, MIT licence, `assets/models/officer`; two
//! men off one skeleton). Over the captured idle, two arms are posed by hand: the torch held
//! up by the shoulder, always on whoever he's looking at, and the free hand pressing the air
//! down: get on the ground.

use std::f32::consts::PI;

use bevy::{prelude::*, camera::visibility::NoFrustumCulling, transform::TransformSystems};

pub struct OfficerPlugin;

impl Plugin for OfficerPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Update, ready).add_systems(
			PostUpdate,
			pose.after(bevy::animation::animate_targets)
				.before(TransformSystems::Propagate)
		);
	}
}

/// One of them. His place and heading are his `Transform`'s (he faces -Z).
#[derive(Component)]
pub struct Cop {
	pub idx:    usize,
	/// What his torch is on.
	pub target: Vec3,
	/// 0..1: the torch up.
	pub aim:    f32,
	/// 0..1: the free hand out, telling you to get down.
	pub order:  f32,
	/// 0..1: his pistol up in that hand; and how lately it went off (1: now).
	pub gun:    f32,
	pub fired:  f32
}

/// The bones that are moved by hand, once his model has loaded.
#[derive(Component)]
struct Arms {
	/// Upper arm, forearm, hand: right, left.
	right: [Entity; 3],
	left:  [Entity; 3],
	fist:  Vec<(Entity, Quat)>,
	torch: Entity,
	gun:   Entity,
	blaze: Entity
}

/// What's held in his hand.
#[derive(Component)]
struct Torch;
/// His pistol, and the flash at the end of it.
#[derive(Component)]
struct Gun;
#[derive(Component)]
struct Blaze;

/// Centimetres, as the model has them.
const UPPER: f32 = 28.6;
const FORE: f32 = 27.1;

/// The way across each bone, towards the thumb's side of the hand (right arm; the left is
/// the mirror of it). Every bone points along its own X.
const ACROSS: [Vec3; 3] = [
	Vec3::new(0.0852, 0.9716, 0.2208),
	Vec3::new(-0.2633, 0.9391, 0.2208),
	Vec3::new(-0.2167, 0.2153, -0.9522)
];
const PALM: Vec3 = Vec3::new(0.0223, 0.9762, 0.2157);

/// The right hand's fingers, closed.
const FIST: [(&str, [f32; 4]); 15] = [
	("0", [-0.6770, -0.4066, 0.1056, 0.6043]),
	("01", [0.0261, -0.2299, 0.2241, 0.9467]),
	("02", [-0.0287, -0.2673, 0.2359, 0.9339]),
	("1", [0.0105, -0.1162, 0.5914, 0.7979]),
	("11", [0.0140, -0.1494, 0.6939, 0.7043]),
	("12", [-0.0023, -0.1077, 0.4676, 0.8773]),
	("2", [0.1301, -0.0213, 0.6313, 0.7642]),
	("21", [-0.0023, 0.0347, 0.6914, 0.7216]),
	("22", [0.0023, 0.0249, 0.5394, 0.8417]),
	("3", [0.1298, -0.0243, 0.6622, 0.7376]),
	("31", [-0.0024, 0.0474, 0.6782, 0.7333]),
	("32", [0.0009, 0.0341, 0.4826, 0.8752]),
	("4", [0.1832, 0.0329, 0.7250, 0.6632]),
	("41", [-0.0032, 0.1482, 0.6418, 0.7525]),
	("42", [0.0027, 0.1064, 0.4713, 0.8755])
];

/// Stand one at `at`, facing `yaw`.
pub fn spawn(
	commands: &mut Commands,
	assets: &AssetServer,
	idx: usize,
	at: Vec3,
	yaw: f32,
	with: impl Bundle
) -> Entity {
	let file = ["models/officer/officer.gltf", "models/officer/officer2.gltf"][idx % 2];
	let root = commands
		.spawn((
			Cop {
				idx,
				target: at + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 1.0, -8.0),
				aim: 0.0,
				order: 0.0,
				gun: 0.0,
				fired: 0.0
			},
			with,
			Transform::from_translation(at)
				.with_rotation(Quat::from_rotation_y(yaw))
				.with_scale(Vec3::splat([1.02, 0.985, 1.0, 1.035][idx % 4])),
			Visibility::default()
		))
		.id();
	// (The model looks along +Z.)
	commands.spawn((
		WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(file))),
		Transform::from_rotation(Quat::from_rotation_y(PI)),
		ChildOf(root)
	));
	root
}

/// When his scene has come in: set the captured standing going, put the torch in his hand.
#[allow(clippy::too_many_arguments)]
fn ready(
	mut commands: Commands,
	mut players: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
	cops: Query<&Cop>,
	up: Query<&ChildOf>,
	down: Query<&Children>,
	names: Query<&Name>,
	meshes_on: Query<(), With<Mesh3d>>,
	assets: Res<AssetServer>,
	(mut images, mut graphs, mut meshes, mut mats): (
		ResMut<Assets<Image>>,
		ResMut<Assets<AnimationGraph>>,
		ResMut<Assets<Mesh>>,
		ResMut<Assets<StandardMaterial>>
	)
) {
	for (e, mut player) in &mut players {
		let Some(root) = up.iter_ancestors(e).find(|a| cops.contains(*a)) else { continue };
		let idx = cops.get(root).map_or(0, |c| c.idx);
		// No two of them in step.
		let clip = GltfAssetLabel::Animation(idx / 2 % 2).from_asset("models/officer/officer.gltf");
		let (graph, node) = AnimationGraph::from_clip(assets.load(clip));
		commands.entity(e).insert(AnimationGraphHandle(graphs.add(graph)));
		player
			.play(node)
			.repeat()
			.set_speed([0.94, 1.0, 1.05, 0.9][idx % 4])
			.seek_to(idx as f32 * 3.1);
		let mut bones = std::collections::HashMap::new();
		for d in down.iter_descendants(root) {
			if meshes_on.contains(d) {
				// (Its box is the bind pose's, not where the bones have put it.)
				commands.entity(d).insert(NoFrustumCulling);
			}
			if let Ok(n) = names.get(d) {
				bones.insert(n.as_str().trim_start_matches("Bip01 ").to_string(), d);
			}
		}
		let arm = |s: &str| -> Option<[Entity; 3]> {
			Some([
				*bones.get(&format!("{s} UpperArm"))?,
				*bones.get(&format!("{s} Forearm"))?,
				*bones.get(&format!("{s} Hand"))?
			])
		};
		let (Some(right), Some(left)) = (arm("R"), arm("L")) else {
			warn!("officer: no arms in the model");
			continue;
		};
		let fist = FIST
			.iter()
			.filter_map(|(n, q)| Some((*bones.get(&format!("R Finger{n}"))?, Quat::from_array(*q).normalize())))
			.collect();
		let black = mats.add(StandardMaterial {
			base_color: Color::srgb(0.012, 0.012, 0.014),
			perceptual_roughness: 0.38,
			metallic: 0.6,
			..default()
		});
		let glass = mats.add(StandardMaterial {
			base_color: Color::WHITE,
			emissive: LinearRgba::rgb(260.0, 245.0, 215.0),
			..default()
		});
		// In centimetres, its light end along -Z.
		let torch = commands
			.spawn((Torch, Transform::default(), Visibility::Hidden, ChildOf(right[2])))
			.id();
		let lie = Quat::from_rotation_x(-PI / 2.0);
		for (mesh, z, mat) in [
			(Mesh::from(Cylinder::new(1.55, 21.0)), 2.0, &black),
			(ConicalFrustum { radius_top: 2.7, radius_bottom: 1.6, height: 4.0 }.into(), -10.4, &black),
			(Cylinder::new(2.75, 2.6).into(), -13.6, &black),
			(Cylinder::new(2.3, 0.2).into(), -14.95, &glass)
		] {
			commands.spawn((
				Mesh3d(meshes.add(mesh)),
				MeshMaterial3d(mat.clone()),
				Transform::from_xyz(0.0, 0.0, z).with_rotation(lie),
				ChildOf(torch)
			));
		}
		// What it does to the eyes of whoever it's on: a glare round the glass, facing the way it points.
		let halo = mats.add(StandardMaterial {
			base_color: Color::linear_rgb(9.0, 8.4, 7.2),
			base_color_texture: Some(images.add(glare())),
			unlit: true,
			alpha_mode: AlphaMode::Add,
			fog_enabled: false,
			..default()
		});
		commands.spawn((
			Mesh3d(meshes.add(Rectangle::new(150.0, 150.0))),
			MeshMaterial3d(halo),
			Transform::from_xyz(0.0, 0.0, -17.0).with_rotation(Quat::from_rotation_y(PI)),
			bevy::light::NotShadowCaster,
			ChildOf(torch)
		));
		commands.spawn((
			SpotLight {
				color: Color::srgb(1.0, 0.96, 0.88),
				intensity: 2_200_000.0,
				range: 40.0,
				radius: 0.02,
				outer_angle: 0.3,
				inner_angle: 0.08,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_xyz(0.0, 0.0, -16.0),
			ChildOf(torch)
		));
		// In metres, muzzle along -Z.
		let gun = commands
			.spawn((Gun, Transform::default(), Visibility::Hidden, ChildOf(root)))
			.id();
		for (size, at, tip) in [
			(Vec3::new(0.026, 0.034, 0.19), Vec3::new(0.0, 0.028, -0.05), 0.0f32),
			(Vec3::new(0.022, 0.022, 0.13), Vec3::new(0.0, 0.004, -0.04), 0.0),
			(Vec3::new(0.026, 0.105, 0.042), Vec3::new(0.0, -0.045, 0.02), 0.22),
			(Vec3::new(0.006, 0.006, 0.05), Vec3::new(0.0, -0.028, -0.035), 0.0)
		] {
			commands.spawn((
				Mesh3d(meshes.add(Cuboid::from_size(size))),
				MeshMaterial3d(black.clone()),
				Transform::from_translation(at).with_rotation(Quat::from_rotation_x(tip)),
				ChildOf(gun)
			));
		}
		let fire = mats.add(StandardMaterial {
			base_color: Color::linear_rgb(60.0, 34.0, 13.0),
			base_color_texture: Some(images.add(glare())),
			unlit: true,
			alpha_mode: AlphaMode::Add,
			fog_enabled: false,
			..default()
		});
		let blaze = commands
			.spawn((
				Blaze,
				PointLight {
					color: Color::srgb(1.0, 0.72, 0.4),
					intensity: 0.0,
					range: 32.0,
					shadow_maps_enabled: false,
					..default()
				},
				Transform::from_xyz(0.0, 0.028, -0.2),
				Visibility::Hidden,
				ChildOf(gun)
			))
			.id();
		for (w, h, z, turn) in [(1.1, 1.1, -0.02, 0.0f32), (0.6, 0.6, -0.1, 0.8)] {
			commands.spawn((
				Mesh3d(meshes.add(Rectangle::new(w, h))),
				MeshMaterial3d(fire.clone()),
				Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_y(PI) * Quat::from_rotation_z(turn)),
				bevy::light::NotShadowCaster,
				ChildOf(blaze)
			));
		}
		commands.entity(root).insert(Arms {
			right,
			left,
			fist,
			torch,
			gun,
			blaze
		});
	}
}

/// A hot middle, a soft halo, a few thin rays.
fn glare() -> Image {
	const N: usize = 128;
	let mut px = Vec::with_capacity(N * N * 4);
	for y in 0..N {
		for x in 0..N {
			let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
			let r = p.length().min(1.0);
			let edge = (1.0 - r).powi(2);
			let a = p.y.atan2(p.x);
			let rays = ((a * 3.0 + 0.4).cos().abs().powi(24) + (a * 5.0 + 1.3).cos().abs().powi(40) * 0.6) * edge * 0.16;
			let v = ((-r * r * 260.0).exp() + 0.16 * (-r * 9.0).exp() * edge + rays * (-r * 3.0).exp()).min(1.0);
			let b = (v * 255.0) as u8;
			px.extend([b, b, b, b]);
		}
	}
	Image::new(
		bevy::render::render_resource::Extent3d {
			width:                 N as u32,
			height:                N as u32,
			depth_or_array_layers: 1
		},
		bevy::render::render_resource::TextureDimension::D2,
		px,
		bevy::render::render_resource::TextureFormat::Rgba8Unorm,
		bevy::asset::RenderAssetUsages::RENDER_WORLD
	)
}

/// The turn that takes a bone (along its X, thumb side `across`) to lie along `dir` with its
/// thumb side towards `thumb`.
fn lay(
	across: Vec3,
	dir: Vec3,
	thumb: Vec3
) -> Quat {
	let frame = |x: Vec3, y: Vec3| {
		let x = x.normalize();
		let z = x.cross(y).normalize_or(Vec3::Z);
		Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
	};
	(frame(dir, thumb) * frame(Vec3::X, across).inverse()).normalize()
}

/// Where the elbow goes for a hand at `hand`, bending towards `pole`.
fn elbow(
	shoulder: Vec3,
	hand: Vec3,
	pole: Vec3
) -> (Vec3, Vec3) {
	let d = (hand - shoulder).clamp_length(8.0, (UPPER + FORE) * 0.985);
	let l = d.length();
	let dir = d / l;
	let along = (UPPER * UPPER - FORE * FORE + l * l) / (2.0 * l);
	let out = (UPPER * UPPER - along * along).max(0.0).sqrt();
	let side = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Y);
	(shoulder + dir * along + side * out, shoulder + d)
}

/// The arms, over whatever the captured movement has them doing.
fn pose(
	time: Res<Time>,
	cops: Query<(Entity, &Cop, &Arms)>,
	up: Query<&ChildOf>,
	mut tf: Query<&mut Transform>,
	mut vis: Query<&mut Visibility, Or<(With<Torch>, With<Gun>, With<Blaze>)>>,
	mut lights: Query<&mut PointLight, With<Blaze>>
) {
	let t = time.elapsed_secs();
	for (root, cop, arms) in &cops {
		let Ok(whole) = tf.get(root).copied() else { continue };
		// Anything under him, seen from the man himself (his own axes: -Z ahead, +X to his right).
		let from_root = |e: Entity, tf: &Query<&mut Transform>| -> Transform {
			let mut all = Transform::IDENTITY;
			for a in std::iter::once(e).chain(up.iter_ancestors(e)) {
				if a == root {
					break;
				}
				if let Ok(x) = tf.get(a) {
					all = *x * all;
				}
			}
			all
		};
		let target = whole.to_matrix().inverse().transform_point3(cop.target);
		if let Ok(mut v) = vis.get_mut(arms.torch) {
			v.set_if_neq(if cop.aim > 0.25 { Visibility::Inherited } else { Visibility::Hidden });
		}
		let seen = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
		if let Ok(mut v) = vis.get_mut(arms.gun) {
			v.set_if_neq(seen(cop.gun > 0.02));
		}
		// (Two or three frames of it.)
		let lit = cop.fired > 0.72;
		if let Ok(mut v) = vis.get_mut(arms.blaze) {
			v.set_if_neq(seen(lit));
		}
		if let Ok(mut l) = lights.get_mut(arms.blaze) {
			l.intensity = if lit { 3_000_000.0 } else { 0.0 };
		}
		let smooth = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
		let own = cop.idx as f32 * 2.3;
		// (Nobody holds a thing perfectly still.)
		let sway = Vec3::new((t * 0.9 + own).sin(), (t * 1.27 + own * 1.7).sin(), (t * 0.71 + own).cos()) * 0.6;
		for (right, w) in [(true, smooth(cop.aim)), (false, smooth(cop.order.max(cop.gun)))] {
			if w <= 0.001 {
				continue;
			}
			let bones = if right { arms.right } else { arms.left };
			let Ok(parent) = up.get(bones[0]).map(|c| c.parent()) else { continue };
			let over = from_root(parent, &tf);
			// Centimetres from here on.
			let shoulder = from_root(bones[0], &tf).translation * 100.0;
			let aim = (target * 100.0 - shoulder).normalize_or(Vec3::NEG_Z);
			let (hand, pole, thumb, flat) = if right {
				// Up beside the jaw, light out of the bottom of the fist.
				(shoulder + Vec3::new(9.0, 13.0, -21.0) + sway, Vec3::new(0.9, -1.0, 0.1), -aim, None)
			} else if cop.gun > 0.0 {
				// Arm out straight, sights on you; it jumps when it goes off.
				let up = Vec3::Y * (-14.0 * (1.0 - smooth(cop.gun)) + 7.0 * cop.fired);
				(shoulder + aim * 53.0 + up + sway * 0.3, Vec3::new(-0.5, -1.0, 0.0), Vec3::Y, Some(aim))
			} else {
				// Palm to the ground, pressing down, and again.
				let beat = (t * 0.42 + own * 0.3).fract();
				let press = if beat < 0.3 { smooth(beat / 0.3) } else { 1.0 - smooth((beat - 0.3) / 0.7) };
				let at = Vec3::new(5.0, -3.0 - 15.0 * press, -44.0 + 3.0 * press);
				(shoulder + at + sway, Vec3::new(-0.8, -1.0, 0.2), Vec3::X, Some(Vec3::new(0.12, 0.12, -1.0)))
			};
			let (joint, wrist) = elbow(shoulder, hand, pole);
			let flip = |v: Vec3| if right { v } else { Vec3::new(v.x, v.y, -v.z) };
			let want = [
				lay(flip(ACROSS[0]), joint - shoulder, thumb),
				lay(flip(ACROSS[1]), wrist - joint, thumb),
				lay(flip(ACROSS[2]), flat.unwrap_or(wrist - joint + Vec3::Y * 4.0), thumb)
			];
			let mut above = over.rotation;
			for (b, q) in bones.into_iter().zip(want) {
				let local = (above.inverse() * q).normalize();
				if let Ok(mut x) = tf.get_mut(b) {
					x.rotation = x.rotation.slerp(local, w);
					above = (above * x.rotation).normalize();
				}
			}
			if !right && cop.gun > 0.0 {
				let hand = from_root(bones[2], &tf).translation + aim * 0.085;
				let to = (target - hand).normalize_or(Vec3::NEG_Z) + Vec3::Y * (0.16 * cop.fired - 0.5 * (1.0 - w));
				if let Ok(mut x) = tf.get_mut(arms.gun) {
					*x = Transform::from_translation(hand).looking_to(to, Vec3::Y);
				}
			}
			if right {
				for (f, q) in &arms.fist {
					if let Ok(mut x) = tf.get_mut(*f) {
						x.rotation = x.rotation.slerp(*q, w);
					}
				}
				// The torch lies across the palm, and points exactly where he's looking.
				let hand = from_root(bones[2], &tf);
				let grip = Vec3::X * 8.2 + PALM * 3.2;
				let at = hand.translation + hand.rotation * (grip * 0.01);
				let to = hand.rotation.inverse() * (target - at).normalize_or(Vec3::NEG_Z);
				if let Ok(mut x) = tf.get_mut(arms.torch) {
					*x = Transform::from_translation(grip).looking_to(to, Vec3::X);
				}
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn an_arm_reaches_the_hand_with_its_own_bones() {
		let s = Vec3::new(-18.0, 140.0, 0.0);
		for to in [Vec3::new(9.0, 13.0, -21.0), Vec3::new(5.0, -18.0, -44.0), Vec3::new(0.0, 0.0, -90.0)] {
			let (e, w) = elbow(s, s + to, Vec3::new(0.9, -1.0, 0.1));
			assert!((e.distance(s) - UPPER).abs() < 0.1, "{to}: upper {}", e.distance(s));
			assert!((w.distance(e) - FORE).abs() < 0.1, "{to}: fore {}", w.distance(e));
		}
	}

	#[test]
	fn a_bone_lies_along_the_way_it_is_told() {
		for a in ACROSS {
			let q = lay(a, Vec3::new(0.2, 0.5, -1.0), Vec3::Z);
			assert!((q * Vec3::X).distance(Vec3::new(0.2, 0.5, -1.0).normalize()) < 1e-3);
			assert!((q * a).z > 0.0);
		}
	}
}
