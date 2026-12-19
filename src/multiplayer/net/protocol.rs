//! The wire format: packet types, little-endian packing, and the encodings of
//! the state, guard and order packets. No ECS.

use std::net::SocketAddr;

use bevy::prelude::*;

use super::RemoteState;
use crate::lift::Rides;

// Packet types.
pub(super) const HELLO: u8 = 1;
pub(super) const WELCOME: u8 = 2;
pub(super) const STATE: u8 = 3;
pub const VOICE: u8 = 4;
pub(super) const GUARD: u8 = 5;
pub(super) const TACKLE: u8 = 6;
pub const ESCAPE: u8 = 7;
pub(super) const NOISE: u8 = 8;
pub(super) const PUNCH: u8 = 9;
pub(super) const ORDER: u8 = 10;
/// A file photographed by someone: [FILE, their id, cabinet index]. Shared so the
/// six files are one job for the whole team, and the ambush comes when the last
/// of them is done, whoever does it.
pub(super) const FILE: u8 = 11;

/// A change to the building someone made: [WORLD, their id, what, which] (see `Shared`).
pub(super) const WORLD: u8 = 12;
/// A thrown firecracker, so everyone sees it fly: [THROW, their id, from, velocity].
pub(super) const THROW: u8 = 13;
/// The host's guard let go of whoever he had (a firecracker): [RESCUE].
pub const RESCUE: u8 = 14;
/// Something that happened here that everyone has to see at the same moment:
/// [EVENT, their id, kind, where, value]. Kinds: `EV_BURST`, `EV_FALL`, `EV_BANG`.
pub(super) const EVENT: u8 = 15;
pub const EV_BURST: u8 = 1;
pub const EV_FALL: u8 = 2;
pub const EV_BANG: u8 = 3;
/// The host's wheelchairs where they've rolled to: [PUSH, n, (id u16, x, z, yaw) × n].
pub(super) const PUSH: u8 = 16;
/// How someone looks: [LOOK, their id, customiser bytes (see `customize::wire`)].
/// Sent now and then, so late joiners and lost packets catch up; old builds ignore it.
pub(super) const LOOK: u8 = 17;

/// The host's lift, as it moves (see `lift::shared`), and a button a guest pressed in it:
/// [LIFT_PRESS, their id, number, code].
pub const LIFT: u8 = 18;
pub const LIFT_PRESS: u8 = 19;
/// The story: where the van is and how far it's got (from the host); something picked up at the store.
pub const JOURNEY: u8 = 20;
pub const TAKEN: u8 = 21;

pub(super) fn parse_addrs(s: &str) -> Vec<SocketAddr> {
	s.split(',').filter_map(|a| a.trim().parse().ok()).collect()
}

// ---- little-endian packing --------------------------------------------------------

pub(super) fn put_f(
	b: &mut Vec<u8>,
	v: f32
) {
	b.extend_from_slice(&v.to_le_bytes());
}
pub(super) fn put_v(
	b: &mut Vec<u8>,
	v: Vec3
) {
	put_f(b, v.x);
	put_f(b, v.y);
	put_f(b, v.z);
}
pub(super) struct Rd<'a>(pub(super) &'a [u8], pub(super) usize);
impl Rd<'_> {
	pub(super) fn u8(&mut self) -> Option<u8> {
		let v = *self.0.get(self.1)?;
		self.1 += 1;
		Some(v)
	}
	pub(super) fn f(&mut self) -> Option<f32> {
		let s = self.0.get(self.1..self.1 + 4)?;
		self.1 += 4;
		Some(f32::from_le_bytes(s.try_into().ok()?))
	}
	pub(super) fn v(&mut self) -> Option<Vec3> {
		Some(Vec3::new(self.f()?, self.f()?, self.f()?))
	}
	pub(super) fn rest(&self) -> &[u8] {
		&self.0[self.1.min(self.0.len())..]
	}
}

pub fn state_packet(
	id: u8,
	name: &str,
	s: &RemoteState
) -> Vec<u8> {
	let mut b = vec![STATE, id];
	put_v(&mut b, s.pos);
	put_v(&mut b, s.vel);
	for v in [s.yaw, s.pitch, s.height, s.speed, s.bob] {
		put_f(&mut b, v);
	}
	let flags = s.on_ground as u8
		| (s.sprinting as u8) << 1
		| (s.torch as u8) << 2
		| (s.hidden as u8) << 3
		| (s.crouching as u8) << 4
		| (s.struggling as u8) << 5
		| (s.caught as u8) << 6
		| (s.escaped as u8) << 7;
	b.push(flags);
	b.push(
		s.ghost as u8
			| match s.rides {
				Rides::No => 0,
				Rides::Inside => 2,
				Rides::Roof => 4
			}
	);
	let n = name.as_bytes();
	b.push(n.len().min(24) as u8);
	b.extend_from_slice(&n[..n.len().min(24)]);
	b
}

pub(super) fn read_state(r: &mut Rd) -> Option<(RemoteState, String)> {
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
			rides: match f2 & 6 {
				2 => Rides::Inside,
				4 => Rides::Roof,
				_ => Rides::No
			},
			escaped: f & 128 != 0
		},
		name
	))
}

/// A guard order as the packet a client sends the host.
pub(super) fn order_packet(o: crate::guard::Order) -> Vec<u8> {
	use crate::guard::Order::*;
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
	p
}

/// The order in an order packet (after its type byte), if it makes sense.
pub(super) fn read_order(r: &mut Rd) -> Option<crate::guard::Order> {
	use crate::guard::Order::*;
	let code = r.u8()?;
	match code {
		1 => r.u8().map(|v| Hold(v != 0)),
		2 => r.u8().map(|v| Blind(v != 0)),
		3 => Some(Stun),
		4 => r.v().map(SendAway),
		5 => r.v().map(Bring),
		6 => Some(Refill),
		7 => r.v().map(Firecracker),
		_ => None
	}
}

/// Where the guard is and what he's doing, for the clients.
pub(super) fn guard_packet(g: &crate::guard::Guard) -> Vec<u8> {
	use crate::guard::Mode;
	let mut p = vec![GUARD, g.id];
	// (Onlookers see him on the floor, not lowered to the face of whoever he's got.)
	put_v(&mut p, g.pos + Vec3::Y * if g.hang { 0.0 } else { g.sunk });
	put_f(&mut p, g.yaw);
	p.push(g.light_on as u8);
	p.push(match g.mode {
		Mode::Chase => 1,
		Mode::Tackle(_) => 2,
		_ => 0
	});
	p.push(g.held as u8 | (g.blind as u8) << 1 | (g.sees as u8) << 2 | (g.ambush as u8) << 3 | (g.hang as u8) << 4 | (g.gone as u8) << 5);
	let (act, t) = g.act.code();
	p.push(act);
	put_f(&mut p, t);
	p
}
