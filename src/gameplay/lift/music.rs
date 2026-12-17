//! The lift's music, written as notes and then synthesised (no asset files): a lazy
//! bossa-nova elevator tune at 90 BPM. An electric piano comps ii-V-I chords (major
//! 7ths, 9ths, 13ths), a walking bass runs underneath, a shaker and a brushed hat keep
//! time with a gentle swing, and a vibraphone sings a sparse, unhurried melody.
//! 32 bars (about 85 s) loop seamlessly: tails wrap round the end.
//!
//! The note and chord maths (`arrangement`) is pure and tested; `render` turns the
//! notes into samples; `darken` makes the muffled, reverberant copy that plays through
//! walls and in the creepy parts of the ride; `mix` says how loud and how warped it is
//! for where you stand.

use std::f32::consts::TAU;

use crate::textures::Rng;

pub const BPM: f32 = 90.0;
pub const BARS: usize = 32;
pub const BEATS: f32 = BARS as f32 * 4.0;
pub const RATE: u32 = 22_050;
/// How far the offbeat eighths are pushed late (in beats): a gentle swing.
pub const SWING: f32 = 0.09;
/// Seconds per beat.
pub const SPB: f32 = 60.0 / BPM;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Voice {
	Epiano,
	Vibes,
	Bass,
	Hat,
	Shaker
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Note {
	/// Beats from the start of the loop.
	pub start: f32,
	/// Beats it is held.
	pub len:   f32,
	/// MIDI pitch (0 for the percussion).
	pub midi:  u8,
	/// 0 to 1.
	pub vel:   f32,
	pub voice: Voice
}

/// MIDI ranges each voice stays inside.
pub fn range(voice: Voice) -> (u8, u8) {
	match voice {
		Voice::Epiano => (52, 80),
		Voice::Vibes => (69, 88),
		Voice::Bass => (33, 55),
		Voice::Hat | Voice::Shaker => (0, 0)
	}
}

#[derive(Clone, Copy, Debug)]
pub struct Chord {
	/// Pitch class of the root, C = 0.
	pub root:  u8,
	#[cfg_attr(not(test), allow(dead_code))]
	pub name:  &'static str,
	/// Semitones above the root: 3rd or 4th (for the bass), then the voicing's tones.
	pub third: u8,
	pub tones: [u8; 4]
}

const fn ch(
	root: u8,
	name: &'static str,
	third: u8,
	tones: [u8; 4]
) -> Chord {
	Chord {
		root,
		name,
		third,
		tones
	}
}

const D: u8 = 2;
const E: u8 = 4;
const F: u8 = 5;
const G: u8 = 7;
const A: u8 = 9;
const BB: u8 = 10;
const B: u8 = 11;
const C: u8 = 0;

fn dm9() -> Chord {
	ch(D, "Dm9", 3, [3, 10, 14, 7])
}
fn g13() -> Chord {
	ch(G, "G13", 4, [4, 10, 14, 21])
}
fn cmaj9() -> Chord {
	ch(C, "Cmaj9", 4, [4, 11, 14, 7])
}
fn a7b9() -> Chord {
	ch(A, "A7b9", 4, [4, 10, 13, 7])
}
fn em7() -> Chord {
	ch(E, "Em7", 3, [3, 10, 14, 7])
}
fn fmaj9() -> Chord {
	ch(F, "Fmaj9", 4, [4, 11, 14, 7])
}
fn bb13() -> Chord {
	ch(BB, "Bb13", 4, [4, 10, 14, 21])
}
fn a7b13() -> Chord {
	ch(A, "A7b13", 4, [4, 10, 14, 20])
}
fn g13b9() -> Chord {
	ch(G, "G13b9", 4, [4, 10, 13, 21])
}
fn bm7b5() -> Chord {
	ch(B, "Bm7b5", 3, [3, 10, 13, 6])
}
fn e7b9() -> Chord {
	ch(E, "E7b9", 4, [4, 10, 13, 7])
}
fn am9() -> Chord {
	ch(A, "Am9", 3, [3, 10, 14, 7])
}

/// The chord of each bar: four 8-bar choruses of ii-V-I changes in C.
pub fn progression() -> Vec<Chord> {
	vec![
		// A: ii V I, a turn through VI7
		dm9(),
		g13(),
		cmaj9(),
		a7b9(),
		dm9(),
		g13(),
		cmaj9(),
		cmaj9(),
		// B: iii-VI-ii-V, then home by way of IV
		em7(),
		a7b9(),
		dm9(),
		g13(),
		cmaj9(),
		fmaj9(),
		dm9(),
		g13b9(),
		// C: a lift to IV, a minor ii-V-i-ish detour
		fmaj9(),
		bb13(),
		em7(),
		a7b9(),
		dm9(),
		g13(),
		cmaj9(),
		a7b13(),
		// D: the turnaround back to the top
		dm9(),
		g13(),
		em7(),
		am9(),
		dm9(),
		g13(),
		bm7b5(),
		e7b9(),
	]
}

/// A pitch class (in semitones above a C) folded into `lo..=hi`, as near to `near` as it gets.
fn fold(
	semis: i32,
	lo: u8,
	hi: u8,
	near: i32
) -> u8 {
	let pc = semis.rem_euclid(12);
	let mut best = None;
	for oct in 0..11 {
		let m = pc + oct * 12;
		if m >= lo as i32 && m <= hi as i32 {
			let d = (m - near).abs();
			if best.is_none_or(|(bd, _)| d < bd) {
				best = Some((d, m));
			}
		}
	}
	best.map(|(_, m)| m as u8).unwrap_or(lo)
}

/// A bar's offbeat is late by `SWING`.
fn swung(beat: f32) -> f32 {
	if (beat * 2.0).fract().abs() < 1e-3 && (beat.fract() - 0.5).abs() < 1e-3 {
		beat + SWING
	} else {
		beat
	}
}

/// Every note of the loop, in order of start. Deterministic.
pub fn arrangement() -> Vec<Note> {
	let chords = progression();
	let mut rng = Rng::new(0x00E1_E7A7);
	let mut notes = Vec::new();
	let (elo, ehi) = range(Voice::Epiano);
	let (vlo, vhi) = range(Voice::Vibes);
	let (blo, bhi) = range(Voice::Bass);
	let mut lead_prev = 79;
	for (bar, c) in chords.iter().enumerate() {
		let b0 = bar as f32 * 4.0;
		let next = chords[(bar + 1) % chords.len()];
		// Electric piano: a syncopated bossa comp, the voicing four tones in the middle.
		let hits: &[f32] = if bar % 2 == 0 {
			&[0.0, 1.5, 3.0]
		} else {
			&[0.5, 2.0, 3.5]
		};
		for (hi_i, h) in hits.iter().enumerate() {
			for (k, t) in c.tones.iter().enumerate() {
				let m = fold(c.root as i32 + *t as i32, elo + 4, ehi - 6, 62 + k as i32 * 3);
				notes.push(Note {
					start: b0 + swung(*h) + k as f32 * 0.012,
					len:   if hi_i == 0 { 1.2 } else { 0.8 },
					midi:  m,
					vel:   (if hi_i == 0 { 0.62 } else { 0.5 }) - k as f32 * 0.04,
					voice: Voice::Epiano
				});
			}
		}
		// Walking bass: root, third, fifth, then a half step into the next root.
		let root = fold(c.root as i32, blo, 47, 41);
		let third = fold(c.root as i32 + c.third as i32, blo, bhi, root as i32 + 4);
		let fifth = fold(c.root as i32 + 7, blo, bhi, root as i32 + 7);
		let nr = fold(next.root as i32, blo, 47, root as i32);
		let approach = if nr as i32 > root as i32 { nr - 1 } else { nr + 1 }.clamp(blo, bhi);
		for (i, m) in [root, third, fifth, approach].into_iter().enumerate() {
			notes.push(Note {
				start: b0 + i as f32,
				len:   0.92,
				midi:  m,
				vel:   if i == 0 { 0.8 } else { 0.62 },
				voice: Voice::Bass
			});
		}
		// Percussion: the shaker on every eighth, a brushed hat on the backbeat.
		for e in 0..8 {
			let off = e as f32 * 0.5;
			notes.push(Note {
				start: b0 + swung(off),
				len:   0.25,
				midi:  0,
				vel:   if e % 2 == 0 { 0.16 } else { 0.28 },
				voice: Voice::Shaker
			});
		}
		for beat in [1.0, 3.0] {
			notes.push(Note {
				start: b0 + beat,
				len:   0.4,
				midi:  0,
				vel:   0.4,
				voice: Voice::Hat
			});
		}
		// The melody: lazy, mostly chord tones, a rest every so often.
		let pool: Vec<i32> = [c.tones[0], c.tones[1], c.tones[2], c.tones[3], 0]
			.iter()
			.map(|t| c.root as i32 + *t as i32)
			.collect();
		let rhythm: &[(f32, f32)] = match (bar + rng.below(3)) % 5 {
			0 => &[(1.0, 1.5), (2.5, 0.5), (3.0, 1.0)],
			1 => &[(0.5, 1.0), (2.0, 2.0)],
			2 => &[(0.0, 3.0)],
			3 => &[],
			_ => &[(1.5, 0.5), (2.0, 0.5), (2.5, 1.5)]
		};
		for (t, len) in rhythm {
			let pick = pool[rng.below(pool.len())];
			let step = fold(pick, vlo, vhi, lead_prev);
			lead_prev = step as i32;
			notes.push(Note {
				start: b0 + swung(*t),
				len:   *len,
				midi:  step,
				vel:   0.5 + rng.f() * 0.15,
				voice: Voice::Vibes
			});
		}
	}
	notes.sort_by(|a, b| a.start.total_cmp(&b.start));
	notes
}

pub fn loop_secs() -> f32 {
	BEATS * SPB
}

pub fn freq(midi: u8) -> f32 {
	440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0)
}

fn add(
	out: &mut [f32],
	start: usize,
	i: usize,
	v: f32
) {
	let n = out.len();
	out[(start + i) % n] += v;
}

fn lp_coef(fc: f32) -> f32 {
	1.0 - (-TAU * fc / RATE as f32).exp()
}

/// The notes as one loop of samples (about -1 to 1).
pub fn render(notes: &[Note]) -> Vec<f32> {
	let n = (loop_secs() * RATE as f32) as usize;
	let mut out = vec![0.0f32; n];
	let sr = RATE as f32;
	let mut rng = Rng::new(0xB055A);
	for note in notes {
		let start = (note.start * SPB * sr) as usize % n;
		let hold = note.len * SPB;
		match note.voice {
			Voice::Epiano => {
				let f = freq(note.midi);
				let len = (hold + 1.6).min(3.0);
				for i in 0..(len * sr) as usize {
					let t = i as f32 / sr;
					let attack = 1.0 - (-t * 400.0).exp();
					let decay = (-t * 2.4).exp();
					// Released when the note ends.
					let rel = if t > hold { (-(t - hold) * 9.0).exp() } else { 1.0 };
					let idx = (1.9 * note.vel + 0.2) * (-t * 5.5).exp() + 0.25;
					let m = (TAU * f * t).sin();
					let body = (TAU * f * t + idx * m).sin();
					let tine = 0.10 * (TAU * f * 7.0 * t).sin() * (-t * 22.0).exp() * note.vel;
					let trem = 1.0 + 0.07 * (TAU * 4.6 * t).sin();
					add(
						&mut out,
						start,
						i,
						(body * 0.8 + tine) * attack * decay * rel * trem * note.vel * 0.22
					);
				}
			}
			Voice::Vibes => {
				let f = freq(note.midi);
				let len = (hold + 1.4).min(3.4);
				for i in 0..(len * sr) as usize {
					let t = i as f32 / sr;
					let attack = 1.0 - (-t * 700.0).exp();
					let decay = (-t * 1.7).exp();
					let rel = if t > hold { (-(t - hold) * 3.0).exp() } else { 1.0 };
					let motor = 1.0 + 0.28 * (TAU * 5.2 * t).sin();
					let s = (TAU * f * t).sin() + 0.28 * (TAU * f * 3.99 * t).sin() * (-t * 6.0).exp();
					add(&mut out, start, i, s * attack * decay * rel * motor * note.vel * 0.2);
				}
			}
			Voice::Bass => {
				let f = freq(note.midi);
				let len = hold + 0.25;
				for i in 0..(len * sr) as usize {
					let t = i as f32 / sr;
					let attack = 1.0 - (-t * 600.0).exp();
					let rel = if t > hold { (-(t - hold) * 30.0).exp() } else { 1.0 };
					let decay = 0.55 + 0.45 * (-t * 4.0).exp();
					let s = (TAU * f * t).sin() + 0.3 * (TAU * 2.0 * f * t).sin() + 0.08 * (TAU * 3.0 * f * t).sin();
					add(&mut out, start, i, s * attack * rel * decay * note.vel * 0.34);
				}
			}
			Voice::Hat | Voice::Shaker => {
				let hat = note.voice == Voice::Hat;
				let len = if hat { 0.24 } else { 0.1 };
				let mut lo = 0.0f32;
				let a = lp_coef(if hat { 5200.0 } else { 3800.0 });
				for i in 0..(len * sr) as usize {
					let t = i as f32 / sr;
					let w = rng.f() * 2.0 - 1.0;
					lo += (w - lo) * a;
					let hp = w - lo;
					// A brush swishes in; a shaker snaps.
					let env = if hat {
						(1.0 - (-t * 120.0).exp()) * (-t * 22.0).exp()
					} else {
						(1.0 - (-t * 500.0).exp()) * (-t * 45.0).exp()
					};
					add(&mut out, start, i, hp * env * note.vel * 0.3);
				}
			}
		}
	}
	// A little glue, then level.
	for s in out.iter_mut() {
		*s = (*s * 1.4).tanh();
	}
	let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
	for s in out.iter_mut() {
		*s *= 0.8 / peak;
	}
	out
}

/// The muffled copy: dark, with a long reverb that wraps round the loop. It is what you
/// hear through a wall, and what the music turns into when the ride goes wrong.
pub fn darken(src: &[f32]) -> Vec<f32> {
	let n = src.len();
	let a = lp_coef(1100.0);
	let (mut l1, mut l2) = (0.0f32, 0.0f32);
	let dull: Vec<f32> = src
		.iter()
		.map(|s| {
			l1 += (*s - l1) * a;
			l2 += (l1 - l2) * a;
			l2
		})
		.collect();
	let mut out = dull.clone();
	for (d, g) in [
		(0.043, 0.38),
		(0.071, 0.32),
		(0.113, 0.27),
		(0.171, 0.22),
		(0.263, 0.16)
	] {
		let off = (d * RATE as f32) as usize % n;
		for i in 0..n {
			out[i] += dull[(i + n - off) % n] * g;
		}
	}
	let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
	for s in out.iter_mut() {
		*s *= 0.8 / peak;
	}
	out
}

/// Where the listener is, as far as the music cares.
#[derive(Clone, Copy, Debug)]
pub struct Listen {
	/// Metres to the car.
	pub dist:     f32,
	/// Metres above or below the car.
	pub dy:       f32,
	pub in_car:   bool,
	/// 0 shut, 1 open: how much of the car's sound gets out.
	pub doors:    f32,
	/// Standing in the lobby the car's doors open onto.
	pub in_lobby: bool,
	/// 0 (cheery) to 1 (wrong).
	pub eerie:    f32,
	/// Seconds, for the wobble.
	pub t:        f32
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
	/// Volume of the bright copy and of the muffled one (0 to 1).
	pub bright: f32,
	pub dark:   f32,
	/// Playback speed (1 normal; below is tape slowing down and sagging).
	pub speed:  f32
}

fn smooth(x: f32) -> f32 {
	let x = x.clamp(0.0, 1.0);
	x * x * (3.0 - 2.0 * x)
}

pub fn mix(l: Listen) -> Mix {
	let eerie = l.eerie.clamp(0.0, 1.0);
	// How loud, before the tone: full in the car, open doors carry into the lobby, shut
	// doors and walls take most of it, and it all fades into the hum with distance.
	let level = if l.in_car {
		1.0
	} else {
		let near = 1.0 / (1.0 + (l.dist / 5.5).powi(2));
		let tail = smooth(1.0 - l.dist / 26.0);
		let through = 0.22 + 0.78 * l.doors;
		let lobby = if l.in_lobby { 1.0 } else { 0.45 };
		let floors = if l.dy.abs() > 3.0 { 0.3 } else { 1.0 };
		(near * 0.8 + tail * 0.2) * through * lobby * floors * smooth(1.0 - l.dist / 40.0)
	};
	// How bright: in the car or in the open doorway; otherwise it is heard through walls.
	let open = if l.in_car {
		1.0
	} else {
		l.doors * if l.in_lobby { 1.0 } else { 0.35 }
	};
	let dark = (1.0 - open * 0.9 + eerie * 0.55).clamp(0.0, 1.0);
	let wobble = (l.t * 0.8).sin() * 0.6 + (l.t * 3.3).sin() * 0.4;
	Mix {
		bright: level * (1.0 - dark),
		dark:   level * dark * 1.1,
		speed:  (1.0 - 0.16 * eerie * (0.7 + 0.3 * wobble) - 0.012 * eerie * (l.t * 6.1).sin()).clamp(0.6, 1.0)
	}
}

/// How wrong the music sounds: higher floors are worse, and the middle of a ride most of all.
pub fn eerie(
	pos_floor: f32,
	floors: usize,
	ride: f32
) -> f32 {
	let h = pos_floor / (floors.max(2) - 1) as f32;
	(0.12 + 0.55 * h + 0.3 * (ride.clamp(0.0, 1.0) * std::f32::consts::PI).sin()).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_loop_is_about_a_minute_and_a_half() {
		assert!((60.0..=90.0).contains(&loop_secs()), "{}", loop_secs());
		assert_eq!(progression().len(), BARS);
	}

	#[test]
	fn every_note_is_in_its_voices_range() {
		for n in arrangement() {
			let (lo, hi) = range(n.voice);
			if matches!(n.voice, Voice::Hat | Voice::Shaker) {
				assert_eq!(n.midi, 0);
			} else {
				assert!((lo..=hi).contains(&n.midi), "{n:?} not in {lo}..={hi}");
			}
			assert!(n.start >= 0.0 && n.start < BEATS + 1.0, "{n:?}");
			assert!(n.len > 0.0 && n.vel > 0.0 && n.vel <= 1.0, "{n:?}");
		}
	}

	#[test]
	fn it_is_deterministic() {
		assert_eq!(arrangement(), arrangement());
		let r = render(&arrangement());
		let r2 = render(&arrangement());
		assert_eq!(r.len(), r2.len());
		assert!(r.iter().zip(&r2).all(|(a, b)| a == b));
	}

	#[test]
	fn it_has_all_the_parts_and_the_changes_are_ii_v_i() {
		let notes = arrangement();
		for v in [Voice::Epiano, Voice::Vibes, Voice::Bass, Voice::Hat, Voice::Shaker] {
			assert!(notes.iter().any(|n| n.voice == v), "{v:?} never plays");
		}
		// Four notes in every walking bar.
		assert_eq!(notes.iter().filter(|n| n.voice == Voice::Bass).count(), BARS * 4);
		let names: Vec<&str> = progression().iter().map(|c| c.name).collect();
		assert_eq!(&names[0..3], &["Dm9", "G13", "Cmaj9"]);
		assert!(names.iter().any(|n| n.contains("maj9")) && names.iter().any(|n| n.contains("13")));
		// Dm9 is followed by a G chord somewhere (ii to V).
		let p = progression();
		assert!(p.windows(2).any(|w| w[0].name == "Dm9" && w[1].name.starts_with('G')));
	}

	#[test]
	fn the_walk_moves_by_steps_and_the_swing_is_gentle() {
		let bass: Vec<u8> = arrangement()
			.into_iter()
			.filter(|n| n.voice == Voice::Bass)
			.map(|n| n.midi)
			.collect();
		let big = bass
			.windows(2)
			.filter(|w| (w[0] as i32 - w[1] as i32).abs() > 12)
			.count();
		assert!(big < bass.len() / 8, "{big} leaps of more than an octave");
		assert!((0.03..0.15).contains(&SWING));
		assert!((swung(0.5) - 0.5 - SWING).abs() < 1e-6 && swung(1.0) == 1.0 && swung(1.5) > 1.5);
	}

	#[test]
	fn rendering_fills_the_loop_and_stays_in_range() {
		let r = render(&arrangement());
		assert_eq!(r.len(), (loop_secs() * RATE as f32) as usize);
		assert!(r.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
		let peak = r.iter().fold(0.0f32, |m, s| m.max(s.abs()));
		assert!(peak > 0.5);
		// Never silent for a long stretch, and the ends meet (no click at the loop point).
		let win = RATE as usize;
		for w in r.chunks(win * 4) {
			assert!(w.iter().any(|s| s.abs() > 0.02));
		}
		assert!((r[0] - r[r.len() - 1]).abs() < 0.3);
		let dark = darken(&r);
		assert_eq!(dark.len(), r.len());
		assert!(dark.iter().all(|s| s.is_finite() && s.abs() <= 1.01));
		// Duller: less movement sample to sample.
		let rough = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / v.len() as f32;
		assert!(rough(&dark) < rough(&r));
	}

	fn listen(
		dist: f32,
		in_car: bool,
		doors: f32,
		in_lobby: bool
	) -> Listen {
		Listen {
			dist,
			dy: 0.0,
			in_car,
			doors,
			in_lobby,
			eerie: 0.0,
			t: 0.0
		}
	}

	#[test]
	fn it_fades_with_distance_and_walls_and_is_muffled_through_them() {
		let car = mix(listen(1.0, true, 0.0, false));
		let near = mix(listen(3.0, false, 1.0, true));
		let far = mix(listen(20.0, false, 1.0, true));
		let shut = mix(listen(3.0, false, 0.0, true));
		let away = mix(listen(35.0, false, 0.0, false));
		let total = |m: Mix| m.bright + m.dark;
		assert!(total(car) > total(near) && total(near) > total(far));
		assert!(total(near) > total(shut), "closed doors take the volume");
		assert!(shut.dark > shut.bright, "heard through a door it is muffled");
		assert!(near.bright > near.dark);
		assert!(total(away) < 0.02, "gone into the hum");
		assert!(total(car) <= 1.2);
	}

	#[test]
	fn the_eerie_ride_slows_and_darkens_it() {
		let mut l = listen(1.0, true, 0.0, false);
		let a = mix(l);
		l.eerie = 1.0;
		l.t = 1.3;
		let b = mix(l);
		assert!(a.speed > 0.99 && b.speed < 0.92 && b.speed >= 0.6);
		assert!(b.dark > a.dark);
		assert!(eerie(7.0, 8, 0.5) > eerie(0.0, 8, 0.5));
		assert!(eerie(3.0, 8, 0.5) > eerie(3.0, 8, 0.0));
		assert!(eerie(7.0, 8, 0.5) <= 1.0);
	}
}
