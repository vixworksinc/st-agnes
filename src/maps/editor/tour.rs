//! The first-run tour: five small tasks, each finished by doing the thing. Pure state.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
	Selected,
	Moved,
	Added,
	Undone,
	Saved
}

pub struct Step {
	pub title: &'static str,
	pub text:  &'static str,
	pub wait:  Event,
	/// The toolbar button to light up.
	pub point: Option<super::actions::Action>
}

use super::actions::Action;

pub const STEPS: [Step; 5] = [
	Step {
		title: "Click an object",
		text:  "Click any wall or box in the 3D view. It gets a yellow outline and its details appear on the right. (Hold the right mouse button and use W A S D to fly closer.)",
		wait:  Event::Selected,
		point: None
	},
	Step {
		title: "Drag an arrow",
		text:  "Drag the red, green or blue arrow on the object to slide it. The number next to the mouse is the distance. Hold Shift for tiny steps.",
		wait:  Event::Moved,
		point: Some(Action::Move)
	},
	Step {
		title: "Add something",
		text:  "Press the Add button, choose \"Wall\", then click in the 3D view where it should go. A see-through preview shows the spot.",
		wait:  Event::Added,
		point: Some(Action::Add)
	},
	Step {
		title: "Take it back",
		text:  "Made a mistake? Press Undo. You can undo everything, as many times as you like. Nothing here can break your map.",
		wait:  Event::Undone,
		point: Some(Action::Undo)
	},
	Step {
		title: "Press Save",
		text:  "Save writes your changes into the map file and keeps a backup of the old one. The game then rebuilds the map by itself.",
		wait:  Event::Saved,
		point: Some(Action::Save)
	}
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tour {
	pub active: bool,
	pub step:   usize,
	pub done:   bool
}

impl Tour {
	pub fn new(active: bool) -> Self {
		Tour {
			active,
			step: 0,
			done: false
		}
	}

	pub fn current(&self) -> Option<&'static Step> {
		self.active.then(|| STEPS.get(self.step)).flatten()
	}

	/// Something happened in the editor; true if it finished the current step.
	pub fn event(
		&mut self,
		e: Event
	) -> bool {
		if self.current().is_some_and(|s| s.wait == e) {
			self.next();
			true
		} else {
			false
		}
	}

	pub fn next(&mut self) {
		if self.step + 1 >= STEPS.len() {
			self.active = false;
			self.done = true;
		} else {
			self.step += 1;
		}
	}

	pub fn skip(&mut self) {
		self.active = false;
	}

	pub fn restart(&mut self) {
		*self = Tour::new(true);
	}
}

/// Has the tour been shown before? A marker file in the user's config folder.
fn marker() -> std::path::PathBuf {
	let home = std::env::var_os("HOME")
		.or_else(|| std::env::var_os("APPDATA"))
		.map(std::path::PathBuf::from)
		.unwrap_or_else(std::env::temp_dir);
	home.join(".config").join("st-agnes").join("map_editor_tour_seen")
}

pub fn seen_before() -> bool {
	marker().exists()
}

pub fn mark_seen() {
	let m = marker();
	if let Some(d) = m.parent() {
		let _ = std::fs::create_dir_all(d);
	}
	let _ = std::fs::write(m, "1");
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn doing_the_thing_moves_to_the_next_step() {
		let mut t = Tour::new(true);
		assert!(!t.event(Event::Saved), "wrong event does nothing");
		assert!(t.event(Event::Selected));
		assert_eq!(t.step, 1);
		for e in [Event::Moved, Event::Added, Event::Undone, Event::Saved] {
			assert!(t.event(e));
		}
		assert!(t.done && !t.active && t.current().is_none());
	}

	#[test]
	fn skipping_and_restarting() {
		let mut t = Tour::new(true);
		t.skip();
		assert!(!t.event(Event::Selected));
		t.restart();
		assert_eq!(t.current().unwrap().wait, Event::Selected);
	}

	#[test]
	fn every_step_has_words() {
		for s in &STEPS {
			assert!(s.title.len() > 3 && s.text.len() > 30);
		}
	}
}
