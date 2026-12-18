//! Charts as data: a song is a list of bars, each bar 16 sixteenth-note steps.
//! A step is `.` (rest) or the lane digits to hit together (`1`..`5`, `14` is a
//! chord). The same grid drives the synthesiser (synth.rs), so the notes on the
//! highway and the notes you hear are the same data: what you see is what plays.
//!
//! Drum cells: `k` kick, `s` snare, `h` hat, `x` kick+hat, `y` snare+hat.

pub const LANES: usize = 5;
pub const STEPS: usize = 16;
/// Silence before the first step of the chart, in the audio and on the clock.
pub const LEAD: f32 = 2.0;

pub struct Bar {
	/// 16 whitespace-separated cells.
	pub notes: &'static str,
	/// Semitones above the song's root that this bar's chord sits on (guitar and bass).
	pub root:  i32,
	/// 16 characters.
	pub drums: &'static str
}

pub struct SongDef {
	pub title:      &'static str,
	pub blurb:      &'static str,
	pub difficulty: &'static str,
	pub bpm:        f32,
	/// MIDI note of the root (guitar register).
	pub root_midi:  i32,
	/// Semitones above the bar's root for each lane.
	pub lanes:      [i32; LANES],
	/// The bass plays on every `bass_every`th step.
	pub bass_every: usize,
	/// How fast notes fall, in design pixels per second.
	pub speed:      f32,
	/// How much a miss hurts the crowd (1.0 is normal).
	pub harsh:      f32,
	/// A recorded song: the folder under assets/ holding `band.wav` and `lead.wav` (the lead is
	/// what drops out on a miss), already padded with `LEAD` seconds of silence. None: synthesised.
	/// A folder of recorded stems (.ogg): the melody is the guitar part, the rest the band.
	pub recording:  Option<&'static str>,
	pub bars:       &'static [Bar]
}

/// One note on the highway: when (seconds on the audio clock, lead-in included)
/// and which lanes (bit 0 is green).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
	pub t:    f32,
	pub mask: u8
}

impl SongDef {
	pub fn step_secs(&self) -> f32 {
		60.0 / self.bpm / 4.0
	}

	pub fn beat_secs(&self) -> f32 {
		60.0 / self.bpm
	}

	/// Audio-clock time of global step `n`.
	pub fn step_time(
		&self,
		n: usize
	) -> f32 {
		LEAD + n as f32 * self.step_secs()
	}

	/// Length of the whole track, with a tail for the last note to ring out.
	pub fn length(&self) -> f32 {
		self.step_time(self.bars.len() * STEPS) + 1.5
	}

	/// The cells of one bar as lane masks (0 = rest).
	pub fn cells(bar: &Bar) -> Vec<u8> {
		bar.notes
			.split_whitespace()
			.map(|c| {
				c.bytes()
					.filter(|b| (b'1'..=b'5').contains(b))
					.fold(0u8, |m, b| m | 1 << (b - b'1'))
			})
			.collect()
	}

	/// Every note, in time order.
	pub fn notes(&self) -> Vec<Note> {
		let mut out = Vec::new();
		for (b, bar) in self.bars.iter().enumerate() {
			for (s, mask) in Self::cells(bar).into_iter().enumerate() {
				if mask != 0 {
					out.push(Note {
						t: self.step_time(b * STEPS + s),
						mask
					});
				}
			}
		}
		out
	}
}

macro_rules! bar {
	($root:expr, $notes:expr, $drums:expr) => {
		Bar {
			notes: $notes,
			root:  $root,
			drums: $drums
		}
	};
}

// ---- 1. Haunted Hallway Boogie: 100 BPM blues-rock riff in A ------------------------
const HH_INTRO: Bar = bar!(0, ". . . . . . . . . . . . . . . .", "x.h.y.h.x.h.y.h.");
const HH_A: Bar = bar!(0, "1 . . . 2 . . . 3 . . . 2 . . .", "x.h.y.h.x.h.y.h.");
const HH_B: Bar = bar!(0, "1 . . . 1 . 2 . 3 . . . 2 . 1 .", "x.h.y.h.x.h.y.h.");
const HH_C: Bar = bar!(5, "2 . . . 3 . . . 4 . . . 3 . . .", "x.h.y.h.x.h.y.h.");
const HH_D: Bar = bar!(5, "2 . . . 2 . 3 . 4 . . . 3 . 2 .", "x.h.y.h.x.h.y.h.");
const HH_E: Bar = bar!(7, "3 . . . 4 . . . 3 . 2 . 1 . . .", "x.h.y.h.x.h.y.h.");
const HH_F: Bar = bar!(0, "1 . 2 . 3 . 4 . 3 . 2 . 1 . . .", "x.h.y.h.x.hhyyyy");
const HH_END: Bar = bar!(0, "1 . . . . . . . . . . . . . . .", "x...............");

pub const HAUNTED: SongDef = SongDef {
	title:      "Haunted Hallway Boogie",
	blurb:      "Blues rock. Walk slowly, play loudly.",
	difficulty: "EASY",
	bpm:        100.0,
	root_midi:  45,
	lanes:      [0, 3, 5, 7, 10],
	bass_every: 2,
	speed:      250.0,
	harsh:      0.7,
	recording:  None,
	bars:       &[
		HH_INTRO, HH_A, HH_A, HH_B, HH_A, HH_A, HH_B, HH_D, HH_C, HH_C, HH_D, HH_C, HH_A, HH_B, HH_E, HH_F, HH_A, HH_B,
		HH_END
	]
};

// ---- 2. Night Shift: 130 BPM power chords in E minor ---------------------------------
const NS_INTRO: Bar = bar!(0, ". . . . . . . . . . . . . . . .", "x.h.y.h.x.h.y.h.");
const NS_1: Bar = bar!(0, "14 . . 14 . . 14 . . 14 . . 25 . 14 .", "x.h.y.h.x.xhy.h.");
const NS_2: Bar = bar!(8, "14 . 14 . . 3 . 4 . . 14 . 3 . 4 .", "x.h.y.h.x.xhy.h.");
const NS_3: Bar = bar!(3, "1 1 . 3 1 . 4 . 1 1 . 3 4 . 5 .", "x.h.y.h.x.xhy.h.");
const NS_4: Bar = bar!(10, "25 . 14 . 3 4 5 . 5 4 3 . 2 3 14 .", "x.h.y.hhx.xhy.yy");
const NS_5: Bar = bar!(0, "14 . 14 . 25 . 25 . 14 . 14 . 3 . 5 .", "x.h.y.h.x.xhy.h.");
const NS_END: Bar = bar!(0, "14 . . . . . . . . . . . . . . .", "x...............");

pub const NIGHT_SHIFT: SongDef = SongDef {
	title:      "Night Shift",
	blurb:      "Power chords for people who should be asleep.",
	difficulty: "MEDIUM",
	bpm:        130.0,
	root_midi:  40,
	lanes:      [0, 3, 5, 7, 10],
	bass_every: 2,
	speed:      310.0,
	harsh:      1.0,
	recording:  None,
	bars:       &[
		NS_INTRO, NS_1, NS_1, NS_2, NS_2, NS_3, NS_3, NS_4, NS_1, NS_1, NS_2, NS_2, NS_5, NS_5, NS_3, NS_4, NS_1, NS_2,
		NS_5, NS_4, NS_END
	]
};

// ---- 3. Flashlight Shredder: 160 BPM solo in D minor ---------------------------------
const FS_INTRO: Bar = bar!(0, ". . . . . . . . . . . . . . . .", "x.h.y.h.x.h.y.h.");
const FS_1: Bar = bar!(0, "1 2 3 2 3 4 3 4 5 4 3 4 3 2 1 .", "x.xhy.hhx.xhy.hh");
const FS_2: Bar = bar!(0, "1 . 1 3 . 3 5 . 4 . 3 . 2 3 1 .", "x.xhy.hhx.xhy.hh");
const FS_3: Bar = bar!(8, "14 . 3 4 5 4 3 . 2 3 4 5 45 . 3 .", "x.xhy.hhx.xhy.hh");
const FS_4: Bar = bar!(10, "5 4 5 3 4 3 2 3 2 1 2 1 . 3 . 5", "x.xhy.hhx.xhyyyy");
const FS_5: Bar = bar!(0, "13 . 13 . 25 . 25 . 35 . 35 . 2 3 4 5", "x.xhy.hhx.xhy.hh");
const FS_6: Bar = bar!(7, "1 2 3 4 5 4 3 2 1 2 3 4 5 4 3 2", "x.xhy.hhx.xhy.hh");
const FS_END: Bar = bar!(0, "145 . . . . . . . . . . . . . . .", "x...............");

pub const SHREDDER: SongDef = SongDef {
	title:      "Flashlight Shredder",
	blurb:      "Fast fingers. The batteries last about as long as you.",
	difficulty: "HARD",
	bpm:        160.0,
	root_midi:  38,
	lanes:      [0, 3, 5, 7, 10],
	bass_every: 2,
	speed:      380.0,
	harsh:      1.25,
	recording:  None,
	bars:       &[
		FS_INTRO, FS_1, FS_2, FS_1, FS_3, FS_4, FS_5, FS_2, FS_1, FS_3, FS_6, FS_4, FS_5, FS_6, FS_1, FS_3, FS_2, FS_5,
		FS_6, FS_4, FS_6, FS_5, FS_1, FS_END
	]
};

pub const SONGS: [&SongDef; 4] = [&HAUNTED, &NIGHT_SHIFT, &SHREDDER, &super::bottleneck::BOTTLENECK];

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_bar_has_sixteen_cells_and_sixteen_drums() {
		for s in SONGS {
			for (i, b) in s.bars.iter().enumerate() {
				assert_eq!(SongDef::cells(b).len(), STEPS, "{} bar {i}", s.title);
				assert_eq!(b.drums.len(), STEPS, "{} bar {i} drums", s.title);
			}
		}
	}

	#[test]
	fn songs_are_long_enough_and_in_time_order() {
		for s in SONGS {
			let notes = s.notes();
			assert!(notes.len() > 50, "{}: {}", s.title, notes.len());
			assert!(notes.windows(2).all(|w| w[0].t < w[1].t));
			let max = if s.recording.is_some() { 180.0 } else { 60.0 };
			assert!(s.length() > 30.0 && s.length() < max, "{} {}", s.title, s.length());
		}
	}

	#[test]
	fn first_note_time_is_lead_plus_whole_bars() {
		let n = HAUNTED.notes();
		assert!((n[0].t - (LEAD + 16.0 * HAUNTED.step_secs())).abs() < 1e-5);
	}

	#[test]
	fn chords_parse_to_masks() {
		let b = bar!(0, "14 . 5 . . . . . . . . . . . . 123", "................");
		let c = SongDef::cells(&b);
		assert_eq!((c[0], c[2], c[15]), (0b01001, 0b10000, 0b00111));
	}
}
