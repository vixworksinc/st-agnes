//! Building the cameras, the security office and the vent prompts.

use super::*;

type Mat = Handle<StandardMaterial>;

/// What the security office adds to the `Security` resource.
struct Office {
	screens: Vec<Entity>,
	feed:    Mat,
	dead:    Mat,
	panel:   Entity,
	buttons: Mat,
	glow:    Entity
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut cols: ResMut<Colliders>,
	vents: Option<Res<Vents>>,
	nav: Option<Res<crate::guard::NavGraph>>,
	existing: Option<Res<Security>>,
	surfaces: Option<Res<crate::photo::Surfaces>>
) {
	if existing.is_some() || nav.is_none() {
		return;
	}
	let mut rng = Rng::new(31337);
	let plastic = mats.add(StandardMaterial {
		base_color: Color::srgb(0.62, 0.62, 0.6),
		perceptual_roughness: 0.55,
		..default()
	});
	let dark = mats.add(StandardMaterial {
		base_color: Color::srgb(0.05, 0.05, 0.055),
		perceptual_roughness: 0.4,
		..default()
	});
	let glass = mats.add(StandardMaterial {
		base_color: Color::srgb(0.02, 0.02, 0.03),
		perceptual_roughness: 0.05,
		metallic: 0.2,
		reflectance: 0.9,
		..default()
	});
	let steel = mats.add(StandardMaterial {
		base_color: Color::srgb(0.4, 0.4, 0.4),
		perceptual_roughness: 0.5,
		metallic: 0.8,
		..default()
	});

	let cams = spawn_cameras(
		&mut commands,
		&mut meshes,
		&mut mats,
		&mut rng,
		&plastic,
		&dark,
		&glass,
		&steel
	);
	let office = spawn_office(
		&mut commands,
		&mut meshes,
		&mut mats,
		&mut images,
		&mut cols,
		&mut rng,
		&surfaces,
		&dark,
		&steel
	);
	spawn_vent_prompts(&mut commands, vents);

	commands.insert_resource(Security {
		cams,
		powered: true,
		screens: office.screens,
		feed: office.feed,
		dead: office.dead,
		panel: Some(office.panel),
		buttons: office.buttons,
		glow: Some(office.glow),
		told_office: false
	});
}

/// The cameras: a pole down from the ceiling, the pan joint and the head.
#[allow(clippy::too_many_arguments)]
fn spawn_cameras(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng,
	plastic: &Mat,
	dark: &Mat,
	glass: &Mat,
	steel: &Mat
) -> Vec<Cam> {
	let mut cams = Vec::new();
	for k in 1..crate::maps::extension::FLOORS {
		for (pos, yaw, sweep, range) in camera_spots(k) {
			let ceiling = k as f32 * LEVEL + LEVEL - 0.35;
			// A pole down from the ceiling, and the pan joint.
			let len = ceiling - (pos.y + 0.09);
			commands.spawn((
				Mesh3d(meshes.add(Cylinder::new(0.018, len))),
				MeshMaterial3d(steel.clone()),
				Transform::from_translation(pos + Vec3::Y * (0.09 + len * 0.5))
			));
			commands.spawn((
				Mesh3d(meshes.add(Cylinder::new(0.06, 0.015))),
				MeshMaterial3d(plastic.clone()),
				Transform::from_translation(Vec3::new(pos.x, ceiling - 0.008, pos.z))
			));
			let led = mats.add(StandardMaterial {
				base_color: Color::BLACK,
				emissive: LinearRgba::rgb(0.0, 30.0, 3.0),
				..default()
			});
			let head = commands
				.spawn((
					Transform::from_translation(pos).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, -0.28, 0.0)),
					Visibility::default()
				))
				.id();
			let parts = [
				(
					meshes.add(Cuboid::new(0.13, 0.11, 0.3)),
					plastic.clone(),
					Transform::from_xyz(0.0, 0.0, 0.04)
				),
				(
					meshes.add(Cuboid::new(0.17, 0.02, 0.36)),
					plastic.clone(),
					Transform::from_xyz(0.0, 0.065, 0.01)
				),
				(
					meshes.add(Cylinder::new(0.038, 0.05)),
					dark.clone(),
					Transform::from_xyz(0.0, 0.0, -0.13).with_rotation(Quat::from_rotation_x(FRAC_PI_2))
				),
				(
					meshes.add(Cylinder::new(0.028, 0.006)),
					glass.clone(),
					Transform::from_xyz(0.0, 0.0, -0.157).with_rotation(Quat::from_rotation_x(FRAC_PI_2))
				),
				(
					meshes.add(Sphere::new(0.009)),
					led.clone(),
					Transform::from_xyz(0.048, -0.036, -0.112)
				),
				(
					meshes.add(Cuboid::new(0.04, 0.09, 0.04)),
					steel.clone(),
					Transform::from_xyz(0.0, 0.1, 0.06)
				)
			];
			for (m, mat, t) in parts {
				let e = commands.spawn((Mesh3d(m), MeshMaterial3d(mat), t)).id();
				commands.entity(head).add_child(e);
			}
			cams.push(Cam {
				pos,
				floor: k,
				yaw,
				base_yaw: yaw,
				sweep,
				phase: rng.range(0.0, 6.28),
				pitch: -0.28,
				range,
				half_fov: 0.42,
				meter: 0.0,
				tripped: 0.0,
				head,
				led
			});
		}
	}
	cams
}

fn boxy(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	min: Vec3,
	max: Vec3,
	m: &Handle<StandardMaterial>
) {
	commands.spawn((
		Mesh3d(meshes.add(Cuboid::from_size(max - min))),
		MeshMaterial3d(m.clone()),
		Transform::from_translation((min + max) * 0.5)
	));
}

/// The security office: desk, monitors, the control panel and a chair.
#[allow(clippy::too_many_arguments)]
fn spawn_office(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	cols: &mut Colliders,
	rng: &mut Rng,
	surfaces: &Option<Res<crate::photo::Surfaces>>,
	dark: &Mat,
	steel: &Mat
) -> Office {
	let y0 = CONTROL_ROOM.min.y + 0.5;
	let desk = (Vec3::new(-28.4, y0, -7.95), Vec3::new(-21.6, y0 + 0.76, -6.75));
	let wood = surfaces.as_ref().map(|s| s.desk_wood.clone()).unwrap_or_else(|| {
		mats.add(StandardMaterial {
			base_color: Color::srgb(0.32, 0.27, 0.22),
			perceptual_roughness: 0.7,
			..default()
		})
	});
	let beige = mats.add(StandardMaterial {
		base_color: Color::srgb(0.62, 0.58, 0.5),
		perceptual_roughness: 0.6,
		..default()
	});
	spawn_desk(commands, meshes, cols, y0, desk, &wood);
	let (screens, feed, dead) = spawn_monitors(commands, meshes, mats, images, cols, rng, desk, &beige);
	// Their glow on the room.
	let glow = commands
		.spawn((
			PointLight {
				color: Color::srgb(0.75, 0.9, 0.85),
				intensity: 9_000.0,
				range: 6.0,
				shadows_enabled: false,
				..default()
			},
			Transform::from_xyz(-25.0, y0 + 1.2, -6.6)
		))
		.id();
	let (panel, buttons) = spawn_control_panel(commands, meshes, mats, desk, dark);
	// A chair pushed back from the desk.
	boxy(
		commands,
		meshes,
		Vec3::new(-25.3, y0 + 0.42, -6.3),
		Vec3::new(-24.8, y0 + 0.48, -5.8),
		dark
	);
	boxy(
		commands,
		meshes,
		Vec3::new(-25.3, y0 + 0.48, -5.82),
		Vec3::new(-24.8, y0 + 0.98, -5.76),
		dark
	);
	boxy(
		commands,
		meshes,
		Vec3::new(-25.08, y0, -6.08),
		Vec3::new(-25.02, y0 + 0.42, -6.02),
		steel
	);
	Office {
		screens,
		feed,
		dead,
		panel,
		buttons,
		glow
	}
}

/// Desk: top, front panel, ends.
fn spawn_desk(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	cols: &mut Colliders,
	y0: f32,
	desk: (Vec3, Vec3),
	wood: &Mat
) {
	boxy(
		commands,
		meshes,
		Vec3::new(desk.0.x, desk.1.y - 0.05, desk.0.z),
		desk.1,
		wood
	);
	boxy(
		commands,
		meshes,
		Vec3::new(desk.0.x + 0.05, y0 + 0.1, desk.1.z - 0.06),
		Vec3::new(desk.1.x - 0.05, desk.1.y - 0.05, desk.1.z - 0.03),
		wood
	);
	for x in [desk.0.x, desk.1.x - 0.05] {
		boxy(
			commands,
			meshes,
			Vec3::new(x, y0, desk.0.z),
			Vec3::new(x + 0.05, desk.1.y - 0.05, desk.1.z),
			wood
		);
	}
	cols.0.push(Aabb::new(desk.0, desk.1));
}

/// The wall of monitors: two rows of three CRTs.
fn spawn_monitors(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	cols: &mut Colliders,
	rng: &mut Rng,
	desk: (Vec3, Vec3),
	beige: &Mat
) -> (Vec<Entity>, Mat, Mat) {
	let feed_img = images.add(feed_image(rng));
	let feed = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		emissive: LinearRgba::rgb(9.0, 11.0, 9.0),
		emissive_texture: Some(feed_img),
		perceptual_roughness: 0.15,
		..default()
	});
	let dead = mats.add(StandardMaterial {
		base_color: Color::srgb(0.02, 0.02, 0.025),
		emissive: LinearRgba::rgb(0.2, 0.5, 2.2),
		perceptual_roughness: 0.15,
		..default()
	});
	let mut screens = Vec::new();
	for row in 0..2 {
		for i in 0..3 {
			let c = Vec3::new(
				-27.0 + i as f32 * 2.0 + if row == 1 { 0.0 } else { 0.0 },
				desk.1.y + 0.22 + row as f32 * 0.45,
				-7.58
			);
			boxy(
				commands,
				meshes,
				c - Vec3::new(0.27, 0.21, 0.24),
				c + Vec3::new(0.27, 0.22, 0.2),
				beige
			);
			// The screen, a little proud of the bezel, offset so each shows a different bit of the feed.
			let mut mesh = Mesh::from(Rectangle::new(0.44, 0.33));
			if let Some(bevy::render::mesh::VertexAttributeValues::Float32x2(uv)) =
				mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
			{
				let (ox, oy) = ((row * 3 + i) as f32 % 3.0 * 0.33, row as f32 * 0.5);
				for p in uv.iter_mut() {
					p[0] = ox + p[0] * 0.33;
					p[1] = oy + p[1] * 0.5;
				}
			}
			let e = commands
				.spawn((
					Mesh3d(meshes.add(mesh)),
					MeshMaterial3d(feed.clone()),
					Transform::from_translation(c + Vec3::new(0.0, 0.0, 0.205))
				))
				.id();
			screens.push(e);
		}
	}
	cols.0.push(Aabb::new(
		Vec3::new(-27.4, desk.1.y, -7.85),
		Vec3::new(-22.6, desk.1.y + 0.9, -7.35)
	));
	(screens, feed, dead)
}

/// The control panel on the desk: a sloped board with a row of lit buttons.
fn spawn_control_panel(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	desk: (Vec3, Vec3),
	dark: &Mat
) -> (Entity, Mat) {
	let buttons = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		emissive: LinearRgba::rgb(0.0, 25.0, 2.0),
		..default()
	});
	let board_c = Vec3::new(-25.0, desk.1.y + 0.05, -7.05);
	let board = commands
		.spawn((
			Mesh3d(meshes.add(Cuboid::new(1.3, 0.06, 0.42))),
			MeshMaterial3d(dark.clone()),
			Transform::from_translation(board_c).with_rotation(Quat::from_rotation_x(0.25))
		))
		.id();
	for i in 0..6 {
		let b = commands
			.spawn((
				Mesh3d(meshes.add(Sphere::new(0.022))),
				MeshMaterial3d(buttons.clone()),
				Transform::from_xyz(-0.45 + i as f32 * 0.12, 0.035, -0.06)
			))
			.id();
		commands.entity(board).add_child(b);
	}
	let red = mats.add(StandardMaterial {
		base_color: Color::srgb(0.7, 0.05, 0.04),
		perceptual_roughness: 0.4,
		..default()
	});
	let big = commands
		.spawn((
			Mesh3d(meshes.add(Cylinder::new(0.05, 0.05))),
			MeshMaterial3d(red),
			Transform::from_xyz(0.42, 0.04, 0.05)
		))
		.id();
	commands.entity(board).add_child(big);
	let panel = commands
		.spawn((
			Transform::from_translation(board_c),
			Interactable {
				prompt: "Shut down the cameras".into(),
				bounds: Aabb::new(board_c - Vec3::new(0.7, 0.12, 0.3), board_c + Vec3::new(0.7, 0.2, 0.3)),
				action: Action::Story(StoryAction::CamerasOff)
			}
		))
		.id();
	(panel, buttons)
}

fn spawn_vent_prompts(
	commands: &mut Commands,
	vents: Option<Res<Vents>>
) {
	if let Some(vents) = vents {
		for (i, v) in vents.0.iter().enumerate() {
			commands.spawn((
				Transform::from_translation(v.mouth),
				Interactable {
					prompt: "Hide in the vent".into(),
					bounds: v.bounds,
					action: Action::Story(StoryAction::Vent(i))
				}
			));
		}
	}
}

/// A grainy grey CCTV picture: a corridor in perspective, a time bar along the top.
fn feed_image(rng: &mut Rng) -> Image {
	let (w, h) = (192usize, 128usize);
	let mut data = vec![0u8; w * h * 4];
	for y in 0..h {
		for x in 0..w {
			// Three tiles across, two down: each a slightly different corridor.
			let (tx, ty) = (x % 64, y % 64);
			let (u, v) = (tx as f32 / 64.0 - 0.5, ty as f32 / 64.0 - 0.45);
			let vanish = 0.08 + (x / 64 + y / 64 * 3) as f32 * 0.015;
			let depth = (v.abs().max(u.abs() * 0.7) / 0.5).clamp(0.0, 1.0);
			let mut l = 0.12 + depth * 0.35;
			if u.abs() * 0.7 > v.abs() {
				l *= 0.8; // the walls
			}
			if v > vanish && u.abs() * 0.7 < v {
				l *= 1.1; // the floor
			}
			if depth < 0.12 {
				l = 0.05;
			}
			l += (rng.f() - 0.5) * 0.12;
			if ty % 2 == 0 {
				l *= 0.85;
			}
			if ty < 6 {
				l = if tx > 4 && tx < 30 && ty > 1 && ty < 5 && (tx / 2) % 3 != 0 {
					0.85
				} else {
					0.03
				};
			}
			let c = (l.clamp(0.0, 1.0) * 255.0) as u8;
			let i = (y * w + x) * 4;
			data[i] = (c as f32 * 0.9) as u8;
			data[i + 1] = c;
			data[i + 2] = (c as f32 * 0.92) as u8;
			data[i + 3] = 255;
		}
	}
	Image::new(
		Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::default()
	)
}
