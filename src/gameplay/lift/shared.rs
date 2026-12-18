//! One lift for everyone in a co-op game. The host's car is the real one: it listens to
//! everybody's buttons and looks out for everybody in the doorway, and tells the others
//! where it is twenty times a second while anything moves. A guest's car only follows
//! (`Car::follow`, and `Car::glide` between messages); its buttons go to the host.

use std::sync::Mutex;

use super::logic::{Car, Phase, Snap};
use crate::net;

/// The last thing the host said, waiting to be followed here.
static NEWS: Mutex<Option<News>> = Mutex::new(None);
/// The number of the last message taken (they can arrive out of order).
static LAST: Mutex<u32> = Mutex::new(0);
/// Buttons the guests pressed, waiting for the host's car.
static PRESSES: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// The last few presses heard: (who, number).
static HEARD: Mutex<Vec<(u8, u32)>> = Mutex::new(Vec::new());
static COUNT: Mutex<u32> = Mutex::new(0);

#[derive(Clone, Debug, PartialEq)]
pub struct News {
	pub snap:  Snap,
	pub stuck: bool,
	pub hatch: bool
}

fn next_number() -> u32 {
	let mut n = COUNT.lock().unwrap();
	*n = n.wrapping_add(1);
	*n
}

pub fn encode(
	n: u32,
	w: &News
) -> Vec<u8> {
	let s = &w.snap;
	let mut p = vec![net::LIFT];
	p.extend(n.to_le_bytes());
	p.push(match s.phase {
		Phase::Idle => 0,
		Phase::Opening => 1,
		Phase::Open => 2,
		Phase::Closing => 3,
		Phase::Moving => 4
	});
	p.extend([s.at, s.from, s.to, s.queue, w.stuck as u8 | (w.hatch as u8) << 1]);
	for v in [s.pos, s.door, s.t, s.dur] {
		p.extend(v.to_le_bytes());
	}
	p
}

/// A message (after its type byte), if it makes sense for a car with `floors` floors.
pub fn decode(
	b: &[u8],
	floors: u8
) -> Option<(u32, News)> {
	if b.len() < 26 {
		return None;
	}
	let n = u32::from_le_bytes(b[..4].try_into().ok()?);
	let f = |i: usize| f32::from_le_bytes(b[10 + i * 4..14 + i * 4].try_into().unwrap_or_default());
	let snap = Snap {
		phase: match b[4] {
			0 => Phase::Idle,
			1 => Phase::Opening,
			2 => Phase::Open,
			3 => Phase::Closing,
			4 => Phase::Moving,
			_ => return None
		},
		at:    b[5],
		from:  b[6],
		to:    b[7],
		queue: b[8],
		pos:   f(0),
		door:  f(1),
		t:     f(2),
		dur:   f(3)
	};
	let sane = [snap.pos, snap.door, snap.t, snap.dur].iter().all(|v| v.is_finite())
		&& [snap.at, snap.from, snap.to].iter().all(|v| *v < floors)
		&& (0.0..=floors as f32).contains(&snap.pos);
	sane.then_some((
		n,
		News {
			snap,
			stuck: b[9] & 1 != 0,
			hatch: b[9] & 2 != 0
		}
	))
}

/// The host: tell the guests about the car.
pub fn tell(
	car: &Car,
	stuck: bool,
	hatch: bool
) {
	net::emit(encode(
		next_number(),
		&News {
			snap: car.snap(),
			stuck,
			hatch
		}
	));
}

/// A guest: something arrived from the host.
pub fn heard_news(b: &[u8]) {
	let Some((n, w)) = decode(b, crate::maps::extension::FLOORS as u8) else {
		return;
	};
	let mut last = LAST.lock().unwrap();
	// Older than what we have: late. (Much older: another game's host, counting afresh.)
	if n <= *last && *last - n < 200 {
		return;
	}
	*last = n;
	*NEWS.lock().unwrap() = Some(w);
}

pub fn take_news() -> Option<News> {
	NEWS.lock().unwrap().take()
}

/// A guest pressed something: to the host, a few times over in case one gets lost.
pub fn press(code: u8) {
	let mut p = vec![net::LIFT_PRESS, net::MY_ID.load(std::sync::atomic::Ordering::Relaxed)];
	p.extend(next_number().to_le_bytes());
	p.push(code);
	for _ in 0..3 {
		net::emit(p.clone());
	}
}

/// The host: a guest's press arrived (after its type byte).
pub fn heard_press(b: &[u8]) {
	let (Some(&who), Some(n), Some(&code)) = (b.first(), b.get(1..5), b.get(5)) else {
		return;
	};
	let key = (who, u32::from_le_bytes(n.try_into().unwrap_or_default()));
	let mut heard = HEARD.lock().unwrap();
	if heard.contains(&key) {
		return;
	}
	heard.push(key);
	if heard.len() > 32 {
		heard.remove(0);
	}
	PRESSES.lock().unwrap().push(code);
}

pub fn take_presses() -> Vec<u8> {
	std::mem::take(&mut *PRESSES.lock().unwrap())
}

#[cfg(test)]
mod tests {
	use super::{super::logic::Input, *};

	const ON: Input = Input {
		powered: true,
		inside:  true,
		blocked: false
	};

	#[test]
	fn what_is_sent_is_what_arrives_and_nonsense_is_not() {
		let mut car = Car::new(8, 2);
		car.press(6, true);
		car.press(1, true);
		for _ in 0..40 {
			car.step(0.05, ON);
		}
		let w = News {
			snap:  car.snap(),
			stuck: true,
			hatch: false
		};
		let p = encode(7, &w);
		assert_eq!(decode(&p[1..], 8), Some((7, w)));
		assert!(decode(&p[1..20], 8).is_none());
		let mut bad = p[1..].to_vec();
		bad[7] = 40;
		assert!(decode(&bad, 8).is_none());
	}

	/// A guest's car through a whole trip, with messages late, uneven and one in three lost.
	#[test]
	fn a_guests_car_keeps_to_the_hosts() {
		let (mut host, mut guest) = (Car::new(8, 1), Car::new(8, 1));
		host.press(7, true);
		let dt = 1.0 / 60.0;
		let mut post: Vec<(usize, Snap)> = Vec::new();
		let (mut worst, mut last, mut dings) = (0.0f32, guest.pos, 0);
		for n in 0..1500usize {
			host.step(dt, ON);
			if n % 3 == 0 && n % 9 != 0 {
				post.push((n + 3 + n % 4, host.snap()));
			}
			guest.glide(dt);
			while post.first().is_some_and(|p| p.0 <= n) {
				for e in guest.follow(&post.remove(0).1) {
					dings += usize::from(e == super::super::logic::Event::Ding(7));
				}
			}
			worst = worst.max((guest.pos - host.pos).abs());
			assert!(guest.pos >= last - 1e-4, "never runs backwards");
			assert!(guest.pos - last < 0.12, "never jumps: {last} to {}", guest.pos);
			last = guest.pos;
		}
		assert!(worst < 0.35, "{worst} floors behind");
		assert_eq!((guest.at, dings), (7, 1));
	}
}
