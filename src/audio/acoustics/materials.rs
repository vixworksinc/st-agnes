//! Acoustic materials: a two-band (low / high frequency) table of per-bounce
//! absorption, scattering and transmission, the way the vaudio design describes it
//! (energy lost per bounce in each band, metres of material that cost 30 dB, and a
//! flat loss for paper-thin surfaces), plus a geometric guess at what a collider is
//! made of, air absorption, and per-room tags (`hall`, `stairwell`, ...).
//!
//! Everything here is plain data and maths, no Bevy.

use bevy::math::Vec3;

/// Two bands: 0 is "low" (about 250 Hz and under), 1 is "high" (about 4 kHz).
pub const LF: usize = 0;
pub const HF: usize = 1;
pub const BANDS: usize = 2;
/// The centre of the high band, Hz: filter cut-offs are fitted at this frequency.
pub const HF_REF_HZ: f32 = 4000.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
	Concrete,
	PolishedConcrete,
	Brick,
	Tile,
	Wood,
	Glass,
	Metal,
	/// Carpet, curtains, acoustic ceiling tiles.
	Cloth,
	Drywall,
	Water,
	Dirt
}

/// What a surface does to sound.
#[derive(Clone, Copy, Debug)]
pub struct Props {
	/// Fraction of energy lost per bounce, per band.
	pub absorb:    [f32; BANDS],
	/// 0 mirror .. 1 fully random bounce direction.
	pub scatter:   f32,
	/// Metres of material that take 30 dB (0.1 % of the energy) off, per band.
	pub trans_m:   [f32; BANDS],
	/// Fraction of energy lost crossing a paper-thin surface, per band.
	pub flat_loss: [f32; BANDS]
}

/// Anything thinner than this is treated as a thin sheet (flat loss, no thickness law).
pub const THIN: f32 = 0.03;

const fn p(
	al: f32,
	ah: f32,
	sc: f32,
	tl: f32,
	th: f32
) -> Props {
	Props {
		absorb:    [al, ah],
		scatter:   sc,
		trans_m:   [tl, th],
		flat_loss: [0.1, 0.25]
	}
}

impl Material {
	pub const ALL: [Material; 11] = [
		Material::Concrete,
		Material::PolishedConcrete,
		Material::Brick,
		Material::Tile,
		Material::Wood,
		Material::Glass,
		Material::Metal,
		Material::Cloth,
		Material::Drywall,
		Material::Water,
		Material::Dirt
	];

	pub const fn props(self) -> Props {
		match self {
			Material::Concrete => p(0.31, 0.55, 0.40, 0.6, 0.3),
			Material::PolishedConcrete => p(0.06, 0.12, 0.10, 0.6, 0.3),
			Material::Brick => p(0.31, 0.52, 0.40, 0.5, 0.3),
			Material::Tile => p(0.06, 0.12, 0.03, 0.5, 0.2),
			Material::Wood => p(0.12, 0.30, 0.10, 0.4, 0.2),
			Material::Glass => p(0.08, 0.12, 0.05, 0.2, 0.05),
			Material::Metal => p(0.05, 0.02, 0.01, 0.1, 0.05),
			Material::Cloth => p(0.72, 0.91, 0.70, 3.0, 0.5),
			Material::Drywall => p(0.04, 0.08, 0.05, 0.4, 0.2),
			Material::Water => p(0.06, 0.12, 0.10, 0.5, 0.2),
			Material::Dirt => p(0.48, 0.88, 0.50, 1.5, 0.4)
		}
	}

	/// Energy kept per band after sound crosses `thickness` metres of this material.
	pub fn transmit(
		self,
		thickness: f32
	) -> [f32; BANDS] {
		let pr = self.props();
		if thickness < THIN {
			return [1.0 - pr.flat_loss[LF], 1.0 - pr.flat_loss[HF]];
		}
		let k = |m: f32| 10f32.powf(-(30.0 / m.max(0.01)) * thickness / 10.0);
		[k(pr.trans_m[LF]), k(pr.trans_m[HF])]
	}
}

/// A guess at what a collider box is from its shape alone (the map keeps no material
/// on colliders): big flat slabs are floors and ceilings, small boxes are furniture,
/// narrow door-sized boxes are doors, and walls go by thickness.
pub fn classify(
	min: Vec3,
	max: Vec3
) -> Material {
	let s = max - min;
	let thick = s.x.min(s.z);
	let wide = s.x.max(s.z);
	if s.y <= 0.7 && wide >= 1.5 {
		return Material::PolishedConcrete;
	}
	if wide < 1.6 && s.y <= 1.6 {
		return Material::Wood;
	}
	if (1.7..=2.5).contains(&s.y) && wide <= 1.3 && thick <= 0.1 {
		return Material::Wood;
	}
	if thick <= 0.05 {
		Material::Glass
	} else if thick <= 0.14 {
		Material::Drywall
	} else if thick <= 0.3 {
		Material::Concrete
	} else {
		Material::Brick
	}
}

/// Air absorption: energy kept per band over `dist` metres. The low band is taken as
/// lossless; the high band loses about 0.03 dB/m in room air and more when it is dry
/// or hot (a coarse fit of the standard atmospheric curves, enough to dull a distant
/// sound).
pub fn air_energy(
	dist: f32,
	humidity: f32,
	celsius: f32
) -> [f32; BANDS] {
	let dry = 1.0 + (0.5 - humidity.clamp(0.0, 1.0)).max(0.0) * 1.2;
	let warm = 1.0 + (celsius - 20.0) * 0.01;
	let db = 0.03 * dry * warm.max(0.5) * dist.max(0.0);
	[1.0, 10f32.powf(-db / 10.0)]
}

/// Default air: dry-ish and warm, like the game's abandoned building.
pub fn air_default(dist: f32) -> [f32; BANDS] {
	air_energy(dist, 0.3, 18.0)
}

/// A room's character, set by what the room is called. It leans the traced reverb
/// (big stone spaces ring and echo, offices stay dry) where a handful of rays can't
/// see the whole space.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RoomTag {
	#[default]
	None,
	Hall,
	Stairwell,
	Garage,
	Shaft,
	Basement,
	Tunnel,
	Pool,
	Backrooms,
	Dry
}

impl RoomTag {
	pub fn from_name(name: &str) -> RoomTag {
		let n = name.to_ascii_lowercase();
		let has = |w: &[&str]| w.iter().any(|k| n.contains(k));
		if has(&["stair"]) {
			RoomTag::Stairwell
		} else if has(&["garage", "car park", "carpark"]) {
			RoomTag::Garage
		} else if has(&["lift", "elevator", "shaft"]) {
			RoomTag::Shaft
		} else if has(&["basement"]) {
			RoomTag::Basement
		} else if has(&["tunnel"]) {
			RoomTag::Tunnel
		} else if has(&["pool", "flooded"]) {
			RoomTag::Pool
		} else if has(&["backroom"]) {
			RoomTag::Backrooms
		} else if has(&["hall", "atrium", "lobby"]) {
			RoomTag::Hall
		} else if has(&["office", "closet", "storage", "security", "bedroom", "ward"]) {
			RoomTag::Dry
		} else {
			RoomTag::None
		}
	}

	/// `(decay multiplier, minimum decay seconds, maximum decay seconds, echo?)`.
	pub fn bias(self) -> (f32, f32, f32, bool) {
		match self {
			RoomTag::None => (1.0, 0.0, 99.0, false),
			RoomTag::Hall => (1.3, 1.2, 99.0, true),
			RoomTag::Stairwell => (1.6, 1.8, 99.0, true),
			RoomTag::Garage => (1.4, 1.6, 99.0, true),
			RoomTag::Shaft => (1.5, 1.8, 99.0, true),
			RoomTag::Basement => (1.3, 1.2, 99.0, false),
			RoomTag::Tunnel => (1.5, 1.8, 99.0, true),
			RoomTag::Pool => (1.4, 1.5, 99.0, true),
			RoomTag::Backrooms => (1.2, 1.0, 99.0, false),
			RoomTag::Dry => (0.7, 0.0, 0.5, false)
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn thick_concrete_costs_more_than_a_door() {
		let wall = Material::Concrete.transmit(0.25);
		let door = Material::Wood.transmit(0.05);
		assert!(wall[LF] < door[LF] && wall[HF] < door[HF]);
		for m in Material::ALL {
			let t = m.transmit(0.2);
			assert!(t.iter().all(|e| (0.0..=1.0).contains(e)));
			assert!(t[HF] <= t[LF] + 1e-6, "{m:?}: highs must die first");
		}
	}

	#[test]
	fn classify_is_sane() {
		let v = Vec3::new;
		assert_eq!(classify(v(0., 0., 0.), v(10., 0.3, 10.)), Material::PolishedConcrete);
		assert_eq!(classify(v(0., 0., 0.), v(5., 3., 0.25)), Material::Concrete);
		assert_eq!(classify(v(0., 0., 0.), v(5., 3., 0.1)), Material::Drywall);
		assert_eq!(classify(v(0., 0., 0.), v(0.9, 2.1, 0.05)), Material::Wood);
	}

	#[test]
	fn air_dulls_highs_only() {
		let a = air_default(30.0);
		assert_eq!(a[LF], 1.0);
		assert!(a[HF] < 1.0 && a[HF] > 0.0);
		assert!(air_energy(30.0, 0.0, 18.0)[HF] < air_energy(30.0, 1.0, 18.0)[HF]);
	}

	#[test]
	fn tags_from_names() {
		assert_eq!(RoomTag::from_name("Stairwell (floor 3)"), RoomTag::Stairwell);
		assert_eq!(RoomTag::from_name("Security office"), RoomTag::Dry);
		assert_eq!(RoomTag::from_name("Main hall"), RoomTag::Hall);
		assert_eq!(RoomTag::from_name("Flooded back room"), RoomTag::Pool);
	}
}
