//! Everything the toolbar and the keyboard can ask for, with its name, key and explanation.
//! Buttons and shortcuts both send an `Action`; one system carries it out.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
	Open,
	NewMap,
	Save,
	Reload,
	Undo,
	Redo,
	History,
	Select,
	Move,
	Resize,
	Rotate,
	Add,
	Duplicate,
	Delete,
	TopView,
	Home,
	Focus,
	Walk,
	Snap,
	Grid,
	Help,
	Tour,
	Quit,
	TurnLeft,
	TurnRight
}

/// The tool that decides which handles are drawn on the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
	Select,
	#[default]
	Move,
	Resize,
	Rotate
}

impl Tool {
	pub fn action(self) -> Action {
		match self {
			Tool::Select => Action::Select,
			Tool::Move => Action::Move,
			Tool::Resize => Action::Resize,
			Tool::Rotate => Action::Rotate
		}
	}

	pub fn next(self) -> Tool {
		match self {
			Tool::Select => Tool::Move,
			Tool::Move => Tool::Resize,
			Tool::Resize => Tool::Rotate,
			Tool::Rotate => Tool::Select
		}
	}
}

impl Action {
	pub const fn label(self) -> &'static str {
		match self {
			Action::Open => "Open...",
			Action::NewMap => "New map",
			Action::Save => "Save",
			Action::Reload => "Reload",
			Action::Undo => "Undo",
			Action::Redo => "Redo",
			Action::History => "History",
			Action::Select => "Select",
			Action::Move => "Move",
			Action::Resize => "Resize",
			Action::Rotate => "Rotate",
			Action::Add => "Add",
			Action::Duplicate => "Duplicate",
			Action::Delete => "Delete",
			Action::TopView => "Top view",
			Action::Home => "Home",
			Action::Focus => "Focus",
			Action::Walk => "Walk mode",
			Action::Snap => "Snap",
			Action::Grid => "Grid",
			Action::Help => "?",
			Action::Tour => "Tour",
			Action::Quit => "Quit",
			Action::TurnLeft => "Turn left",
			Action::TurnRight => "Turn right"
		}
	}

	/// The optional keyboard shortcut, shown on the button.
	pub const fn key(self) -> &'static str {
		match self {
			Action::Open => "Ctrl+O",
			Action::NewMap => "Ctrl+N",
			Action::Save => "Ctrl+S",
			Action::Reload => "F5",
			Action::Undo => "Ctrl+Z",
			Action::Redo => "Ctrl+Y",
			Action::History => "",
			Action::Select => "",
			Action::Move => "T",
			Action::Resize => "",
			Action::Rotate => "R",
			Action::Add => "Insert",
			Action::Duplicate => "Ctrl+D",
			Action::Delete => "Del",
			Action::TopView => "F2",
			Action::Home => "Home",
			Action::Focus => "F",
			Action::Walk => "F4",
			Action::Snap => "G",
			Action::Grid => "H",
			Action::Help => "F1",
			Action::Tour => "",
			Action::Quit => "",
			Action::TurnLeft => "Shift+R",
			Action::TurnRight => "R"
		}
	}

	pub const fn tip(self) -> &'static str {
		match self {
			Action::Open => "Open another map. Shows every map file in the maps folder; click one to edit it.",
			Action::NewMap => "Start a new map from a template: an empty room with a floor and four walls.",
			Action::Save => "Write your changes into the map file. The old file is copied into a .backups folder first, and nothing is written if the map would be broken.",
			Action::Reload => "Throw away everything you changed since the last save and read the file again. Asks first.",
			Action::Undo => "Take back the last change. You can keep pressing it, there is no limit.",
			Action::Redo => "Put back a change you just undid.",
			Action::History => "Shows every change you made, newest at the bottom. Click one to go back to that moment.",
			Action::Select => "Click objects to select them, with no handles on them. Click empty space to deselect.",
			Action::Move => "Shows arrows on the selected object. Drag an arrow to slide it that way. Shift = fine steps.",
			Action::Resize => "Shows square handles on the faces of the selected object. Drag one to make it bigger or smaller that way.",
			Action::Rotate => "Shows a ring round the selected object. Drag along the ring to turn it. Boxes turn in quarter turns.",
			Action::Add => "Add something new: a wall, floor, door, light, furniture... Pick it, then click in the 3D view to place it.",
			Action::Duplicate => "Make a copy of the selected object next to it.",
			Action::Delete => "Remove the selected object. You can undo it.",
			Action::TopView => "Look straight down on the map from above. Scroll to zoom, W A S D to pan, Q and E to cut away roofs.",
			Action::Home => "Fly the camera back to a good view of the whole map.",
			Action::Focus => "Fly the camera to the selected object.",
			Action::Walk => "Drop into the map and walk around as the player to test it. Press Esc or F4 to go back to editing.",
			Action::Snap => "Snap on: things jump to the grid, so edges line up. Off: free placement in 1 cm steps. Hold Shift while dragging for fine steps.",
			Action::Grid => "Change the size of the snap grid (0.05, 0.1, 0.25, 0.5 or 1 metre).",
			Action::Help => "Show a one-page cheat sheet of everything the editor can do.",
			Action::Tour => "Play the short guided tour again.",
			Action::Quit => "Close the editor. Asks first if you have unsaved changes.",
			Action::TurnLeft => "Turn the selected object a quarter turn to the left.",
			Action::TurnRight => "Turn the selected object a quarter turn to the right."
		}
	}

	/// Needs something selected to do anything.
	pub const fn needs_selection(self) -> bool {
		matches!(
			self,
			Action::Duplicate | Action::Delete | Action::Focus | Action::TurnLeft | Action::TurnRight
		)
	}
}

/// The toolbar, in groups.
pub const TOOLBAR: &[(&str, &[Action])] = &[
	("File", &[Action::Open, Action::NewMap, Action::Save, Action::Reload]),
	("Undo", &[Action::Undo, Action::Redo, Action::History]),
	("Tools", &[Action::Select, Action::Move, Action::Resize, Action::Rotate]),
	("Object", &[Action::Add, Action::Duplicate, Action::Delete]),
	("View", &[Action::TopView, Action::Home, Action::Walk, Action::Snap])
];

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_toolbar_button_has_a_label_and_an_explanation() {
		for (_, group) in TOOLBAR {
			for a in *group {
				assert!(!a.label().is_empty(), "{a:?}");
				assert!(a.tip().len() > 20, "{a:?}");
			}
		}
	}

	#[test]
	fn tools_cycle_through_all_four() {
		let mut t = Tool::Select;
		let seen: Vec<Tool> = (0..4)
			.map(|_| {
				t = t.next();
				t
			})
			.collect();
		assert_eq!(seen, [Tool::Move, Tool::Resize, Tool::Rotate, Tool::Select]);
		assert_eq!(Tool::Resize.action(), Action::Resize);
	}
}
