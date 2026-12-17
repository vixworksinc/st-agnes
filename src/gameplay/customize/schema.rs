//! The data model of a character: proportions, face, hair, skin, clothing slots,
//! accessories, voice and gear. Plain data and serde; no ECS. Every number has a
//! range (see `Param::info`) so UI, validation and the wire format share one table.

use serde::{Deserialize, Serialize};

pub type Rgb = [f32; 3];

/// Bumped when a field's meaning changes (new fields default and need no bump).
pub const VERSION: u32 = 1;

// ---- clothing slots -------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot {
	Jacket,
	Shirt,
	Trousers,
	Shoes,
	Gloves,
	Hat,
	Mask,
	Backpack,
	Glasses,
	Bandana,
	Headlamp
}

pub const SLOTS: [Slot; 11] = [
	Slot::Jacket,
	Slot::Shirt,
	Slot::Trousers,
	Slot::Shoes,
	Slot::Gloves,
	Slot::Hat,
	Slot::Mask,
	Slot::Backpack,
	Slot::Glasses,
	Slot::Bandana,
	Slot::Headlamp
];

impl Slot {
	pub fn label(self) -> &'static str {
		match self {
			Slot::Jacket => "Jacket",
			Slot::Shirt => "Shirt",
			Slot::Trousers => "Trousers",
			Slot::Shoes => "Shoes",
			Slot::Gloves => "Gloves",
			Slot::Hat => "Headwear",
			Slot::Mask => "Mask",
			Slot::Backpack => "Backpack",
			Slot::Glasses => "Glasses",
			Slot::Bandana => "Bandana",
			Slot::Headlamp => "Headlamp"
		}
	}

	/// Style names; index 0 is "None" except for required slots.
	pub fn styles(self) -> &'static [&'static str] {
		match self {
			Slot::Jacket => &[
				"None",
				"Zip Jacket",
				"Hoodie",
				"Parka",
				"Work Coat",
				"Hazmat Suit",
				"Bomber",
				"Poncho"
			],
			Slot::Shirt => &[
				"None",
				"T-Shirt",
				"Long Sleeve",
				"Flannel",
				"Tank Top",
				"Turtleneck",
				"Scrubs"
			],
			Slot::Trousers => &["Jeans", "Joggers", "Cargo", "Shorts", "Overalls", "Slacks", "Hazmat"],
			Slot::Shoes => &[
				"None",
				"Trainers",
				"Boots",
				"Work Boots",
				"Wellies",
				"Loafers",
				"Hi-tops"
			],
			Slot::Gloves => &["None", "Work Gloves", "Leather", "Fingerless", "Rubber", "Mittens"],
			Slot::Hat => &["None", "Beanie", "Cap", "Hood Up", "Hard Hat", "Bucket Hat", "Flat Cap"],
			Slot::Mask => &["None", "Surgical", "Balaclava", "Gas Mask", "Respirator", "Dust Mask"],
			Slot::Backpack => &["None", "Daypack", "Rucksack", "Satchel", "Camera Bag", "Sling"],
			Slot::Glasses => &["None", "Round", "Square", "Aviator", "Goggles", "Sunglasses"],
			Slot::Bandana => &["None", "Neck Bandana", "Headband", "Scarf"],
			Slot::Headlamp => &["None", "Headlamp", "Miner Lamp", "Clip Light"]
		}
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
	pub style:     u8,
	pub primary:   Rgb,
	pub secondary: Rgb,
	/// 0 new .. 1 ruined: fades the colours, adds tears and stains.
	pub wear:      f32
}

impl Default for Piece {
	fn default() -> Self {
		Piece {
			style:     0,
			primary:   [0.2, 0.2, 0.22],
			secondary: [0.1, 0.1, 0.11],
			wear:      0.2
		}
	}
}

// ---- other choices --------------------------------------------------------------

pub const HAIR_STYLES: &[&str] = &[
	"Bald",
	"Buzz",
	"Short",
	"Side Part",
	"Messy",
	"Long",
	"Ponytail",
	"Bun",
	"Mohawk",
	"Curly"
];
pub const FACIAL_HAIR: &[&str] = &[
	"None",
	"Stubble",
	"Moustache",
	"Goatee",
	"Short Beard",
	"Full Beard",
	"Mutton Chops"
];
pub const TORCH_BODIES: &[&str] = &["Classic", "Slim", "Rubber", "Brass", "Heavy", "Pen"];
pub const PATCHES: &[&str] = &["None", "Skull", "Bolt", "Eye", "Moon", "Cross", "Smiley", "Tape"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Accessory {
	Earring,
	Necklace,
	Watch,
	Wristband,
	Ring,
	DogTags,
	Lanyard,
	Plaster
}

pub const ACCESSORIES: [Accessory; 8] = [
	Accessory::Earring,
	Accessory::Necklace,
	Accessory::Watch,
	Accessory::Wristband,
	Accessory::Ring,
	Accessory::DogTags,
	Accessory::Lanyard,
	Accessory::Plaster
];

impl Accessory {
	pub fn label(self) -> &'static str {
		match self {
			Accessory::Earring => "Earring",
			Accessory::Necklace => "Necklace",
			Accessory::Watch => "Wristwatch",
			Accessory::Wristband => "Wristband",
			Accessory::Ring => "Ring",
			Accessory::DogTags => "Dog tags",
			Accessory::Lanyard => "ID lanyard",
			Accessory::Plaster => "Face plaster"
		}
	}

	pub fn bit(self) -> u16 {
		1 << (self as u16)
	}
}

// ---- the sections ---------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
	pub height:    f32,
	pub build:     f32,
	pub shoulders: f32,
	pub torso:     f32,
	pub arms:      f32,
	pub legs:      f32,
	pub head:      f32,
	pub neck:      f32,
	pub hips:      f32,
	pub hands:     f32,
	pub feet:      f32
}

impl Default for Body {
	fn default() -> Self {
		Body {
			height:    1.0,
			build:     1.0,
			shoulders: 1.0,
			torso:     1.0,
			arms:      1.0,
			legs:      1.0,
			head:      1.0,
			neck:      1.0,
			hips:      1.0,
			hands:     1.0,
			feet:      1.0
		}
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skin {
	pub tone:  Rgb,
	pub scars: f32,
	pub dirt:  f32,
	pub blood: f32
}

impl Default for Skin {
	fn default() -> Self {
		Skin {
			tone:  SKIN_TONES[3],
			scars: 0.0,
			dirt:  0.1,
			blood: 0.0
		}
	}
}

pub const SKIN_TONES: [Rgb; 10] = [
	[0.96, 0.84, 0.76],
	[0.93, 0.78, 0.66],
	[0.87, 0.69, 0.55],
	[0.80, 0.6, 0.45],
	[0.70, 0.5, 0.36],
	[0.58, 0.40, 0.28],
	[0.45, 0.30, 0.21],
	[0.33, 0.22, 0.16],
	[0.24, 0.16, 0.12],
	[0.72, 0.74, 0.70]
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Face {
	pub head_width:  f32,
	pub head_length: f32,
	pub eye_size:    f32,
	pub eye_spacing: f32,
	pub eye_color:   Rgb,
	pub nose_size:   f32,
	pub nose_width:  f32,
	pub mouth_width: f32,
	pub lips:        f32,
	pub ear_size:    f32,
	pub jaw_width:   f32,
	pub jaw_length:  f32,
	pub chin:        f32,
	pub brow_height: f32,
	pub brow_weight: f32
}

impl Default for Face {
	fn default() -> Self {
		Face {
			head_width:  1.0,
			head_length: 1.0,
			eye_size:    1.0,
			eye_spacing: 1.0,
			eye_color:   [0.25, 0.17, 0.1],
			nose_size:   1.0,
			nose_width:  1.0,
			mouth_width: 1.0,
			lips:        1.0,
			ear_size:    1.0,
			jaw_width:   1.0,
			jaw_length:  1.0,
			chin:        1.0,
			brow_height: 1.0,
			brow_weight: 1.0
		}
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hair {
	pub style:  u8,
	pub length: f32,
	pub color:  Rgb,
	pub facial: u8
}

impl Default for Hair {
	fn default() -> Self {
		Hair {
			style:  2,
			length: 1.0,
			color:  [0.12, 0.08, 0.05],
			facial: 0
		}
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gear {
	pub torch_color: Rgb,
	pub torch_body:  u8,
	/// Beam colour.
	pub beam:        Rgb,
	pub patch:       u8,
	pub patch_color: Rgb
}

impl Default for Gear {
	fn default() -> Self {
		Gear {
			torch_color: [0.12, 0.12, 0.13],
			torch_body:  0,
			beam:        [1.0, 0.92, 0.8],
			patch:       0,
			patch_color: [0.85, 0.2, 0.15]
		}
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
	pub version:     u32,
	pub name:        String,
	pub body:        Body,
	pub skin:        Skin,
	pub face:        Face,
	pub hair:        Hair,
	pub clothing:    [Piece; 11],
	/// Bit per `Accessory`.
	pub accessories: u16,
	/// 0.5 deep .. 1.5 high.
	pub voice_pitch: f32,
	pub gear:        Gear
}

impl Default for Appearance {
	fn default() -> Self {
		let mut a = Appearance {
			version:     VERSION,
			name:        String::new(),
			body:        Body::default(),
			skin:        Skin::default(),
			face:        Face::default(),
			hair:        Hair::default(),
			clothing:    Default::default(),
			accessories: 0,
			voice_pitch: 1.0,
			gear:        Gear::default()
		};
		// The stock look: black hoodie, dark joggers, trainers, black gloves.
		let set = |a: &mut Appearance, s: Slot, style: u8, c: Rgb| {
			let p = &mut a.clothing[s as usize];
			p.style = style;
			p.primary = c;
			p.secondary = [c[0] * 0.5, c[1] * 0.5, c[2] * 0.5];
		};
		set(&mut a, Slot::Jacket, 2, [0.06, 0.06, 0.07]);
		set(&mut a, Slot::Shirt, 1, [0.35, 0.35, 0.37]);
		set(&mut a, Slot::Trousers, 1, [0.07, 0.07, 0.08]);
		set(&mut a, Slot::Shoes, 1, [0.12, 0.12, 0.13]);
		set(&mut a, Slot::Gloves, 1, [0.04, 0.04, 0.04]);
		a
	}
}

// ---- the parameter table --------------------------------------------------------

/// How a slider's value is shown.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
	/// Shown as centimetres of a 175 cm body.
	Centimetres,
	/// A multiple of normal, shown as +/- percent.
	Scale,
	/// 0..1 shown as percent.
	Amount
}

#[derive(Clone, Copy, Debug)]
pub struct Range {
	pub label:   &'static str,
	pub min:     f32,
	pub max:     f32,
	pub default: f32,
	pub unit:    Unit
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Param {
	Height,
	Build,
	Shoulders,
	Torso,
	Arms,
	Legs,
	Head,
	Neck,
	Hips,
	Hands,
	Feet,
	HeadWidth,
	HeadLength,
	EyeSize,
	EyeSpacing,
	NoseSize,
	NoseWidth,
	MouthWidth,
	Lips,
	EarSize,
	JawWidth,
	JawLength,
	Chin,
	BrowHeight,
	BrowWeight,
	HairLength,
	Scars,
	Dirt,
	Blood,
	Voice,
	Wear(Slot)
}

macro_rules! param_ref {
	($s:expr, $p:expr, $($r:tt)+) => {
		match $p {
			Param::Height => $($r)+ $s.body.height,
			Param::Build => $($r)+ $s.body.build,
			Param::Shoulders => $($r)+ $s.body.shoulders,
			Param::Torso => $($r)+ $s.body.torso,
			Param::Arms => $($r)+ $s.body.arms,
			Param::Legs => $($r)+ $s.body.legs,
			Param::Head => $($r)+ $s.body.head,
			Param::Neck => $($r)+ $s.body.neck,
			Param::Hips => $($r)+ $s.body.hips,
			Param::Hands => $($r)+ $s.body.hands,
			Param::Feet => $($r)+ $s.body.feet,
			Param::HeadWidth => $($r)+ $s.face.head_width,
			Param::HeadLength => $($r)+ $s.face.head_length,
			Param::EyeSize => $($r)+ $s.face.eye_size,
			Param::EyeSpacing => $($r)+ $s.face.eye_spacing,
			Param::NoseSize => $($r)+ $s.face.nose_size,
			Param::NoseWidth => $($r)+ $s.face.nose_width,
			Param::MouthWidth => $($r)+ $s.face.mouth_width,
			Param::Lips => $($r)+ $s.face.lips,
			Param::EarSize => $($r)+ $s.face.ear_size,
			Param::JawWidth => $($r)+ $s.face.jaw_width,
			Param::JawLength => $($r)+ $s.face.jaw_length,
			Param::Chin => $($r)+ $s.face.chin,
			Param::BrowHeight => $($r)+ $s.face.brow_height,
			Param::BrowWeight => $($r)+ $s.face.brow_weight,
			Param::HairLength => $($r)+ $s.hair.length,
			Param::Scars => $($r)+ $s.skin.scars,
			Param::Dirt => $($r)+ $s.skin.dirt,
			Param::Blood => $($r)+ $s.skin.blood,
			Param::Voice => $($r)+ $s.voice_pitch,
			Param::Wear(slot) => $($r)+ $s.clothing[slot as usize].wear
		}
	};
}

const fn r(
	label: &'static str,
	min: f32,
	max: f32,
	default: f32,
	unit: Unit
) -> Range {
	Range {
		label,
		min,
		max,
		default,
		unit
	}
}

impl Param {
	pub fn info(self) -> Range {
		use Unit::*;
		match self {
			Param::Height => r("Height", 0.85, 1.15, 1.0, Centimetres),
			Param::Build => r("Build / weight", 0.7, 1.45, 1.0, Scale),
			Param::Shoulders => r("Shoulder width", 0.8, 1.25, 1.0, Scale),
			Param::Torso => r("Torso length", 0.85, 1.2, 1.0, Scale),
			Param::Arms => r("Arm length", 0.85, 1.2, 1.0, Scale),
			Param::Legs => r("Leg length", 0.85, 1.2, 1.0, Scale),
			Param::Head => r("Head size", 0.85, 1.2, 1.0, Scale),
			Param::Neck => r("Neck length", 0.6, 1.8, 1.0, Scale),
			Param::Hips => r("Hip width", 0.8, 1.35, 1.0, Scale),
			Param::Hands => r("Hand size", 0.7, 1.4, 1.0, Scale),
			Param::Feet => r("Foot size", 0.7, 1.4, 1.0, Scale),
			Param::HeadWidth => r("Head width", 0.8, 1.2, 1.0, Scale),
			Param::HeadLength => r("Head length", 0.85, 1.2, 1.0, Scale),
			Param::EyeSize => r("Eye size", 0.6, 1.5, 1.0, Scale),
			Param::EyeSpacing => r("Eye spacing", 0.7, 1.3, 1.0, Scale),
			Param::NoseSize => r("Nose size", 0.5, 6.0, 1.0, Scale),
			Param::NoseWidth => r("Nose width", 0.6, 1.6, 1.0, Scale),
			Param::MouthWidth => r("Mouth width", 0.6, 1.5, 1.0, Scale),
			Param::Lips => r("Lip fullness", 0.4, 1.8, 1.0, Scale),
			Param::EarSize => r("Ear size", 0.6, 1.7, 1.0, Scale),
			Param::JawWidth => r("Jaw width", 0.8, 1.25, 1.0, Scale),
			Param::JawLength => r("Jaw length", 0.8, 1.3, 1.0, Scale),
			Param::Chin => r("Chin", 0.6, 1.6, 1.0, Scale),
			Param::BrowHeight => r("Brow height", 0.7, 1.3, 1.0, Scale),
			Param::BrowWeight => r("Brow weight", 0.4, 2.0, 1.0, Scale),
			Param::HairLength => r("Hair length", 0.4, 1.8, 1.0, Scale),
			Param::Scars => r("Scars", 0.0, 1.0, 0.0, Amount),
			Param::Dirt => r("Dirt and grime", 0.0, 1.0, 0.1, Amount),
			Param::Blood => r("Blood", 0.0, 1.0, 0.0, Amount),
			Param::Voice => r("Voice pitch", 0.5, 1.5, 1.0, Scale),
			Param::Wear(_) => r("Wear and damage", 0.0, 1.0, 0.2, Amount)
		}
	}

	/// Every slider, in the order they are written to the wire.
	pub fn all() -> Vec<Param> {
		use Param::*;
		let mut v = vec![
			Height, Build, Shoulders, Torso, Arms, Legs, Head, Neck, Hips, Hands, Feet, HeadWidth, HeadLength, EyeSize,
			EyeSpacing, NoseSize, NoseWidth, MouthWidth, Lips, EarSize, JawWidth, JawLength, Chin, BrowHeight,
			BrowWeight, HairLength, Scars, Dirt, Blood, Voice,
		];
		v.extend(SLOTS.iter().map(|s| Wear(*s)));
		v
	}

	/// The value as shown next to the slider.
	pub fn show(
		self,
		v: f32
	) -> String {
		match self.info().unit {
			Unit::Centimetres => format!("{:.0} cm", v * 175.0),
			Unit::Scale => format!("{:+.0}%", (v - 1.0) * 100.0),
			Unit::Amount => format!("{:.0}%", v * 100.0)
		}
	}
}

// ---- generic access -------------------------------------------------------------

/// A colour the user can edit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hue {
	Skin,
	Eyes,
	Hair,
	Primary(Slot),
	Secondary(Slot),
	Torch,
	Beam,
	PatchColor
}

/// A pick-from-a-list control (styles and toggles).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
	HairStyle,
	FacialHair,
	Style(Slot),
	TorchBody,
	Patch,
	Toggle(Accessory)
}

impl Choice {
	pub fn label(self) -> &'static str {
		match self {
			Choice::HairStyle => "Hair style",
			Choice::FacialHair => "Facial hair",
			Choice::Style(s) => s.label(),
			Choice::TorchBody => "Flashlight body",
			Choice::Patch => "Camcorder sticker",
			Choice::Toggle(a) => a.label()
		}
	}

	pub fn options(self) -> &'static [&'static str] {
		match self {
			Choice::HairStyle => HAIR_STYLES,
			Choice::FacialHair => FACIAL_HAIR,
			Choice::Style(s) => s.styles(),
			Choice::TorchBody => TORCH_BODIES,
			Choice::Patch => PATCHES,
			Choice::Toggle(_) => &["Off", "On"]
		}
	}
}

impl Appearance {
	pub fn get(
		&self,
		p: Param
	) -> f32 {
		*param_ref!(self, p, &)
	}

	/// Sets a slider, clamped to its range.
	pub fn set(
		&mut self,
		p: Param,
		v: f32
	) {
		let i = p.info();
		*param_ref!(self, p, &mut) = if v.is_finite() {
			v.clamp(i.min, i.max)
		} else {
			i.default
		};
	}

	pub fn hue(
		&self,
		h: Hue
	) -> Rgb {
		match h {
			Hue::Skin => self.skin.tone,
			Hue::Eyes => self.face.eye_color,
			Hue::Hair => self.hair.color,
			Hue::Primary(s) => self.clothing[s as usize].primary,
			Hue::Secondary(s) => self.clothing[s as usize].secondary,
			Hue::Torch => self.gear.torch_color,
			Hue::Beam => self.gear.beam,
			Hue::PatchColor => self.gear.patch_color
		}
	}

	pub fn set_hue(
		&mut self,
		h: Hue,
		c: Rgb
	) {
		let c = c.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 });
		match h {
			Hue::Skin => self.skin.tone = c,
			Hue::Eyes => self.face.eye_color = c,
			Hue::Hair => self.hair.color = c,
			Hue::Primary(s) => self.clothing[s as usize].primary = c,
			Hue::Secondary(s) => self.clothing[s as usize].secondary = c,
			Hue::Torch => self.gear.torch_color = c,
			Hue::Beam => self.gear.beam = c,
			Hue::PatchColor => self.gear.patch_color = c
		}
	}

	/// Every colour, in wire order.
	pub fn hues() -> Vec<Hue> {
		let mut v = vec![Hue::Skin, Hue::Eyes, Hue::Hair, Hue::Torch, Hue::Beam, Hue::PatchColor];
		for s in SLOTS {
			v.push(Hue::Primary(s));
			v.push(Hue::Secondary(s));
		}
		v
	}

	pub fn choice(
		&self,
		c: Choice
	) -> u8 {
		match c {
			Choice::HairStyle => self.hair.style,
			Choice::FacialHair => self.hair.facial,
			Choice::Style(s) => self.clothing[s as usize].style,
			Choice::TorchBody => self.gear.torch_body,
			Choice::Patch => self.gear.patch,
			Choice::Toggle(a) => (self.accessories & a.bit() != 0) as u8
		}
	}

	/// Sets a choice, clamped to the list.
	pub fn set_choice(
		&mut self,
		c: Choice,
		v: u8
	) {
		let v = v.min(c.options().len() as u8 - 1);
		match c {
			Choice::HairStyle => self.hair.style = v,
			Choice::FacialHair => self.hair.facial = v,
			Choice::Style(s) => self.clothing[s as usize].style = v,
			Choice::TorchBody => self.gear.torch_body = v,
			Choice::Patch => self.gear.patch = v,
			Choice::Toggle(a) => {
				if v > 0 {
					self.accessories |= a.bit();
				} else {
					self.accessories &= !a.bit();
				}
			}
		}
	}

	/// Every choice, in wire order.
	pub fn choices() -> Vec<Choice> {
		let mut v = vec![Choice::HairStyle, Choice::FacialHair, Choice::TorchBody, Choice::Patch];
		v.extend(SLOTS.iter().map(|s| Choice::Style(*s)));
		v.extend(ACCESSORIES.iter().map(|a| Choice::Toggle(*a)));
		v
	}

	pub fn style(
		&self,
		s: Slot
	) -> u8 {
		self.clothing[s as usize].style
	}

	pub fn piece(
		&self,
		s: Slot
	) -> &Piece {
		&self.clothing[s as usize]
	}

	pub fn has(
		&self,
		a: Accessory
	) -> bool {
		self.accessories & a.bit() != 0
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn defaults_sit_inside_their_ranges() {
		let a = Appearance::default();
		for p in Param::all() {
			let i = p.info();
			assert!(i.min <= i.default && i.default <= i.max, "{p:?}");
			assert!(
				(a.get(p) - i.default).abs() < 1e-6 || matches!(p, Param::Wear(_)),
				"{p:?}"
			);
		}
	}

	#[test]
	fn set_clamps_and_survives_nan() {
		let mut a = Appearance::default();
		a.set(Param::Height, 9.0);
		assert_eq!(a.get(Param::Height), 1.15);
		a.set(Param::Height, f32::NAN);
		assert_eq!(a.get(Param::Height), 1.0);
		a.set(Param::NoseSize, 99.0);
		assert_eq!(a.get(Param::NoseSize), 6.0);
		a.set(Param::NoseSize, 0.0);
		assert_eq!(a.get(Param::NoseSize), 0.5);
	}

	#[test]
	fn every_slider_round_trips() {
		let mut a = Appearance::default();
		for p in Param::all() {
			let i = p.info();
			a.set(p, i.max);
			assert_eq!(a.get(p), i.max, "{p:?}");
		}
	}

	#[test]
	fn choices_clamp_and_toggle() {
		let mut a = Appearance::default();
		a.set_choice(Choice::HairStyle, 200);
		assert_eq!(a.hair.style as usize, HAIR_STYLES.len() - 1);
		a.set_choice(Choice::Toggle(Accessory::Watch), 1);
		assert!(a.has(Accessory::Watch));
		a.set_choice(Choice::Toggle(Accessory::Watch), 0);
		assert!(!a.has(Accessory::Watch));
		for c in Appearance::choices() {
			assert!(!c.options().is_empty());
		}
	}

	#[test]
	fn colours_clamp() {
		let mut a = Appearance::default();
		a.set_hue(Hue::Hair, [2.0, -1.0, f32::NAN]);
		assert_eq!(a.hue(Hue::Hair), [1.0, 0.0, 0.5]);
		assert_eq!(Appearance::hues().len(), 6 + 2 * SLOTS.len());
	}
}
