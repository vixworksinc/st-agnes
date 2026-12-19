//! The holes the tall man comes and goes by: a tall black oval in a wall, its edge turning.

use bevy::{asset::RenderAssetUsages, render::render_resource::Extent3d, render::render_resource::TextureDimension, render::render_resource::TextureFormat};

use super::*;
use crate::slender::{logic, spawn as paper};

/// Half its width and height.
const HALF: Vec2 = Vec2::new(0.72, 1.36);
/// How long it takes to open, and how long it's there.
pub const OPEN: f32 = 0.7;
const LASTS: f32 = 3.4;

#[derive(Component)]
pub struct Portal(f32);

#[derive(Component)]
pub struct Swirl;

/// A clear stretch of this room's wall, big enough: the floor at its foot, and which way it faces.
pub fn spot(
	cols: &[Aabb],
	room: &Aabb,
	nav: &crate::guard::NavGraph,
	seed: u64
) -> Option<(Vec3, Vec3)> {
	let (at, n) = paper::room_spot(cols, room, room.min.y, 1.5, seed)?;
	let side = n.cross(Vec3::Y);
	let solid = |p: Vec3| cols.iter().any(|c| p.cmpge(c.min).all() && p.cmple(c.max).all());
	for x in [-HALF.x, -0.35, 0.0, 0.35, HALF.x] {
		for y in [0.3, 0.9, 1.5, 2.1, 2.6] {
			let p = Vec3::new(at.x, room.min.y + y, at.z) + side * x;
			// Wall behind all of it, and nothing stood in front.
			if !solid(p - n * 0.05) || [0.06, 0.3, 0.6, 0.9].iter().any(|d| solid(p + n * *d)) {
				return None;
			}
		}
	}
	let foot = Vec3::new(at.x, room.min.y, at.z);
	let out = foot + n * 0.8;
	let w = nav.nodes[nav.nearest(out)];
	let reach = (w.y - out.y).abs() < 0.3 && !logic::blocked(cols, out + Vec3::Y * 0.6, w + Vec3::Y * 0.6);
	reach.then_some((foot, n))
}

fn picture() -> Image {
	const N: u32 = 192;
	let mut data = Vec::with_capacity((N * N * 4) as usize);
	for y in 0..N {
		for x in 0..N {
			let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
			let (r, a) = (p.length(), p.y.atan2(p.x));
			// Arms winding in to nothing.
			let arms = ((a * 3.0 + r * 11.0).sin() * 0.5 + 0.5) * ((a * 7.0 - r * 17.0).sin() * 0.3 + 0.7);
			let edge = (1.0 - ((r - 0.86) / 0.13).abs()).clamp(0.0, 1.0);
			let haze = ((r - 0.35) / 0.5).clamp(0.0, 1.0) * 0.35;
			let glow = (edge * (0.35 + 0.65 * arms) + haze * arms).min(1.0);
			let frayed = 0.93 + 0.05 * (a * 5.0 + 1.0).sin() * (a * 11.0).cos();
			let alpha = ((frayed - r) / 0.06).clamp(0.0, 1.0);
			let c = Vec3::new(0.62, 0.05, 0.09) * glow + Vec3::splat(0.22) * edge * arms * arms;
			data.extend([c.x, c.y, c.z, alpha].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
		}
	}
	Image::new(
		Extent3d {
			width:                 N,
			height:                N,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::RENDER_WORLD
	)
}

/// Open one at the foot of this wall.
pub fn open(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	foot: Vec3,
	n: Vec3
) {
	commands
		.spawn((
			Portal(0.0),
			Transform::from_translation(foot + Vec3::Y * (HALF.y + 0.04) + n * 0.025)
				.with_rotation(Quat::from_rotation_y(n.x.atan2(n.z)))
				.with_scale(Vec3::new(0.01, 0.01, 1.0)),
			Visibility::default()
		))
		.with_children(|p| {
			p.spawn((
				Swirl,
				Mesh3d(meshes.add(Circle::new(1.0))),
				MeshMaterial3d(mats.add(StandardMaterial {
					base_color_texture: Some(images.add(picture())),
					unlit: true,
					alpha_mode: AlphaMode::Blend,
					..default()
				})),
				bevy::light::NotShadowCaster,
				Transform::default()
			));
			p.spawn((
				PointLight {
					color: Color::srgb(1.0, 0.12, 0.1),
					intensity: 9_000.0,
					range: 6.0,
					shadow_maps_enabled: false,
					..default()
				},
				Transform::from_xyz(0.0, 0.0, 0.5)
			));
		});
}

/// How far open it is at this age.
fn gape(t: f32) -> f32 {
	let k = (t / OPEN).min((LASTS - t) / OPEN).clamp(0.0, 1.0);
	k * k * (3.0 - 2.0 * k)
}

pub fn turn(
	mut commands: Commands,
	time: Res<Time>,
	mut portals: Query<(Entity, &mut Portal, &mut Transform), Without<Swirl>>,
	mut swirls: Query<&mut Transform, With<Swirl>>
) {
	let dt = time.delta_secs().min(0.05);
	for (e, mut p, mut t) in &mut portals {
		p.0 += dt;
		if p.0 >= LASTS {
			commands.entity(e).despawn();
			continue;
		}
		let k = gape(p.0).max(0.01);
		let throb = 1.0 + 0.02 * (p.0 * 9.0).sin();
		t.scale = Vec3::new(HALF.x * k * throb, HALF.y * k.sqrt() * (2.0 - throb), 1.0);
	}
	for mut t in &mut swirls {
		t.rotate_local_z(dt * 2.2);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn it_opens_stays_and_shuts() {
		assert!(gape(0.0) == 0.0 && gape(OPEN) == 1.0 && gape(LASTS * 0.5) == 1.0 && gape(LASTS) == 0.0);
	}
}
