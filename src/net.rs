//! Co-op over UDP. One player hosts (port 7777); the others join by IP. The host
//! runs the guard and passes everyone's position, voice and noises on to the
//! others. Everyone else's body walks round your world with their name over it.
//!
//! The guard goes after whichever player is nearest him: if that's someone on
//! another machine, the host tells them they've been tackled, and they tell the
//! host if they threw him off.

use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Mutex;

use bevy::prelude::*;
use bevy::render::view::RenderLayers;

use crate::body::{Gait, Part, PoseIn};
use crate::guard::{Guard, Mode};
use crate::player::{Hide, Player, WorldCamera};
use crate::story::{Noise, Story};

pub const PORT: u16 = 7777;

static ROLE: AtomicU8 = AtomicU8::new(0);
pub static MY_ID: AtomicU8 = AtomicU8::new(0);
/// The world seed everyone shares (where the files are). 0: pick one.
pub static SEED: AtomicU64 = AtomicU64::new(0);
static OUTBOX: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

pub fn is_host() -> bool {
    ROLE.load(Ordering::Relaxed) == 1
}
pub fn is_client() -> bool {
    ROLE.load(Ordering::Relaxed) == 2
}
/// How many other players are in the game right now.
static OTHERS: AtomicU8 = AtomicU8::new(0);
/// Whether anyone else is in the game (for code with no access to `Net`).
pub fn others() -> bool {
    OTHERS.load(Ordering::Relaxed) > 0
}
pub fn not_client() -> bool {
    !is_client()
}
/// Queue a packet for the host (from code that has no access to the socket).
pub fn emit(p: Vec<u8>) {
    OUTBOX.lock().unwrap().push(p);
}

// Packet types.
const HELLO: u8 = 1;
const WELCOME: u8 = 2;
const STATE: u8 = 3;
pub const VOICE: u8 = 4;
const GUARD: u8 = 5;
const TACKLE: u8 = 6;
pub const ESCAPE: u8 = 7;
const NOISE: u8 = 8;
const PUNCH: u8 = 9;
const ORDER: u8 = 10;
/// A file photographed by someone: [FILE, their id, cabinet index]. Shared so the
/// six files are one job for the whole team, and the ambush comes when the last
/// of them is done, whoever does it.
const FILE: u8 = 11;

/// A change to the building someone made: [WORLD, their id, what, which] (see `Shared`).
const WORLD: u8 = 12;
/// A thrown firecracker, so everyone sees it fly: [THROW, their id, from, velocity].
const THROW: u8 = 13;
/// The host's guard let go of whoever he had (a firecracker): [RESCUE].
pub const RESCUE: u8 = 14;
/// Something that happened here that everyone has to see at the same moment:
/// [EVENT, their id, kind, where, value]. Kinds: `EV_BURST`, `EV_FALL`, `EV_BANG`.
const EVENT: u8 = 15;
pub const EV_BURST: u8 = 1;
pub const EV_FALL: u8 = 2;
pub const EV_BANG: u8 = 3;
/// The host's wheelchairs where they've rolled to: [PUSH, n, (id u16, x, z, yaw) × n].
const PUSH: u8 = 16;
static EVENTS_OUT: Mutex<Vec<(u8, Vec3, f32)>> = Mutex::new(Vec::new());
static EVENTS_IN: Mutex<Vec<(u8, Vec3, f32)>> = Mutex::new(Vec::new());
/// Wheelchair positions from the host, waiting to be applied here.
static PUSH_IN: Mutex<Vec<(u16, f32, f32, f32)>> = Mutex::new(Vec::new());
/// Noises that came from someone else: played here, never sent back out.
static ECHOES: Mutex<Vec<(Vec3, f32)>> = Mutex::new(Vec::new());

/// Tell everyone else something happened here (in multiplayer; alone it goes nowhere).
pub fn share(kind: u8, at: Vec3, v: f32) {
    if is_host() || is_client() {
        EVENTS_OUT.lock().unwrap().push((kind, at, v));
    }
}

/// What the others shared of one kind since last asked.
pub fn take_events(kind: u8) -> Vec<(Vec3, f32)> {
    let mut all = EVENTS_IN.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|e| e.0 == kind);
    *all = rest;
    mine.into_iter().map(|e| (e.1, e.2)).collect()
}

/// Wheelchairs moved on the host since last asked.
pub fn take_pushes() -> Vec<(u16, f32, f32, f32)> {
    std::mem::take(&mut *PUSH_IN.lock().unwrap())
}

/// The host: where its wheelchairs are now.
pub fn send_pushes(list: &[(u16, f32, f32, f32)]) {
    for chunk in list.chunks(40) {
        let mut p = vec![PUSH, chunk.len() as u8];
        for (id, x, z, yaw) in chunk {
            p.extend_from_slice(&id.to_le_bytes());
            put_f(&mut p, *x);
            put_f(&mut p, *z);
            put_f(&mut p, *yaw);
        }
        emit(p);
    }
}

/// Thrown firecrackers from other machines, waiting to be drawn here.
static THROWS_IN: Mutex<Vec<(Vec3, Vec3)>> = Mutex::new(Vec::new());

/// Tell the others about a firecracker we threw.
pub fn share_throw(my_id: u8, from: Vec3, vel: Vec3) {
    let mut p = vec![THROW, my_id];
    put_v(&mut p, from);
    put_v(&mut p, vel);
    emit(p);
}

/// Firecrackers others threw since last asked.
pub fn take_throws() -> Vec<(Vec3, Vec3)> {
    std::mem::take(&mut *THROWS_IN.lock().unwrap())
}
/// Building changes from other machines, waiting to be made here.
static WORLD_IN: Mutex<Vec<(u8, u8)>> = Mutex::new(Vec::new());

/// Cabinet indices photographed on other machines, waiting to be marked here.
static FILES_IN: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// A guard order from the mod menu: carried out here on the host (or alone), else sent to the host.
pub fn send_order(o: crate::guard::Order) {
    use crate::guard::Order::*;
    if !is_client() {
        crate::guard::ORDERS.lock().unwrap().push(o);
        return;
    }
    let mut p = vec![ORDER];
    match o {
        Hold(v) => p.extend([1, v as u8]),
        Blind(v) => p.extend([2, v as u8]),
        Stun => p.push(3),
        SendAway(at) => {
            p.push(4);
            put_v(&mut p, at);
        }
        Bring(at) => {
            p.push(5);
            put_v(&mut p, at);
        }
        Refill => p.push(6),
        Firecracker(at) => {
            p.push(7);
            put_v(&mut p, at);
        }
    }
    emit(p);
}

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Net::default())
            .insert_resource(Target::default())
            .add_event::<VoiceIn>()
            .add_systems(PreUpdate, (pump, target).chain())
            .add_systems(PostUpdate, forward_noise)
            .add_systems(Update, (sync_files, sync_world))
            .add_systems(Update, net_test.run_if(|| std::env::args().any(|a| a == "--net-host" || a == "--net-join")))
            .add_systems(PostUpdate, (avatars, tags).chain().before(bevy::transform::TransformSystem::TransformPropagate));
    }
}

/// A voice packet that arrived: who, where they are, which channels, the samples.
#[derive(Event)]
pub struct VoiceIn {
    pub id: u8,
    pub pos: Vec3,
    pub chan: u8,
    pub samples: Vec<i16>,
}

#[derive(Clone, Copy, Default)]
pub struct RemoteState {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub height: f32,
    pub speed: f32,
    pub bob: f32,
    pub on_ground: bool,
    pub sprinting: bool,
    pub torch: bool,
    pub hidden: bool,
    pub crouching: bool,
    pub struggling: bool,
    pub caught: bool,
    /// Mod menu: the guard can't see or catch them.
    pub ghost: bool,
    /// Made it out into the trees: done, the guard leaves them be.
    pub escaped: bool,
}

pub struct Remote {
    pub id: u8,
    pub name: String,
    pub st: RemoteState,
    /// Where we're drawing them (eased toward `st.pos`).
    pub shown: Vec3,
    last: f32,
    body: Vec<(Part, Entity)>,
    tag: Option<Entity>,
    torch: Option<Entity>,
    gait: Gait,
}

/// How to reach someone: straight to their address, or through the broker by their token.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Route {
    Udp(SocketAddr),
    Relay(u32),
}

struct Peer {
    route: Route,
    token: u32,
    id: u8,
    last: f32,
    /// Addresses to try for a direct line, until one answers.
    try_addrs: Vec<SocketAddr>,
}

#[derive(Resource, Default)]
pub struct Net {
    sock: Option<UdpSocket>,
    pub my_id: u8,
    pub name: String,
    host: Option<Route>,
    host_addrs: Vec<SocketAddr>,
    peers: Vec<Peer>,
    pub remotes: Vec<Remote>,
    next_id: u8,
    send_t: f32,
    hello_t: f32,
    punch_t: f32,
    /// Shown in the menu: "Joining...", errors.
    pub status: String,
    /// Joined and welcomed (client), or hosting.
    pub ready: bool,
    /// The game code, when there is one.
    pub code: Option<String>,
    lobby: Option<crate::lobby::Lobby>,
    /// Our token in the lobby (the host is 0).
    token: u32,
    /// Our addresses, as told to the others: public (from STUN), then on the local network.
    my_addrs: Vec<SocketAddr>,
}

impl Net {
    fn open_socket(&mut self, port: u16) -> Result<(), String> {
        let sock = UdpSocket::bind(("0.0.0.0", port)).or_else(|_| UdpSocket::bind(("0.0.0.0", 0))).map_err(|e| format!("Couldn't open the network: {e}"))?;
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
        self.my_addrs.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(",")
    }

    /// Host a game: returns its code.
    pub fn host(&mut self, name: &str) -> Result<String, String> {
        self.open_socket(PORT)?;
        self.name = name.to_string();
        self.my_id = 1;
        self.next_id = 2;
        self.token = 0;
        self.ready = true;
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
        SEED.store(seed, Ordering::Relaxed);
        ROLE.store(1, Ordering::Relaxed);
        let code = crate::lobby::new_code();
        self.lobby = Some(crate::lobby::Lobby::open(&code, 0));
        self.code = Some(code.clone());
        self.status = format!("Game code: {code}");
        Ok(code)
    }

    /// Join by game code, or by IP address on the same network.
    pub fn join(&mut self, name: &str, code_or_ip: &str) -> Result<(), String> {
        let text = code_or_ip.trim();
        self.open_socket(0)?;
        self.name = name.to_string();
        self.token = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(5) ^ std::process::id().rotate_left(16)) | 1;
        if text.contains('.') {
            let addr: SocketAddr = if text.contains(':') { text.parse() } else { format!("{text}:{PORT}").parse() }.map_err(|_| format!("\"{text}\" isn't an address"))?;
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

    fn send_to(&mut self, route: Route, p: &[u8]) {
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
    pub fn broadcast(&mut self, p: &[u8]) {
        if let Some(h) = self.host {
            self.send_to(h, p);
        }
        let routes: Vec<Route> = self.peers.iter().map(|p| p.route).collect();
        for r in routes {
            self.send_to(r, p);
        }
    }

    fn relay(&mut self, from: u8, p: &[u8]) {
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
        self.host.is_none_or(|h| matches!(h, Route::Udp(_))) && self.peers.iter().all(|p| matches!(p.route, Route::Udp(_)))
    }
}

fn parse_addrs(s: &str) -> Vec<SocketAddr> {
    s.split(',').filter_map(|a| a.trim().parse().ok()).collect()
}

/// This machine's address on the local network (what friends type to join).
fn local_ip() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

// ---- little-endian packing --------------------------------------------------------

fn put_f(b: &mut Vec<u8>, v: f32) {
    b.extend_from_slice(&v.to_le_bytes());
}
fn put_v(b: &mut Vec<u8>, v: Vec3) {
    put_f(b, v.x);
    put_f(b, v.y);
    put_f(b, v.z);
}
struct Rd<'a>(&'a [u8], usize);
impl Rd<'_> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.0.get(self.1)?;
        self.1 += 1;
        Some(v)
    }
    fn f(&mut self) -> Option<f32> {
        let s = self.0.get(self.1..self.1 + 4)?;
        self.1 += 4;
        Some(f32::from_le_bytes(s.try_into().ok()?))
    }
    fn v(&mut self) -> Option<Vec3> {
        Some(Vec3::new(self.f()?, self.f()?, self.f()?))
    }
    fn rest(&self) -> &[u8] {
        &self.0[self.1.min(self.0.len())..]
    }
}

pub fn state_packet(id: u8, name: &str, s: &RemoteState) -> Vec<u8> {
    let mut b = vec![STATE, id];
    put_v(&mut b, s.pos);
    put_v(&mut b, s.vel);
    for v in [s.yaw, s.pitch, s.height, s.speed, s.bob] {
        put_f(&mut b, v);
    }
    let flags = s.on_ground as u8 | (s.sprinting as u8) << 1 | (s.torch as u8) << 2 | (s.hidden as u8) << 3 | (s.crouching as u8) << 4 | (s.struggling as u8) << 5 | (s.caught as u8) << 6 | (s.escaped as u8) << 7;
    b.push(flags);
    b.push(s.ghost as u8);
    let n = name.as_bytes();
    b.push(n.len().min(24) as u8);
    b.extend_from_slice(&n[..n.len().min(24)]);
    b
}

fn read_state(r: &mut Rd) -> Option<(RemoteState, String)> {
    let pos = r.v()?;
    let vel = r.v()?;
    let (yaw, pitch, height, speed, bob) = (r.f()?, r.f()?, r.f()?, r.f()?, r.f()?);
    let f = r.u8()?;
    let f2 = r.u8()?;
    let n = r.u8()? as usize;
    let name = String::from_utf8_lossy(r.rest().get(..n)?).to_string();
    Some((
        RemoteState {
            pos,
            vel,
            yaw,
            pitch,
            height,
            speed,
            bob,
            on_ground: f & 1 != 0,
            sprinting: f & 2 != 0,
            torch: f & 4 != 0,
            hidden: f & 8 != 0,
            crouching: f & 16 != 0,
            struggling: f & 32 != 0,
            caught: f & 64 != 0,
            ghost: f2 & 1 != 0,
            escaped: f & 128 != 0,
        },
        name,
    ))
}

/// Send and receive everything, every frame.
#[allow(clippy::too_many_arguments)]
fn pump(
    time: Res<Time>,
    mut net: ResMut<Net>,
    player: Res<Player>,
    mut story: ResMut<Story>,
    flashlight: Option<Res<crate::viewmodel::FlashlightState>>,
    mut guards: Query<(&mut Guard, &mut Transform)>,
    mut noise_out: EventWriter<Noise>,
    mut voice: EventWriter<VoiceIn>,
) {
    if !net.active() {
        return;
    }
    let now = time.elapsed_secs();
    let dt = time.delta_secs();

    // Joining: say hello until the host answers.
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

    // Knock on each other's addresses until the routers let us talk directly.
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

    // Everything queued by other modules.
    for p in OUTBOX.lock().unwrap().drain(..) {
        net.broadcast(&p);
    }

    // Our own state, 20 times a second.
    net.send_t -= dt;
    if net.send_t <= 0.0 && net.ready {
        net.send_t = 0.05;
        let me = RemoteState {
            pos: player.pos,
            vel: player.vel,
            yaw: player.yaw,
            pitch: player.pitch,
            height: player.height,
            speed: player.speed,
            bob: player.bob_time,
            on_ground: player.on_ground,
            sprinting: player.sprinting,
            torch: flashlight.as_ref().is_some_and(|f| f.on),
            hidden: player.hide.is_some(),
            crouching: player.crouching,
            struggling: story.struggle.is_some(),
            caught: matches!(story.outcome, crate::story::Outcome::Caught(_)),
            ghost: crate::mods::invisible() || crate::tv::watching(),
            escaped: story.outcome == crate::story::Outcome::Escaped,
        };
        let p = state_packet(net.my_id, &net.name, &me);
        net.broadcast(&p);
        // The host also sends where the guard is.
        if is_host() {
            if let Ok((g, _)) = guards.single() {
                let mut p = vec![GUARD];
                put_v(&mut p, g.pos);
                put_f(&mut p, g.yaw);
                p.push(g.light_on as u8);
                p.push(match g.mode {
                    Mode::Chase => 1,
                    Mode::Tackle(_) => 2,
                    _ => 0,
                });
                p.push(g.held as u8 | (g.blind as u8) << 1 | (g.sees as u8) << 2 | (g.ambush as u8) << 3);
                net.broadcast(&p);
            }
        }
    }

    // Receive.
    let mut buf = [0u8; 4096];
    let mut incoming: Vec<(Route, Vec<u8>)> = Vec::new();
    while let Some(Ok((n, from))) = net.sock.as_ref().map(|s| s.recv_from(&mut buf)) {
        incoming.push((Route::Udp(from), buf[..n].to_vec()));
    }
    if let Some(l) = &net.lobby {
        incoming.extend(l.recv().into_iter().map(|(t, p)| (Route::Relay(t), p)));
    }
    for (from, pkt) in incoming {
        if pkt.is_empty() {
            continue;
        }
        let mut r = Rd(&pkt, 1);
        match pkt[0] {
            HELLO if is_host() => {
                let Some(tok) = pkt.get(1..5).map(|b| u32::from_le_bytes(b.try_into().unwrap())) else { continue };
                let text = String::from_utf8_lossy(&pkt[5..]).to_string();
                let (addrs, name) = text.split_once('\n').unwrap_or(("", &text));
                let route = match net.peers.iter().find(|p| p.token == tok) {
                    Some(p) => p.route,
                    None => from,
                };
                let id = match net.peers.iter().find(|p| p.token == tok) {
                    Some(p) => p.id,
                    None => {
                        let id = net.next_id;
                        net.next_id = net.next_id.wrapping_add(1).max(2);
                        net.peers.push(Peer { route: from, token: tok, id, last: now, try_addrs: parse_addrs(addrs) });
                        info!("net: {name} joined as {id} via {from:?}");
                        id
                    }
                };
                let mut p = vec![WELCOME, id];
                p.extend_from_slice(&SEED.load(Ordering::Relaxed).to_le_bytes());
                p.extend_from_slice(net.addr_text().as_bytes());
                net.send_to(route, &p);
            }
            WELCOME if is_client() && !net.ready => {
                let Some(&id) = pkt.get(1) else { continue };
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
            STATE => {
                let Some(id) = r.u8() else { continue };
                if id == net.my_id {
                    continue;
                }
                let Some((st, name)) = read_state(&mut r) else { continue };
                if is_host() {
                    if let Some(p) = net.peers.iter_mut().find(|p| p.id == id) {
                        p.last = now;
                    }
                    net.relay(id, &pkt);
                }
                match net.remotes.iter_mut().find(|x| x.id == id) {
                    Some(x) => {
                        x.st = st;
                        x.name = name;
                        x.last = now;
                    }
                    None => net.remotes.push(Remote { id, name, st, shown: st.pos, last: now, body: Vec::new(), tag: None, torch: None, gait: Gait::default() }),
                }
            }
            VOICE => {
                let (Some(id), Some(chan), Some(pos)) = (r.u8(), r.u8(), r.v()) else { continue };
                if is_host() {
                    net.relay(id, &pkt);
                }
                let s: Vec<i16> = crate::voice::decode(r.rest());
                voice.write(VoiceIn { id, pos, chan, samples: s });
            }
            GUARD if is_client() => {
                let (Some(pos), Some(yaw), Some(light), Some(mode)) = (r.v(), r.f(), r.u8(), r.u8()) else { continue };
                if let Ok((mut g, mut t)) = guards.single_mut() {
                    g.pos = pos;
                    g.yaw = yaw;
                    g.light_on = light != 0;
                    g.mode = match mode {
                        1 => Mode::Chase,
                        2 => Mode::Tackle(0.0),
                        _ => Mode::Patrol,
                    };
                    t.translation = pos;
                    t.rotation = Quat::from_rotation_y(yaw);
                    if let Some(m) = r.u8() {
                        g.held = m & 1 != 0;
                        g.blind = m & 2 != 0;
                        // Whether he has eyes on someone (the chase music here) and
                        // whether the final ambush has been sprung (the jumpscare, RUN).
                        g.sees = m & 4 != 0;
                        let ambush = m & 8 != 0;
                        if ambush && !g.ambush && story.ambush.is_none() && story.outcome == crate::story::Outcome::Playing {
                            story.ambush = Some(now);
                        }
                        g.ambush = ambush;
                    }
                }
            }
            TACKLE if is_client() => {
                let Some(id) = r.u8() else { continue };
                if id == net.my_id {
                    let msg = String::from_utf8_lossy(r.rest()).to_string();
                    if story.struggle.is_none() {
                        crate::struggle::tackled(&mut story, &msg);
                    }
                }
            }
            ESCAPE if is_host() => {
                let Some(id) = r.u8() else { continue };
                let at = net.remotes.iter().find(|x| x.id == id).map(|x| x.st.pos);
                if let (Some(at), Ok((mut g, _))) = (at, guards.single_mut()) {
                    let away = Vec3::new(g.pos.x - at.x, 0.0, g.pos.z - at.z).normalize_or_zero();
                    g.pos += away * 0.8;
                    g.stun = 2.6;
                }
            }
            PUNCH => {
                let (Route::Udp(addr), Some(tok)) = (from, pkt.get(1..5).map(|b| u32::from_le_bytes(b.try_into().unwrap()))) else { continue };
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
            ORDER if is_host() => {
                use crate::guard::Order::*;
                let Some(code) = r.u8() else { continue };
                let o = match code {
                    1 => r.u8().map(|v| Hold(v != 0)),
                    2 => r.u8().map(|v| Blind(v != 0)),
                    3 => Some(Stun),
                    4 => r.v().map(SendAway),
                    5 => r.v().map(Bring),
                    6 => Some(Refill),
                    7 => r.v().map(Firecracker),
                    _ => None,
                };
                if let Some(o) = o {
                    crate::guard::ORDERS.lock().unwrap().push(o);
                }
            }
            WORLD => {
                let (Some(id), Some(what), Some(which)) = (r.u8(), r.u8(), r.u8()) else { continue };
                if id == net.my_id {
                    continue;
                }
                if is_host() {
                    net.relay(id, &pkt);
                }
                WORLD_IN.lock().unwrap().push((what, which));
            }
            THROW => {
                let (Some(id), Some(from), Some(vel)) = (r.u8(), r.v(), r.v()) else { continue };
                if id == net.my_id {
                    continue;
                }
                if is_host() {
                    net.relay(id, &pkt);
                }
                THROWS_IN.lock().unwrap().push((from, vel));
            }
            RESCUE if is_client() => {
                crate::struggle::FREED.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            FILE => {
                let (Some(id), Some(i)) = (r.u8(), r.u8()) else { continue };
                if id == net.my_id {
                    continue;
                }
                if is_host() {
                    net.relay(id, &pkt);
                }
                FILES_IN.lock().unwrap().push(i);
            }
            NOISE => {
                // Someone's sound: heard here too, from where they are (and the guard hears it on the host).
                let (Some(id), Some(at), Some(rad)) = (r.u8(), r.v(), r.f()) else { continue };
                if id == net.my_id {
                    continue;
                }
                if is_host() {
                    net.relay(id, &pkt);
                }
                ECHOES.lock().unwrap().push((at, rad));
                noise_out.write(Noise(at, rad));
            }
            EVENT => {
                let (Some(id), Some(kind), Some(at), Some(v)) = (r.u8(), r.u8(), r.v(), r.f()) else { continue };
                if id == net.my_id {
                    continue;
                }
                if is_host() {
                    net.relay(id, &pkt);
                }
                EVENTS_IN.lock().unwrap().push((kind, at, v));
            }
            PUSH if is_client() => {
                let Some(n) = r.u8() else { continue };
                let mut list = PUSH_IN.lock().unwrap();
                for _ in 0..n {
                    let (Some(a), Some(b)) = (r.u8(), r.u8()) else { break };
                    let (Some(x), Some(z), Some(yaw)) = (r.f(), r.f(), r.f()) else { break };
                    list.push((u16::from_le_bytes([a, b]), x, z, yaw));
                }
            }
            _ => {}
        }
    }

    // Drop anyone we haven't heard from in a while.
    net.remotes.retain(|x| now - x.last < 6.0);
    net.peers.retain(|p| now - p.last < 8.0);
    OTHERS.store(net.remotes.len().min(255) as u8, Ordering::Relaxed);
}

/// Who the guard is after: on the host, whichever player is nearest him.
#[derive(Resource, Default, Clone)]
pub struct Target {
    pub pos: Vec3,
    pub vel: Vec3,
    pub crouching: bool,
    pub height: f32,
    pub hide: Option<Hide>,
    pub speed: f32,
    pub sprinting: bool,
    pub eye: Vec3,
    pub torch: bool,
    /// Someone on another machine.
    pub remote: Option<u8>,
    pub struggling: bool,
    /// Mod menu: invisible to him.
    pub ghost: bool,
}

impl Target {
    /// Whether they're free to be tackled.
    pub fn free(&self, story: &Story) -> bool {
        if self.ghost {
            return false;
        }
        if self.remote.is_some() { !self.struggling } else { story.struggle.is_none() }
    }
    /// Put them on the floor: here, or by telling their machine.
    pub fn tackle(&self, story: &mut Story, msg: &str) {
        match self.remote {
            Some(id) => {
                let mut p = vec![TACKLE, id];
                p.extend_from_slice(msg.as_bytes());
                emit(p);
            }
            None => crate::struggle::tackled(story, msg),
        }
    }
}

fn target(
    player: Res<Player>,
    net: Res<Net>,
    flashlight: Option<Res<crate::viewmodel::FlashlightState>>,
    cam: Query<&Transform, With<WorldCamera>>,
    guards: Query<&Guard>,
    story: Res<Story>,
    controls: Res<crate::Controls>,
    mut t: ResMut<Target>,
) {
    let eye = cam.single().map(|c| c.translation).unwrap_or(player.pos + Vec3::Y * 1.6);
    let mine = Target {
        pos: player.pos,
        vel: player.vel,
        crouching: player.crouching,
        height: player.height,
        hide: player.hide,
        speed: player.speed,
        sprinting: player.sprinting,
        eye,
        torch: flashlight.as_ref().is_some_and(|f| f.on),
        remote: None,
        struggling: false,
        ghost: crate::mods::invisible() || crate::tv::watching(),
    };
    let Ok(g) = guards.single() else {
        *t = mine;
        return;
    };
    if !is_host() {
        *t = mine;
        return;
    }
    // Nearest player still in the game (staying on the current one unless someone's much closer).
    // With others still playing, the host is left alone once caught or out, and
    // while paused (the guard keeps going for everyone else).
    let sit_out = !net.remotes.is_empty() && (story.outcome != crate::story::Outcome::Playing || !controls.locked);
    let mut best = (if mine.ghost || sit_out { f32::MAX } else { g.pos.distance(player.pos) - if t.remote.is_none() { 3.0 } else { 0.0 } }, mine);
    for x in &net.remotes {
        if x.st.caught || x.st.ghost || x.st.escaped {
            continue;
        }
        let d = g.pos.distance(x.st.pos) - if t.remote == Some(x.id) { 3.0 } else { 0.0 };
        if d < best.0 {
            let s = x.st;
            best = (
                d,
                Target {
                    pos: s.pos,
                    vel: s.vel,
                    crouching: s.crouching,
                    height: s.height,
                    hide: if s.hidden { Some(Hide { vent: 0, eye: s.pos + Vec3::Y * 0.5, yaw: s.yaw, seen: false }) } else { None },
                    speed: s.speed,
                    sprinting: s.sprinting,
                    eye: s.pos + Vec3::Y * (s.height - 0.1),
                    torch: s.torch,
                    remote: Some(x.id),
                    struggling: s.struggling,
                    ghost: false,
                },
            );
        }
    }
    *t = best.1;
}

#[derive(Component)]
struct RemoteBody;

#[derive(Component)]
struct NameTag;

/// Everyone else's body, posed from what they sent, with a torch if theirs is on.
fn avatars(
    mut commands: Commands,
    time: Res<Time>,
    mut net: ResMut<Net>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    alive: Query<(), With<RemoteBody>>,
    bodies: Query<Entity, With<RemoteBody>>,
    mut tf: Query<&mut Transform>,
    mut vis: Query<&mut Visibility>,
    mut cloth: Local<Option<Handle<StandardMaterial>>>,
) {
    let dt = time.delta_secs().min(0.05);
    let cloth = cloth.get_or_insert_with(|| mats.add(StandardMaterial { base_color: Color::srgb(0.09, 0.09, 0.1), perceptual_roughness: 0.9, ..default() })).clone();
    for x in net.remotes.iter_mut() {
        // (Re)spawn the body: first sight, or after a restart cleared the world.
        if x.body.first().is_none_or(|(_, e)| alive.get(*e).is_err()) {
            x.body = crate::body::part_meshes(&mut meshes)
                .into_iter()
                .map(|(part, mesh)| (part, commands.spawn((RemoteBody, Mesh3d(mesh), MeshMaterial3d(cloth.clone()), Transform::default(), RenderLayers::layer(0))).id()))
                .collect();
            x.torch = Some(
                commands
                    .spawn((
                        RemoteBody,
                        SpotLight { color: Color::srgb(1.0, 0.92, 0.8), intensity: 300_000.0, range: 26.0, outer_angle: 0.38, inner_angle: 0.18, shadows_enabled: false, ..default() },
                        Transform::default(),
                    ))
                    .id(),
            );
            x.tag = None;
        }
        x.shown = x.shown.lerp(x.st.pos, (dt * 14.0).min(1.0));
        let s = x.st;
        let eye_h = (s.height - 0.1).max(0.9);
        let look = Quat::from_euler(EulerRot::YXZ, s.yaw, s.pitch, 0.0);
        let cam = Transform::from_translation(x.shown + Vec3::Y * eye_h).with_rotation(look);
        let p = PoseIn { pos: x.shown, yaw: s.yaw, height: s.height, speed: s.speed, on_ground: s.on_ground, sprinting: s.sprinting, bob_time: s.bob };
        let mut parts = crate::body::solve(&cam, &p, &mut x.gait, dt);
        // Dead: on their back on the floor where they went down, for good.
        if s.caught {
            let right = Quat::from_rotation_y(s.yaw) * Vec3::X;
            let tip = Quat::from_axis_angle(right, std::f32::consts::FRAC_PI_2);
            let pivot = x.shown;
            for (_, t) in parts.iter_mut() {
                t.translation = pivot + tip * (t.translation - pivot) + Vec3::Y * 0.14;
                t.rotation = tip * t.rotation;
            }
        }
        let hidden = s.hidden;
        for (part, e) in &x.body {
            if let Some((_, t)) = parts.iter().find(|(pp, _)| pp == part) {
                if let Ok(mut tr) = tf.get_mut(*e) {
                    *tr = *t;
                }
            }
            if let Ok(mut v) = vis.get_mut(*e) {
                *v = if hidden { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
        if let Some(e) = x.torch {
            if let Ok(mut tr) = tf.get_mut(e) {
                *tr = cam.with_translation(cam.transform_point(Vec3::new(0.17, -0.2, -0.45)));
            }
            if let Ok(mut v) = vis.get_mut(e) {
                *v = if s.torch && !hidden && !s.caught { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
    // Bodies (and torches) of people who left: gone with them.
    let keep: Vec<Entity> = net.remotes.iter().flat_map(|x| x.body.iter().map(|(_, e)| *e).chain(x.torch)).collect();
    for e in &bodies {
        if !keep.contains(&e) {
            commands.entity(e).despawn();
        }
    }
}

/// Names floating over everyone else's head.
fn tags(
    mut commands: Commands,
    mut net: ResMut<Net>,
    cam: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut nodes: Query<(&mut Node, &mut Text, &mut Visibility), With<NameTag>>,
    title: Res<crate::title::Title>,
    all_tags: Query<Entity, With<NameTag>>,
) {
    // Name tags of people who left.
    let keep: Vec<Entity> = net.remotes.iter().filter_map(|x| x.tag).collect();
    for e in &all_tags {
        if !keep.contains(&e) {
            commands.entity(e).despawn();
        }
    }
    let Ok((camera, cam_t)) = cam.single() else { return };
    for x in net.remotes.iter_mut() {
        if x.tag.is_none_or(|e| nodes.get(e).is_err()) {
            x.tag = Some(
                commands
                    .spawn((
                        NameTag,
                        Text::new(x.name.clone()),
                        TextFont { font_size: 18.0, ..default() },
                        crate::hud::Face::Osd,
                        TextColor(Color::srgb(0.95, 0.95, 0.9)),
                        TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) },
                        Node { position_type: PositionType::Absolute, ..default() },
                        GlobalZIndex(5),
                    ))
                    .id(),
            );
            continue;
        }
        let Ok((mut n, mut t, mut v)) = nodes.get_mut(x.tag.unwrap()) else { continue };
        if t.0 != x.name {
            t.0 = x.name.clone();
        }
        let head = x.shown + Vec3::Y * (x.st.height + 0.35);
        let d = cam_t.translation().distance(head);
        match camera.world_to_viewport(cam_t, head) {
            Ok(px) if d < 40.0 && !title.on && !x.st.hidden => {
                *v = Visibility::Inherited;
                n.left = Val::Px(px.x - x.name.len() as f32 * 4.6);
                n.top = Val::Px(px.y - 10.0);
            }
            _ => *v = Visibility::Hidden,
        }
    }
}

/// `--net-host` / `--net-join`: two copies on this machine, one hosting, one joining.
/// The joiner stands in front of the host, who takes a screenshot of them.
#[allow(clippy::too_many_arguments)]
pub fn net_test(
    time: Res<Time>,
    mut net: ResMut<Net>,
    mut player: ResMut<Player>,
    mut story: ResMut<Story>,
    mut controls: ResMut<crate::Controls>,
    mut commands: Commands,
    mut done: Local<(bool, bool)>,
    mut exit: EventWriter<AppExit>,
    mut guards: Query<&mut Guard>,
    mut sent: Local<bool>,
    (mut steps, mut heard, mut since, mut noise_ev, mut cursor, burst, ids): (Local<u32>, Local<u32>, Local<Option<f32>>, ResMut<Events<Noise>>, Local<bevy::ecs::event::EventCursor<Noise>>, Option<Res<crate::hazards::Burst>>, Query<&crate::pushable::PushId>),
) {
    let host = std::env::args().any(|a| a == "--net-host");
    let t = time.elapsed_secs();
    story.intro_done = true;
    story.intro_t = 10.0;
    controls.locked = true;
    if !done.0 && t > if host { 2.0 } else { 4.0 } {
        done.0 = true;
        let code = std::env::args().skip_while(|a| a != "--net-join").nth(1).unwrap_or_else(|| "127.0.0.1".into());
        let r = if host { net.host("Host").map(|c| { let _ = std::fs::write("shots/code.txt", &c); }) } else { net.join("Guest", &code) };
        info!("net-test: start {r:?}");
    }
    if t > 6.0 {
        // Both just outside the front: the joiner four metres in front of the host.
        player.pos = if host { Vec3::new(-2.0, 0.0, 19.0) } else { Vec3::new(-2.0 + (t * 0.8).sin() * 0.6, 0.0, 15.0) };
        player.yaw = if host { 0.0 } else { std::f32::consts::PI };
        player.pitch = -0.05;
    }
    // The joiner works the mod menu: the host should carry it out.
    // From here on, timed from when the two of us found each other (the clocks differ).
    // (Once the other one is loaded and standing at their test spot.)
    let other_z = if host { 15.0 } else { 19.0 };
    if since.is_none() && net.ready && net.remotes.iter().any(|r| (r.st.pos.z - other_z).abs() < 0.5 && r.st.pos.y.abs() < 0.5) {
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
    let step = |n: u32, at: f32, steps: &mut u32| if *steps == n && t > at { *steps += 1; true } else { false };
    if !host && step(0, 12.0, &mut steps) {
        crate::struggle::tackled(&mut story, "net test");
        info!("net-test: client pinned, struggling {}", story.struggle.is_some());
    }
    let pinned = net.remotes.iter().any(|r| r.st.struggling);
    if host && (pinned || t > 16.0) && step(0, 12.0, &mut steps) {
        let g = guards.single().map(|g| g.pos).unwrap_or_default();
        send_order(crate::guard::Order::Firecracker(g + Vec3::X));
        info!("net-test: host's firecracker goes off by the guard");
    }
    if host && step(1, 14.0, &mut steps) {
        let at = Vec3::new(-30.0, 1.25, -crate::maps::extension::CORR + crate::maps::extension::PART + 0.12);
        share(EV_BURST, at, 0.0);
        noise_ev.send(Noise(player.pos, 48.0));
        info!("net-test: host shares a pipe burst and a bang; guard stun {:.0}", guards.single().map(|g| g.stun).unwrap_or(-1.0));
    }
    if !host && step(1, 15.0, &mut steps) {
        info!("net-test: client struggling after the firecracker: {}", story.struggle.is_some());
    }
    if !host && step(2, 16.0, &mut steps) {
        info!("net-test: client sees the burst {} and heard {} bang(s); {} chairs numbered", burst.as_ref().is_some_and(|b| b.active.is_some()), *heard, ids.iter().count());
        story.outcome = crate::story::Outcome::Caught("net test".into());
    }
    if !host && step(3, 21.5, &mut steps) {
        info!("net-test: client dead, spectating {} (watching {:?})", crate::spectate::active(), net.remotes.first().map(|r| r.name.clone()));
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk("shots/spectate.png"));
    }
    if host && step(2, 21.5, &mut steps) {
        info!("net-test: host sees the guest caught {}; {} chairs numbered", net.remotes.first().is_some_and(|r| r.st.caught), ids.iter().count());
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk("shots/net.png"));
    }
    if host && step(3, 17.0, &mut steps) {
        // As if he'd just finished the guest off: he should get up and come for the host.
        send_order(crate::guard::Order::Hold(false));
        if let Ok(mut g) = guards.single_mut() {
            g.stun = 0.0;
            g.mode = crate::guard::Mode::Tackle(0.0);
        }
    }
    if host && step(4, 20.5, &mut steps) {
        info!("net-test: guard after the guest died: chasing {}", guards.single().is_ok_and(|g| matches!(g.mode, crate::guard::Mode::Chase)));
    }
    if host && step(5, 23.0, &mut steps) {
        story.fall = Some(0.0);
        info!("net-test: host goes down the shaft");
    }
    if !host && step(4, 25.5, &mut steps) {
        info!("net-test: client in the same ending {} (outcome {:?})", story.fall.is_some(), story.outcome);
    }
    let _ = &mut done.1;
    if t > if host { 29.0 } else { 27.0 } {
        info!(
            "net-test: {} ready={} me={} seed={} sees {:?}",
            if host { "host" } else { "client" },
            net.ready,
            net.my_id,
            SEED.load(Ordering::Relaxed),
            net.remotes.iter().map(|r| (r.name.clone(), r.st.pos)).collect::<Vec<_>>()
        );
        if let Ok(g) = guards.single() {
            info!("net-test: guard held {} at {:?}, {:.1} m from me", g.held, g.pos, g.pos.distance(player.pos));
        }
        exit.write(AppExit::Success);
    }
}

/// A client passes its noises (firecrackers, windows, talking) to the host's guard.
fn forward_noise(mut net: ResMut<Net>, mut noise: EventReader<Noise>, story: Res<crate::story::Story>) {
    // Shared happenings, out to everyone.
    let out: Vec<(u8, Vec3, f32)> = std::mem::take(&mut *EVENTS_OUT.lock().unwrap());
    if !net.ready {
        noise.clear();
        ECHOES.lock().unwrap().clear();
        return;
    }
    for (kind, at, v) in out {
        let mut p = vec![EVENT, net.my_id, kind];
        put_v(&mut p, at);
        put_f(&mut p, v);
        net.broadcast(&p);
    }
    // Every sound made here goes to everyone (positioned at where it was made, like
    // the voices), except what each machine already makes for itself.
    for Noise(at, r) in noise.read() {
        let r = *r;
        {
            let mut echoes = ECHOES.lock().unwrap();
            if let Some(i) = echoes.iter().position(|(a, b)| a.distance(*at) < 1e-3 && (b - r).abs() < 1e-4) {
                echoes.swap_remove(i);
                continue;
            }
        }
        // The cutscene's own sounds play on everyone's cutscene; windows, the lift doors
        // and the hatch come with the shared building change; each machine hisses its own leak.
        let own = [crate::ending::THUD, crate::ending::SIREN, 22.5, 14.0, 10.0, 27.5].iter().any(|x| (r - x).abs() < 0.01) || story.fall.is_some();
        // (Camera alarms are 250: the host's guard has to hear those too.)
        if r > 1.0 && (r < 100.0 || (200.0..300.0).contains(&r)) && !own {
            let mut p = vec![NOISE, net.my_id];
            put_v(&mut p, *at);
            put_f(&mut p, r);
            net.broadcast(&p);
        }
    }
}

/// Shares photographed files: tells the others about each one photographed here,
/// and marks the ones photographed elsewhere. Everyone's six are the same six
/// (the cabinets are placed from the shared seed).
fn sync_files(
    mut commands: Commands,
    net: Res<Net>,
    archives: Option<ResMut<crate::archives::Archives>>,
    mut subs: ResMut<crate::story::Subtitles>,
    mut vis: Query<&mut Visibility>,
    mut seen: Local<Vec<bool>>,
    time: Res<Time>,
    mut resend: Local<f32>,
) {
    let Some(mut archives) = archives else { return };
    let n = archives.cabinets.len();
    let told = seen.iter().filter(|b| **b).count();
    if seen.len() != n || archives.photographed() < told {
        // New world (start or restart): nothing told yet.
        *seen = vec![false; n];
        FILES_IN.lock().unwrap().clear();
    }
    if !net.active() || !net.ready {
        return;
    }
    for i in FILES_IN.lock().unwrap().drain(..) {
        let i = i as usize;
        if i < n && archives.cabinets[i].state != crate::archives::FileState::Photographed {
            archives.photographed_elsewhere(i, &mut commands, &mut vis);
            let (got, total) = (archives.photographed(), archives.total());
            subs.say(&if got == total { format!("They got the last file. {got} / {total}. Time to go.") } else { format!("Someone got another file. {got} / {total}.") }, 3.0);
        }
        if i < n {
            seen[i] = true;
        }
    }
    // New ones at once; every couple of seconds all of them, for late joiners.
    *resend -= time.delta_secs();
    let all = *resend <= 0.0;
    if all {
        *resend = 2.0;
    }
    for i in 0..n {
        if archives.cabinets[i].state == crate::archives::FileState::Photographed && (!seen[i] || all) {
            seen[i] = true;
            emit(vec![FILE, net.my_id, i as u8]);
        }
    }
}

/// Shares the changes to the building (windows smashed, the lift doors forced, the
/// hatch pushed open, the cameras killed, the shed opened): each one made here is
/// sent to the others, and each one made elsewhere is made here as a teammate's
/// action (story.rs), so the building is the same for everyone.
#[allow(clippy::too_many_arguments)]
fn sync_world(
    net: Res<Net>,
    story: Res<Story>,
    windows: Option<Res<crate::story::Windows>>,
    lift: Option<Res<crate::story::Elevator>>,
    sec: Option<Res<crate::security::Security>>,
    mut actions: EventWriter<crate::story::StoryAction>,
    mut known: Local<Vec<crate::story::Shared>>,
    time: Res<Time>,
    mut resend: Local<f32>,
) {
    use crate::story::{Shared, StoryAction};
    // What's been done here, as things to share.
    let mut done: Vec<Shared> = Vec::new();
    if let Some(w) = &windows {
        done.extend(w.0.iter().enumerate().filter(|(_, p)| p.broken).map(|(i, _)| Shared::Window(i)));
    }
    if let Some(l) = &lift {
        if l.doors_open {
            done.push(Shared::LiftDoors);
        }
        if l.hatch_open {
            done.push(Shared::Hatch);
        }
    }
    if sec.as_ref().is_some_and(|s| !s.powered) {
        done.push(Shared::CamerasOff);
    }
    if story.shed_open {
        done.push(Shared::Shed);
    }
    // A restart puts it all back: forget what was shared.
    known.retain(|k| done.contains(k));
    if !net.active() || !net.ready {
        WORLD_IN.lock().unwrap().clear();
        return;
    }
    // From the others: do it here (once it's done, it shows up in `done` and isn't sent back).
    for (what, which) in WORLD_IN.lock().unwrap().drain(..) {
        let s = match what {
            0 => Shared::Window(which as usize),
            1 => Shared::LiftDoors,
            2 => Shared::Hatch,
            3 => Shared::CamerasOff,
            4 => Shared::Shed,
            _ => continue,
        };
        if !done.contains(&s) && !known.contains(&s) {
            known.push(s);
            actions.write(StoryAction::Teammate(s));
        }
    }
    // Done here, not yet told: tell them. Every couple of seconds, all of it again,
    // for anyone who joined late (they skip what they already have).
    *resend -= time.delta_secs();
    let all = *resend <= 0.0;
    if all {
        *resend = 2.0;
    }
    for s in done {
        if known.contains(&s) && !all {
            continue;
        }
        if !known.contains(&s) {
            known.push(s);
        }
        let (what, which) = match s {
            Shared::Window(i) => (0, i as u8),
            Shared::LiftDoors => (1, 0),
            Shared::Hatch => (2, 0),
            Shared::CamerasOff => (3, 0),
            Shared::Shed => (4, 0),
        };
        emit(vec![WORLD, net.my_id, what, which]);
    }
}
