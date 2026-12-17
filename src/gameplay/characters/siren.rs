//! Siren Head: a tall skeletal humanoid with two rusted loudspeaker horns for a head,
//! built from primitives like the guard (`rig.rs`) and posed by two-bone IK.
//!
//! About seven metres standing, thin grey-brown limbs, arms that hang past the knees,
//! a long neck. In the low levels of the backrooms it cannot stand: `frame_for` folds
//! it (legs bent, torso and neck leaning forward) to fit under the ceiling, and the
//! same IK walks it. Everything here that is not an entity is pure maths and tested.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::mesh::{lathe, taper};

pub const THIGH: f32 = 1.65;
pub const SHIN: f32 = 1.65;
pub const TORSO: f32 = 1.5;
pub const NECK: f32 = 1.4;
pub const UPPER_ARM: f32 = 1.7;
pub const FOREARM: f32 = 1.8;
/// Radius of a horn's bell mouth.
pub const BELL: f32 = 0.44;
/// Hip height standing (a hair under the leg length, so the knees are never locked).
pub const HIP_STAND: f32 = 3.2;
pub const HIP_FOLDED: f32 = 1.1;
/// Lean of the torso, folded as far as it goes (rad from vertical).
pub const LEAN_FOLDED: f32 = 1.45;
/// Fraction of the walk cycle a foot is on the ground.
pub const STANCE: f32 = 0.6;
/// Walking at this speed (m/s) is a full stride.
pub const FULL_STRIDE: f32 = 2.6;

/// How tall it stands: the top of the horns when upright.
#[cfg(test)]
pub fn standing_height() -> f32 {
	head_height(&frame(0.0)) + BELL + 0.35
}

/// The body's frame: how high the hips are and how far the torso and neck lean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
	pub stoop:     f32,
	pub hip_y:     f32,
	pub lean:      f32,
	pub neck_lean: f32
}

/// 0 = standing tall, 1 = folded as small as it gets.
pub fn frame(stoop: f32) -> Frame {
	let s = stoop.clamp(0.0, 1.0);
	let lean = s * LEAN_FOLDED;
	Frame {
		stoop: s,
		hip_y: HIP_STAND + (HIP_FOLDED - HIP_STAND) * s,
		lean,
		neck_lean: lean * 0.95
	}
}

/// Height of the middle of the head above the feet.
pub fn head_height(f: &Frame) -> f32 {
	f.hip_y + TORSO * f.lean.cos() + NECK * f.neck_lean.cos()
}

/// The least folded frame whose head (and bell) fits under `ceiling` (m).
pub fn frame_for(ceiling: f32) -> Frame {
	let target = ceiling - BELL - 0.12;
	if head_height(&frame(0.0)) <= target {
		return frame(0.0);
	}
	let (mut lo, mut hi) = (0.0f32, 1.0f32);
	for _ in 0..30 {
		let mid = (lo + hi) * 0.5;
		if head_height(&frame(mid)) > target {
			lo = mid;
		} else {
			hi = mid;
		}
	}
	frame(hi)
}

/// Two-bone IK in the vertical plane. The end point is `dx` forward and `dy` below the
/// joint; returns (the upper bone's angle forward from straight down, how far the lower
/// bone bends back from the upper: always >= 0, so the joint points forward).
pub fn two_bone(
	upper: f32,
	lower: f32,
	dx: f32,
	dy: f32
) -> (f32, f32) {
	let d = (dx * dx + dy * dy)
		.sqrt()
		.clamp((upper - lower).abs() + 0.02, upper + lower - 0.002);
	let base = dx.atan2(dy);
	let cos_a = ((upper * upper + d * d - lower * lower) / (2.0 * upper * d)).clamp(-1.0, 1.0);
	let cos_k = ((upper * upper + lower * lower - d * d) / (2.0 * upper * lower)).clamp(-1.0, 1.0);
	(base + cos_a.acos(), PI - cos_k.acos())
}

/// Where the end of a two-bone chain ends up (forward, below) for those angles: the
/// inverse of `two_bone`, for tests.
#[cfg(test)]
pub fn two_bone_end(
	upper: f32,
	lower: f32,
	a: f32,
	bend: f32
) -> (f32, f32) {
	(
		upper * a.sin() + lower * (a - bend).sin(),
		upper * a.cos() + lower * (a - bend).cos()
	)
}

/// A foot's place in the walk cycle: how far forward of the hip, and how high off the floor.
pub fn foot_path(
	phase: f32,
	step: f32,
	lift: f32
) -> (f32, f32) {
	let u = (phase / TAU).rem_euclid(1.0);
	if u < STANCE {
		// On the ground, sliding back under the body at the speed it walks.
		(step * (1.0 - 2.0 * u / STANCE), 0.0)
	} else {
		let t = (u - STANCE) / (1.0 - STANCE);
		let ease = t * t * (3.0 - 2.0 * t);
		(-step + 2.0 * step * ease, lift * (t * PI).sin())
	}
}

/// How fast the stride phase advances (rad/s) for a walking speed (m/s) and step length.
pub fn stride_rate(
	speed: f32,
	step: f32
) -> f32 {
	speed * TAU / (2.0 * step / STANCE)
}

/// Step length and foot lift for a frame (a folded body takes shorter, lower steps).
pub fn step_of(f: &Frame) -> (f32, f32) {
	(0.9 - 0.3 * f.stoop, 0.7 - 0.3 * f.stoop)
}

/// Joint angles for one instant. Angles are about X (positive swings forward), except
/// `head_roll` (about Z) and `head_yaw` (about Y).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
	pub pelvis_y:  f32,
	pub hip:       [f32; 2],
	pub knee:      [f32; 2],
	pub shoulder:  [f32; 2],
	pub elbow:     [f32; 2],
	pub spine:     f32,
	pub neck:      f32,
	pub head:      f32,
	pub head_roll: f32,
	pub head_yaw:  f32,
	/// Where the feet are (forward, height off the floor), for tests and footsteps.
	pub feet:      [(f32, f32); 2]
}

/// The whole body at stride phase `stride` (rad), walking at `speed`, listening `listen`
/// (0..1: how far the head is cocked), at time `t` (for the idle sway).
pub fn pose(
	f: &Frame,
	stride: f32,
	speed: f32,
	listen: f32,
	t: f32
) -> Pose {
	let (step, lift) = step_of(f);
	let moving = (speed / FULL_STRIDE).clamp(0.0, 1.0);
	let step = step * moving;
	// The hips dip a little as each foot lands.
	let bob = -0.06 * (stride * 2.0).cos().abs() * moving;
	let hip_y = f.hip_y + bob;
	let mut p = Pose {
		pelvis_y: hip_y,
		spine: -f.lean + 0.05 * (t * 0.7).sin() * (1.0 - moving),
		..default()
	};
	for side in 0..2 {
		let (fx, lift_y) = foot_path(stride + side as f32 * PI, step, lift * moving.max(0.2));
		let (a, k) = two_bone(THIGH, SHIN, fx, hip_y - lift_y);
		p.hip[side] = a;
		p.knee[side] = -k;
		p.feet[side] = (fx, lift_y);
		// Arms swing against the legs; their hands are kept off the floor.
		let shoulder_y = hip_y + TORSO * f.lean.cos();
		let swing = 0.35 * (stride + (1 - side) as f32 * PI).sin() * moving;
		let hand_dy = (UPPER_ARM + FOREARM - 0.15).min(shoulder_y - 0.12);
		let (sa, ek) = two_bone(UPPER_ARM, FOREARM, swing, hand_dy);
		p.shoulder[side] = sa + f.lean;
		p.elbow[side] = -ek;
	}
	p.neck = f.lean - f.neck_lean;
	p.head = f.neck_lean;
	// Listening: the head cocks over to one side and the neck cranes a little.
	let l = listen.clamp(0.0, 1.0);
	p.head_roll = 0.55 * l + 0.04 * (t * 1.3).sin() * l;
	p.head_yaw = 0.25 * l * (t * 0.5).sin();
	p.neck += 0.12 * l;
	p
}

// ---- the body ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartKind {
	Pelvis,
	Spine,
	Hip,
	Knee,
	Shoulder,
	Elbow,
	Neck,
	Head
}

/// A joint of Siren Head's rig, driven by `pose`. `side` is 0 (left) or 1 (right).
#[derive(Component)]
pub struct SirenPart {
	pub kind: PartKind,
	pub side: usize
}

/// Marks a joint with the siren entity it belongs to.
#[derive(Component)]
pub struct SirenJoint(pub Entity);

type Mat = Handle<StandardMaterial>;

/// Build Siren Head under `root` (feet at the origin, facing -Z), pose `Pose::default`.
pub fn siren_head(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	root: Entity
) {
	let mut mat = |c: Color, rough: f32, metal: f32| {
		mats.add(StandardMaterial {
			base_color: c,
			perceptual_roughness: rough,
			metallic: metal,
			..default()
		})
	};
	let skin: Mat = mat(Color::srgb(0.36, 0.32, 0.28), 0.92, 0.0);
	let bone: Mat = mat(Color::srgb(0.5, 0.46, 0.4), 0.85, 0.0);
	let rust: Mat = mat(Color::srgb(0.42, 0.22, 0.12), 0.55, 0.55);
	let pitch: Mat = mat(Color::srgb(0.01, 0.01, 0.012), 0.4, 0.0);
	let joint = |commands: &mut Commands, parent: Entity, kind: PartKind, side: usize, t: Transform| {
		let e = commands
			.spawn((SirenPart { kind, side }, SirenJoint(root), t, Visibility::default()))
			.id();
		commands.entity(parent).add_child(e);
		e
	};
	let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: &Mat, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t))
			.id();
		commands.entity(parent).add_child(e);
	};
	let pelvis = joint(
		commands,
		root,
		PartKind::Pelvis,
		0,
		Transform::from_xyz(0.0, HIP_STAND, 0.0)
	);
	part(
		commands,
		pelvis,
		lathe(
			&[(-0.12, 0.05, 0.05, 0.0), (0.0, 0.26, 0.14, 0.0), (0.18, 0.2, 0.12, 0.0)],
			14
		),
		&skin,
		Transform::IDENTITY
	);
	for (side, sx) in [(0usize, -0.2f32), (1, 0.2)] {
		let hip = joint(commands, pelvis, PartKind::Hip, side, Transform::from_xyz(sx, 0.0, 0.0));
		part(commands, hip, taper(0.12, 0.085, THIGH), &skin, Transform::IDENTITY);
		let knee = joint(
			commands,
			hip,
			PartKind::Knee,
			side,
			Transform::from_xyz(0.0, -THIGH, 0.0)
		);
		part(commands, knee, taper(0.085, 0.055, SHIN), &skin, Transform::IDENTITY);
		part(
			commands,
			knee,
			Cuboid::new(0.15, 0.07, 0.6).into(),
			&bone,
			Transform::from_xyz(0.0, -SHIN - 0.02, -0.2)
		);
	}
	let spine = joint(commands, pelvis, PartKind::Spine, 0, Transform::IDENTITY);
	// A long, narrow, ribbed torso.
	let profile: Vec<(f32, f32, f32, f32)> = (0..=10)
		.map(|i| {
			let t = i as f32 / 10.0;
			let rib = 1.0 + 0.1 * (t * 22.0).sin().abs();
			(
				TORSO * t,
				(0.16 + 0.1 * (t * PI).sin()) * rib,
				(0.1 + 0.06 * (t * PI).sin()) * rib,
				0.0
			)
		})
		.collect();
	part(commands, spine, lathe(&profile, 16), &skin, Transform::IDENTITY);
	for (side, sx) in [(0usize, -0.3f32), (1, 0.3)] {
		let shoulder = joint(
			commands,
			spine,
			PartKind::Shoulder,
			side,
			Transform::from_xyz(sx, TORSO - 0.05, 0.0)
		);
		part(
			commands,
			shoulder,
			taper(0.075, 0.055, UPPER_ARM),
			&skin,
			Transform::IDENTITY
		);
		let elbow = joint(
			commands,
			shoulder,
			PartKind::Elbow,
			side,
			Transform::from_xyz(0.0, -UPPER_ARM, 0.0)
		);
		part(commands, elbow, taper(0.055, 0.04, FOREARM), &skin, Transform::IDENTITY);
		for (i, fx) in [-0.04f32, 0.0, 0.04].into_iter().enumerate() {
			part(
				commands,
				elbow,
				Cuboid::new(0.018, 0.45 + 0.08 * (i as f32 % 2.0), 0.018).into(),
				&bone,
				Transform::from_xyz(fx, -FOREARM - 0.2, 0.0).with_rotation(Quat::from_rotation_x(0.1))
			);
		}
	}
	let neck = joint(commands, spine, PartKind::Neck, 0, Transform::from_xyz(0.0, TORSO, 0.0));
	part(
		commands,
		neck,
		lathe(
			&[
				(0.0, 0.1, 0.1, 0.0),
				(NECK * 0.5, 0.06, 0.06, 0.0),
				(NECK, 0.07, 0.07, 0.0)
			],
			10
		),
		&skin,
		Transform::IDENTITY
	);
	let head = joint(commands, neck, PartKind::Head, 0, Transform::from_xyz(0.0, NECK, 0.0));
	// The mast the horns bolt to.
	part(
		commands,
		head,
		Cylinder::new(0.09, 0.5).into(),
		&rust,
		Transform::from_xyz(0.0, 0.0, 0.0)
	);
	let horn = lathe(
		&[
			(0.0, 0.07, 0.07, 0.0),
			(0.2, 0.1, 0.1, 0.0),
			(0.55, 0.19, 0.19, 0.0),
			(0.85, 0.33, 0.33, 0.0),
			(1.0, BELL, BELL, 0.0)
		],
		20
	);
	for (sign, side) in [(1.0f32, 0usize), (-1.0, 1)] {
		let aim = Quat::from_rotation_y(0.3 * sign) * Quat::from_rotation_z(-FRAC_PI_2 * sign);
		let base = Vec3::new(0.08 * sign, 0.0, 0.0);
		let horn_e = commands
			.spawn((
				Mesh3d(meshes.add(horn.clone())),
				MeshMaterial3d(rust.clone()),
				Transform::from_translation(base).with_rotation(aim)
			))
			.id();
		commands.entity(head).add_child(horn_e);
		// The dark inside the bell, and its lip.
		let pit = commands
			.spawn((
				Mesh3d(meshes.add(Cylinder::new(BELL * 0.92, 0.02))),
				MeshMaterial3d(pitch.clone()),
				Transform::from_xyz(0.0, 0.995, 0.0)
			))
			.id();
		let lip = commands
			.spawn((
				Mesh3d(meshes.add(Torus::new(BELL - 0.02, BELL + 0.035))),
				MeshMaterial3d(rust.clone()),
				Transform::from_xyz(0.0, 1.0, 0.0)
			))
			.id();
		commands.entity(horn_e).add_children(&[pit, lip]);
		let _ = side;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn two_bone_reaches_its_target() {
		for (dx, dy) in [(0.0, 3.0), (0.8, 2.9), (-0.9, 3.1), (0.5, 1.5), (1.2, 1.1), (-0.5, 0.8)] {
			let (a, k) = two_bone(THIGH, SHIN, dx, dy);
			assert!(k >= -1e-4, "knee bends the wrong way: {k}");
			let (ex, ey) = two_bone_end(THIGH, SHIN, a, k);
			assert!(
				(ex - dx).abs() < 0.02 && (ey - dy).abs() < 0.02,
				"({dx},{dy}) -> ({ex},{ey})"
			);
		}
		// Out of reach: stretches straight, no NaN.
		let (a, k) = two_bone(THIGH, SHIN, 0.0, 9.0);
		assert!(a.is_finite() && k.is_finite() && k < 0.2);
	}

	#[test]
	fn a_standing_siren_is_six_to_eight_metres_tall() {
		let h = standing_height();
		assert!((6.0..8.0).contains(&h), "{h}");
	}

	#[test]
	fn it_folds_to_fit_any_level_ceiling() {
		for ceil in [2.1f32, 2.7, 3.3, 3.6, 9.0] {
			let f = frame_for(ceil);
			let top = head_height(&f) + BELL;
			assert!(top <= ceil + 0.2, "ceiling {ceil}: head top {top} (stoop {})", f.stoop);
		}
		assert_eq!(frame_for(30.0).stoop, 0.0);
		// Lower ceilings fold it more.
		assert!(frame_for(2.1).stoop > frame_for(3.6).stoop);
	}

	#[test]
	fn feet_alternate_and_never_sink_into_the_floor() {
		for stoop in [0.0, 0.5, 1.0] {
			let f = frame(stoop);
			for i in 0..200 {
				let phase = i as f32 / 200.0 * TAU * 2.0;
				let p = pose(&f, phase, 2.4, 0.0, 0.0);
				assert!(p.feet.iter().all(|(_, y)| *y >= -1e-5));
				assert!(p
					.hip
					.iter()
					.chain(&p.knee)
					.chain(&p.shoulder)
					.chain(&p.elbow)
					.all(|a| a.is_finite()));
				// Knees bend backward only (rotation about X is negative).
				assert!(p.knee.iter().all(|k| *k <= 1e-4));
			}
			// One foot is on the ground while the other swings.
			let p = pose(&f, 0.3 * TAU, 2.4, 0.0, 0.0);
			assert!((p.feet[0].1 - p.feet[1].1).abs() > 0.01 || p.feet[0].0 != p.feet[1].0);
		}
	}

	#[test]
	fn stance_foot_does_not_slide_on_the_ground() {
		let (step, _) = step_of(&frame(0.0));
		let speed = 2.0;
		let rate = stride_rate(speed, step);
		let dt = 0.01;
		let (a, _) = foot_path(0.1 * TAU, step, 0.7);
		let (b, _) = foot_path(0.1 * TAU + rate * dt, step, 0.7);
		// The foot moves back under the body at the speed the body moves forward.
		assert!(((a - b) / dt - speed).abs() < 0.05, "slides at {}", (a - b) / dt);
	}

	#[test]
	fn swing_foot_lifts_and_lands_where_stance_starts() {
		let (step, lift) = (0.9, 0.7);
		let (x0, y0) = foot_path(0.0, step, lift);
		let (xe, ye) = foot_path(TAU - 1e-3, step, lift);
		assert!((x0 - step).abs() < 1e-5 && y0 == 0.0);
		assert!((xe - x0).abs() < 0.05 && ye < 0.02, "swing ends at {xe},{ye}");
		let (_, mid) = foot_path((STANCE + (1.0 - STANCE) * 0.5) * TAU, step, lift);
		assert!((mid - lift).abs() < 1e-3);
	}

	#[test]
	fn listening_cocks_the_head_and_stops_the_stride() {
		let f = frame(0.2);
		let still = pose(&f, 1.0, 0.0, 0.0, 0.5);
		let listening = pose(&f, 1.0, 0.0, 1.0, 0.5);
		assert!(listening.head_roll > still.head_roll + 0.3);
		// Standing still: no stride, so no foot is off the floor beyond the idle lift.
		assert!(still.feet.iter().all(|(_, y)| *y < 0.2));
	}

	#[test]
	fn hands_stay_off_the_floor_even_folded() {
		for stoop in [0.0, 0.6, 1.0] {
			let f = frame(stoop);
			for phase in [0.0f32, 1.0, 2.0, 4.0] {
				let p = pose(&f, phase, 2.0, 0.0, 0.0);
				let shoulder_y = p.pelvis_y + TORSO * f.lean.cos();
				for s in 0..2 {
					let (_, below) = two_bone_end(UPPER_ARM, FOREARM, p.shoulder[s] - f.lean, -p.elbow[s]);
					assert!(
						shoulder_y - below > -0.05,
						"stoop {stoop}: hand {below} m below a shoulder at {shoulder_y}"
					);
				}
			}
		}
	}
}
