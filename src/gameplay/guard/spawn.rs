//! Spawning the guard and his torch.

use super::*;

pub(super) fn spawn_guard(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	nav: Option<Res<NavGraph>>,
	existing: Query<(), With<Guard>>
) {
	let Some(nav) = nav else { return };
	if !existing.is_empty() {
		return;
	}
	let mut rng = Rng::new(4242);
	// He starts at the far end of the top floor, so the way in is quiet.
	let start = nav.nearest(Vec3::new(-46.0, 3.0 * crate::maps::extension::LEVEL, 0.0));
	log_reachability(&nav, start);
	let pos = nav.nodes[start];
	let root = commands
		.spawn((
			new_guard(pos, start, rng),
			Transform::from_translation(pos),
			Visibility::default()
		))
		.id();
	let rig = crate::characters::guard(&mut commands, &mut meshes, &mut mats, &mut images, root);
	let light = spawn_torch(&mut commands);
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

fn new_guard(
	pos: Vec3,
	start: usize,
	rng: Rng
) -> Guard {
	Guard {
		pos,
		yaw: 0.0,
		mode: Mode::Patrol,
		at: start,
		path: VecDeque::new(),
		// A fresh set of batteries: the first trip down is a while off.
		battery: BATTERY.0,
		light_on: true,
		stride: 0.0,
		look: 0.0,
		last_seen: None,
		last_vel: Vec3::ZERO,
		lost_for: 0.0,
		hunt: 0.0,
		stun: 0.0,
		held: false,
		hang: false,
		pinning: false,
		blind: false,
		sees: false,
		sweep: 0.0,
		stride_speed: 0.0,
		look_yaw: 0.0,
		calm: UPSTAIRS_FOR,
		rng,
		ambush: false,
		trail: VecDeque::new(),
		checked_arrival: false,
		memory: Vec::new(),
		searched: VecDeque::new(),
		recheck: None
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
