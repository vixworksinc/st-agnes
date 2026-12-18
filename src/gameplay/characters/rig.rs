//! The guard's body, built from lathed parts under one root entity.

use std::f32::consts::{FRAC_PI_2, PI};

use super::{
	mesh::{lathe, taper},
	text::security_text,
	*
};

type Mat = Handle<StandardMaterial>;
type Part<'a> = &'a mut dyn FnMut(&mut Commands, Entity, Mesh, &Handle<StandardMaterial>, Transform) -> Entity;

/// Palette: a washed-out slate work jacket, near-black trousers and boots, and
/// skin the grey-white of something that hasn't seen daylight in years.
struct GuardMats {
	jacket:      Mat,
	jacket_dark: Mat,
	trousers:    Mat,
	leather:     Mat,
	skin:        Mat,
	skin_shadow: Mat,
	void:        Mat,
	gum:         Mat,
	tooth:       Mat,
	nail:        Mat,
	silver:      Mat,
	zip:         Mat,
	text_m:      Mat,
	/// Holding a torch.
	torch:       bool
}

impl GuardMats {
	fn new(
		mats: &mut Assets<StandardMaterial>,
		images: &mut Assets<Image>
	) -> Self {
		let mut mat = |c: Color, rough: f32, metal: f32| {
			mats.add(StandardMaterial {
				base_color: c,
				perceptual_roughness: rough,
				metallic: metal,
				..default()
			})
		};
		// Palette: a washed-out slate work jacket, near-black trousers and boots, and
		// skin the grey-white of something that hasn't seen daylight in years.
		let jacket = mat(Color::srgb(0.05, 0.056, 0.066), 0.92, 0.0);
		let jacket_dark = mat(Color::srgb(0.028, 0.03, 0.036), 0.92, 0.0);
		let trousers = mat(Color::srgb(0.04, 0.042, 0.048), 0.8, 0.0);
		let leather = mat(Color::srgb(0.02, 0.02, 0.02), 0.35, 0.0);
		let skin = mat(Color::srgb(0.4, 0.38, 0.35), 0.78, 0.0);
		let skin_shadow = mat(Color::srgb(0.16, 0.14, 0.13), 0.85, 0.0);
		let void = mat(Color::srgb(0.0, 0.0, 0.0), 1.0, 0.0);
		let gum = mat(Color::srgb(0.12, 0.03, 0.03), 0.6, 0.0);
		let tooth = mat(Color::srgb(0.62, 0.58, 0.47), 0.45, 0.0);
		let nail = mat(Color::srgb(0.1, 0.085, 0.07), 0.3, 0.0);
		let silver = mat(Color::srgb(0.72, 0.72, 0.74), 0.3, 1.0);
		let zip = mat(Color::srgb(0.35, 0.36, 0.38), 0.4, 0.8);
		let text_m = mats.add(StandardMaterial {
			base_color_texture: Some(images.add(security_text())),
			alpha_mode: AlphaMode::Mask(0.5),
			perceptual_roughness: 0.8,
			..default()
		});
		Self {
			jacket,
			jacket_dark,
			trousers,
			leather,
			skin,
			skin_shadow,
			void,
			gum,
			tooth,
			nail,
			silver,
			zip,
			text_m,
			torch: true
		}
	}

	/// Every part of him the same.
	fn all(m: &Mat) -> Self {
		Self {
			jacket:      m.clone(),
			jacket_dark: m.clone(),
			trousers:    m.clone(),
			leather:     m.clone(),
			skin:        m.clone(),
			skin_shadow: m.clone(),
			void:        m.clone(),
			gum:         m.clone(),
			tooth:       m.clone(),
			nail:        m.clone(),
			silver:      m.clone(),
			zip:         m.clone(),
			text_m:      m.clone(),
			torch:       false
		}
	}
}

/// The head is pushed out in front of him (centre offset).
const HF: f32 = 0.14;

fn at(
	x: f32,
	y: f32,
	z: f32
) -> Transform {
	Transform::from_xyz(x, y, z)
}

/// Build the guard under `root` (feet at the origin, facing -Z, 2.11 m tall to the cap).
pub fn guard(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	root: Entity
) -> GuardRig {
	let m = GuardMats::new(mats, images);
	let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t))
			.id();
		commands.entity(parent).add_child(e);
		e
	};
	let torch_hand = body(commands, &mut part, root, &m);
	GuardRig { torch_hand }
}

/// Only the shape of a person, in one material: no cap, no torch. `shapes` keeps the meshes
/// from one to the next, so a crowd of them is drawn in one go.
pub fn outline(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mat: &Handle<StandardMaterial>,
	root: Entity,
	shapes: &mut Vec<Handle<Mesh>>
) {
	let m = GuardMats::all(mat);
	let mut n = 0;
	let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
		if n == shapes.len() {
			shapes.push(meshes.add(mesh));
		}
		n += 1;
		let e = commands
			.spawn((Mesh3d(shapes[n - 1].clone()), MeshMaterial3d(m.clone()), t))
			.id();
		commands.entity(parent).add_child(e);
		e
	};
	body(commands, &mut part, root, &m);
}

/// All of him under `root`; returns the hand that holds the torch.
fn body(
	commands: &mut Commands,
	mut part: Part,
	root: Entity,
	m: &GuardMats
) -> Entity {
	// Hips, back, neck and skull: each a pivot, with a holder under it that puts the parts
	// back in the body's own coordinates (feet at the origin).
	let pelvis = pivot(commands, root, Vec3::Y * super::gait::HIP, JointKind::Pelvis);
	let spine = pivot(commands, pelvis, Vec3::Y * 1.02, JointKind::Spine);
	let neck = pivot(commands, spine, Vec3::new(0.0, 1.62, -0.06), JointKind::Neck);
	let head = pivot(commands, neck, Vec3::new(0.0, 1.85, -0.12), JointKind::Head);
	spawn_torso(commands, &mut part, spine, m);
	spawn_neck(commands, &mut part, neck, m);
	spawn_head(commands, &mut part, head, m);
	if m.torch {
		spawn_cap(commands, &mut part, head, m);
	}
	spawn_limbs(commands, &mut part, pelvis, spine, m)
}

/// A joint at `at` (body coordinates) under `parent`, and the holder for what it moves.
fn pivot(
	commands: &mut Commands,
	parent: Entity,
	at: Vec3,
	kind: JointKind
) -> Entity {
	let joint = commands
		.spawn((
			Joint {
				kind,
				phase: 0.0,
				right: false,
				rest: Quat::IDENTITY
			},
			Transform::from_translation(at),
			Visibility::default()
		))
		.id();
	let holder = commands
		.spawn((Transform::from_translation(-at), Visibility::default()))
		.id();
	commands.entity(parent).add_child(joint);
	commands.entity(joint).add_child(holder);
	holder
}

fn spawn_torso(
	commands: &mut Commands,
	part: Part,
	root: Entity,
	m: &GuardMats
) {
	let GuardMats {
		jacket,
		jacket_dark,
		trousers,
		leather,
		silver,
		zip,
		text_m,
		..
	} = m;
	// ---- torso: a long, narrow, round-shouldered body in a zipped jacket --------
	// (Forward offsets grow toward the top: he stoops, head pushed out ahead of him.)
	part(
		commands,
		root,
		lathe(
			&[
				(0.94, 0.13, 0.095, 0.0),
				(1.0, 0.142, 0.1, 0.0),
				(1.06, 0.145, 0.102, 0.002)
			],
			28
		),
		&trousers,
		Transform::IDENTITY
	);
	part(
		commands,
		root,
		lathe(
			&[
				(1.0, 0.152, 0.11, 0.0),
				(1.06, 0.15, 0.108, 0.004),
				(1.16, 0.138, 0.1, 0.01),
				(1.28, 0.142, 0.1, 0.018),
				(1.4, 0.152, 0.104, 0.028),
				(1.5, 0.16, 0.106, 0.04),
				(1.58, 0.155, 0.1, 0.052),
				(1.63, 0.12, 0.08, 0.062),
				(1.665, 0.055, 0.05, 0.07)
			],
			28
		),
		&jacket,
		Transform::IDENTITY
	);
	// Hem band, and the duty belt showing under it.
	part(
		commands,
		root,
		lathe(&[(0.995, 0.156, 0.114, 0.0), (1.035, 0.155, 0.113, 0.002)], 28),
		&jacket_dark,
		Transform::IDENTITY
	);
	part(
		commands,
		root,
		lathe(&[(0.955, 0.136, 0.1, 0.0), (0.99, 0.138, 0.101, 0.0)], 28),
		&leather,
		Transform::IDENTITY
	);
	part(
		commands,
		root,
		Cuboid::new(0.05, 0.1, 0.03).into(),
		&leather,
		at(-0.135, 0.93, -0.06).with_rotation(Quat::from_rotation_y(0.6))
	);
	part(
		commands,
		root,
		Cylinder::new(0.004, 0.08).into(),
		&leather,
		at(-0.148, 1.02, -0.06)
	);
	part(
		commands,
		root,
		Torus::new(0.004, 0.014).into(),
		&silver,
		at(0.07, 0.94, -0.105).with_rotation(Quat::from_rotation_x(FRAC_PI_2))
	);
	for k in 0..3 {
		part(
			commands,
			root,
			Cuboid::new(0.008, 0.035, 0.002).into(),
			&silver,
			at(0.063 + k as f32 * 0.008, 0.91, -0.106).with_rotation(Quat::from_rotation_z(0.25 - k as f32 * 0.25))
		);
	}
	// Zip down the front, following the stoop.
	for k in 0..6 {
		let y = 1.04 + k as f32 * 0.095;
		let fz = 0.004 + (y - 1.0) * 0.1;
		let r = if y < 1.3 { 0.104 } else { 0.11 };
		part(
			commands,
			root,
			Cuboid::new(0.008, 0.1, 0.004).into(),
			&zip,
			at(0.0, y, -(r + fz) + 0.002).with_rotation(Quat::from_rotation_x(-0.1))
		);
	}
	// Chest patch with SECURITY on it, a pocket flap opposite.
	part(
		commands,
		root,
		Cuboid::new(0.11, 0.035, 0.004).into(),
		&jacket_dark,
		at(0.075, 1.47, -0.142).with_rotation(Quat::from_rotation_y(-0.25) * Quat::from_rotation_x(-0.15))
	);
	part(
		commands,
		root,
		Rectangle::new(0.095, 0.019).into(),
		&text_m,
		at(0.075, 1.47, -0.1448).with_rotation(Quat::from_rotation_y(PI - 0.25) * Quat::from_rotation_x(0.15))
	);
	part(
		commands,
		root,
		Cuboid::new(0.085, 0.03, 0.006).into(),
		&jacket_dark,
		at(-0.075, 1.45, -0.141).with_rotation(Quat::from_rotation_y(0.25) * Quat::from_rotation_x(-0.15))
	);
	// Lower pockets.
	for sx in [-1.0, 1.0] {
		part(
			commands,
			root,
			Cuboid::new(0.004, 0.1, 0.006).into(),
			&jacket_dark,
			at(sx * 0.1, 1.12, -0.103)
				.with_rotation(Quat::from_rotation_y(-sx * 0.6) * Quat::from_rotation_z(sx * 0.25))
		);
	}
	// Turned-up collar standing round the neck, open at the front.
	for sx in [-1.0, 1.0] {
		part(
			commands,
			root,
			Cuboid::new(0.075, 0.06, 0.012).into(),
			&jacket,
			at(sx * 0.045, 1.675, -0.11).with_rotation(Quat::from_rotation_y(sx * 0.7) * Quat::from_rotation_x(-0.35))
		);
		part(
			commands,
			root,
			Cuboid::new(0.08, 0.055, 0.012).into(),
			&jacket,
			at(sx * 0.065, 1.68, -0.045).with_rotation(Quat::from_rotation_y(sx * 1.4))
		);
	}
	// Shoulder radio.
	part(
		commands,
		root,
		Cuboid::new(0.032, 0.05, 0.024).into(),
		&leather,
		at(-0.12, 1.58, -0.12)
	);
}

/// Far too long a neck, thin and corded, craning forward.
fn spawn_neck(
	commands: &mut Commands,
	part: Part,
	root: Entity,
	m: &GuardMats
) {
	let GuardMats { skin, .. } = m;
	// Far too long a neck, thin and corded, craning forward.
	part(
		commands,
		root,
		lathe(
			&[
				(1.62, 0.05, 0.048, 0.06),
				(1.68, 0.04, 0.04, 0.075),
				(1.74, 0.034, 0.036, 0.092),
				(1.8, 0.033, 0.035, 0.108),
				(1.86, 0.036, 0.038, 0.122)
			],
			20
		),
		&skin,
		Transform::IDENTITY
	);
	// Tendons standing out down the front of it.
	for sx in [-1.0, 1.0] {
		part(
			commands,
			root,
			Capsule3d::new(0.007, 0.2).into(),
			&skin,
			at(sx * 0.018, 1.75, -0.125).with_rotation(Quat::from_rotation_x(-0.28) * Quat::from_rotation_z(sx * 0.12))
		);
	}
}

/// A narrow, long head, the jaw hanging low, and its face.
fn spawn_head(
	commands: &mut Commands,
	part: Part,
	root: Entity,
	m: &GuardMats
) {
	let GuardMats {
		skin,
		skin_shadow,
		void,
		gum,
		tooth,
		..
	} = m;
	// A narrow, long head, the jaw hanging low. Centre pushed forward by HF.
	part(
		commands,
		root,
		lathe(
			&[
				(1.835, 0.025, 0.03, HF - 0.03),
				(1.85, 0.05, 0.055, HF - 0.012),
				(1.875, 0.06, 0.072, HF),
				(1.92, 0.064, 0.082, HF),
				(1.97, 0.07, 0.088, HF - 0.004),
				(2.01, 0.07, 0.086, HF - 0.008),
				(2.045, 0.058, 0.074, HF - 0.012),
				(2.07, 0.028, 0.038, HF - 0.014)
			],
			24
		),
		&skin,
		Transform::IDENTITY
	);
	let face_z = -(HF + 0.083);
	// Eyes: two deep black pits with sunken, shadowed rims. No eyes in them.
	for sx in [-1.0, 1.0] {
		part(
			commands,
			root,
			Sphere::new(0.024).into(),
			&skin_shadow,
			at(sx * 0.03, 1.985, face_z + 0.012).with_scale(Vec3::new(1.1, 1.2, 0.45))
		);
		part(
			commands,
			root,
			Sphere::new(0.019).into(),
			&void,
			at(sx * 0.03, 1.982, face_z + 0.006).with_scale(Vec3::new(1.0, 1.25, 0.4))
		);
		// Cheekbones jutting under them, hollows beneath.
		part(
			commands,
			root,
			Sphere::new(0.016).into(),
			&skin,
			at(sx * 0.05, 1.952, face_z + 0.02).with_scale(Vec3::new(1.2, 0.7, 0.8))
		);
		part(
			commands,
			root,
			Sphere::new(0.02).into(),
			&skin_shadow,
			at(sx * 0.052, 1.92, face_z + 0.03).with_scale(Vec3::new(0.7, 1.1, 0.4))
		);
		// Small flat ears, set low.
		part(
			commands,
			root,
			Sphere::new(0.02).into(),
			&skin,
			at(sx * 0.068, 1.95, -HF + 0.005).with_scale(Vec3::new(0.35, 1.0, 0.7))
		);
	}
	// A pinched little nose.
	part(
		commands,
		root,
		Capsule3d::new(0.008, 0.02).into(),
		&skin,
		at(0.0, 1.955, face_z - 0.006).with_rotation(Quat::from_rotation_x(0.3))
	);
	// The mouth: a thin slit stretched almost ear to ear, lips peeled back off a
	// row of small yellow teeth, the corners hooked up.
	let mouth_y = 1.895;
	part(
		commands,
		root,
		Capsule3d::new(0.008, 0.075).into(),
		&gum,
		at(0.0, mouth_y, face_z + 0.01)
			.with_rotation(Quat::from_rotation_z(FRAC_PI_2))
			.with_scale(Vec3::new(1.0, 1.0, 0.6))
	);
	for k in 0..9 {
		let x = -0.036 + k as f32 * 0.009;
		let curve = (x / 0.04).powi(2) * 0.006;
		part(
			commands,
			root,
			Cuboid::new(0.0065, 0.009, 0.004).into(),
			&tooth,
			at(x, mouth_y + 0.002 + curve, face_z + 0.004 + (x / 0.04).powi(2) * 0.01)
		);
	}
	for sx in [-1.0, 1.0] {
		part(
			commands,
			root,
			Capsule3d::new(0.004, 0.02).into(),
			&gum,
			at(sx * 0.052, mouth_y + 0.008, face_z + 0.026)
				.with_rotation(Quat::from_rotation_y(sx * 0.6) * Quat::from_rotation_z(sx * 1.0))
		);
	}
}

/// Cap, worn low: crown, band, bill, button, SECURITY on the front panel.
fn spawn_cap(
	commands: &mut Commands,
	part: Part,
	root: Entity,
	m: &GuardMats
) {
	let GuardMats {
		jacket_dark, text_m, ..
	} = m;
	// Cap, worn low: crown, band, bill, button, SECURITY on the front panel.
	part(
		commands,
		root,
		lathe(
			&[
				(2.0, 0.074, 0.092, HF - 0.004),
				(2.035, 0.076, 0.094, HF - 0.006),
				(2.07, 0.07, 0.087, HF - 0.008),
				(2.095, 0.054, 0.066, HF - 0.01),
				(2.11, 0.02, 0.025, HF - 0.01)
			],
			24
		),
		&jacket_dark,
		Transform::IDENTITY
	);
	part(
		commands,
		root,
		Cylinder::new(0.072, 0.006).into(),
		&jacket_dark,
		at(0.0, 2.006, -HF - 0.115)
			.with_scale(Vec3::new(1.0, 1.0, 0.72))
			.with_rotation(Quat::from_rotation_x(-0.18))
	);
	part(
		commands,
		root,
		Sphere::new(0.007).into(),
		&jacket_dark,
		at(0.0, 2.113, -HF + 0.01)
	);
	part(
		commands,
		root,
		Rectangle::new(0.095, 0.019).into(),
		&text_m,
		at(0.0, 2.05, -HF - 0.09).with_rotation(Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.25))
	);
}

fn spawn_limbs(
	commands: &mut Commands,
	part: Part,
	pelvis: Entity,
	spine: Entity,
	m: &GuardMats
) -> Entity {
	let GuardMats {
		jacket,
		jacket_dark,
		trousers,
		leather,
		skin,
		nail,
		silver,
		..
	} = m;
	let joint = |commands: &mut Commands, parent: Entity, at_: Vec3, kind: JointKind, phase: f32, rest: Quat, right: bool| {
		let e = commands
			.spawn((
				Joint {
					kind,
					phase,
					right,
					rest
				},
				Transform::from_translation(at_).with_rotation(rest),
				Visibility::default()
			))
			.id();
		commands.entity(parent).add_child(e);
		e
	};
	let mut torch_hand = None;
	for (sx, phase) in [(-1.0f32, 0.0f32), (1.0, PI)] {
		// Legs: long and thin, trousers bagging on them, heavy boots.
		let hip = joint(
			commands,
			pelvis,
			Vec3::new(sx * 0.075, super::gait::HIP, 0.0),
			JointKind::Hip,
			phase,
			Quat::IDENTITY,
			sx > 0.0
		);
		part(commands, hip, taper(0.068, 0.052, 0.5), &trousers, Transform::IDENTITY);
		let knee = joint(
			commands,
			hip,
			Vec3::new(0.0, -0.505, 0.0),
			JointKind::Knee,
			phase,
			Quat::IDENTITY,
			sx > 0.0
		);
		part(commands, knee, taper(0.054, 0.05, 0.45), &trousers, Transform::IDENTITY);
		let ankle = joint(
			commands,
			knee,
			Vec3::new(0.0, -super::gait::SHIN, 0.0),
			JointKind::Ankle,
			phase,
			Quat::IDENTITY,
			sx > 0.0
		);
		part(
			commands,
			ankle,
			Capsule3d::new(0.046, 0.15).into(),
			&leather,
			at(0.0, super::gait::SHIN - 0.5, -0.045)
				.with_rotation(Quat::from_rotation_x(FRAC_PI_2))
				.with_scale(Vec3::new(1.0, 1.0, 0.75))
		);
		part(
			commands,
			ankle,
			Cuboid::new(0.095, 0.024, 0.28).into(),
			&leather,
			at(0.0, super::gait::SHIN - 0.535, -0.045)
		);

		// Arms: much too long, hanging to the knees in loose sleeves.
		let held = sx > 0.0 && m.torch;
		let rest = if held {
			Quat::from_rotation_x(0.85) * Quat::from_rotation_z(0.12)
		} else {
			Quat::from_rotation_z(-sx * 0.05) * Quat::from_rotation_x(0.08)
		};
		let shoulder = joint(
			commands,
			spine,
			Vec3::new(sx * 0.17, 1.57, -0.045),
			if held { JointKind::Held } else { JointKind::Shoulder },
			phase + PI,
			rest,
			sx > 0.0
		);
		part(
			commands,
			shoulder,
			Sphere::new(0.056).into(),
			&jacket,
			Transform::IDENTITY
		);
		part(
			commands,
			shoulder,
			taper(0.054, 0.044, 0.37),
			&jacket,
			Transform::IDENTITY
		);
		let elbow_rest = if held {
			Quat::from_rotation_x(0.5)
		} else {
			Quat::from_rotation_x(0.12)
		};
		let elbow = joint(
			commands,
			shoulder,
			Vec3::new(0.0, -0.375, 0.0),
			if held { JointKind::Grip } else { JointKind::Elbow },
			phase + PI,
			elbow_rest,
			sx > 0.0
		);
		part(commands, elbow, taper(0.044, 0.036, 0.33), &jacket, Transform::IDENTITY);
		// Cuff, then the bare wrist: bony, the skin too tight.
		part(
			commands,
			elbow,
			lathe(&[(-0.345, 0.04, 0.04, 0.0), (-0.32, 0.041, 0.041, 0.0)], 16),
			&jacket_dark,
			Transform::IDENTITY
		);
		part(
			commands,
			elbow,
			Capsule3d::new(0.018, 0.04).into(),
			&skin,
			at(0.0, -0.37, 0.0)
		);
		if held {
			// The torch hand: the long fingers wrapped round the grip.
			part(
				commands,
				elbow,
				Cuboid::new(0.05, 0.07, 0.026).into(),
				&skin,
				at(0.0, -0.42, 0.0)
			);
			part(
				commands,
				elbow,
				Cylinder::new(0.02, 0.2).into(),
				&leather,
				at(0.0, -0.45, 0.0)
			);
			for f in 0..4 {
				let y = -0.4 - f as f32 * 0.018;
				part(commands, elbow, Torus::new(0.006, 0.024).into(), &skin, at(0.0, y, 0.0));
			}
			part(
				commands,
				elbow,
				Cylinder::new(0.031, 0.06).into(),
				&leather,
				at(0.0, -0.58, 0.0)
			);
			part(
				commands,
				elbow,
				Torus::new(0.004, 0.029).into(),
				&silver,
				at(0.0, -0.61, 0.0)
			);
			let hand = commands
				.spawn((
					Transform::from_xyz(0.0, -0.62, 0.0).looking_to(Vec3::NEG_Y, Vec3::Z),
					Visibility::default()
				))
				.id();
			commands.entity(elbow).add_child(hand);
			torch_hand = Some(hand);
		} else {
			// The free hand: a narrow palm and four long, jointed fingers ending in
			// dark, thick nails, curled a little as if about to grab.
			part(
				commands,
				elbow,
				Cuboid::new(0.048, 0.085, 0.022).into(),
				&skin,
				at(0.0, -0.43, 0.0)
			);
			for f in 0..4 {
				let x = -0.018 + f as f32 * 0.012;
				let len = [0.07, 0.085, 0.082, 0.065][f];
				let base = Vec3::new(x, -0.47, 0.0);
				let bend = 0.25 + f as f32 * 0.05;
				let r1 = Quat::from_rotation_x(-bend * 0.5);
				let mid = base + r1 * Vec3::new(0.0, -len, 0.0);
				let r2 = Quat::from_rotation_x(-bend * 1.3);
				let tip = mid + r2 * Vec3::new(0.0, -len * 0.85, 0.0);
				part(
					commands,
					elbow,
					Capsule3d::new(0.0055, len).into(),
					&skin,
					Transform::from_translation((base + mid) / 2.0).with_rotation(r1)
				);
				part(
					commands,
					elbow,
					Capsule3d::new(0.0048, len * 0.85).into(),
					&skin,
					Transform::from_translation((mid + tip) / 2.0).with_rotation(r2)
				);
				// Nail: a dark hooked point past the fingertip.
				let r3 = Quat::from_rotation_x(-bend * 2.0);
				let claw = tip + r3 * Vec3::new(0.0, -0.016, 0.0);
				part(
					commands,
					elbow,
					Cone {
						radius: 0.0055,
						height: 0.032
					}
					.into(),
					&nail,
					Transform::from_translation(claw).with_rotation(r3 * Quat::from_rotation_x(PI))
				);
			}
			// Thumb.
			let tb = Vec3::new(sx * 0.026, -0.44, -0.01);
			let rt = Quat::from_rotation_z(sx * 0.5) * Quat::from_rotation_x(-0.4);
			let tt = tb + rt * Vec3::new(0.0, -0.06, 0.0);
			part(
				commands,
				elbow,
				Capsule3d::new(0.006, 0.05).into(),
				&skin,
				Transform::from_translation((tb + tt) / 2.0).with_rotation(rt)
			);
			part(
				commands,
				elbow,
				Cone {
					radius: 0.0055,
					height: 0.028
				}
				.into(),
				&nail,
				Transform::from_translation(tt + rt * Vec3::new(0.0, -0.014, 0.0))
					.with_rotation(rt * Quat::from_rotation_x(PI))
			);
		}
	}
	torch_hand.unwrap_or(spine)
}
