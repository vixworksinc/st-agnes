//! The process-wide mailboxes other modules use without touching the socket:
//! role flags, the outbox, and the queues of things that arrived from other machines.

use std::sync::{
	atomic::{AtomicU64, AtomicU8, Ordering},
	Mutex
};

use bevy::prelude::*;

use super::protocol::*;

pub(super) static ROLE: AtomicU8 = AtomicU8::new(0);
pub static MY_ID: AtomicU8 = AtomicU8::new(0);
/// The world seed everyone shares (where the files are). 0: pick one.
pub static SEED: AtomicU64 = AtomicU64::new(0);
pub(super) static OUTBOX: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

pub fn is_host() -> bool {
	ROLE.load(Ordering::Relaxed) == 1
}
pub fn is_client() -> bool {
	ROLE.load(Ordering::Relaxed) == 2
}
/// How many other players are in the game right now.
pub(super) static OTHERS: AtomicU8 = AtomicU8::new(0);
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
pub(super) static EVENTS_OUT: Mutex<Vec<(u8, Vec3, f32)>> = Mutex::new(Vec::new());
pub(super) static EVENTS_IN: Mutex<Vec<(u8, Vec3, f32)>> = Mutex::new(Vec::new());
/// Wheelchair positions from the host, waiting to be applied here.
pub(super) static PUSH_IN: Mutex<Vec<(u16, f32, f32, f32)>> = Mutex::new(Vec::new());
/// Noises that came from someone else: played here, never sent back out.
pub(super) static ECHOES: Mutex<Vec<(Vec3, f32)>> = Mutex::new(Vec::new());

/// Tell everyone else something happened here (in multiplayer; alone it goes nowhere).
pub fn share(
	kind: u8,
	at: Vec3,
	v: f32
) {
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
pub(super) static THROWS_IN: Mutex<Vec<(Vec3, Vec3)>> = Mutex::new(Vec::new());

/// Tell the others about a firecracker we threw.
pub fn share_throw(
	my_id: u8,
	from: Vec3,
	vel: Vec3
) {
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
pub(super) static WORLD_IN: Mutex<Vec<(u8, u8)>> = Mutex::new(Vec::new());

/// Cabinet indices photographed on other machines, waiting to be marked here.
pub(super) static FILES_IN: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// A guard order from the mod menu: carried out here on the host (or alone), else sent to the host.
pub fn send_order(o: crate::guard::Order) {
	if !is_client() {
		crate::guard::ORDERS.lock().unwrap().push(o);
		return;
	}
	emit(order_packet(o));
}
