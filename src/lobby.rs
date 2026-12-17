//! Game codes: players find each other through a public MQTT message broker,
//! keyed by the code, with no IPs and no port forwarding. Everything sent
//! through it is scrambled with a key made from the code, and travels under a
//! topic name made from the code, so the code itself never goes over the wire.
//!
//! The broker carries the first hello, and the game's traffic too if the two
//! machines can't reach each other directly. Most of the time they can: each
//! side learns its own public address from a STUN server, and both send to each
//! other's addresses until the routers let the packets through.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const BROKERS: [&str; 2] = ["broker.emqx.io:1883", "broker.hivemq.com:1883"];
const STUN: [&str; 2] = ["stun.l.google.com:19302", "stun1.l.google.com:19302"];
/// Letters that can't be mistaken for each other.
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn new_code() -> String {
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(99) ^ (std::process::id() as u64) << 32;
    (0..5)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ALPHABET[(x % ALPHABET.len() as u64) as usize] as char
        })
        .collect()
}

/// What a typed code means: upper case, no spaces, easily confused letters fixed.
pub fn clean_code(s: &str) -> String {
    s.trim().to_uppercase().chars().filter(|c| !c.is_whitespace() && *c != '-').collect()
}

fn hash(code: &str, salt: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in salt.bytes().chain([0u8]).chain(code.bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    // A few more rounds so the topic says nothing about the key.
    for _ in 0..4 {
        h ^= h >> 29;
        h = h.wrapping_mul(0xbf58476d1ce4e5b9);
        h ^= h >> 32;
    }
    h
}

fn scramble(key: u64, nonce: u32, data: &mut [u8]) {
    let mut x = key ^ (nonce as u64).wrapping_mul(0x9e3779b97f4a7c15) | 1;
    for chunk in data.chunks_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        for (b, k) in chunk.iter_mut().zip(x.to_le_bytes()) {
            *b ^= k;
        }
    }
}

/// This machine's public address, as a STUN server sees `sock`.
pub fn public_addr(sock: &UdpSocket) -> Option<SocketAddr> {
    sock.set_read_timeout(Some(Duration::from_millis(700))).ok();
    let mut req = vec![0x00, 0x01, 0x00, 0x00, 0x21, 0x12, 0xA4, 0x42];
    let txid: [u8; 12] = std::array::from_fn(|i| (hash(&format!("{:?}", std::time::Instant::now()), "tx") >> (i % 8 * 8)) as u8 ^ i as u8);
    req.extend_from_slice(&txid);
    for server in STUN {
        let Some(addr) = server.to_socket_addrs().ok().and_then(|mut a| a.find(|a| a.is_ipv4())) else { continue };
        for _ in 0..2 {
            let _ = sock.send_to(&req, addr);
            let mut buf = [0u8; 512];
            let deadline = std::time::Instant::now() + Duration::from_millis(700);
            while std::time::Instant::now() < deadline {
                let Ok((n, from)) = sock.recv_from(&mut buf) else { break };
                if from != addr || n < 20 || buf[0..2] != [0x01, 0x01] || buf[8..20] != txid {
                    continue;
                }
                // Walk the attributes for XOR-MAPPED-ADDRESS (0x0020).
                let mut i = 20;
                while i + 4 <= n {
                    let ty = u16::from_be_bytes([buf[i], buf[i + 1]]);
                    let len = u16::from_be_bytes([buf[i + 2], buf[i + 3]]) as usize;
                    let v = &buf[i + 4..(i + 4 + len).min(n)];
                    if ty == 0x0020 && v.len() >= 8 && v[1] == 1 {
                        let port = u16::from_be_bytes([v[2], v[3]]) ^ 0x2112;
                        let ip = [v[4] ^ 0x21, v[5] ^ 0x12, v[6] ^ 0xA4, v[7] ^ 0x42];
                        sock.set_read_timeout(None).ok();
                        return Some(SocketAddr::from((ip, port)));
                    }
                    i += 4 + len.div_ceil(4) * 4;
                }
            }
        }
    }
    sock.set_read_timeout(None).ok();
    None
}

/// The connection to the brokers: send to a player by token, receive from anyone.
pub struct Lobby {
    base: String,
    key: u64,
    me: u32,
    out: Arc<Mutex<Vec<Sender<(String, Vec<u8>)>>>>,
    inbox: Mutex<Receiver<(u32, Vec<u8>)>>,
    nonce: u32,
}

impl Lobby {
    /// Listen as `me` (0 is the host) in the game with this code.
    pub fn open(code: &str, me: u32) -> Lobby {
        let base = format!("stagnes1/{:016x}", hash(code, "topic"));
        let key = hash(code, "key");
        let (in_tx, inbox) = channel();
        let out: Arc<Mutex<Vec<Sender<(String, Vec<u8>)>>>> = Arc::new(Mutex::new(Vec::new()));
        // Every broker: listen on all of them, send through the first that answered.
        for broker in BROKERS {
            let (in_tx, out, mine) = (in_tx.clone(), out.clone(), format!("{base}/{me:08x}"));
            std::thread::spawn(move || {
                if let Err(e) = run_broker(broker, &mine, key, in_tx, out) {
                    bevy::log::warn!("lobby: {broker}: {e}");
                }
            });
        }
        Lobby { base, key, me, out, inbox: Mutex::new(inbox), nonce: me.wrapping_mul(2654435761) }
    }

    pub fn connected(&self) -> bool {
        !self.out.lock().unwrap().is_empty()
    }

    pub fn send(&mut self, to: u32, p: &[u8]) {
        self.nonce = self.nonce.wrapping_add(1);
        let mut body = Vec::with_capacity(p.len() + 12);
        body.extend_from_slice(&self.nonce.to_le_bytes());
        let mut sealed = Vec::with_capacity(p.len() + 8);
        sealed.extend_from_slice(b"SA");
        sealed.extend_from_slice(&self.me.to_le_bytes());
        sealed.extend_from_slice(p);
        scramble(self.key, self.nonce, &mut sealed);
        body.extend_from_slice(&sealed);
        let topic = format!("{}/{to:08x}", self.base);
        let mut out = self.out.lock().unwrap();
        // A broker that's gone: try the next.
        while let Some(first) = out.first() {
            if first.send((topic.clone(), body.clone())).is_ok() {
                break;
            }
            out.remove(0);
        }
    }

    /// Everything that came in: (from token, packet).
    pub fn recv(&self) -> Vec<(u32, Vec<u8>)> {
        self.inbox.lock().unwrap().try_iter().collect()
    }
}

fn mqtt_str(b: &mut Vec<u8>, s: &str) {
    b.extend_from_slice(&(s.len() as u16).to_be_bytes());
    b.extend_from_slice(s.as_bytes());
}

fn mqtt_packet(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut p = vec![kind];
    let mut n = body.len();
    loop {
        let mut d = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            d |= 128;
        }
        p.push(d);
        if n == 0 {
            break;
        }
    }
    p.extend_from_slice(body);
    p
}

fn run_broker(broker: &str, topic: &str, key: u64, inbox: Sender<(u32, Vec<u8>)>, out: Arc<Mutex<Vec<Sender<(String, Vec<u8>)>>>>) -> std::io::Result<()> {
    let addr = broker.to_socket_addrs()?.next().ok_or(std::io::ErrorKind::NotFound)?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
    s.set_nodelay(true).ok();
    // CONNECT (MQTT 3.1.1, clean session, 60 s keep-alive) and SUBSCRIBE to our topic.
    let mut c = Vec::new();
    mqtt_str(&mut c, "MQTT");
    c.extend_from_slice(&[4, 0x02, 0, 60]);
    mqtt_str(&mut c, &format!("sa{:012x}", hash(topic, &format!("{:?}", std::time::Instant::now())) & 0xffff_ffff_ffff));
    s.write_all(&mqtt_packet(0x10, &c))?;
    let mut sub = vec![0, 1];
    mqtt_str(&mut sub, topic);
    sub.push(0);
    s.write_all(&mqtt_packet(0x82, &sub))?;

    // Writer: what we send, plus a ping now and then.
    let (tx, rx) = channel::<(String, Vec<u8>)>();
    let mut w = s.try_clone()?;
    std::thread::spawn(move || loop {
        match rx.recv_timeout(Duration::from_secs(25)) {
            Ok((topic, body)) => {
                let mut p = Vec::with_capacity(body.len() + topic.len() + 2);
                mqtt_str(&mut p, &topic);
                p.extend_from_slice(&body);
                if w.write_all(&mqtt_packet(0x30, &p)).is_err() {
                    return;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if w.write_all(&[0xC0, 0]).is_err() {
                    return;
                }
            }
            Err(_) => return,
        }
    });

    // Reader.
    let mut announced = false;
    loop {
        let mut h = [0u8; 1];
        s.read_exact(&mut h)?;
        let mut len = 0usize;
        let mut mul = 1usize;
        loop {
            let mut d = [0u8; 1];
            s.read_exact(&mut d)?;
            len += (d[0] & 127) as usize * mul;
            mul *= 128;
            if d[0] & 128 == 0 {
                break;
            }
        }
        let mut body = vec![0u8; len];
        s.read_exact(&mut body)?;
        match h[0] >> 4 {
            // CONNACK: accepted, so this broker can carry what we send.
            2 if !announced && body.get(1) == Some(&0) => {
                announced = true;
                out.lock().unwrap().push(tx.clone());
            }
            3 => {
                let tl = u16::from_be_bytes([body[0], body[1]]) as usize;
                let qos = (h[0] >> 1) & 3;
                let start = 2 + tl + if qos > 0 { 2 } else { 0 };
                let Some(payload) = body.get(start..) else { continue };
                if payload.len() < 4 + 6 {
                    continue;
                }
                let nonce = u32::from_le_bytes(payload[0..4].try_into().unwrap());
                let mut sealed = payload[4..].to_vec();
                scramble(key, nonce, &mut sealed);
                if &sealed[0..2] != b"SA" {
                    continue;
                }
                let from = u32::from_le_bytes(sealed[2..6].try_into().unwrap());
                if inbox.send((from, sealed[6..].to_vec())).is_err() {
                    return Ok(());
                }
            }
            _ => {}
        }
    }
}
