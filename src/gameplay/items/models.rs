//! The models: the phone and firecracker in your hand, and thrown firecrackers.

use super::*;

pub(super) fn setup_models(
	mut commands: Commands,
	mut inv: ResMut<Inventory>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	vm: Query<Entity, With<VmCamera>>
) {
	if inv.models.is_some() {
		return;
	}
	let Ok(vm) = vm.single() else { return };
	let layer = RenderLayers::layer(VM_LAYER);
	let phone = spawn_phone(&mut commands, &mut meshes, &mut mats, vm, &layer);
	let cracker = spawn_cracker_model(&mut commands, &mut meshes, &mut mats, vm, &layer);
	inv.models = Some((phone, cracker));
}

/// Phone: a black glass slab in an aluminium frame, camera bump, the screen lit.
fn spawn_phone(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	vm: Entity,
	layer: &RenderLayers
) -> Entity {
	let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: Handle<StandardMaterial>, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m), t, layer.clone()))
			.id();
		commands.entity(parent).add_child(e);
	};
	let phone = commands
		.spawn((
			PhoneModel,
			Transform::from_xyz(0.1, -0.5, -0.3),
			Visibility::Hidden,
			layer.clone()
		))
		.id();
	commands.entity(vm).add_child(phone);
	let frame = mats.add(StandardMaterial {
		base_color: Color::srgb(0.6, 0.6, 0.62),
		metallic: 1.0,
		perceptual_roughness: 0.25,
		..default()
	});
	let glass = mats.add(StandardMaterial {
		base_color: Color::srgb(0.01, 0.01, 0.012),
		perceptual_roughness: 0.05,
		reflectance: 0.6,
		..default()
	});
	let screen = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		emissive: LinearRgba::rgb(0.6, 0.65, 0.7),
		..default()
	});
	part(
		commands,
		phone,
		Cuboid::new(0.074, 0.152, 0.0085).into(),
		frame.clone(),
		Transform::IDENTITY
	);
	part(
		commands,
		phone,
		Cuboid::new(0.07, 0.148, 0.002).into(),
		glass.clone(),
		Transform::from_xyz(0.0, 0.0, 0.0046)
	);
	part(
		commands,
		phone,
		Cuboid::new(0.064, 0.138, 0.001).into(),
		screen,
		Transform::from_xyz(0.0, 0.0, 0.0058)
	);
	part(
		commands,
		phone,
		Cuboid::new(0.03, 0.03, 0.003).into(),
		glass.clone(),
		Transform::from_xyz(-0.017, 0.054, -0.0055)
	);
	for (x, y) in [(-0.024, 0.062), (-0.01, 0.062), (-0.024, 0.047)] {
		part(
			commands,
			phone,
			Cylinder::new(0.0055, 0.004).into(),
			frame.clone(),
			Transform::from_xyz(x, y, -0.007).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
		);
	}
	phone
}

/// A homemade firecracker: red tubes taped together, a fuse, and a cheap
/// receiver with an antenna and a red LED.
fn spawn_cracker_model(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	vm: Entity,
	layer: &RenderLayers
) -> Entity {
	let cracker = commands
		.spawn((
			CrackerModel,
			Transform::from_xyz(0.14, -0.5, -0.3),
			Visibility::Hidden,
			layer.clone()
		))
		.id();
	commands.entity(vm).add_child(cracker);
	cracker_parts(commands, meshes, mats, cracker, Some(layer.clone()));
	cracker
}

pub(super) fn cracker_parts(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	parent: Entity,
	layer: Option<RenderLayers>
) {
	let red = mats.add(StandardMaterial {
		base_color: Color::srgb(0.6, 0.07, 0.05),
		perceptual_roughness: 0.6,
		..default()
	});
	let tape = mats.add(StandardMaterial {
		base_color: Color::srgb(0.45, 0.46, 0.47),
		perceptual_roughness: 0.35,
		metallic: 0.3,
		..default()
	});
	let black = mats.add(StandardMaterial {
		base_color: Color::srgb(0.03, 0.03, 0.03),
		perceptual_roughness: 0.5,
		..default()
	});
	let led = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		emissive: LinearRgba::rgb(30.0, 0.5, 0.2),
		..default()
	});
	let mut add = |commands: &mut Commands, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
		let mut e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t));
		if let Some(l) = &layer {
			e.insert(l.clone());
		}
		let e = e.id();
		commands.entity(parent).add_child(e);
	};
	let r = std::f32::consts::FRAC_PI_2;
	for (x, z) in [(-0.018, 0.0), (0.0, 0.0), (0.018, 0.0), (-0.009, 0.016), (0.009, 0.016)] {
		add(
			commands,
			Cylinder::new(0.0095, 0.1).into(),
			&red,
			Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_z(r))
		);
	}
	for x in [-0.03, 0.03] {
		add(
			commands,
			Cylinder::new(0.025, 0.012).into(),
			&tape,
			Transform::from_xyz(x, 0.0, 0.008)
				.with_rotation(Quat::from_rotation_z(r))
				.with_scale(Vec3::new(1.0, 1.0, 0.85))
		);
	}
	add(
		commands,
		Cuboid::new(0.034, 0.016, 0.024).into(),
		&black,
		Transform::from_xyz(0.0, 0.017, 0.006)
	);
	add(
		commands,
		Cylinder::new(0.0012, 0.06).into(),
		&black,
		Transform::from_xyz(0.012, 0.05, 0.006)
	);
	add(
		commands,
		Sphere::new(0.0025).into(),
		&led,
		Transform::from_xyz(-0.008, 0.026, 0.0)
	);
	add(
		commands,
		Cylinder::new(0.0012, 0.03).into(),
		&tape,
		Transform::from_xyz(-0.06, 0.004, 0.0).with_rotation(Quat::from_rotation_z(r + 0.4))
	);
}

pub(super) fn spawn_thrown(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	from: Vec3,
	vel: Vec3,
	echo: bool
) {
	let root = commands
		.spawn((
			Placed,
			Thrown { vel },
			Lifetime {
				left: THROW_FUSE,
				grow: 0.0,
				rise: 0.0
			},
			Transform::from_translation(from),
			Visibility::default()
		))
		.id();
	if echo {
		commands.entity(root).insert(Echo);
	}
	cracker_parts(commands, meshes, mats, root, None);
	// The fuse, fizzing.
	let spark = commands
		.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.6, 0.25),
				intensity: 6_000.0,
				range: 2.5,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_xyz(0.0, 0.08, 0.0)
		))
		.id();
	commands.entity(root).add_child(spark);
}
