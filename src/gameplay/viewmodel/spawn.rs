//! Spawning the flashlight: the beam, the hand camera, its lighting and the torch model.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{math::Affine2, light::NotShadowCaster, prelude::*, camera::PerspectiveProjection, camera::visibility::RenderLayers};

use super::{
	logic::knurl_normal_map, Flashlight, FlashlightState, ViewmodelRoot, VmCamera, BEAM_LUMENS, LENS_ON, REST_POS,
	VM_LAYER
};
use crate::{
	player::{WorldCamera, FOV_DEGREES},
	world::MapChoice
};

type Part = (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform);

/// The materials the torch model is made of.
struct TorchMaterials {
	grip:      Handle<StandardMaterial>,
	body:      Handle<StandardMaterial>,
	machined:  Handle<StandardMaterial>,
	chrome:    Handle<StandardMaterial>,
	reflector: Handle<StandardMaterial>,
	glass:     Handle<StandardMaterial>,
	rubber:    Handle<StandardMaterial>,
	lens:      Handle<StandardMaterial>
}

pub(super) fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	world_cam: Query<Entity, With<WorldCamera>>,
	map: Res<MapChoice>
) {
	// Daylight map: start with the torch off.
	let start_on = *map == MapChoice::Test || std::env::args().any(|a| a == "--torch");
	let world_cam = world_cam.single().expect("world camera");
	let layer = RenderLayers::layer(VM_LAYER);

	spawn_beam(&mut commands, world_cam, start_on);
	let vm_cam = spawn_hand_camera(&mut commands, world_cam, &layer);
	light_hand_camera(&mut commands, &mut images, vm_cam, &layer, start_on);
	let m = torch_materials(&mut images, &mut mats, start_on);
	spawn_model(&mut commands, &mut meshes, &m, vm_cam, &layer);

	commands.insert_resource(FlashlightState {
		on:     start_on,
		lens:   m.lens,
		click:  0.0,
		sway:   Vec2::ZERO,
		sprint: 0.0,
		land:   0.0
	});
}

/// The flashlight beam (lights the world), plus the bounce light it carries.
fn spawn_beam(
	commands: &mut Commands,
	world_cam: Entity,
	start_on: bool
) {
	// ---- the flashlight beam (lights the world) ----------------------------
	let beam = commands
		.spawn((
			Flashlight,
			if start_on {
				Visibility::Inherited
			} else {
				Visibility::Hidden
			},
			SpotLight {
				color: Color::srgb(1.0, 0.95, 0.85),
				intensity: BEAM_LUMENS,
				range: 28.0,
				radius: 0.025,
				shadow_maps_enabled: true,
				soft_shadows_enabled: true,
				// Tight biases: the defaults are sized for 1024 maps and eat the stair edges.
				shadow_depth_bias: 0.04,
				shadow_normal_bias: 0.9,
				inner_angle: 0.08,
				outer_angle: 0.62,
				..default()
			},
			// A little right of and below the eye, aimed at the crosshair.
			// At the lens, just ahead of the torch, so it never lights the torch itself.
			Transform::from_xyz(0.14, -0.15, -0.5).looking_at(Vec3::new(0.0, 0.0, -25.0), Vec3::Y)
		))
		.id();
	commands.entity(world_cam).add_child(beam);
	// Bounce: what the beam lights up lights the room a little around it.
	let bounce = commands
		.spawn((
			PointLight {
				intensity: 7_000.0,
				range: 7.0,
				color: Color::srgb(1.0, 0.92, 0.82),
				shadow_maps_enabled: true,
				..default()
			},
			Transform::from_xyz(0.0, 0.0, -1.6)
		))
		.id();
	commands.entity(beam).add_child(bounce);
}

/// The camera the held items are drawn with.
fn spawn_hand_camera(
	commands: &mut Commands,
	world_cam: Entity,
	layer: &RenderLayers
) -> Entity {
	// ---- the hand camera --------------------------------------------------
	let vm_cam = commands
		.spawn((
			Camera3d::default(),
			Camera {
				order: 1,
				clear_color: ClearColorConfig::None,
				..default()
			},
			bevy::camera::Hdr,
			Projection::from(PerspectiveProjection {
				fov: FOV_DEGREES.to_radians(),
				near: 0.01,
				far: 5.0,
				..default()
			}),
			Transform::IDENTITY,
			layer.clone(),
			IsDefaultUiCamera,
			// The tape look goes on here, over everything (see `film::film_bundle`).
			crate::film::FilmUniform::default(),
			VmCamera
		))
		.id();
	commands.entity(world_cam).add_child(vm_cam);
	vm_cam
}

/// Lighting for the torch model.
fn light_hand_camera(
	commands: &mut Commands,
	images: &mut Assets<Image>,
	vm_cam: Entity,
	layer: &RenderLayers,
	start_on: bool
) {
	// A reflection environment (warm walls, bright window panes) so the chrome,
	// the machined edges and the lens glass have something real to reflect.
	let (diffuse, specular) = crate::envmap::interior();
	// Dim: it's a dark building, and the torch should only catch a little light.
	let env_strength = if start_on {
		crate::render::darkness::HAND_ENV_ON
	} else {
		crate::render::darkness::HAND_ENV_OFF
	};
	commands.entity(vm_cam).insert((
		Msaa::Off,
		// The deferred renderer (main.rs) needs these to draw the hand at all.
		bevy::core_pipeline::prepass::DepthPrepass,
		bevy::core_pipeline::prepass::DeferredPrepass,
		EnvironmentMapLight {
			diffuse_map: images.add(diffuse),
			specular_map: images.add(specular),
			intensity: env_strength,
			..default()
		}
	));
	// Spill from the beam bouncing back off whatever it hits (warm, from ahead and
	// below), and a faint cool moonlight rim from above.
	for (pos, color, intensity, spill) in [
		(Vec3::new(0.15, -0.35, -0.9), Color::srgb(1.0, 0.88, 0.72), 140.0, true),
		(Vec3::new(-0.3, 0.4, -0.2), Color::srgb(0.6, 0.68, 0.9), 1.0, false)
	] {
		let l = commands
			.spawn((
				PointLight {
					intensity,
					range: 2.0,
					color,
					..default()
				},
				Transform::from_translation(pos),
				if spill && !start_on {
					Visibility::Hidden
				} else {
					Visibility::Inherited
				},
				layer.clone()
			))
			.id();
		if spill {
			commands.entity(l).insert(super::HandSpill);
		}
		commands.entity(vm_cam).add_child(l);
	}
}

fn torch_materials(
	images: &mut Assets<Image>,
	mats: &mut Assets<StandardMaterial>,
	start_on: bool
) -> TorchMaterials {
	// Hard-anodised black aluminium with diamond knurling on the grip.
	let knurl = images.add(knurl_normal_map());
	let anodised = |knurled: bool, mats: &mut Assets<StandardMaterial>| {
		mats.add(StandardMaterial {
			base_color: Color::srgb(0.035, 0.035, 0.04),
			metallic: 0.75,
			perceptual_roughness: if knurled { 0.42 } else { 0.3 },
			clearcoat: 0.5,
			clearcoat_perceptual_roughness: 0.25,
			normal_map_texture: knurled.then(|| knurl.clone()),
			uv_transform: Affine2::from_scale(Vec2::new(6.0, 7.0)),
			..default()
		})
	};
	let grip = anodised(true, mats);
	let body = anodised(false, mats);
	// Bare machined aluminium where the anodising was cut through (fins, ring edges).
	let machined = mats.add(StandardMaterial {
		base_color: Color::srgb(0.86, 0.86, 0.88),
		metallic: 1.0,
		perceptual_roughness: 0.16,
		..default()
	});
	// Polished stainless bezel and pocket clip.
	let chrome = mats.add(StandardMaterial {
		base_color: Color::srgb(0.93, 0.93, 0.95),
		metallic: 1.0,
		perceptual_roughness: 0.05,
		..default()
	});
	// Mirror reflector cup behind the lens (seen from inside, so both faces drawn).
	let reflector = mats.add(StandardMaterial {
		base_color: Color::srgb(0.97, 0.97, 0.98),
		metallic: 1.0,
		perceptual_roughness: 0.03,
		double_sided: true,
		cull_mode: None,
		..default()
	});
	// Glass: almost no base colour, but full mirror-like specular on top.
	let glass = mats.add(StandardMaterial {
		base_color: Color::srgba(0.9, 0.95, 1.0, 0.06),
		alpha_mode: AlphaMode::Premultiplied,
		perceptual_roughness: 0.02,
		reflectance: 0.6,
		..default()
	});
	let rubber = mats.add(StandardMaterial {
		base_color: Color::srgb(0.03, 0.03, 0.03),
		perceptual_roughness: 0.85,
		..default()
	});
	// The LED die: yellow phosphor, lit when the torch is on.
	let lens = mats.add(StandardMaterial {
		base_color: Color::srgb(0.95, 0.85, 0.35),
		emissive: if start_on { LENS_ON } else { LinearRgba::BLACK },
		perceptual_roughness: 0.4,
		..default()
	});
	TorchMaterials {
		grip,
		body,
		machined,
		chrome,
		reflector,
		glass,
		rubber,
		lens
	}
}

fn ring(
	r: f32,
	len: f32
) -> Mesh {
	Cylinder::new(r, len).mesh().resolution(64).into()
}

fn tube(
	r: f32,
	len: f32
) -> Mesh {
	let mut m: Mesh = Cylinder::new(r, len).mesh().resolution(64).into();
	m.generate_tangents().ok();
	m
}

/// The torch itself: local space runs along Z with the lens at -Z, about 19 cm long.
fn spawn_model(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	m: &TorchMaterials,
	vm_cam: Entity,
	layer: &RenderLayers
) {
	let TorchMaterials {
		grip,
		body,
		machined,
		chrome,
		reflector,
		glass,
		rubber,
		lens
	} = m;
	let root = commands
		.spawn((
			ViewmodelRoot,
			Transform::from_translation(REST_POS),
			Visibility::default()
		))
		.id();
	// On its own camera so the world camera's depth of field, motion blur and TAA
	// don't smear it; lit dimly (below) so it still sits in the dark.
	commands.entity(vm_cam).add_child(root);

	let along_z = Quat::from_rotation_x(FRAC_PI_2);
	let facing_fwd = Quat::from_rotation_x(-FRAC_PI_2);
	let mut parts: Vec<Part> = Vec::new();
	let mut part = |mesh: Mesh, mat: &Handle<StandardMaterial>, t: Transform| {
		parts.push((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), t));
	};
	tail_parts(&mut part, body, chrome, machined, rubber, along_z);
	body_tube_parts(&mut part, grip, body, chrome, machined, along_z);
	head_parts(&mut part, body, chrome, machined, along_z, facing_fwd);
	interior_parts(&mut part, reflector, lens, glass, along_z, facing_fwd);

	for (mesh, mat, t) in parts {
		let e = commands.spawn((mesh, mat, t, layer.clone(), NotShadowCaster)).id();
		commands.entity(root).add_child(e);
	}
}

type AddPart<'a> = &'a mut dyn FnMut(Mesh, &Handle<StandardMaterial>, Transform);

type H = Handle<StandardMaterial>;

/// Tail: rubber switch boot, crenellated tail cap, lanyard ring.
fn tail_parts(
	part: AddPart,
	body: &H,
	chrome: &H,
	machined: &H,
	rubber: &H,
	along_z: Quat
) {
	part(
		Sphere::new(0.011).mesh().uv(32, 16).into(),
		&rubber,
		Transform::from_xyz(0.0, 0.0, 0.1).with_scale(Vec3::new(1.0, 1.0, 0.45))
	);
	part(
		ring(0.0215, 0.022),
		&body,
		Transform::from_xyz(0.0, 0.0, 0.089).with_rotation(along_z)
	);
	for i in 0..4 {
		let a = i as f32 * FRAC_PI_2 + 0.4;
		part(
			Cuboid::new(0.008, 0.006, 0.006).into(),
			&body,
			Transform::from_xyz(a.cos() * 0.0185, a.sin() * 0.0185, 0.101)
				.with_rotation(Quat::from_rotation_z(a + FRAC_PI_2))
		);
	}
	part(
		Torus::new(0.0035, 0.0055).mesh().into(),
		&chrome,
		Transform::from_xyz(0.0, -0.021, 0.094).with_rotation(Quat::from_rotation_z(FRAC_PI_2))
	);
	part(
		ring(0.0205, 0.0025),
		&machined,
		Transform::from_xyz(0.0, 0.0, 0.0775).with_rotation(along_z)
	);
}

/// Knurled body tube with machined grip rings, and the stainless pocket clip.
fn body_tube_parts(
	part: AddPart,
	grip: &H,
	body: &H,
	chrome: &H,
	machined: &H,
	along_z: Quat
) {
	part(
		tube(0.0195, 0.13),
		&grip,
		Transform::from_xyz(0.0, 0.0, 0.01).with_rotation(along_z)
	);
	for z in [-0.052, 0.072] {
		part(
			ring(0.0203, 0.003),
			&body,
			Transform::from_xyz(0.0, 0.0, z).with_rotation(along_z)
		);
		part(
			ring(0.0206, 0.0008),
			&machined,
			Transform::from_xyz(0.0, 0.0, z + 0.0019).with_rotation(along_z)
		);
	}

	// Stainless pocket clip along the top, bent over at the tail.
	part(
		Cuboid::new(0.006, 0.0012, 0.07).into(),
		&chrome,
		Transform::from_xyz(0.0, 0.0225, 0.045).with_rotation(Quat::from_rotation_x(-0.035))
	);
	part(
		Cuboid::new(0.006, 0.004, 0.0012).into(),
		&chrome,
		Transform::from_xyz(0.0, 0.0215, 0.0805)
	);
	part(
		Sphere::new(0.0032).mesh().uv(16, 8).into(),
		&chrome,
		Transform::from_xyz(0.0, 0.0215, 0.0105).with_scale(Vec3::new(1.0, 0.6, 1.4))
	);
}

/// Head: flared neck, cooling fins cut through the anodising, then the bezel.
fn head_parts(
	part: AddPart,
	body: &H,
	chrome: &H,
	machined: &H,
	along_z: Quat,
	facing_fwd: Quat
) {
	part(
		ConicalFrustum {
			radius_top:    0.0285,
			radius_bottom: 0.0195,
			height:        0.03
		}
		.mesh()
		.resolution(64)
		.into(),
		&body,
		Transform::from_xyz(0.0, 0.0, -0.07).with_rotation(facing_fwd)
	);
	part(
		ring(0.0285, 0.032),
		&body,
		Transform::from_xyz(0.0, 0.0, -0.101).with_rotation(along_z)
	);
	for i in 0..6 {
		let z = -0.09 - i as f32 * 0.0042;
		part(
			ring(0.0305, 0.0016),
			&machined,
			Transform::from_xyz(0.0, 0.0, z).with_rotation(along_z)
		);
	}
	part(
		ring(0.0312, 0.008),
		&chrome,
		Transform::from_xyz(0.0, 0.0, -0.1205).with_rotation(along_z)
	);
	// Crenellated strike bezel.
	for i in 0..6 {
		let a = i as f32 * PI / 3.0;
		part(
			Cuboid::new(0.011, 0.004, 0.004).into(),
			&chrome,
			Transform::from_xyz(a.cos() * 0.0292, a.sin() * 0.0292, -0.1265)
				.with_rotation(Quat::from_rotation_z(a + FRAC_PI_2))
		);
	}
}

/// Inside the head: mirror reflector cup, the LED, and the glass in front.
fn interior_parts(
	part: AddPart,
	reflector: &H,
	lens: &H,
	glass: &H,
	along_z: Quat,
	facing_fwd: Quat
) {
	part(
		ConicalFrustum {
			radius_top:    0.026,
			radius_bottom: 0.0045,
			height:        0.02
		}
		.mesh()
		.resolution(64)
		.into(),
		&reflector,
		Transform::from_xyz(0.0, 0.0, -0.112).with_rotation(facing_fwd)
	);
	part(
		Cuboid::new(0.0045, 0.0045, 0.0012).into(),
		&lens,
		Transform::from_xyz(0.0, 0.0, -0.1025)
	);
	part(
		Cylinder::new(0.0268, 0.0015).mesh().resolution(64).into(),
		&glass,
		Transform::from_xyz(0.0, 0.0, -0.1235).with_rotation(along_z)
	);
}
