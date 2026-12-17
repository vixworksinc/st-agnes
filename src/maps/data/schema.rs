//! The map file format as Rust types (deserialized from RON). See docs/maps.md.
//!
//! Units are meters and degrees. Axes follow Bevy: +X right, +Y up, -Z forward
//! (yaw 0 faces -Z, yaw 90 faces -X). Every box is given by its min and max corner.

use std::collections::BTreeMap;

use serde::Deserialize;

/// A point or size: `(x, y, z)`.
pub type V3 = (f32, f32, f32);
/// A range along one axis: `(from, to)`.
pub type R2 = (f32, f32);

fn one() -> f32 {
	1.0
}
fn white() -> V3 {
	(1.0, 1.0, 1.0)
}
fn half() -> f32 {
	0.5
}
fn zero3() -> V3 {
	(0.0, 0.0, 0.0)
}
fn ones() -> V3 {
	(1.0, 1.0, 1.0)
}
fn one_count() -> u32 {
	1
}
fn default_range() -> f32 {
	20.0
}

/// One `.ron` file.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(deny_unknown_fields, default)]
pub struct MapFile {
	/// Where the player starts (only the root file's counts).
	pub spawn:       Option<Spawn>,
	/// Sky colour, ambient light, fog and the sun (only the root file's counts).
	pub environment: Option<Environment>,
	/// Named materials, visible to every file of the map.
	pub materials:   BTreeMap<String, MaterialDef>,
	/// Named, reusable groups of items, visible to every file of the map.
	pub prefabs:     BTreeMap<String, Vec<Item>>,
	pub items:       Vec<Item>
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Spawn {
	pub pos: V3,
	/// Degrees.
	#[serde(default)]
	pub yaw: f32
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Environment {
	/// Sky colour (sRGB, 0..1).
	pub clear_color: Option<V3>,
	pub ambient:     Option<Ambient>,
	pub fog:         Option<Fog>,
	/// Spawned after every item.
	pub sun:         Option<Sun>
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Ambient {
	pub color:      V3,
	pub brightness: f32
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Fog {
	pub color: V3,
	pub start: f32,
	pub end:   f32
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Sun {
	pub color:        V3,
	pub illuminance:  f32,
	pub at:           V3,
	#[serde(default)]
	pub look_at:      V3,
	#[serde(default = "yes")]
	pub shadows:      bool,
	#[serde(default = "far")]
	pub max_distance: f32
}

fn yes() -> bool {
	true
}
fn far() -> f32 {
	80.0
}

/// A material. Colours are sRGB 0..1 triples.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct MaterialDef {
	#[serde(default = "white")]
	pub color:       V3,
	#[serde(default = "one")]
	pub alpha:       f32,
	#[serde(default = "half")]
	pub rough:       f32,
	#[serde(default)]
	pub metallic:    f32,
	/// Linear HDR emissive colour.
	pub emissive:    Option<V3>,
	pub reflectance: Option<f32>,
	/// A built-in texture (`"grid"`).
	pub texture:     Option<String>,
	/// Texture repeats per UV unit.
	pub uv_scale:    Option<f32>,
	/// Alpha blending (for glass).
	#[serde(default)]
	pub blend:       bool,
	/// Meters one repeat of the texture covers when used on a `Wall` or `Piece`.
	#[serde(default = "one")]
	pub tile:        f32,
	/// Start from a material the game supplies (`"raw"`, a scanned surface) and repaint it: `color`,
	/// `alpha` and `rough` (unless `keep_rough`) replace the original's, everything else (texture, normal map) is kept.
	/// `metallic`, `emissive`, `reflectance` and `blend` replace it only when given (metallic: when not 0).
	#[serde(default)]
	pub base:        Option<String>,
	/// With `base`: keep the original's roughness instead of `rough`.
	#[serde(default)]
	pub keep_rough:  bool
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mirror {
	#[default]
	None,
	X,
	Z,
	XZ
}

/// How an instance is placed: shared by `Use`, `Include` and `Group`.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Repeat {
	pub count: u32,
	/// Offset between copies, applied in the instance's own frame.
	pub step:  V3
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct InteractDef {
	pub prompt: String,
	pub action: ActionDef,
	/// Centre of the box the crosshair must hit (default: the item's position).
	pub at:     Option<V3>,
	pub size:   V3
}

#[derive(Deserialize, Debug, Clone)]
pub enum ActionDef {
	/// Text on screen.
	Message(String),
	/// Show/hide the light with this name.
	ToggleLight(String),
	/// A story beat by name (see `story_action` in build.rs).
	Story(String)
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub enum Shape {
	Cuboid(V3),
	/// Radius (an icosphere).
	Sphere(f32),
	/// Radius, longitude and latitude segments: a smoother UV sphere.
	UvSphere(f32, u32, u32),
	/// Radius, height.
	Cylinder(f32, f32),
	/// Radius, height, sides: a low-poly cylinder (an octagonal stop sign is `Prism(0.37, 0.02, 8)`).
	Prism(f32, f32, u32),
	/// Width, height: a flat rectangle in the XY plane (turn it with `rot`: `(-90, 0, 0)` lies it down,
	/// facing up). Has tangents, for water and decals that use a normal map.
	Quad(f32, f32),
	/// Radius, segments: a flat disc in the XY plane, like `Quad`. Stretch it into an ellipse with `scale`.
	Disc(f32, u32),
	/// Three corners (in the item's own space): one flat triangle, for glass shards.
	Triangle(V3, V3, V3),
	/// A wedge filling the top of a side wall up to a sloping roof: `w` thick (x),
	/// `d` deep (z), rising `rise` from front (z = 0) to back (z = d). Textured with the material's tile.
	Gable {
		w:    f32,
		d:    f32,
		rise: f32
	}
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
	X,
	NegX,
	Z,
	NegZ
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Along {
	X,
	Z
}

/// An opening in a `HoledWall`, along the wall `u` range, `bottom`/`top` relative to the wall's lower y.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Hole {
	pub u:      R2,
	pub bottom: f32,
	pub top:    f32
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct PropBox {
	/// Half the footprint (x, z).
	pub half:   (f32, f32),
	pub height: f32
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub enum Item {
	/// A solid box with plain cuboid UVs (one texture per face).
	Solid {
		#[serde(default)]
		name: Option<String>,
		min:  V3,
		max:  V3,
		mat:  String
	},
	/// A solid box with the texture mapped in world space, so neighbours line up.
	Wall {
		#[serde(default)]
		name: Option<String>,
		min:  V3,
		max:  V3,
		mat:  String
	},
	/// An invisible collider.
	Invisible {
		#[serde(default)]
		name: Option<String>,
		min:  V3,
		max:  V3
	},
	/// A walkable ramp of thin invisible steps, rising from `low` to `high` along z, `x` wide.
	Slope {
		x:      R2,
		z_low:  f32,
		z_high: f32,
		y_low:  f32,
		y_high: f32
	},
	/// Steps: the footprint `min`/`max` (y: floor at min, top at max) rising along `dir`.
	Stairs {
		min:   V3,
		max:   V3,
		dir:   Dir,
		count: u32,
		mat:   String
	},
	/// A wall with openings: doors, windows. `along` is the wall's run axis, `u` its extent along it,
	/// `w` its thickness range on the other axis, `y` its height range.
	HoledWall {
		along: Along,
		u:     R2,
		w:     R2,
		y:     R2,
		holes: Vec<Hole>,
		mat:   String
	},
	/// A wall box cut in half through its thickness, each half with its own material: the room side painted,
	/// the outside bare. `along` is the run axis (as `HoledWall`); the thickness is the other one, so
	/// `along: X` cuts at the middle of z. `neg` is the half on the lower coordinate, `pos` the higher.
	SplitWall {
		along: Along,
		min:   V3,
		max:   V3,
		neg:   String,
		pos:   String
	},
	/// A floor or ceiling slab with an optional hole `(x0, z0, x1, z1)`.
	Slab {
		x:    R2,
		z:    R2,
		y:    R2,
		#[serde(default)]
		hole: Option<(f32, f32, f32, f32)>,
		mat:  String
	},
	/// A box with no collision, any rotation (degrees about x, y, z), texture in its own space.
	Piece {
		#[serde(default)]
		name: Option<String>,
		at:   V3,
		size: V3,
		#[serde(default = "zero3")]
		rot:  V3,
		mat:  String,
		#[serde(default = "zero3")]
		uv:   V3
	},
	/// A mesh with no collision, optionally interactable.
	Deco {
		#[serde(default)]
		name:     Option<String>,
		shape:    Shape,
		at:       V3,
		#[serde(default = "zero3")]
		rot:      V3,
		/// Stretch along x, y, z (default 1): an ellipse out of a `Disc`.
		#[serde(default = "ones")]
		scale:    V3,
		mat:      String,
		#[serde(default)]
		interact: Option<InteractDef>
	},
	/// A rod (rebar, pipe, wire) between two points.
	Rod {
		a:      V3,
		b:      V3,
		radius: f32,
		mat:    String
	},
	/// A bent rod through several points.
	Polyline {
		pts:    Vec<V3>,
		radius: f32,
		mat:    String
	},
	/// A scanned model (`"bed"` means `models/bed/bed.gltf`) with an optional collider.
	Prop {
		#[serde(default)]
		name:     Option<String>,
		model:    String,
		at:       V3,
		#[serde(default)]
		yaw:      f32,
		#[serde(default = "one")]
		scale:    f32,
		#[serde(default)]
		collider: Option<PropBox>,
		/// Makes it shovable (like the wheelchairs): footprint half size and height.
		#[serde(default)]
		push:     Option<PropBox>
	},
	Point {
		#[serde(default)]
		name:      Option<String>,
		at:        V3,
		color:     V3,
		intensity: f32,
		#[serde(default = "default_range")]
		range:     f32,
		#[serde(default)]
		shadows:   bool,
		/// Starts switched off (for a `ToggleLight`).
		#[serde(default)]
		hidden:    bool
	},
	Spot {
		#[serde(default)]
		name:      Option<String>,
		at:        V3,
		look_at:   V3,
		color:     V3,
		intensity: f32,
		#[serde(default = "default_range")]
		range:     f32,
		/// Degrees.
		inner:     f32,
		outer:     f32,
		#[serde(default)]
		shadows:   bool,
		#[serde(default)]
		hidden:    bool
	},
	/// An entity at a point that its `children` hang off (they use local coordinates; no colliders).
	/// Rust hooks find it by `name` (e.g. a door hinge).
	Node {
		name:     String,
		at:       V3,
		#[serde(default = "zero3")]
		rot:      V3,
		#[serde(default)]
		interact: Option<InteractDef>,
		#[serde(default)]
		children: Vec<Item>
	},
	/// Block letters made of little bars on a wall facing -Z (read from the north), like the hospital's
	/// sign. `at` is the centre of the text, `px` the size of one font pixel (a letter is 5 by 7 of them,
	/// letters 6 apart), `depth` how far the bars stick out. `skip` lists letters (counting from 0, spaces
	/// included) that fell off; `tilt` maps a letter to the degrees it hangs from its top-left fixing.
	/// Letters: A C E G H I L M N O P R S T Y and `.`; anything else is left blank. Visual only.
	Text {
		text:  String,
		at:    V3,
		px:    f32,
		depth: f32,
		mat:   String,
		#[serde(default)]
		skip:  Vec<u32>,
		#[serde(default)]
		tilt:  BTreeMap<u32, f32>
	},
	/// One mesh of a model file placed on its own (no collider): `mesh` and `material` are the
	/// indices inside `models/<model>/<model>.gltf`. For models whose parts are assembled by hand
	/// (a car body and its wheels); a whole model is a `Prop`.
	Part {
		#[serde(default)]
		name:      Option<String>,
		model:     String,
		mesh:      u32,
		material:  u32,
		/// Which primitive of the mesh (a mesh with two materials has two).
		#[serde(default)]
		primitive: u32,
		/// Cast a shadow (thin things like wires and braces turn it off).
		#[serde(default = "yes")]
		shadow:    bool,
		at:        V3,
		#[serde(default = "zero3")]
		rot:       V3,
		#[serde(default = "one")]
		scale:     f32
	},
	/// Builds nothing: records a labelled spot for Rust (`Built::marks`), like a vehicle that the
	/// vegetation must keep clear of. `yaw` in degrees, `size` the object's rough extent.
	Mark {
		tag:  String,
		at:   V3,
		#[serde(default)]
		yaw:  f32,
		#[serde(default = "zero3")]
		size: V3
	},
	/// Items grouped under one offset/rotation/mirror/repeat.
	Group {
		#[serde(default)]
		name:   Option<String>,
		#[serde(default = "zero3")]
		at:     V3,
		#[serde(default)]
		yaw:    f32,
		#[serde(default)]
		mirror: Mirror,
		#[serde(default)]
		repeat: Option<Repeat>,
		items:  Vec<Item>
	},
	/// An instance of a named prefab.
	Use {
		prefab: String,
		#[serde(default)]
		name:   Option<String>,
		#[serde(default = "zero3")]
		at:     V3,
		#[serde(default)]
		yaw:    f32,
		#[serde(default)]
		mirror: Mirror,
		#[serde(default)]
		repeat: Option<Repeat>
	},
	/// Another file's items, placed like a `Use`. Paths are relative to this file.
	Include {
		file:   String,
		#[serde(default)]
		name:   Option<String>,
		#[serde(default = "zero3")]
		at:     V3,
		#[serde(default)]
		yaw:    f32,
		#[serde(default)]
		mirror: Mirror,
		#[serde(default)]
		repeat: Option<Repeat>
	}
}

impl Item {
	/// The variant's name, for error paths.
	pub fn kind(&self) -> &'static str {
		match self {
			Item::Solid { .. } => "Solid",
			Item::Wall { .. } => "Wall",
			Item::Invisible { .. } => "Invisible",
			Item::Slope { .. } => "Slope",
			Item::Stairs { .. } => "Stairs",
			Item::HoledWall { .. } => "HoledWall",
			Item::SplitWall { .. } => "SplitWall",
			Item::Slab { .. } => "Slab",
			Item::Piece { .. } => "Piece",
			Item::Deco { .. } => "Deco",
			Item::Rod { .. } => "Rod",
			Item::Polyline { .. } => "Polyline",
			Item::Prop { .. } => "Prop",
			Item::Point { .. } => "Point",
			Item::Spot { .. } => "Spot",
			Item::Node { .. } => "Node",
			Item::Text { .. } => "Text",
			Item::Part { .. } => "Part",
			Item::Mark { .. } => "Mark",
			Item::Group { .. } => "Group",
			Item::Use { .. } => "Use",
			Item::Include { .. } => "Include"
		}
	}

	pub fn name(&self) -> Option<&str> {
		match self {
			Item::Solid { name, .. }
			| Item::Wall { name, .. }
			| Item::Invisible { name, .. }
			| Item::Piece { name, .. }
			| Item::Deco { name, .. }
			| Item::Prop { name, .. }
			| Item::Part { name, .. }
			| Item::Point { name, .. }
			| Item::Spot { name, .. }
			| Item::Group { name, .. }
			| Item::Use { name, .. }
			| Item::Include { name, .. } => name.as_deref(),
			Item::Node { name, .. } => Some(name),
			_ => None
		}
	}

	/// Does this item (or anything inside it) make a collider?
	pub fn collides(&self) -> bool {
		match self {
			Item::Solid { .. }
			| Item::Wall { .. }
			| Item::Invisible { .. }
			| Item::Slope { .. }
			| Item::Stairs { .. }
			| Item::HoledWall { .. }
			| Item::SplitWall { .. }
			| Item::Slab { .. } => true,
			Item::Prop { collider, .. } => collider.is_some(),
			Item::Group { items, .. } => items.iter().any(Item::collides),
			_ => false
		}
	}
}

pub fn count_of(r: &Option<Repeat>) -> u32 {
	r.as_ref().map(|r| r.count).unwrap_or(one_count())
}
