//! The 3D objects: a sheet, a folded newspaper, a book, a photograph, a poster.
//! Each is a few thin meshes with a PBR paper material (pale, rough, a little
//! reflectance) so the torch beam picks it out; the lit monitor's note also glows a
//! little. The only help to find one is the usual prompt when you look at it.

use std::f32::consts::FRAC_PI_2;

use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, prelude::*, render::render_resource::Extent3d, render::render_resource::TextureDimension, render::render_resource::TextureFormat};

use super::{
	catalogue::{Kind, Readable, Surface},
	image_gen::{seed_of, Raster},
	paper,
	place::Placement
};
use crate::{
	interact::{Action, Interactable},
	story::StoryAction,
	world::Aabb
};

/// Size on the floor in metres (width, height).
pub fn size_of(kind: Kind) -> Vec2 {
	match kind {
		Kind::Paper | Kind::Memo | Kind::Chart | Kind::Report => Vec2::new(0.21, 0.297),
		Kind::Note => Vec2::new(0.12, 0.14),
		Kind::Letter | Kind::Diary => Vec2::new(0.17, 0.23),
		Kind::Newspaper => Vec2::new(0.30, 0.40),
		Kind::Magazine => Vec2::new(0.21, 0.28),
		Kind::Book => Vec2::new(0.17, 0.24),
		Kind::Map => Vec2::new(0.32, 0.23),
		Kind::Photo => Vec2::new(0.15, 0.105),
		Kind::Polaroid => Vec2::new(0.09, 0.11),
		Kind::Evidence => Vec2::new(0.2, 0.15),
		Kind::Poster => Vec2::new(0.30, 0.42),
		Kind::Xray => Vec2::new(0.30, 0.38)
	}
}

pub fn prompt(kind: Kind) -> String {
	match kind {
		Kind::Photo | Kind::Polaroid | Kind::Evidence | Kind::Xray | Kind::Map => {
			format!("Look at the {}", kind.noun())
		}
		Kind::Book => "Open the book".into(),
		_ => format!("Read the {}", kind.noun())
	}
}

pub fn image_of(r: Raster) -> Image {
	Image::new(
		Extent3d {
			width:                 r.w as u32,
			height:                r.h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		r.to_rgba(),
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD
	)
}

fn paper_material(
	mats: &mut Assets<StandardMaterial>,
	tex: Handle<Image>,
	glow: bool
) -> Handle<StandardMaterial> {
	mats.add(StandardMaterial {
		base_color_texture: Some(tex.clone()),
		perceptual_roughness: 0.82,
		reflectance: 0.38,
		double_sided: true,
		cull_mode: None,
		emissive: if glow {
			LinearRgba::rgb(55.0, 70.0, 55.0)
		} else {
			LinearRgba::BLACK
		},
		emissive_texture: if glow { Some(tex) } else { None },
		..default()
	})
}

fn plain(
	mats: &mut Assets<StandardMaterial>,
	c: Color,
	rough: f32
) -> Handle<StandardMaterial> {
	mats.add(StandardMaterial {
		base_color: c,
		perceptual_roughness: rough,
		reflectance: 0.3,
		..default()
	})
}

/// Spawn item `p.index` of the catalogue.
pub fn spawn_item(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	r: &Readable,
	p: &Placement
) {
	let size = size_of(r.kind);
	let seed = seed_of(&r.id);
	let image = r.pages.iter().find_map(|pg| pg.image.as_deref());
	let (tw, th) = (((size.x * 520.0) as usize).max(64), ((size.y * 520.0) as usize).max(64));
	let tex = images.add(image_of(paper::object_texture(r.kind, image, tw, th, seed)));
	let paper_m = paper_material(mats, tex, r.glow);

	let wall = p.surface == Surface::Wall;
	let rot = if wall {
		Quat::from_rotation_y(p.yaw) * Quat::from_rotation_z(((seed % 100) as f32 / 100.0 - 0.5) * 0.12)
	} else {
		Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(-FRAC_PI_2)
	};
	let normal = if wall { p.normal() } else { Vec3::Y };
	let root = commands
		.spawn((
			Transform::from_translation(p.pos + normal * 0.002).with_rotation(rot),
			Visibility::default()
		))
		.id();

	match r.kind {
		Kind::Book => {
			// A closed book lying flat: cover, page block, spine.
			let cover = Color::srgb(
				0.18 + (seed % 5) as f32 * 0.07,
				0.1 + (seed >> 3) as f32 % 4.0 * 0.04,
				0.1 + (seed >> 5) as f32 % 3.0 * 0.05
			);
			let (w, h, t) = (size.x, size.y, 0.035);
			let cover_m = plain(mats, cover, 0.7);
			let page_m = plain(mats, Color::srgb(0.88, 0.84, 0.7), 0.9);
			commands.entity(root).with_children(|c| {
				// In the flat frame (rotated about X by -90): local z is "up".
				c.spawn((
					Mesh3d(meshes.add(Cuboid::new(w, h, 0.004))),
					MeshMaterial3d(cover_m.clone()),
					Transform::from_xyz(0.0, 0.0, 0.002)
				));
				c.spawn((
					Mesh3d(meshes.add(Cuboid::new(w - 0.012, h - 0.012, t - 0.008))),
					MeshMaterial3d(page_m),
					Transform::from_xyz(0.004, 0.0, t * 0.5)
				));
				c.spawn((
					Mesh3d(meshes.add(Cuboid::new(w, h, 0.004))),
					MeshMaterial3d(cover_m.clone()),
					Transform::from_xyz(0.0, 0.0, t)
				));
				c.spawn((
					Mesh3d(meshes.add(Cuboid::new(0.01, h, t))),
					MeshMaterial3d(cover_m),
					Transform::from_xyz(-w * 0.5, 0.0, t * 0.5)
				));
			});
		}
		Kind::Newspaper | Kind::Magazine => {
			// A folded paper with another underneath, turned a little.
			commands.entity(root).with_children(|c| {
				c.spawn((
					Mesh3d(meshes.add(Rectangle::new(size.x, size.y))),
					MeshMaterial3d(paper_m.clone()),
					Transform::from_xyz(0.01, -0.01, 0.003).with_rotation(Quat::from_rotation_z(0.18))
				));
				c.spawn((
					Mesh3d(meshes.add(Rectangle::new(size.x, size.y))),
					MeshMaterial3d(paper_m),
					Transform::from_xyz(0.0, 0.0, 0.007)
				));
			});
		}
		_ => {
			commands.entity(root).with_children(|c| {
				c.spawn((
					Mesh3d(meshes.add(Rectangle::new(size.x, size.y))),
					MeshMaterial3d(paper_m),
					Transform::default(),
					NotShadowCaster
				));
				if wall {
					// A pin or a bit of tape at the top.
					let pin = plain(mats, Color::srgb(0.7, 0.1, 0.1), 0.4);
					c.spawn((
						Mesh3d(meshes.add(Sphere::new(0.007))),
						MeshMaterial3d(pin),
						Transform::from_xyz(0.0, size.y * 0.5 - 0.02, 0.006)
					));
				}
			});
		}
	}

	// The prompt's box: generous (the crosshair has to find it).
	let reach = size.max_element() * 0.5 + 0.06;
	let bounds = if wall {
		let n = p.normal();
		let (ex, ez) = if n.x.abs() > 0.5 { (0.14, reach) } else { (reach, 0.14) };
		Aabb::from_center_size(p.pos + n * 0.05, Vec3::new(ex * 2.0, reach * 2.0, ez * 2.0))
	} else {
		Aabb::from_center_size(p.pos + Vec3::Y * 0.05, Vec3::new(reach * 2.0, 0.14, reach * 2.0))
	};
	commands.entity(root).insert(Interactable {
		prompt: prompt(r.kind),
		bounds,
		action: Action::Story(StoryAction::Readable(p.index))
	});
}
