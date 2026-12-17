//! Score, streak multiplier, star power and the crowd (rock) meter. Pure, no Bevy.

use super::judge::Grade;

pub const BASE_PERFECT: u32 = 50;
pub const BASE_GOOD: u32 = 30;
/// Star power can be set off once the meter is at least this full.
pub const STAR_MIN: f32 = 0.5;
/// Meter drained per second while star power is on (a full meter lasts ~12 s).
pub const STAR_DRAIN: f32 = 0.08;

/// x1 for streaks 0-9, x2 for 10-19, x3 for 20-29, x4 from 30.
pub fn multiplier(streak: u32) -> u32 {
	1 + (streak / 10).min(3)
}

#[derive(Clone, Debug)]
pub struct Score {
	pub score:     u32,
	pub streak:    u32,
	pub best:      u32,
	pub perfect:   u32,
	pub good:      u32,
	pub miss:      u32,
	pub overstrum: u32,
	pub total:     u32,
	/// The crowd, 0..1. At zero the song is over.
	pub rock:      f32,
	/// 0..1.
	pub star:      f32,
	pub star_on:   bool,
	harsh:         f32,
	/// Sum of hit errors in seconds (for the average).
	err_sum:       f32,
	err_n:         u32
}

impl Score {
	pub fn new(
		total: u32,
		harsh: f32
	) -> Self {
		Score {
			score: 0,
			streak: 0,
			best: 0,
			perfect: 0,
			good: 0,
			miss: 0,
			overstrum: 0,
			total,
			rock: 0.5,
			star: 0.0,
			star_on: false,
			harsh,
			err_sum: 0.0,
			err_n: 0
		}
	}

	pub fn mult(&self) -> u32 {
		multiplier(self.streak)
	}

	pub fn hit(
		&mut self,
		grade: Grade,
		err: f32
	) {
		let (base, rock, star) = match grade {
			Grade::Perfect => {
				self.perfect += 1;
				(BASE_PERFECT, 0.025, 0.04)
			}
			Grade::Good => {
				self.good += 1;
				(BASE_GOOD, 0.015, 0.02)
			}
		};
		let m = if self.star_on { 2 } else { 1 };
		// The multiplier a note scores at counts the streak including itself.
		self.streak += 1;
		self.best = self.best.max(self.streak);
		self.score += base * self.mult() * m;
		self.rock = (self.rock + rock * m as f32).min(1.0);
		if !self.star_on {
			self.star = (self.star + star).min(1.0);
		}
		self.err_sum += err;
		self.err_n += 1;
	}

	pub fn missed(&mut self) {
		self.miss += 1;
		self.streak = 0;
		self.rock = (self.rock - 0.06 * self.harsh).max(0.0);
	}

	pub fn overstrum(&mut self) {
		self.overstrum += 1;
		self.streak = 0;
		self.rock = (self.rock - 0.02 * self.harsh).max(0.0);
	}

	/// Sets off star power if the meter allows. Returns whether it did.
	pub fn activate_star(&mut self) -> bool {
		if !self.star_on && self.star >= STAR_MIN {
			self.star_on = true;
			true
		} else {
			false
		}
	}

	pub fn tick(
		&mut self,
		dt: f32
	) {
		if self.star_on {
			self.star -= STAR_DRAIN * dt;
			if self.star <= 0.0 {
				self.star = 0.0;
				self.star_on = false;
			}
		}
	}

	pub fn failed(&self) -> bool {
		self.rock <= 0.0
	}

	/// Notes hit out of all the notes in the song, 0..1.
	pub fn accuracy(&self) -> f32 {
		if self.total == 0 {
			1.0
		} else {
			(self.perfect + self.good) as f32 / self.total as f32
		}
	}

	/// Mean press error in seconds (negative: early). `None` if nothing was hit.
	pub fn mean_error(&self) -> Option<f32> {
		(self.err_n > 0).then(|| self.err_sum / self.err_n as f32)
	}

	pub fn stars(&self) -> u8 {
		let a = self.accuracy();
		match a {
			a if a >= 0.95 => 5,
			a if a >= 0.85 => 4,
			a if a >= 0.70 => 3,
			a if a >= 0.50 => 2,
			_ => 1
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn multiplier_steps_every_ten_and_caps_at_four() {
		assert_eq!(
			[0, 9, 10, 19, 20, 29, 30, 500].map(multiplier),
			[1, 1, 2, 2, 3, 3, 4, 4]
		);
	}

	#[test]
	fn streak_math_and_scoring() {
		let mut s = Score::new(100, 1.0);
		for _ in 0..9 {
			s.hit(Grade::Perfect, 0.0);
		}
		assert_eq!((s.streak, s.mult(), s.score), (9, 1, 9 * 50));
		s.hit(Grade::Perfect, 0.0); // the tenth is already at x2
		assert_eq!(s.score, 9 * 50 + 100);
		s.missed();
		assert_eq!((s.streak, s.best, s.mult()), (0, 10, 1));
	}

	#[test]
	fn the_crowd_drains_to_a_failure() {
		let mut s = Score::new(100, 1.0);
		let mut n = 0;
		while !s.failed() {
			s.missed();
			n += 1;
		}
		assert!((8..=9).contains(&n), "{n}");
		assert_eq!(s.rock, 0.0);
	}

	#[test]
	fn harsher_songs_drain_faster() {
		let (mut a, mut b) = (Score::new(1, 0.7), Score::new(1, 1.25));
		a.missed();
		b.missed();
		assert!(a.rock > b.rock);
	}

	#[test]
	fn star_power_fills_activates_drains_and_doubles() {
		let mut s = Score::new(100, 1.0);
		assert!(!s.activate_star());
		for _ in 0..13 {
			s.hit(Grade::Perfect, 0.0);
		}
		assert!(s.star >= STAR_MIN);
		assert!(s.activate_star());
		let before = s.score;
		s.hit(Grade::Perfect, 0.0); // streak 14, x2 multiplier, doubled
		assert_eq!(s.score - before, 50 * 2 * 2);
		s.tick(100.0);
		assert!(!s.star_on && s.star == 0.0);
	}

	#[test]
	fn stars_follow_accuracy() {
		let mut s = Score::new(100, 1.0);
		s.perfect = 96;
		assert_eq!(s.stars(), 5);
		s.perfect = 60;
		s.good = 10;
		assert_eq!(s.stars(), 3);
		s.perfect = 10;
		s.good = 0;
		assert_eq!(s.stars(), 1);
	}

	#[test]
	fn mean_error_averages_signed_errors() {
		let mut s = Score::new(10, 1.0);
		assert_eq!(s.mean_error(), None);
		s.hit(Grade::Perfect, 0.02);
		s.hit(Grade::Good, -0.06);
		assert!((s.mean_error().unwrap() + 0.02).abs() < 1e-6);
	}
}
