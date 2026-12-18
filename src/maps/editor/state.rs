//! The small types the editor's interface is made of: what dialog is open, what is being dragged,
//! what a button does. Plain data, no Bevy world.

use std::path::PathBuf;

use super::{actions::Action, problems::Problem};

/// What to do once the user has dealt with unsaved changes.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
	Open(PathBuf),
	Quit,
	Reload
}

/// The dialog or menu in front of the map, if any.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Modal {
	#[default]
	None,
	Welcome,
	Help,
	Add,
	/// Every model in assets/models, to place one.
	Library,
	Materials,
	Files,
	History,
	NewMap,
	Error {
		title:   String,
		problem: Problem
	},
	ConfirmDelete {
		count: usize
	},
	Unsaved(Pending)
}

/// Something a button does.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
	Act(Action),
	Close,
	/// Add menu: an entry of the palette (false) or the prefab list (true).
	Place(bool, usize),
	OpenLibrary,
	PlaceModel(usize),
	CancelPlace,
	Material(String),
	OpenMaterials,
	OpenFile(usize),
	Page(i32),
	HistoryTo(usize),
	JumpToProblem,
	ConfirmDelete,
	SaveThen,
	DiscardThen,
	StartTour,
	SkipTour,
	NextTourStep,
	CreateMap,
	ToggleAdvanced,
	ToggleLive,
	ToggleLabels,
	/// A number field in the property panel: clicking starts typing or scrubbing.
	Field(Field)
}

/// A number the property panel can show and change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
	Pos(usize),
	Size(usize),
	/// Which way it faces, in degrees (props, pieces, groups: anything that turns freely).
	Angle
}

impl Field {
	pub fn label(self) -> &'static str {
		match self {
			Field::Pos(0) => "X (m)",
			Field::Pos(1) => "Height above floor (m)",
			Field::Pos(_) => "Z (m)",
			Field::Size(0) => "Width (m)",
			Field::Size(1) => "Height (m)",
			Field::Size(_) => "Depth (m)",
			Field::Angle => "Angle (degrees)"
		}
	}

	pub fn tip(self) -> &'static str {
		match self {
			Field::Pos(0) => "Where it is, left (-) to right (+). Click and type a number, or press and drag sideways.",
			Field::Pos(1) => "How high it is. Click and type a number, or press and drag sideways.",
			Field::Pos(_) => "Where it is, far (-) to near (+). Click and type a number, or press and drag sideways.",
			Field::Size(0) => "How wide it is, left to right. Click and type a number, or press and drag sideways.",
			Field::Size(1) => "How tall it is. Click and type a number, or press and drag sideways.",
			Field::Size(_) => {
				"How deep or thick it is, front to back. Click and type a number, or press and drag sideways."
			}
			Field::Angle => "Which way it faces, any angle from -180 to 180. Click and type a number, or press and drag sideways."
		}
	}
}

/// A grabbable part of the selection's gizmo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
	pub kind: HandleKind,
	/// World axis 0 x, 1 y, 2 z (unused by the ring).
	pub axis: usize,
	/// For a face: +1 the max side, -1 the min side.
	pub sign: f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
	Arrow,
	Face,
	Ring
}

/// A drag in progress.
#[derive(Clone, Debug)]
pub struct Drag {
	pub handle:      Handle,
	pub origin:      bevy::math::Vec3,
	pub start_param: f32,
	/// The coordinate that snaps (an edge or face on the axis).
	pub reference:   f32,
	/// How much has been applied so far (metres or degrees).
	pub applied:     f32,
	pub turn:        super::gizmo_math::Turn,
	pub free_turn:   bool,
	pub label:       String
}

/// What a number field is doing.
#[derive(Clone, Debug)]
pub struct FieldState {
	pub field:   Field,
	pub start_x: f32,
	pub start:   f32,
	pub down:    bool,
	pub scrub:   bool,
	/// Typing: the text so far.
	pub typing:  Option<String>,
	/// The first key typed replaces the whole number.
	pub fresh:   bool
}

/// An open editing group: its edits become one undo step.
#[derive(Clone, Debug)]
pub struct Group {
	pub file:      String,
	pub before:    String,
	pub hist_mark: usize,
	pub log_mark:  usize
}

/// The Add menu's choice being placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
	pub prefab: bool,
	pub index:  usize
}

/// Saved camera while walking around the map.
#[derive(Clone, Debug)]
pub struct WalkSave {
	pub cam_pos:  bevy::math::Vec3,
	pub yaw:      f32,
	pub pitch:    f32,
	pub map_view: bool
}
