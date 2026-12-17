//! Everything the party and the trip put in the world: the three mushroom patches in the
//! woods, the little mirror ball behind the shed that starts the party ending, the dance
//! floor stage (far off the side of the map, like the backrooms), the disco ball with its
//! spotlights, the lasers, the table with the "disco dust", and the dancers' models.
//!
//! Where things are (all coordinates are world metres, y up, feet on the ground):
//!
//! * Mushroom patch 1, "the mossy clearing": the woods east of the building, (24, 0, 30).
//! * Mushroom patch 2, "behind the shed": (-26.5, 0, 27.5), in the damp by the shed's back wall.
//! * Mushroom patch 3, "the east edge": at the far end of the east tree line, (33, 0, 8).
//! * The mirror ball: next to patch 2, at (-24.5, 0, 29): press E on it to start the party.
//! * The stage: (3920, 0, -3000), inside the "backrooms" region so the woods' limit does not
//!   stop you walking, and nothing else is ever near it.

use bevy::{pbr::NotShadowCaster, prelude::*};

use crate::{
	characters::lathe,
	textures::Rng,
	world::{Aabb, Colliders}
};

/// The mushroom patches (see the module docs).
pub const PATCHES: [(Vec3, bool); 3] = [
	(Vec3::new(24.0, 0.0, 30.0), false),
	(Vec3::new(-26.5, 0.0, 27.5), true),
	(Vec3::new(33.0, 0.0, 8.0), false)
];
/// Where the mirror ball sits.
pub const BALL_SPOT: Vec3 = Vec3::new(-24.5, 0.0, 29.0);
/// The middle of the dance floor (the table stands here).
pub const STAGE: Vec3 = Vec3::new(3920.0, 0.0, -3000.0);
pub const HALF: f32 = 8.0;
pub const CEIL: f32 = 9.5;
pub const TILES: usize = 12;
pub const TILE: f32 = 1.4;
/// Height of the ball above the floor.
pub const BALL_Y: f32 = 7.2;

pub const PALETTE: [[f32; 3]; 8] = [
	[1.0, 0.1, 0.6],
	[0.1, 0.9, 1.0],
	[1.0, 0.9, 0.1],
	[0.4, 1.0, 0.2],
	[0.6, 0.2, 1.0],
	[1.0, 0.5, 0.1],
	[1.0, 0.1, 0.15],
	[0.2, 0.4, 1.0]
];

pub fn palette_color(i: usize) -> Color {
	let c = PALETTE[i % PALETTE.len()];
	Color::srgb(c[0], c[1], c[2])
}

/// Meshes and materials shared by everything here.
#[derive(Resource)]
pub struct Kit {
	pub tile:       Handle<Mesh>,
	pub tile_mats:  Vec<Handle<StandardMaterial>>,
	pub confetti:   Handle<Mesh>,
	pub balloon:    Handle<Mesh>,
	pub puff:       Handle<Mesh>,
	pub spark:      Handle<Mesh>,
	pub glow_mats:  Vec<Handle<StandardMaterial>>,
	pub smoke_mats: Vec<Handle<StandardMaterial>>,
	pub stem:       Handle<Mesh>,
	pub cap:        Handle<Mesh>,
	pub dot:        Handle<Mesh>,
	pub stem_mat:   Handle<StandardMaterial>,
	pub cap_red:    Handle<StandardMaterial>,
	pub cap_blue:   Handle<StandardMaterial>,
	pub dot_mat:    Handle<StandardMaterial>,
	pub white:      Handle<StandardMaterial>,
	pub dark:       Handle<StandardMaterial>,
	pub gold:       Handle<StandardMaterial>,
	pub hat:        Handle<Mesh>
}

pub fn make_kit(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let glow = |c: [f32; 3], k: f32, unlit: bool, alpha: f32| StandardMaterial {
		base_color: Color::srgba(c[0], c[1], c[2], alpha),
		emissive: LinearRgba::rgb(c[0] * k, c[1] * k, c[2] * k),
		unlit,
		alpha_mode: if alpha < 1.0 {
			AlphaMode::Blend
		} else {
			AlphaMode::Opaque
		},
		..default()
	};
	let tile_mats = PALETTE.iter().map(|c| mats.add(glow(*c, 7.0, false, 1.0))).collect();
	let glow_mats = PALETTE.iter().map(|c| mats.add(glow(*c, 30.0, true, 1.0))).collect();
	let smoke_mats = PALETTE.iter().map(|c| mats.add(glow(*c, 1.2, true, 0.07))).collect();
	let mut m = |c: Color, rough: f32, metal: f32, em: LinearRgba| {
		mats.add(StandardMaterial {
			base_color: c,
			perceptual_roughness: rough,
			metallic: metal,
			emissive: em,
			..default()
		})
	};
	let kit = Kit {
		tile: meshes.add(Cuboid::new(TILE * 0.96, 0.12, TILE * 0.96)),
		tile_mats,
		confetti: meshes.add(Cuboid::new(0.16, 0.01, 0.09)),
		balloon: meshes.add(Sphere::new(0.32).mesh().ico(2).unwrap()),
		puff: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
		spark: meshes.add(Cuboid::new(0.05, 0.05, 0.05)),
		glow_mats,
		smoke_mats,
		stem: meshes.add(lathe(
			&[
				(0.0, 0.05, 0.05, 0.0),
				(0.03, 0.045, 0.045, 0.0),
				(0.5, 0.032, 0.032, 0.0),
				(0.9, 0.04, 0.04, 0.0),
				(1.0, 0.045, 0.045, 0.0)
			],
			10
		)),
		cap: meshes.add(lathe(
			&[
				(0.0, 0.0, 0.0, 0.0),
				(0.02, 0.88, 0.88, 0.0),
				(0.08, 1.0, 1.0, 0.0),
				(0.2, 0.92, 0.92, 0.0),
				(0.34, 0.66, 0.66, 0.0),
				(0.44, 0.34, 0.34, 0.0),
				(0.48, 0.0, 0.0, 0.0)
			],
			14
		)),
		dot: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
		stem_mat: m(Color::srgb(0.9, 0.85, 0.75), 0.8, 0.0, LinearRgba::rgb(0.8, 0.7, 0.5)),
		cap_red: m(Color::srgb(0.9, 0.08, 0.06), 0.45, 0.0, LinearRgba::rgb(5.0, 0.25, 0.2)),
		cap_blue: m(Color::srgb(0.1, 0.4, 1.0), 0.4, 0.0, LinearRgba::rgb(0.6, 5.0, 14.0)),
		dot_mat: m(Color::WHITE, 0.6, 0.0, LinearRgba::rgb(6.0, 6.0, 6.0)),
		white: m(Color::srgb(0.98, 0.98, 1.0), 0.3, 0.0, LinearRgba::rgb(9.0, 9.0, 9.0)),
		dark: m(Color::srgb(0.02, 0.02, 0.03), 0.4, 0.0, LinearRgba::BLACK),
		gold: m(Color::srgb(1.0, 0.8, 0.2), 0.25, 1.0, LinearRgba::rgb(3.0, 2.0, 0.3)),
		hat: meshes.add(Cone {
			radius: 0.2,
			height: 0.5
		})
	};
	commands.insert_resource(kit);
}

/// A patch of mushrooms (the root carries `Patch`).
#[derive(Component)]
pub struct Patch {
	pub eaten: bool
}

pub fn spawn_patch(
	commands: &mut Commands,
	kit: &Kit,
	at: Vec3,
	blue: bool,
	seed: u64
) -> Entity {
	let mut rng = Rng::new(seed);
	let root = commands
		.spawn((
			Patch { eaten: false },
			Transform::from_translation(at),
			Visibility::default()
		))
		.id();
	for i in 0..9 {
		let a = rng.range(0.0, std::f32::consts::TAU);
		let r = rng.range(0.05, 0.75) * (1.0 + i as f32 * 0.03);
		let h = rng.range(0.18, 0.5);
		let cap_r = rng.range(0.1, 0.24);
		let this_blue = blue || (i % 4 == 3);
		let lean = Quat::from_rotation_x(rng.range(-0.2, 0.2)) * Quat::from_rotation_z(rng.range(-0.2, 0.2));
		let m = commands
			.spawn((
				Transform::from_xyz(a.cos() * r, 0.0, a.sin() * r).with_rotation(lean),
				Visibility::default()
			))
			.id();
		let stem = commands
			.spawn((
				Mesh3d(kit.stem.clone()),
				MeshMaterial3d(kit.stem_mat.clone()),
				Transform::from_scale(Vec3::new(1.0 + cap_r * 3.0, h, 1.0 + cap_r * 3.0))
			))
			.id();
		let cap_y = h * 0.92;
		let cap = commands
			.spawn((
				Mesh3d(kit.cap.clone()),
				MeshMaterial3d(if this_blue {
					kit.cap_blue.clone()
				} else {
					kit.cap_red.clone()
				}),
				Transform::from_xyz(0.0, cap_y, 0.0).with_scale(Vec3::new(cap_r, cap_r * 1.1, cap_r))
			))
			.id();
		commands.entity(m).add_children(&[stem, cap]);
		if !this_blue {
			for _ in 0..6 {
				let da = rng.range(0.0, std::f32::consts::TAU);
				let dr = rng.range(0.1, 0.62);
				// On the dome: height from the profile's curve, close enough.
				let dy = 0.48 * (1.0 - (dr / 1.0).powf(2.2)) * 0.98;
				let s = rng.range(0.1, 0.19);
				let dot = commands
					.spawn((
						Mesh3d(kit.dot.clone()),
						MeshMaterial3d(kit.dot_mat.clone()),
						NotShadowCaster,
						Transform::from_xyz(da.cos() * dr * cap_r, cap_y + dy * cap_r * 1.1, da.sin() * dr * cap_r)
							.with_scale(Vec3::new(cap_r * s, cap_r * s * 0.5, cap_r * s))
					))
					.id();
				commands.entity(m).add_child(dot);
			}
		}
		commands.entity(root).add_child(m);
	}
	// The faint glow that lets you find it in the dark.
	let (color, lumens) = if blue {
		(Color::srgb(0.3, 0.6, 1.0), 40_000.0)
	} else {
		(Color::srgb(1.0, 0.25, 0.3), 26_000.0)
	};
	let light = commands
		.spawn((
			PointLight {
				color,
				intensity: lumens,
				range: 6.0,
				..default()
			},
			Transform::from_xyz(0.0, 0.45, 0.0)
		))
		.id();
	commands.entity(root).add_child(light);
	root
}

/// The little mirror ball on its stand, glittering in the grass.
#[derive(Component)]
pub struct Trinket;

pub fn spawn_trinket(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	kit: &Kit,
	at: Vec3
) -> Entity {
	let ball = facet_ball(0.24, 3, 11);
	let root = commands
		.spawn((Trinket, Transform::from_translation(at), Visibility::default()))
		.id();
	let mat = kit.white.clone();
	let b = commands
		.spawn((
			Mesh3d(meshes.add(ball)),
			MeshMaterial3d(mat),
			Transform::from_xyz(0.0, 0.34, 0.0)
		))
		.id();
	let stand = commands
		.spawn((
			Mesh3d(meshes.add(Cone {
				radius: 0.12,
				height: 0.2
			})),
			MeshMaterial3d(kit.gold.clone()),
			Transform::from_xyz(0.0, 0.1, 0.0)
		))
		.id();
	let light = commands
		.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.7, 1.0),
				intensity: 50_000.0,
				range: 7.0,
				..default()
			},
			Transform::from_xyz(0.0, 0.7, 0.0)
		))
		.id();
	commands.entity(root).add_children(&[b, stand, light]);
	root
}

/// A sphere of flat facets, each a different pastel (vertex colours): a mirror ball.
pub fn facet_ball(
	radius: f32,
	subdiv: u32,
	seed: u64
) -> Mesh {
	let mut mesh = Sphere::new(radius).mesh().ico(subdiv).unwrap();
	mesh = mesh.with_duplicated_vertices();
	mesh.compute_flat_normals();
	let n = mesh.count_vertices();
	let mut rng = Rng::new(seed);
	let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n);
	for _ in 0..n / 3 {
		let v = 0.55 + rng.f() * 0.45;
		let tint = PALETTE[rng.below(PALETTE.len())];
		let c = [(v + tint[0]) * 0.55, (v + tint[1]) * 0.55, (v + tint[2]) * 0.55, 1.0];
		colors.extend_from_slice(&[c, c, c]);
	}
	mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
	mesh
}

/// The disco ball's parts: the root spins; spots are the moving coloured dots.
#[derive(Component)]
pub struct DiscoBall {
	pub spin: f32
}

#[derive(Component)]
pub struct Spot(pub usize);

/// Build a disco ball with `spots` coloured spotlights sweeping out of it, at `at`.
pub fn spawn_disco_ball(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	at: Vec3,
	radius: f32,
	spots: usize,
	lumens: f32
) -> Entity {
	let mat = mats.add(StandardMaterial {
		base_color: Color::WHITE,
		metallic: 1.0,
		perceptual_roughness: 0.12,
		emissive: LinearRgba::rgb(2.5, 2.5, 2.5),
		..default()
	});
	let root = commands
		.spawn((
			DiscoBall { spin: 0.0 },
			Transform::from_translation(at),
			Visibility::default()
		))
		.id();
	let ball = commands
		.spawn((
			Mesh3d(meshes.add(facet_ball(radius, 3, 5))),
			MeshMaterial3d(mat),
			NotShadowCaster
		))
		.id();
	commands.entity(root).add_child(ball);
	// A ring of spots at a few elevations, narrow, so each lands as a dot that sweeps as the ball turns.
	for i in 0..spots {
		let a = i as f32 / spots as f32 * std::f32::consts::TAU * 2.0;
		let elev = -0.25 - 0.9 * ((i * 5 % spots) as f32 / spots as f32);
		let dir = Vec3::new(a.cos() * elev.cos(), elev.sin(), a.sin() * elev.cos());
		let spot = commands
			.spawn((
				Spot(i),
				SpotLight {
					color: palette_color(i),
					intensity: lumens,
					range: 26.0,
					inner_angle: 0.06,
					outer_angle: 0.11,
					radius: 0.02,
					..default()
				},
				Transform::from_translation(dir * radius).looking_to(dir, Vec3::Y)
			))
			.id();
		commands.entity(root).add_child(spot);
	}
	root
}

/// Hat for a dancer: a party cone with a pompom.
pub fn party_hat(
	commands: &mut Commands,
	kit: &Kit,
	parent: Entity,
	at: Vec3,
	color: usize
) {
	let hat = commands
		.spawn((
			Mesh3d(kit.hat.clone()),
			MeshMaterial3d(kit.glow_mats[color % 8].clone()),
			NotShadowCaster,
			Transform::from_translation(at + Vec3::Y * 0.22).with_rotation(Quat::from_rotation_z(0.2))
		))
		.id();
	let pom = commands
		.spawn((
			Mesh3d(kit.spark.clone()),
			MeshMaterial3d(kit.white.clone()),
			Transform::from_xyz(0.0, 0.27, 0.0).with_scale(Vec3::splat(2.2))
		))
		.id();
	commands.entity(hat).add_child(pom);
	commands.entity(parent).add_child(hat);
}

/// Put a thing on the stage (a child of the stage root, so one switch hides the lot).
pub fn stage_tag(
	commands: &mut Commands,
	root: Entity,
	e: Entity
) {
	commands.entity(root).add_child(e);
}

/// A tile of the dance floor.
#[derive(Component)]
pub struct FloorTile {
	pub x: usize,
	pub z: usize
}

/// A laser beam: swings about the ball.
#[derive(Component)]
pub struct Laser {
	pub index: usize
}

/// A speaker stack whose cone thumps with the beat.
#[derive(Component)]
pub struct Speaker;

/// A strobe bulb on the ceiling.
#[derive(Component)]
pub struct Strobe;

/// A line of "disco dust" and the table it lies on (the middle of the floor).
#[derive(Component)]
pub struct Table;

/// The stage: floor, walls, ceiling, table, ball, lasers, speakers. Returns the ball.
pub fn build_stage(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	kit: &Kit,
	colliders: &mut Colliders,
	root: Entity
) -> Entity {
	let c = STAGE;
	let add = |commands: &mut Commands, e: Entity| stage_tag(commands, root, e);
	// Floor tiles: a lit checkerboard, two palette colours on the chequer, shifting with the beat.
	for x in 0..TILES {
		for z in 0..TILES {
			let px = c.x + (x as f32 - (TILES as f32 - 1.0) * 0.5) * TILE;
			let pz = c.z + (z as f32 - (TILES as f32 - 1.0) * 0.5) * TILE;
			let e = commands
				.spawn((
					FloorTile { x, z },
					Mesh3d(kit.tile.clone()),
					MeshMaterial3d(kit.tile_mats[(x + z) % 2 * 3].clone()),
					NotShadowCaster,
					Transform::from_xyz(px, -0.06, pz)
				))
				.id();
			add(commands, e);
		}
	}
	let wall_mat = mats.add(StandardMaterial {
		base_color: Color::srgb(0.1, 0.05, 0.16),
		perceptual_roughness: 0.55,
		metallic: 0.2,
		..default()
	});
	let mut wall = |commands: &mut Commands, min: Vec3, max: Vec3, colliders: &mut Colliders| {
		let size = max - min;
		let e = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
				MeshMaterial3d(wall_mat.clone()),
				Transform::from_translation((min + max) * 0.5)
			))
			.id();
		stage_tag(commands, root, e);
		colliders.0.push(Aabb::new(min, max));
	};
	let (w, t) = (HALF + 0.6, 0.5);
	// Floor slab (collides), four walls, ceiling.
	wall(
		commands,
		c + Vec3::new(-w - 4.0, -1.0, -w - 4.0),
		c + Vec3::new(w + 4.0, 0.0, w + 4.0),
		colliders
	);
	wall(
		commands,
		c + Vec3::new(-w - t, 0.0, -w - t),
		c + Vec3::new(w + t, CEIL, -w),
		colliders
	);
	wall(
		commands,
		c + Vec3::new(-w - t, 0.0, w),
		c + Vec3::new(w + t, CEIL, w + t),
		colliders
	);
	wall(
		commands,
		c + Vec3::new(-w - t, 0.0, -w),
		c + Vec3::new(-w, CEIL, w),
		colliders
	);
	wall(
		commands,
		c + Vec3::new(w, 0.0, -w),
		c + Vec3::new(w + t, CEIL, w),
		colliders
	);
	wall(
		commands,
		c + Vec3::new(-w, CEIL, -w),
		c + Vec3::new(w, CEIL + t, w),
		colliders
	);
	// The table: legs, a slab, a mirror tray, five lines of cartoon dust, a rolled note.
	let table_h = 0.95;
	let slab = commands
		.spawn((
			Table,
			Mesh3d(meshes.add(Cuboid::new(2.6, 0.12, 1.3))),
			MeshMaterial3d(kit.gold.clone()),
			Transform::from_translation(c + Vec3::new(0.0, table_h, 0.0))
		))
		.id();
	add(commands, slab);
	colliders.0.push(Aabb::new(
		c + Vec3::new(-1.3, 0.0, -0.65),
		c + Vec3::new(1.3, table_h + 0.06, 0.65)
	));
	for (sx, sz) in [(-1.1, -0.5), (1.1, -0.5), (-1.1, 0.5), (1.1, 0.5)] {
		let leg = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(0.12, table_h, 0.12))),
				MeshMaterial3d(kit.gold.clone()),
				Transform::from_translation(c + Vec3::new(sx, table_h * 0.5, sz))
			))
			.id();
		add(commands, leg);
	}
	let mirror = mats.add(StandardMaterial {
		base_color: Color::srgb(0.85, 0.9, 1.0),
		metallic: 1.0,
		perceptual_roughness: 0.04,
		emissive: LinearRgba::rgb(0.8, 0.9, 1.4),
		..default()
	});
	let tray = commands
		.spawn((
			Mesh3d(meshes.add(Cuboid::new(2.2, 0.02, 0.9))),
			MeshMaterial3d(mirror),
			Transform::from_translation(c + Vec3::new(0.0, table_h + 0.07, 0.0))
		))
		.id();
	add(commands, tray);
	for i in 0..5 {
		let z = -0.32 + i as f32 * 0.16;
		let len = 1.5 + (i % 2) as f32 * 0.25;
		let line = commands
			.spawn((
				Mesh3d(meshes.add(Cuboid::new(len, 0.02, 0.05))),
				MeshMaterial3d(kit.white.clone()),
				NotShadowCaster,
				Transform::from_translation(c + Vec3::new(-0.15 + (i as f32 - 2.0) * 0.04, table_h + 0.095, z))
			))
			.id();
		add(commands, line);
	}
	let note = commands
		.spawn((
			Mesh3d(meshes.add(Cylinder::new(0.025, 0.4))),
			MeshMaterial3d(mats.add(StandardMaterial {
				base_color: Color::srgb(0.2, 0.7, 0.3),
				emissive: LinearRgba::rgb(0.2, 1.5, 0.4),
				..default()
			})),
			Transform::from_translation(c + Vec3::new(0.9, table_h + 0.1, 0.1))
				.with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(0.3))
		))
		.id();
	add(commands, note);
	// The disco ball on a chain.
	let ball = spawn_disco_ball(commands, meshes, mats, c + Vec3::Y * BALL_Y, 1.1, 16, 3_200_000.0);
	add(commands, ball);
	let chain = commands
		.spawn((
			Mesh3d(meshes.add(Cylinder::new(0.03, CEIL - BALL_Y))),
			MeshMaterial3d(kit.gold.clone()),
			Transform::from_translation(c + Vec3::Y * (BALL_Y + (CEIL - BALL_Y) * 0.5 + 0.9))
		))
		.id();
	add(commands, chain);
	// Fill lights: four coloured points that orbit, so the room is lit, not just dotted.
	for i in 0..4 {
		let e = commands
			.spawn((
				Orbiter(i),
				PointLight {
					color: palette_color(i * 2),
					intensity: 900_000.0,
					range: 20.0,
					..default()
				},
				Transform::from_translation(c + Vec3::Y * 4.5)
			))
			.id();
		add(commands, e);
	}
	// Lasers: thin emissive beams fanning from near the ball to the walls.
	for i in 0..8 {
		let e = commands
			.spawn((
				Laser { index: i },
				Mesh3d(meshes.add(Cuboid::new(0.035, 0.035, 24.0))),
				MeshMaterial3d(kit.glow_mats[[3, 0, 1, 6, 3, 1, 0, 2][i]].clone()),
				NotShadowCaster,
				Transform::from_translation(c + Vec3::Y * (BALL_Y - 0.6))
			))
			.id();
		add(commands, e);
	}
	// Speaker stacks and the strobe.
	for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0)] {
		let e = commands
			.spawn((
				Speaker,
				Mesh3d(meshes.add(Cuboid::new(1.2, 2.2, 1.0))),
				MeshMaterial3d(kit.dark.clone()),
				Transform::from_translation(c + Vec3::new(sx * (HALF - 1.0), 1.1, sz * (HALF - 1.0)))
					.looking_at(c + Vec3::new(0.0, 1.1, 0.0), Vec3::Y)
			))
			.id();
		add(commands, e);
		colliders.0.push(Aabb::new(
			c + Vec3::new(sx * (HALF - 1.0) - 0.7, 0.0, sz * (HALF - 1.0) - 0.7),
			c + Vec3::new(sx * (HALF - 1.0) + 0.7, 2.2, sz * (HALF - 1.0) + 0.7)
		));
		for k in 0..2 {
			let cone = commands
				.spawn((
					Mesh3d(meshes.add(Cylinder::new(0.38, 0.1))),
					MeshMaterial3d(kit.glow_mats[(k + 1) % 8].clone()),
					Transform::from_xyz(0.0, 0.5 - k as f32 * 1.0, -0.52)
						.with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
				))
				.id();
			commands.entity(e).add_child(cone);
		}
	}
	let strobe = commands
		.spawn((
			Strobe,
			PointLight {
				color: Color::WHITE,
				intensity: 0.0,
				range: 25.0,
				..default()
			},
			Transform::from_translation(c + Vec3::Y * (CEIL - 0.8))
		))
		.id();
	add(commands, strobe);
	ball
}

/// A fill light orbiting the room.
#[derive(Component)]
pub struct Orbiter(pub usize);

/// A dancer's model: the guard (with a hat).
pub fn spawn_guard_dancer(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	kit: &Kit,
	at: Vec3,
	hat: usize
) -> Entity {
	let root = commands
		.spawn((Transform::from_translation(at), Visibility::default()))
		.id();
	crate::characters::guard(commands, meshes, mats, images, root);
	party_hat(commands, kit, root, Vec3::new(0.0, 2.02, -0.12), hat);
	// Wide cartoon eyes, only seen when hyper (scaled up from nothing).
	for sx in [-1.0f32, 1.0] {
		let eye = commands
			.spawn((
				HyperEye,
				Mesh3d(kit.dot.clone()),
				MeshMaterial3d(kit.white.clone()),
				Transform::from_xyz(sx * 0.032, 1.985, -0.225).with_scale(Vec3::ZERO)
			))
			.id();
		let pupil = commands
			.spawn((
				Mesh3d(kit.dot.clone()),
				MeshMaterial3d(kit.dark.clone()),
				Transform::from_xyz(0.0, 0.0, -0.7).with_scale(Vec3::splat(0.5))
			))
			.id();
		commands.entity(eye).add_child(pupil);
		commands.entity(root).add_child(eye);
	}
	root
}

/// Wide eyes that pop out when a dancer goes hyper.
#[derive(Component)]
pub struct HyperEye;

/// Siren Head as a dancer, with a hat on top of the bell.
pub fn spawn_siren_dancer(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	kit: &Kit,
	at: Vec3
) -> Entity {
	let root = commands
		.spawn((Transform::from_translation(at), Visibility::default()))
		.id();
	crate::characters::siren_head(commands, meshes, mats, root);
	let _ = kit;
	root
}
