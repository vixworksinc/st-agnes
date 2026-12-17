//! Dressing for the south windows: frames, glass, boards and what is left of them.

use bevy::prelude::*;

use super::logic::{WindowStyle, Z1};
use crate::{
	textures::Rng,
	world::{Builder, Mat}
};

/// Frames, glass, boards for one south window.
#[allow(clippy::too_many_arguments)]
pub(super) fn window_dressing(
	b: &mut Builder,
	rng: &mut Rng,
	cx: f32,
	half: f32,
	sill: f32,
	head: f32,
	style: WindowStyle,
	rust: &Mat,
	wood: &Mat,
	glass: &Handle<StandardMaterial>,
	rebar: &Handle<StandardMaterial>
) {
	match style {
		WindowStyle::Glazed | WindowStyle::Shards | WindowStyle::Bent => {
			glazed_window(b, rng, cx, half, sill, head, style, rust, glass, rebar)
		}
		WindowStyle::Boarded => boarded_window(b, rng, cx, half, sill, head, wood),
		WindowStyle::Smashed => smashed_window(b, cx, half, head, rust, rebar)
	}
}

/// A frame with mullions and a transom; whole panes when glazed (some missing), corner shards otherwise.
#[allow(clippy::too_many_arguments)]
fn glazed_window(
	b: &mut Builder,
	rng: &mut Rng,
	cx: f32,
	half: f32,
	sill: f32,
	head: f32,
	style: WindowStyle,
	rust: &Mat,
	glass: &Handle<StandardMaterial>,
	rebar: &Handle<StandardMaterial>
) {
	let z = Z1 + 0.08;
	let w = half * 2.0;
	let h = head - sill;
	let bar = 0.045;
	let frame = |b: &mut Builder, center: Vec3, size: Vec3, rot: Quat| {
		b.piece(center, size, rot, rust, center);
	};
	frame(
		b,
		Vec3::new(cx, sill + bar / 2.0, z),
		Vec3::new(w, bar, bar),
		Quat::IDENTITY
	);
	frame(
		b,
		Vec3::new(cx, head - bar / 2.0, z),
		Vec3::new(w, bar, bar),
		Quat::IDENTITY
	);
	frame(
		b,
		Vec3::new(cx - half + bar / 2.0, (sill + head) / 2.0, z),
		Vec3::new(bar, h, bar),
		Quat::IDENTITY
	);
	frame(
		b,
		Vec3::new(cx + half - bar / 2.0, (sill + head) / 2.0, z),
		Vec3::new(bar, h, bar),
		Quat::IDENTITY
	);
	let transom = sill + h * 0.62;
	for i in 1..3 {
		let x = cx - half + w * i as f32 / 3.0;
		if style == WindowStyle::Bent && i == 2 {
			// Mullion torn loose and bent inward.
			b.polyline(
				&[
					Vec3::new(x, head, z),
					Vec3::new(x + 0.1, transom, z - 0.35),
					Vec3::new(x - 0.2, sill + 0.4, z - 0.6)
				],
				0.02,
				rebar
			);
		} else {
			frame(
				b,
				Vec3::new(x, (sill + head) / 2.0, z),
				Vec3::new(0.03, h, 0.035),
				Quat::IDENTITY
			);
		}
	}
	if style == WindowStyle::Bent {
		frame(
			b,
			Vec3::new(cx - half * 0.5, transom - 0.12, z - 0.06),
			Vec3::new(w * 0.55, 0.03, 0.035),
			Quat::from_rotation_z(-0.2)
		);
	} else {
		frame(b, Vec3::new(cx, transom, z), Vec3::new(w, 0.03, 0.035), Quat::IDENTITY);
	}
	// Glass: whole panes when glazed (some missing), corner shards otherwise.
	let (pw, rows) = (w / 3.0, [(sill, transom), (transom, head)]);
	for i in 0..3 {
		for (r, (y0, y1)) in rows.iter().enumerate() {
			let px0 = cx - half + pw * i as f32;
			let keep = match style {
				WindowStyle::Glazed => !(i == 1 && r == 0) && !(i == 2 && r == 1),
				_ => false
			};
			if keep {
				b.deco(
					Cuboid::new(pw - 0.04, y1 - y0 - 0.04, 0.006).into(),
					glass,
					Transform::from_xyz(px0 + pw / 2.0, (y0 + y1) / 2.0, z)
				);
			} else if style != WindowStyle::Bent || rng.chance(0.4) {
				for _ in 0..2 {
					let corner = Vec3::new(
						if rng.chance(0.5) { px0 + 0.02 } else { px0 + pw - 0.02 },
						if rng.chance(0.5) { y0 + 0.02 } else { y1 - 0.02 },
						z
					);
					let sx = if corner.x < px0 + pw / 2.0 { 1.0 } else { -1.0 };
					let sy = if corner.y < (y0 + y1) / 2.0 { 1.0 } else { -1.0 };
					let tri = Triangle3d::new(
						Vec3::ZERO,
						Vec3::new(sx * rng.range(0.1, pw * 0.7), 0.0, 0.0),
						Vec3::new(sx * rng.range(0.0, 0.1), sy * rng.range(0.15, (y1 - y0) * 0.8), 0.0)
					);
					b.deco(tri.into(), glass, Transform::from_translation(corner));
				}
			}
		}
	}
}

/// Boards nailed across the opening, one hanging loose.
fn boarded_window(
	b: &mut Builder,
	rng: &mut Rng,
	cx: f32,
	half: f32,
	sill: f32,
	head: f32,
	wood: &Mat
) {
	let w = half * 2.0;
	let zb = Z1 - 0.03;
	let mut y = sill + 0.08;
	let mut k = 0;
	while y < head - 0.1 {
		let ph = 0.19;
		if k == 3 {
			// One board has come loose and hangs off a single nail.
			let pivot = Vec3::new(cx - half - 0.05, y + ph / 2.0, zb);
			let rot = Quat::from_rotation_z(-1.1);
			b.piece(
				pivot + rot * Vec3::new(w * 0.5 + 0.1, 0.0, 0.0),
				Vec3::new(w + 0.2, ph, 0.025),
				rot,
				wood,
				Vec3::new(0.0, y, 0.0)
			);
		} else {
			let tilt = rng.range(-0.03, 0.03);
			b.piece(
				Vec3::new(cx, y + ph / 2.0, zb),
				Vec3::new(w + 0.3, ph, 0.025),
				Quat::from_rotation_z(tilt),
				wood,
				Vec3::new(0.0, y * 3.0, 0.0)
			);
		}
		y += ph + rng.range(0.07, 0.16);
		k += 1;
	}
}

/// The frame torn out: one twisted piece left hanging from the head.
fn smashed_window(
	b: &mut Builder,
	cx: f32,
	half: f32,
	head: f32,
	rust: &Mat,
	rebar: &Handle<StandardMaterial>
) {
	let z = Z1 + 0.08;
	let bar = 0.045;
	let frame = |b: &mut Builder, center: Vec3, size: Vec3, rot: Quat| {
		b.piece(center, size, rot, rust, center);
	};
	// Frame torn out: one twisted piece left hanging from the head.
	b.polyline(
		&[
			Vec3::new(cx - half + 0.1, head, z),
			Vec3::new(cx - 0.2, head - 0.5, z - 0.3),
			Vec3::new(cx - 0.4, head - 1.3, z - 0.2)
		],
		0.022,
		rebar
	);
	frame(
		b,
		Vec3::new(cx + 0.5, 0.06, 6.9),
		Vec3::new(1.4, bar, bar),
		Quat::from_rotation_y(0.7)
	);
}
