//! The compact network encoding of an `Appearance`: a version byte, the name, one
//! byte per slider (quantised over its range), one per choice, one per colour
//! channel. New fields are only ever appended, so an old reader ignores the tail
//! and a new reader defaults what an old sender left out. Bounded to `MAX_BYTES`.

use super::{schema::*, validate::clean_name};

pub const WIRE_VERSION: u8 = 1;
pub const MAX_BYTES: usize = 200;

fn quant(
	v: f32,
	r: Range
) -> u8 {
	(((v - r.min) / (r.max - r.min)).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn dequant(
	b: u8,
	r: Range
) -> f32 {
	r.min + b as f32 / 255.0 * (r.max - r.min)
}

pub fn encode(a: &Appearance) -> Vec<u8> {
	let mut b = vec![WIRE_VERSION];
	let name = clean_name(&a.name);
	let name = name.as_bytes();
	b.push(name.len().min(16) as u8);
	b.extend_from_slice(&name[..name.len().min(16)]);
	for p in Param::all() {
		b.push(quant(a.get(p), p.info()));
	}
	for c in Appearance::choices() {
		b.push(a.choice(c));
	}
	for h in Appearance::hues() {
		for v in a.hue(h) {
			b.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
		}
	}
	b.truncate(MAX_BYTES);
	b
}

/// None for an unknown version or a body too short to hold the name; otherwise
/// whatever was present, repaired.
pub fn decode(b: &[u8]) -> Option<Appearance> {
	if b.len() > MAX_BYTES * 2 || *b.first()? != WIRE_VERSION {
		return None;
	}
	let n = *b.get(1)? as usize;
	let name = String::from_utf8_lossy(b.get(2..2 + n.min(16))?).to_string();
	let mut a = Appearance {
		name,
		..Appearance::default()
	};
	let mut at = 2 + n.min(16);
	let mut next = || {
		let v = b.get(at).copied();
		at += 1;
		v
	};
	for p in Param::all() {
		if let Some(x) = next() {
			a.set(p, dequant(x, p.info()));
		}
	}
	for c in Appearance::choices() {
		if let Some(x) = next() {
			a.set_choice(c, x);
		}
	}
	for h in Appearance::hues() {
		let mut c = a.hue(h);
		for ch in c.iter_mut() {
			if let Some(x) = next() {
				*ch = x as f32 / 255.0;
			}
		}
		a.set_hue(h, c);
	}
	Some(a.sanitized())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::customize::presets::random;

	#[test]
	fn round_trips_within_quantisation() {
		for s in 0..50 {
			let a = random(s);
			let bytes = encode(&a);
			assert!(bytes.len() <= MAX_BYTES, "{}", bytes.len());
			let d = decode(&bytes).unwrap();
			for p in Param::all() {
				let r = p.info();
				assert!((a.get(p) - d.get(p)).abs() <= (r.max - r.min) / 255.0 + 1e-4, "{p:?}");
			}
			for c in Appearance::choices() {
				assert_eq!(a.choice(c), d.choice(c));
			}
			for h in Appearance::hues() {
				for i in 0..3 {
					assert!((a.hue(h)[i] - d.hue(h)[i]).abs() < 0.005);
				}
			}
		}
	}

	#[test]
	fn tolerates_truncated_foreign_and_junk() {
		let bytes = encode(&random(3));
		// Truncated: still a valid look, the rest default.
		assert!(decode(&bytes[..20]).is_some());
		// A newer sender appended fields: ignored.
		let mut longer = bytes.clone();
		longer.extend_from_slice(&[7; 40]);
		assert_eq!(decode(&longer).unwrap(), decode(&bytes).unwrap());
		// Unknown version, empty, oversized, random bytes: none or sane, never a panic.
		let mut other = bytes.clone();
		other[0] = 99;
		assert!(decode(&other).is_none());
		assert!(decode(&[]).is_none());
		assert!(decode(&[1; 1000]).is_none());
		let mut g = crate::customize::presets::Rng::new(1);
		for _ in 0..200 {
			let junk: Vec<u8> = (0..(g.below(150))).map(|_| g.next() as u8).collect();
			let mut j = junk;
			if !j.is_empty() {
				j[0] = 1;
			}
			if let Some(a) = decode(&j) {
				assert_eq!(a, a.clone().sanitized());
			}
		}
	}
}
