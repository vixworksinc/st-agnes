//! Decals: graffiti, leak stains, mould, tide-lines, streaks, weeds and the two-tone wall band.

use bevy::{math::Affine2, pbr::NotShadowCaster, prelude::*, render::mesh::PrimitiveTopology};

use super::{
	geometry::decal,
	logic::{in_collapse, BD0, BD1, BREACH_Z0, BREACH_Z1, DOOR_HALF, DROP, FLOOD_FLOOR, SILL, T, X0, X1, Z0, Z1},
	materials::{decal_mat, Scene}
};
use crate::{
	photo,
	textures::{self as tex, Rng},
	world::Builder
};

/// Decals: graffiti, leak stains, mould, flood tide-lines.
pub(super) fn graffiti_text(
	mut b: &mut Builder,
	mut mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	scene: &Scene
) {
	let Scene {
		stain_ms,
		mould_ms,
		tide_img,
		..
	} = scene;
	let sill = SILL;
	let bd0 = BD0;
	let bd1 = BD1;
	// ========================================================================
	// Decals: graffiti, leak stains, mould, flood tide-lines
	// ========================================================================
	let red = Vec3::new(0.62, 0.06, 0.05);
	let black = Vec3::new(0.03, 0.03, 0.03);
	let white = Vec3::new(0.88, 0.88, 0.85);
	for (text, fill, outline, drippy, center, size, normal, seed) in [
		(
			"WAKE UP",
			red,
			Some(black),
			true,
			Vec3::new(3.2, 1.9, Z0),
			Vec2::new(3.0, 1.12),
			Vec3::Z,
			1u32
		),
		(
			"NO ONE LEFT",
			white,
			None,
			true,
			Vec3::new(X1, 2.0, 4.2),
			Vec2::new(4.6, 1.72),
			Vec3::NEG_X,
			2
		),
		(
			"VOID",
			Vec3::new(0.1, 0.25, 0.65),
			Some(white),
			false,
			Vec3::new(-6.75, 1.5, Z1),
			Vec2::new(1.7, 0.64),
			Vec3::NEG_Z,
			3
		),
		(
			"WHO ARE YOU?",
			black,
			None,
			true,
			Vec3::new(-9.0, 1.85, Z0),
			Vec2::new(3.6, 1.35),
			Vec3::Z,
			4
		),
		(
			"GET OUT",
			red,
			None,
			true,
			Vec3::new(X1, 1.6, -4.5),
			Vec2::new(3.2, 1.2),
			Vec3::NEG_X,
			5
		),
		(
			"<--",
			Vec3::new(0.85, 0.45, 0.05),
			None,
			true,
			Vec3::new(10.0, 1.5, -0.85),
			Vec2::new(1.4, 0.52),
			Vec3::Z,
			6
		),
		(
			"RIP",
			Vec3::new(0.85, 0.75, 0.1),
			Some(black),
			false,
			Vec3::new(6.0, 1.6, 3.25),
			Vec2::new(0.48, 0.18),
			Vec3::NEG_Z,
			7
		),
		(
			"SEE YOU",
			black,
			None,
			false,
			Vec3::new(X0, 1.4, 6.0),
			Vec2::new(2.4, 0.9),
			Vec3::X,
			8
		)
	] {
		let image = images.add(tex::graffiti(text, fill, outline, drippy, 1.0, 500 + seed));
		let m = decal_mat(&mut mats, image, 0.55);
		decal(&mut b, &m, center, size, normal, 0.0);
	}
	// Leak stains under every window and down from the ceiling.
	for (i, cx) in [-9.0f32, -4.5, 0.0, 9.0].iter().enumerate() {
		decal(
			&mut b,
			&stain_ms[i % 3],
			Vec3::new(*cx + rng.range(-0.4, 0.4), sill - 0.55, Z1),
			Vec2::new(1.3, 1.6),
			Vec3::NEG_Z,
			0.0
		);
	}
	for (p, n, s) in [
		(Vec3::new(X1, 2.6, 6.5), Vec3::NEG_X, 1.6),
		(Vec3::new(X1, 2.5, -6.0), Vec3::NEG_X, 2.0),
		(Vec3::new(8.0, 2.5, Z0), Vec3::Z, 1.8),
		(Vec3::new(-11.0, 2.6, Z0), Vec3::Z, 1.6),
		(Vec3::new(X0, 2.6, -5.0), Vec3::X, 1.7),
		(Vec3::new(-4.0, 2.7, Z0), Vec3::Z, 1.4),
		(Vec3::new(-6.15, 2.4, -7.0), Vec3::NEG_X, 1.5)
	] {
		decal(
			&mut b,
			&stain_ms[(rng.f() * 3.0) as usize % 3],
			p,
			Vec2::new(s * 0.6, s),
			n,
			0.0
		);
	}
	// Ceiling-tile leak stain on the slab under the hole edge, and mould in the damp corners.
	for (p, n, s) in [
		(Vec3::new(X1, 0.5, -7.5), Vec3::NEG_X, 1.2),
		(Vec3::new(11.5, 0.6, Z0), Vec3::Z, 1.4),
		(Vec3::new(5.15, 0.5, -7.2), Vec3::X, 1.1),
		(Vec3::new(-11.4, 0.4, Z0), Vec3::Z, 1.0),
		(Vec3::new(X0, 2.9, -7.4), Vec3::X, 0.9),
		(Vec3::new(X1, 0.35, 7.5), Vec3::NEG_X, 0.9),
		(Vec3::new(-2.0, 0.35, Z1), Vec3::NEG_Z, 1.0),
		(Vec3::new(5.6, 3.3, Z0), Vec3::Z, 1.2)
	] {
		decal(
			&mut b,
			&mould_ms[(rng.f() * 2.0) as usize % 2],
			p,
			Vec2::splat(s),
			n,
			0.0
		);
	}
	// Tide-lines round the flooded room.
	let tide = |b: &mut Builder, mats: &mut Assets<StandardMaterial>, center: Vec3, len: f32, n: Vec3| {
		let m = mats.add(StandardMaterial {
			base_color_texture: Some(tide_img.clone()),
			alpha_mode: AlphaMode::Blend,
			perceptual_roughness: 0.6,
			uv_transform: Affine2::from_scale(Vec2::new(len / 2.5, 1.0)),
			..default()
		});
		decal(b, &m, center, Vec2::new(len, 1.1), n, 0.0);
	};
	let ty = FLOOD_FLOOR + 0.55;
	tide(
		&mut b,
		&mut mats,
		Vec3::new((5.15 + X1) / 2.0, ty, Z0),
		X1 - 5.15,
		Vec3::Z
	);
	tide(
		&mut b,
		&mut mats,
		Vec3::new(X1, ty, (Z0 - 1.15) / 2.0),
		-1.15 - Z0,
		Vec3::NEG_X
	);
	tide(
		&mut b,
		&mut mats,
		Vec3::new(5.15, ty, (Z0 - 1.15) / 2.0),
		-1.15 - Z0,
		Vec3::X
	);
	tide(
		&mut b,
		&mut mats,
		Vec3::new((5.15 + bd0) / 2.0, ty, -1.15),
		bd0 - 5.15,
		Vec3::NEG_Z
	);
	tide(
		&mut b,
		&mut mats,
		Vec3::new((bd1 + X1) / 2.0, ty, -1.15),
		X1 - bd1,
		Vec3::NEG_Z
	);
}

/// Big colourful pieces and small tags all over.
pub(super) fn graffiti_art(
	mut b: &mut Builder,
	mut mats: &mut Assets<StandardMaterial>,
	mut images: &mut Assets<Image>,
	rng: &mut Rng
) {
	// Big colourful pieces. Images dropped into assets/graffiti/ take these walls first.
	let mut own = photo::user_graffiti().into_iter();
	let own_decal = |b: &mut Builder,
	                 mats: &mut Assets<StandardMaterial>,
	                 images: &mut Assets<Image>,
	                 img: Image,
	                 center: Vec3,
	                 room: Vec2,
	                 normal: Vec3| {
		let aspect = img.width() as f32 / img.height().max(1) as f32;
		let mut size = Vec2::new(room.y * 1.2 * aspect, room.y * 1.2);
		if size.x > room.x * 1.15 {
			size *= room.x * 1.15 / size.x;
		}
		let m = decal_mat(mats, images.add(img), 0.5);
		decal(b, &m, center, size, normal, 0.0);
	};
	for (text, top, bottom, outline, center, size, normal, seed) in [
		(
			"ECHO",
			Vec3::new(0.35, 0.9, 0.95),
			Vec3::new(0.05, 0.3, 0.8),
			Vec3::new(0.03, 0.05, 0.15),
			Vec3::new(X0, 1.25, 5.9),
			Vec2::new(3.8, 1.48),
			Vec3::X,
			11u32
		),
		(
			"LOST",
			Vec3::new(1.0, 0.88, 0.2),
			Vec3::new(0.95, 0.4, 0.05),
			Vec3::new(0.2, 0.05, 0.25),
			Vec3::new(-3.8, 1.3, Z0),
			Vec2::new(3.6, 1.4),
			Vec3::Z,
			12
		),
		(
			"RUST",
			Vec3::new(0.5, 0.95, 0.4),
			Vec3::new(0.05, 0.55, 0.45),
			Vec3::new(0.02, 0.02, 0.02),
			Vec3::new(-7.3, 1.2, -1.85),
			Vec2::new(2.4, 0.94),
			Vec3::Z,
			13
		),
		(
			"DUST",
			Vec3::new(1.0, 0.45, 0.75),
			Vec3::new(0.5, 0.1, 0.55),
			Vec3::new(0.05, 0.02, 0.08),
			Vec3::new(X1, 0.9, 1.5),
			Vec2::new(3.0, 1.17),
			Vec3::NEG_X,
			14
		)
	] {
		if let Some((name, img)) = own.next() {
			info!("graffiti: {name}");
			own_decal(&mut b, &mut mats, &mut images, img, center, size, normal);
			continue;
		}
		let image = images.add(tex::graffiti_piece(
			text,
			top,
			bottom,
			outline,
			Vec3::new(0.05, 0.04, 0.06),
			700 + seed
		));
		let m = decal_mat(&mut mats, image, 0.5);
		decal(&mut b, &m, center, size, normal, 0.0);
	}
	// Small tags all over.
	let letters: Vec<char> = "ABCDEKLMNOPRSTUVWXY".chars().collect();
	let palette = [
		Vec3::new(0.03, 0.03, 0.03),
		Vec3::new(0.03, 0.03, 0.03),
		Vec3::new(0.9, 0.9, 0.88),
		Vec3::new(0.7, 0.08, 0.06),
		Vec3::new(0.1, 0.3, 0.8),
		Vec3::new(0.6, 0.62, 0.65),
		Vec3::new(0.1, 0.55, 0.2),
		Vec3::new(0.95, 0.8, 0.1)
	];
	let tag_spots: Vec<(Vec3, Vec3)> = (0..34)
		.map(|_| match (rng.f() * 6.0) as i32 {
			0 => (Vec3::new(rng.range(-5.5, 4.6), rng.range(0.4, 2.6), Z0), Vec3::Z),
			1 => (Vec3::new(X1, rng.range(0.4, 2.8), rng.range(-0.4, 7.6)), Vec3::NEG_X),
			2 => (Vec3::new(X0, rng.range(0.4, 2.8), rng.range(4.2, 7.6)), Vec3::X),
			3 => (Vec3::new(rng.range(-11.5, -6.5), rng.range(0.4, 2.6), Z0), Vec3::Z),
			4 => (Vec3::new(rng.range(9.0, 11.7), rng.range(0.4, 2.0), -0.85), Vec3::Z),
			_ => {
				let piers = [-10.8f32, -6.75, -2.25, 2.25, 6.75, 10.9];
				(
					Vec3::new(
						piers[(rng.f() * 6.0) as usize % 6] + rng.range(-0.4, 0.4),
						rng.range(0.5, 2.8),
						Z1
					),
					Vec3::NEG_Z
				)
			}
		})
		.collect();
	for (i, (p, n)) in tag_spots.into_iter().enumerate() {
		let len = 2 + (rng.f() * 4.0) as usize;
		// Extra images of your own replace tags, about 1.5 m wide.
		if let Some((name, img)) = own.next() {
			info!("graffiti: {name}");
			let p = Vec3::new(p.x, p.y.max(1.1), p.z);
			own_decal(&mut b, &mut mats, &mut images, img, p, Vec2::new(1.6, 1.0), n);
			continue;
		}
		let word: String = (0..len)
			.map(|_| letters[(rng.f() * letters.len() as f32) as usize % letters.len()])
			.collect();
		let color = palette[(rng.f() * palette.len() as f32) as usize % palette.len()];
		let image = images.add(tex::graffiti(
			&word,
			color,
			None,
			rng.chance(0.4),
			rng.range(0.55, 1.0),
			900 + i as u32
		));
		let m = decal_mat(&mut mats, image, 0.55);
		let w = rng.range(0.5, 1.4);
		decal(&mut b, &m, p, Vec2::new(w, w * 0.375), n, rng.range(-0.12, 0.12));
	}
}

/// Water streaks down the walls, and weeds pushing through cracks.
pub(super) fn streaks_and_weeds(
	mut b: &mut Builder,
	mut mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	mut rng: &mut Rng
) {
	let door_half = DOOR_HALF;
	let breach_z0 = BREACH_Z0;
	let breach_z1 = BREACH_Z1;
	let bd1 = BD1;
	// Dark water runs from the ceiling line down the walls.
	let streak_img = images.add(tex::wall_streaks(66));
	let streaks =
		|b: &mut Builder, mats: &mut Assets<StandardMaterial>, a: f32, bb: f32, fixed: f32, along_x: bool, n: Vec3| {
			let len = bb - a;
			let m = mats.add(StandardMaterial {
				base_color_texture: Some(streak_img.clone()),
				alpha_mode: AlphaMode::Blend,
				perceptual_roughness: 0.75,
				uv_transform: Affine2::from_scale(Vec2::new(len / 3.0, 1.0)),
				..default()
			});
			let c = if along_x {
				Vec3::new((a + bb) / 2.0, DROP - 1.4, fixed)
			} else {
				Vec3::new(fixed, DROP - 1.4, (a + bb) / 2.0)
			};
			decal(b, &m, c, Vec2::new(len, 2.8), n, 0.0);
		};
	streaks(&mut b, &mut mats, -5.85, -door_half, Z0, true, Vec3::Z);
	streaks(&mut b, &mut mats, door_half, 4.85, Z0, true, Vec3::Z);
	streaks(&mut b, &mut mats, -0.85, Z1, X1, false, Vec3::NEG_X);
	streaks(&mut b, &mut mats, breach_z1, Z1, X0, false, Vec3::X);
	streaks(&mut b, &mut mats, -1.85, breach_z0, X0, false, Vec3::X);
	streaks(&mut b, &mut mats, X0, -6.15, Z0, true, Vec3::Z);
	streaks(&mut b, &mut mats, Z0, -2.15, X0, false, Vec3::X);
	streaks(&mut b, &mut mats, 5.15, X1, Z0, true, Vec3::Z);
	streaks(&mut b, &mut mats, Z0, -1.15, X1, false, Vec3::NEG_X);
	streaks(&mut b, &mut mats, bd1, X1, -0.85, true, Vec3::Z);

	// Weeds pushing through cracks, by the smashed window, and outside.
	let weed_ms = [
		mats.add(StandardMaterial {
			base_color: Color::srgb(0.28, 0.42, 0.12),
			perceptual_roughness: 0.7,
			cull_mode: None,
			double_sided: true,
			diffuse_transmission: 0.4,
			..default()
		}),
		mats.add(StandardMaterial {
			base_color: Color::srgb(0.42, 0.45, 0.16),
			perceptual_roughness: 0.7,
			cull_mode: None,
			double_sided: true,
			diffuse_transmission: 0.4,
			..default()
		})
	];
	let mut weed_spots: Vec<(Vec3, f32)> = Vec::new();
	for _ in 0..14 {
		weed_spots.push((
			Vec3::new(rng.range(3.3, 5.6), 0.0, rng.range(7.0, 7.9)),
			rng.range(0.15, 0.45)
		));
	}
	for _ in 0..30 {
		let (x, z) = (rng.range(X0 + 0.5, X1 - 0.5), rng.range(-0.5, Z1 - 0.5));
		if !in_collapse(x, z) {
			weed_spots.push((Vec3::new(x, 0.0, z), rng.range(0.08, 0.25)));
		}
	}
	for _ in 0..120 {
		let side = (rng.f() * 4.0) as i32;
		let p = match side {
			0 => Vec3::new(rng.range(-20.0, 20.0), -0.02, Z1 + T + rng.range(0.05, 3.0)),
			1 => Vec3::new(rng.range(-20.0, 20.0), -0.02, Z0 - T - rng.range(0.05, 3.0)),
			2 => Vec3::new(X0 - T - rng.range(0.05, 3.0), -0.02, rng.range(-12.0, 12.0)),
			_ => Vec3::new(X1 + T + rng.range(0.05, 3.0), -0.02, rng.range(-12.0, 12.0))
		};
		weed_spots.push((p, rng.range(0.2, 0.8)));
	}
	for (p, h) in weed_spots {
		let blades = tex::weed_blades(&mut rng, h);
		let pos: Vec<[f32; 3]> = blades
			.iter()
			.flat_map(|(a, b2, c)| [a.to_array(), b2.to_array(), c.to_array()])
			.collect();
		let mut m = Mesh::new(
			PrimitiveTopology::TriangleList,
			bevy::asset::RenderAssetUsages::default()
		)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos);
		m.compute_flat_normals();
		let wm = weed_ms[(rng.f() * 2.0) as usize % 2].clone();
		b.commands.spawn((
			Mesh3d(b.meshes.add(m)),
			MeshMaterial3d(wm),
			Transform::from_translation(p),
			NotShadowCaster
		));
	}
}

/// A two-tone wall in the hall: a darker painted band below the windows.
pub(super) fn dado_band(
	mut b: &mut Builder,
	scene: &Scene
) {
	let Scene { dado, .. } = scene;
	// ========================================================================
	// A two-tone wall in the hall: a darker painted band below the windows.
	// ========================================================================
	{
		let band = 0.9;
		let strip = |b: &mut Builder, min: Vec3, max: Vec3| {
			let c = (min + max) * 0.5;
			b.piece(c, max - min, Quat::IDENTITY, &dado, c);
		};
		for (x0, x1) in [(X0 + 0.02, 3.35), (5.65, X1 - 0.02)] {
			strip(&mut b, Vec3::new(x0, 0.0, Z1 - 0.012), Vec3::new(x1, band, Z1));
		}
		for (x0, x1) in [(-5.85, -1.6), (1.6, 4.85)] {
			strip(&mut b, Vec3::new(x0, 0.0, Z0), Vec3::new(x1, band, Z0 + 0.012));
		}
		for (z0, z1) in [(-1.85, 0.2), (3.8, Z1 - 0.02)] {
			strip(&mut b, Vec3::new(X0, 0.0, z0), Vec3::new(X0 + 0.012, band, z1));
		}
		strip(
			&mut b,
			Vec3::new(X1 - 0.012, 0.0, -0.85),
			Vec3::new(X1, band, Z1 - 0.02)
		);
	}
}
