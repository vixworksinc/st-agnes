//! The story with friends: whoever's hosting drives, and tells the rest where the van is, what
//! else is on the road, how far you've got. Everyone sits in it together. And what everyone's
//! wearing: nobody in particular till the store, then their own clothes.

use std::sync::{
	atomic::{AtomicBool, Ordering},
	Mutex
};

use bevy::prelude::*;

use super::{store::Basket, traffic::Traffic, Journey, Stage, STAGES};
use crate::{
	customize::{schema::Slot, Appearance, Look},
	net::{emit, is_client, is_host, Net, JOURNEY, TAKEN},
	player::Player
};

/// What the host last said (and how long ago it came).
static HEARD: Mutex<Option<News>> = Mutex::new(None);
static TOOK: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// The van in the world while people are sat in it, for drawing them there.
static VAN: Mutex<Option<Transform>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq, Default)]
pub struct News {
	pub stage: u8,
	pub there: bool,
	pub crash: Option<f32>,
	pub got:   u8,
	/// s, at, y, yaw, u, v, spin, steer, stop, rpm, rolled, grade, pitch, roll, heave
	pub van:   [f32; 16],
	pub gear:  u8,
	/// What's on the radio, and how far in (`radio::tell`).
	pub radio: (u32, u32),
	pub cars:  Vec<(u16, u8, u8, u8, bool, f32, f32)>
}

impl News {
	pub fn pack(&self) -> Vec<u8> {
		let mut p = vec![JOURNEY, 1, self.stage, self.there as u8 | (self.crash.is_some() as u8) << 1, self.got, self.gear];
		for f in self.van.iter().chain([&self.crash.unwrap_or(0.0)]) {
			p.extend(f.to_le_bytes());
		}
		p.push(self.cars.len() as u8);
		for (id, lane, kit, paint, brake, s, v) in &self.cars {
			p.extend(id.to_le_bytes());
			p.extend([*lane, *kit, *paint, *brake as u8]);
			p.extend(s.to_le_bytes());
			p.extend(v.to_le_bytes());
		}
		p.extend(self.radio.0.to_le_bytes());
		p.extend(self.radio.1.to_le_bytes());
		p
	}

	pub fn read(p: &[u8]) -> Option<News> {
		let f = |i: usize| Some(f32::from_le_bytes(p.get(i..i + 4)?.try_into().ok()?)).filter(|f: &f32| f.is_finite());
		let mut n = News { stage: *p.get(2)?, there: p.get(3)? & 1 != 0, got: *p.get(4)?, gear: *p.get(5)?, ..default() };
		if n.stage as usize >= STAGES.len() || n.gear > 8 {
			return None;
		}
		for (i, v) in n.van.iter_mut().enumerate() {
			*v = f(6 + i * 4)?;
		}
		n.crash = (p[3] & 2 != 0).then_some(f(70)?);
		let many = *p.get(74)? as usize;
		for i in 0..many.min(32) {
			let o = 75 + i * 14;
			n.cars.push((u16::from_le_bytes([*p.get(o)?, *p.get(o + 1)?]), p[o + 2..].first().copied()?, *p.get(o + 3)?, *p.get(o + 4)?, *p.get(o + 5)? != 0, f(o + 6)?, f(o + 10)?));
		}
		let o = 75 + many * 14;
		let w = |i: usize| Some(u32::from_le_bytes(p.get(i..i + 4)?.try_into().ok()?));
		n.radio = (w(o)?, w(o + 4)?);
		Some(n)
	}
}

/// From the socket: the host's news.
pub fn heard(p: &[u8]) {
	if let Some(n) = News::read(p) {
		*HEARD.lock().unwrap_or_else(|e| e.into_inner()) = Some(n);
	}
}

/// From the socket: somebody's picked something up.
pub fn took(i: u8) {
	TOOK.lock().unwrap_or_else(|e| e.into_inner()).push(i);
}

/// Tell them you've picked something up.
pub fn take(i: usize) {
	if is_host() || is_client() {
		emit(vec![TAKEN, crate::net::MY_ID.load(Ordering::Relaxed).max(1), i as u8]);
	}
}

/// Nothing anybody said counts any more.
pub fn forget() {
	*HEARD.lock().unwrap_or_else(|e| e.into_inner()) = None;
	TOOK.lock().unwrap_or_else(|e| e.into_inner()).clear();
	*VAN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Which seat's whose: the host drives, then in the order they came.
pub fn seat_of(
	id: u8,
	all: impl Iterator<Item = u8>
) -> usize {
	all.filter(|o| *o < id).count().min(3)
}

/// A friend's place in the van, if that's where everyone is.
pub fn sat(seat: usize) -> Option<(Transform, Vec3)> {
	let van = (*VAN.lock().unwrap_or_else(|e| e.into_inner()))?;
	Some((van, super::autos::SEATS[seat.min(3)]))
}

/// Who isn't near enough the van to leave (the dead don't count).
pub fn missing(
	net: &Net,
	van: Vec3
) -> Option<String> {
	net.remotes.iter().find(|r| !r.st.caught && Vec2::new(r.st.pos.x - van.x, r.st.pos.z - van.z).length() > 9.0).map(|r| r.name.clone())
}

/// The host: twenty times a second, where everything is.
pub fn tell(
	time: Res<Time>,
	j: Res<Journey>,
	basket: Res<Basket>,
	tr: Option<Res<Traffic>>,
	title: Res<crate::title::Title>,
	mut wait: Local<f32>
) {
	*wait -= time.delta_secs();
	if !is_host() || title.on || *wait > 0.0 {
		return;
	}
	*wait = 0.05;
	let v = &j.van;
	let n = News {
		stage: j.stage as u8,
		there: j.there,
		crash: j.crash.map(|c| c.0),
		got: basket.got.iter().enumerate().map(|(i, g)| (*g as u8) << i).sum(),
		van: [j.s, v.at.x, v.at.y, v.y, v.yaw, v.u, v.v, v.spin, v.steer, v.stop, v.rpm, v.rolled % 1000.0, v.grade, v.pitch.x, v.roll.x, v.heave.x],
		gear: v.gear as u8,
		radio: super::radio::tell(),
		cars: tr.map_or(Vec::new(), |t| t.cars.iter().map(|c| (c.id, c.lane as u8, c.kit as u8, c.paint as u8, c.brake, c.s, c.v)).collect())
	};
	emit(n.pack());
}

/// Everyone else: the van goes where the host's does, and the story with it.
#[allow(clippy::too_many_arguments)]
pub fn follow(
	time: Res<Time>,
	title: Res<crate::title::Title>,
	net: Res<Net>,
	mut j: ResMut<Journey>,
	mut basket: ResMut<Basket>,
	mut player: ResMut<Player>,
	mut menu: ResMut<crate::settings::Menu>,
	mut tr: Option<ResMut<Traffic>>,
	mut commands: Commands
) {
	for i in TOOK.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
		if let Some(g) = basket.got.get_mut(i as usize) {
			*g = true;
		}
	}
	let me = net.my_id;
	j.seat = if is_client() { seat_of(me, net.remotes.iter().map(|r| r.id)) } else { 0 };
	if is_client() && j.seat == 0 {
		// (The host's always there, heard from yet or not.)
		j.seat = 1;
	}
	if !is_client() || title.on || menu.restart {
		return;
	}
	let dt = time.delta_secs().min(0.05);
	let yaw = j.van.yaw;
	// On by itself between one message and the next.
	let vel = j.van.vel();
	j.van.at += vel * dt;
	j.van.yaw += j.van.spin * dt;
	let roll = j.van.u * dt / 0.33;
	j.van.rolled += roll;
	if let Some((t, _)) = &mut j.crash {
		*t += dt;
	}
	if let Some(tr) = &mut tr {
		for c in &mut tr.cars {
			c.s += c.v * dt;
			c.rolled += c.v * dt;
		}
	}
	if let Some(n) = HEARD.lock().unwrap_or_else(|e| e.into_inner()).take() {
		let stage = STAGES[n.stage as usize];
		if stage != j.stage {
			let was = j.stage;
			if stage.leg().is_some() {
				j.begin(stage);
			} else {
				super::step_out(&mut j, &mut player, stage);
			}
			if stage.level() != was.level() {
				super::found(false);
				menu.level = Some(stage.level());
				menu.onward = true;
				menu.restart = true;
				return;
			}
		}
		for (i, g) in basket.got.iter_mut().enumerate() {
			*g |= n.got >> i & 1 != 0;
		}
		super::radio::told(n.radio);
		let [s, x, z, y, turn, u, v, spin, steer, stop, rpm, _, grade, pitch, roll, heave] = n.van;
		let at = Vec2::new(x, z);
		let far = j.van.at.distance(at);
		let k = if far > 8.0 { 1.0 } else { 0.22 };
		j.s = s;
		j.there = n.there;
		j.crash = n.crash.map(|t| (t, j.crash.map_or("YOU CRASHED", |c| c.1)));
		if j.crash.is_some_and(|c| c.0 < 0.1) {
			j.jolt = 1.0;
		}
		let w = &mut j.van;
		w.at = w.at.lerp(at, k);
		w.y += (y - w.y) * k;
		w.yaw += (turn - w.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU) * k - std::f32::consts::PI * k;
		(w.u, w.v, w.spin) = (u, v, spin);
		w.steer += (steer - w.steer) * 0.5;
		(w.stop, w.rpm, w.grade, w.gear) = (stop, rpm, grade, n.gear as usize);
		w.pitch.x += (pitch - w.pitch.x) * 0.5;
		w.roll.x += (roll - w.roll.x) * 0.5;
		w.heave.x += (heave - w.heave.x) * 0.5;
		if let Some(tr) = &mut tr {
			tr.told(&mut commands, &n.cars);
		}
	}
	if j.aboard {
		player.yaw += j.van.yaw - yaw;
	}
}

/// Where the van is, for anyone who's drawn in it.
pub fn seats(
	j: Res<Journey>,
	title: Res<crate::title::Title>
) {
	let at = (j.aboard && !title.on).then(|| Transform::from_translation(j.local(j.van.at, j.van.y + j.van.heave.x)).with_rotation(j.van.turn()));
	*VAN.lock().unwrap_or_else(|e| e.into_inner()) = at;
}

// ---- clothes -------------------------------------------------------------------------------

static COSTUME: AtomicBool = AtomicBool::new(false);

/// Is what you're wearing the story's idea and not yours? (Then it's not to be saved over yours.)
pub fn costume() -> bool {
	COSTUME.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Wearing {
	/// What you've chosen, as you chose it.
	#[default]
	Own,
	/// Nobody in particular.
	Plain,
	/// Your own again, with the gloves from the store if you've none.
	Ready
}

/// What you're wearing at each point.
pub fn wearing(
	story: bool,
	choosing: bool,
	stage: Stage
) -> Wearing {
	if !story || choosing {
		Wearing::Own
	} else if stage <= Stage::Store {
		Wearing::Plain
	} else {
		Wearing::Ready
	}
}

/// Everyone sets off as the same nobody, and puts their own clothes on as they leave the store.
pub fn dress(
	j: Res<Journey>,
	title: Res<crate::title::Title>,
	cz: Res<crate::customize::Customizer>,
	mut look: ResMut<Look>,
	mut own: Local<Appearance>,
	mut now: Local<Wearing>
) {
	let want = wearing(super::on(), title.on || cz.open, j.stage);
	if want == *now {
		return;
	}
	if *now == Wearing::Own {
		*own = look.0.clone();
		crate::customize::store::save(&own);
	}
	*now = want;
	COSTUME.store(want != Wearing::Own, Ordering::Relaxed);
	look.0 = match want {
		Wearing::Own => own.clone(),
		Wearing::Plain => Appearance { name: own.name.clone(), ..default() },
		Wearing::Ready => {
			let mut a = own.clone();
			let g = &mut a.clothing[Slot::Gloves as usize];
			if g.style == 0 {
				g.style = 1;
				g.primary = [0.03, 0.03, 0.035];
				g.secondary = [0.03, 0.03, 0.035];
			}
			a
		}
	};
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_news_gets_there_whole() {
		let mut n = News { stage: 2, there: true, crash: Some(1.5), got: 0b10110, gear: 3, radio: (4_000_000_000, 1234), ..default() };
		for (i, v) in n.van.iter_mut().enumerate() {
			*v = i as f32 * 1.25 - 3.0;
		}
		n.cars = vec![(300, 4, 99, 17, true, 812.5, 24.0), (301, 0, 2, 59, false, 3.0, 0.0)];
		let p = n.pack();
		assert_eq!(News::read(&p), Some(n));
		for cut in 0..p.len() {
			assert!(News::read(&p[..cut]).is_none(), "cut short at {cut}");
		}
	}

	#[test]
	fn everyone_has_their_own_seat() {
		// (Who's who, as each of them sees the others.)
		let ids = [1u8, 2, 3, 5];
		let seats: Vec<usize> = ids.iter().map(|me| seat_of(*me, ids.iter().copied().filter(|o| o != me))).collect();
		assert_eq!(seats, [0, 1, 2, 3]);
	}

	#[test]
	fn your_own_clothes_go_on_when_you_leave_the_store() {
		assert_eq!(wearing(true, false, Stage::DriveStore), Wearing::Plain);
		assert_eq!(wearing(true, false, Stage::Store), Wearing::Plain);
		for s in &STAGES[2..] {
			assert_eq!(wearing(true, false, *s), Wearing::Ready);
		}
		assert_eq!(wearing(false, false, Stage::DriveStore), Wearing::Own, "a level by itself");
		assert_eq!(wearing(true, true, Stage::Store), Wearing::Own, "choosing them");
	}
}
