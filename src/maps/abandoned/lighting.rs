//! Light and air: moonlight, bounce lights, the fog volume and the dust motes.

use bevy::{light::CascadeShadowConfigBuilder, light::FogVolume, light::NotShadowCaster, light::VolumetricLight, prelude::*};

use super::{
	effects::{Dust, DustBounds},
	logic::{WindowStyle, DROP, FLOOD_WATER, H, HEAD, HOLE_MAX, HOLE_MIN, SILL, SUN_SOFTNESS, WINDOWS, X0, X1, Z0, Z1}
};
use crate::{
	textures::{self as tex, Rng},
	world::{Aabb, Builder}
};

/// The way the moonlight travels.
fn sun_dir() -> Vec3 {
	-crate::sky::sun_towards()
}

/// Moonlight.
pub(super) fn moon(b: &mut Builder) {
	let sun = sun_dir();

	// ========================================================================
	// Light
	// ========================================================================
	b.commands.spawn((
		DirectionalLight {
			// Moonlight: cool and dim, still with crisp shadows.
			color: crate::render::darkness::MOON_COLOR,
			illuminance: crate::render::darkness::MOON_LUX,
			shadow_maps_enabled: true,
			shadow_depth_bias: 0.02,
			shadow_normal_bias: 1.0,
			// Contact-hardening shadows: sharp where things touch, softer further away.
			soft_shadow_size: Some(SUN_SOFTNESS),
			..default()
		},
		VolumetricLight,
		// Layer 2 is the player's own body: it casts sun shadows but the camera never draws it.
		crate::body::shadow_layers(),
		Transform::IDENTITY.looking_to(sun, Vec3::Y),
		CascadeShadowConfigBuilder {
			num_cascades:            4,
			minimum_distance:        0.1,
			first_cascade_far_bound: 6.0,
			maximum_distance:        90.0,
			overlap_proportion:      0.25
		}
		.build()
	));
}

/// Moonlight and the fake bounce lights.
pub(super) fn light(mut b: &mut Builder) {
	let windows = WINDOWS;
	let sill = SILL;
	let head = HEAD;
	let sun = sun_dir();
	moon(b);
	// Fake bounce: warm light just above each sunlit patch, cool skylight inside each opening.
	let bounce = |b: &mut Builder, p: Vec3, color: Color, intensity: f32, range: f32| {
		// Night: moonlight bounce is a whisper of what sunlight was, and blue.
		let _ = color;
		b.commands.spawn((
			PointLight {
				color: Color::srgb(0.62, 0.72, 1.0),
				intensity: intensity * crate::render::darkness::WINDOW_BOUNCE,
				range,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_translation(p)
		));
	};
	for (cx, style) in windows {
		let open_mid = Vec3::new(cx, (sill + head) / 2.0, Z1);
		let t = open_mid.y / -sun.y;
		let land = open_mid + sun * t;
		let strength = if style == WindowStyle::Boarded { 0.5 } else { 1.0 };
		bounce(
			&mut b,
			land + Vec3::Y * 1.6,
			Color::srgb(1.0, 0.66, 0.4),
			90_000.0 * strength,
			9.0
		);
		bounce(
			&mut b,
			open_mid + Vec3::new(0.0, 0.2, -0.8),
			Color::srgb(0.7, 0.8, 1.0),
			25_000.0,
			7.0
		);
	}
	let hole_mid = Vec3::new((HOLE_MIN.x + HOLE_MAX.x) / 2.0, H, (HOLE_MIN.y + HOLE_MAX.y) / 2.0);
	let land = hole_mid + sun * (H / -sun.y);
	bounce(
		&mut b,
		land + Vec3::Y * 1.8,
		Color::srgb(1.0, 0.66, 0.4),
		110_000.0,
		10.0
	);
	bounce(
		&mut b,
		Vec3::new(9.5, 0.6, -4.5),
		Color::srgb(1.0, 0.7, 0.45),
		35_000.0,
		7.0
	);
	bounce(
		&mut b,
		hole_mid - Vec3::Y * 0.8,
		Color::srgb(0.7, 0.8, 1.0),
		40_000.0,
		9.0
	);
	bounce(
		&mut b,
		Vec3::new(-11.0, 1.4, 2.0),
		Color::srgb(0.7, 0.8, 1.0),
		20_000.0,
		6.0
	);
	bounce(
		&mut b,
		Vec3::new(0.0, 1.6, -7.2),
		Color::srgb(0.7, 0.8, 1.0),
		25_000.0,
		7.0
	);
}

/// Air: patchy dust fog for the shafts, and dust motes.
pub(super) fn air(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	ext: &crate::maps::extension::Ext
) {
	// ========================================================================
	// Air: patchy dust fog for the shafts, and dust motes
	// ========================================================================
	let density = images.add(tex::fog_density(48, 909));
	if std::env::var("NOFOG").is_err() {
		b.commands.spawn((
			FogVolume {
				density_factor: 0.12,
				density_texture: Some(density),
				scattering: 0.6,
				absorption: 0.04,
				scattering_asymmetry: 0.45,
				light_tint: Color::srgb(0.7, 0.8, 1.0),
				light_intensity: 1.0,
				..default()
			},
			Transform::from_xyz(
				(crate::maps::extension::WX0 + X1) / 2.0,
				crate::maps::extension::LEVEL * crate::maps::extension::FLOORS as f32 / 2.0,
				0.0
			)
			.with_scale(Vec3::new(
				X1 - crate::maps::extension::WX0,
				crate::maps::extension::LEVEL * crate::maps::extension::FLOORS as f32,
				Z1 - Z0
			))
		));
	}
	let mote_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.32, 0.29, 0.25),
		alpha_mode: AlphaMode::Add,
		perceptual_roughness: 1.0,
		reflectance: 0.0,
		diffuse_transmission: 0.7,
		..default()
	});
	let mote_mesh = b.meshes.add(Sphere::new(1.0).mesh().ico(0).unwrap());
	let spawn = Vec3::new(0.0, 1.6, -6.6);
	for _ in 0..6000 {
		let p = spawn + Vec3::new(rng.range(-4.0, 4.0), rng.range(-4.0, 4.0), rng.range(-4.0, 4.0));
		let size = 0.0012 + 0.003 * rng.f().powi(3);
		b.commands.spawn((
			Mesh3d(mote_mesh.clone()),
			MeshMaterial3d(mote_m.clone()),
			Transform::from_translation(p).with_scale(Vec3::splat(size)),
			Dust {
				seed: rng.f() * 100.0,
				size
			},
			NotShadowCaster
		));
	}
	let mut dust_bounds = vec![Aabb::new(Vec3::new(X0, FLOOD_WATER, Z0), Vec3::new(X1, DROP + 0.8, Z1))];
	dust_bounds.extend(ext.dust.iter().copied());
	b.commands.insert_resource(DustBounds(dust_bounds));
}
