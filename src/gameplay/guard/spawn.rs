//! Spawning the guard and his torch.

use super::*;

pub(super) fn spawn_guard(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	nav: Option<Res<NavGraph>>,
	existing: Query<(), With<Guard>>,
	player: Res<crate::player::Player>,
	net: Option<Res<crate::net::Net>>
) {
	let Some(nav) = nav else { return };
	if !existing.is_empty() {
		return;
	}
	// The mall has just the one, and he isn't in yet: he turns up the first time any of you
	// gets up off the ground floor, on the floor above whoever's highest.
	if crate::world::mall() && !alone() {
		let people = std::iter::once(player.pos).chain(net.iter().flat_map(|n| n.remotes.iter().map(|r| r.st.pos)));
		let Some(up) = people
			.filter(|p| p.y > LEVEL - 0.6 && crate::story::inside_building(*p))
			.max_by(|a, b| a.y.total_cmp(&b.y))
		else {
			return;
		};
		let floor = ((up.y / LEVEL).round() + 1.0).min(crate::maps::mall::plan::FLOORS as f32 - 1.0);
		let start = nav.nearest(Vec3::new(up.x, floor * LEVEL, up.z));
		info!("guard: in at the mall, floor {floor}, someone up at {up:.1}");
		one(&mut commands, &mut meshes, &mut mats, &mut images, &nav, start, 0);
		return;
	}
	for (id, post) in posts().into_iter().enumerate() {
		if id > 0 && alone() {
			break;
		}
		// At the far end of his floor from the stairs, so the way in is quiet.
		let start = nav.nearest(Vec3::new(-46.0, post.unwrap_or(if crate::world::mall() { 1 } else { 3 }) as f32 * LEVEL, 0.0));
		if id == 0 {
			log_reachability(&nav, start);
		}
		one(&mut commands, &mut meshes, &mut mats, &mut images, &nav, start, id as u8);
	}
}

/// The scripted tests and pictures are about one guard at a time.
fn alone() -> bool {
	std::env::args().any(|a| a == "--shots" || a.ends_with("-shot") || a.ends_with("-test") && a != "--alert-test")
}

fn one(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	nav: &NavGraph,
	start: usize,
	id: u8
) {
	let pos = nav.nodes[start];
	let root = commands
		.spawn((
			new_guard(pos, start, id, Rng::new(4242 + id as u64 * 977)),
			Gait::default(),
			Transform::from_translation(pos),
			Visibility::default()
		))
		.id();
	let rig = crate::characters::guard(commands, meshes, mats, images, root);
	let baton = acting::baton(commands, meshes, mats);
	commands.entity(root).add_child(baton);
	let light = spawn_torch(commands);
	let _ = rig.torch_hand;
	commands.entity(root).add_child(light);
}

fn log_reachability(
	nav: &NavGraph,
	start: usize
) {
	let reachable = (0..nav.nodes.len())
		.filter(|n| *n == start || !nav.path(start, *n).is_empty())
		.count();
	let floors: std::collections::BTreeSet<i32> = (0..nav.nodes.len())
		.filter(|n| *n == start || !nav.path(start, *n).is_empty())
		.map(|n| (nav.nodes[n].y / 4.95).round() as i32)
		.collect();
	info!(
		"guard: {reachable}/{} waypoints reachable, floors {floors:?}",
		nav.nodes.len()
	);
}

pub fn new_guard(
	pos: Vec3,
	start: usize,
	id: u8,
	rng: Rng
) -> Guard {
	let post = posts()[id as usize];
	Guard {
		id,
		post,
		eyes: default(),
		gone: false,
		errand: None,
		strayed: false,
		pos,
		yaw: 0.0,
		mode: Mode::Patrol,
		at: start,
		path: VecDeque::new(),
		// A fresh set of batteries: the first trip down is a while off.
		battery: BATTERY.0,
		light_on: true,
		look: 0.0,
		last_seen: None,
		last_vel: Vec3::ZERO,
		lost_for: 0.0,
		hunt: 0.0,
		stun: 0.0,
		held: false,
		hang: false,
		pinning: false,
		sunk: 0.0,
		blind: false,
		sees: false,
		sweep: 0.0,
		look_yaw: 0.0,
		calm: if post.is_some() { 0.0 } else { UPSTAIRS_FOR },
		rng,
		ambush: false,
		trail: VecDeque::new(),
		keep_off: default(),
		called: false,
		memory: Vec::new(),
		searched: VecDeque::new(),
		recheck: None,
		act: default(),
		killing: None,
		stunned: 0.0,
		winded: false
	}
}

fn spawn_torch(commands: &mut Commands) -> Entity {
	commands
		.spawn((
			GuardTorch,
			SpotLight {
				color: Color::srgb(1.0, 0.93, 0.8),
				intensity: 650_000.0,
				range: 32.0,
				radius: 0.02,
				shadows_enabled: true,
				soft_shadows_enabled: true,
				inner_angle: 0.2,
				outer_angle: 0.48,
				..default()
			},
			VolumetricLight,
			// At his torch hand, aimed by `vision` as his eyes sweep.
			Transform::from_xyz(0.24, 1.2, -0.42).with_rotation(Quat::from_rotation_x(-0.2))
		))
		.id()
}
