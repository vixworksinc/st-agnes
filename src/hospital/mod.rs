//! What makes it read as a hospital from outside: rusted letters across the
//! front, an ambulance bay over the loading door with EMERGENCY on its fascia,
//! a red cross, a cracked car park with dead cars, burnt-out lamp posts, two
//! wrecked ambulances and a blue H sign by the old way in.

mod carpark;
mod font;
mod logic;
pub(crate) mod vehicles;

use bevy::prelude::*;
use carpark::car_park;
use font::letters;
use vehicles::{ambulance, covered_car, junk, Paint};

use crate::{
	textures::Rng,
	world::{Builder, Mat}
};

/// The car park in front of the building (x0, z0, x1, z1): trees stay out of it.
/// Every dead vehicle placed: centre on the ground, yaw, and rough size (width, height, length along local Z).
pub static VEHICLES: std::sync::Mutex<Vec<(Vec3, f32, Vec3)>> = std::sync::Mutex::new(Vec::new());

pub const LOT: (f32, f32, f32, f32) = (-44.0, -34.0, 24.0, -9.0);

/// The rest of the paints: car colours, tarmac, line paint, sign letters and boards.
struct Palette {
	car_paint:   [Handle<StandardMaterial>; 4],
	asphalt:     Handle<StandardMaterial>,
	line:        Handle<StandardMaterial>,
	red_letters: Handle<StandardMaterial>,
	white_board: Handle<StandardMaterial>
}

pub fn build(
	b: &mut Builder,
	assets: &AssetServer,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng,
	rust: &Mat,
	raw: &Mat,
	metal: &Handle<StandardMaterial>,
	gravel: &Mat
) {
	VEHICLES.lock().unwrap().clear();
	let (p, palette) = paints(mats, raw, metal);
	name_letters(b, rust);
	ambulance_bay(b, raw, &palette);
	car_park(b, mats, rng, gravel, &palette);
	place_vehicles(b, assets, rng, &p, rust, &palette);
	lamp_posts(b, &p, metal);
	signposts(b, &p, &palette, metal);
}

/// Every paint the hospital's exterior needs.
fn paints(
	mats: &mut Assets<StandardMaterial>,
	raw: &Mat,
	metal: &Handle<StandardMaterial>
) -> (Paint, Palette) {
	// Paint over the concrete scan, so it comes out grimy, not clean.
	let grime = mats.get(&raw.handle).cloned().unwrap_or_default();
	let paint = |mats: &mut Assets<StandardMaterial>, c: Color, rough: f32| {
		mats.add(StandardMaterial {
			base_color: c,
			perceptual_roughness: rough,
			..grime.clone()
		})
	};
	let p = Paint {
		white:  paint(mats, Color::srgb(1.0, 0.98, 0.9), 0.75),
		red:    paint(mats, Color::srgb(0.75, 0.06, 0.05), 0.7),
		blue:   paint(mats, Color::srgb(0.08, 0.2, 0.75), 0.6),
		glass:  mats.add(StandardMaterial {
			base_color: Color::srgb(0.02, 0.025, 0.03),
			perceptual_roughness: 0.15,
			..default()
		}),
		tyre:   mats.add(StandardMaterial {
			base_color: Color::srgb(0.03, 0.03, 0.03),
			perceptual_roughness: 0.95,
			..default()
		}),
		chrome: metal.clone()
	};
	let car_paint = [
		paint(mats, Color::srgb(0.32, 0.38, 0.45), 0.8),
		paint(mats, Color::srgb(0.5, 0.42, 0.28), 0.8),
		paint(mats, Color::srgb(0.42, 0.12, 0.09), 0.8),
		paint(mats, Color::srgb(0.3, 0.36, 0.28), 0.8)
	];
	let asphalt = paint(mats, Color::srgb(0.32, 0.32, 0.33), 0.95);
	let line = paint(mats, Color::srgb(0.75, 0.73, 0.62), 0.9);
	let red_letters = paint(mats, Color::srgb(0.7, 0.05, 0.04), 0.6);
	let white_board = paint(mats, Color::srgb(0.95, 0.95, 0.92), 0.7);
	(
		p,
		Palette {
			car_paint,
			asphalt,
			line,
			red_letters,
			white_board
		}
	)
}

/// The name across the front, rusted iron letters near the roof.
fn name_letters(
	b: &mut Builder,
	rust: &Mat
) {
	let top = crate::maps::extension::FLOORS as f32 * crate::maps::extension::LEVEL;
	// One letter is gone, one hangs off a single fixing.
	letters(
		b,
		"ST. AGNES HOSPITAL",
		Vec3::new(0.0, top - 2.3, -8.42),
		0.22,
		0.12,
		&rust.handle,
		&|i| match i {
			14 => None,
			4 => Some(0.35),
			_ => Some(0.0)
		}
	);
}

/// The ambulance bay over the loading door, with EMERGENCY on its fascia and a red cross.
fn ambulance_bay(
	b: &mut Builder,
	raw: &Mat,
	palette: &Palette
) {
	let Palette {
		red_letters,
		white_board,
		..
	} = palette;
	let (bz0, bz1, by) = (-8.3, -14.2, 3.85);
	b.wall(Vec3::new(-5.2, by, bz1), Vec3::new(5.2, by + 0.14, bz0), raw);
	for x in [-4.8f32, 4.8] {
		b.wall(
			Vec3::new(x - 0.15, 0.0, bz1 + 0.1),
			Vec3::new(x + 0.15, by, bz1 + 0.4),
			raw
		);
	}
	// The fascia, EMERGENCY in red on what's left of the white.
	b.deco(
		Cuboid::new(10.4, 0.7, 0.12).into(),
		&white_board,
		Transform::from_xyz(0.0, by - 0.2, bz1 - 0.02)
	);
	letters(
		b,
		"EMERGENCY",
		Vec3::new(0.0, by - 0.2, bz1 - 0.1),
		0.075,
		0.03,
		&red_letters,
		&|_| Some(0.0)
	);
	// A red cross on the wall above.
	b.deco(
		Cuboid::new(0.55, 1.8, 0.1).into(),
		&red_letters,
		Transform::from_xyz(0.0, 6.2, -8.36)
	);
	b.deco(
		Cuboid::new(1.8, 0.55, 0.1).into(),
		&red_letters,
		Transform::from_xyz(0.0, 6.2, -8.36)
	);
	// Kerb and painted bay lines.
	b.deco(
		Cuboid::new(10.6, 0.15, 0.3).into(),
		raw_handle(raw),
		Transform::from_xyz(0.0, 0.07, bz1 + 0.15)
	);
}

/// Dead cars, a few still on their wheels, and the two ambulances.
fn place_vehicles(
	b: &mut Builder,
	assets: &AssetServer,
	rng: &mut Rng,
	p: &Paint,
	rust: &Mat,
	palette: &Palette
) {
	let Palette { car_paint, .. } = palette;
	let spots = [
		(-38.7, -12.1, 0.0),
		(-33.5, -12.0, 0.05),
		(-25.7, -12.2, -0.04),
		(-36.1, -22.2, 3.1),
		(-20.5, -22.0, 3.2),
		(-28.2, -17.0, 1.4)
	];
	for (i, (x, z, yaw)) in spots.into_iter().enumerate() {
		let wheels = i % 3 != 2;
		let _ = &car_paint;
		covered_car(b, assets, rng, Vec3::new(x, 0.02, z), yaw, wheels);
		if i % 2 == 0 {
			junk(b, assets, rng, Vec3::new(x, 0.0, z), 2);
		}
	}
	// The two ambulances: one left in its bay with a flat, one slewed across the lot with its doors open.
	ambulance(b, rng, &p, rust, Vec3::new(8.2, 0.0, -14.5), 0.08, 1.0, false);
	ambulance(
		b,
		rng,
		&p,
		rust,
		Vec3::new(-9.5, 0.0, -21.5),
		std::f32::consts::FRAC_PI_2 + 0.12,
		0.0,
		true
	);
	junk(b, assets, rng, Vec3::new(8.2, 0.0, -14.5), 2);
}

/// Lamp posts, every one dead; one bent over.
fn lamp_posts(
	b: &mut Builder,
	p: &Paint,
	metal: &Handle<StandardMaterial>
) {
	for (i, (x, z)) in [
		(-42.0, -18.0),
		(-14.0, -30.0),
		(-14.0, -10.5),
		(18.0, -12.0),
		(18.0, -28.0)
	]
	.into_iter()
	.enumerate()
	{
		let lean = if i == 3 { 0.35 } else { 0.0 };
		let base = Vec3::new(x, 0.0, z);
		let tip = base + Vec3::new(lean * 6.0, 6.5 - lean * 2.0, 0.0);
		b.rod(base, tip, 0.08, metal);
		let arm = tip + Vec3::new(0.0, 0.0, 1.2);
		b.rod(tip, arm, 0.05, metal);
		b.deco(
			Cuboid::new(0.35, 0.14, 0.6).into(),
			&p.tyre,
			Transform::from_translation(arm - Vec3::Y * 0.07)
		);
		b.invisible(base - Vec3::new(0.15, 0.0, 0.15), base + Vec3::new(0.15, 3.0, 0.15));
	}
}

/// A blue H by the way in, and a sign pointing to the ambulance bay.
fn signposts(
	b: &mut Builder,
	p: &Paint,
	palette: &Palette,
	metal: &Handle<StandardMaterial>
) {
	let Palette {
		red_letters,
		white_board,
		..
	} = palette;
	let post = Vec3::new(14.0, 0.0, -24.0);
	b.rod(post, post + Vec3::Y * 3.2, 0.06, metal);
	b.deco(
		Cuboid::new(1.3, 1.3, 0.06).into(),
		&p.blue,
		Transform::from_translation(post + Vec3::new(0.0, 3.6, -0.06))
	);
	letters(
		b,
		"H",
		post + Vec3::new(0.0, 3.6, -0.1),
		0.13,
		0.03,
		&white_board,
		&|_| Some(0.0)
	);
	b.invisible(post - Vec3::new(0.12, 0.0, 0.12), post + Vec3::new(0.12, 3.0, 0.12));
	let post2 = Vec3::new(12.0, 0.0, -18.0);
	for dx in [-1.1f32, 1.1] {
		b.rod(post2 + Vec3::X * dx, post2 + Vec3::new(dx, 2.2, 0.0), 0.04, metal);
	}
	b.deco(
		Cuboid::new(2.9, 0.55, 0.05).into(),
		&white_board,
		Transform::from_translation(post2 + Vec3::new(0.0, 2.25, -0.05)).with_rotation(Quat::IDENTITY)
	);
	letters(
		b,
		"EMERGENCY",
		post2 + Vec3::new(0.0, 2.25, -0.09),
		0.045,
		0.02,
		&red_letters,
		&|_| Some(0.0)
	);
	b.invisible(post2 - Vec3::new(1.2, 0.0, 0.1), post2 + Vec3::new(1.2, 2.0, 0.1));
}

fn raw_handle(m: &Mat) -> &Handle<StandardMaterial> {
	&m.handle
}
