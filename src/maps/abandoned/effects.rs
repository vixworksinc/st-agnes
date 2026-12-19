//! The moving parts of the abandoned map: dust motes, drips and ripples, floating
//! debris, the drifting fog volume and the scrolling water.

use bevy::{math::Affine2, light::DirectionalLightShadowMap, light::FogVolume, light::PointLightShadowMap, prelude::*};

use crate::{player::WorldCamera, textures::smoothstep, ui::settings::ShadowQuality, world::Aabb};

pub fn plugin(app: &mut App) {
	let tier = ShadowQuality::High;
	app.insert_resource(tier)
		.insert_resource(DirectionalLightShadowMap { size: tier.sun_map() })
		.insert_resource(PointLightShadowMap { size: tier.light_map() })
		.add_systems(Update, (dust, drips, ripples, floating, drift_fog, fog_indoors, scroll_water));
}

#[derive(Component)]
pub(super) struct Dust {
	pub(super) seed: f32,
	pub(super) size: f32
}

/// Interior volumes dust is allowed in.
#[derive(Resource)]
pub struct DustBounds(pub Vec<Aabb>);

#[derive(Component)]
pub(super) struct Drip {
	pub(super) top:    Vec3,
	pub(super) floor:  f32,
	pub(super) t:      f32,
	pub(super) period: f32,
	pub(super) ripple: Entity
}

#[derive(Component)]
pub(super) struct Ripple {
	pub(super) age: f32,
	pub(super) mat: Handle<StandardMaterial>
}

#[derive(Component)]
pub(super) struct Floating {
	pub(super) base:  Vec3,
	pub(super) rot:   Quat,
	pub(super) phase: f32
}

#[derive(Resource)]
pub(super) struct WaterMats(pub(super) Vec<(Handle<StandardMaterial>, f32)>);

/// Dust motes drift on slow air currents in a box around the player and are
/// wrapped to the far side when they leave it. They only show in the sun.
fn dust(
	time: Res<Time>,
	bounds: Option<Res<DustBounds>>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut q: Query<(&mut Transform, &Dust)>
) {
	let Some(bounds) = bounds else { return };
	let Ok(cam) = cam.single() else { return };
	let c = cam.translation();
	let t = time.elapsed_secs();
	let dt = time.delta_secs().min(0.05);
	const R: f32 = 4.0;
	q.par_iter_mut().for_each(|(mut tr, d)| {
		let s = d.seed;
		let drift = Vec3::new(
			(t * 0.21 + s * 17.0).sin() + 0.5 * (t * 0.53 + s * 5.0).sin(),
			(t * 0.17 + s * 11.0).sin() * 0.7 - 0.12,
			(t * 0.19 + s * 13.0).cos() + 0.5 * (t * 0.47 + s * 7.0).cos()
		) * 0.03;
		let mut p = tr.translation + drift * dt;
		for i in 0..3 {
			let rel = p[i] - c[i];
			if rel > R {
				p[i] -= 2.0 * R;
			} else if rel < -R {
				p[i] += 2.0 * R;
			}
		}
		tr.translation = p;
		let inside = bounds.0.iter().any(|b| b.contains(p));
		let edge = 1.0 - smoothstep(R * 0.7, R, (p - c).abs().max_element());
		tr.scale = Vec3::splat(if inside { (d.size * edge).max(1e-5) } else { 1e-5 });
	});
}

/// Drops swell at the leak, fall, and start a ripple where they land.
fn drips(
	time: Res<Time>,
	mut q: Query<(&mut Transform, &mut Drip)>,
	mut ripples: Query<&mut Ripple>
) {
	let dt = time.delta_secs().min(0.05);
	for (mut tr, mut d) in &mut q {
		let fall = (2.0 * (d.top.y - d.floor) / 9.81).sqrt();
		let hang = (d.period - fall).max(0.2);
		d.t += dt;
		if d.t >= hang + fall {
			d.t -= hang + fall;
			if let Ok(mut r) = ripples.get_mut(d.ripple) {
				r.age = 0.0;
			}
		}
		if d.t < hang {
			let s = 0.0045 * (d.t / hang).powf(0.7);
			tr.translation = d.top - Vec3::Y * s;
			tr.scale = Vec3::new(s, s * 1.2, s);
		} else {
			let tt = d.t - hang;
			tr.translation = d.top - Vec3::Y * (0.5 * 9.81 * tt * tt);
			tr.scale = Vec3::new(0.0035, 0.0035 + tt * 0.03, 0.0035);
		}
	}
}

fn ripples(
	time: Res<Time>,
	mut q: Query<(&mut Transform, &mut Ripple)>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let dt = time.delta_secs().min(0.05);
	for (mut tr, mut r) in &mut q {
		if r.age > 2.0 {
			continue;
		}
		r.age += dt;
		let f = (r.age / 1.4).min(1.0);
		tr.scale = Vec3::splat(0.01 + 0.3 * f.sqrt());
		if let Some(mut m) = mats.get_mut(&r.mat) {
			m.base_color = Color::srgba(0.85, 0.9, 0.95, 0.12 * (1.0 - f).powi(2));
		}
	}
}

fn floating(
	time: Res<Time>,
	mut q: Query<(&mut Transform, &Floating)>
) {
	let t = time.elapsed_secs();
	for (mut tr, f) in &mut q {
		let p = f.phase;
		tr.translation = f.base
			+ Vec3::new(
				(t * 0.07 + p).sin() * 0.05,
				(t * 0.9 + p).sin() * 0.004,
				(t * 0.05 + p * 2.0).cos() * 0.05
			);
		tr.rotation = Quat::from_rotation_y((t * 0.03 + p).sin() * 0.2)
			* f.rot
			* Quat::from_rotation_x((t * 0.7 + p).sin() * 0.02);
	}
}

fn drift_fog(
	time: Res<Time>,
	mut q: Query<&mut FogVolume>
) {
	let dt = time.delta_secs();
	for mut f in &mut q {
		f.density_texture_offset += Vec3::new(0.004, 0.0015, 0.0025) * dt;
	}
}

/// A fog volume's own density, kept while `fog_indoors` fades it.
#[derive(Component)]
struct FullDensity(f32);

/// The fog volumes are indoor air, and Bevy draws them through the outer walls when
/// the camera is outside (a big dark box over the front of the building). So they
/// only show while you are inside, fading in and out over a moment at the threshold.
fn fog_indoors(
	mut commands: Commands,
	time: Res<Time>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut q: Query<(Entity, &mut FogVolume, Option<&FullDensity>)>,
	mut level: Local<Option<f32>>
) {
	let Ok(cam) = cam.single() else { return };
	let want = if crate::gameplay::story::inside_building(cam.translation()) { 1.0 } else { 0.0 };
	let now = level.get_or_insert(want);
	*now = if want > *now {
		(*now + time.delta_secs() / 0.6).min(want)
	} else {
		(*now - time.delta_secs() / 0.6).max(want)
	};
	for (e, mut f, full) in &mut q {
		let full = match full {
			Some(d) => d.0,
			None => {
				commands.entity(e).insert(FullDensity(f.density_factor));
				f.density_factor
			}
		};
		let d = full * *now;
		if f.density_factor != d {
			f.density_factor = d;
		}
	}
}

fn scroll_water(
	time: Res<Time>,
	water: Option<Res<WaterMats>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let Some(water) = water else { return };
	let t = time.elapsed_secs();
	for (h, scale) in &water.0 {
		if let Some(mut m) = mats.get_mut(h) {
			m.uv_transform =
				Affine2::from_scale_angle_translation(Vec2::splat(*scale), 0.0, Vec2::new(t * 0.012, t * 0.007));
		}
	}
}
