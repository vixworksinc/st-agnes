//! The one-line hint in the status bar: what to do next, depending on what is going on. Pure.

/// What the hint depends on.
#[derive(Default, Clone, Copy)]
pub struct Situation {
	pub walking:  bool,
	pub modal:    bool,
	pub typing:   bool,
	pub dragging: bool,
	pub placing:  bool,
	pub map_view: bool,
	pub selected: bool,
	pub tool:     u8 // 0 select 1 move 2 resize 3 rotate
}

pub fn tip(s: Situation) -> &'static str {
	if s.walking {
		"Walking around your map. Press Esc or F4 to go back to editing."
	} else if s.typing {
		"Type a number, then press Enter. Esc cancels."
	} else if s.dragging {
		"Let go of the mouse to finish. Hold Shift for fine steps."
	} else if s.modal {
		"Click a button, or press Esc to close this."
	} else if s.placing {
		"Click where it should go. Press Esc to cancel."
	} else if s.map_view {
		"Top view: W A S D pan, scroll zooms, Q and E cut away roofs. Click Top view again to go back."
	} else if !s.selected {
		"Click any object to select it. Hold the right mouse button and use W A S D to fly around."
	} else {
		match s.tool {
			1 => "Drag an arrow to move the object. Shift = fine steps. Click empty space to deselect.",
			2 => "Drag a square handle on a face to resize. Shift = fine steps.",
			3 => "Drag along the ring to turn the object. Boxes turn in quarter turns.",
			_ => "Pick Move, Resize or Rotate in the toolbar to get handles. Delete removes the object (Undo brings it back)."
		}
	}
}

/// A line for the right end of the status bar.
pub fn save_state(dirty: usize) -> &'static str {
	if dirty == 0 {
		"All changes saved"
	} else {
		"Unsaved changes"
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_tip_follows_the_situation() {
		let s = Situation::default();
		assert!(tip(s).contains("Click any object"));
		assert!(tip(Situation {
			selected: true,
			tool: 1,
			..s
		})
		.contains("arrow"));
		assert!(tip(Situation { placing: true, ..s }).contains("Click where"));
		assert!(tip(Situation {
			walking: true,
			placing: true,
			..s
		})
		.contains("Walking"));
		assert_eq!(save_state(0), "All changes saved");
		assert_eq!(save_state(2), "Unsaved changes");
	}
}
