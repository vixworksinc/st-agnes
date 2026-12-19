//! The wall of monitors in the security office: one for every camera in the building, each
//! with what that camera really sees. One camera does the filming for all of them, going
//! round from lens to lens, so the pictures jump a little, as they do on these things. It
//! only runs while you're near enough to look.

use bevy::{core_pipeline::prepass::DeferredPrepass, core_pipeline::prepass::DepthPrepass, core_pipeline::tonemapping::Tonemapping, camera::Exposure, render::render_resource::TextureUsages, render::view::ColorGrading, render::view::ColorGradingGlobal};

use super::*;

/// The size of a picture.
const FEED: (u32, u32) = (320, 224);
/// Frames between one camera's picture and the next one's.
const EVERY: u32 = 2;
/// From how far off the monitors can be made out.
const NEAR: f32 = 13.0;
/// How brightly they glow.
const GLOW: LinearRgba = LinearRgba::rgb(11.0, 13.0, 11.4);

/// One monitor: what's on it, and the lettering and lines over it.
pub(super) struct Screen {
	pub glass: Entity,
	pub over:  Entity,
	mat:       Handle<StandardMaterial>,
	image:     Handle<Image>
}

/// What films the pictures.
#[derive(Component)]
pub(super) struct Filming;

/// Two rows of monitors, a column to each floor, over the desk.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_screens(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	desk: (Vec3, Vec3),
	case: &Handle<StandardMaterial>,
	cams: &[Cam]
) -> Vec<Screen> {
	let columns = crate::maps::extension::FLOORS - 1;
	let wide = (desk.1.x - desk.0.x) / columns as f32;
	let body = meshes.add(Cuboid::new(wide - 0.06, 0.7, 0.4));
	let glass = meshes.add(Rectangle::new(wide - 0.16, 0.57));
	let mut screens = Vec::new();
	for (i, cam) in cams.iter().enumerate() {
		let number = cams[..i].iter().filter(|c| c.floor == cam.floor).count();
		let at = Vec3::new(
			desk.0.x + (cam.floor as f32 - 0.5) * wide,
			desk.1.y + 0.36 + number as f32 * 0.73,
			-7.68
		);
		commands.spawn((
			Mesh3d(body.clone()),
			MeshMaterial3d(case.clone()),
			Transform::from_translation(at)
		));
		let mut image = Image::new_fill(
			Extent3d {
				width:                 FEED.0,
				height:                FEED.1,
				depth_or_array_layers: 1
			},
			TextureDimension::D2,
			&[0, 0, 0, 255],
			TextureFormat::Bgra8UnormSrgb,
			RenderAssetUsages::default()
		);
		image.texture_descriptor.usage =
			TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
		let image = images.add(image);
		let mat = mats.add(StandardMaterial {
			base_color: Color::BLACK,
			emissive: GLOW,
			emissive_texture: Some(image.clone()),
			perceptual_roughness: 0.3,
			..default()
		});
		let over = mats.add(StandardMaterial {
			base_color_texture: Some(images.add(lettering(&format!("FLOOR {}  CAM {}", cam.floor, number + 1)))),
			alpha_mode: AlphaMode::Blend,
			unlit: true,
			..default()
		});
		let mut quad = |mat, out: f32| {
			commands
				.spawn((
					Mesh3d(glass.clone()),
					MeshMaterial3d(mat),
					Transform::from_translation(at + Vec3::Z * out)
				))
				.id()
		};
		screens.push(Screen {
			glass: quad(mat.clone(), 0.203),
			over: quad(over, 0.206),
			mat,
			image
		});
	}
	// A night camera: it makes the most of what light there is, and has no colour.
	commands.spawn((
		Filming,
		Camera3d::default(),
		Camera {
			order: -20,
			is_active: false,
			clear_color: ClearColorConfig::Custom(Color::srgb(0.01, 0.01, 0.012)),
			..default()
		},
		Projection::from(PerspectiveProjection {
			fov: 0.95,
			near: 0.05,
			far: 60.0,
			..default()
		}),
		Exposure { ev100: 9.7 },
		AmbientLight {
			color: Color::WHITE,
			brightness: 110.0,
			..default()
		},
		ColorGrading {
			global: ColorGradingGlobal {
				post_saturation: 0.08,
				..default()
			},
			..default()
		},
		Tonemapping::TonyMcMapface,
		Msaa::Off,
		// The game renders deferred (see main.rs): every camera needs these.
		DepthPrepass,
		DeferredPrepass,
		Transform::default()
	));
	screens
}

/// Film the next picture, if anyone's there to see it.
pub(super) fn film(
	mut frame: Local<u32>,
	sec: Option<Res<Security>>,
	you: Query<&Transform, (With<WorldCamera>, Without<Filming>)>,
	mut filming: Query<(&mut Camera, &mut bevy::camera::RenderTarget, &mut Transform), With<Filming>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let Ok((mut cam, mut target, mut at)) = filming.single_mut() else { return };
	let near = you.single().is_ok_and(|y| {
		let room = (CONTROL_ROOM.min + CONTROL_ROOM.max) * 0.5;
		(y.translation.y - room.y).abs() < LEVEL * 0.6 && y.translation.distance(room) < NEAR
	});
	let sec = sec.filter(|s| s.powered && near && !s.screens.is_empty());
	*frame = frame.wrapping_add(1);
	let Some(sec) = sec.filter(|_| *frame % EVERY == 0) else {
		if cam.is_active {
			cam.is_active = false;
		}
		return;
	};
	let i = (*frame / EVERY) as usize % sec.screens.len();
	let (screen, from) = (&sec.screens[i], &sec.cams[i]);
	let turn = Quat::from_euler(EulerRot::YXZ, from.yaw, from.pitch, 0.0);
	// (Clear of its own casing.)
	*at = Transform::from_translation(from.pos + turn * Vec3::NEG_Z * 0.2).with_rotation(turn);
	*target = screen.image.clone().into();
	cam.is_active = true;
	// A tube's never quite steady.
	if let Some(mut m) = mats.get_mut(&screen.mat) {
		m.emissive = GLOW * (0.92 + 0.16 * (*frame as f32 * 12.9898).sin().abs());
	}
}

/// The lines of the tube, and which camera it is along the bottom.
fn lettering(s: &str) -> Image {
	let (w, h) = (FEED.0 as usize, FEED.1 as usize);
	let mut data = vec![0u8; w * h * 4];
	for y in (0..h).step_by(4) {
		for x in 0..w * 2 {
			data[(y * w + x) * 4 + 3] = 70;
		}
	}
	let size = 3;
	for (n, c) in s.chars().enumerate() {
		for (row, bits) in crate::slender::pages::glyph(c).iter().enumerate() {
			for col in (0..5).filter(|col| bits >> (4 - col) & 1 == 1) {
				let (x0, y0) = (10 + (n * 6 + col) * size, h - 32 + row * size);
				for (x, y) in (0..size * size).map(|k| (x0 + k % size, y0 + k / size)) {
					let i = (y * w + x) * 4;
					data[i..i + 4].copy_from_slice(&[225, 235, 225, 235]);
				}
			}
		}
	}
	Image::new(
		Extent3d {
			width:                 FEED.0,
			height:                FEED.1,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_camera_has_its_name_on_its_monitor() {
		for k in 1..crate::maps::extension::FLOORS {
			assert_eq!(camera_spots(k).len(), 2);
			let name = lettering(&format!("FLOOR {}  CAM 2", k));
			let lit = name.data.unwrap().chunks(4).filter(|p| p[0] > 200).count();
			assert!(lit > 9 * 60, "{lit}");
		}
	}
}
