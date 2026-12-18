//! Orders from the mod menu, carried out on the guard.

use super::*;

/// Orders from the mod menu (the host carries them out for everyone).
#[derive(Clone, Copy, Debug)]
pub enum Order {
	Hold(bool),
	Blind(bool),
	Stun,
	/// Off to the far side of the building from this spot.
	SendAway(Vec3),
	/// Right here.
	Bring(Vec3),
	Refill,
	/// A firecracker went off here: if he's on top of someone, he lets go, stunned.
	Firecracker(Vec3)
}

pub static ORDERS: std::sync::Mutex<Vec<Order>> = std::sync::Mutex::new(Vec::new());

pub(super) fn orders(
	nav: Option<Res<NavGraph>>,
	mut guards: Query<(&mut Guard, &mut Transform)>
) {
	let Some(nav) = nav else { return };
	let given: Vec<Order> = ORDERS.lock().unwrap().drain(..).collect();
	for o in given {
		info!("mods: guard order {o:?}");
		for (mut g, mut t) in &mut guards {
		// (Fetching him is about one of them; the rest, all of them.)
		if g.id != 0 && matches!(o, Order::Bring(_) | Order::SendAway(_)) {
			continue;
		}
		let warp = |g: &mut Guard, n: usize| {
			g.pos = nav.nodes[n];
			g.at = n;
			g.path.clear();
			g.mode = Mode::Patrol;
			g.last_seen = None;
			g.hunt = 0.0;
			g.lost_for = 0.0;
		};
		match o {
			Order::Hold(v) => g.held = v,
			Order::Blind(v) => {
				g.blind = v;
				if v {
					g.mode = Mode::Patrol;
					g.last_seen = None;
					g.hunt = 0.0;
					g.path.clear();
				}
			}
			Order::Stun => g.stun = 10.0,
			Order::Firecracker(at) => {
				// Only while he's got someone pinned, and only if it went off right by him.
				// (Only he puts people on the floor: anyone struggling is someone he has.)
				let attacking = g.pinning || g.hang || matches!(g.mode, Mode::Tackle(_));
				if attacking && g.pos.distance(at) < 4.0 {
					g.pinning = false;
					g.stun = 60.0;
					g.path.clear();
					crate::struggle::FREED.store(true, std::sync::atomic::Ordering::Relaxed);
					crate::net::emit(vec![crate::net::RESCUE]);
					info!("guard: firecracker - let go, stunned for a minute");
				}
			}
			Order::SendAway(from) => {
				let far = (0..nav.nodes.len())
					.max_by(|a, b| nav.nodes[*a].distance(from).total_cmp(&nav.nodes[*b].distance(from)))
					.unwrap_or(0);
				warp(&mut g, far);
			}
			Order::Bring(to) => {
				let n = nav.nearest(to);
				warp(&mut g, n);
			}
			Order::Refill => {
				g.battery = BATTERY.1;
				g.light_on = true;
				if matches!(g.mode, Mode::ToOffice | Mode::Changing(_)) {
					g.mode = Mode::Patrol;
					g.path.clear();
				}
			}
		}
		t.translation = g.pos;
		}
	}
}
