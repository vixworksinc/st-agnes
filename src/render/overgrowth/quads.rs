//! Merged-quad geometry for ivy, moss and algae, and the ivy growth walk.

use super::*;

#[derive(Default)]
pub(super) struct Quads {
	pub(super) pos: Vec<[f32; 3]>,
	pub(super) nrm: Vec<[f32; 3]>,
	pub(super) uv:  Vec<[f32; 2]>,
	pub(super) idx: Vec<u32>
}

impl Quads {
	/// A quad round `c` spanning ±`ax` and ±`ay`, showing the `uv` rectangle (u0, v0, u1, v1).
	pub(super) fn quad(
		&mut self,
		c: Vec3,
		ax: Vec3,
		ay: Vec3,
		n: Vec3,
		uv: [f32; 4]
	) {
		let base = self.pos.len() as u32;
		for (sx, sy, u, v) in [
			(-1.0, -1.0, uv[0], uv[3]),
			(1.0, -1.0, uv[2], uv[3]),
			(1.0, 1.0, uv[2], uv[1]),
			(-1.0, 1.0, uv[0], uv[1])
		] {
			self.pos.push((c + ax * sx + ay * sy).to_array());
			self.nrm.push(n.to_array());
			self.uv.push([u, v]);
		}
		self.idx
			.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
	}

	pub(super) fn mesh(self) -> Mesh {
		Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
			.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
			.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
			.with_inserted_indices(Indices::U32(self.idx))
	}
}

/// An outside face of the building: where it starts, which way it runs, which way it faces, how long.
pub(super) struct Face {
	pub(super) origin: Vec3,
	pub(super) along:  Vec3,
	pub(super) out:    Vec3,
	pub(super) len:    f32
}

/// Is (u, height) on this face somewhere ivy can't start (a doorway, the bay canopy)?
pub(super) fn blocked(
	f: &Face,
	u: f32
) -> bool {
	let p = f.origin + f.along * u;
	f.out.z < -0.5 && p.x.abs() < 6.0
}

/// One ivy plant: a stem wandering up (or down, hanging) the wall, shedding leaves.
#[allow(clippy::too_many_arguments)]
pub(super) fn ivy(
	leaves: &mut Quads,
	stems: &mut Quads,
	rng: &mut Rng,
	f: &Face,
	mut u: f32,
	mut h: f32,
	dir: f32,
	reach: f32,
	depth: u32
) {
	let top = FLOORS as f32 * LEVEL + 0.9;
	let start_h = h;
	let mut drift = rng.range(-0.3, 0.3);
	let step = 0.14;
	let mut grown = 0.0;
	while grown < reach {
		let prev = f.origin + f.along * u + Vec3::Y * h;
		drift = (drift + rng.range(-0.25, 0.25)).clamp(-0.6, 0.6);
		u = (u + drift * step).clamp(0.2, f.len - 0.2);
		h += dir * step;
		grown += step;
		if h < 0.0 || h > top {
			break;
		}
		let at = f.origin + f.along * u + Vec3::Y * h;
		// The stem, flat on the wall.
		let mid = (prev + at) * 0.5 + f.out * 0.015;
		let ay = (at - prev) * 0.5;
		let w = (0.022 * (1.0 - grown / reach) + 0.008) * if depth == 0 { 1.0 } else { 0.7 };
		stems.quad(
			mid,
			f.out.cross(ay.normalize_or_zero()) * w,
			ay,
			f.out,
			[0.0, 0.0, 1.0, 1.0]
		);
		// Leaves: thick low down, thinning toward the tips.
		let thick = 1.0 - (grown / reach) * 0.6;
		let n = (rng.range(2.5, 5.5) * thick) as usize;
		for _ in 0..n {
			let spread = rng.range(0.05, 0.38) * thick;
			let ang = rng.range(0.0, std::f32::consts::TAU);
			let c = at + (f.along * ang.cos() + Vec3::Y * ang.sin()) * spread + f.out * rng.range(0.03, 0.14);
			let size = rng.range(0.09, 0.16) * if h < 3.0 { 1.25 } else { 1.0 };
			// Leaf plane: turned in the wall's plane, tipped out from it, drooping.
			let spin = Quat::from_axis_angle(f.out, rng.range(-1.2, 1.2));
			let tilt = Quat::from_axis_angle(spin * f.along, rng.range(0.4, 1.0));
			let up = tilt * spin * Vec3::Y;
			let right = tilt * spin * f.along;
			let nrm = right.cross(up).normalize_or_zero();
			let nrm = if nrm.dot(f.out) < 0.0 { -nrm } else { nrm };
			let cell = (rng.f() * 4.0) as u32 % 4;
			let (cu, cv) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5);
			leaves.quad(
				c,
				right * size,
				up * size,
				(nrm + Vec3::Y * 0.4).normalize(),
				[cu, cv, cu + 0.5, cv + 0.5]
			);
		}
		// Side shoots.
		if depth < 2 && rng.chance(0.025) {
			let left = reach - grown;
			let r = left * rng.range(0.3, 0.7);
			ivy(leaves, stems, rng, f, u, h, dir, r, depth + 1);
		}
	}
	let _ = start_h;
}
