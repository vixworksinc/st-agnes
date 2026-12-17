//! Building things: the tall man himself (primitives under a joint rig, like the other
//! creatures) and where the eight pages go (found by casting rays at the real walls,
//! so they always sit flat on a wall face that is really there).

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::{logic::PAGES, pages};
use crate::{
	characters::lathe,
	textures::Rng,
	world::{Aabb, Colliders}
};

type Mat = Handle<StandardMaterial>;

// ---- the figure ---------------------------------------------------------------------

/// The root of the figure (feet at the origin, facing -Z).
#[derive(Component)]
pub struct Figure;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bit {
	Spine,
	Shoulder,
	Elbow,
	Neck,
	Head
}

/// A joint of the figure, posed by `systems::pose`.
#[derive(Component)]
pub struct Joint {
	pub bit:  Bit,
	pub side: usize
}

pub const HIP: f32 = 1.3;
pub const TORSO: f32 = 0.92;
pub const UPPER: f32 = 0.78;
pub const FORE: f32 = 0.84;
/// Total height (m), about.
pub const HEIGHT: f32 = HIP + TORSO + 0.14 + 0.36;

/// Build him under `root`: a black suit, white shirt and black tie, a pale blank head,
/// arms that hang a little too far and legs a little too long.
pub fn figure(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	root: Entity
) {
	let mut mat = |c: Color, rough: f32, emissive: LinearRgba| {
		mats.add(StandardMaterial {
			base_color: c,
			perceptual_roughness: rough,
			emissive,
			..default()
		})
	};
	let suit: Mat = mat(Color::srgb(0.012, 0.012, 0.015), 0.85, LinearRgba::BLACK);
	let shirt: Mat = mat(Color::srgb(0.62, 0.62, 0.6), 0.9, LinearRgba::BLACK);
	let tie: Mat = mat(Color::srgb(0.004, 0.004, 0.005), 0.5, LinearRgba::BLACK);
	// A faint glow in the face: a pale blank oval seen across the dark.
	let skin: Mat = mat(Color::srgb(0.8, 0.79, 0.75), 0.55, LinearRgba::rgb(0.12, 0.12, 0.11));
	let joint = |commands: &mut Commands, parent: Entity, bit: Bit, side: usize, t: Transform| {
		let e = commands.spawn((Joint { bit, side }, t, Visibility::default())).id();
		commands.entity(parent).add_child(e);
		e
	};
	let mut part = |commands: &mut Commands, parent: Entity, mesh: Mesh, m: &Mat, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t))
			.id();
		commands.entity(parent).add_child(e);
	};
	let pelvis = commands
		.spawn((Transform::from_xyz(0.0, HIP, 0.0), Visibility::default()))
		.id();
	commands.entity(root).add_child(pelvis);
	part(
		commands,
		pelvis,
		lathe(
			&[(-0.12, 0.05, 0.05, 0.0), (0.0, 0.18, 0.11, 0.0), (0.1, 0.17, 0.1, 0.0)],
			14
		),
		&suit,
		Transform::IDENTITY
	);
	// Legs: long thin trousers, black shoes.
	for sx in [-0.095f32, 0.095] {
		part(
			commands,
			pelvis,
			Cylinder::new(0.062, HIP - 0.06).into(),
			&suit,
			Transform::from_xyz(sx, -(HIP - 0.06) * 0.5, 0.0)
		);
		part(
			commands,
			pelvis,
			Cuboid::new(0.1, 0.07, 0.3).into(),
			&tie,
			Transform::from_xyz(sx, -HIP + 0.035, -0.07)
		);
	}
	let spine = joint(commands, pelvis, Bit::Spine, 0, Transform::IDENTITY);
	// The jacket: a long narrow body, widest at the shoulders.
	let profile: Vec<(f32, f32, f32, f32)> = (0..=8)
		.map(|i| {
			let t = i as f32 / 8.0;
			let w = 0.15 + 0.07 * (t * PI * 0.55).sin() * t.powf(0.6);
			(TORSO * t, w, 0.1 + 0.015 * t, 0.0)
		})
		.collect();
	part(commands, spine, lathe(&profile, 16), &suit, Transform::IDENTITY);
	// White shirt in the V of the jacket, and the tie down it.
	part(
		commands,
		spine,
		Cuboid::new(0.1, 0.5, 0.01).into(),
		&shirt,
		Transform::from_xyz(0.0, TORSO - 0.3, -0.108)
	);
	part(
		commands,
		spine,
		Cuboid::new(0.034, 0.46, 0.012).into(),
		&tie,
		Transform::from_xyz(0.0, TORSO - 0.31, -0.116)
	);
	part(
		commands,
		spine,
		Cuboid::new(0.05, 0.05, 0.016).into(),
		&tie,
		Transform::from_xyz(0.0, TORSO - 0.1, -0.117)
	);
	for (side, sx) in [(0usize, -0.225f32), (1, 0.225)] {
		let shoulder = joint(
			commands,
			spine,
			Bit::Shoulder,
			side,
			Transform::from_xyz(sx, TORSO - 0.06, 0.0)
		);
		part(
			commands,
			shoulder,
			Cylinder::new(0.046, UPPER).into(),
			&suit,
			Transform::from_xyz(0.0, -UPPER * 0.5, 0.0)
		);
		let elbow = joint(
			commands,
			shoulder,
			Bit::Elbow,
			side,
			Transform::from_xyz(0.0, -UPPER, 0.0)
		);
		part(
			commands,
			elbow,
			Cylinder::new(0.038, FORE).into(),
			&suit,
			Transform::from_xyz(0.0, -FORE * 0.5, 0.0)
		);
		// A long pale hand with long fingers.
		part(
			commands,
			elbow,
			Cuboid::new(0.06, 0.2, 0.025).into(),
			&skin,
			Transform::from_xyz(0.0, -FORE - 0.08, 0.0)
		);
	}
	let neck = joint(commands, spine, Bit::Neck, 0, Transform::from_xyz(0.0, TORSO, 0.0));
	part(
		commands,
		neck,
		Cylinder::new(0.045, 0.2).into(),
		&skin,
		Transform::from_xyz(0.0, 0.06, 0.0)
	);
	let head = joint(commands, neck, Bit::Head, 0, Transform::from_xyz(0.0, 0.12, 0.0));
	// An egg with nothing on it.
	part(
		commands,
		head,
		lathe(
			&[
				(0.0, 0.02, 0.02, 0.0),
				(0.04, 0.085, 0.09, 0.0),
				(0.12, 0.125, 0.135, 0.0),
				(0.22, 0.14, 0.15, 0.0),
				(0.31, 0.115, 0.125, 0.0),
				(0.355, 0.06, 0.065, 0.0),
				(0.372, 0.0, 0.0, 0.0)
			],
			20
		),
		&skin,
		Transform::IDENTITY
	);
}

// ---- walls ----------------------------------------------------------------------------

/// Cast from `from` along `dir` (a unit axis) and return where the nearest solid face
/// is and the normal pointing back at the caster. `max` is the farthest to look.
pub fn snap_to_wall(
	cols: &[Aabb],
	from: Vec3,
	dir: Vec3,
	max: f32
) -> Option<(Vec3, Vec3)> {
	let d = cols
		.iter()
		.filter_map(|c| c.ray(from, dir))
		.min_by(|a, b| a.total_cmp(b))?;
	(d <= max).then(|| (from + dir * d, -dir))
}

/// A wall face that is flat and unbroken for 0.4 m around the point (no door, window
/// or corner right there).
pub fn flat_here(
	cols: &[Aabb],
	from: Vec3,
	dir: Vec3,
	hit: f32
) -> bool {
	let side = dir.cross(Vec3::Y).normalize_or_zero();
	[side * 0.2, -side * 0.2, Vec3::Y * 0.2, -Vec3::Y * 0.2]
		.iter()
		.all(|o| {
			cols.iter()
				.filter_map(|c| c.ray(from + *o, dir))
				.min_by(|a, b| a.total_cmp(b))
				.is_some_and(|d| (d - hit).abs() < 0.03)
		})
}

/// Where in a room a page goes: a flat bit of wall at `height` above the floor, found
/// with seeded random tries. The wall must belong to the room (within 0.4 m of it).
pub fn room_spot(
	cols: &[Aabb],
	room: &Aabb,
	floor: f32,
	height: f32,
	seed: u64
) -> Option<(Vec3, Vec3)> {
	let mut rng = Rng::new(seed);
	let dirs = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];
	let grown = Aabb::new(room.min - Vec3::splat(0.45), room.max + Vec3::splat(0.45));
	for _ in 0..160 {
		let from = Vec3::new(
			rng.range(room.min.x + 0.8, (room.max.x - 0.8).max(room.min.x + 0.9)),
			floor + height,
			rng.range(room.min.z + 0.8, (room.max.z - 0.8).max(room.min.z + 0.9))
		);
		let dir = dirs[rng.below(4)];
		let Some((hit, normal)) = snap_to_wall(cols, from, dir, 12.0) else {
			continue;
		};
		let d = from.distance(hit);
		if d < 0.7 || !grown.contains(hit) || !flat_here(cols, from, dir, d) {
			continue;
		}
		return Some((hit, normal));
	}
	None
}

// ---- pages ----------------------------------------------------------------------------

/// A page lying in the world.
#[derive(Component)]
pub struct Page {
	pub index:  usize,
	/// Where the crosshair must hit to take it.
	pub bounds: Aabb,
	pub taken:  bool
}

/// The page's own paper (fixed seed: the same eight pages every run).
pub const PAGE_SEED: u64 = 0x51E4_DE2;

/// Put page `index` on a wall face at `at` (normal `normal`, a unit horizontal vector).
pub fn spawn_page(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	index: usize,
	at: Vec3,
	normal: Vec3
) -> Entity {
	let tex = images.add(pages::image(index, PAGE_SEED));
	let m = mats.add(StandardMaterial {
		base_color_texture: Some(tex),
		perceptual_roughness: 0.95,
		reflectance: 0.05,
		// A hair of its own light: paper pale enough to catch an eye at the edge of the beam.
		emissive: LinearRgba::rgb(0.012, 0.012, 0.011),
		..default()
	});
	let mut rng = Rng::new(PAGE_SEED ^ index as u64);
	let yaw = normal.x.atan2(normal.z);
	let roll = rng.range(-0.07, 0.07);
	let pos = at + normal * 0.004;
	commands
		.spawn((
			Page {
				index,
				bounds: Aabb::from_center_size(at + normal * 0.1, Vec3::new(0.5, 0.5, 0.5)),
				taken: false
			},
			Mesh3d(meshes.add(Cuboid::new(0.21, 0.297, 0.004))),
			MeshMaterial3d(m),
			Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll)),
			Visibility::default()
		))
		.id()
}

/// A rusted grille bolted over a page: the page is "behind the vent cover".
pub fn vent_cover(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	at: Vec3,
	normal: Vec3
) {
	let m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.2, 0.12, 0.08),
		metallic: 0.6,
		perceptual_roughness: 0.6,
		..default()
	});
	let root = commands
		.spawn((
			Transform::from_translation(at + normal * 0.035)
				.with_rotation(Quat::from_rotation_y(normal.x.atan2(normal.z))),
			Visibility::default()
		))
		.id();
	let mut bar = |size: Vec3, off: Vec3| {
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
				MeshMaterial3d(m.clone()),
				Transform::from_translation(off)
			))
			.id();
		commands.entity(root).add_child(e);
	};
	for k in -3..=3 {
		bar(Vec3::new(0.42, 0.018, 0.012), Vec3::new(0.0, k as f32 * 0.055, 0.0));
	}
	for sx in [-0.21f32, 0.21] {
		bar(Vec3::new(0.025, 0.4, 0.02), Vec3::new(sx, 0.0, 0.0));
	}
	for sy in [-0.2f32, 0.2] {
		bar(Vec3::new(0.44, 0.025, 0.02), Vec3::new(0.0, sy, 0.0));
	}
}

/// A bare, dead tree for the woods page; the page is nailed to the side facing `toward`.
pub fn dead_tree(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	at: Vec3,
	toward: Vec3
) -> (Vec3, Vec3) {
	let bark = mats.add(StandardMaterial {
		base_color: Color::srgb(0.07, 0.06, 0.05),
		perceptual_roughness: 1.0,
		..default()
	});
	let r = 0.2;
	let root = commands
		.spawn((Transform::from_translation(at), Visibility::default()))
		.id();
	let mut add = |mesh: Mesh, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(bark.clone()), t))
			.id();
		commands.entity(root).add_child(e);
	};
	add(Cylinder::new(r, 5.2).into(), Transform::from_xyz(0.0, 2.6, 0.0));
	for (i, (h, a, len)) in [
		(3.4f32, 0.5f32, 1.6f32),
		(4.1, 2.4, 1.3),
		(4.7, 4.3, 1.0),
		(2.8, 3.6, 1.2)
	]
	.into_iter()
	.enumerate()
	{
		let dir = Vec3::new(a.cos(), 0.7, a.sin()).normalize();
		add(
			Cylinder::new(0.045 - 0.005 * i as f32, len).into(),
			Transform::from_translation(Vec3::new(0.0, h, 0.0) + dir * len * 0.5)
				.with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
		);
	}
	let out = Vec3::new(toward.x - at.x, 0.0, toward.z - at.z).normalize_or(Vec3::Z);
	// Axis-aligned for the page (it faces along z or x): snap to the dominant axis.
	let n = if out.x.abs() > out.z.abs() {
		Vec3::new(out.x.signum(), 0.0, 0.0)
	} else {
		Vec3::new(0.0, 0.0, out.z.signum())
	};
	(at + Vec3::Y * 1.55 + n * r, n)
}

/// Candidate trunk positions in the woods, tried in order: the first that is clear wins.
pub const WOODS: [(f32, f32); 8] = [
	(-34.0, 46.0),
	(-8.0, 52.0),
	(22.0, 44.0),
	(-58.0, 34.0),
	(40.0, 22.0),
	(-70.0, 12.0),
	(36.0, -30.0),
	(-20.0, 70.0)
];

/// The first clear woods spot.
pub fn woods_spot(cols: &Colliders) -> Option<Vec3> {
	WOODS
		.iter()
		.map(|(x, z)| Vec3::new(*x, 0.0, *z))
		.find(|p| super::logic::fits(&cols.0, *p) && super::logic::fits(&cols.0, *p + Vec3::new(0.0, 0.0, 0.7)))
}

/// Which rooms hold which pages, how high, and what the fix-up is.
/// (page, room, height above the floor)
pub const ROOMS: [(usize, &str, f32); 4] = [
	// Behind a vent cover in the basement.
	(3, "Boiler room", 0.45),
	// A ward bed: at the bedside, a little above the mattress.
	(4, "Ward B", 0.85),
	// By the roof access, up top.
	(5, "Staff quarters", 1.5),
	// The generator in the plant room.
	(6, "Plant room", 1.1)
];

/// Fixed wall casts: (page, from, direction). The shed's west wall and the wreck's flank.
pub const CASTS: [(usize, Vec3, Vec3); 2] = [
	(0, Vec3::new(-22.0, 1.5, 25.8), Vec3::NEG_X),
	(1, Vec3::new(-56.8, 0.95, -55.3), Vec3::NEG_X)
];

/// Floor y of a room from its box (rooms sit 0.5 m below their floor surface).
pub fn floor_of(room: &Aabb) -> f32 {
	room.min.y + 0.5
}

/// The backrooms page: a floor cell far from the spawn with a wall beside it.
pub fn backrooms_cast(level: &crate::backrooms::Level) -> Option<(Vec3, Vec3)> {
	use crate::backrooms::gen::{Tile, H, W};
	let maze = &level.maze;
	let dist = maze.distances(maze.spawn);
	let mut best: Option<(usize, (usize, usize), Vec3)> = None;
	for y in 1..H - 1 {
		for x in 1..W - 1 {
			let d = dist[y * W + x];
			if d == usize::MAX || maze.at(x, y) != Tile::Floor {
				continue;
			}
			for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
				let (nx, ny) = ((x as i32 + dx) as usize, (y as i32 + dy) as usize);
				if maze.at(nx, ny) == Tile::Solid && best.is_none_or(|b| d > b.0) {
					best = Some((d, (x, y), Vec3::new(dx as f32, 0.0, dy as f32)));
				}
			}
		}
	}
	let (_, (x, y), dir) = best?;
	let from = level.cell_pos(x, y) + Vec3::Y * 1.3;
	Some((from, dir))
}

#[allow(dead_code)]
const _: () = assert!(PAGES == 8 && FRAC_PI_2 > 0.0);

#[cfg(test)]
mod tests {
	use super::*;

	fn wall_x(x: f32) -> Aabb {
		Aabb::new(Vec3::new(x, 0.0, -5.0), Vec3::new(x + 0.2, 4.0, 5.0))
	}

	#[test]
	fn a_ray_finds_the_face_and_its_normal() {
		let (hit, n) = snap_to_wall(&[wall_x(3.0)], Vec3::new(0.0, 1.5, 0.0), Vec3::X, 10.0).unwrap();
		assert!((hit.x - 3.0).abs() < 1e-4 && n == Vec3::NEG_X);
		assert!(snap_to_wall(&[wall_x(30.0)], Vec3::new(0.0, 1.5, 0.0), Vec3::X, 10.0).is_none());
	}

	#[test]
	fn a_doorway_is_not_flat_wall() {
		// Two wall pieces with a 0.6 m gap between z -0.3 and 0.3.
		let a = Aabb::new(Vec3::new(3.0, 0.0, -5.0), Vec3::new(3.2, 4.0, -0.3));
		let b = Aabb::new(Vec3::new(3.0, 0.0, 0.3), Vec3::new(3.2, 4.0, 5.0));
		let from = Vec3::new(0.0, 1.5, 0.0);
		assert!(!flat_here(&[a, b], from, Vec3::X, 3.0));
		assert!(flat_here(&[wall_x(3.0)], from, Vec3::X, 3.0));
	}

	#[test]
	fn a_room_spot_is_on_the_rooms_own_wall_and_deterministic() {
		let room = Aabb::new(Vec3::new(0.0, -0.5, 0.0), Vec3::new(8.0, 4.0, 6.0));
		let walls = [
			Aabb::new(Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.0, 4.0, 6.3)),
			Aabb::new(Vec3::new(8.0, 0.0, -0.3), Vec3::new(8.3, 4.0, 6.3)),
			Aabb::new(Vec3::new(-0.3, 0.0, -0.3), Vec3::new(8.3, 4.0, 0.0)),
			Aabb::new(Vec3::new(-0.3, 0.0, 6.0), Vec3::new(8.3, 4.0, 6.3))
		];
		let a = room_spot(&walls, &room, 0.0, 1.2, 9).unwrap();
		assert_eq!(a, room_spot(&walls, &room, 0.0, 1.2, 9).unwrap());
		let (hit, n) = a;
		assert!(Aabb::new(room.min - Vec3::splat(0.5), room.max + Vec3::splat(0.5)).contains(hit));
		assert!((hit.y - 1.2).abs() < 1e-3 && n.y == 0.0 && (n.length() - 1.0).abs() < 1e-4);
		// A room with no walls has no spot.
		assert!(room_spot(&[], &room, 0.0, 1.2, 9).is_none());
	}

	#[test]
	fn the_figure_stands_two_and_a_half_metres_tall() {
		assert!((2.55..2.85).contains(&HEIGHT), "{HEIGHT}");
		// His hands hang below the knees' height line but above the floor.
		let hands = HIP + TORSO - 0.06 - UPPER - FORE - 0.18;
		assert!(hands > 0.15 && hands < 0.8, "{hands}");
	}

	#[test]
	fn every_page_has_exactly_one_home() {
		let mut homes = [0; PAGES];
		for (i, ..) in ROOMS {
			homes[i] += 1;
		}
		for (i, ..) in CASTS {
			homes[i] += 1;
		}
		homes[2] += 1; // the woods
		homes[7] += 1; // the backrooms
		assert!(homes.iter().all(|h| *h == 1), "{homes:?}");
	}

	#[test]
	fn a_woods_spot_is_clear_of_solids() {
		let blocker = Aabb::new(Vec3::new(-35.0, 0.0, 45.0), Vec3::new(-33.0, 3.0, 47.0));
		let cols = Colliders(vec![blocker]);
		let p = woods_spot(&cols).unwrap();
		assert_ne!((p.x, p.z), WOODS[0]);
		assert_eq!((p.x, p.z), WOODS[1]);
	}
}
