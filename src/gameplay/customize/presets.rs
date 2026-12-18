//! Ready-made looks and the randomiser.

use super::schema::*;

pub const PRESETS: &[&str] = &[
	"Default",
	"Urban Explorer",
	"Hazmat",
	"Night Security",
	"Hiker",
	"Medic",
	"Punk",
	"Big Nose",
	"Black Tee"
];

pub fn preset(index: usize) -> Appearance {
	let name = PRESETS[index.min(PRESETS.len() - 1)];
	let mut a = Appearance::default();
	let wear = |a: &mut Appearance, s: Slot, style: u8, p: Rgb, q: Rgb, w: f32| {
		let c = &mut a.clothing[s as usize];
		c.style = style;
		c.primary = p;
		c.secondary = q;
		c.wear = w;
	};
	match name {
		"Urban Explorer" => {
			wear(&mut a, Slot::Jacket, 6, [0.25, 0.27, 0.2], [0.1, 0.1, 0.1], 0.5);
			wear(&mut a, Slot::Trousers, 2, [0.2, 0.2, 0.17], [0.1, 0.1, 0.1], 0.5);
			wear(&mut a, Slot::Shoes, 3, [0.25, 0.17, 0.1], [0.1, 0.1, 0.1], 0.6);
			wear(&mut a, Slot::Backpack, 2, [0.2, 0.22, 0.16], [0.1, 0.1, 0.1], 0.4);
			wear(&mut a, Slot::Headlamp, 1, [0.1, 0.1, 0.1], [0.9, 0.9, 0.7], 0.2);
			wear(&mut a, Slot::Bandana, 1, [0.55, 0.15, 0.12], [0.2, 0.05, 0.05], 0.3);
			a.skin.dirt = 0.35;
			a.accessories = Accessory::Watch.bit();
			a.gear.patch = 3;
		}
		"Hazmat" => {
			wear(&mut a, Slot::Jacket, 5, [0.9, 0.8, 0.15], [0.3, 0.3, 0.3], 0.3);
			wear(&mut a, Slot::Trousers, 6, [0.9, 0.8, 0.15], [0.3, 0.3, 0.3], 0.3);
			wear(&mut a, Slot::Shoes, 4, [0.1, 0.1, 0.1], [0.1, 0.1, 0.1], 0.3);
			wear(&mut a, Slot::Gloves, 4, [0.1, 0.35, 0.5], [0.1, 0.1, 0.1], 0.2);
			wear(&mut a, Slot::Mask, 3, [0.15, 0.15, 0.15], [0.5, 0.6, 0.5], 0.2);
			wear(&mut a, Slot::Hat, 3, [0.9, 0.8, 0.15], [0.3, 0.3, 0.3], 0.3);
			a.gear.torch_body = 2;
		}
		"Night Security" => {
			wear(&mut a, Slot::Jacket, 1, [0.06, 0.07, 0.09], [0.3, 0.3, 0.3], 0.2);
			wear(&mut a, Slot::Shirt, 2, [0.5, 0.52, 0.55], [0.2, 0.2, 0.2], 0.1);
			wear(&mut a, Slot::Trousers, 5, [0.05, 0.05, 0.06], [0.1, 0.1, 0.1], 0.1);
			wear(&mut a, Slot::Shoes, 2, [0.03, 0.03, 0.03], [0.1, 0.1, 0.1], 0.2);
			wear(&mut a, Slot::Hat, 2, [0.06, 0.07, 0.09], [0.3, 0.3, 0.3], 0.1);
			a.body.build = 1.15;
			a.hair.facial = 2;
			a.gear.torch_body = 4;
		}
		"Hiker" => {
			wear(&mut a, Slot::Jacket, 3, [0.55, 0.25, 0.1], [0.2, 0.2, 0.2], 0.3);
			wear(&mut a, Slot::Trousers, 2, [0.35, 0.3, 0.2], [0.2, 0.2, 0.2], 0.3);
			wear(&mut a, Slot::Shoes, 2, [0.3, 0.2, 0.12], [0.2, 0.2, 0.2], 0.4);
			wear(&mut a, Slot::Backpack, 2, [0.1, 0.3, 0.4], [0.1, 0.1, 0.1], 0.3);
			wear(&mut a, Slot::Hat, 5, [0.45, 0.4, 0.3], [0.2, 0.2, 0.2], 0.3);
			a.hair.facial = 4;
			a.accessories = Accessory::Watch.bit() | Accessory::Wristband.bit();
		}
		"Medic" => {
			wear(&mut a, Slot::Jacket, 0, [0.2, 0.2, 0.2], [0.1, 0.1, 0.1], 0.0);
			wear(&mut a, Slot::Shirt, 6, [0.2, 0.55, 0.55], [0.1, 0.3, 0.3], 0.2);
			wear(&mut a, Slot::Trousers, 1, [0.2, 0.55, 0.55], [0.1, 0.3, 0.3], 0.2);
			wear(&mut a, Slot::Shoes, 1, [0.9, 0.9, 0.9], [0.5, 0.5, 0.5], 0.3);
			wear(&mut a, Slot::Gloves, 4, [0.8, 0.8, 0.9], [0.5, 0.5, 0.5], 0.1);
			wear(&mut a, Slot::Mask, 1, [0.8, 0.9, 0.95], [0.5, 0.5, 0.5], 0.1);
			a.accessories = Accessory::Lanyard.bit();
			a.hair.style = 6;
		}
		"Punk" => {
			wear(&mut a, Slot::Jacket, 6, [0.04, 0.04, 0.04], [0.7, 0.7, 0.7], 0.6);
			wear(&mut a, Slot::Shirt, 1, [0.6, 0.1, 0.1], [0.3, 0.1, 0.1], 0.6);
			wear(&mut a, Slot::Trousers, 0, [0.05, 0.05, 0.1], [0.1, 0.1, 0.1], 0.7);
			wear(&mut a, Slot::Shoes, 2, [0.03, 0.03, 0.03], [0.6, 0.6, 0.6], 0.5);
			wear(&mut a, Slot::Gloves, 3, [0.04, 0.04, 0.04], [0.6, 0.6, 0.6], 0.5);
			a.hair.style = 8;
			a.hair.color = [0.8, 0.1, 0.5];
			a.accessories = Accessory::Earring.bit() | Accessory::Necklace.bit();
			a.gear.patch = 1;
		}
		"Big Nose" => {
			a.face.nose_size = 4.0;
			a.face.nose_width = 1.3;
			a.hair.style = 4;
		}
		"Black Tee" => {
			wear(&mut a, Slot::Jacket, 0, [0.2, 0.2, 0.2], [0.1, 0.1, 0.1], 0.0);
			wear(&mut a, Slot::Shirt, 1, [0.015, 0.015, 0.017], [0.02, 0.02, 0.02], 0.05);
			wear(&mut a, Slot::Trousers, 0, [0.1, 0.16, 0.28], [0.3, 0.24, 0.14], 0.2);
			wear(&mut a, Slot::Shoes, 1, [0.85, 0.85, 0.83], [0.2, 0.2, 0.2], 0.15);
		}
		_ => {}
	}
	a.name = String::new();
	a.sanitized()
}

/// A small deterministic generator (xorshift), so a seed always gives the same look.
pub struct Rng(u64);

impl Rng {
	pub fn new(seed: u64) -> Self {
		Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
	}

	pub fn next(&mut self) -> u64 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		self.0
	}

	/// 0..1.
	pub fn unit(&mut self) -> f32 {
		(self.next() >> 40) as f32 / (1u64 << 24) as f32
	}

	pub fn below(
		&mut self,
		n: usize
	) -> usize {
		(self.next() % n.max(1) as u64) as usize
	}
}

/// A random but plausible person: most sliders stay near normal, the nose and the
/// colours roam more freely.
pub fn random(seed: u64) -> Appearance {
	let mut g = Rng::new(seed);
	let mut a = Appearance::default();
	for p in Param::all() {
		let i = p.info();
		let v = match p {
			Param::Voice | Param::Scars | Param::Dirt | Param::Blood | Param::Wear(_) => {
				i.min + g.unit() * (i.max - i.min) * 0.6
			}
			Param::NoseSize => 0.7 + g.unit() * 1.1,
			_ => {
				// Mostly central: average of two draws.
				let t = (g.unit() + g.unit()) * 0.5;
				i.min + t * (i.max - i.min)
			}
		};
		a.set(p, v);
	}
	a.skin.tone = SKIN_TONES[g.below(SKIN_TONES.len())];
	for h in Appearance::hues() {
		let c = match h {
			Hue::Skin | Hue::Beam => continue,
			Hue::Eyes => [[0.25, 0.17, 0.1], [0.2, 0.3, 0.45], [0.2, 0.4, 0.25], [0.35, 0.3, 0.2]][g.below(4)],
			Hue::Hair => [
				[0.08, 0.06, 0.05],
				[0.3, 0.2, 0.1],
				[0.65, 0.5, 0.25],
				[0.6, 0.6, 0.6],
				[0.5, 0.15, 0.1]
			][g.below(5)],
			_ => [g.unit() * 0.8, g.unit() * 0.8, g.unit() * 0.8]
		};
		a.set_hue(h, c);
	}
	for c in Appearance::choices() {
		let n = c.options().len();
		let v = match c {
			Choice::Toggle(_) => (g.unit() < 0.2) as usize,
			Choice::Style(s)
				if matches!(
					s,
					Slot::Mask
						| Slot::Backpack
						| Slot::Glasses
						| Slot::Bandana
						| Slot::Headlamp
						| Slot::Gloves
						| Slot::Hat
				) =>
			{
				if g.unit() < 0.5 {
					0
				} else {
					g.below(n)
				}
			}
			_ => g.below(n)
		};
		a.set_choice(c, v as u8);
	}
	a.sanitized()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn presets_are_valid_and_distinct() {
		for i in 0..PRESETS.len() {
			let a = preset(i);
			assert_eq!(a, a.clone().sanitized(), "{}", PRESETS[i]);
		}
		assert_ne!(preset(1), preset(2));
		assert_eq!(preset(0), Appearance::default().sanitized());
		assert_eq!(preset(999), preset(PRESETS.len() - 1));
	}

	#[test]
	fn random_is_deterministic_valid_and_varied() {
		assert_eq!(random(7), random(7));
		assert_ne!(random(7), random(8));
		for s in 0..200 {
			let a = random(s);
			assert_eq!(a, a.clone().sanitized(), "seed {s}");
		}
	}
}
