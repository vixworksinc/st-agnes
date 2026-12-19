//! Shared world plumbing: colliders, the map switch and the mesh/collider builder
//! the maps use. The maps themselves live in `src/maps/`.

use bevy::{
	asset::RenderAssetUsages,
	prelude::*,
	render::mesh::{Indices, PrimitiveTopology}
};

use crate::{maps, player::spawn_camera};

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Colliders>().add_systems(
			Startup,
			(
				maps::test::build.run_if(|m: Res<MapChoice>| *m == MapChoice::Test),
				custom_map.run_if(|m: Res<MapChoice>| *m == MapChoice::Custom),
				maps::abandoned::build.run_if(|m: Res<MapChoice>| *m == MapChoice::Abandoned),
				maps::school::build.run_if(|m: Res<MapChoice>| *m == MapChoice::School),
				maps::mall::build.run_if(|m: Res<MapChoice>| *m == MapChoice::Mall)
			)
				.after(spawn_camera)
		);
		maps::abandoned::plugin(app);
		if maps::data::WatchPlugin::wanted() {
			let dir = match (*app.world().resource::<MapChoice>(), maps::data::map_arg()) {
				(MapChoice::Custom, Some(file)) => file.parent().map(|p| p.to_path_buf()).unwrap_or_default(),
				_ => maps::data::maps_dir()
			};
			app.add_plugins(maps::data::WatchPlugin { dir });
		}
	}
}

/// `--map <file>`: any map file, built like the test level.
#[allow(clippy::too_many_arguments)]
fn custom_map(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut colliders: ResMut<Colliders>,
	mut player: ResMut<crate::player::Player>,
	cam: Query<Entity, With<crate::player::WorldCamera>>,
	assets: Res<AssetServer>
) {
	let Some(path) = maps::data::map_arg() else { return };
	maps::data::build_level(
		&mut commands,
		&mut meshes,
		&mut mats,
		&mut images,
		&mut colliders,
		&mut player,
		&cam,
		&assets,
		&path
	);
}

/// Which map to load. `cargo run --release -- --test` for the grey test level,
/// `--map <file.ron>` for any map file.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapChoice {
	Test,
	Custom,
	Abandoned,
	/// Holloway High (maps/school).
	School,
	/// Wintergrove Mall (maps/mall).
	Mall
}

impl MapChoice {
	/// One of the game's own levels: guards, files and all.
	pub fn haunted(&self) -> bool {
		matches!(self, MapChoice::Abandoned | MapChoice::School | MapChoice::Mall)
	}
}

/// Runs on the game's own levels, whichever it is.
pub fn haunted(map: Res<MapChoice>) -> bool {
	map.haunted()
}

static SCHOOL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static MALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Is the level the mall?
pub fn mall() -> bool {
	MALL.load(std::sync::atomic::Ordering::Relaxed)
}

/// Is it one of the levels where you go round picking eight things up (not the hospital)?
pub fn pages() -> bool {
	school() || mall()
}

/// Is the level the school? (For code that has no `MapChoice` at hand.)
pub fn school() -> bool {
	SCHOOL.load(std::sync::atomic::Ordering::Relaxed)
}

/// Keep `school()` in step with the map that's about to be built.
pub fn note_level(map: MapChoice) {
	SCHOOL.store(map == MapChoice::School, std::sync::atomic::Ordering::Relaxed);
	MALL.store(map == MapChoice::Mall, std::sync::atomic::Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
	pub min: Vec3,
	pub max: Vec3
}

impl Aabb {
	pub fn new(
		min: Vec3,
		max: Vec3
	) -> Self {
		Self {
			min: min.min(max),
			max: min.max(max)
		}
	}

	pub fn from_center_size(
		center: Vec3,
		size: Vec3
	) -> Self {
		Self {
			min: center - size * 0.5,
			max: center + size * 0.5
		}
	}

	/// Strict overlap: touching faces do not count, so standing on a floor is not a hit.
	pub fn intersects(
		&self,
		o: &Aabb
	) -> bool {
		self.min.x < o.max.x
			&& self.max.x > o.min.x
			&& self.min.y < o.max.y
			&& self.max.y > o.min.y
			&& self.min.z < o.max.z
			&& self.max.z > o.min.z
	}

	pub fn contains(
		&self,
		p: Vec3
	) -> bool {
		p.cmpge(self.min).all() && p.cmple(self.max).all()
	}

	/// Distance along the ray to the box, if it is hit.
	pub fn ray(
		&self,
		origin: Vec3,
		dir: Vec3
	) -> Option<f32> {
		let inv = dir.recip();
		let t1 = (self.min - origin) * inv;
		let t2 = (self.max - origin) * inv;
		let tmin = t1.min(t2).max_element();
		let tmax = t1.max(t2).min_element();
		(tmax >= tmin.max(0.0)).then_some(tmin.max(0.0))
	}
}

/// Ladders you can climb: while inside one, W climbs and S goes down.
#[derive(Resource, Default)]
pub struct Ladders(pub Vec<Aabb>);

/// Every solid box in the world, for player collision and interaction line-of-sight.
#[derive(Resource, Default)]
pub struct Colliders(pub Vec<Aabb>);

/// A material plus how many meters one repeat of its texture covers.
#[derive(Clone)]
pub struct Mat {
	pub handle: Handle<StandardMaterial>,
	pub tile:   f32
}

pub struct Builder<'a, 'w, 's> {
	pub commands:  &'a mut Commands<'w, 's>,
	pub meshes:    &'a mut Assets<Mesh>,
	pub colliders: &'a mut Vec<Aabb>
}

impl Builder<'_, '_, '_> {
	/// A solid box given by its min and max corners (plain Bevy cuboid UVs).
	pub fn solid(
		&mut self,
		min: Vec3,
		max: Vec3,
		mat: &Handle<StandardMaterial>
	) -> Entity {
		let size = max - min;
		let center = (min + max) * 0.5;
		self.colliders.push(Aabb { min, max });
		self.deco(Cuboid::from_size(size).into(), mat, Transform::from_translation(center))
	}

	/// A solid box whose texture is mapped in world space, so neighbouring
	/// boxes (wall pieces around a window) line up seamlessly.
	pub fn wall(
		&mut self,
		min: Vec3,
		max: Vec3,
		mat: &Mat
	) -> Entity {
		let (min, max) = (min.min(max), min.max(max));
		let center = (min + max) * 0.5;
		self.colliders.push(Aabb { min, max });
		let mesh = box_mesh(max - min, center, 1.0 / mat.tile);
		self.deco(mesh, &mat.handle, Transform::from_translation(center))
	}

	/// A box with no collision, any rotation, texture mapped in its own space.
	pub fn piece(
		&mut self,
		center: Vec3,
		size: Vec3,
		rot: Quat,
		mat: &Mat,
		uv_offset: Vec3
	) -> Entity {
		let mesh = box_mesh(size, uv_offset, 1.0 / mat.tile);
		self.deco(
			mesh,
			&mat.handle,
			Transform::from_translation(center).with_rotation(rot)
		)
	}

	/// A mesh with no collision.
	pub fn deco(
		&mut self,
		mesh: Mesh,
		mat: &Handle<StandardMaterial>,
		t: Transform
	) -> Entity {
		self.commands
			.spawn((Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(mat.clone()), t))
			.id()
	}

	/// An invisible collider.
	pub fn invisible(
		&mut self,
		min: Vec3,
		max: Vec3
	) {
		self.colliders.push(Aabb::new(min, max));
	}

	/// A rod (rebar, pipe, wire, chain) between two points.
	pub fn rod(
		&mut self,
		a: Vec3,
		b: Vec3,
		radius: f32,
		mat: &Handle<StandardMaterial>
	) -> Entity {
		let len = (b - a).length().max(0.001);
		let dir = (b - a) / len;
		self.deco(
			Cylinder::new(radius, len).mesh().resolution(8).into(),
			mat,
			Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
		)
	}

	/// A bent rod through several points.
	pub fn polyline(
		&mut self,
		pts: &[Vec3],
		radius: f32,
		mat: &Handle<StandardMaterial>
	) {
		for w in pts.windows(2) {
			self.rod(w[0], w[1], radius, mat);
		}
	}

	/// Walkable slope made of thin invisible steps, rising from `low` to `high`
	/// along z, `x0..x1` wide.
	pub fn slope_z(
		&mut self,
		x0: f32,
		x1: f32,
		z_low: f32,
		z_high: f32,
		y_low: f32,
		y_high: f32
	) {
		let slices = (((y_high - y_low) / 0.08).ceil() as i32).max(1);
		for k in 0..slices {
			let f = (k as f32 + 0.5) / slices as f32;
			let top = y_low + (y_high - y_low) * (k + 1) as f32 / slices as f32;
			let z_start = z_low + (z_high - z_low) * f;
			self.invisible(Vec3::new(x0, y_low - 0.5, z_start), Vec3::new(x1, top, z_high));
		}
	}
}

/// A box mesh with tangents and UVs in meters * `uv_per_m`, offset by `uv_origin`
/// (pass the box's world centre to make neighbouring boxes line up). Side faces
/// have V running down, so vertical streaks in textures drip downward.
pub fn box_mesh(
	size: Vec3,
	uv_origin: Vec3,
	uv_per_m: f32
) -> Mesh {
	let h = size * 0.5;
	let faces = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y, Vec3::NEG_Y];
	let mut pos = Vec::with_capacity(24);
	let mut nor = Vec::with_capacity(24);
	let mut uv = Vec::with_capacity(24);
	let mut tan = Vec::with_capacity(24);
	let mut idx = Vec::with_capacity(36);
	for n in faces {
		let (u, v) = if n.y.abs() > 0.5 {
			let u = Vec3::X;
			(u, n.cross(u))
		} else {
			let v = Vec3::NEG_Y;
			(v.cross(n), v)
		};
		let base = pos.len() as u32;
		let hu = (u * h).length();
		let hv = (v * h).length();
		let c = n * (n * h).length();
		for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
			let p = c + u * hu * su + v * hv * sv;
			let w = p + uv_origin;
			pos.push(p.to_array());
			nor.push(n.to_array());
			uv.push([w.dot(u) * uv_per_m, w.dot(v) * uv_per_m]);
			tan.push([u.x, u.y, u.z, 1.0]);
		}
		idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
	}
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
		.with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
		.with_inserted_indices(Indices::U32(idx))
}
