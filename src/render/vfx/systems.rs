use bevy::{
	pbr::{FogVolume, NotShadowCaster, VolumetricFog, VolumetricLight},
	prelude::*
};

use super::{
	params::{self, Kind},
	VfxQuality
};
use crate::{
	hazards::Flicker,
	maps::abandoned::DustBounds,
	player::{Player, WorldCamera},
	textures::Rng,
	viewmodel::{Flashlight, FlashlightState}
};

/// The dim volumetric twin of the flashlight: it alone scatters in the haze.
#[derive(Component)]
pub(super) struct BeamShaft;

/// One pooled particle. Inactive ones are scaled to nothing, never despawned.
#[derive(Component)]
pub(super) struct Mote {
	kind:  Kind,
	index: usize,
	vel:   Vec3,
	life:  f32,
	max:   f32,
	size:  f32,
	seed:  u64
}

/// Live counts per kind for where the player is now.
#[derive(Resource, Default)]
pub(super) struct Active {
	fleck:   usize,
	rain:    usize,
	firefly: usize,
	indoors: bool
}

/// The nearest working strip light's state, for effects to key off.
#[derive(Resource, Default)]
pub struct StripSync {
	pub level:  f32,
	pub dist:   f32,
	/// True for the one frame a tube strikes on.
	pub strike: bool
}

/// Cosmetic battery: the beam sags and stutters late in a long run but never dies.
#[derive(Resource)]
pub(super) struct TorchCharge {
	charge: f32,
	seq:    params::FlickerSeq,
	level:  f32,
	timer:  f32
}

impl TorchCharge {
	pub(super) fn new() -> Self {
		Self {
			charge: 1.0,
			seq:    params::FlickerSeq::new(0x5EED),
			level:  1.0,
			timer:  0.0
		}
	}
}

#[derive(Resource)]
pub(super) struct Pool {
	mesh:     [Handle<Mesh>; 4],
	mat:      [Handle<StandardMaterial>; 4],
	breath_t: f32
}

const KINDS: [Kind; 4] = [Kind::Fleck, Kind::Rain, Kind::Firefly, Kind::Breath];

pub(super) fn spawn_pool(
	mut commands: Commands,
	q: Res<VfxQuality>,
	cam: Query<(), With<WorldCamera>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	pool: Option<Res<Pool>>
) {
	if pool.is_some() || cam.is_empty() {
		return;
	}
	let sphere = meshes.add(Sphere::new(1.0).mesh().ico(0).unwrap());
	let streak = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
	let puff = meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap());
	let lit = |c: Color| StandardMaterial {
		base_color: c,
		alpha_mode: AlphaMode::Add,
		perceptual_roughness: 1.0,
		reflectance: 0.0,
		diffuse_transmission: 0.7,
		..default()
	};
	let glow = |c: LinearRgba| StandardMaterial {
		base_color: Color::BLACK,
		emissive: c,
		unlit: true,
		alpha_mode: AlphaMode::Add,
		..default()
	};
	let pool = Pool {
		mesh:     [sphere.clone(), streak, sphere, puff],
		mat:      [
			mats.add(lit(Color::srgb(0.34, 0.31, 0.27))),
			mats.add(glow(LinearRgba::rgb(0.05, 0.065, 0.09))),
			mats.add(glow(LinearRgba::rgb(2.2, 3.4, 0.9))),
			mats.add(lit(Color::srgb(0.5, 0.55, 0.62)))
		],
		breath_t: 0.0
	};
	let mut seed = 0xA11CE_u64;
	for (k, kind) in KINDS.iter().enumerate() {
		for index in 0..kind.pool(q.0) {
			seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
			commands.spawn((
				Mesh3d(pool.mesh[k].clone()),
				MeshMaterial3d(pool.mat[k].clone()),
				Transform::from_scale(Vec3::splat(1e-5)),
				Mote {
					kind: *kind,
					index,
					vel: Vec3::ZERO,
					life: 0.0,
					max: 1.0,
					size: 0.0,
					seed
				},
				NotShadowCaster
			));
		}
	}
	commands.insert_resource(pool);
}

/// Where the player is (inside a mapped room or out in the clearing) sets the
/// live counts: flecks by the room's floor area, the rest by a fixed patch.
pub(super) fn count_active(
	q: Res<VfxQuality>,
	player: Res<Player>,
	bounds: Option<Res<DustBounds>>,
	mut active: ResMut<Active>
) {
	let p = player.pos + Vec3::Y * 1.0;
	let room = bounds.and_then(|b| b.0.iter().find(|a| a.contains(p)).copied());
	active.indoors = room.is_some();
	let pool = |k: Kind| k.pool(q.0);
	// Flecks fall in a 7 m box around the player, at most.
	let area = room.map_or(0.0, |a| ((a.max.x - a.min.x).min(7.0)) * ((a.max.z - a.min.z).min(7.0)));
	active.fleck = params::density_count(area, Kind::Fleck.per_m2(), pool(Kind::Fleck));
	active.rain = if room.is_none() {
		params::density_count(16.0 * 16.0, Kind::Rain.per_m2(), pool(Kind::Rain))
	} else {
		0
	};
	active.firefly = if room.is_none() {
		params::density_count(24.0 * 24.0, Kind::Firefly.per_m2(), pool(Kind::Firefly))
	} else {
		0
	};
}

fn respawn(
	m: &mut Mote,
	c: Vec3,
	floor: f32,
	fresh: bool
) -> Vec3 {
	m.seed = m
		.seed
		.wrapping_mul(6364136223846793005)
		.wrapping_add(1442695040888963407);
	let mut r = Rng::new(m.seed);
	let (half, ytop) = match m.kind {
		Kind::Fleck => (3.5, 2.6),
		Kind::Rain => (8.0, 7.0),
		_ => (12.0, 2.6)
	};
	let x = c.x + r.range(-half, half);
	let z = c.z + r.range(-half, half);
	let y = match m.kind {
		Kind::Fleck | Kind::Rain => {
			if fresh {
				floor + r.range(0.0, ytop)
			} else {
				floor + ytop
			}
		}
		_ => floor + r.range(0.2, ytop)
	};
	m.life = 0.0;
	match m.kind {
		Kind::Fleck => {
			m.vel = Vec3::new(r.range(-0.05, 0.05), -params::fleck_speed(r.f()), r.range(-0.05, 0.05));
			m.size = 0.003 + 0.007 * r.f().powi(2);
			m.max = 30.0;
		}
		Kind::Rain => {
			m.vel = Vec3::new(0.4, -7.5 - r.range(0.0, 1.5), 0.2);
			m.size = 0.0;
			m.max = 30.0;
		}
		Kind::Firefly => {
			m.vel = Vec3::new(r.range(-0.3, 0.3), r.range(-0.1, 0.1), r.range(-0.3, 0.3));
			m.size = 0.012 + 0.012 * r.f();
			m.max = r.range(8.0, 20.0);
		}
		Kind::Breath => {}
	}
	Vec3::new(x, y, z)
}

pub(super) fn move_motes(
	time: Res<Time>,
	active: Res<Active>,
	player: Res<Player>,
	mut q: Query<(&mut Transform, &mut Mote)>
) {
	let dt = time.delta_secs().min(0.05);
	let t = time.elapsed_secs();
	let c = player.pos;
	let floor = player.pos.y;
	for (mut tr, mut m) in &mut q {
		let limit = match m.kind {
			Kind::Fleck => active.fleck,
			Kind::Rain => active.rain,
			Kind::Firefly => active.firefly,
			Kind::Breath => continue
		};
		if m.index >= limit {
			tr.scale = Vec3::splat(1e-5);
			m.life = 0.0;
			continue;
		}
		let out = (tr.translation.xz() - c.xz()).abs().max_element()
			> match m.kind {
				Kind::Fleck => 3.6,
				Kind::Rain => 8.1,
				_ => 12.1
			};
		if m.life == 0.0 || out || tr.translation.y < floor - 0.1 {
			let fresh = m.life == 0.0 || out;
			tr.translation = respawn(&mut m, c, floor, fresh);
			m.life = 1e-3;
		}
		m.life += dt;
		let seed = m.seed as f32 * 1e-12;
		match m.kind {
			Kind::Fleck => {
				let sway = Vec3::new((t * 0.7 + seed).sin(), 0.0, (t * 0.6 + seed * 2.0).cos()) * 0.04;
				tr.translation += (m.vel + sway) * dt;
				tr.scale = Vec3::splat(m.size);
			}
			Kind::Rain => {
				tr.translation += m.vel * dt;
				tr.rotation = Quat::from_rotation_arc(Vec3::Y, -m.vel.normalize());
				tr.scale = Vec3::new(0.0012, 0.35, 0.0012);
			}
			Kind::Firefly => {
				let wander = Vec3::new(
					(t * 0.9 + seed).sin(),
					(t * 0.5 + seed * 3.0).sin() * 0.4,
					(t * 0.8 + seed * 5.0).cos()
				) * 0.25;
				tr.translation += (m.vel * 0.3 + wander) * dt;
				// Blinks on a slow pulse, fades in and out over its life.
				let blink = ((t * (1.2 + seed.fract()) + seed).sin() * 0.5 + 0.5).powi(3);
				let life = (m.life / 1.0).min(1.0) * ((m.max - m.life) / 1.0).clamp(0.0, 1.0);
				tr.scale = Vec3::splat(m.size * blink * life + 1e-5);
				if m.life > m.max {
					tr.scale = Vec3::splat(1e-5);
					m.life = 0.0;
				}
			}
			Kind::Breath => {}
		}
	}
}

/// Breath fog: a puff in front of the face every few seconds, only out in the cold.
/// Not run (see mod.rs): it read as a solid bubble in front of your face.
#[allow(dead_code)]
pub(super) fn breath(
	time: Res<Time>,
	active: Res<Active>,
	player: Res<Player>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	pool: Option<ResMut<Pool>>,
	mut q: Query<(&mut Transform, &mut Mote)>
) {
	let (Some(mut pool), Ok(cam)) = (pool, cam.single()) else {
		return;
	};
	let dt = time.delta_secs().min(0.05);
	let spawn = !active.indoors && player.hide.is_none() && {
		pool.breath_t += dt;
		pool.breath_t >= params::breath_interval(player.sprint)
	};
	if spawn {
		pool.breath_t = 0.0;
	}
	let mut spawned = !spawn;
	for (mut tr, mut m) in &mut q {
		if m.kind != Kind::Breath {
			continue;
		}
		if m.life > 0.0 {
			m.life += dt;
			let u = m.life / m.max;
			if u >= 1.0 {
				m.life = 0.0;
				tr.scale = Vec3::splat(1e-5);
			} else {
				tr.translation += m.vel * dt;
				tr.scale = Vec3::splat(params::breath_size(u));
			}
		} else if !spawned {
			spawned = true;
			let fwd = cam.forward();
			m.life = 1e-3;
			m.max = 1.7;
			m.vel = fwd * 0.35 + Vec3::Y * 0.12;
			tr.translation = cam.translation() + fwd * 0.3 - Vec3::Y * 0.1;
			tr.scale = Vec3::splat(params::breath_size(0.0));
		}
	}
}

/// The nearest working tube: its level, distance, and the frame it strikes.
pub(super) fn strip_sync(
	player: Res<Player>,
	lights: Query<(&SpotLight, &Flicker, &GlobalTransform)>,
	mut sync: ResMut<StripSync>,
	mut fog: Query<&mut VolumetricFog>
) {
	let ear = player.pos + Vec3::Y * 1.6;
	// Only a tube on your own floor counts: one through the slab or far down the
	// building should not make the whole picture pulse.
	let nearest = lights
		.iter()
		.filter(|(_, _, t)| (t.translation().y - ear.y).abs() < 3.2)
		.map(|(l, f, t)| (l.intensity / f.base.max(1.0), t.translation().distance(ear)))
		.min_by(|a, b| a.1.total_cmp(&b.1));
	let (level, dist) = nearest.unwrap_or((0.0, 99.0));
	sync.strike = dist < 14.0 && params::strike(sync.level, level);
	sync.level = level;
	sync.dist = dist;
	// The haze glows with the tube, so the buzz is something you also see.
	let glow = params::tube_glow(level, dist);
	for mut f in &mut fog {
		f.ambient_intensity = 0.015 * glow;
	}
}

/// Flashlight: shaft in the haze, soft hotspot, a battery that sags and stutters.
pub(super) fn torch(
	mut commands: Commands,
	time: Res<Time>,
	q: Res<VfxQuality>,
	state: Option<Res<FlashlightState>>,
	mut charge: ResMut<TorchCharge>,
	mut beam: Query<(Entity, &mut SpotLight, Has<VolumetricLight>), With<Flashlight>>,
	mut shafts: Query<&mut SpotLight, (With<BeamShaft>, Without<Flashlight>)>
) {
	let Some(state) = state else { return };
	let dt = time.delta_secs().min(0.1);
	if state.on {
		// Twenty-five minutes of light to the floor, then it holds there.
		charge.charge = (charge.charge - dt / 1500.0).max(0.0);
	}
	let (sag, stress) = params::battery_look(charge.charge);
	charge.timer -= dt;
	if charge.timer <= 0.0 {
		let (lvl, secs) = charge.seq.next_step(stress);
		charge.level = lvl;
		charge.timer = secs;
	}
	let shown = if stress > 0.0 { charge.level } else { 1.0 };
	for (e, mut spot, _) in &mut beam {
		spot.intensity *= sag * (0.25 + 0.75 * shown);
		spot.inner_angle = params::hotspot_inner(spot.outer_angle, 0.5);
		// The shaft is its own dim twin of the beam (see `SHAFT_FRACTION`).
		if q.0.beam_shaft() {
			let twin = SpotLight {
				intensity: params::shaft_intensity(spot.intensity),
				shadows_enabled: true,
				soft_shadows_enabled: false,
				..spot.clone()
			};
			if let Ok(mut s) = shafts.single_mut() {
				*s = twin;
			} else {
				commands.entity(e).with_children(|c| {
					c.spawn((BeamShaft, twin, VolumetricLight, Transform::IDENTITY));
				});
			}
		}
	}
}

/// Low fog over the flooded room (two layers) and a thin bank along the hall floor.
pub(super) fn fog_banks(
	mut commands: Commands,
	q: Res<VfxQuality>,
	bounds: Option<Res<DustBounds>>,
	vols: Query<&FogVolume>,
	mut done: Local<bool>
) {
	if *done || !q.0.fog_banks() {
		return;
	}
	let (Some(bounds), Some(base)) = (bounds, vols.iter().next()) else {
		return;
	};
	let Some(hall) = bounds.0.first() else { return };
	*done = true;
	let tex = base.density_texture.clone();
	let (x0, x1, z0, z1) = (5.15, hall.max.x, hall.min.z, -1.15);
	let bank = |center: Vec3, size: Vec3, density: f32, off: Vec3| {
		(
			FogVolume {
				density_factor: density,
				density_texture: tex.clone(),
				density_texture_offset: off,
				scattering: 0.5,
				absorption: 0.02,
				scattering_asymmetry: 0.3,
				light_tint: Color::srgb(0.75, 0.85, 1.0),
				light_intensity: 1.0,
				..default()
			},
			Transform::from_translation(center).with_scale(size)
		)
	};
	let mid = |y: f32, h: f32| Vec3::new((x0 + x1) / 2.0, y + h / 2.0, (z0 + z1) / 2.0);
	let sz = |h: f32| Vec3::new(x1 - x0, h, z1 - z0);
	// Hugging the water, then a thinner layer riding above it.
	commands.spawn(bank(mid(-0.12, 0.45), sz(0.45), 1.1, Vec3::ZERO));
	commands.spawn(bank(mid(0.3, 0.7), sz(0.7), 0.4, Vec3::new(0.5, 0.3, 0.1)));
	// A thin bank along the rest of the hall floor.
	let (hx0, hx1) = (hall.min.x, 5.15);
	commands.spawn(bank(
		Vec3::new((hx0 + hx1) / 2.0, 0.2, (hall.min.z + hall.max.z) / 2.0),
		Vec3::new(hx1 - hx0, 0.4, hall.max.z - hall.min.z),
		0.35,
		Vec3::new(0.2, 0.7, 0.4)
	));
}
