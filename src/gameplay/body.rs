//! The player's own body, for shadows only: black hoodie (hood down), balaclava,
//! joggers, gloves and trainers.
//!
//! It lives on render layer 2: the sun lights layers 0 and 2, so the body casts a
//! full human shadow (walking legs, swinging arm, the torch held out in front)
//! onto the world and into the light shafts, but no camera ever draws it.

use bevy::{prelude::*, camera::visibility::RenderLayers};

use crate::{
	customize::{schema::Appearance, Look},
	player::{Player, WorldCamera},
	world::Colliders
};

pub const BODY_LAYER: usize = 2;

/// Render layers for a light that should light the world and cast the body's shadow.
pub fn shadow_layers() -> RenderLayers {
	RenderLayers::from_layers(&[0, BODY_LAYER])
}

pub struct BodyPlugin;

impl Plugin for BodyPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(Startup, spawn)
			.init_resource::<HandsUp>()
			.add_systems(Update, rebuild)
			.add_systems(
				PostUpdate,
				(pose, on_film).before(TransformSystems::Propagate)
			);
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
	Head,
	Hood,
	Neck,
	Torso,
	Pelvis,
	Thigh(bool),
	Shin(bool),
	Foot(bool),
	UpperArm(bool),
	Forearm(bool),
	Hand(bool),
	Torch,
	/// Unscaled anchors the customised decorations (hair, clothes, accessories) hang
	/// from: same place and turn as the part, no stretching.
	HeadRoot,
	ChestRoot,
	HandRoot(bool),
	FootRoot(bool)
}

/// How far your hands are up above your head: 0 no, 1 all the way.
#[derive(Resource, Default)]
pub struct HandsUp(pub f32);

#[derive(Component)]
pub struct BodyPart(Part);

// Bone lengths and radii (metres) for a 1.75 m adult.
const THIGH: f32 = 0.45;
const SHIN: f32 = 0.46;
const UPPER_ARM: f32 = 0.3;
const FOREARM: f32 = 0.28;
const HIP_HALF: f32 = 0.1;
const SHOULDER_HALF: f32 = 0.19;

#[derive(Resource, Default, Clone)]
pub(crate) struct Gait {
	phase: f32,
	amp:   f32,
	air:   f32
}

fn spawn(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	look: Res<Look>
) {
	build(&mut commands, &mut meshes, &mut mats, &look.0);
	commands.insert_resource(Gait::default());
}

/// (Re)builds every part of the body for this character, on the shadow layer.
fn build(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	look: &Appearance
) {
	let layer = RenderLayers::layer(BODY_LAYER);
	for (part, e) in crate::customize::spawn_figure(commands, meshes, mats, look, layer) {
		commands.entity(e).insert(BodyPart(part));
	}
}

/// The character was edited: dress the body again.
fn rebuild(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	look: Res<Look>,
	old: Query<Entity, With<BodyPart>>
) {
	if !look.is_changed() || look.is_added() {
		return;
	}
	for e in &old {
		commands.entity(e).despawn();
	}
	build(&mut commands, &mut meshes, &mut mats, &look.0);
}

use crate::customize::{ik, skeleton::Dims};

fn two_bone(
	root: Vec3,
	target: Vec3,
	a: f32,
	b: f32,
	bend: Vec3
) -> (Vec3, Vec3) {
	ik::two_bone(root, target, a, b, bend)
}

/// Transform that stretches a unit-length (cylinder part 1.0) capsule between two points.
pub(crate) fn bone(
	p0: Vec3,
	p1: Vec3,
	radius: f32
) -> Transform {
	let v = p1 - p0;
	let len = v.length().max(0.001);
	// Capsule3d::new(r, 1.0) is 1.0 + 2r tall; scale the cylinder part to the bone length.
	let sy = (len + radius) / (1.0 + 2.0 * radius);
	Transform::from_translation((p0 + p1) * 0.5)
		.with_rotation(Quat::from_rotation_arc(Vec3::Y, v / len))
		.with_scale(Vec3::new(1.0, sy, 1.0))
}

/// Killed by the guard: your own body is in the picture your dropped phone goes on taking.
fn on_film(
	story: Res<crate::story::Story>,
	parts: Query<Entity, With<BodyPart>>,
	kids: Query<&Children>,
	mut layers: Query<&mut RenderLayers>,
	mut was: Local<(bool, usize)>
) {
	let now = (story.tackled, parts.iter().len());
	if *was == now {
		return;
	}
	*was = now;
	let layer = if now.0 { shadow_layers() } else { RenderLayers::layer(BODY_LAYER) };
	for e in &parts {
		for e in std::iter::once(e).chain(kids.iter_descendants(e)) {
			if let Ok(mut l) = layers.get_mut(e) {
				*l = layer.clone();
			}
		}
	}
}

fn pose(
	time: Res<Time>,
	story: Res<crate::story::Story>,
	player: Res<Player>,
	mut gait: ResMut<Gait>,
	(look, hands, shot): (Res<Look>, Res<HandsUp>, Res<crate::blood::Shot>),
	colliders: Option<Res<Colliders>>,
	cam: Query<&Transform, (With<WorldCamera>, Without<BodyPart>)>,
	mut parts: Query<(&BodyPart, &mut Transform)>
) {
	let Ok(cam) = cam.single() else { return };
	// Over the shoulder the camera is behind you: pose the body from where the eye is.
	let eye = Transform::from_translation(player.pos + Vec3::Y * (player.height - 0.12))
		.with_rotation(Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0));
	let cam = if player.third_person { &eye } else { cam };
	let dt = time.delta_secs().min(0.05);
	let p = PoseIn {
		pos:       player.pos,
		yaw:       player.yaw,
		height:    player.height,
		speed:     player.speed,
		on_ground: player.on_ground,
		sprinting: player.sprinting,
		bob_time:  player.bob_time
	};
	let boxes = colliders.as_deref().map(|c| c.0.as_slice()).unwrap_or(&[]);
	let ground = ground_under(boxes, player.pos.y);
	let rig = Rig {
		dims:      look.dims(),
		ground:    &ground,
		head_look: None,
		off_hand:  None,
		hands_up:  hands.0
	};
	let all = if story.tackled {
		dying(&crate::characters::clips::dying(story.ended), player.pos, player.yaw, &rig.dims)
	} else {
		solve_with(cam, &p, &mut gait, dt, &rig)
	};
	let all = match shot.0 {
		Some((t, ..)) => fall_shot(all, t, player.pos, player.yaw, &rig.dims),
		None => all
	};
	for (part, t) in all {
		for (bp, mut tr) in parts.iter_mut() {
			if bp.0 == part {
				// (No torch in your hand for the police to shoot you over.)
				*tr = if part == Part::Torch && crate::endgame::held() { t.with_scale(Vec3::splat(1e-4)) } else { t };
			}
		}
	}
}

/// Shot in the head, `t` ago: it snaps back, the legs go, and you're on your knees and tipping
/// forward. (The acted death, without the while it spends standing and then kneeling there.)
fn fall_shot(
	was: Vec<(Part, Transform)>,
	t: f32,
	at: Vec3,
	yaw: f32,
	d: &Dims
) -> Vec<(Part, Transform)> {
	const BUCKLE: (f32, f32) = (1.55, 2.05);
	let knees = (BUCKLE.1 - BUCKLE.0) / 0.95;
	let clip = if t < knees { BUCKLE.0 + t * 0.95 } else { 3.36 + (t - knees) * 0.9 };
	let mut p = crate::characters::clips::dying(clip);
	let kick = (t / 0.04).min(1.0) * (-t / 0.2).exp();
	p.head *= Quat::from_rotation_x(0.75 * kick);
	p.torso *= Quat::from_rotation_x(0.16 * kick);
	let to = dying(&p, at, yaw, d);
	let k = (t / 0.26).clamp(0.0, 1.0);
	let arms = (t / 0.42).clamp(0.0, 1.0);
	was.into_iter()
		.map(|(part, a)| {
			let Some((_, b)) = to.iter().find(|(q, _)| *q == part) else { return (part, a) };
			let k = match part {
				// (It's on the ground already.)
				Part::Torch => return (part, a),
				Part::Head | Part::HeadRoot | Part::Neck => (t / 0.05).min(1.0),
				Part::UpperArm(_) | Part::Forearm(_) | Part::Hand(_) | Part::HandRoot(_) => arms,
				_ => k
			};
			let k = k * k * (3.0 - 2.0 * k);
			(part, Transform {
				translation: a.translation.lerp(b.translation, k),
				rotation:    a.rotation.slerp(b.rotation, k),
				scale:       a.scale.lerp(b.scale, k)
			})
		})
		.collect()
}

/// The surface under a point: the highest box top there that a step could reach
/// from `feet_y` (so floors and stairs, not ceilings).
pub(crate) fn ground_under(
	boxes: &[crate::world::Aabb],
	feet_y: f32
) -> impl Fn(Vec3) -> Option<f32> + '_ {
	move |p: Vec3| {
		boxes
			.iter()
			.filter(|a| p.x >= a.min.x && p.x <= a.max.x && p.z >= a.min.z && p.z <= a.max.z)
			.map(|a| a.max.y)
			.filter(|y| *y <= feet_y + 0.5 && *y >= feet_y - 1.5)
			.fold(None, |best: Option<f32>, y| Some(best.map_or(y, |b| b.max(y))))
	}
}

/// What the pose needs to know about a body.
#[derive(Clone, Copy, Default)]
pub(crate) struct PoseIn {
	pub pos:       Vec3,
	pub yaw:       f32,
	pub height:    f32,
	pub speed:     f32,
	pub on_ground: bool,
	pub sprinting: bool,
	pub bob_time:  f32
}

/// What a body is built from and stands on, beyond how it moves.
pub(crate) struct Rig<'a> {
	pub dims:      Dims,
	/// The surface height at a point (stairs, floors), if there is one.
	pub ground:    &'a dyn Fn(Vec3) -> Option<f32>,
	/// Where the head looks, if not where the camera does.
	pub head_look: Option<Quat>,
	/// Where the free hand goes (to steady the torch, say) instead of swinging.
	pub off_hand:  Option<Vec3>,
	/// Both hands going up above the head, 0..1 (the torch is let go of).
	pub hands_up:  f32
}

impl Default for Rig<'_> {
	fn default() -> Self {
		Rig {
			dims:      Dims::default(),
			ground:    &|_| None,
			head_look: None,
			off_hand:  None,
			hands_up:  0.0
		}
	}
}

/// Where every part of a body goes this frame: eye position and look from the
/// camera, the rest from how it is moving.
pub(crate) fn solve_with(
	cam: &Transform,
	p: &PoseIn,
	gait: &mut Gait,
	dt: f32,
	rig: &Rig
) -> Vec<(Part, Transform)> {
	let d = &rig.dims;
	let mut out = Vec::with_capacity(26);
	// Gait: stride phase from the same clock as the head bob (one step per half cycle).
	gait.phase = p.bob_time;
	let amp_target = if p.on_ground { (p.speed / 4.2).min(1.5) } else { 0.0 };
	gait.amp += (amp_target - gait.amp) * (dt * 10.0).min(1.0);
	let air_target = if p.on_ground { 0.0 } else { 1.0 };
	gait.air += (air_target - gait.air) * (dt * 8.0).min(1.0);
	let (ph, amp, air) = (gait.phase, gait.amp, gait.air);

	let rot = Quat::from_rotation_y(p.yaw);
	let fwd = rot * Vec3::NEG_Z;
	let right = rot * Vec3::X;
	let up = Vec3::Y;
	let crouch = ((1.75 - p.height) / (1.75 - 1.1)).clamp(0.0, 1.0);
	let sprint = if p.sprinting && p.on_ground { 1.0 } else { 0.0 };

	let eye = cam.translation;
	let feet = p.pos;
	let head = eye - fwd * 0.07 + up * 0.03;
	let neck_top = head - up * (0.09 * d.neck) - fwd * 0.01;
	let lean = fwd * (0.06 * sprint + 0.12 * crouch);
	let chest = neck_top - up * 0.1 + lean * 0.5;
	// Hips: as high as the legs allow under the eye; folded down and pushed back
	// when crouching so the knees come forward.
	let hip_cam = (eye.y - feet.y) - d.torso_len * (1.0 - crouch) - 0.45 * d.scale * crouch;
	let hip_y = hip_cam.min(d.hips(crouch));
	let pelvis = feet + up * hip_y.max(0.3) - fwd * (0.04 + 0.22 * crouch) + up * (ph * 2.0).cos().abs() * 0.02 * amp;

	let head_rot = rig.head_look.unwrap_or(cam.rotation);
	let head_t = Transform::from_translation(head)
		.with_rotation(head_rot)
		.with_scale(d.head);
	out.push((Part::Head, head_t));
	out.push((Part::HeadRoot, head_t));
	// The hood, bunched at the back of the neck.
	out.push((
		Part::Hood,
		Transform::from_translation(neck_top - fwd * 0.1 - up * 0.02)
			.with_rotation(rot)
			.with_scale(Vec3::new(1.15, 0.65, 0.8) * d.head.x / 0.85)
	));
	out.push((Part::Neck, bone(neck_top, chest + up * 0.08, d.neck_r)));
	let torso_mid = (chest + pelvis + up * 0.12) * 0.5;
	let torso_up = (chest - pelvis).normalize_or(up);
	let torso_rot = Quat::from_rotation_arc(Vec3::Y, torso_up) * rot;
	out.push((
		Part::Torso,
		Transform::from_translation(torso_mid)
			.with_rotation(torso_rot)
			.with_scale(Vec3::new(
				d.torso_xz.0,
				((chest - pelvis).length() - 0.12).max(0.2) / 0.5 + 0.2,
				0.62 * d.torso_xz.1
			))
	));
	out.push((
		Part::ChestRoot,
		Transform::from_translation(torso_mid)
			.with_rotation(torso_rot)
			.with_scale(Vec3::new(d.torso_xz.0, 1.0, 0.62 * d.torso_xz.1))
	));
	out.push((
		Part::Pelvis,
		Transform::from_translation(pelvis)
			.with_rotation(rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
			.with_scale(Vec3::new(1.0, d.pelvis_x, 0.7 * d.torso_xz.1))
	));

	legs(
		&mut out,
		d,
		rig,
		[pelvis, feet],
		[fwd, right],
		[ph, amp, air],
		[sprint, crouch],
		rot
	);
	arms(
		&mut out,
		d,
		cam,
		chest,
		[fwd, right],
		rot,
		[ph, amp, air, sprint, crouch],
		rig.off_hand
	);
	if rig.hands_up > 0.0 {
		raise(&mut out, d, chest, feet, [fwd, right], rig.hands_up.min(1.0));
	}
	out
}

/// Both arms from wherever they are to straight up, palms out in front; the torch falls.
fn raise(
	out: &mut [(Part, Transform)],
	d: &Dims,
	chest: Vec3,
	feet: Vec3,
	[fwd, right]: [Vec3; 2],
	k: f32
) {
	let up = Vec3::Y;
	let was = |out: &[(Part, Transform)], p: Part| out.iter().find(|(q, _)| *q == p).map(|(_, t)| *t);
	for (side, sgn) in [(false, -1.0f32), (true, 1.0)] {
		let Some(hand) = was(out, Part::Hand(side)) else { continue };
		let shoulder = chest + right * sgn * d.shoulder_half + up * (0.04 + 0.05 * k);
		let top = shoulder + up * 0.5 * d.scale + right * sgn * 0.13 + fwd * 0.05;
		// (Out in front on the way, not through the chest; the left a touch behind the right.)
		let arc = (k * std::f32::consts::PI).sin();
		let target = hand.translation.lerp(top, k) + fwd * 0.2 * arc + right * sgn * 0.12 * arc;
		let bend = (-up * (1.0 - k) - fwd * 0.3 * (1.0 - k) + right * sgn * (0.4 + 0.6 * k)).normalize();
		let (elbow, wrist) = two_bone(shoulder, target, d.upper_arm, d.forearm, bend);
		// Fingers along the arm, palm to the front.
		let y = -(wrist - elbow).normalize_or(up);
		let x = -fwd * sgn;
		let x = (x - y * x.dot(y)).normalize_or(right);
		let open = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
		let t = Transform::from_translation(hand.translation.lerp(wrist - y * 0.05, (k * 4.0).min(1.0)))
			.with_rotation(hand.rotation.slerp(open, (k * 1.6).min(1.0)))
			.with_scale(hand.scale);
		for (p, o) in out.iter_mut() {
			if *p == Part::UpperArm(side) {
				*o = bone(shoulder, elbow, d.upper_arm_r);
			} else if *p == Part::Forearm(side) {
				*o = bone(elbow, wrist, d.forearm_r);
			} else if *p == Part::Hand(side) || *p == Part::HandRoot(side) {
				*o = t;
			}
		}
	}
	if let Some((_, t)) = out.iter_mut().find(|(p, _)| *p == Part::Torch) {
		let f = (k * 3.0).min(1.0);
		let floor = feet + right * 0.5 + fwd * 0.25;
		t.translation = t.translation.lerp(floor, f).with_y(t.translation.y + (feet.y + 0.03 - t.translation.y) * f * f);
		t.rotation = t.rotation.slerp(
			Quat::from_rotation_arc(up, (fwd + right * 0.6).normalize()),
			f
		);
	}
}

/// The front of a dying neck, -Z pointing out of it; and the chest under it.
pub(crate) fn throat(
	p: &crate::characters::clips::Dying,
	at: Vec3,
	yaw: f32,
	d: &Dims
) -> (Transform, Transform) {
	let rot = Quat::from_rotation_y(yaw);
	let k = (d.thigh + d.shin) / (THIGH + SHIN);
	let pelvis = at + rot * Vec3::new(p.root.x * k, (p.root.y * k).max(0.14), p.root.z * k);
	let torso = rot * p.torso;
	let top = pelvis + torso * Vec3::Y * (d.torso_len - 0.06);
	(
		Transform::from_translation(top + torso * Vec3::new(0.0, 0.0, -d.neck_r - 0.01)).with_rotation(torso),
		Transform::from_translation(top + torso * Vec3::new(0.0, -0.16, -0.116 * d.torso_xz.1)).with_rotation(torso)
	)
}

/// Every part of somebody dying: feet at `at` when it began, facing `yaw`.
pub(crate) fn dying(
	p: &crate::characters::clips::Dying,
	at: Vec3,
	yaw: f32,
	d: &Dims
) -> Vec<(Part, Transform)> {
	use std::f32::consts::FRAC_PI_2;
	let rot = Quat::from_rotation_y(yaw);
	let mut out = Vec::with_capacity(26);
	let k = (d.thigh + d.shin) / (THIGH + SHIN);
	let pelvis = at + rot * Vec3::new(p.root.x * k, (p.root.y * k).max(0.14), p.root.z * k);
	let torso = rot * p.torso;
	let neck_top = pelvis + torso * Vec3::Y * (d.torso_len - 0.06);
	let chest = neck_top - torso * Vec3::Y * 0.1;
	let head_rot = rot * p.head;
	let head_t = Transform::from_translation(neck_top + head_rot * Vec3::new(0.0, 0.09 * d.neck, -0.01))
		.with_rotation(head_rot)
		.with_scale(d.head);
	out.push((Part::Head, head_t));
	out.push((Part::HeadRoot, head_t));
	out.push((
		Part::Hood,
		Transform::from_translation(neck_top + torso * Vec3::new(0.0, -0.02, 0.1))
			.with_rotation(torso)
			.with_scale(Vec3::new(1.15, 0.65, 0.8) * d.head.x / 0.85)
	));
	out.push((Part::Neck, bone(neck_top, chest + torso * Vec3::Y * 0.08, d.neck_r)));
	let mid = (chest + pelvis + torso * Vec3::Y * 0.12) * 0.5;
	out.push((
		Part::Torso,
		Transform::from_translation(mid).with_rotation(torso).with_scale(Vec3::new(
			d.torso_xz.0,
			((chest - pelvis).length() - 0.12).max(0.2) / 0.5 + 0.2,
			0.62 * d.torso_xz.1
		))
	));
	out.push((
		Part::ChestRoot,
		Transform::from_translation(mid)
			.with_rotation(torso)
			.with_scale(Vec3::new(d.torso_xz.0, 1.0, 0.62 * d.torso_xz.1))
	));
	out.push((
		Part::Pelvis,
		Transform::from_translation(pelvis)
			.with_rotation(torso * Quat::from_rotation_z(FRAC_PI_2))
			.with_scale(Vec3::new(1.0, d.pelvis_x, 0.7 * d.torso_xz.1))
	));
	// Nothing goes through the floor, whatever their build.
	let floor = |p: Vec3, r: f32| Vec3::new(p.x, p.y.max(at.y + r), p.z);
	for (i, side) in [false, true].into_iter().enumerate() {
		let sx = if side { 1.0 } else { -1.0 };
		let hip = pelvis + torso * Vec3::new(sx * d.hip_half, 0.0, 0.0);
		let knee = floor(hip + rot * p.thigh[i] * d.thigh, d.shin_r);
		let ankle = floor(knee + rot * p.shin[i] * d.shin, 0.05);
		out.push((Part::Thigh(side), bone(hip, knee, d.thigh_r)));
		out.push((Part::Shin(side), bone(knee, ankle, d.shin_r)));
		let foot = rot * p.foot[i];
		let at_foot = floor(ankle + foot * Vec3::new(0.0, -0.03, -0.07 * d.foot), 0.04);
		out.push((
			Part::Foot(side),
			Transform::from_translation(at_foot)
				.with_rotation(foot * Quat::from_rotation_x(-FRAC_PI_2))
				.with_scale(Vec3::new(1.05, 1.0, 0.85) * d.foot)
		));
		out.push((
			Part::FootRoot(side),
			Transform::from_translation(at_foot)
				.with_rotation(foot)
				.with_scale(Vec3::splat(d.foot))
		));
		let shoulder = chest + torso * Vec3::new(sx * d.shoulder_half, 0.04, 0.0);
		let elbow = floor(shoulder + rot * p.upper[i] * d.upper_arm, d.upper_arm_r);
		let wrist = floor(elbow + rot * p.fore[i] * d.forearm, d.forearm_r);
		out.push((Part::UpperArm(side), bone(shoulder, elbow, d.upper_arm_r)));
		out.push((Part::Forearm(side), bone(elbow, wrist, d.forearm_r)));
		let along = (wrist - elbow).normalize_or(Vec3::NEG_Y);
		let hand = Transform::from_translation(wrist + along * 0.05)
			.with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, along) * rot)
			.with_scale(Vec3::splat(d.hand));
		out.push((Part::Hand(side), hand));
		out.push((Part::HandRoot(side), hand));
	}
	// The torch, dropped beside them.
	out.push((
		Part::Torch,
		Transform::from_translation(at + rot * Vec3::new(0.55, 0.03, 0.1))
			.with_rotation(rot * Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_x(0.5))
	));
	out
}

/// Both legs: hips to planted ankles through the two-bone solver.
#[allow(clippy::too_many_arguments)]
fn legs(
	out: &mut Vec<(Part, Transform)>,
	d: &Dims,
	rig: &Rig,
	[pelvis, feet]: [Vec3; 2],
	[fwd, right]: [Vec3; 2],
	[ph, amp, air]: [f32; 3],
	[sprint, crouch]: [f32; 2],
	rot: Quat
) {
	let up = Vec3::Y;
	for (side, sgn, off) in [(false, -1.0, 0.0), (true, 1.0, std::f32::consts::PI)] {
		let hip = pelvis + right * sgn * d.hip_half;
		let s = (ph + off).sin();
		let lift = (ph + off).cos().max(0.0);
		let stride = (0.32 + 0.12 * sprint) * d.scale;
		let want = feet + right * sgn * 0.12 * d.hip_half / 0.1 + fwd * (s * stride * amp + 0.05 * crouch);
		let mut foot = ik::plant_foot(want, 0.045, lift * 0.13 * amp, feet.y, rig.ground);
		// In the air: knees up, feet tucked under.
		foot = foot.lerp(hip - up * 0.62 * d.scale + fwd * (0.08 + 0.12 * sgn * 0.5), air);
		let (knee, ankle) = two_bone(hip, foot, d.thigh, d.shin, fwd + up * 0.1);
		out.push((Part::Thigh(side), bone(hip, knee, d.thigh_r)));
		out.push((Part::Shin(side), bone(knee, ankle, d.shin_r)));
		// Tilt to the slope under the foot, if there is one.
		let slope = match ((rig.ground)(foot + fwd * 0.1), (rig.ground)(foot - fwd * 0.1)) {
			(Some(a), Some(b)) => ik::foot_pitch(a, b, 0.2),
			_ => 0.0
		};
		let toe_pitch = -s * 0.25 * amp + slope * (1.0 - air);
		let at = ankle - up * 0.03 + fwd * 0.07 * d.foot;
		out.push((
			Part::Foot(side),
			Transform::from_translation(at)
				.with_rotation(rot * Quat::from_rotation_x(toe_pitch - std::f32::consts::FRAC_PI_2))
				.with_scale(Vec3::new(1.05, 1.0, 0.85) * d.foot)
		));
		out.push((
			Part::FootRoot(side),
			Transform::from_translation(at)
				.with_rotation(rot * Quat::from_rotation_x(toe_pitch))
				.with_scale(Vec3::splat(d.foot))
		));
	}
}

/// The right arm holds the torch where the first-person view shows it; the left
/// swings opposite the left leg.
fn arms(
	out: &mut Vec<(Part, Transform)>,
	d: &Dims,
	cam: &Transform,
	chest: Vec3,
	[fwd, right]: [Vec3; 2],
	rot: Quat,
	[ph, amp, air, sprint, crouch]: [f32; 5],
	off_hand: Option<Vec3>
) {
	let up = Vec3::Y;
	let grip = cam.transform_point(Vec3::new(0.17, -0.2, -0.36));
	let shoulder_r = chest + right * d.shoulder_half + up * 0.04;
	let (elbow, wrist) = two_bone(shoulder_r, grip, d.upper_arm, d.forearm, -up + right * 0.6 - fwd * 0.2);
	out.push((Part::UpperArm(true), bone(shoulder_r, elbow, d.upper_arm_r)));
	out.push((Part::Forearm(true), bone(elbow, wrist, d.forearm_r)));
	let look = cam.rotation;
	let hand_t = Transform::from_translation(wrist + (look * Vec3::NEG_Z) * 0.04).with_rotation(look);
	out.push((Part::Hand(true), hand_t.with_scale(Vec3::splat(d.hand))));
	out.push((Part::HandRoot(true), hand_t.with_scale(Vec3::splat(d.hand))));
	out.push((
		Part::Torch,
		Transform::from_translation(wrist + (look * Vec3::NEG_Z) * 0.1 + (look * Vec3::Y) * 0.01)
			.with_rotation(look * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
	));

	let shoulder_l = chest - right * d.shoulder_half + up * 0.04;
	let swing = ph.sin() * 0.28 * amp * (1.0 + sprint);
	let hand_l = shoulder_l - up * (0.54 * d.scale - 0.1 * air) + fwd * (swing + 0.05 + 0.15 * crouch) - right * 0.06
		+ up * 0.25 * air;
	let hand_l = off_hand.unwrap_or(hand_l);
	let (elbow_l, wrist_l) = two_bone(shoulder_l, hand_l, d.upper_arm, d.forearm, -fwd - right * 0.3);
	out.push((Part::UpperArm(false), bone(shoulder_l, elbow_l, d.upper_arm_r)));
	out.push((Part::Forearm(false), bone(elbow_l, wrist_l, d.forearm_r)));
	let hand_l_t = Transform::from_translation(wrist_l - up * 0.05)
		.with_rotation(rot)
		.with_scale(Vec3::splat(d.hand));
	out.push((Part::Hand(false), hand_l_t));
	out.push((Part::HandRoot(false), hand_l_t));
}

/// The meshes for every part of a body.
pub(crate) fn part_meshes(meshes: &mut Assets<Mesh>) -> Vec<(Part, Handle<Mesh>)> {
	part_meshes_for(meshes, &Dims::default())
}

/// The meshes for every part of a body with these measurements.
pub(crate) fn part_meshes_for(
	meshes: &mut Assets<Mesh>,
	d: &Dims
) -> Vec<(Part, Handle<Mesh>)> {
	let unit_capsule = |r: f32, meshes: &mut Assets<Mesh>| meshes.add(Capsule3d::new(r, 1.0));
	let mut parts: Vec<(Part, Handle<Mesh>)> = vec![
		(Part::Head, meshes.add(Sphere::new(0.105).mesh().uv(24, 16))),
		(Part::Hood, meshes.add(Sphere::new(0.12).mesh().uv(20, 12))),
		(Part::Neck, unit_capsule(d.neck_r, meshes)),
		(Part::Torso, meshes.add(Capsule3d::new(0.19, 0.32))),
		(Part::Pelvis, meshes.add(Capsule3d::new(0.15, 0.08))),
		(Part::Torch, meshes.add(Cylinder::new(0.024, 0.24))),
	];
	for side in [false, true] {
		parts.push((Part::Thigh(side), unit_capsule(d.thigh_r, meshes)));
		parts.push((Part::Shin(side), unit_capsule(d.shin_r, meshes)));
		parts.push((
			Part::Foot(side),
			meshes.add(Capsule3d::new(0.05, 0.18).mesh().longitudes(12))
		));
		parts.push((Part::UpperArm(side), unit_capsule(d.upper_arm_r, meshes)));
		parts.push((Part::Forearm(side), unit_capsule(d.forearm_r, meshes)));
		parts.push((Part::Hand(side), meshes.add(Cuboid::new(0.05, 0.1, 0.09))));
	}
	parts
}

/// A body sat in a chair (the MKULTRA room's): `seat` is the middle of the seat's
/// top, `yaw` the way it faces, `head_pitch` how far the head tips down.
/// Hands on the armrests, feet flat on the floor `drop` below the seat.
pub(crate) fn sitting(
	seat: Vec3,
	yaw: f32,
	head_pitch: f32,
	drop: f32
) -> Vec<(Part, Transform)> {
	let mut out = Vec::with_capacity(18);
	let rot = Quat::from_rotation_y(yaw);
	let fwd = rot * Vec3::NEG_Z;
	let right = rot * Vec3::X;
	let up = Vec3::Y;
	// Sunk back into it, shoulders a little rounded.
	let pelvis = seat + up * 0.12 - fwd * 0.06;
	let chest = pelvis + up * 0.44 + fwd * 0.03;
	let neck_top = chest + up * 0.1 + fwd * 0.01;
	let head_rot = rot * Quat::from_rotation_x(-head_pitch);
	let head = neck_top + up * 0.09 + fwd * 0.03;
	out.push((
		Part::Head,
		Transform::from_translation(head)
			.with_rotation(head_rot)
			.with_scale(Vec3::new(0.85, 1.12, 1.05))
	));
	out.push((
		Part::Hood,
		Transform::from_translation(neck_top - fwd * 0.1 - up * 0.02)
			.with_rotation(rot)
			.with_scale(Vec3::new(1.15, 0.65, 0.8))
	));
	out.push((Part::Neck, bone(neck_top, chest + up * 0.08, 0.055)));
	let torso_mid = (chest + pelvis + up * 0.12) * 0.5;
	let torso_up = (chest - pelvis).normalize_or(up);
	out.push((
		Part::Torso,
		Transform::from_translation(torso_mid)
			.with_rotation(Quat::from_rotation_arc(Vec3::Y, torso_up) * rot)
			.with_scale(Vec3::new(
				1.0,
				((chest - pelvis).length() - 0.12).max(0.2) / 0.5 + 0.2,
				0.62
			))
	));
	out.push((
		Part::Pelvis,
		Transform::from_translation(pelvis)
			.with_rotation(rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
			.with_scale(Vec3::new(1.0, 1.0, 0.7))
	));
	let floor = seat.y - drop;
	for (side, sgn) in [(false, -1.0f32), (true, 1.0)] {
		let hip = pelvis + right * sgn * HIP_HALF;
		// Knees a touch apart, feet flat under them.
		let foot = Vec3::new(hip.x, floor + 0.075, hip.z) + fwd * 0.5 + right * sgn * 0.05;
		let (knee, ankle) = two_bone(hip, foot, THIGH, SHIN, fwd + up * 0.6);
		out.push((Part::Thigh(side), bone(hip, knee, 0.075)));
		out.push((Part::Shin(side), bone(knee, ankle, 0.055)));
		out.push((
			Part::Foot(side),
			Transform::from_translation(ankle - up * 0.03 + fwd * 0.07)
				.with_rotation(rot * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
				.with_scale(Vec3::new(1.05, 1.0, 0.85))
		));
		// Hands on the armrests.
		let shoulder = chest + right * sgn * SHOULDER_HALF + up * 0.04;
		let hand = seat + right * sgn * 0.26 + fwd * 0.2 + up * 0.25;
		let (elbow, wrist) = two_bone(
			shoulder,
			hand,
			UPPER_ARM,
			FOREARM,
			-fwd * 0.6 - up * 0.4 + right * sgn * 0.3
		);
		out.push((Part::UpperArm(side), bone(shoulder, elbow, 0.05)));
		out.push((Part::Forearm(side), bone(elbow, wrist, 0.042)));
		out.push((
			Part::Hand(side),
			Transform::from_translation(wrist + fwd * 0.05)
				.with_rotation(rot * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
		));
	}
	// The torch, switched off, in their lap.
	out.push((
		Part::Torch,
		Transform::from_translation(pelvis + fwd * 0.22 + up * 0.08)
			.with_rotation(rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
	));
	out
}
