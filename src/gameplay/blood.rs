//! What the guard does to a neck. From the first blow it comes out of the front of the
//! throat in spurts, weaker each time; every drop flies, falls and leaves its mark on
//! whatever it hits; and once they're down it spreads over the floor under them. Every
//! machine works it out from the same death, so the whole team sees it, whoever died.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
	body::throat,
	characters::clips::dying,
	customize::{skeleton::Dims, Look},
	net::Net,
	player::Player,
	story::Story,
	world::{Aabb, Colliders}
};

pub struct BloodPlugin;

impl Plugin for BloodPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Wounds>()
			.init_resource::<Shot>()
			.add_systems(Startup, setup)
			.add_systems(
				PostUpdate,
				(burst, bleed, fly, mist).chain().before(TransformSystem::TransformPropagate)
			);
	}
}

/// When it starts, and when they're on the floor (seconds into the death).
const OPENED: f32 = 0.55;
const DOWN: f32 = 3.85;
/// The heart: spurts a second.
const BEAT: f32 = 1.7;
/// Marks left by one death, at most.
const MARKS: usize = 420;
const GRAVITY: f32 = 9.8;

/// Somebody killed: how long ago, where they stood, which way they faced.
#[derive(Clone)]
pub struct Death {
	pub t:    f32,
	pub at:   Vec3,
	pub yaw:  f32,
	pub dims: Dims,
	/// Killed in front of us, not found dead (or dead of a fall).
	pub seen: bool
}

/// You, shot (the end of it all): how long ago, the back of your head when it happened, and
/// which way it goes out.
#[derive(Resource, Default)]
pub struct Shot(pub Option<(f32, Vec3, Vec3)>);

/// Seconds it goes on coming out.
const BURST: f32 = 0.16;
/// Drops in it.
const SPRAY: f32 = 340.0;
/// The fine of it, hanging in the air a moment: which one, and how long it has been.
#[derive(Component)]
struct Mist(f32, f32);

#[derive(Resource)]
struct Kit {
	drop:  Handle<Mesh>,
	marks: Vec<Handle<Mesh>>,
	pool:  Handle<Mesh>,
	wet:   Handle<StandardMaterial>,
	deep:  Handle<StandardMaterial>,
	/// What's shot out of you: it has to show against the dark.
	fresh: Handle<StandardMaterial>,
	fog:   Handle<StandardMaterial>,
	card:  Handle<Mesh>
}

struct Wound {
	pool:  Entity,
	stain: Entity,
	/// Drops owed (a fraction left over each frame), and marks made.
	owed:  f32,
	marks: usize,
	/// The walls and floors near enough to be hit.
	near:  Vec<Aabb>
}

/// By player: 0 is you.
#[derive(Resource, Default)]
struct Wounds(HashMap<u8, Wound>, u32);

#[derive(Component)]
pub struct Drop {
	v:    Vec3,
	size: f32,
	who:  u8,
	life: f32
}

/// A cheap repeatable 0..1.
fn rnd(n: &mut u32) -> f32 {
	*n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
	((*n >> 8) & 0xFFFF) as f32 / 65_535.0
}

/// A flat shape lying on the floor (normal +Y), edge at `r(angle)`, with a rounded lip
/// `h` high so it catches the light like something wet.
fn puddle(
	h: f32,
	r: impl Fn(f32) -> f32
) -> Mesh {
	use bevy::render::{
		mesh::{Indices, PrimitiveTopology},
		render_asset::RenderAssetUsages
	};
	const N: u32 = 72;
	// Rings: how far out, how high, how far the surface tips over.
	const RINGS: [(f32, f32, f32); 4] = [(0.8, 1.0, 0.0), (0.93, 0.85, 0.35), (0.985, 0.45, 0.9), (1.0, 0.0, 1.3)];
	let (mut pos, mut nor, mut idx) = (vec![[0.0, h, 0.0]], vec![[0.0, 1.0, 0.0]], Vec::new());
	for (out, up, tip) in RINGS {
		for i in 0..N {
			let a = i as f32 / N as f32 * std::f32::consts::TAU;
			let d = r(a) * out;
			pos.push([a.cos() * d, h * up, a.sin() * d]);
			let n = Vec3::new(a.cos() * f32::sin(tip), f32::cos(tip), a.sin() * f32::sin(tip));
			nor.push(n.to_array());
		}
	}
	for i in 0..N {
		let j = (i + 1) % N;
		idx.extend([0, 1 + j, 1 + i]);
		for ring in 0..RINGS.len() as u32 - 1 {
			let (a, b) = (1 + ring * N, 1 + (ring + 1) * N);
			idx.extend([a + i, a + j, b + i, a + j, b + j, b + i]);
		}
	}
	let uv = vec![[0.0f32, 0.0]; pos.len()];
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
		.with_inserted_indices(Indices::U32(idx))
}

fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut wounds: ResMut<Wounds>
) {
	// (Runs again after a restart, when everything of the last game is gone.)
	wounds.0.clear();
	let mut seed = 77u32;
	let marks = (0..5)
		.map(|_| {
			// Round in the middle, with a few fingers thrown out of it.
			let fingers: Vec<(f32, f32, f32)> = (0..6)
				.map(|_| (rnd(&mut seed) * 6.283, 0.25 + rnd(&mut seed) * 0.95, 5.0 + rnd(&mut seed) * 14.0))
				.collect();
			meshes.add(puddle(0.12, move |a| {
				0.62 + fingers
					.iter()
					.map(|(at, long, thin)| {
						let d = (a - at + 9.425).rem_euclid(6.283) - 3.1416;
						long * 0.6 * (-d * d * thin * 4.0).exp()
					})
					.sum::<f32>()
			}))
		})
		.collect();
	let pool = meshes.add(puddle(0.007, |a| {
		0.8 + 0.1 * (a * 2.0 + 0.7).sin() + 0.07 * (a * 3.0 + 2.1).sin() + 0.04 * (a * 5.0).sin() + 0.025 * (a * 9.0 + 1.0).sin()
	}));
	let fresh = mats.add(StandardMaterial {
		base_color: Color::srgb(0.42, 0.006, 0.008),
		emissive: LinearRgba::rgb(0.06, 0.0006, 0.0008),
		perceptual_roughness: 0.6,
		reflectance: 0.12,
		..default()
	});
	let fog = mats.add(StandardMaterial {
		base_color: Color::linear_rgba(0.12, 0.002, 0.003, 0.0),
		base_color_texture: Some(images.add(puff())),
		unlit: true,
		alpha_mode: AlphaMode::Blend,
		cull_mode: None,
		..default()
	});
	let mut wet = |c: Color, rough: f32| {
		mats.add(StandardMaterial {
			base_color: c,
			perceptual_roughness: rough,
			reflectance: 0.55,
			depth_bias: 4.0,
			..default()
		})
	};
	commands.insert_resource(Kit {
		fresh,
		fog,
		card: meshes.add(Rectangle::new(1.0, 1.0)),
		drop: meshes.add(Sphere::new(1.0).mesh().uv(8, 6)),
		marks,
		pool,
		wet: wet(Color::srgb(0.36, 0.006, 0.008), 0.16),
		deep: wet(Color::srgb(0.2, 0.003, 0.005), 0.08)
	});
}

/// A ragged soft blot, for the mist.
fn puff() -> Image {
	const N: usize = 96;
	let mut px = Vec::with_capacity(N * N * 4);
	for y in 0..N {
		for x in 0..N {
			let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
			let n = |f: f32, s: u32| crate::textures::vnoise3((p.x + 1.0) * f, (p.y + 1.0) * f, 0.5, 64, s);
			let rough = n(4.0, 3) * 0.6 + n(11.0, 4) * 0.4;
			let a = ((1.0 - p.length()) * 1.5 + (rough - 0.5) * 1.3).clamp(0.0, 1.0) * (1.0 - p.length()).clamp(0.0, 1.0);
			px.extend([255, 255, 255, (a.min(1.0) * 255.0) as u8]);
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
		bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
		bevy::asset::RenderAssetUsages::RENDER_WORLD
	)
}

/// Out of the back of your head, all at once.
fn burst(
	mut commands: Commands,
	time: Res<Time>,
	kit: Option<Res<Kit>>,
	cols: Option<Res<Colliders>>,
	mut shot: ResMut<Shot>,
	mut wounds: ResMut<Wounds>
) {
	let (Some(kit), Some(cols)) = (kit, cols) else { return };
	let Some((t, head, back)) = shot.0.as_mut() else { return };
	let dt = time.delta_secs().min(0.05);
	let was = *t;
	*t += dt;
	if was > BURST {
		return;
	}
	let Wounds(all, seed) = &mut *wounds;
	if was == 0.0 {
		let none = Entity::PLACEHOLDER;
		let near = |b: &&Aabb| b.min.cmplt(*head + Vec3::splat(6.0)).all() && b.max.cmpgt(*head - Vec3::splat(6.0)).all();
		let near = cols.0.iter().filter(near).copied().collect();
		all.insert(0, Wound { pool: none, stain: none, owed: 0.0, marks: 0, near });
		for i in 0..4 {
			let k = i as f32 / 3.0;
			commands.spawn((
				Mist(0.0, k),
				Mesh3d(kit.card.clone()),
				MeshMaterial3d(kit.fog.clone()),
				bevy::pbr::NotShadowCaster,
				Transform::from_translation(*head).with_scale(Vec3::ZERO)
			));
		}
	}
	// Most of it in the first instant.
	let part = |t: f32| 1.0 - (1.0 - (t / BURST).min(1.0)).powi(3);
	let n = (SPRAY * (part(*t) - part(was))).round() as usize;
	let side = back.any_orthonormal_vector();
	let up = back.cross(side);
	for _ in 0..n {
		let mut r = || rnd(seed) * 2.0 - 1.0;
		// The slow and heavy near the middle, the fine thrown wide.
		let fast = 1.6 + 5.2 * r().abs().powf(1.4);
		let a = r() * std::f32::consts::PI;
		let wide = r().abs().powf(1.3) * 0.46;
		let v = (*back + (side * a.cos() + up * a.sin()) * wide + Vec3::Y * 0.16).normalize() * fast;
		let fine = r().abs();
		let size = 0.0022 + 0.0105 * fine.powi(4);
		let at = *head + v * dt * r().abs() + (side * r() + up * r()) * 0.02;
		commands.spawn((
			Drop { v, size, who: 0, life: 0.0 },
			Mesh3d(kit.drop.clone()),
			MeshMaterial3d(kit.fresh.clone()),
			bevy::pbr::NotShadowCaster,
			Transform::from_translation(at).with_scale(Vec3::splat(size))
		));
	}
}

/// The mist swells, hangs back, and thins out.
fn mist(
	mut commands: Commands,
	time: Res<Time>,
	shot: Res<Shot>,
	kit: Option<Res<Kit>>,
	cam: Query<&Transform, (With<crate::player::WorldCamera>, Without<Mist>)>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut puffs: Query<(Entity, &mut Mist, &mut Transform)>
) {
	if puffs.is_empty() {
		return;
	}
	let (Some(kit), Ok(cam), Some((_, head, back))) = (kit, cam.single(), shot.0) else {
		for (e, ..) in &puffs {
			commands.entity(e).despawn();
		}
		return;
	};
	for (e, mut m, mut t) in &mut puffs {
		m.0 += time.delta_secs().min(0.05);
		let (s, k) = (m.0, m.1);
		if s > 0.75 {
			commands.entity(e).despawn();
			continue;
		}
		let grow = 1.0 - (-s * 13.0).exp();
		t.translation = head + back * (0.05 + (0.12 + 0.62 * k) * grow) + Vec3::Y * (0.07 * grow - 0.3 * s * s);
		t.rotation = cam.rotation * Quat::from_rotation_z(k * 5.1);
		t.scale = Vec3::splat((0.16 + 0.42 * k) * (0.25 + 0.75 * grow) * (1.0 + s * 0.5));
		if let Some(mat) = mats.get_mut(&kit.fog) {
			mat.base_color.set_alpha(0.8 * (1.0 - s / 0.75).powf(1.4));
		}
	}
}

/// Somebody long dead: the pool they're in at `at` (on the floor), and what it left on the floor
/// between there and the page at `wall`, and under the page.
pub fn scene(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	at: Vec3,
	wall: Vec3,
	normal: Vec3,
	yaw: f32
) {
	let mut wet = |c: Color, rough: f32| {
		mats.add(StandardMaterial {
			base_color: c,
			perceptual_roughness: rough,
			reflectance: 0.5,
			depth_bias: 4.0,
			..default()
		})
	};
	let (deep, dry) = (wet(Color::srgb(0.16, 0.003, 0.005), 0.12), wet(Color::srgb(0.2, 0.006, 0.007), 0.4));
	let pool = meshes.add(puddle(0.007, |a| {
		0.8 + 0.1 * (a * 2.0 + 0.7).sin() + 0.07 * (a * 3.0 + 2.1).sin() + 0.04 * (a * 5.0).sin() + 0.025 * (a * 9.0 + 1.0).sin()
	}));
	let drop = meshes.add(puddle(0.1, |a| 0.85 + 0.12 * (a * 3.0 + 0.5).sin() + 0.06 * (a * 7.0).sin()));
	let mut put = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
		commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t, bevy::pbr::NotShadowCaster));
	};
	put(
		&pool,
		&deep,
		Transform::from_translation(at + Vec3::Y * 0.004)
			.with_rotation(Quat::from_rotation_y(yaw))
			.with_scale(Vec3::new(0.95, 1.0, 0.8))
	);
	let mut n = 4_211u32;
	let foot = Vec3::new(wall.x, at.y, wall.z) + normal * 0.12;
	for i in 0..46 {
		let k = rnd(&mut n);
		let off = Vec3::new(rnd(&mut n) - 0.5, 0.0, rnd(&mut n) - 0.5) * 1.1;
		let mut p = at.lerp(foot, k) + off;
		// (Not into the wall.)
		p += normal * (0.04 - (p - wall).dot(normal)).max(0.0);
		let size = 0.008 + 0.03 * rnd(&mut n).powi(3);
		put(
			&drop,
			&dry,
			Transform::from_translation(p + Vec3::Y * (0.002 + i as f32 * 0.00002)).with_scale(Vec3::new(size, 0.02, size))
		);
	}
	// Four fingers dragged down the wall beside the page.
	let side = normal.cross(Vec3::Y);
	let up = Quat::from_rotation_arc(Vec3::Y, normal);
	for i in 0..4 {
		let long = 0.16 + 0.09 * rnd(&mut n);
		let p = wall + side * (0.26 + i as f32 * 0.027) - Vec3::Y * (0.2 + long + 0.02 * (i % 3) as f32) + normal * 0.003;
		let along = (up.inverse() * Vec3::Y).abs();
		let scale = Vec3::new(0.009, 0.02, 0.009) + Vec3::new(along.x, 0.0, along.z) * long;
		put(&drop, &dry, Transform::from_translation(p).with_rotation(up).with_scale(scale));
	}
}

/// How hard it's coming (0..1) at `t`: a spurt to every beat, each weaker than the last.
fn pressure(t: f32) -> f32 {
	if !(OPENED..DOWN).contains(&t) {
		return 0.0;
	}
	let s = t - OPENED;
	let beat = (s * BEAT).fract();
	let spurt = (1.0 - beat).powi(2) * (beat * 14.0).min(1.0);
	(0.16 + 0.84 * spurt) * (-s * 0.42).exp()
}

/// How far the pool has spread (0..1).
fn spread(t: f32) -> f32 {
	1.0 - (-(t - DOWN).max(0.0) / 5.0).exp()
}

#[allow(clippy::too_many_arguments)]
fn bleed(
	mut commands: Commands,
	time: Res<Time>,
	kit: Option<Res<Kit>>,
	story: Res<Story>,
	player: Res<Player>,
	look: Res<Look>,
	net: Res<Net>,
	cols: Option<Res<Colliders>>,
	(mut wounds, shot): (ResMut<Wounds>, Res<Shot>),
	mut shapes: Query<(&mut Transform, &mut Visibility), Without<Drop>>
) {
	let (Some(kit), Some(cols)) = (kit, cols) else { return };
	let dt = time.delta_secs().min(0.05);
	let mut dead: Vec<(u8, Death)> = net.deaths();
	if story.tackled {
		dead.push((
			0,
			Death {
				t:    story.ended,
				at:   player.pos,
				yaw:  player.yaw,
				dims: look.dims(),
				seen: true
			}
		));
	}
	let Wounds(all, seed) = &mut *wounds;
	for (who, d) in dead {
		let (neck, chest) = throat(&dying(d.t), d.at, d.yaw, &d.dims);
		let w = all.entry(who).or_insert_with(|| {
			let mut shape = |mesh: &Handle<Mesh>| {
				commands
					.spawn((
						Mesh3d(mesh.clone()),
						MeshMaterial3d(kit.deep.clone()),
						Transform::default(),
						Visibility::Hidden,
						bevy::pbr::NotShadowCaster
					))
					.id()
			};
			Wound {
				pool:  shape(&kit.pool),
				stain: shape(&kit.drop),
				owed:  0.0,
				marks: 0,
				near:  cols
					.0
					.iter()
					.filter(|b| b.min.cmplt(d.at + Vec3::splat(5.0)).all() && b.max.cmpgt(d.at - Vec3::splat(5.0)).all())
					.copied()
					.collect()
			}
		});
		// Soaking down the front of them.
		if let Ok((mut t, mut v)) = shapes.get_mut(w.stain) {
			let k = ((d.t - OPENED) / 2.5).clamp(0.0, 1.0);
			*v = if k > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
			*t = chest;
			t.translation += chest.rotation * Vec3::new(0.0, 0.05 - 0.1 * k, 0.0);
			t.scale = Vec3::new(0.035 + 0.05 * k, 0.03 + 0.14 * k, 0.016);
		}
		// Under their neck, once they're lying in it.
		let k = spread(d.t);
		if let Ok((mut t, mut v)) = shapes.get_mut(w.pool) {
			if k > 0.01 {
				let from = neck.translation + Vec3::Y * 0.3;
				let floor = w.near.iter().filter_map(|b| b.ray(from, Vec3::NEG_Y)).fold(f32::MAX, f32::min);
				*v = if floor < 1.5 { Visibility::Inherited } else { Visibility::Hidden };
				t.translation = Vec3::new(from.x, from.y - floor + 0.003, from.z);
				t.rotation = Quat::from_rotation_y(d.yaw);
				t.scale = Vec3::new(0.85 * k, 0.4 + 0.6 * k, 0.72 * k);
			}
		}
		if !d.seen {
			continue;
		}
		let p = pressure(d.t);
		w.owed += p * 520.0 * dt;
		while w.owed >= 1.0 {
			w.owed -= 1.0;
			let mut r = || rnd(seed) * 2.0 - 1.0;
			// Out of the front of the throat, a little upward, in a ragged cone.
			let fan = Vec3::new(r() * 0.3, 0.28 + r() * 0.2, -1.0) * (1.0 + r() * 0.3);
			let v = neck.rotation * fan * (1.0 + 2.6 * p) + Vec3::new(r(), r(), r()) * 0.16;
			let fine = r().abs();
			let size = 0.0035 + 0.0085 * fine * fine * fine + 0.003 * p;
			let at = neck.translation + v * dt * rnd(seed);
			commands.spawn((
				Drop { v, size, who, life: 0.0 },
				Mesh3d(kit.drop.clone()),
				MeshMaterial3d(kit.wet.clone()),
				bevy::pbr::NotShadowCaster,
				Transform::from_translation(at).with_scale(Vec3::splat(size))
			));
		}
	}
	all.retain(|who, w| {
		let here = *who != 0 && net.remotes.iter().any(|r| r.id == *who && r.st.caught);
		// (Someone who has left leaves their blood behind; only a new life clears it.)
		let gone = *who == 0 && !story.tackled && shot.0.is_none() || net.remotes.iter().any(|r| r.id == *who) && !here;
		if gone {
			for e in [w.pool, w.stain] {
				if let Ok(mut c) = commands.get_entity(e) {
					c.despawn();
				}
			}
		}
		!gone
	});
}

/// The first face a drop goes through on its way: how far along, and its normal.
fn hit(
	boxes: &[Aabb],
	from: Vec3,
	step: Vec3
) -> Option<(Vec3, Vec3)> {
	let len = step.length();
	let dir = step / len.max(1e-6);
	let (d, b) = boxes
		.iter()
		.filter(|b| !b.contains(from))
		.filter_map(|b| b.ray(from, dir).map(|d| (d, b)))
		.filter(|(d, _)| *d <= len)
		.min_by(|a, b| a.0.total_cmp(&b.0))?;
	let p = from + dir * d;
	let mut best = (f32::MAX, Vec3::Y);
	for (gap, n) in [
		(p.x - b.min.x, Vec3::NEG_X),
		(b.max.x - p.x, Vec3::X),
		(p.y - b.min.y, Vec3::NEG_Y),
		(b.max.y - p.y, Vec3::Y),
		(p.z - b.min.z, Vec3::NEG_Z),
		(b.max.z - p.z, Vec3::Z)
	] {
		if gap.abs() < best.0 {
			best = (gap.abs(), n);
		}
	}
	Some((p, best.1))
}

/// Drops in the air: they fall, draw out along their way, and burst on what they meet.
fn fly(
	mut commands: Commands,
	time: Res<Time>,
	kit: Option<Res<Kit>>,
	mut wounds: ResMut<Wounds>,
	mut drops: Query<(Entity, &mut Drop, &mut Transform)>
) {
	let Some(kit) = kit else { return };
	let dt = time.delta_secs().min(0.05);
	let Wounds(all, seed) = &mut *wounds;
	for (e, mut d, mut t) in &mut drops {
		d.life += dt;
		d.v.y -= GRAVITY * dt;
		let step = d.v * dt;
		let Some(w) = all.get_mut(&d.who) else {
			commands.entity(e).despawn();
			continue;
		};
		if let Some((at, n)) = hit(&w.near, t.translation, step) {
			commands.entity(e).despawn();
			if w.marks >= MARKS {
				continue;
			}
			w.marks += 1;
			// Longer the more it came in at a slant.
			let along = (d.v - n * d.v.dot(n)).normalize_or(n.any_orthonormal_vector());
			let slant = 1.0 - d.v.normalize_or(-n).dot(n).abs();
			let turn = Quat::from_mat3(&Mat3::from_cols(along, n, along.cross(n)));
			let size = d.size * (2.0 + rnd(seed) * 2.2);
			commands.spawn((
				Mesh3d(kit.marks[(rnd(seed) * 4.99) as usize].clone()),
				MeshMaterial3d(kit.wet.clone()),
				bevy::pbr::NotShadowCaster,
				Transform::from_translation(at + n * (0.0015 + rnd(seed) * 0.001))
					.with_rotation(turn)
					.with_scale(Vec3::new(size * (1.0 + 1.6 * slant), size * 0.5, size))
			));
			continue;
		}
		if d.life > 3.0 {
			commands.entity(e).despawn();
			continue;
		}
		t.translation += step;
		t.rotation = Quat::from_rotation_arc(Vec3::Y, d.v.normalize_or(Vec3::Y));
		let long = 1.0 + (d.v.length() * 0.45).min(2.6);
		t.scale = Vec3::new(d.size * 0.8, d.size * long, d.size * 0.8);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn it_comes_in_weakening_spurts_and_stops_when_they_are_down() {
		assert_eq!(pressure(0.3), 0.0);
		assert_eq!(pressure(DOWN + 0.1), 0.0);
		let peak = |a: f32, b: f32| (0..200).map(|i| pressure(a + (b - a) * i as f32 / 200.0)).fold(0.0, f32::max);
		assert!(peak(0.55, 1.1) > 0.7);
		assert!(peak(3.0, 3.6) < peak(0.55, 1.1) * 0.5);
	}

	#[test]
	fn the_pool_only_grows() {
		assert_eq!(spread(1.0), 0.0);
		let mut last = 0.0;
		for i in 0..400 {
			let k = spread(i as f32 * 0.1);
			assert!(k >= last && k <= 1.0);
			last = k;
		}
		assert!(last > 0.98);
	}

	#[test]
	fn drops_land_on_floors_and_walls_facing_the_right_way() {
		let floor = Aabb::from_center_size(Vec3::new(0.0, -0.1, 0.0), Vec3::new(10.0, 0.2, 10.0));
		let wall = Aabb::from_center_size(Vec3::new(2.1, 1.0, 0.0), Vec3::new(0.2, 2.0, 10.0));
		let (p, n) = hit(&[floor, wall], Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.0, -0.3, 0.0)).unwrap();
		assert!(n == Vec3::Y && p.y.abs() < 1e-3);
		let (p, n) = hit(&[floor, wall], Vec3::new(1.9, 1.0, 0.0), Vec3::new(0.3, 0.0, 0.0)).unwrap();
		assert!(n == Vec3::NEG_X && (p.x - 2.0).abs() < 1e-3);
	}
}
