//! What makes it read as a hospital from outside: rusted letters across the
//! front, an ambulance bay over the loading door with EMERGENCY on its fascia,
//! a red cross, a cracked car park with dead cars, burnt-out lamp posts, two
//! wrecked ambulances and a blue H sign by the old way in.
//!
//! All of that is data (`assets/maps/hospital/*.ron`, starting at `hospital.ron`). Rust cracks the
//! car park's concrete (`carpark.rs`) and keeps `VEHICLES` for the vegetation, from the data's `vehicle` marks.

mod carpark;
mod carpark_dress;
mod font;
#[cfg(test)]
pub(crate) mod golden;
mod logic;

use std::collections::HashMap;

use bevy::prelude::*;
use carpark::car_park;
pub use carpark_dress::dress as car_park_dress;
pub(crate) use font::letter_boxes;

use crate::{
	maps::data::{self, Host},
	textures::Rng,
	world::{Builder, Mat}
};

/// The car park in front of the building (x0, z0, x1, z1): trees stay out of it.
/// Every dead vehicle placed: centre on the ground, yaw, and rough size (width, height, length along local Z).
pub static VEHICLES: std::sync::Mutex<Vec<(Vec3, f32, Vec3)>> = std::sync::Mutex::new(Vec::new());

pub const LOT: (f32, f32, f32, f32) = (-44.0, -34.0, 24.0, -9.0);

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
	// The files use no texture that needs the image store (only the built-in grid does).
	let mut no_images = Assets::<Image>::default();
	let built = {
		let mut host = Host {
			mats: &mut *mats,
			images: &mut no_images,
			assets,
			lib: HashMap::from([
				("rust".to_string(), rust.clone()),
				("raw".to_string(), raw.clone()),
				("gravel".to_string(), gravel.clone()),
				(
					"metal".to_string(),
					Mat {
						handle: metal.clone(),
						tile:   1.0
					}
				)
			])
		};
		data::build_area(b, &mut host, &data::maps_dir(), "hospital/hospital.ron").unwrap_or_default()
	};
	*VEHICLES.lock().unwrap() = built
		.marks
		.iter()
		.filter(|m| m.tag == "vehicle")
		.map(|m| (m.at, m.yaw_deg.to_radians(), m.size))
		.collect();
	if let (Some(concrete), Some(crack), Some(soil)) = (
		built.mats.get("concrete"),
		built.mats.get("crack"),
		built.mats.get("soil")
	) {
		if let Some(wear) = crate::outside::scatter::load("hospital/scatter.ron") {
			car_park(b, rng, concrete, &crack.handle, &soil.handle, &wear);
		}
	}
}

/// The hospital's exterior built with stand-in materials (known colours and tiles) and a fixed seed.
#[cfg(test)]
mod tests {
	use super::*;
	use crate::maps::data::testutil::*;

	#[test]
	fn exterior_matches_the_golden_dump() {
		let mut app = test_app();
		run(
			&mut app,
			|mut commands: Commands,
			 mut meshes: ResMut<Assets<Mesh>>,
			 mut mats: ResMut<Assets<StandardMaterial>>,
			 assets: Res<AssetServer>,
			 mut colliders: ResMut<crate::world::Colliders>| {
				let mut m = |r: f32, g: f32, tile: f32| Mat {
					handle: mats.add(StandardMaterial {
						base_color: Color::srgb(r, g, 0.3),
						..default()
					}),
					tile
				};
				let (rust, raw, gravel) = (m(0.6, 0.3, 2.0), m(0.5, 0.5, 2.5), m(0.4, 0.45, 3.0));
				let metal = mats.add(StandardMaterial {
					base_color: Color::srgb(0.9, 0.9, 0.9),
					metallic: 1.0,
					..default()
				});
				let mut b = Builder {
					commands:  &mut commands,
					meshes:    &mut meshes,
					colliders: &mut colliders.0
				};
				let mut rng = Rng::new(7);
				build(&mut b, &assets, &mut mats, &mut rng, &rust, &raw, &metal, &gravel);
			}
		);
		golden::check_golden("hospital", &golden::flat_dump(&mut app));
	}

	/// Build `files` (first is the root) with a host material `raw` of known properties; returns what it
	/// built and a dump of the world.
	fn build_data(files: &[(&str, &str)]) -> (data::Built, String) {
		use crate::maps::data::{parse, validate};
		let src = parse::MemSource(files.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect());
		let (set, errs) = parse::load(&src, files[0].0);
		assert!(errs.is_empty(), "{errs:?}");
		let errs = validate::validate(&set, &["raw".to_string()].into_iter().collect());
		assert!(errs.is_empty(), "{errs:?}");
		let mut app = test_app();
		let set = std::sync::Arc::new(set);
		let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
		let (set2, slot2) = (set.clone(), slot.clone());
		run(
			&mut app,
			move |mut commands: Commands,
			      mut meshes: ResMut<Assets<Mesh>>,
			      mut mats: ResMut<Assets<StandardMaterial>>,
			      mut images: ResMut<Assets<Image>>,
			      assets: Res<AssetServer>,
			      mut colliders: ResMut<crate::world::Colliders>| {
				let raw = Mat {
					handle: mats.add(StandardMaterial {
						base_color: Color::srgb(0.5, 0.5, 0.5),
						perceptual_roughness: 0.77,
						metallic: 0.4,
						..default()
					}),
					tile:   2.0
				};
				let mut b = Builder {
					commands:  &mut commands,
					meshes:    &mut meshes,
					colliders: &mut colliders.0
				};
				let mut host = Host {
					mats:   &mut mats,
					images: &mut images,
					assets: &assets,
					lib:    HashMap::from([("raw".to_string(), raw)])
				};
				*slot2.lock().unwrap() = Some(data::build::build(&mut b, &mut host, &set2));
			}
		);
		let built = slot.lock().unwrap().take().unwrap();
		(built, golden::flat_dump(&mut app))
	}

	#[test]
	fn text_draws_block_letters_and_honours_skip_and_tilt() {
		// "H" is 13 bars: six rows of two uprights and the one bar across.
		let one = r#"(materials: {"m": (color: (1, 1, 1))}, items: [Text(text: "H", at: (0, 5, 0), px: 0.1, depth: 0.02, mat: "m")])"#;
		let (built, dump) = build_data(&[("a.ron", one)]);
		assert!(built.errors.is_empty(), "{:?}", built.errors);
		assert_eq!(dump.lines().filter(|l| l.starts_with("mesh")).count(), 13);
		// A second letter that fell off adds nothing; a tilted one is turned.
		let two = r#"(materials: {"m": (color: (1, 1, 1))}, items: [Text(text: "HH", at: (0, 5, 0), px: 0.1, depth: 0.02, mat: "m", skip: [1], tilt: {0: 90})])"#;
		let (_, dump) = build_data(&[("a.ron", two)]);
		assert_eq!(dump.lines().filter(|l| l.starts_with("mesh")).count(), 13);
		assert!(dump
			.lines()
			.all(|l| !l.starts_with("mesh") || !l.contains("r=(0.000 0.000 0.000 1.000)")));
	}

	#[test]
	fn part_and_mark_and_base_material() {
		let (built, dump) = build_data(&[(
			"a.ron",
			r#"(
				materials: { "paint": (base: "raw", color: (1, 0, 0), rough: 0.2), "keep": (base: "raw", color: (0, 1, 0), keep_rough: true) },
				items: [
					Part(model: "old_tyre", mesh: 2, material: 1, at: (1, 2, 3), rot: (90, 0, 0)),
					Group(at: (10, 0, 0), yaw: 90, items: [Mark(tag: "car", at: (1, 0, 0), yaw: 10, size: (1, 2, 3))]),
					Deco(shape: Prism(0.4, 0.1, 8), at: (0, 0, 0), mat: "paint"),
					Deco(shape: Cuboid((1, 1, 1)), at: (0, 0, 0), mat: "keep"),
				]
			)"#
		)]);
		assert!(built.errors.is_empty(), "{:?}", built.errors);
		// The part names a primitive and a material of the model's file.
		assert!(
			dump.contains("asset(models/old_tyre/old_tyre.gltf#Mesh2/Primitive0)"),
			"{dump}"
		);
		assert!(
			dump.contains("matasset(models/old_tyre/old_tyre.gltf#Material1/std)"),
			"{dump}"
		);
		// The mark is carried through its group's placement (yaw 90 turns +X to -Z).
		let m = &built.marks[0];
		assert_eq!(m.tag, "car");
		assert!((m.at - Vec3::new(10.0, 0.0, -1.0)).length() < 1e-4, "{:?}", m.at);
		assert!((m.yaw_deg - 100.0).abs() < 1e-3, "{}", m.yaw_deg);
		assert_eq!(m.size, Vec3::new(1.0, 2.0, 3.0));
		// A repainted host material takes the new colour and roughness but keeps the rest (metallic 0.4);
		// `keep_rough` keeps the roughness too.
		assert!(
			dump.contains("mat(color=(1.000 0.000 0.000 1.000) rough=0.200 metal=0.400"),
			"{dump}"
		);
		assert!(
			dump.contains("mat(color=(0.000 1.000 0.000 1.000) rough=0.770 metal=0.400"),
			"{dump}"
		);
		assert!(built.mats.contains_key("paint") && built.mats.contains_key("raw"));
	}

	#[test]
	fn the_extensions_are_checked() {
		use crate::maps::data::{parse, validate};
		let check = |body: &str| {
			let src = parse::MemSource(
				[(
					"a.ron".to_string(),
					format!(r#"(materials: {{"m": (color: (1, 1, 1))}}, items: [{body}])"#)
				)]
				.into_iter()
				.collect()
			);
			let (set, mut errs) = parse::load(&src, "a.ron");
			errs.extend(validate::validate(&set, &["raw".to_string()].into_iter().collect()));
			errs.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")
		};
		assert!(
			check(r#"Text(text: "AB", at: (0,0,0), px: 0.1, depth: 0.1, mat: "m", skip: [2])"#)
				.contains("past the end")
		);
		assert!(check(r#"Text(text: "", at: (0,0,0), px: 0.1, depth: 0.1, mat: "m")"#).contains("empty"));
		assert!(check(r#"Deco(shape: Prism(1, 1, 2), at: (0,0,0), mat: "m")"#).contains("3 sides"));
		assert!(check(r#"Part(model: " ", mesh: 0, material: 0, at: (0,0,0))"#).contains("model"));
		assert!(check(r#"Mark(tag: "", at: (0,0,0))"#).contains("tag"));
		let bad_base = parse::MemSource(
			[(
				"a.ron".to_string(),
				r#"(materials: {"p": (base: "rwa", color: (1, 1, 1))})"#.to_string()
			)]
			.into_iter()
			.collect()
		);
		let (set, _) = parse::load(&bad_base, "a.ron");
		let errs = validate::validate(&set, &["raw".to_string()].into_iter().collect());
		assert!(errs.iter().any(|e| e.to_string().contains("raw")), "{errs:?}");
	}
}
