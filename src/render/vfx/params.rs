//! Pure logic for the world-space effects: quality tiers, spawn counts by area,
//! seeded flicker sequences, battery and beam curves. No Bevy types, so it all
//! unit-tests without a window.

use crate::textures::Rng;

/// How much of the world-space effects to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Quality {
	Off,
	Low,
	#[default]
	High
}

impl Quality {
	/// `VFX=off|low|high` overrides the default (for the `--fps` probe).
	pub fn from_env() -> Self {
		match std::env::var("VFX").ok().as_deref() {
			Some("off") => Self::Off,
			Some("low") => Self::Low,
			Some("high") => Self::High,
			_ => Self::default()
		}
	}

	/// Pool size multiplier.
	pub fn scale(self) -> f32 {
		match self {
			Self::Off => 0.0,
			Self::Low => 0.4,
			Self::High => 1.0
		}
	}

	/// Whether the flashlight casts a volumetric shaft.
	pub fn beam_shaft(self) -> bool {
		self >= Self::High
	}

	/// The low fog banks in the hall are off at every quality: Bevy does not blend
	/// overlapping fog volumes, so each bank cut a hard dark box out of the building's
	/// fog wherever the flashlight lit it.
	pub fn fog_banks(self) -> bool {
		let _ = self;
		false
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	Fleck,
	Rain,
	Firefly,
	Breath
}

impl Kind {
	/// Entities pooled for this kind (the upper bound on what is ever alive).
	pub fn pool(
		self,
		q: Quality
	) -> usize {
		let full = match self {
			Self::Fleck => 160.0,
			Self::Rain => 240.0,
			Self::Firefly => 40.0,
			Self::Breath => 8.0
		};
		(full * q.scale()).round() as usize
	}

	/// Live particles per square metre of floor.
	pub fn per_m2(self) -> f32 {
		match self {
			Self::Fleck => 0.8,
			Self::Rain => 0.9,
			Self::Firefly => 0.12,
			Self::Breath => 0.0
		}
	}
}

/// How many of a pool are live over `area` m2 at `per_m2`, never above the pool.
pub fn density_count(
	area: f32,
	per_m2: f32,
	pool: usize
) -> usize {
	((area.max(0.0) * per_m2).round() as usize).min(pool)
}

/// Seconds between breath puffs: faster when you are running.
pub fn breath_interval(sprint: f32) -> f32 {
	3.8 - 2.0 * sprint.clamp(0.0, 1.0)
}

/// A puff's size over its life `u` in 0..1: swells fast, thins out.
pub fn breath_size(u: f32) -> f32 {
	let u = u.clamp(0.0, 1.0);
	0.03 + 0.11 * u.sqrt() * (1.0 - u * u)
}

/// Fleck fall speed in m/s from a 0..1 roll: bigger bits fall faster.
pub fn fleck_speed(roll: f32) -> f32 {
	0.35 + 0.7 * roll.clamp(0.0, 1.0).powi(2)
}

/// Charge in 0..1 -> how bright the beam is (1 = full) and how unstable (0..1).
/// Above a quarter charge the beam is steady; below, it sags and starts to stutter.
pub fn battery_look(charge: f32) -> (f32, f32) {
	let c = charge.clamp(0.0, 1.0);
	let stress = ((0.25 - c) / 0.25).clamp(0.0, 1.0);
	let level = 0.45 + 0.55 * (c / 0.25).min(1.0).sqrt();
	(level, stress)
}

/// Share of the beam's lumens given to the volumetric shaft. In-scatter goes as 1/d^2 from the
/// lens, so at full power the haze right in front of the torch tonemaps to a flat white disc
/// wherever there is any fog (the walls need the full power, the haze needs about this much).
pub const SHAFT_FRACTION: f32 = 0.003;

/// Lumens for the shaft's twin light given the beam's.
pub fn shaft_intensity(beam: f32) -> f32 {
	beam.max(0.0)
		* std::env::var("SHAFTF")
			.ok()
			.and_then(|v| v.parse::<f32>().ok())
			.unwrap_or(SHAFT_FRACTION)
}

/// Inner (full-strength) cone half-angle for a soft hotspot: the beam falls off
/// smoothly from the middle over most of the cone instead of a hard disc.
pub fn hotspot_inner(
	outer: f32,
	softness: f32
) -> f32 {
	outer * (1.0 - softness.clamp(0.0, 1.0)).clamp(0.05, 0.95)
}

/// Beam strength at `angle` off axis (the same smoothstep a spotlight uses).
#[cfg(test)]
pub fn beam_falloff(
	angle: f32,
	inner: f32,
	outer: f32
) -> f32 {
	if outer <= inner {
		return (angle <= outer) as u8 as f32;
	}
	let t = ((outer - angle) / (outer - inner)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

/// Seeded sequence of (brightness 0..1, seconds) steps for a failing light.
/// `stress` 0 holds a steady glow; 1 snaps in and out in tens of milliseconds.
pub struct FlickerSeq {
	rng: Rng
}

impl FlickerSeq {
	pub fn new(seed: u64) -> Self {
		Self { rng: Rng::new(seed) }
	}

	pub fn next_step(
		&mut self,
		stress: f32
	) -> (f32, f32) {
		let s = stress.clamp(0.0, 1.0);
		if s <= 0.0 {
			return (1.0, self.rng.range(1.0, 3.0));
		}
		if self.rng.chance(0.25 + 0.5 * s) {
			// Dropout: nearly dark for a few hundredths of a second.
			(self.rng.range(0.0, 0.25), self.rng.range(0.02, 0.09))
		} else {
			(self.rng.range(0.7, 1.0), self.rng.range(0.05, 0.6) * (1.0 - 0.6 * s))
		}
	}
}

/// A strip light's brightness `level` (0..1) from the hazards system: did it just
/// come on (a "strike") since `prev`?
pub fn strike(
	prev: f32,
	now: f32
) -> bool {
	prev < 0.05 && now > 0.3
}

/// The fog glow near a tube: its level, fading out with distance.
pub fn tube_glow(
	level: f32,
	dist: f32
) -> f32 {
	level.clamp(0.0, 1.0) / (1.0 + (dist / 2.5).powi(2))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn shaft_is_a_small_fraction_of_the_beam() {
		assert_eq!(shaft_intensity(0.0), 0.0);
		assert_eq!(shaft_intensity(-5.0), 0.0);
		let b = 320_000.0;
		assert!(shaft_intensity(b) < b * 0.05 && shaft_intensity(b) > 0.0);
		assert!(shaft_intensity(2.0 * b) > shaft_intensity(b));
	}

	#[test]
	fn off_spawns_nothing() {
		for k in [Kind::Fleck, Kind::Rain, Kind::Firefly, Kind::Breath] {
			assert_eq!(k.pool(Quality::Off), 0);
			assert!(k.pool(Quality::Low) <= k.pool(Quality::High));
		}
	}

	#[test]
	fn density_scales_with_area_and_caps() {
		assert_eq!(density_count(10.0, 0.8, 160), 8);
		assert_eq!(density_count(1000.0, 0.8, 160), 160);
		assert_eq!(density_count(-5.0, 0.8, 160), 0);
	}

	#[test]
	fn battery_is_steady_then_sags() {
		assert_eq!(battery_look(1.0), (1.0, 0.0));
		assert_eq!(battery_look(0.25).1, 0.0);
		let (l, s) = battery_look(0.0);
		assert!((l - 0.45).abs() < 1e-5 && (s - 1.0).abs() < 1e-5);
		assert!(battery_look(0.1).0 < battery_look(0.2).0);
	}

	#[test]
	fn falloff_is_monotone_and_bounded() {
		let (i, o) = (0.1, 0.5);
		assert_eq!(beam_falloff(0.0, i, o), 1.0);
		assert_eq!(beam_falloff(0.6, i, o), 0.0);
		let mut last = 1.0;
		for n in 0..=50 {
			let f = beam_falloff(n as f32 * 0.01, i, o);
			assert!(f <= last + 1e-6 && (0.0..=1.0).contains(&f));
			last = f;
		}
		assert!(hotspot_inner(0.5, 0.8) < hotspot_inner(0.5, 0.2));
	}

	#[test]
	fn flicker_is_seeded_and_bounded() {
		let run = |seed| {
			let mut f = FlickerSeq::new(seed);
			(0..64).map(|_| f.next_step(0.8)).collect::<Vec<_>>()
		};
		assert_eq!(run(7), run(7));
		assert_ne!(run(7), run(8));
		for (b, d) in run(7) {
			assert!((0.0..=1.0).contains(&b) && (0.02..=0.6).contains(&d));
		}
		let mut calm = FlickerSeq::new(1);
		assert_eq!(calm.next_step(0.0).0, 1.0);
	}

	#[test]
	fn stress_means_more_dropouts() {
		let dark = |s: f32| {
			let mut f = FlickerSeq::new(42);
			(0..400).filter(|_| f.next_step(s).0 < 0.3).count()
		};
		assert!(dark(1.0) > dark(0.2));
	}

	#[test]
	fn breath_and_strike_and_glow() {
		assert!(breath_interval(1.0) < breath_interval(0.0));
		assert!(breath_size(0.5) > breath_size(0.0) && breath_size(1.0) < breath_size(0.5));
		assert!(strike(0.0, 1.0) && !strike(0.8, 1.0));
		assert!(tube_glow(1.0, 1.0) > tube_glow(1.0, 10.0));
		assert!(fleck_speed(1.0) > fleck_speed(0.0));
	}
}
