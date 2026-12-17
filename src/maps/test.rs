//! The grey night-time test level: grid floor, crates, stairs, ramp, jump
//! platforms, pillars, lamp posts and a dark building for the flashlight.

use bevy::{
	image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
	math::Affine2,
	pbr::{CascadeShadowConfigBuilder, DistanceFog, FogFalloff},
	prelude::*,
	render::render_resource::TextureFormat
};

use crate::{
	interact::{Action, Interactable},
	player::{Player, WorldCamera},
	world::{Aabb, Builder, Colliders}
};

pub fn build(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut colliders: ResMut<Colliders>,
	mut player: ResMut<Player>,
	cam: Query<Entity, With<WorldCamera>>
) {
	player.set_spawn(Vec3::new(0.0, 0.0, 8.0), 0.0);
	atmosphere(&mut commands, &cam);
	let palette = palette(&mut images, &mut mats);

	let mut b = Builder {
		commands:  &mut commands,
		meshes:    &mut meshes,
		colliders: &mut colliders.0
	};

	ground(&mut b, &palette);
	crates(&mut b, &palette);
	stairs(&mut b, &palette);
	ramp(&mut b, &palette);
	pillars(&mut b, &palette);
	lamp_posts(&mut b, &palette);
	dark_building(&mut b, &palette);

	sky_light(&mut commands);
}

/// Night sky colour, ambient light and a distance fog on the camera.
fn atmosphere(
	commands: &mut Commands,
	cam: &Query<Entity, With<WorldCamera>>
) {
	commands.insert_resource(ClearColor(Color::srgb(0.02, 0.025, 0.04)));
	commands.insert_resource(AmbientLight {
		color: Color::srgb(0.55, 0.65, 1.0),
		brightness: 60.0,
		..default()
	});
	if let Ok(cam) = cam.single() {
		commands.entity(cam).insert(DistanceFog {
			color: Color::srgb(0.02, 0.025, 0.04),
			falloff: FogFalloff::Linear {
				start: 25.0,
				end:   80.0
			},
			..default()
		});
	}
}

/// The test level's materials.
struct Palette {
	floor:         Handle<StandardMaterial>,
	concrete:      Handle<StandardMaterial>,
	dark_concrete: Handle<StandardMaterial>,
	crate_mat:     Handle<StandardMaterial>,
	crate_dark:    Handle<StandardMaterial>,
	orange:        Handle<StandardMaterial>,
	blue:          Handle<StandardMaterial>,
	metal:         Handle<StandardMaterial>,
	wood:          Handle<StandardMaterial>,
	paper:         Handle<StandardMaterial>,
	lamp_glow:     Handle<StandardMaterial>
}

/// The grid floor, concrete, crates, metal and the lamp glow.
fn palette(
	images: &mut Assets<Image>,
	mats: &mut Assets<StandardMaterial>
) -> Palette {
	let grid = images.add(grid_texture());
	let floor = mats.add(StandardMaterial {
		base_color_texture: Some(grid.clone()),
		perceptual_roughness: 0.9,
		uv_transform: Affine2::from_scale(Vec2::splat(60.0)),
		..default()
	});
	let color = |r: f32, g: f32, b: f32, rough: f32| StandardMaterial {
		base_color: Color::srgb(r, g, b),
		perceptual_roughness: rough,
		..default()
	};
	let concrete = mats.add(color(0.42, 0.42, 0.44, 0.95));
	let dark_concrete = mats.add(color(0.25, 0.25, 0.27, 0.95));
	let crate_mat = mats.add(color(0.45, 0.3, 0.16, 0.85));
	let crate_dark = mats.add(color(0.3, 0.2, 0.11, 0.85));
	let orange = mats.add(color(0.85, 0.4, 0.1, 0.7));
	let blue = mats.add(color(0.15, 0.3, 0.6, 0.6));
	let metal = mats.add(StandardMaterial {
		base_color: Color::srgb(0.6, 0.6, 0.62),
		metallic: 1.0,
		perceptual_roughness: 0.25,
		..default()
	});
	let wood = mats.add(color(0.35, 0.24, 0.15, 0.7));
	let paper = mats.add(color(0.9, 0.88, 0.8, 0.9));
	let lamp_glow = mats.add(StandardMaterial {
		base_color: Color::srgb(1.0, 0.85, 0.6),
		emissive: LinearRgba::rgb(6.0, 4.5, 2.5),
		..default()
	});
	Palette {
		floor,
		concrete,
		dark_concrete,
		crate_mat,
		crate_dark,
		orange,
		blue,
		metal,
		wood,
		paper,
		lamp_glow
	}
}

/// Ground and the boundary walls.
fn ground(
	b: &mut Builder,
	palette: &Palette
) {
	let Palette {
		floor, dark_concrete, ..
	} = palette;
	b.solid(Vec3::new(-60.0, -1.0, -60.0), Vec3::new(60.0, 0.0, 60.0), &floor);
	for (min, max) in [
		(Vec3::new(-60.5, 0.0, -60.5), Vec3::new(60.5, 4.0, -60.0)),
		(Vec3::new(-60.5, 0.0, 60.0), Vec3::new(60.5, 4.0, 60.5)),
		(Vec3::new(-60.5, 0.0, -60.0), Vec3::new(-60.0, 4.0, 60.0)),
		(Vec3::new(60.0, 0.0, -60.0), Vec3::new(60.5, 4.0, 60.0))
	] {
		b.solid(min, max, &dark_concrete);
	}
}

/// Crates near spawn.
fn crates(
	b: &mut Builder,
	palette: &Palette
) {
	let Palette {
		crate_mat, crate_dark, ..
	} = palette;
	for (x, z, s, dark) in [
		(-5.0, 2.0, 1.0, false),
		(-6.1, 2.2, 1.0, true),
		(-5.5, 3.3, 1.2, false),
		(-7.5, 0.0, 1.5, true),
		(5.0, 5.0, 0.8, false),
		(5.9, 5.3, 0.6, true)
	] {
		let m = if dark { &crate_dark } else { &crate_mat };
		b.solid(
			Vec3::new(x - s / 2.0, 0.0, z - s / 2.0),
			Vec3::new(x + s / 2.0, s, z + s / 2.0),
			m
		);
	}
	b.solid(Vec3::new(-6.0, 1.0, 1.5), Vec3::new(-5.0, 2.0, 2.5), &crate_mat);
}

/// Stairs up to a platform, then a jump to a higher one.
fn stairs(
	b: &mut Builder,
	palette: &Palette
) {
	let Palette {
		concrete, orange, blue, ..
	} = palette;
	for i in 0..8 {
		let h = (i + 1) as f32 * 0.25;
		let x0 = 3.0 + i as f32 * 0.5;
		b.solid(Vec3::new(x0, 0.0, -6.0), Vec3::new(x0 + 0.5, h, -3.0), &concrete);
	}
	b.solid(Vec3::new(7.0, 0.0, -7.0), Vec3::new(11.0, 2.0, -2.0), &concrete);
	b.solid(Vec3::new(12.5, 0.0, -7.0), Vec3::new(15.5, 2.6, -4.0), &orange);
	b.solid(Vec3::new(16.5, 0.0, -7.0), Vec3::new(18.5, 3.4, -5.0), &blue);
}

/// The ramp.
fn ramp(
	b: &mut Builder,
	palette: &Palette
) {
	let Palette { concrete, orange, .. } = palette;
	let (rx0, rx1, z_start, z_end, rise) = (-12.0_f32, -9.0_f32, -2.0_f32, -10.0_f32, 2.0_f32);
	let run = z_start - z_end;
	let angle = (rise / run).atan();
	let len = (run * run + rise * rise).sqrt();
	b.deco(
		Cuboid::new(rx1 - rx0, 0.2, len).into(),
		&orange,
		Transform::from_xyz((rx0 + rx1) / 2.0, rise / 2.0 - 0.1, (z_start + z_end) / 2.0)
			.with_rotation(Quat::from_rotation_x(angle))
	);
	b.slope_z(rx0, rx1, z_start, z_end, 0.0, rise);
	b.solid(Vec3::new(rx0, 0.0, -13.0), Vec3::new(rx1, rise, z_end), &concrete);
}

/// Pillars and shiny props.
fn pillars(
	b: &mut Builder,
	palette: &Palette
) {
	let Palette { concrete, metal, .. } = palette;
	for i in 0..6 {
		let x = -10.0 + i as f32 * 4.0;
		b.solid(
			Vec3::new(x - 0.4, 0.0, -16.4),
			Vec3::new(x + 0.4, 5.0, -15.6),
			&concrete
		);
	}
	for (x, z, r) in [(2.0, -10.0, 0.6), (-2.5, -11.0, 0.4)] {
		b.colliders
			.push(Aabb::from_center_size(Vec3::new(x, r, z), Vec3::splat(r * 1.6)));
		b.deco(Sphere::new(r).mesh().uv(32, 18), &metal, Transform::from_xyz(x, r, z));
	}
}

/// Lamp posts.
fn lamp_posts(
	b: &mut Builder,
	palette: &Palette
) {
	let Palette {
		dark_concrete,
		lamp_glow,
		..
	} = palette;
	for (x, z) in [(-3.0, 5.0), (6.0, -12.0), (-14.0, -20.0)] {
		b.solid(
			Vec3::new(x - 0.08, 0.0, z - 0.08),
			Vec3::new(x + 0.08, 4.0, z + 0.08),
			&dark_concrete
		);
		b.deco(
			Cuboid::new(0.35, 0.15, 0.35).into(),
			&lamp_glow,
			Transform::from_xyz(x, 4.05, z)
		);
		b.commands.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.75, 0.45),
				intensity: 250_000.0,
				range: 14.0,
				shadows_enabled: false,
				..default()
			},
			Transform::from_xyz(x, 3.8, z)
		));
	}
}

/// The dark building, with a light switch and a note, for the flashlight.
fn dark_building(
	b: &mut Builder,
	palette: &Palette
) {
	let Palette {
		concrete,
		dark_concrete,
		crate_dark,
		wood,
		paper,
		..
	} = palette;
	let (x0, x1, z0, z1, h, t) = (-7.0, 7.0, -36.0, -24.0, 4.0, 0.3);
	let (door_half, door_h) = (1.0, 2.6);
	b.solid(Vec3::new(x0 - t, 0.0, z1), Vec3::new(-door_half, h, z1 + t), &concrete);
	b.solid(Vec3::new(door_half, 0.0, z1), Vec3::new(x1 + t, h, z1 + t), &concrete);
	b.solid(
		Vec3::new(-door_half, door_h, z1),
		Vec3::new(door_half, h, z1 + t),
		&concrete
	);
	b.solid(Vec3::new(x0 - t, 0.0, z0 - t), Vec3::new(x1 + t, h, z0), &concrete);
	b.solid(Vec3::new(x0 - t, 0.0, z0), Vec3::new(x0, h, z1), &concrete);
	b.solid(Vec3::new(x1, 0.0, z0), Vec3::new(x1 + t, h, z1), &concrete);
	b.solid(
		Vec3::new(x0 - t, h, z0 - t),
		Vec3::new(x1 + t, h + t, z1 + t),
		&dark_concrete
	);
	b.solid(Vec3::new(x0, 0.0, -30.15), Vec3::new(2.0, h, -29.85), &concrete);

	for (x, z, s) in [
		(-5.5, -26.0, 1.0),
		(-5.8, -27.2, 0.8),
		(5.5, -34.5, 1.2),
		(-5.0, -34.5, 1.4)
	] {
		b.solid(
			Vec3::new(x - s / 2.0, 0.0, z - s / 2.0),
			Vec3::new(x + s / 2.0, s, z + s / 2.0),
			&crate_dark
		);
	}
	b.solid(Vec3::new(3.0, 0.0, -33.0), Vec3::new(5.0, 0.8, -32.0), &wood);

	b.deco(
		Cuboid::new(0.6, 0.06, 0.6).into(),
		&dark_concrete,
		Transform::from_xyz(0.0, h - 0.03, -27.0)
	);
	let room_light = b
		.commands
		.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.9, 0.75),
				intensity: 400_000.0,
				range: 14.0,
				shadows_enabled: true,
				..default()
			},
			Transform::from_xyz(0.0, h - 0.3, -27.0),
			Visibility::Hidden
		))
		.id();

	let switch_pos = Vec3::new(1.6, 1.3, z1 - 0.02);
	let plate = b.deco(
		Cuboid::new(0.12, 0.18, 0.04).into(),
		&paper,
		Transform::from_translation(switch_pos)
	);
	b.commands.entity(plate).insert(Interactable {
		prompt: "Flip switch".into(),
		bounds: Aabb::from_center_size(switch_pos, Vec3::new(0.2, 0.26, 0.12)),
		action: Action::ToggleLight(room_light)
	});

	let note_pos = Vec3::new(4.0, 0.805, -32.5);
	let note = b.deco(
		Cuboid::new(0.22, 0.01, 0.3).into(),
		&paper,
		Transform::from_translation(note_pos).with_rotation(Quat::from_rotation_y(0.3))
	);
	b.commands.entity(note).insert(Interactable {
		prompt: "Read note".into(),
		bounds: Aabb::from_center_size(note_pos, Vec3::new(0.32, 0.06, 0.36)),
		action: Action::Message("\"If you're reading this, the sandbox works.\nThe story starts here.\"".into())
	});
}

/// The moonlight.
fn sky_light(commands: &mut Commands) {
	commands.spawn((
		DirectionalLight {
			color: Color::srgb(0.6, 0.7, 1.0),
			illuminance: 350.0,
			shadows_enabled: true,
			..default()
		},
		Transform::from_xyz(-30.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
		crate::body::shadow_layers(),
		CascadeShadowConfigBuilder {
			maximum_distance: 80.0,
			..default()
		}
		.build()
	));
}

/// A 2x2 grey checker with darker lines: tiles to 1 m cells on the floor.
fn grid_texture() -> Image {
	const N: usize = 256;
	let mut data = Vec::with_capacity(N * N * 4);
	for y in 0..N {
		for x in 0..N {
			let cell = (x / (N / 2) + y / (N / 2)) % 2;
			let mut v: u8 = if cell == 0 { 92 } else { 80 };
			let line = |p: usize| p % (N / 2) < 2 || p % (N / 2) >= N / 2 - 2;
			if line(x) || line(y) {
				v = 50;
			}
			data.extend_from_slice(&[v, v, (v as f32 * 1.04) as u8, 255]);
		}
	}
	let mut img = crate::textures::with_mips(N, N, 4, data, TextureFormat::Rgba8UnormSrgb);
	img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
		address_mode_u: ImageAddressMode::Repeat,
		address_mode_v: ImageAddressMode::Repeat,
		anisotropy_clamp: 16,
		..ImageSamplerDescriptor::linear()
	});
	img
}
