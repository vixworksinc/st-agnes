//! `--net-host` / `--net-join` self test.

use super::*;

/// `--net-host` / `--net-join`: two copies on this machine, one hosting, one joining.
/// The joiner stands in front of the host, who takes a screenshot of them.
#[allow(clippy::too_many_arguments)]
pub(super) fn net_test(
	time: Res<Time>,
	mut net: ResMut<Net>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut commands: Commands,
	mut done: Local<(bool, bool)>,
	mut exit: MessageWriter<AppExit>,
	mut guards: Query<&mut Guard>,
	mut sent: Local<bool>,
	(mut steps, mut heard, mut since, mut noise_ev, mut cursor, burst, ids): (
		Local<u32>,
		Local<u32>,
		Local<Option<f32>>,
		ResMut<Messages<Noise>>,
		Local<bevy::ecs::message::MessageCursor<Noise>>,
		Option<Res<crate::hazards::Burst>>,
		Query<&crate::pushable::PushId>
	)
) {
	let host = std::env::args().any(|a| a == "--net-host");
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if !done.0 && t > if host { 2.0 } else { 4.0 } {
		done.0 = true;
		let code = std::env::args()
			.skip_while(|a| a != "--net-join")
			.nth(1)
			.unwrap_or_else(|| "127.0.0.1".into());
		let r = if host {
			net.host("Host").map(|c| {
				let _ = std::fs::write("shots/code.txt", &c);
			})
		} else {
			net.join("Guest", &code)
		};
		info!("net-test: start {r:?}");
	}
	if t > 6.0 {
		// Both just outside the front: the joiner four metres in front of the host.
		player.pos = if host {
			Vec3::new(-2.0, 0.0, 19.0)
		} else {
			Vec3::new(-2.0 + (t * 0.8).sin() * 0.6, 0.0, 15.0)
		};
		player.yaw = if host { 0.0 } else { std::f32::consts::PI };
		player.pitch = -0.05;
	}
	// The joiner works the mod menu: the host should carry it out.
	// From here on, timed from when the two of us found each other (the clocks differ).
	// (Once the other one is loaded and standing at their test spot.)
	let other_z = if host { 15.0 } else { 19.0 };
	if since.is_none()
		&& net.ready
		&& net
			.remotes
			.iter()
			.any(|r| (r.st.pos.z - other_z).abs() < 0.5 && r.st.pos.y.abs() < 0.5)
	{
		*since = Some(t);
	}
	let Some(t0) = *since else { return };
	let t = t - t0 + 6.0;
	if !host && t > 10.0 && !*sent {
		*sent = true;
		send_order(crate::guard::Order::Hold(true));
		send_order(crate::guard::Order::Bring(player.pos));
	}
	for Noise(_, r) in cursor.read(&noise_ev) {
		if !host && (*r - 48.0).abs() < 0.01 {
			*heard += 1;
		}
	}
	// The rest of the co-op checks, one step at a time.
	if host {
		host_steps(
			t,
			&mut steps,
			&net,
			&mut story,
			&mut guards,
			&player,
			&mut noise_ev,
			&mut commands,
			&ids
		);
	} else {
		client_steps(
			t,
			&mut steps,
			&net,
			&mut story,
			*heard,
			&mut commands,
			burst.as_deref(),
			&ids
		);
	}
	let _ = &mut done.1;
	if t > if host { 29.0 } else { 27.0 } {
		info!(
			"net-test: {} ready={} me={} seed={} sees {:?}",
			if host { "host" } else { "client" },
			net.ready,
			net.my_id,
			SEED.load(Ordering::Relaxed),
			net.remotes
				.iter()
				.map(|r| (r.name.clone(), r.st.pos))
				.collect::<Vec<_>>()
		);
		for g in &guards {
			info!(
				"net-test: guard {} held {} at {:?}, {:.1} m from me",
				g.id,
				g.held,
				g.pos,
				g.pos.distance(player.pos)
			);
		}
		exit.write(AppExit::Success);
	}
}

/// True once, the first frame `t` passes `at` while the test is on step `n`.
fn step(
	t: f32,
	n: u32,
	at: f32,
	steps: &mut u32
) -> bool {
	if *steps == n && t > at {
		*steps += 1;
		true
	} else {
		false
	}
}

/// The hosting copy's side of the co-op checks.
#[allow(clippy::too_many_arguments)]
fn host_steps(
	t: f32,
	steps: &mut u32,
	net: &Net,
	story: &mut Story,
	guards: &mut Query<&mut Guard>,
	player: &Player,
	noise_ev: &mut Messages<Noise>,
	commands: &mut Commands,
	ids: &Query<&crate::pushable::PushId>
) {
	let pinned = net.remotes.iter().any(|r| r.st.struggling);
	// (The guest's clock can be a couple of seconds ahead: go by what they're seen doing.)
	if (pinned || t > 16.0) && step(t, 0, 7.0, steps) {
		let g = guards.iter().find(|g| g.id == 0).map(|g| g.pos).unwrap_or_default();
		send_order(crate::guard::Order::Firecracker(g + Vec3::X));
		info!("net-test: host's firecracker goes off by the guard");
	}
	if step(t, 1, 7.0, steps) {
		let at = Vec3::new(
			-30.0,
			1.25,
			-crate::maps::extension::CORR + crate::maps::extension::PART + 0.12
		);
		share(EV_BURST, at, 0.0);
		noise_ev.write(Noise(player.pos, 48.0));
		info!(
			"net-test: host shares a pipe burst and a bang; guard stun {:.0}",
			guards.iter().find(|g| g.id == 0).map(|g| g.stun).unwrap_or(-1.0)
		);
	}
	if step(t, 4, 21.5, steps) {
		info!(
			"net-test: host sees the guest caught {}; {} chairs numbered",
			net.remotes.first().is_some_and(|r| r.st.caught),
			ids.iter().count()
		);
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk("shots/net.png"));
	}
	if step(t, 2, 17.0, steps) {
		// As if he'd just finished the guest off: he should get up and come for the host.
		send_order(crate::guard::Order::Hold(false));
		if let Some(mut g) = guards.iter_mut().find(|g| g.id == 0) {
			g.stun = 0.0;
			g.mode = crate::guard::Mode::Tackle(0.0);
		}
	}
	if step(t, 3, 20.5, steps) {
		info!(
			"net-test: guard after the guest died: chasing {}",
			guards
				.iter()
				.find(|g| g.id == 0)
				.is_some_and(|g| matches!(g.mode, crate::guard::Mode::Chase))
		);
	}
	if step(t, 5, 23.0, steps) {
		story.fall = Some(0.0);
		info!("net-test: host goes down the shaft");
	}
}

/// The joining copy's side of the co-op checks.
#[allow(clippy::too_many_arguments)]
fn client_steps(
	t: f32,
	steps: &mut u32,
	net: &Net,
	story: &mut Story,
	heard: u32,
	commands: &mut Commands,
	burst: Option<&crate::hazards::Burst>,
	ids: &Query<&crate::pushable::PushId>
) {
	if step(t, 0, 12.0, steps) {
		crate::struggle::tackled(story, "net test");
		info!("net-test: client pinned, struggling {}", story.struggle.is_some());
	}
	if step(t, 1, 15.0, steps) {
		info!(
			"net-test: client struggling after the firecracker: {}",
			story.struggle.is_some()
		);
	}
	if step(t, 2, 16.0, steps) {
		info!(
			"net-test: client sees the burst {} and heard {} bang(s); {} chairs numbered",
			burst.is_some_and(|b| b.active.is_some()),
			heard,
			ids.iter().count()
		);
		story.outcome = crate::story::Outcome::Caught("net test".into());
	}
	if step(t, 3, 21.5, steps) {
		info!(
			"net-test: client dead, spectating {} (watching {:?})",
			crate::spectate::active(),
			net.remotes.first().map(|r| r.name.clone())
		);
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk("shots/spectate.png"));
	}
	if step(t, 4, 25.5, steps) {
		info!(
			"net-test: client in the same ending {} (outcome {:?})",
			story.fall.is_some(),
			story.outcome
		);
	}
}

/// `--net3-host` / `--net3-join NAME`: several copies on this machine, one hosting and the
/// rest joining by address, nobody moved: logs where each one stands every two seconds.
pub(super) fn net3_test(
	time: Res<Time>,
	mut net: ResMut<Net>,
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut st: Local<(bool, f32)>,
	mut exit: MessageWriter<AppExit>
) {
	let host = std::env::args().any(|a| a == "--net3-host");
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if !st.0 && t > 3.0 {
		st.0 = true;
		let name = std::env::args().skip_while(|a| a != "--net3-join").nth(1).unwrap_or_else(|| "Guest".into());
		let r = if host { net.host("Host").map(|_| ()) } else { net.join(&name, "127.0.0.1") };
		info!("net3: start {r:?}");
	}
	if t - st.1 >= 2.0 {
		st.1 = t;
		let others: Vec<String> = net.remotes.iter().map(|r| format!("{}@{:.1},{:.1},{:.1}", r.id, r.st.pos.x, r.st.pos.y, r.st.pos.z)).collect();
		info!(
			"net3: t {t:.0} id {} at {:.2},{:.2},{:.2} vel_y {:.2} ground {} others {others:?}",
			net.my_id, player.pos.x, player.pos.y, player.pos.z, player.vel.y, player.on_ground
		);
	}
	if t > 55.0 {
		exit.write(AppExit::Success);
	}
}

/// `--net-school-host --school` and `--net-school-join` (started at the hospital): the guest
/// follows the host to the school, both find the same pages in the same places, and a page
/// either of them takes is taken for both.
#[allow(clippy::too_many_arguments)]
pub(super) fn school_test(
	mut commands: Commands,
	time: Res<Time>,
	map: Res<crate::world::MapChoice>,
	mut net: ResMut<Net>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut menu: ResMut<crate::settings::Menu>,
	mut slender: ResMut<crate::slender::Slender>,
	pages: Query<(Entity, &crate::slender::spawn::Page, &GlobalTransform)>,
	mut st: Local<(bool, Option<f32>, u32)>,
	mut exit: MessageWriter<AppExit>
) {
	let host = std::env::args().any(|a| a == "--net-school-host");
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	controls.locked = true;
	if !st.0 && t > if host { 2.0 } else { 5.0 } {
		st.0 = true;
		let r = if host { net.host("Host").map(|_| ()) } else { net.join("Guest", "127.0.0.1") };
		// (From the menu nothing is placed until after this.)
		for (e, ..) in &pages {
			commands.entity(e).despawn();
		}
		info!("net-school: start {r:?}");
	}
	if t > 75.0 {
		warn!("net-school: FAILED, gave up at step {}", st.2);
		exit.write(AppExit::Success);
	}
	if !net.ready {
		return;
	}
	if !host && *map != net.level() {
		if !menu.restart {
			info!("net-school: guest at {:?}, host at {:?}: following", *map, net.level());
			menu.level = Some(net.level());
			menu.restart = true;
		}
		return;
	}
	player.pos = Vec3::new(if host { 0.0 } else { 1.5 }, 0.0, -18.0);
	player.vel = Vec3::ZERO;
	let met = net.remotes.iter().any(|r| (r.st.pos.z + 18.0).abs() < 0.5);
	if !met || pages.iter().count() < 8 {
		return;
	}
	let t0 = *st.1.get_or_insert(t);
	let t = t - t0;
	if step(t, 0, 0.5, &mut st.2) {
		let mut at: Vec<_> = pages.iter().map(|(_, p, g)| (p.index, (g.translation() * 10.0).round().as_ivec3())).collect();
		at.sort_by_key(|p| p.0);
		info!("net-school: map {:?} pages {at:?}", *map);
	}
	if step(t, 1, 2.0, &mut st.2) {
		slender.got[if host { 1 } else { 6 }] = true;
	}
	if step(t, 2, 9.0, &mut st.2) {
		let got: Vec<usize> = (0..8).filter(|i| slender.got[*i]).collect();
		info!("net-school: {} has pages {got:?} (want [1, 6])", if host { "host" } else { "guest" });
	}
	if t > 12.0 {
		exit.write(AppExit::Success);
	}
}
