//! Co-op over UDP. One player hosts (port 7777); the others join by IP. The host
//! runs the guard and passes everyone's position, voice and noises on to the
//! others. Everyone else's body walks round your world with their name over it.
//!
//! The guard goes after whichever player is nearest him: if that's someone on
//! another machine, the host tells them they've been tackled, and they tell the
//! host if they threw him off.

use std::{
	net::{SocketAddr, UdpSocket},
	sync::atomic::Ordering
};

use bevy::prelude::*;

use crate::{
	body::{Gait, Part, PoseIn},
	guard::{Guard, Mode},
	player::{Hide, Player, WorldCamera},
	story::{Noise, Story}
};

mod avatars;
mod channels;
mod net_test;
mod protocol;
mod pump;
mod sync;
mod target;
mod witness_test;

use channels::*;
pub use channels::{
	emit, is_client, is_host, not_client, others, send_order, send_pushes, share, share_throw, take_events,
	take_pushes, take_throws, MY_ID, SEED
};
pub use protocol::{JOURNEY, TAKEN};
use protocol::*;
pub use protocol::{state_packet, ESCAPE, EV_BANG, EV_BURST, EV_FALL, LIFT, LIFT_PRESS, RESCUE, VOICE};
pub use target::{Target, Targets};

pub const PORT: u16 = 7777;

pub struct NetPlugin;

impl Plugin for NetPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.insert_resource(Net::default())
			.insert_resource(Targets::default())
			.add_message::<VoiceIn>()
			.add_systems(PreUpdate, (pump::pump, target::target).chain())
			.add_systems(PostUpdate, sync::forward_noise)
			.add_systems(Update, (sync::sync_files, sync::sync_world))
			.add_systems(
				Update,
				(
					net_test::net_test.run_if(|| std::env::args().any(|a| a == "--net-host" || a == "--net-join")),
					net_test::school_test.run_if(|| std::env::args().any(|a| a.starts_with("--net-school"))),
					net_test::net3_test.run_if(|| std::env::args().any(|a| a == "--net3-host" || a == "--net3-join")),
					witness_test::witness_test.run_if(|| std::env::args().any(|a| a == "--witness-test"))
				)
			)
			.add_systems(
				PostUpdate,
				(avatars::avatars, avatars::tags)
					.chain()
					.before(bevy::transform::TransformSystems::Propagate)
			);
	}
}

/// Players in one game, the host included.
pub const MAX_PLAYERS: usize = 4;

/// A voice packet that arrived: who, where they are, which channels, the samples.
#[derive(Message)]
pub struct VoiceIn {
	pub id:      u8,
	pub pos:     Vec3,
	pub chan:    u8,
	pub samples: Vec<i16>
}

#[derive(Clone, Copy, Default)]
pub struct RemoteState {
	pub pos:        Vec3,
	pub vel:        Vec3,
	pub yaw:        f32,
	pub pitch:      f32,
	pub height:     f32,
	pub speed:      f32,
	pub bob:        f32,
	pub on_ground:  bool,
	pub sprinting:  bool,
	pub torch:      bool,
	pub hidden:     bool,
	pub crouching:  bool,
	pub struggling: bool,
	pub caught:     bool,
	/// Mod menu: the guard can't see or catch them.
	pub ghost:      bool,
	/// The lift has them: they're drawn on our car, not where the last message had them.
	pub rides:      crate::lift::Rides,
	/// Made it out into the trees: done, the guard leaves them be.
	pub escaped:    bool
}

pub struct Remote {
	pub id:    u8,
	pub name:  String,
	pub st:    RemoteState,
	/// Where we're drawing them (eased toward `st.pos`).
	pub shown: Vec3,
	last:      f32,
	body:      Vec<(Part, Entity)>,
	tag:       Option<Entity>,
	torch:     Option<Entity>,
	/// Seconds since they were caught; and how high they last stood (a fall needs no acting).
	dead:      Option<f32>,
	/// The guard got them, and we saw it happen.
	acted:     bool,
	/// Seconds since they were last in a struggle.
	fought:    f32,
	top:       f32,
	gait:      Gait,
	/// How they asked to look, and what their body was last built from.
	look:      Option<crate::customize::Appearance>,
	built:     Option<crate::customize::Appearance>
}

/// How to reach someone: straight to their address, or through the broker by their token.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Route {
	Udp(SocketAddr),
	Relay(u32)
}

struct Peer {
	route:     Route,
	token:     u32,
	id:        u8,
	last:      f32,
	/// Addresses to try for a direct line, until one answers.
	try_addrs: Vec<SocketAddr>
}

#[derive(Resource, Default)]
pub struct Net {
	sock:        Option<UdpSocket>,
	pub my_id:   u8,
	pub name:    String,
	host:        Option<Route>,
	host_addrs:  Vec<SocketAddr>,
	peers:       Vec<Peer>,
	pub remotes: Vec<Remote>,
	next_id:     u8,
	send_t:      f32,
	hello_t:     f32,
	look_t:      f32,
	punch_t:     f32,
	/// Shown in the menu: "Joining...", errors.
	pub status:  String,
	/// Joined and welcomed (client), or hosting.
	pub ready:   bool,
	/// The game code, when there is one.
	pub code:    Option<String>,
	lobby:       Option<crate::lobby::Lobby>,
	/// Our token in the lobby (the host is 0).
	token:       u32,
	/// Our addresses, as told to the others: public (from STUN), then on the local network.
	my_addrs:    Vec<SocketAddr>
}

impl Net {
	/// Is this other player dead?
	pub fn dead(
		&self,
		id: u8
	) -> bool {
		self.remotes.iter().any(|x| x.id == id && x.st.caught)
	}

	/// Everyone else who's dead, for the blood.
	pub fn deaths(&self) -> Vec<(u8, crate::blood::Death)> {
		self.remotes
			.iter()
			.filter(|x| x.st.caught)
			.filter_map(|x| {
				Some((
					x.id,
					crate::blood::Death {
						t:    x.dead?,
						at:   x.shown,
						yaw:  x.st.yaw,
						dims: crate::customize::skeleton::Dims::from(&x.look.clone().unwrap_or_default()),
						seen: x.acted
					}
				))
			})
			.collect()
	}

	fn open_socket(
		&mut self,
		port: u16
	) -> Result<(), String> {
		let sock = UdpSocket::bind(("0.0.0.0", port))
			.or_else(|_| UdpSocket::bind(("0.0.0.0", 0)))
			.map_err(|e| format!("Couldn't open the network: {e}"))?;
		let port = sock.local_addr().map(|a| a.port()).unwrap_or(port);
		self.my_addrs.clear();
		if std::env::args().all(|a| a != "--no-punch") {
			if let Some(a) = crate::lobby::public_addr(&sock) {
				self.my_addrs.push(a);
			}
			if let Some(ip) = local_ip().and_then(|ip| ip.parse::<std::net::IpAddr>().ok()) {
				self.my_addrs.push(SocketAddr::new(ip, port));
			}
		}
		sock.set_nonblocking(true).ok();
		self.sock = Some(sock);
		Ok(())
	}

	fn addr_text(&self) -> String {
		self.my_addrs
			.iter()
			.map(|a| a.to_string())
			.collect::<Vec<_>>()
			.join(",")
	}

	/// Host a game: returns its code.
	pub fn host(
		&mut self,
		name: &str
	) -> Result<String, String> {
		self.open_socket(PORT)?;
		self.name = name.to_string();
		self.my_id = 1;
		self.next_id = 2;
		self.token = 0;
		self.ready = true;
		let seed = std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.map(|d| d.as_nanos() as u64)
			.unwrap_or(7)
			| 1;
		// (Which level it is goes with it, in two of its bits.)
		let seed = seed & !14 | if crate::journey::on() { 8 } else { 0 } | if crate::world::school() { 2 } else { 0 } | if crate::world::mall() { 4 } else { 0 };
		SEED.store(seed, Ordering::Relaxed);
		ROLE.store(1, Ordering::Relaxed);
		let code = crate::lobby::new_code();
		self.lobby = Some(crate::lobby::Lobby::open(&code, 0));
		self.code = Some(code.clone());
		self.status = format!("Game code: {code}");
		Ok(code)
	}

	/// Is it the story they're playing?
	pub fn story(&self) -> bool {
		SEED.load(Ordering::Relaxed) & 8 != 0
	}

	/// The level the game we've joined is on.
	pub fn level(&self) -> crate::world::MapChoice {
		if SEED.load(Ordering::Relaxed) & 4 != 0 {
			crate::world::MapChoice::Mall
		} else if SEED.load(Ordering::Relaxed) & 2 != 0 {
			crate::world::MapChoice::School
		} else {
			crate::world::MapChoice::Abandoned
		}
	}

	/// Out of the game: the others stop hearing from us, and drop us in a few seconds.
	pub fn leave(&mut self) {
		*self = Net::default();
		ROLE.store(0, Ordering::Relaxed);
		OTHERS.store(0, Ordering::Relaxed);
		MY_ID.store(0, Ordering::Relaxed);
		SEED.store(0, Ordering::Relaxed);
		OUTBOX.lock().unwrap().clear();
		EVENTS_OUT.lock().unwrap().clear();
		EVENTS_IN.lock().unwrap().clear();
		PUSH_IN.lock().unwrap().clear();
		ECHOES.lock().unwrap().clear();
		THROWS_IN.lock().unwrap().clear();
		WORLD_IN.lock().unwrap().clear();
		FILES_IN.lock().unwrap().clear();
	}

	/// Join by game code, or by IP address on the same network.
	pub fn join(
		&mut self,
		name: &str,
		code_or_ip: &str
	) -> Result<(), String> {
		let text = code_or_ip.trim();
		self.open_socket(0)?;
		self.name = name.to_string();
		self.token = (std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.map(|d| d.subsec_nanos())
			.unwrap_or(5)
			^ std::process::id().rotate_left(16))
			| 1;
		if text.contains('.') {
			let addr: SocketAddr = if text.contains(':') {
				text.parse()
			} else {
				format!("{text}:{PORT}").parse()
			}
			.map_err(|_| format!("\"{text}\" isn't an address"))?;
			self.host = Some(Route::Udp(addr));
			self.status = format!("Joining {addr}...");
		} else {
			let code = crate::lobby::clean_code(text);
			if code.len() != 5 {
				return Err("Game codes are 5 letters.".into());
			}
			self.lobby = Some(crate::lobby::Lobby::open(&code, self.token));
			self.host = Some(Route::Relay(0));
			self.status = format!("Looking for game {code}...");
			self.code = Some(code);
		}
		ROLE.store(2, Ordering::Relaxed);
		Ok(())
	}

	fn send_to(
		&mut self,
		route: Route,
		p: &[u8]
	) {
		match route {
			Route::Udp(a) => {
				if let Some(s) = &self.sock {
					let _ = s.send_to(p, a);
				}
			}
			Route::Relay(t) => {
				if let Some(l) = &mut self.lobby {
					l.send(t, p);
				}
			}
		}
	}

	/// To everyone else: the host sends to each peer, a client to the host.
	pub fn broadcast(
		&mut self,
		p: &[u8]
	) {
		if let Some(h) = self.host {
			self.send_to(h, p);
		}
		let routes: Vec<Route> = self.peers.iter().map(|p| p.route).collect();
		for r in routes {
			self.send_to(r, p);
		}
	}

	fn relay(
		&mut self,
		from: u8,
		p: &[u8]
	) {
		let routes: Vec<Route> = self.peers.iter().filter(|x| x.id != from).map(|x| x.route).collect();
		for r in routes {
			self.send_to(r, p);
		}
	}

	pub fn active(&self) -> bool {
		self.sock.is_some()
	}

	/// Whether we're talking straight to the host (or every peer), not through the broker.
	pub fn direct(&self) -> bool {
		self.host.is_none_or(|h| matches!(h, Route::Udp(_)))
			&& self.peers.iter().all(|p| matches!(p.route, Route::Udp(_)))
	}
}

/// This machine's address on the local network (what friends type to join).
fn local_ip() -> Option<String> {
	let s = UdpSocket::bind("0.0.0.0:0").ok()?;
	s.connect("8.8.8.8:80").ok()?;
	Some(s.local_addr().ok()?.ip().to_string())
}
