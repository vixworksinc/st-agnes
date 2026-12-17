//! The spruces: a needle-card texture, and trunk and crown meshes.

use bevy::prelude::*;

use super::meshes::MeshBuild;
use crate::textures::{self as tex, Rng};

/// A spruce branch spray on a transparent card: a twig with side shoots, densely needled.
pub(super) fn needle_card() -> Image {
	const W: usize = 256;
	const H: usize = 512;
	// Clear texels carry a needle colour, so the mips don't fringe the needles black.
	let mut px = vec![[34u8, 48, 28, 0]; W * H];
	let mut rng = Rng::new(555);
	let stroke = |px: &mut Vec<[u8; 4]>, a: Vec2, b: Vec2, width: f32, c: Vec3| {
		let len = a.distance(b).max(1.0);
		let steps = (len * 1.5) as usize + 1;
		for s in 0..=steps {
			let p = a.lerp(b, s as f32 / steps as f32);
			let r = width.ceil() as i32;
			for dy in -r..=r {
				for dx in -r..=r {
					let (x, y) = (p.x as i32 + dx, p.y as i32 + dy);
					if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 || ((dx * dx + dy * dy) as f32) > width * width
					{
						continue;
					}
					let e = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array();
					px[y as usize * W + x as usize] = [e[0] as u8, e[1] as u8, e[2] as u8, 255];
				}
			}
		}
	};
	// Main twig runs up the card (v = 0 at the tip, branch base at the bottom).
	let twig = |t: f32| Vec2::new(W as f32 * 0.5 + (t * 3.0).sin() * 6.0, H as f32 * (0.98 - t * 0.94));
	let mut shoots: Vec<(Vec2, Vec2)> = Vec::new();
	for i in 0..14 {
		let t = 0.08 + i as f32 * 0.062;
		let base = twig(t);
		for s in [-1.0, 1.0] {
			let len = (1.0 - t * 0.6) * W as f32 * 0.42 * rng.range(0.8, 1.1);
			let tip = base + Vec2::new(s * len, -len * 0.55);
			shoots.push((base, tip));
		}
	}
	shoots.push((twig(0.0), twig(1.0)));
	for (a, b) in &shoots {
		stroke(&mut px, *a, *b, 1.6, Vec3::new(0.2, 0.14, 0.09));
	}
	// Needles along every shoot, angled forward, lighter at the tips (new growth).
	for (a, b) in &shoots {
		let dir = (*b - *a).normalize();
		let perp = Vec2::new(-dir.y, dir.x);
		let len = a.distance(*b);
		let n = (len / 2.2) as usize;
		for k in 0..n {
			let f = k as f32 / n as f32;
			let p = a.lerp(*b, f);
			for s in [-1.0, 1.0] {
				let nl = rng.range(9.0, 15.0) * (1.0 - f * 0.3);
				let d = (dir * 0.55 + perp * s).normalize();
				let shade = rng.range(0.75, 1.15);
				let c = Vec3::new(0.07, 0.15, 0.07).lerp(Vec3::new(0.22, 0.34, 0.12), f * f) * shade;
				stroke(&mut px, p, p + d * nl, 1.1, c);
			}
		}
	}
	let data: Vec<u8> = px.into_iter().flatten().collect();
	let mut img = tex::with_mips_clamped(W, H, data);
	// (So the needles don't thin out to nothing with distance.)
	tex::keep_coverage(&mut img, W, H, 0.45);
	img
}

/// A spruce (or a dead snag): trunk mesh and crown-of-cards mesh.
pub(super) fn tree(
	rng: &mut Rng,
	dead: bool
) -> (Mesh, Option<Mesh>) {
	let height = rng.range(13.0, 22.0);
	let base_r = height * rng.range(0.016, 0.02);
	let mut trunk = MeshBuild::default();
	trunk.tapered(
		Vec3::ZERO,
		Vec3::new(rng.range(-0.3, 0.3), height, rng.range(-0.3, 0.3)),
		base_r * 1.25,
		0.03,
		10,
		2.0
	);
	let top = |t: f32| Vec3::new(0.0, height * t, 0.0);
	let mut crown = MeshBuild::default();
	let crown_start = if dead { 0.35 } else { rng.range(0.12, 0.3) };
	let whorls = (height / 0.38) as usize;
	for w in 0..whorls {
		let t = crown_start + (1.0 - crown_start) * w as f32 / whorls as f32;
		// Cone-shaped crown, slightly irregular.
		let reach = (1.0 - t).powf(0.9) * height * 0.24 * rng.range(0.8, 1.15) + 0.25;
		let n = 5 + (rng.f() * 3.0) as usize;
		let spin = rng.range(0.0, 6.28);
		for i in 0..n {
			let yaw = spin + i as f32 * std::f32::consts::TAU / n as f32 + rng.range(-0.3, 0.3);
			let out = Vec3::new(yaw.cos(), 0.0, yaw.sin());
			let droop = rng.range(0.15, 0.45) + t * -0.2;
			let start = top(t) + out * base_r * (1.0 - t);
			let end = start + out * reach - Vec3::Y * reach * droop;
			if dead {
				// Bare, broken branches.
				trunk.tapered(start, start.lerp(end, rng.range(0.3, 0.9)), 0.025, 0.005, 4, 1.0);
			} else {
				crown.card(start, end, reach * 0.55 + 0.3, yaw, rng);
			}
		}
	}
	(trunk.finish(true), (!dead).then(|| crown.finish(false)))
}
