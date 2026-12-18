//! Placing the filing cabinets: which rooms, where in them, and the models.

use super::{page::file_page, *};

type Mat = Handle<StandardMaterial>;
type Part<'a> = &'a mut dyn FnMut(&mut Commands, Entity, Mesh, &Handle<StandardMaterial>, Transform) -> Entity;

/// The materials a cabinet and its file are made of.
struct CabinetMats {
	paint:   Mat,
	gap_m:   Mat,
	chrome:  Mat,
	label:   Mat,
	manila:  Mat,
	green:   Mat,
	red_tab: Mat,
	sheet:   Mat
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut cols: ResMut<Colliders>,
	rooms: Res<RoomList>,
	mut archives: ResMut<Archives>,
	surfaces: Option<Res<crate::photo::Surfaces>>,
	title: Res<crate::title::Title>,
	net: Res<crate::net::Net>
) {
	// Wait for the menu (and, joining, for the host's seed) so everyone's files are in the same places.
	// (At the school it's pages on the walls.)
	if crate::world::school() || archives.placed || rooms.0.is_empty() || title.on || (crate::net::is_client() && !net.ready) {
		return;
	}
	archives.placed = true;
	archives.first_drawer = true;
	let mut rng = Rng::new(file_seed());
	let picks = pick_rooms(&rooms, &mut rng);
	let m = cabinet_materials(&mut mats, &mut images, &surfaces);
	for (name, area) in picks {
		spawn_cabinet(
			&mut commands,
			&mut meshes,
			&mut cols,
			&mut archives,
			&mut rng,
			&m,
			name,
			area
		);
	}
}

/// The same seed for everyone in a game, so their files are in the same places.
pub fn file_seed() -> u64 {
	if std::env::args().any(|a| a == "--shots") {
		7
	} else if crate::net::SEED.load(std::sync::atomic::Ordering::Relaxed) != 0 {
		crate::net::SEED.load(std::sync::atomic::Ordering::Relaxed)
	} else {
		std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.map(|d| d.as_nanos() as u64)
			.unwrap_or(7)
	}
}

/// Any room above the ground floor, at random: the last file always on the top floor,
/// the rest anywhere below it.
fn pick_rooms(
	rooms: &RoomList,
	rng: &mut Rng
) -> Vec<(String, Aabb)> {
	// Any room above the ground floor, at random.
	let mut pool: Vec<&(String, Aabb)> = rooms
		.0
		.iter()
		.filter(|(n, a)| !n.is_empty() && !SKIP.contains(&n.as_str()) && a.min.y > LEVEL * 0.5)
		.collect();
	let count = FILES;
	// The last file is always on the top floor; the rest anywhere below it.
	let top_y = (crate::maps::extension::FLOORS - 1) as f32 * LEVEL - 0.6;
	let mut tops: Vec<&(String, Aabb)> = pool.iter().copied().filter(|(_, a)| a.min.y > top_y).collect();
	pool.retain(|(_, a)| a.min.y <= top_y);
	let mut picks: Vec<(String, Aabb)> = Vec::new();
	for _ in 0..(count - 1).min(pool.len()) {
		let pick = (rng.f() * pool.len() as f32) as usize % pool.len();
		picks.push(pool.swap_remove(pick).clone());
	}
	if !tops.is_empty() {
		let pick = (rng.f() * tops.len() as f32) as usize % tops.len();
		picks.push(tops.swap_remove(pick).clone());
	}
	picks
}

fn cabinet_materials(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	surfaces: &Option<Res<crate::photo::Surfaces>>
) -> CabinetMats {
	let paint = surfaces.as_ref().map(|s| s.green_metal.clone()).unwrap_or_else(|| {
		mats.add(StandardMaterial {
			base_color: Color::srgb(0.38, 0.42, 0.38),
			perceptual_roughness: 0.5,
			metallic: 0.55,
			..default()
		})
	});
	let gap_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.02, 0.02, 0.02),
		perceptual_roughness: 0.9,
		..default()
	});
	let chrome = mats.add(StandardMaterial {
		base_color: Color::srgb(0.75, 0.75, 0.72),
		perceptual_roughness: 0.3,
		metallic: 1.0,
		..default()
	});
	let label = mats.add(StandardMaterial {
		base_color: Color::srgb(0.85, 0.82, 0.72),
		perceptual_roughness: 0.8,
		..default()
	});
	let manila = mats.add(StandardMaterial {
		base_color: Color::srgb(0.82, 0.68, 0.45),
		perceptual_roughness: 0.85,
		..default()
	});
	let green = mats.add(StandardMaterial {
		base_color: Color::srgb(0.3, 0.42, 0.3),
		perceptual_roughness: 0.85,
		..default()
	});
	let red_tab = mats.add(StandardMaterial {
		base_color: Color::srgb(0.75, 0.12, 0.1),
		perceptual_roughness: 0.6,
		..default()
	});
	let sheet = mats.add(StandardMaterial {
		base_color_texture: Some(images.add(file_page())),
		perceptual_roughness: 0.9,
		..default()
	});
	CabinetMats {
		paint,
		gap_m,
		chrome,
		label,
		manila,
		green,
		red_tab,
		sheet
	}
}

#[allow(clippy::too_many_arguments)]
fn spawn_cabinet(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	cols: &mut Colliders,
	archives: &mut Archives,
	rng: &mut Rng,
	m: &CabinetMats,
	name: String,
	area: Aabb
) {
	let floor = ((area.min.y + 0.6) / LEVEL).round() * LEVEL;
	// A back corner: against a side wall, on the outer wall's side.
	let toward_plus_x = rng.chance(0.5);
	let x = if toward_plus_x {
		area.min.x + 0.45
	} else {
		area.max.x - 0.45
	};
	let z = if area.max.z.abs() > area.min.z.abs() {
		area.max.z - 0.62
	} else {
		area.min.z + 0.62
	};
	let facing = if toward_plus_x { Vec3::X } else { Vec3::NEG_X };
	let base = Vec3::new(x, floor, z);
	let root = commands
		.spawn((
			Transform::from_translation(base).looking_to(facing, Vec3::Y),
			Visibility::default()
		))
		.id();
	let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t))
			.id();
		commands.entity(parent).add_child(e);
		e
	};
	let CabinetMats {
		paint,
		gap_m,
		chrome,
		label,
		..
	} = m;
	// Body (local: front is -Z), plinth, the three lower drawer fronts.
	part(
		commands,
		root,
		Cuboid::new(0.46, 1.3, 0.6).into(),
		&paint,
		Transform::from_xyz(0.0, 0.67, 0.02)
	);
	part(
		commands,
		root,
		Cuboid::new(0.44, 0.05, 0.56).into(),
		&gap_m,
		Transform::from_xyz(0.0, 0.025, 0.03)
	);
	for k in 0..3 {
		let y = 0.2 + k as f32 * 0.31;
		drawer_front(commands, &mut part, root, y, -0.29, &paint, &gap_m, &chrome, &label);
	}
	let (drawer, drawer_home, file_in_drawer) = spawn_top_drawer(commands, &mut part, root, m);
	let file_on_top = spawn_open_file(commands, &mut part, root, m);

	// World-space box, collider and prompt.
	let half = if facing.x.abs() > 0.5 {
		Vec3::new(0.31, 0.0, 0.23)
	} else {
		Vec3::new(0.23, 0.0, 0.31)
	};
	let bounds = Aabb::new(base - half, base + half + Vec3::Y * 1.32);
	cols.0.push(bounds);
	let i = archives.cabinets.len();
	let prompt = commands
		.spawn((
			Transform::from_translation(base),
			Interactable {
				prompt: "Search the filing cabinet".into(),
				bounds: Aabb::new(bounds.min - Vec3::splat(0.05), bounds.max + Vec3::splat(0.05)),
				action: Action::Story(StoryAction::Cabinet(i))
			}
		))
		.id();
	info!("archive cabinet in {name} at {base} facing {facing}");
	archives.cabinets.push(Cabinet {
		room: name,
		state: FileState::Closed,
		file_pos: base + Vec3::Y * 1.325,
		drawer,
		open: 0.0,
		out_dir: Vec3::NEG_Z,
		front: facing,
		drawer_home,
		file_in_drawer,
		file_on_top,
		prompt
	});
}

/// The top drawer: front plus tray, full of hanging folders, and the file that matters.
fn spawn_top_drawer(
	commands: &mut Commands,
	part: Part,
	root: Entity,
	m: &CabinetMats
) -> (Entity, Vec3, Entity) {
	let CabinetMats {
		paint,
		gap_m,
		chrome,
		label,
		manila,
		green,
		red_tab,
		..
	} = m;
	let drawer_home = Vec3::new(0.0, 0.0, 0.0);
	let drawer = commands
		.spawn((Transform::from_translation(drawer_home), Visibility::default()))
		.id();
	commands.entity(root).add_child(drawer);
	drawer_front(commands, part, drawer, 1.13, -0.29, &paint, &gap_m, &chrome, &label);
	for (sz, p) in [
		(Vec3::new(0.4, 0.26, 0.012), Vec3::new(0.0, 1.11, 0.24)),
		(Vec3::new(0.012, 0.26, 0.52), Vec3::new(-0.195, 1.11, -0.01)),
		(Vec3::new(0.012, 0.26, 0.52), Vec3::new(0.195, 1.11, -0.01)),
		(Vec3::new(0.4, 0.012, 0.52), Vec3::new(0.0, 0.985, -0.01))
	] {
		part(
			commands,
			drawer,
			Cuboid::from_size(sz).into(),
			&paint,
			Transform::from_translation(p)
		);
	}
	for f in 0..14 {
		let z = -0.22 + f as f32 * 0.032;
		let m = if f % 3 == 1 { &green } else { &manila };
		part(
			commands,
			drawer,
			Cuboid::new(0.37, 0.22, 0.006).into(),
			m,
			Transform::from_xyz(0.0, 1.1 + (f % 4) as f32 * 0.008, z)
				.with_rotation(Quat::from_rotation_x((f as f32 * 1.7).sin() * 0.08))
		);
	}
	// The one that matters: red tab, standing a little proud.
	let file_in_drawer = part(
		commands,
		drawer,
		Cuboid::new(0.37, 0.24, 0.01).into(),
		&manila,
		Transform::from_xyz(0.0, 1.125, -0.09)
	);
	let tab = part(
		commands,
		file_in_drawer,
		Cuboid::new(0.06, 0.03, 0.012).into(),
		&red_tab,
		Transform::from_xyz(0.1, 0.13, 0.0)
	);
	let _ = tab;
	(drawer, drawer_home, file_in_drawer)
}

/// The same file, lying open on top (hidden until you take it out).
fn spawn_open_file(
	commands: &mut Commands,
	part: Part,
	root: Entity,
	m: &CabinetMats
) -> Entity {
	let CabinetMats { manila, sheet, .. } = m;
	let file_on_top = commands
		.spawn((
			Transform::from_xyz(0.0, 1.322, -0.02).with_rotation(Quat::from_rotation_y(0.25)),
			Visibility::Hidden
		))
		.id();
	commands.entity(root).add_child(file_on_top);
	part(
		commands,
		file_on_top,
		Cuboid::new(0.22, 0.004, 0.3).into(),
		&manila,
		Transform::from_xyz(-0.115, 0.0, 0.0).with_rotation(Quat::from_rotation_z(0.04))
	);
	part(
		commands,
		file_on_top,
		Cuboid::new(0.22, 0.004, 0.3).into(),
		&manila,
		Transform::from_xyz(0.115, 0.0, 0.0)
	);
	part(
		commands,
		file_on_top,
		Plane3d::new(Vec3::Y, Vec2::new(0.1, 0.14)).into(),
		&sheet,
		Transform::from_xyz(0.115, 0.0025, 0.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2 * 2.0))
	);
	file_on_top
}

#[allow(clippy::too_many_arguments)]
fn drawer_front(
	commands: &mut Commands,
	part: Part,
	parent: Entity,
	y: f32,
	z: f32,
	paint: &Handle<StandardMaterial>,
	gap: &Handle<StandardMaterial>,
	chrome: &Handle<StandardMaterial>,
	label: &Handle<StandardMaterial>
) {
	part(
		commands,
		parent,
		Cuboid::new(0.44, 0.3, 0.012).into(),
		gap,
		Transform::from_xyz(0.0, y, z + 0.004)
	);
	part(
		commands,
		parent,
		Cuboid::new(0.42, 0.285, 0.02).into(),
		paint,
		Transform::from_xyz(0.0, y, z - 0.006)
	);
	part(
		commands,
		parent,
		Cuboid::new(0.13, 0.016, 0.022).into(),
		chrome,
		Transform::from_xyz(0.0, y + 0.05, z - 0.026)
	);
	part(
		commands,
		parent,
		Cuboid::new(0.075, 0.038, 0.004).into(),
		chrome,
		Transform::from_xyz(0.0, y + 0.1, z - 0.018)
	);
	part(
		commands,
		parent,
		Cuboid::new(0.065, 0.028, 0.004).into(),
		label,
		Transform::from_xyz(0.0, y + 0.1, z - 0.02)
	);
}
