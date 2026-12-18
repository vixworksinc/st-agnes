//! The lift car as a pure state machine (no Bevy): which floor it is at, how open its
//! doors are, where it is going, how long a trip takes, and the failsafes that keep
//! anyone from being stuck inside. `step` is the whole clock; the systems in `mod.rs`
//! only feed it the world (powered? player in the car? someone in the doorway?) and
//! turn what it says into doors, colliders, sound and the player's ride.

/// Seconds for the doors to go from shut to open (or back).
pub const DOOR_SECS: f32 = 1.5;
/// Seconds the doors wait open before closing on their own.
pub const DWELL: f32 = 4.5;
/// Seconds shut inside the car, going nowhere, before the doors open again.
pub const FAILSAFE_SECS: f32 = 10.0;
/// Doors open this much and the gap is wide enough to walk through (no collider).
pub const PASSABLE: f32 = 0.7;
/// Seconds before a ride that never arrives is ended by force.
const RIDE_GRACE: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
	/// Doors shut, waiting.
	Idle,
	Opening,
	/// Doors open (and the dwell clock running).
	Open,
	Closing,
	Moving
}

/// What the world says this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
	/// The building's mains is live.
	pub powered: bool,
	/// The player is inside the car.
	pub inside:  bool,
	/// Someone stands in the doorway of the floor the car is at.
	pub blocked: bool
}

/// What happened this frame (for sound and for the story).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
	/// The car arrived at a floor.
	Ding(usize),
	DoorsOpening,
	DoorsClosing,
	/// The car pulled away.
	Depart,
	/// It stopped.
	Arrive(usize),
	/// A button was pressed with no power.
	Dead,
	/// A closing door met someone and went back.
	Blocked,
	/// The doors had been shut too long with someone inside, and opened.
	Failsafe
}

#[derive(Clone, Debug)]
pub struct Car {
	pub floors:  usize,
	/// The floor the car stands at (or left last).
	pub at:      usize,
	/// Where it is, in floors (fractional while moving).
	pub pos:     f32,
	pub phase:   Phase,
	/// 0 shut, 1 open.
	pub door:    f32,
	pub queue:   Vec<usize>,
	/// Seconds the doors have been open.
	pub dwell:   f32,
	/// Seconds shut with the player inside and nothing to do.
	pub trapped: f32,
	from:        usize,
	to:          usize,
	/// Seconds into the ride and how long it takes.
	t:           f32,
	dur:         f32
}

/// Everything a guest's car needs to follow the host's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
	pub phase: Phase,
	pub at:    u8,
	pub from:  u8,
	pub to:    u8,
	/// The floors asked for, a bit each.
	pub queue: u8,
	pub pos:   f32,
	pub door:  f32,
	pub t:     f32,
	pub dur:   f32
}

/// Seconds a ride across `d` floors takes.
pub fn travel_secs(d: usize) -> f32 {
	if d == 0 {
		0.0
	} else {
		2.2 + 0.9 * d as f32
	}
}

/// Smootherstep: slow, quick, slow.
fn ease(x: f32) -> f32 {
	let x = x.clamp(0.0, 1.0);
	x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

impl Car {
	pub fn new(
		floors: usize,
		at: usize
	) -> Self {
		Car {
			floors,
			at,
			pos: at as f32,
			phase: Phase::Idle,
			door: 0.0,
			queue: Vec::new(),
			dwell: 0.0,
			trapped: 0.0,
			from: at,
			to: at,
			t: 0.0,
			dur: 0.0
		}
	}

	pub fn snap(&self) -> Snap {
		Snap {
			phase: self.phase,
			at:    self.at as u8,
			from:  self.from as u8,
			to:    self.to as u8,
			queue: self.queue.iter().filter(|f| **f < 8).fold(0, |q, f| q | 1 << f),
			pos:   self.pos,
			door:  self.door,
			t:     self.t,
			dur:   self.dur
		}
	}

	/// Follow the host's car: what it does, this one does.
	pub fn follow(
		&mut self,
		s: &Snap
	) -> Vec<Event> {
		let mut ev = Vec::new();
		let (was, ride) = (self.phase, (self.from, self.to));
		let same = was == s.phase && (s.phase != Phase::Moving || ride == (s.from as usize, s.to as usize));
		self.phase = s.phase;
		self.at = s.at as usize;
		self.from = s.from as usize;
		self.to = s.to as usize;
		self.dur = s.dur;
		self.queue = (0..self.floors.min(8)).filter(|f| s.queue & (1 << f) != 0).collect();
		if same {
			// A message is always a little old: lean toward it, never back down the shaft.
			if s.phase == Phase::Moving {
				self.t = if (s.t - self.t).abs() > 0.6 {
					s.t
				} else {
					self.t + (s.t - self.t).max(0.0) * 0.3
				};
			} else if (s.door - self.door).abs() > 0.4 {
				self.door = s.door;
			}
		} else {
			self.t = s.t;
			self.door = s.door;
			if was == Phase::Moving {
				ev.push(Event::Arrive(self.at));
				ev.push(Event::Ding(self.at));
			}
			match s.phase {
				Phase::Opening => ev.push(Event::DoorsOpening),
				Phase::Closing => ev.push(Event::DoorsClosing),
				Phase::Moving => ev.push(Event::Depart),
				_ => {}
			}
		}
		self.glide(0.0);
		ev
	}

	/// Between messages: carry on with what it's doing, but never start the next thing.
	pub fn glide(
		&mut self,
		dt: f32
	) {
		match self.phase {
			Phase::Moving => {
				self.t = (self.t + dt).min(self.dur);
				self.door = 0.0;
				self.pos =
					self.from as f32 + (self.to as f32 - self.from as f32) * ease(self.t / self.dur.max(0.01));
				return;
			}
			Phase::Opening => self.door = (self.door + dt / DOOR_SECS).min(1.0),
			Phase::Closing => self.door = (self.door - dt / DOOR_SECS).max(0.0),
			Phase::Open => self.door = 1.0,
			Phase::Idle => self.door = 0.0
		}
		self.pos = self.at as f32;
	}

	/// The floor to show on a display (the nearest one).
	pub fn shown(&self) -> usize {
		(self.pos.round().max(0.0) as usize).min(self.floors - 1)
	}

	/// The floor it is heading for, while it rides.
	pub fn target(&self) -> Option<usize> {
		(self.phase == Phase::Moving).then_some(self.to)
	}

	pub fn moving(&self) -> bool {
		self.phase == Phase::Moving
	}

	/// 0 to 1 through the ride (0 when not riding).
	pub fn progress(&self) -> f32 {
		if self.phase == Phase::Moving && self.dur > 0.0 {
			(self.t / self.dur).clamp(0.0, 1.0)
		} else {
			0.0
		}
	}

	/// Whether the doors are wide enough to walk through.
	pub fn passable(&self) -> bool {
		self.door >= PASSABLE
	}

	/// A floor button, in the car or on a landing.
	pub fn press(
		&mut self,
		floor: usize,
		powered: bool
	) -> Vec<Event> {
		if floor >= self.floors {
			return Vec::new();
		}
		if !powered {
			return vec![Event::Dead];
		}
		match self.phase {
			Phase::Moving => {
				if floor != self.to && !self.queue.contains(&floor) {
					self.queue.push(floor);
				}
				Vec::new()
			}
			_ if floor == self.at => match self.phase {
				Phase::Open => {
					self.dwell = 0.0;
					Vec::new()
				}
				Phase::Idle | Phase::Closing => {
					self.phase = Phase::Opening;
					vec![Event::DoorsOpening]
				}
				_ => Vec::new()
			},
			_ => {
				if !self.queue.contains(&floor) {
					self.queue.push(floor);
				}
				Vec::new()
			}
		}
	}

	/// The "open doors" button: only does anything at a stop.
	pub fn open_button(
		&mut self,
		powered: bool
	) -> Vec<Event> {
		match self.phase {
			Phase::Idle | Phase::Closing => {
				self.phase = Phase::Opening;
				vec![Event::DoorsOpening]
			}
			Phase::Open => {
				self.dwell = 0.0;
				Vec::new()
			}
			_ if !powered => vec![Event::Dead],
			_ => Vec::new()
		}
	}

	/// The "close doors" button.
	pub fn close_button(&mut self) -> Vec<Event> {
		if self.phase == Phase::Open && self.dwell > 0.8 {
			self.dwell = DWELL;
		}
		Vec::new()
	}

	/// Put the car back at a floor with the doors shut (the ending, a rebuilt world).
	pub fn park(
		&mut self,
		floor: usize,
		door: f32
	) {
		self.at = floor;
		self.pos = floor as f32;
		self.from = floor;
		self.to = floor;
		self.phase = if door >= 1.0 { Phase::Open } else { Phase::Idle };
		self.door = door;
		self.queue.clear();
		self.dwell = 0.0;
		self.trapped = 0.0;
	}

	pub fn step(
		&mut self,
		dt: f32,
		inp: Input
	) -> Vec<Event> {
		let mut ev = Vec::new();
		match self.phase {
			Phase::Opening => {
				self.door = (self.door + dt / DOOR_SECS).min(1.0);
				if self.door >= 1.0 {
					self.phase = Phase::Open;
					self.dwell = 0.0;
				}
			}
			Phase::Open => {
				self.dwell += dt;
				// Nobody is shut in or squashed: stay open while the doorway is in use.
				if inp.blocked {
					self.dwell = self.dwell.min(DWELL - 1.0);
				}
				let wanted = !self.queue.is_empty() || !inp.inside;
				if self.dwell >= DWELL && wanted && inp.powered {
					self.phase = Phase::Closing;
					ev.push(Event::DoorsClosing);
				} else if self.dwell >= DWELL * 3.0 && inp.powered && !inp.inside {
					self.phase = Phase::Closing;
					ev.push(Event::DoorsClosing);
				}
			}
			Phase::Closing => {
				if inp.blocked {
					self.phase = Phase::Opening;
					ev.push(Event::Blocked);
					ev.push(Event::DoorsOpening);
				} else {
					self.door = (self.door - dt / DOOR_SECS).max(0.0);
					if self.door <= 0.0 {
						self.phase = Phase::Idle;
					}
				}
			}
			Phase::Idle => {
				self.door = 0.0;
				if inp.powered && !self.queue.is_empty() {
					let next = self.queue.remove(0);
					if next == self.at {
						self.phase = Phase::Opening;
						ev.push(Event::DoorsOpening);
					} else {
						self.from = self.at;
						self.to = next;
						self.t = 0.0;
						self.dur = travel_secs(self.from.abs_diff(self.to));
						self.phase = Phase::Moving;
						ev.push(Event::Depart);
					}
				}
			}
			Phase::Moving => {
				self.t += dt;
				let k = ease(self.t / self.dur.max(0.01));
				self.pos = self.from as f32 + (self.to as f32 - self.from as f32) * k;
				if self.t >= self.dur || self.t > self.dur + RIDE_GRACE {
					self.at = self.to;
					self.pos = self.to as f32;
					self.phase = Phase::Opening;
					self.dwell = 0.0;
					self.queue.retain(|f| *f != self.at);
					ev.push(Event::Arrive(self.at));
					ev.push(Event::Ding(self.at));
					ev.push(Event::DoorsOpening);
				}
			}
		}
		// Failsafe: shut in with nowhere to go, the doors open again.
		if self.phase == Phase::Idle && inp.inside && self.queue.is_empty() {
			self.trapped += dt;
			if self.trapped > FAILSAFE_SECS {
				self.trapped = 0.0;
				self.phase = Phase::Opening;
				ev.push(Event::Failsafe);
				ev.push(Event::DoorsOpening);
			}
		} else if !(self.phase == Phase::Idle && inp.inside) {
			self.trapped = 0.0;
		}
		// Open means stopped: no door ever stands open between floors.
		if self.phase == Phase::Moving {
			self.door = 0.0;
		}
		ev
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const ON: Input = Input {
		powered: true,
		inside:  false,
		blocked: false
	};

	fn run(
		car: &mut Car,
		secs: f32,
		inp: Input
	) -> Vec<Event> {
		let mut all = Vec::new();
		let mut t = 0.0;
		while t < secs {
			all.extend(car.step(0.05, inp));
			t += 0.05;
		}
		all
	}

	#[test]
	fn a_call_brings_the_car_with_a_ding_and_opens_the_doors() {
		let mut car = Car::new(8, 0);
		car.press(5, true);
		let ev = run(&mut car, 20.0, ON);
		assert!(ev.contains(&Event::Depart));
		assert!(ev.contains(&Event::Ding(5)));
		assert_eq!(car.at, 5);
		assert!(car.door > 0.99 || car.phase == Phase::Closing || car.phase == Phase::Idle);
		let i = ev.iter().position(|e| *e == Event::Ding(5)).unwrap();
		assert!(ev[..i].contains(&Event::Depart), "the ding comes after leaving");
	}

	#[test]
	fn the_doors_never_stand_open_while_moving() {
		let mut car = Car::new(8, 0);
		car.press(7, true);
		let mut t = 0.0;
		while t < 25.0 {
			car.step(0.05, ON);
			if car.moving() {
				assert_eq!(car.door, 0.0);
			}
			t += 0.05;
		}
		assert_eq!(car.at, 7);
	}

	#[test]
	fn the_ride_takes_longer_the_further_it_goes_and_is_smooth() {
		assert!(travel_secs(7) > travel_secs(1) && travel_secs(0) == 0.0);
		let mut car = Car::new(8, 0);
		car.press(7, true);
		let mut last = 0.0;
		let mut start = None;
		let mut t = 0.0;
		while t < 30.0 {
			car.step(0.02, ON);
			if car.moving() {
				start.get_or_insert(t);
				assert!(car.pos >= last - 1e-4 && car.pos - last < 0.2, "no jumps");
				last = car.pos;
			}
			t += 0.02;
		}
		assert!((last - 7.0).abs() < 0.2);
		assert!(start.is_some());
	}

	#[test]
	fn no_power_no_ride() {
		let mut car = Car::new(8, 0);
		assert_eq!(car.press(3, false), vec![Event::Dead]);
		run(&mut car, 10.0, Input { powered: false, ..ON });
		assert_eq!(car.at, 0);
		assert!(!car.moving());
	}

	#[test]
	fn a_closing_door_goes_back_for_someone_in_the_doorway() {
		let mut car = Car::new(8, 2);
		car.press(2, true);
		run(&mut car, 3.0, ON);
		assert_eq!(car.phase, Phase::Open);
		car.queue.push(4);
		let blocked = Input { blocked: true, ..ON };
		let ev = run(&mut car, 12.0, blocked);
		assert!(!car.moving(), "never leaves with someone in the door");
		assert!(car.door > 0.5, "stays open: {:?} {}", car.phase, car.door);
		assert!(ev.iter().all(|e| *e != Event::Depart));
		run(&mut car, 15.0, ON);
		assert_eq!(car.at, 4);
	}

	#[test]
	fn shut_in_the_car_the_doors_reopen_after_ten_seconds() {
		let mut car = Car::new(8, 3);
		car.park(3, 0.0);
		let inside = Input { inside: true, ..ON };
		let ev = run(&mut car, 9.0, inside);
		assert!(!ev.contains(&Event::Failsafe));
		let ev = run(&mut car, 3.0, inside);
		assert!(ev.contains(&Event::Failsafe));
		run(&mut car, 2.0, inside);
		assert!(car.passable());
		// Even with the power gone.
		let mut car = Car::new(8, 3);
		car.park(3, 0.0);
		let dead = Input {
			powered: false,
			inside:  true,
			blocked: false
		};
		let ev = run(&mut car, 12.0, dead);
		assert!(ev.contains(&Event::Failsafe));
	}

	#[test]
	fn the_open_button_always_works_at_a_stop_and_the_car_waits_for_you() {
		let mut car = Car::new(8, 1);
		car.park(1, 0.0);
		car.open_button(true);
		run(&mut car, 3.0, Input { inside: true, ..ON });
		assert!(car.passable());
		// Inside with nothing pressed the doors stay open: nobody is shut in unasked.
		run(&mut car, 30.0, Input { inside: true, ..ON });
		assert!(car.passable());
		// Pressing a floor closes them and takes you there.
		car.press(6, true);
		run(&mut car, 30.0, Input { inside: true, ..ON });
		assert_eq!(car.at, 6);
	}

	#[test]
	fn requests_are_served_in_order_without_duplicates() {
		let mut car = Car::new(8, 0);
		car.press(3, true);
		car.press(3, true);
		car.press(1, true);
		assert_eq!(car.queue, vec![3, 1]);
		let ev = run(&mut car, 60.0, ON);
		let dings: Vec<usize> = ev
			.iter()
			.filter_map(|e| if let Event::Ding(f) = e { Some(*f) } else { None })
			.collect();
		assert_eq!(dings, vec![3, 1]);
	}

	#[test]
	fn out_of_range_floors_are_ignored_and_a_stuck_ride_ends() {
		let mut car = Car::new(8, 0);
		assert!(car.press(40, true).is_empty() && car.queue.is_empty());
		assert!(car.shown() == 0);
		car.press(2, true);
		run(&mut car, 40.0, ON);
		assert_eq!(car.at, 2);
	}
}
