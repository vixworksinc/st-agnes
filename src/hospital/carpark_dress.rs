//! Car park visuals: the asphalt sheet with its painted bays (baked, see `textures::carpark`),
//! kerbs and wheel stops, the entrance booth and broken barrier, bollards, drains, signs, a
//! trolley, bins, litter, weeds and a few more dead cars. Nothing here collides: the lot's
//! colliders and routes are exactly what the data files and the lamp posts make them.
//! Everything that is a flat mark on the ground is part of the texture, so nothing is coplanar.

use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, pbr::ParallaxMappingMethod, prelude::*, mesh::Indices, mesh::PrimitiveTopology};

use super::VEHICLES;
use crate::{
	textures::{self as tex, Rng},
	world::{Builder, Mat}
};

/// Height of the asphalt sheet: the old pour's top is at 0.01, the sheet floats a hair above it.
const SURFACE: f32 = 0.02;

/// Boxes merged into one mesh with a colour each (vertex colours), so a lot's worth of kerbs,
/// stops and ironwork is two draw calls.
#[derive(Default)]
struct Boxes {
	pos:   Vec<[f32; 3]>,
	nrm:   Vec<[f32; 3]>,
	uv:    Vec<[f32; 2]>,
	col:   Vec<[f32; 4]>,
	idx:   Vec<u32>,
	frame: Transform
}

fn paint(
	r: f32,
	g: f32,
	b: f32
) -> [f32; 4] {
	LinearRgba::from(Color::srgb(r, g, b)).to_f32_array()
}

impl Boxes {
	/// A box of half extents `half` at `at` turned by `rot` (both in the current frame).
	fn add(
		&mut self,
		at: Vec3,
		half: Vec3,
		rot: Quat,
		col: [f32; 4]
	) {
		let (centre, rot) = (self.frame.transform_point(at), self.frame.rotation * rot);
		for (axis, sign) in [(0, 1.0f32), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)] {
			let mut n = Vec3::ZERO;
			n[axis] = sign;
			let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
			let (mut ua, mut ub) = (Vec3::ZERO, Vec3::ZERO);
			ua[a] = 1.0;
			ub[b] = 1.0;
			let base = self.pos.len() as u32;
			let wn = rot * n;
			for (s, t) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
				let local = n * half[axis] + ua * half[a] * s + ub * half[b] * t;
				let p = centre + rot * local;
				self.pos.push(p.to_array());
				self.nrm.push(wn.to_array());
				// Planar by the dominant world axis, a metre per repeat.
				let uv = if wn.y.abs() > 0.7 {
					Vec2::new(p.x, p.z)
				} else {
					Vec2::new(p.x + p.z, p.y)
				};
				self.uv.push(uv.to_array());
				self.col.push(col);
			}
			// Counter-clockwise seen from outside: a positive axis winds a, b; a negative one the other way.
			if sign > 0.0 {
				self.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
			} else {
				self.idx.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
			}
		}
	}

	fn mesh(self) -> Mesh {
		Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
			.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
			.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
			.with_inserted_indices(Indices::U32(self.idx))
	}
}

/// A model's first mesh and a chosen material, loaded as the road's litter does.
fn model(
	assets: &AssetServer,
	name: &str,
	mesh: usize,
	material: usize
) -> (Handle<Mesh>, Handle<StandardMaterial>) {
	let path = format!("models/{name}/{name}.gltf");
	(
		assets.load::<Mesh>(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.clone())),
		assets.load::<StandardMaterial>(
			format!("{}#{}/std", path, GltfAssetLabel::Material {
				index:             material,
				is_scale_inverted: false
			})
		)
	)
}

#[allow(clippy::too_many_arguments)]
pub fn dress(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	assets: &AssetServer,
	raw: &Mat,
	metal: &Handle<StandardMaterial>
) {
	let mut rng = Rng::new(4177);
	surface(b, mats, images);
	let (concrete, iron) = furniture_materials(mats, raw, metal);
	let mut stone = Boxes::default();
	let mut steel = Boxes::default();
	let parked = extra_cars(b, assets, &mut rng);
	kerbs(&mut stone, &mut rng);
	wheel_stops(&mut stone, &mut rng, &parked);
	booth(&mut stone, &mut steel);
	barrier(&mut steel, &mut rng);
	bollards(&mut steel, &mut rng);
	drains(&mut steel);
	signs(&mut steel);
	trolley(&mut steel);
	for (boxes, mat) in [(stone, concrete), (steel, iron)] {
		b.commands.spawn((
			Mesh3d(b.meshes.add(boxes.mesh())),
			MeshMaterial3d(mat),
			Transform::IDENTITY
		));
	}
	litter(b, assets, &mut rng);
	weeds(b, assets, &mut rng);
}

fn furniture_materials(
	mats: &mut Assets<StandardMaterial>,
	raw: &Mat,
	metal: &Handle<StandardMaterial>
) -> (Handle<StandardMaterial>, Handle<StandardMaterial>) {
	let mut concrete = mats.get(&raw.handle).cloned().unwrap_or_default();
	concrete.base_color = Color::WHITE;
	concrete.uv_transform = bevy::math::Affine2::from_scale(Vec2::splat(1.0 / raw.tile.max(0.1)));
	let mut iron = mats.get(metal).cloned().unwrap_or_default();
	iron.base_color = Color::WHITE;
	iron.perceptual_roughness = iron.perceptual_roughness.max(0.55);
	(mats.add(concrete), mats.add(iron))
}

/// The asphalt sheet: the road's asphalt baked over the whole lot, edge crumbling away (alpha mask).
fn surface(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) {
	let set = tex::asphalt_lot(3109);
	let m = mats.add(StandardMaterial {
		base_color_texture: Some(images.add(set.albedo)),
		normal_map_texture: Some(images.add(set.normal)),
		metallic_roughness_texture: Some(images.add(set.mr)),
		depth_map: Some(images.add(set.depth)),
		parallax_depth_scale: 0.0035,
		parallax_mapping_method: ParallaxMappingMethod::Relief { max_steps: 3 },
		max_parallax_layer_count: 10.0,
		perceptual_roughness: 1.0,
		metallic: 1.0,
		reflectance: 0.35,
		alpha_mode: AlphaMode::Mask(0.5),
		depth_bias: 2.0,
		..default()
	});
	let (x0, z0, x1, z1) = tex::SHEET;
	let mut mesh = Plane3d::new(Vec3::Y, Vec2::new((x1 - x0) * 0.5, (z1 - z0) * 0.5))
		.mesh()
		.build();
	mesh.generate_tangents().ok();
	b.commands.spawn((
		Mesh3d(b.meshes.add(mesh)),
		MeshMaterial3d(m),
		Transform::from_xyz((x0 + x1) * 0.5, SURFACE, (z0 + z1) * 0.5),
		NotShadowCaster
	));
}

/// Kerbs along the lot's west, east and north edges, painted in yellow and grey blocks, worn and
/// broken: some missing, some heaved or sunk. Open where the spur comes in.
fn kerbs(
	s: &mut Boxes,
	rng: &mut Rng
) {
	let (x0, z0, x1, z1) = tex::LOT_BOX;
	let (cx, half) = tex::MOUTH;
	let edges: [(Vec2, Vec2); 4] = [
		(Vec2::new(x0 + 0.3, z0 + 0.3), Vec2::new(cx - half - 0.4, z0 + 0.3)),
		(Vec2::new(cx + half + 0.4, z0 + 0.3), Vec2::new(x1 - 0.3, z0 + 0.3)),
		(Vec2::new(x0 + 0.3, z0 + 0.3), Vec2::new(x0 + 0.3, z1 - 0.3)),
		(Vec2::new(x1 - 0.3, z0 + 0.3), Vec2::new(x1 - 0.3, z1 - 0.3))
	];
	let tones = [
		paint(0.5, 0.4, 0.12),
		paint(0.5, 0.5, 0.46),
		paint(0.33, 0.33, 0.31),
		paint(0.5, 0.4, 0.12)
	];
	let mut n = 0usize;
	for (a, e) in edges {
		let total = (e - a).length();
		let dir = (e - a) / total;
		let mut at = 0.0;
		while at < total - 0.3 {
			let len = rng.range(1.2, 2.4).min(total - at);
			let mid = a + dir * (at + len * 0.5);
			at += len;
			n += 1;
			if rng.chance(0.12) {
				continue;
			}
			let yaw = -dir.y.atan2(dir.x) + rng.range(-0.05, 0.05);
			let broken = rng.chance(0.18);
			let (sink, tilt) = if broken {
				(rng.range(0.02, 0.09), rng.range(-0.25, 0.25))
			} else {
				(0.0, 0.0)
			};
			let height = if broken { rng.range(0.06, 0.1) } else { 0.15 };
			let col = tones[n % tones.len()];
			s.add(
				Vec3::new(mid.x, SURFACE + height * 0.5 - sink - 0.01, mid.y),
				Vec3::new(len * 0.5 - 0.01, height * 0.5, 0.1),
				Quat::from_rotation_y(yaw) * Quat::from_rotation_z(tilt),
				col
			);
		}
	}
}

/// Dead cars of the lot (centre, yaw, standing in a bay): bay k of the row, row one or two.
const EXTRA_CARS: [(f32, f32, f32, u8); 4] = [
	// x, z, yaw, state (0 flat tyres, 1 on its hubs, 2 fine, 3 across the entrance aisle)
	(-17.9, -12.1, 0.14, 0),
	(-30.9, -22.2, 3.0, 1),
	(-15.3, -22.0, 3.35, 2),
	(-22.0, -29.5, 1.9, 3)
];

/// Four more covered cars parked crooked. Returns the bay centres they take (x, z) for the stops.
fn extra_cars(
	b: &mut Builder,
	assets: &AssetServer,
	rng: &mut Rng
) -> Vec<(f32, f32)> {
	let wheels = [
		(0usize, 0usize, Vec3::new(0.76, 0.3, 1.28)),
		(1, 1, Vec3::new(-0.68, 0.3, 1.28)),
		(2, 1, Vec3::new(-0.67, 0.3, -1.3)),
		(3, 0, Vec3::new(0.75, 0.3, -1.3))
	];
	let body = model(assets, "covered_car", 4, 1);
	let mut taken = Vec::new();
	for (x, z, yaw, state) in EXTRA_CARS {
		taken.push((x, z));
		let y = if state == 1 { -0.22 } else { 0.02 };
		let rot = Quat::from_rotation_y(yaw)
			* Quat::from_rotation_x(rng.range(-0.02, 0.02))
			* Quat::from_rotation_z(rng.range(-0.025, 0.025));
		VEHICLES
			.lock()
			.unwrap()
			.push((Vec3::new(x, 0.02, z), yaw, Vec3::new(1.8, 1.45, 4.3)));
		let flat = rng.below(4);
		b.commands
			.spawn((Transform::from_xyz(x, y, z).with_rotation(rot), Visibility::default()))
			.with_children(|p| {
				p.spawn((
					Mesh3d(body.0.clone()),
					MeshMaterial3d(body.1.clone()),
					Transform::from_xyz(0.04, 0.0, 0.04)
				));
				if state == 1 {
					return;
				}
				for (i, (mesh, mat, at)) in wheels.iter().enumerate() {
					let (m, mt) = model(assets, "covered_car", *mesh, *mat);
					// A flat tyre sits lower and squashed.
					let squash = state == 0 && (i == flat || i == (flat + 2) % 4);
					p.spawn((
						Mesh3d(m),
						MeshMaterial3d(mt),
						Transform::from_translation(*at - if squash { Vec3::Y * 0.07 } else { Vec3::ZERO })
							.with_scale(if squash { Vec3::new(1.0, 0.76, 0.76) } else { Vec3::ONE })
					));
				}
			});
	}
	taken
}

/// Concrete wheel stops at the closed end of the bays that have no car, some cracked in two or kicked askew.
fn wheel_stops(
	s: &mut Boxes,
	rng: &mut Rng,
	taken: &[(f32, f32)]
) {
	let cars = [
		(-38.7, -12.1),
		(-33.5, -12.0),
		(-25.7, -12.2),
		(-36.1, -22.2),
		(-20.5, -22.0)
	];
	for row in 0..2 {
		for k in 0..tex::BAYS {
			let cx = tex::bay_x(k);
			let z = if row == 0 { tex::ROW1.1 - 0.5 } else { tex::ROW2.0 + 0.5 };
			let zc = if row == 0 { -12.1 } else { -22.1 };
			let occupied = cars
				.iter()
				.chain(taken.iter())
				.any(|c| (c.0 - cx).abs() < 1.0 && (c.1 - zc).abs() < 1.0);
			if occupied || rng.chance(0.2) {
				continue;
			}
			let col = paint(0.46, 0.46, 0.43);
			let (hw, hh) = (0.55, 0.06);
			if rng.chance(0.3) {
				// Cracked: two halves, one knocked loose.
				for (side, tilt) in [(-1.0f32, 0.0), (1.0, rng.range(-0.5, 0.5))] {
					s.add(
						Vec3::new(
							cx + side * 0.56,
							SURFACE + hh - 0.01,
							z + if tilt != 0.0 { rng.range(-0.1, 0.1) } else { 0.0 }
						),
						Vec3::new(0.5, hh, 0.09),
						Quat::from_rotation_y(tilt),
						col
					);
				}
			} else {
				s.add(
					Vec3::new(cx, SURFACE + hh - 0.01, z),
					Vec3::new(hw + 0.08, hh, 0.09),
					Quat::IDENTITY,
					col
				);
			}
		}
	}
}

/// The attendant's booth east of the way in: dark walls, a dead window, a flat roof.
fn booth(
	stone: &mut Boxes,
	steel: &mut Boxes
) {
	let at = Vec3::new(-0.2, 0.0, -32.0);
	stone.add(
		at + Vec3::new(0.0, 0.1, 0.0),
		Vec3::new(1.05, 0.1, 1.05),
		Quat::IDENTITY,
		paint(0.4, 0.4, 0.38)
	);
	// Walls round a dark window facing the way in.
	let wall = paint(0.2, 0.23, 0.21);
	for (c, h) in [
		(Vec3::new(-0.85, 1.3, 0.0), Vec3::new(0.07, 1.1, 0.95)),
		(Vec3::new(0.85, 1.3, 0.0), Vec3::new(0.07, 1.1, 0.95)),
		(Vec3::new(0.0, 1.3, 0.88), Vec3::new(0.85, 1.1, 0.07)),
		(Vec3::new(0.0, 0.62, -0.88), Vec3::new(0.85, 0.42, 0.07)),
		(Vec3::new(0.0, 2.08, -0.88), Vec3::new(0.85, 0.32, 0.07)),
		(Vec3::new(-0.68, 1.4, -0.88), Vec3::new(0.17, 0.68, 0.07))
	] {
		steel.add(at + c, h, Quat::IDENTITY, wall);
	}
	// The window: a dark pane, cracked (a smashed corner), and the sill.
	steel.add(
		at + Vec3::new(0.15, 1.4, -0.9),
		Vec3::new(0.68, 0.68, 0.015),
		Quat::IDENTITY,
		paint(0.01, 0.012, 0.014)
	);
	steel.add(
		at + Vec3::new(0.0, 0.96, -0.95),
		Vec3::new(0.9, 0.025, 0.08),
		Quat::IDENTITY,
		paint(0.3, 0.3, 0.28)
	);
	// Flat roof with an overhang, and the window's bracket for the barrier's controls.
	steel.add(
		at + Vec3::new(0.0, 2.45, 0.0),
		Vec3::new(1.2, 0.07, 1.2),
		Quat::IDENTITY,
		paint(0.12, 0.12, 0.12)
	);
	steel.add(
		at + Vec3::new(-0.35, 2.55, 0.1),
		Vec3::new(0.2, 0.06, 0.2),
		Quat::from_rotation_y(0.4),
		paint(0.2, 0.17, 0.1)
	);
}

/// The barrier: a post east of the way in with its arm snapped, the long half lying across the
/// kerb line and the stump pointing at the sky.
fn barrier(
	s: &mut Boxes,
	rng: &mut Rng
) {
	let (cx, half) = tex::MOUTH;
	let post = Vec3::new(cx + half + 0.5, 0.0, -33.0);
	s.add(
		post + Vec3::new(0.0, 0.55, 0.0),
		Vec3::new(0.14, 0.55, 0.14),
		Quat::IDENTITY,
		paint(0.52, 0.42, 0.1)
	);
	s.add(
		post + Vec3::new(0.0, 1.2, 0.0),
		Vec3::new(0.18, 0.1, 0.18),
		Quat::IDENTITY,
		paint(0.3, 0.3, 0.28)
	);
	let red = paint(0.42, 0.07, 0.06);
	let white = paint(0.58, 0.58, 0.54);
	// The stump, tilted up 55 degrees over the road.
	let up = Quat::from_rotation_z(0.96);
	for i in 0..4 {
		let t = 0.2 + 0.4 * i as f32;
		let p = post + Vec3::new(0.0, 1.2, 0.0) + up * Vec3::new(-t, 0.0, 0.0);
		s.add(p, Vec3::new(0.2, 0.05, 0.04), up, if i % 2 == 0 { red } else { white });
	}
	// The long half on the ground by the kerb, fallen in pieces.
	let yaw = rng.range(-0.2, 0.2);
	for i in 0..8 {
		let p = Vec3::new(
			cx - 1.0 - i as f32 * 0.4,
			SURFACE + 0.06,
			post.z - 0.5 - 0.1 * i as f32 * yaw
		);
		s.add(
			p,
			Vec3::new(0.2, 0.04, 0.045),
			Quat::from_rotation_y(yaw),
			if i % 2 == 0 { red } else { white }
		);
	}
}

/// Steel bollards, yellow and black, round the booth and along the building's east front; one
/// knocked flat, one bent.
fn bollards(
	s: &mut Boxes,
	rng: &mut Rng
) {
	let yellow = paint(0.5, 0.4, 0.1);
	let black = paint(0.05, 0.05, 0.05);
	let one = |s: &mut Boxes, at: Vec3, lean: Quat| {
		s.frame = Transform::from_translation(at).with_rotation(lean);
		for (i, c) in [yellow, black, yellow].into_iter().enumerate() {
			s.add(
				Vec3::new(0.0, 0.18 + i as f32 * 0.3, 0.0),
				Vec3::new(0.07, 0.15, 0.07),
				Quat::IDENTITY,
				c
			);
		}
		s.add(
			Vec3::new(0.0, 0.93, 0.0),
			Vec3::new(0.08, 0.03, 0.08),
			Quat::IDENTITY,
			paint(0.25, 0.25, 0.24)
		);
		s.frame = Transform::IDENTITY;
	};
	for x in [12.0f32, 13.6, 15.2, 17.0, 19.0] {
		let lean = if rng.chance(0.25) {
			Quat::from_rotation_z(rng.range(-0.3, 0.3))
		} else {
			Quat::IDENTITY
		};
		one(s, Vec3::new(x, SURFACE, -9.9), lean);
	}
	// Flat on the ground by the ambulance bay.
	one(
		s,
		Vec3::new(-3.4, SURFACE + 0.07, -11.2),
		Quat::from_rotation_z(1.5) * Quat::from_rotation_y(0.4)
	);
	for p in [(-9.8, -33.4), (-2.3, -33.5)] {
		one(s, Vec3::new(p.0, SURFACE, p.1), Quat::IDENTITY);
	}
}

/// Drain grates set in the surface: a rusted frame, dark slots and the bars.
fn drains(s: &mut Boxes) {
	for (x, z, yaw) in [
		(-24.0f32, -17.1f32, 0.0f32),
		(-33.5, -17.6, 0.05),
		(-13.0, -17.0, 0.0),
		(3.5, -15.5, 0.0),
		(15.0, -14.0, 0.1),
		(-8.0, -26.0, 0.0)
	] {
		s.frame = Transform::from_xyz(x, SURFACE + 0.012, z).with_rotation(Quat::from_rotation_y(yaw));
		s.add(
			Vec3::ZERO,
			Vec3::new(0.5, 0.01, 0.3),
			Quat::IDENTITY,
			paint(0.02, 0.02, 0.02)
		);
		for i in 0..9 {
			s.add(
				Vec3::new(-0.4 + i as f32 * 0.1, 0.012, 0.0),
				Vec3::new(0.018, 0.006, 0.28),
				Quat::IDENTITY,
				paint(0.2, 0.12, 0.07)
			);
		}
		for sz in [-1.0f32, 1.0] {
			s.add(
				Vec3::new(0.0, 0.006, sz * 0.31),
				Vec3::new(0.54, 0.014, 0.03),
				Quat::IDENTITY,
				paint(0.22, 0.13, 0.08)
			);
		}
		s.frame = Transform::IDENTITY;
	}
}

/// Signs on posts: a blue P at the way in, VISITORS facing the lot, DISABLED by the bays.
fn signs(s: &mut Boxes) {
	let post = paint(0.35, 0.35, 0.33);
	// A blue P board west of the mouth, facing the road (-Z).
	let at = Vec3::new(-10.6, 0.0, -33.2);
	s.add(
		at + Vec3::new(0.0, 1.2, 0.0),
		Vec3::new(0.04, 1.2, 0.04),
		Quat::IDENTITY,
		post
	);
	s.add(
		at + Vec3::new(0.0, 2.35, -0.05),
		Vec3::new(0.45, 0.45, 0.02),
		Quat::from_rotation_z(0.03),
		paint(0.04, 0.13, 0.34)
	);
	for (c, h, r) in super::letter_boxes("P", at + Vec3::new(0.0, 2.35, -0.08), 0.06, 0.012, &|_| Some(0.03)) {
		s.add(c, h * 0.5, r, paint(0.55, 0.55, 0.52));
	}
	// VISITORS, a white board on two posts, reading toward the building (+Z).
	let at = Vec3::new(-20.0, 0.0, -31.0);
	for dx in [-1.0f32, 1.0] {
		s.add(
			at + Vec3::new(dx * 1.1, 1.0, 0.0),
			Vec3::new(0.04, 1.0, 0.04),
			Quat::IDENTITY,
			post
		);
	}
	s.add(
		at + Vec3::new(0.0, 1.8, 0.0),
		Vec3::new(1.35, 0.3, 0.02),
		Quat::IDENTITY,
		paint(0.5, 0.5, 0.46)
	);
	let pivot = at + Vec3::new(0.0, 1.8, 0.04);
	for (c, h, r) in super::letter_boxes("VISITORS", pivot, 0.035, 0.012, &|_| Some(0.0)) {
		let flip = Quat::from_rotation_y(std::f32::consts::PI);
		s.add(pivot + flip * (c - pivot), h * 0.5, flip * r, paint(0.07, 0.07, 0.07));
	}
	// A leaning DISABLED sign on its post by the blue bays.
	let at = Vec3::new(-8.4, 0.0, -9.5);
	s.frame = Transform::from_translation(at).with_rotation(Quat::from_rotation_z(0.08));
	s.add(
		Vec3::new(0.0, 0.75, 0.0),
		Vec3::new(0.03, 0.75, 0.03),
		Quat::IDENTITY,
		post
	);
	s.add(
		Vec3::new(0.0, 1.6, -0.04),
		Vec3::new(0.3, 0.3, 0.015),
		Quat::IDENTITY,
		paint(0.05, 0.15, 0.4)
	);
	s.add(
		Vec3::new(0.0, 1.62, -0.06),
		Vec3::new(0.14, 0.14, 0.01),
		Quat::IDENTITY,
		paint(0.5, 0.5, 0.47)
	);
	s.frame = Transform::IDENTITY;
}

/// A shopping trolley on its side by the west kerb, bars and basket.
fn trolley(s: &mut Boxes) {
	let wire = paint(0.3, 0.3, 0.3);
	let rust = paint(0.28, 0.14, 0.08);
	s.frame = Transform::from_xyz(-41.2, SURFACE + 0.3, -26.5)
		.with_rotation(Quat::from_rotation_y(0.8) * Quat::from_rotation_z(1.45));
	// The base, the basket's four sides as bar grids, the handle and the wheels.
	s.add(
		Vec3::new(0.0, 0.0, 0.0),
		Vec3::new(0.3, 0.012, 0.5),
		Quat::IDENTITY,
		wire
	);
	for i in 0..6 {
		let o = -0.28 + i as f32 * 0.11;
		for side in [-1.0f32, 1.0] {
			s.add(
				Vec3::new(side * 0.3, 0.2, o * 1.5),
				Vec3::new(0.008, 0.2, 0.008),
				Quat::IDENTITY,
				wire
			);
		}
		s.add(
			Vec3::new(o * 0.9, 0.2, 0.5),
			Vec3::new(0.008, 0.2, 0.008),
			Quat::IDENTITY,
			wire
		);
	}
	for y in [0.1f32, 0.25, 0.4] {
		s.add(
			Vec3::new(0.3, y, 0.0),
			Vec3::new(0.008, 0.008, 0.5),
			Quat::IDENTITY,
			wire
		);
		s.add(
			Vec3::new(-0.3, y, 0.0),
			Vec3::new(0.008, 0.008, 0.5),
			Quat::IDENTITY,
			wire
		);
		s.add(
			Vec3::new(0.0, y, 0.5),
			Vec3::new(0.3, 0.008, 0.008),
			Quat::IDENTITY,
			wire
		);
	}
	s.add(
		Vec3::new(0.0, 0.42, -0.5),
		Vec3::new(0.32, 0.015, 0.015),
		Quat::IDENTITY,
		rust
	);
	for (x, z) in [(-0.25f32, -0.4f32), (0.25, -0.4), (-0.25, 0.4), (0.25, 0.4)] {
		s.add(
			Vec3::new(x, -0.1, z),
			Vec3::new(0.025, 0.05, 0.025),
			Quat::IDENTITY,
			paint(0.04, 0.04, 0.04)
		);
	}
	s.frame = Transform::IDENTITY;
}

/// Bins, bags, bottles and boxes scattered over the lot and tipped bins by the door.
fn litter(
	b: &mut Builder,
	assets: &AssetServer,
	rng: &mut Rng
) {
	let junk: Vec<_> = [
		("trashbag", 0usize),
		("can_rusted", 0),
		("plastic_bottle_gallon", 0),
		("cardboard_box_01", 0),
		("plastic_crate_01", 0),
		("rubber_boots", 0)
	]
	.iter()
	.map(|&(n, m)| model(assets, n, m, 0))
	.collect();
	let (x0, z0, x1, z1) = crate::textures::LOT_BOX;
	for _ in 0..46 {
		let p = Vec2::new(rng.range(x0 + 0.8, x1 - 0.8), rng.range(z0 + 0.8, z1 - 0.8));
		let (mesh, mat) = &junk[rng.below(junk.len())];
		let lying = rng.chance(0.35);
		let rot = Quat::from_rotation_y(rng.range(0.0, 6.28))
			* if lying {
				Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
			} else {
				Quat::IDENTITY
			};
		b.commands.spawn((
			Mesh3d(mesh.clone()),
			MeshMaterial3d(mat.clone()),
			Transform::from_xyz(p.x, SURFACE + if lying { 0.05 } else { 0.0 }, p.y).with_rotation(rot)
		));
	}
	let (can, can_m) = model(assets, "metal_trash_can", 0, 0);
	for (x, z, tip, yaw) in [
		(3.4f32, -9.6f32, 0.0f32, 0.3f32),
		(4.2, -9.7, 1.5, 1.0),
		(-11.8, -9.5, 0.0, 2.0),
		(21.5, -10.2, 1.4, 0.5)
	] {
		b.commands.spawn((
			Mesh3d(can.clone()),
			MeshMaterial3d(can_m.clone()),
			Transform::from_xyz(x, SURFACE + if tip != 0.0 { 0.28 } else { 0.0 }, z)
				.with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(tip))
		));
	}
}

/// Weeds and grass tufts along the broken edges and in the potholes' rims.
fn weeds(
	b: &mut Builder,
	assets: &AssetServer,
	rng: &mut Rng
) {
	let kinds: Vec<_> = ["weed_plant_02", "grass_medium_01", "nettle_plant", "shrub_04"]
		.iter()
		.map(|n| model(assets, n, 0, 0))
		.collect();
	let (x0, z0, x1, z1) = tex::LOT_BOX;
	let (cx, half) = tex::MOUTH;
	let place = |b: &mut Builder, p: Vec2, rng: &mut Rng, scale: f32| {
		let (mesh, mat) = &kinds[rng.below(kinds.len())];
		b.commands.spawn((
			Mesh3d(mesh.clone()),
			MeshMaterial3d(mat.clone()),
			Transform::from_xyz(p.x, SURFACE - 0.01, p.y)
				.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
				.with_scale(Vec3::splat(scale * rng.range(0.7, 1.3))),
			NotShadowCaster
		));
	};
	for _ in 0..70 {
		let side = rng.below(3);
		let t = rng.range(0.0, 1.0);
		let off = rng.range(-0.4, 1.2);
		let p = match side {
			0 => Vec2::new(x0 + off, z0 + 0.5 + t * (z1 - z0 - 1.0)),
			1 => Vec2::new(x1 - off, z0 + 0.5 + t * (z1 - z0 - 1.0)),
			_ => Vec2::new(x0 + t * (x1 - x0), z0 + off)
		};
		if side == 2 && (p.x - cx).abs() < half + 0.5 {
			continue;
		}
		place(b, p, rng, 1.0);
	}
	for (hx, hz, r) in tex::potholes() {
		for _ in 0..3 {
			let a = rng.range(0.0, 6.28);
			place(b, Vec2::new(hx + a.cos() * r * 1.15, hz + a.sin() * r * 1.15), rng, 0.6);
		}
	}
}
