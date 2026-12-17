//! Making any `Appearance` safe: out-of-range numbers, NaN, bad style indices,
//! over-long names and an unclothed body are all repaired, never rejected.

use super::schema::*;

pub const NAME_MAX: usize = 16;

impl Appearance {
	/// Clamps and repairs everything in place. Idempotent.
	pub fn sanitize(&mut self) {
		self.version = VERSION;
		self.name = clean_name(&self.name);
		for p in Param::all() {
			let v = self.get(p);
			self.set(p, v);
		}
		for h in Appearance::hues() {
			let c = self.hue(h);
			self.set_hue(h, c);
		}
		for c in Appearance::choices() {
			let v = self.choice(c);
			self.set_choice(c, v);
		}
		self.accessories &= ACCESSORIES.iter().fold(0, |m, a| m | a.bit());
		// Always dressed: trousers, and a shirt or jacket.
		// (Trousers' style 0 is Jeans: a real garment, so nothing to repair there.)
		if self.style(Slot::Jacket) == 0 && self.style(Slot::Shirt) == 0 {
			self.set_choice(Choice::Style(Slot::Shirt), 1);
		}
	}

	pub fn sanitized(mut self) -> Self {
		self.sanitize();
		self
	}
}

/// Printable characters only, trimmed, at most `NAME_MAX`.
pub fn clean_name(s: &str) -> String {
	s.chars()
		.filter(|c| !c.is_control())
		.take(NAME_MAX)
		.collect::<String>()
		.trim()
		.to_string()
}

/// Parses RON text into a repaired appearance. Garbage gives an error, not a panic.
pub fn parse(text: &str) -> Result<Appearance, String> {
	if text.len() > 16 * 1024 {
		return Err("file too large".into());
	}
	ron::from_str::<Appearance>(text)
		.map(Appearance::sanitized)
		.map_err(|e| e.to_string())
}

pub fn to_text(a: &Appearance) -> String {
	let cfg = ron::ser::PrettyConfig::new().depth_limit(4);
	ron::ser::to_string_pretty(a, cfg).unwrap_or_default()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn repairs_nonsense() {
		let mut a = Appearance::default();
		a.body.height = f32::INFINITY;
		a.face.eye_size = -4.0;
		a.hair.style = 250;
		a.accessories = 0xFFFF;
		a.name = "x\u{7}yz".repeat(20);
		a.clothing[Slot::Jacket as usize].style = 0;
		a.clothing[Slot::Shirt as usize].style = 0;
		a.skin.tone = [9.0, f32::NAN, -1.0];
		a.sanitize();
		assert_eq!(a.body.height, 1.0);
		assert_eq!(a.face.eye_size, 0.6);
		assert_eq!(a.hair.style as usize, HAIR_STYLES.len() - 1);
		assert_eq!(a.accessories.count_ones() as usize, ACCESSORIES.len());
		assert!(a.name.chars().count() <= NAME_MAX && !a.name.contains('\u{7}'));
		assert!(a.style(Slot::Shirt) > 0, "never unclothed on top");
		assert_eq!(a.skin.tone, [1.0, 0.5, 0.0]);
		let again = a.clone().sanitized();
		assert_eq!(a, again);
	}

	#[test]
	fn text_round_trip() {
		let mut a = Appearance::default();
		a.name = "Ada".into();
		a.set(Param::NoseSize, 4.5);
		a.set_hue(Hue::Hair, [0.9, 0.1, 0.2]);
		let back = parse(&to_text(&a)).unwrap();
		assert_eq!(back.name, "Ada");
		assert_eq!(back.get(Param::NoseSize), 4.5);
		assert_eq!(back.hue(Hue::Hair), [0.9, 0.1, 0.2]);
	}

	#[test]
	fn partial_and_garbage_files_do_not_panic() {
		let a = parse("(name: \"Bo\", body: (height: 99.0))").unwrap();
		assert_eq!(a.name, "Bo");
		assert_eq!(a.body.height, 1.15);
		assert_eq!(a.body.legs, 1.0);
		for junk in [
			"",
			"(((",
			"\u{0}\u{1}",
			"(clothing: [])",
			"(hair: (style: -1))",
			"[1,2,3]"
		] {
			let _ = parse(junk);
		}
		assert!(parse(&"a".repeat(100_000)).is_err());
	}
}
