//! Two turntables and the songs on the van's radio: which comes next, where it's mixed in, and
//! the mixing itself. (Nothing of the game's in here.)
//!
//! The quick ones are near enough in tempo to be run together: the next starts under the last
//! eight bars of this one, on the beat and at its speed, the bass handed over half way. Into and
//! out of the slow one it's a cut: the record's spun back, its echo hangs, and the next lands.

pub const RATE: u32 = 48_000;

pub struct Song {
	pub name:  &'static str,
	pub file:  &'static str,
	bpm:       f64,
	/// Its first beat, in seconds.
	first:     f64,
	/// The bar it's come in on after a cut, and the bar it's gone by.
	from:      f64,
	to:        f64,
	gain:      f32
}

pub const SONGS: [Song; 3] = [
	Song { name: "Ling Lean", file: "audio/radio/ling_lean.mp3", bpm: 130.0, first: 0.035, from: 0.0, to: 62.0, gain: 0.75 },
	Song { name: "Falling For Ya", file: "audio/radio/falling_for_ya.mp3", bpm: 82.0, first: 0.075, from: 2.0, to: 40.0, gain: 1.0 },
	Song { name: "Front Back Left Right", file: "audio/radio/front_back_left_right.mp3", bpm: 125.0, first: 0.025, from: 4.0, to: 62.0, gain: 0.8 }
];

/// Bars two songs run together for, and the seconds after that a song takes to get back to its
/// own speed.
const BLEND: f64 = 8.0;
const EASE: f64 = 6.0;

impl Song {
	fn bar(&self) -> f64 {
		240.0 / self.bpm
	}
}

/// One song's turn. Times are seconds since the radio came on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
	pub song:  usize,
	/// Comes in; is on its own from; the next comes in; is gone.
	pub start: f64,
	pub alone: f64,
	pub next:  f64,
	pub end:   f64,
	/// Where in the song it starts, and how fast it runs to begin with.
	from:      f64,
	speed:     f64,
	/// Spun back and cut at the end, not mixed out of.
	cut:       bool
}

impl Turn {
	/// Where the needle is at `t`.
	pub fn at(
		&self,
		t: f64
	) -> f64 {
		let u = t - self.start;
		let b = self.alone - self.start;
		let straight = if b <= 0.0 || u <= b {
			u * if b > 0.0 { self.speed } else { 1.0 }
		} else {
			let e = (u - b).min(EASE);
			b * self.speed + e * self.speed + (1.0 - self.speed) * e * e / (2.0 * EASE) + (u - b - e)
		};
		// The last beat and a bit of a cut: a hand on the record, backwards.
		let back = SPIN - (self.end - t);
		if self.cut && back > 0.0 {
			let k = (back / SPIN).min(1.0);
			return self.from + straight - back - 2.6 * (1.0 - (1.0 - k) * (1.0 - k));
		}
		self.from + straight
	}

	/// When the needle gets to `pos`, once it's at its own speed.
	fn when(
		&self,
		pos: f64
	) -> f64 {
		let t = self.alone + EASE;
		t + pos - (self.from + (self.alone - self.start) * if self.alone > self.start { self.speed } else { 1.0 } + if self.alone > self.start { EASE * (1.0 + self.speed) * 0.5 } else { EASE })
	}
}

const SPIN: f64 = 0.55;

fn near(
	a: &Song,
	b: &Song
) -> bool {
	(a.bpm / b.bpm - 1.0).abs() < 0.06
}

/// What's on, in order: the same for the same seed. All three before any comes round again, and
/// none twice running.
pub struct List {
	rng:   u64,
	bag:   Vec<usize>,
	turns: Vec<Turn>,
	ahead: usize
}

impl List {
	pub fn new(seed: u32) -> Self {
		let mut l = List { rng: (seed as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, bag: Vec::new(), turns: Vec::new(), ahead: usize::MAX };
		l.ahead = l.draw();
		l
	}

	fn draw(&mut self) -> usize {
		if self.bag.is_empty() {
			self.bag = (0..SONGS.len()).collect();
		}
		loop {
			self.rng ^= self.rng << 13;
			self.rng ^= self.rng >> 7;
			self.rng ^= self.rng << 17;
			let i = (self.rng >> 33) as usize % self.bag.len();
			if self.bag[i] != self.ahead {
				return self.bag.swap_remove(i);
			}
			if self.bag.len() == 1 {
				self.bag = (0..SONGS.len()).collect();
			}
		}
	}

	fn more(&mut self) {
		let song = self.ahead;
		self.ahead = self.draw();
		let (me, then) = (&SONGS[song], &SONGS[self.ahead]);
		let mut t = Turn { song, start: 0.0, alone: 0.0, next: 0.0, end: 0.0, from: me.first + me.from * me.bar(), speed: 1.0, cut: !near(me, then) };
		if let Some(last) = self.turns.last() {
			(t.start, t.alone) = (last.next, last.end);
			if last.end > last.next {
				t.from = me.first;
				t.speed = SONGS[last.song].bpm / me.bpm;
			}
		}
		t.end = t.when(me.first + me.to * me.bar());
		t.next = if t.cut { t.end } else { t.end - BLEND * me.bar() };
		self.turns.push(t);
	}

	/// The turns on at `t` (two of them while they're being mixed), and the one before, whose
	/// echo may still be hanging.
	pub fn on(
		&mut self,
		t: f64
	) -> (Turn, Option<Turn>) {
		while self.turns.last().is_none_or(|l| l.next <= t) {
			self.more();
		}
		let i = self.turns.iter().rposition(|x| x.start <= t).unwrap_or(0);
		(self.turns[i], i.checked_sub(1).map(|i| self.turns[i]))
	}
}

pub struct Record {
	pub rate: u32,
	pub pcm:  Vec<[i16; 2]>
}

impl Record {
	/// The sound at a time in seconds, between the samples.
	fn at(
		&self,
		t: f64
	) -> [f32; 2] {
		let x = t * self.rate as f64;
		if x < 1.0 || x as usize + 3 > self.pcm.len() {
			return [0.0; 2];
		}
		let (i, f) = (x as usize, x.fract() as f32);
		let p = |k: usize, c: usize| self.pcm[i + k - 1][c] as f32 / 32_768.0;
		[0, 1].map(|c| {
			let (a, b, d, e) = (p(0, c), p(1, c), p(2, c), p(3, c));
			b + 0.5 * f * (d - a + f * (2.0 * a - 5.0 * b + 4.0 * d - e + f * (3.0 * (b - d) + e - a)))
		})
	}
}

/// Both decks, through the mixer and out of the dashboard.
pub struct Mixer {
	pub list: List,
	/// Seconds the radio's been on.
	pub t:    f64,
	low:      [[[f32; 2]; 2]; SONGS.len()],
	echo:     Vec<[f32; 2]>,
	head:     usize,
	damp:     [f32; 2],
	thin:     [f32; 2]
}

fn smooth(
	a: f64,
	b: f64,
	x: f64
) -> f32 {
	let k = ((x - a) / (b - a)).clamp(0.0, 1.0) as f32;
	k * k * (3.0 - 2.0 * k)
}

impl Mixer {
	pub fn new(seed: u32) -> Self {
		Mixer { list: List::new(seed), t: 0.0, low: default(), echo: vec![[0.0; 2]; RATE as usize], head: 0, damp: [0.0; 2], thin: [0.0; 2] }
	}

	/// What's loudest now.
	pub fn song(&mut self) -> usize {
		let (a, b) = self.list.on(self.t);
		match b {
			Some(b) if self.t < (b.next + b.end) * 0.5 => b.song,
			_ => a.song
		}
	}

	/// The next sample, left and right.
	pub fn next(
		&mut self,
		records: &[Record]
	) -> [f32; 2] {
		let t = self.t;
		self.t += 1.0 / RATE as f64;
		let (new, old) = self.list.on(t);
		let mut out = [0.0f32; 2];
		let mut send = [0.0f32; 2];
		let mix = old.map_or(1.0, |o| if o.end > o.next { (t - o.next) / (o.end - o.next) } else { 1.0 });
		for (deck, turn) in [(0, Some(new)), (1, old.filter(|o| t < o.end))] {
			let Some(turn) = turn else { continue };
			// (A song keeps its own filter as it goes from coming in to going out.)
			let Some(r) = records.get(turn.song) else { continue };
			let s = r.at(turn.at(t));
			let g = SONGS[turn.song].gain;
			let (level, bass) = if deck == 0 {
				(smooth(0.0, 0.3, mix), if mix < 1.0 { smooth(0.47, 0.53, mix) } else { 1.0 })
			} else {
				(1.0 - smooth(0.6, 1.0, mix), 1.0 - smooth(0.47, 0.53, mix))
			};
			// (In on a cut: a few milliseconds, so it doesn't tick.)
			let level = level * ((t - turn.start) / 0.004).clamp(0.0, 1.0) as f32 * ((turn.end - t) / 0.004).clamp(0.0, 1.0) as f32;
			for c in 0..2 {
				let l = &mut self.low[turn.song][c];
				let k = 1.0 - (-std::f32::consts::TAU * 190.0 / RATE as f32).exp();
				l[0] += k * (s[c] - l[0]);
				l[1] += k * (l[0] - l[1]);
				out[c] += (s[c] - l[1] * (1.0 - bass)) * level * g;
				if turn.cut && turn.end - t < 1.0 {
					send[c] += s[c] * g * 0.55;
				}
			}
		}
		// The echo: three quarters of a beat of what's been cut, thinner each time round.
		let beat = old.map_or(0.5, |o| 60.0 / SONGS[o.song].bpm);
		let beat = if new.cut && new.end - t < 1.0 { 60.0 / SONGS[new.song].bpm } else { beat };
		let n = self.echo.len();
		let back = ((beat * 0.75 * RATE as f64) as usize).min(n - 1);
		let wet = self.echo[(self.head + n - back) % n];
		for c in 0..2 {
			self.damp[c] += 0.32 * (wet[c] - self.damp[c]);
			self.thin[c] += 0.03 * (self.damp[c] - self.thin[c]);
			let e = self.damp[c] - self.thin[c];
			out[c] += e * 0.6;
			// (Crossing over from side to side.)
			self.echo[self.head][1 - c] = send[c] + e * 0.62;
		}
		self.head = (self.head + 1) % n;
		out.map(|x| (x * 0.95).tanh())
	}
}

fn default<T: Default>() -> T {
	T::default()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn they_all_come_round_and_none_twice_running() {
		for seed in 0..200 {
			let mut l = List::new(seed);
			for _ in 0..30 {
				l.more();
			}
			assert!(l.turns.windows(2).all(|w| w[0].song != w[1].song && w[0].next == w[1].start));
			assert!((0..3).all(|s| l.turns[..5].iter().any(|t| t.song == s)));
		}
	}

	#[test]
	fn the_beats_land_together() {
		for seed in 0..40 {
			let mut l = List::new(seed);
			for _ in 0..12 {
				l.more();
			}
			for w in l.turns.windows(2).filter(|w| !w[0].cut) {
				for i in 0..32 {
					let t = w[0].next + (w[0].end - w[0].next) * i as f64 / 32.0;
					let beat = |t: &Turn, at: f64| (t.at(at) - SONGS[t.song].first) * SONGS[t.song].bpm / 60.0;
					let off = beat(&w[0], t) - beat(&w[1], t);
					assert!((off - off.round()).abs() < 0.01, "{off} beats out");
				}
			}
		}
	}
}
