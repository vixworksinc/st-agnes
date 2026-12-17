//! What the customiser shows: its tabs, the controls on each, and which part of the
//! body the camera looks at for each. Pure data; the screen turns it into widgets.

use super::{camera::Focus, schema::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
	Body,
	Head,
	Face,
	Hair,
	Skin,
	Tops,
	Legs,
	Headwear,
	Hands,
	Gear,
	Extras
}

pub const TABS: [Tab; 11] = [
	Tab::Body,
	Tab::Head,
	Tab::Face,
	Tab::Hair,
	Tab::Skin,
	Tab::Tops,
	Tab::Legs,
	Tab::Headwear,
	Tab::Hands,
	Tab::Gear,
	Tab::Extras
];

/// One row on a tab.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
	Slider(Param),
	Pick(Choice),
	Color(Hue, &'static str)
}

impl Tab {
	pub fn label(self) -> &'static str {
		match self {
			Tab::Body => "Body",
			Tab::Head => "Head",
			Tab::Face => "Face",
			Tab::Hair => "Hair",
			Tab::Skin => "Skin",
			Tab::Tops => "Tops",
			Tab::Legs => "Legs",
			Tab::Headwear => "Headwear",
			Tab::Hands => "Hands",
			Tab::Gear => "Gear",
			Tab::Extras => "Extras"
		}
	}

	/// Where the camera looks while this tab is open.
	pub fn focus(self) -> Focus {
		match self {
			Tab::Body => Focus::Full,
			Tab::Head | Tab::Headwear => Focus::Head,
			Tab::Face => Focus::Nose,
			Tab::Hair => Focus::Hair,
			Tab::Skin => Focus::Full,
			Tab::Tops => Focus::Torso,
			Tab::Legs => Focus::Legs,
			Tab::Hands => Focus::Hands,
			Tab::Gear => Focus::Back,
			Tab::Extras => Focus::Torso
		}
	}

	/// The tab to open when a part of the body is clicked.
	pub fn for_focus(f: Focus) -> Tab {
		match f {
			Focus::Full => Tab::Body,
			Focus::Head | Focus::Ears => Tab::Head,
			Focus::Eyes | Focus::Nose | Focus::Mouth => Tab::Face,
			Focus::Hair => Tab::Hair,
			Focus::Torso => Tab::Tops,
			Focus::Hands => Tab::Hands,
			Focus::Legs | Focus::Feet => Tab::Legs,
			Focus::Back => Tab::Gear
		}
	}

	pub fn controls(self) -> Vec<Control> {
		use Control::*;
		use Param::*;
		let wear = |s| Slider(Wear(s));
		let garment = |s: Slot| {
			vec![
				Pick(Choice::Style(s)),
				Color(Hue::Primary(s), "Colour"),
				Color(Hue::Secondary(s), "Trim"),
				wear(s),
			]
		};
		match self {
			Tab::Body => [
				Height, Build, Shoulders, Torso, Arms, Legs, Head, Neck, Hips, Hands, Feet
			]
			.into_iter()
			.map(Slider)
			.collect(),
			Tab::Head => [
				HeadWidth, HeadLength, JawWidth, JawLength, Chin, BrowHeight, BrowWeight, EarSize
			]
			.into_iter()
			.map(Slider)
			.collect(),
			Tab::Face => vec![
				Slider(EyeSize),
				Slider(EyeSpacing),
				Color(Hue::Eyes, "Eye colour"),
				Slider(NoseSize),
				Slider(NoseWidth),
				Slider(MouthWidth),
				Slider(Lips),
				Pick(Choice::Toggle(Accessory::Plaster)),
			],
			Tab::Hair => vec![
				Pick(Choice::HairStyle),
				Slider(HairLength),
				Color(Hue::Hair, "Hair colour"),
				Pick(Choice::FacialHair),
			],
			Tab::Skin => vec![
				Color(Hue::Skin, "Skin tone"),
				Slider(Scars),
				Slider(Dirt),
				Slider(Blood),
			],
			Tab::Tops => [garment(Slot::Jacket), garment(Slot::Shirt)].concat(),
			Tab::Legs => [garment(Slot::Trousers), garment(Slot::Shoes)].concat(),
			Tab::Headwear => [
				garment(Slot::Hat),
				vec![
					Pick(Choice::Style(Slot::Mask)),
					Color(Hue::Primary(Slot::Mask), "Mask colour"),
				],
				vec![
					Pick(Choice::Style(Slot::Glasses)),
					Color(Hue::Primary(Slot::Glasses), "Frame colour"),
				]
			]
			.concat(),
			Tab::Hands => [
				garment(Slot::Gloves),
				vec![
					Pick(Choice::Toggle(Accessory::Watch)),
					Pick(Choice::Toggle(Accessory::Wristband)),
					Pick(Choice::Toggle(Accessory::Ring)),
				]
			]
			.concat(),
			Tab::Gear => vec![
				Pick(Choice::Style(Slot::Backpack)),
				Color(Hue::Primary(Slot::Backpack), "Pack colour"),
				Pick(Choice::Style(Slot::Headlamp)),
				Pick(Choice::Style(Slot::Bandana)),
				Color(Hue::Primary(Slot::Bandana), "Bandana colour"),
			],
			Tab::Extras => vec![
				Pick(Choice::TorchBody),
				Color(Hue::Torch, "Flashlight body"),
				Color(Hue::Beam, "Flashlight beam"),
				Pick(Choice::Patch),
				Color(Hue::PatchColor, "Sticker colour"),
				Pick(Choice::Toggle(Accessory::Earring)),
				Pick(Choice::Toggle(Accessory::Necklace)),
				Pick(Choice::Toggle(Accessory::DogTags)),
				Pick(Choice::Toggle(Accessory::Lanyard)),
				Slider(Voice),
			]
		}
	}
}

impl Param {
	/// The part of the body this slider changes.
	pub fn focus(self) -> Focus {
		use Param::*;
		match self {
			Height | Build | Shoulders | Torso | Arms | Hips => Focus::Full,
			Legs => Focus::Legs,
			Head | HeadWidth | HeadLength | JawWidth | JawLength | Chin | BrowHeight | BrowWeight => Focus::Head,
			Neck => Focus::Head,
			Hands => Focus::Hands,
			Feet => Focus::Feet,
			EyeSize | EyeSpacing => Focus::Eyes,
			NoseSize | NoseWidth => Focus::Nose,
			MouthWidth | Lips => Focus::Mouth,
			EarSize => Focus::Ears,
			HairLength => Focus::Hair,
			Scars | Dirt | Blood | Voice => Focus::Full,
			Wear(s) => slot_focus(s)
		}
	}
}

pub fn slot_focus(s: Slot) -> Focus {
	match s {
		Slot::Jacket | Slot::Shirt => Focus::Torso,
		Slot::Trousers => Focus::Legs,
		Slot::Shoes => Focus::Feet,
		Slot::Gloves => Focus::Hands,
		Slot::Hat | Slot::Mask | Slot::Glasses | Slot::Headlamp => Focus::Head,
		Slot::Bandana => Focus::Head,
		Slot::Backpack => Focus::Back
	}
}

impl Control {
	pub fn focus(self) -> Option<Focus> {
		match self {
			Control::Slider(p) => Some(p.focus()),
			Control::Pick(Choice::HairStyle | Choice::FacialHair) => Some(Focus::Hair),
			Control::Pick(Choice::Style(s)) => Some(slot_focus(s)),
			Control::Pick(Choice::Toggle(a)) => Some(match a {
				Accessory::Watch | Accessory::Wristband | Accessory::Ring => Focus::Hands,
				Accessory::Earring => Focus::Ears,
				Accessory::Plaster => Focus::Head,
				_ => Focus::Torso
			}),
			Control::Pick(Choice::TorchBody) => Some(Focus::Hands),
			Control::Pick(Choice::Patch) => Some(Focus::Torso),
			Control::Color(h, _) => Some(match h {
				Hue::Skin => Focus::Full,
				Hue::Eyes => Focus::Eyes,
				Hue::Hair => Focus::Hair,
				Hue::Primary(s) | Hue::Secondary(s) => slot_focus(s),
				Hue::Torch | Hue::Beam => Focus::Hands,
				Hue::PatchColor => Focus::Torso
			})
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_slider_and_choice_has_a_home() {
		let mut sliders: Vec<Param> = Vec::new();
		let mut choices: Vec<Choice> = Vec::new();
		for t in TABS {
			for c in t.controls() {
				match c {
					Control::Slider(p) => sliders.push(p),
					Control::Pick(c) => choices.push(c),
					Control::Color(..) => {}
				}
			}
		}
		let accessory_wear = [Slot::Mask, Slot::Glasses, Slot::Backpack, Slot::Bandana, Slot::Headlamp];
		for p in Param::all() {
			// Small accessories keep their wear fixed: no row for it.
			if matches!(p, Param::Wear(s) if accessory_wear.contains(&s)) {
				continue;
			}
			assert!(sliders.contains(&p), "{p:?} is on no tab");
		}
		for c in [Choice::HairStyle, Choice::FacialHair, Choice::TorchBody, Choice::Patch] {
			assert!(choices.contains(&c), "{c:?}");
		}
		for s in SLOTS {
			assert!(choices.contains(&Choice::Style(s)), "{s:?}");
		}
		for a in ACCESSORIES {
			assert!(choices.contains(&Choice::Toggle(a)), "{a:?}");
		}
	}

	#[test]
	fn nose_and_face_tabs_look_at_the_face() {
		assert_eq!(Param::NoseSize.focus(), Focus::Nose);
		assert_eq!(Param::EyeSize.focus(), Focus::Eyes);
		assert_eq!(Param::Hands.focus(), Focus::Hands);
		assert_eq!(Param::Feet.focus(), Focus::Feet);
		assert_eq!(Param::Height.focus(), Focus::Full);
		assert_eq!(Tab::Hands.focus(), Focus::Hands);
		assert_eq!(Tab::Legs.focus(), Focus::Legs);
		assert_eq!(Tab::Body.focus(), Focus::Full);
		assert_eq!(Tab::for_focus(Focus::Nose), Tab::Face);
		assert_eq!(Tab::for_focus(Focus::Feet), Tab::Legs);
		assert_eq!(Tab::for_focus(Focus::Head), Tab::Head);
		for t in TABS {
			assert!(t.controls().len() <= 12, "{t:?} would overflow the panel");
			for c in t.controls() {
				assert!(c.focus().is_some());
			}
		}
	}
}
