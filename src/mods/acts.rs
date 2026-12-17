use super::*;

pub(super) const SPEEDS: [f32; 4] = [1.0, 2.0, 4.0, 8.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Act {
	Fly,
	Speed(i32),
	God,
	Invisible,
	Light,
	Radio,
	Crackers,
	FloorUp,
	FloorDown,
	Outside,
	NextFile,
	Friend,
	PhotoAll,
	SkipIntro,
	Ending,
	Escape,
	Restart,
	GuardHold,
	GuardBlind,
	GuardStun,
	GuardAway,
	GuardBring,
	GuardRefill,
	Close
}

/// The menu, top to bottom: section headings and rows.
pub(super) const ROWS: &[(&str, Option<Act>)] = &[
	("YOU", None),
	("Fly (no clipping)", Some(Act::Fly)),
	("Speed", Some(Act::Speed(1))),
	("God mode", Some(Act::God)),
	("Invisible to the guard", Some(Act::Invisible)),
	("Bright light around you", Some(Act::Light)),
	("Endless radio battery", Some(Act::Radio)),
	("+5 firecrackers", Some(Act::Crackers)),
	("GET AROUND", None),
	("Up a floor", Some(Act::FloorUp)),
	("Down a floor", Some(Act::FloorDown)),
	("Outside, at the start", Some(Act::Outside)),
	("To the next file", Some(Act::NextFile)),
	("To a co-op friend", Some(Act::Friend)),
	("THE GUARD (for everyone)", None),
	("Freeze him", Some(Act::GuardHold)),
	("Blind him", Some(Act::GuardBlind)),
	("Knock him out (10 s)", Some(Act::GuardStun)),
	("Send him far away", Some(Act::GuardAway)),
	("Bring him to me", Some(Act::GuardBring)),
	("New torch batteries", Some(Act::GuardRefill)),
	("STORY", None),
	("Photograph every file", Some(Act::PhotoAll)),
	("Skip the opening", Some(Act::SkipIntro)),
	("Play the ending (lift shaft)", Some(Act::Ending)),
	("Escape now", Some(Act::Escape)),
	("Restart the run", Some(Act::Restart)),
	("", None),
	("Close (F8)", Some(Act::Close))
];

pub(super) fn selectable() -> Vec<usize> {
	ROWS.iter()
		.enumerate()
		.filter(|(_, r)| r.1.is_some())
		.map(|(i, _)| i)
		.collect()
}
