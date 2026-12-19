//! Send and receive everything, every frame: the `pump` system, split into the
//! outgoing steps and one handler per packet type.

use super::*;
use crate::characters::clips::Act;

/// Send and receive everything, every frame.
#[allow(clippy::too_many_arguments)]
pub(super) fn pump(
	time: Res<Time>,
	mut net: ResMut<Net>,
	player: Res<Player>,
	mut story: ResMut<Story>,
	flashlight: Option<Res<crate::viewmodel::FlashlightState>>,
	mut guards: Query<(&mut Guard, &mut Transform)>,
	mut noise_out: MessageWriter<Noise>,
	mut voice: MessageWriter<VoiceIn>,
	look: Res<crate::customize::Look>,
	lift: Res<crate::lift::LiftState>
) {
	if !net.active() {
		return;
	}
	let now = time.elapsed_secs();
	let dt = time.delta_secs();

	say_hello(&mut net, dt);
	knock(&mut net, dt);

	// Everything queued by other modules.
	for p in OUTBOX.lock().unwrap().drain(..) {
		net.broadcast(&p);
	}

	send_state(&mut net, dt, &player, &story, &flashlight, &guards, lift.rides);
	send_look(&mut net, dt, &look.0);

	for (from, pkt) in receive(&mut net) {
		if pkt.is_empty() {
			continue;
		}
		handle_packet(
			&mut net,
			now,
			from,
			&pkt,
			&mut story,
			&mut guards,
			&mut noise_out,
			&mut voice
		);
	}

	// Drop anyone we haven't heard from in a while.
	// (In the story they may only be busy building the next place: that's quiet, not gone.)
	let more = if crate::journey::on() { 32.0 } else { 0.0 };
	net.remotes.retain(|x| now - x.last < 6.0 + more);
	net.peers.retain(|p| now - p.last < 8.0 + more);
	OTHERS.store(net.remotes.len().min(255) as u8, Ordering::Relaxed);
}

/// Joining: say hello until the host answers.
fn say_hello(
	net: &mut Net,
	dt: f32
) {
	if is_client() && !net.ready {
		net.hello_t -= dt;
		if net.hello_t <= 0.0 {
			net.hello_t = 0.5;
			let mut p = vec![HELLO];
			p.extend_from_slice(&net.token.to_le_bytes());
			p.extend_from_slice(format!("{}\n{}", net.addr_text(), net.name).as_bytes());
			let h = net.host.unwrap();
			net.send_to(h, &p);
		}
	}
}

/// Knock on each other's addresses until the routers let us talk directly.
fn knock(
	net: &mut Net,
	dt: f32
) {
	net.punch_t -= dt;
	if net.punch_t <= 0.0 {
		net.punch_t = 0.25;
		let mut p = vec![PUNCH];
		p.extend_from_slice(&net.token.to_le_bytes());
		let mut knock: Vec<SocketAddr> = Vec::new();
		if matches!(net.host, Some(Route::Relay(_))) {
			knock.extend(net.host_addrs.iter().copied());
		}
		for peer in &net.peers {
			if matches!(peer.route, Route::Relay(_)) {
				knock.extend(peer.try_addrs.iter().copied());
			}
		}
		for a in knock {
			net.send_to(Route::Udp(a), &p);
		}
	}
}

/// What we are doing right now, as the others are told it.
fn local_state(
	player: &Player,
	story: &Story,
	flashlight: &Option<Res<crate::viewmodel::FlashlightState>>,
	rides: crate::lift::Rides
) -> RemoteState {
	RemoteState {
		pos:        player.pos,
		vel:        player.vel,
		yaw:        player.yaw,
		pitch:      player.pitch,
		height:     player.height,
		speed:      player.speed,
		bob:        player.bob_time,
		on_ground:  player.on_ground,
		sprinting:  player.sprinting,
		torch:      flashlight.as_ref().is_some_and(|f| f.on),
		hidden:     player.hide.is_some(),
		crouching:  player.crouching,
		struggling: story.struggle.is_some(),
		caught:     matches!(story.outcome, crate::story::Outcome::Caught(_)),
		rides,
		ghost:      crate::mods::invisible() || crate::tv::watching(),
		escaped:    story.outcome == crate::story::Outcome::Escaped
	}
}

/// Our own state, 20 times a second (and, from the host, the guard's).
fn send_state(
	net: &mut Net,
	dt: f32,
	player: &Player,
	story: &Story,
	flashlight: &Option<Res<crate::viewmodel::FlashlightState>>,
	guards: &Query<(&mut Guard, &mut Transform)>,
	rides: crate::lift::Rides
) {
	net.send_t -= dt;
	if net.send_t <= 0.0 && net.ready {
		net.send_t = 0.05;
		let me = local_state(player, story, flashlight, rides);
		let p = state_packet(net.my_id, &net.name, &me);
		net.broadcast(&p);
		// The host also sends where the guard is.
		if is_host() && !crate::world::school() {
			for (g, _) in guards {
				let p = guard_packet(g);
				net.broadcast(&p);
			}
		}
	}
}

/// How we look, every couple of seconds (the customiser's compact encoding).
fn send_look(
	net: &mut Net,
	dt: f32,
	look: &crate::customize::Appearance
) {
	net.look_t -= dt;
	if net.look_t <= 0.0 && net.ready {
		net.look_t = 2.0;
		let mut p = vec![LOOK, net.my_id];
		p.extend(crate::customize::wire::encode(look));
		net.broadcast(&p);
	}
}

/// Everything that has arrived, by socket and by the broker.
fn receive(net: &mut Net) -> Vec<(Route, Vec<u8>)> {
	let mut buf = [0u8; 4096];
	let mut incoming: Vec<(Route, Vec<u8>)> = Vec::new();
	while let Some(Ok((n, from))) = net.sock.as_ref().map(|s| s.recv_from(&mut buf)) {
		incoming.push((Route::Udp(from), buf[..n].to_vec()));
	}
	if let Some(l) = &net.lobby {
		incoming.extend(l.recv().into_iter().map(|(t, p)| (Route::Relay(t), p)));
	}
	incoming
}

#[allow(clippy::too_many_arguments)]
fn handle_packet(
	net: &mut Net,
	now: f32,
	from: Route,
	pkt: &[u8],
	story: &mut Story,
	guards: &mut Query<(&mut Guard, &mut Transform)>,
	noise_out: &mut MessageWriter<Noise>,
	voice: &mut MessageWriter<VoiceIn>
) {
	let mut r = Rd(pkt, 1);
	match pkt[0] {
		HELLO if is_host() => on_hello(net, now, from, pkt),
		WELCOME if is_client() && !net.ready => on_welcome(net, pkt),
		STATE => on_state(net, now, pkt, &mut r),
		VOICE => on_voice(net, pkt, &mut r, voice),
		// (At the school what hunts you is yours alone.)
		GUARD | TACKLE | ESCAPE if crate::world::school() => {}
		GUARD if is_client() => on_guard(now, &mut r, story, guards),
		TACKLE if is_client() => on_tackle(net, &mut r, story),
		ESCAPE if is_host() => on_escape(net, &mut r, guards),
		PUNCH => on_punch(net, from, pkt),
		ORDER if is_host() => on_order(&mut r),
		WORLD => on_world(net, pkt, &mut r),
		THROW => on_throw(net, pkt, &mut r),
		RESCUE if is_client() => {
			crate::struggle::FREED.store(true, std::sync::atomic::Ordering::Relaxed);
		}
		FILE => on_file(net, pkt, &mut r),
		JOURNEY if is_client() => crate::journey::share::heard(pkt),
		TAKEN => {
			if let (Some(id), Some(i)) = (r.u8(), r.u8()) {
				if id != net.my_id {
					if is_host() {
						net.relay(id, pkt);
					}
					crate::journey::share::took(i);
				}
			}
		}
		NOISE => on_noise(net, pkt, &mut r, noise_out),
		EVENT => on_event(net, pkt, &mut r),
		PUSH if is_client() => on_push(&mut r),
		LOOK => on_look(net, pkt, &mut r),
		LIFT if is_client() => crate::lift::shared::heard_news(r.rest()),
		LIFT_PRESS if is_host() => crate::lift::shared::heard_press(r.rest()),
		_ => {}
	}
}

/// The host: someone says hello. Remember them (once) and welcome them.
fn on_hello(
	net: &mut Net,
	now: f32,
	from: Route,
	pkt: &[u8]
) {
	let Some(tok) = pkt.get(1..5).map(|b| u32::from_le_bytes(b.try_into().unwrap())) else {
		return;
	};
	let text = String::from_utf8_lossy(&pkt[5..]).to_string();
	let (addrs, name) = text.split_once('\n').unwrap_or(("", &text));
	let route = match net.peers.iter().find(|p| p.token == tok) {
		Some(p) => p.route,
		None => from
	};
	let id = match net.peers.iter().find(|p| p.token == tok) {
		Some(p) => p.id,
		None if net.peers.len() + 1 >= MAX_PLAYERS => {
			// Full: id 0 tells them so.
			info!("net: {name} can't join, the game is full");
			let mut p = vec![WELCOME, 0];
			p.extend_from_slice(&SEED.load(Ordering::Relaxed).to_le_bytes());
			net.send_to(from, &p);
			return;
		}
		None => {
			let id = net.next_id;
			net.next_id = net.next_id.wrapping_add(1).max(2);
			net.peers.push(Peer {
				route: from,
				token: tok,
				id,
				last: now,
				try_addrs: parse_addrs(addrs)
			});
			info!("net: {name} joined as {id} via {from:?}");
			id
		}
	};
	let mut p = vec![WELCOME, id];
	p.extend_from_slice(&SEED.load(Ordering::Relaxed).to_le_bytes());
	p.extend_from_slice(net.addr_text().as_bytes());
	net.send_to(route, &p);
}

/// The client: the host welcomed us, with our id and the world seed.
fn on_welcome(
	net: &mut Net,
	pkt: &[u8]
) {
	let Some(&id) = pkt.get(1) else { return };
	if id == 0 {
		net.status = format!("That game is full ({MAX_PLAYERS} players).");
		net.host = None;
		net.lobby = None;
		return;
	}
	net.my_id = id;
	MY_ID.store(id, Ordering::Relaxed);
	if let Some(s) = pkt.get(2..10) {
		SEED.store(u64::from_le_bytes(s.try_into().unwrap()), Ordering::Relaxed);
	}
	net.host_addrs = parse_addrs(&String::from_utf8_lossy(pkt.get(10..).unwrap_or(&[])));
	net.ready = true;
	net.status = "Joined.".into();
	info!("net: joined as {}", net.my_id);
}

/// Someone else's state: update (or add) their body, and pass it on if we're the host.
fn on_state(
	net: &mut Net,
	now: f32,
	pkt: &[u8],
	r: &mut Rd
) {
	let Some(id) = r.u8() else { return };
	if id == net.my_id {
		return;
	}
	let Some((st, name)) = read_state(r) else { return };
	// Only from someone in this game (a copy left over from another session can still be
	// sending to this address, and would fight over a player's body).
	if is_host() && !net.peers.iter().any(|p| p.id == id) {
		return;
	}
	if is_host() {
		if let Some(p) = net.peers.iter_mut().find(|p| p.id == id) {
			p.last = now;
		}
		net.relay(id, pkt);
	}
	match net.remotes.iter_mut().find(|x| x.id == id) {
		Some(x) => {
			x.st = st;
			x.name = name;
			x.last = now;
		}
		None => net.remotes.push(Remote {
			id,
			name,
			st,
			shown: st.pos,
			last: now,
			body: Vec::new(),
			tag: None,
			dead: st.caught.then_some(crate::characters::clips::DEATH_SECS),
			top: st.pos.y,
			acted: false,
			fought: 99.0,
			torch: None,
			gait: Gait::default(),
			look: None,
			built: None
		})
	}
}

/// Someone's customised character: keep it for their body, and pass it on if we host.
fn on_look(
	net: &mut Net,
	pkt: &[u8],
	r: &mut Rd
) {
	let Some(id) = r.u8() else { return };
	if id == net.my_id {
		return;
	}
	if is_host() {
		net.relay(id, pkt);
	}
	let Some(look) = crate::customize::wire::decode(r.rest()) else {
		return;
	};
	if let Some(x) = net.remotes.iter_mut().find(|x| x.id == id) {
		if x.look.as_ref() != Some(&look) {
			x.look = Some(look);
		}
	}
}

fn on_voice(
	net: &mut Net,
	pkt: &[u8],
	r: &mut Rd,
	voice: &mut MessageWriter<VoiceIn>
) {
	let (Some(id), Some(chan), Some(pos)) = (r.u8(), r.u8(), r.v()) else {
		return;
	};
	if net.dead(id) {
		return;
	}
	if is_host() {
		net.relay(id, pkt);
	}
	let s: Vec<i16> = crate::voice::decode(r.rest());
	voice.write(VoiceIn {
		id,
		pos,
		chan,
		samples: s
	});
}

/// The client: where the host's guard is. Put ours there.
fn on_guard(
	now: f32,
	r: &mut Rd,
	story: &mut Story,
	guards: &mut Query<(&mut Guard, &mut Transform)>
) {
	let Some(id) = r.u8() else { return };
	let (Some(pos), Some(yaw), Some(light), Some(mode)) = (r.v(), r.f(), r.u8(), r.u8()) else {
		return;
	};
	if let Some((mut g, mut t)) = guards.iter_mut().find(|(g, _)| g.id == id) {
		g.pos = pos;
		g.yaw = yaw;
		g.light_on = light != 0;
		g.mode = match mode {
			1 => Mode::Chase,
			2 => Mode::Tackle(0.0),
			_ => Mode::Patrol
		};
		t.translation = pos;
		t.rotation = Quat::from_rotation_y(yaw);
		if let Some(m) = r.u8() {
			g.held = m & 1 != 0;
			g.blind = m & 2 != 0;
			// Whether he has eyes on someone (the chase music here) and
			// whether the final ambush has been sprung (the jumpscare, RUN).
			g.sees = m & 4 != 0;
			// Head first through the lift's roof hatch.
			g.hang = m & 16 != 0;
			g.gone = m & 32 != 0;
			if g.hang {
				t.rotation *= Quat::from_rotation_x(std::f32::consts::PI);
			}
			let ambush = m & 8 != 0;
			if ambush && !g.ambush && story.ambush.is_none() && story.outcome == crate::story::Outcome::Playing {
				story.ambush = Some(now);
			}
			g.ambush = ambush;
			if let (Some(code), Some(t)) = (r.u8(), r.f()) {
				let new = Act::from_code(code, t);
				// Ours has run on since the last message: only follow if it's really elsewhere.
				let (was, now) = (g.act.code(), new.code());
				if was.0 != now.0 || (was.1 - now.1).abs() > 0.2 {
					g.act = new;
				}
			}
		}
	}
}

/// The client: the host says the guard has tackled someone; if it's us, down we go.
fn on_tackle(
	net: &mut Net,
	r: &mut Rd,
	story: &mut Story
) {
	let Some(id) = r.u8() else { return };
	if id == net.my_id {
		let msg = String::from_utf8_lossy(r.rest()).to_string();
		if story.struggle.is_none() {
			crate::struggle::tackled(story, &msg);
		}
	}
}

/// The host: someone threw the guard off; push him away and stun him.
fn on_escape(
	net: &mut Net,
	r: &mut Rd,
	guards: &mut Query<(&mut Guard, &mut Transform)>
) {
	let Some(id) = r.u8() else { return };
	let at = net.remotes.iter().find(|x| x.id == id).map(|x| x.st.pos);
	let Some(at) = at else { return };
	if let Some(mut g) = crate::guard::yours(guards.iter_mut().map(|(g, _)| g), at) {
		let away = Vec3::new(g.pos.x - at.x, 0.0, g.pos.z - at.z).normalize_or_zero();
		g.pos += away * 0.8;
		// The same daze as when the host throws him off.
		g.stun = 4.0;
	}
}

/// A knock got through: remember the direct route, and knock back if it's news.
fn on_punch(
	net: &mut Net,
	from: Route,
	pkt: &[u8]
) {
	let (Route::Udp(addr), Some(tok)) = (from, pkt.get(1..5).map(|b| u32::from_le_bytes(b.try_into().unwrap()))) else {
		return;
	};
	let mut changed = false;
	if is_host() {
		if let Some(p) = net.peers.iter_mut().find(|p| p.token == tok) {
			changed = p.route != from;
			p.route = from;
		}
	} else if tok == 0 && net.host != Some(from) {
		changed = true;
		net.host = Some(from);
	}
	if changed {
		info!("net: direct line to {addr}");
		let mut p = vec![PUNCH];
		p.extend_from_slice(&net.token.to_le_bytes());
		net.send_to(from, &p);
	}
}

/// The host: a client's mod menu order, for the guard.
fn on_order(r: &mut Rd) {
	if let Some(o) = read_order(r) {
		crate::guard::ORDERS.lock().unwrap().push(o);
	}
}

/// A change to the building from someone else.
fn on_world(
	net: &mut Net,
	pkt: &[u8],
	r: &mut Rd
) {
	let (Some(id), Some(what), Some(which)) = (r.u8(), r.u8(), r.u8()) else {
		return;
	};
	if id == net.my_id {
		return;
	}
	if is_host() {
		net.relay(id, pkt);
	}
	WORLD_IN.lock().unwrap().push((what, which));
}

fn on_throw(
	net: &mut Net,
	pkt: &[u8],
	r: &mut Rd
) {
	let (Some(id), Some(from), Some(vel)) = (r.u8(), r.v(), r.v()) else {
		return;
	};
	if id == net.my_id {
		return;
	}
	if is_host() {
		net.relay(id, pkt);
	}
	THROWS_IN.lock().unwrap().push((from, vel));
}

fn on_file(
	net: &mut Net,
	pkt: &[u8],
	r: &mut Rd
) {
	let (Some(id), Some(i)) = (r.u8(), r.u8()) else { return };
	if id == net.my_id {
		return;
	}
	if is_host() {
		net.relay(id, pkt);
	}
	FILES_IN.lock().unwrap().push(i);
}

fn on_noise(
	net: &mut Net,
	pkt: &[u8],
	r: &mut Rd,
	noise_out: &mut MessageWriter<Noise>
) {
	// Someone's sound: heard here too, from where they are (and the guard hears it on the host).
	let (Some(id), Some(at), Some(rad)) = (r.u8(), r.v(), r.f()) else {
		return;
	};
	if id == net.my_id {
		return;
	}
	if is_host() {
		net.relay(id, pkt);
	}
	ECHOES.lock().unwrap().push((at, rad));
	noise_out.write(Noise(at, rad));
}

fn on_event(
	net: &mut Net,
	pkt: &[u8],
	r: &mut Rd
) {
	let (Some(id), Some(kind), Some(at), Some(v)) = (r.u8(), r.u8(), r.v(), r.f()) else {
		return;
	};
	if id == net.my_id {
		return;
	}
	if is_host() {
		net.relay(id, pkt);
	}
	EVENTS_IN.lock().unwrap().push((kind, at, v));
}

/// The client: where the host's wheelchairs have rolled to.
fn on_push(r: &mut Rd) {
	let Some(n) = r.u8() else { return };
	let mut list = PUSH_IN.lock().unwrap();
	for _ in 0..n {
		let (Some(a), Some(b)) = (r.u8(), r.u8()) else { break };
		let (Some(x), Some(z), Some(yaw)) = (r.f(), r.f(), r.f()) else {
			break;
		};
		list.push((u16::from_le_bytes([a, b]), x, z, yaw));
	}
}
