//! What's in the school: lockers, desks, boards, books, and the few lights that still work.
//! The corners by the outer wall stay clear (a filing cabinet may go there), and so does the
//! strip along the corridor side and in from the door, where the guards walk.

use std::f32::consts::{FRAC_PI_2, PI};

use super::{
	build::{deco, Kit},
	plan::*,
	surfaces::TILE,
	*
};

/// Something loose in a room: drawn only from the floor it's on, and not from far off.
#[derive(Component)]
pub struct Loose;

/// A strip light: whether it's on, and its own stutter.
#[derive(Component)]
pub struct Tube {
	pub panel: Handle<StandardMaterial>,
	pub seed:  f32,
	/// 0 steady, 1 hardly ever on.
	pub bad:   f32,
	pub glow:  LinearRgba
}

/// A poster, and half its size: the test checks there's wall behind all of it.
#[derive(Component)]
pub struct Pinned(pub Vec2);

pub const GLOW: LinearRgba = LinearRgba::rgb(9.0, 10.5, 9.6);

pub struct Put<'a, 'b, 'w, 's> {
	pub b:      &'a mut Builder<'b, 'w, 's>,
	pub k:      &'a Kit,
	assets: &'a AssetServer,
	pub mats:   &'a mut Assets<StandardMaterial>,
	pub images: &'a mut Assets<Image>,
	pub rng:    &'a mut Rng,
	/// Bare bits of wall for posters: where, which way it faces, how tall a poster.
	pub walls:  Vec<(Vec3, Vec3, f32)>,
	panel:  Handle<Mesh>,
	face:   Handle<Image>,
	dead:   Handle<StandardMaterial>
}

impl Put<'_, '_, '_, '_> {
	/// A scanned model, with a solid box `half` (x, z) round it and `h` high.
	pub fn model(
		&mut self,
		name: &str,
		at: Vec3,
		yaw: f32,
		half: Vec2,
		h: f32
	) {
		let scene: Handle<WorldAsset> = self
			.assets
			.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{name}/{name}.gltf")));
		self.b.commands.spawn((
			WorldAssetRoot(scene),
			Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
			Loose
		));
		if h > 0.0 {
			let (s, c) = yaw.sin_cos();
			let e = Vec3::new(
				c.abs() * half.x + s.abs() * half.y,
				0.0,
				s.abs() * half.x + c.abs() * half.y
			);
			self.b.invisible(at - e, at + e + Vec3::Y * h);
		}
	}

	/// Writing, `size` (w, h) metres, facing `n`.
	pub fn sign(
		&mut self,
		lines: &[&str],
		at: Vec3,
		size: Vec2,
		n: Vec3,
		ink: [u8; 3],
		paper: Option<[u8; 3]>,
		glow: f32
	) {
		let m = self.lettering(lines, ink, paper, glow);
		self.b.deco(
			Rectangle::new(size.x, size.y).into(),
			&m,
			Transform::from_translation(at).looking_to(-n, Vec3::Y)
		);
	}

	/// Block capitals on a board, or on nothing.
	pub fn lettering(
		&mut self,
		lines: &[&str],
		ink: [u8; 3],
		paper: Option<[u8; 3]>,
		glow: f32
	) -> Handle<StandardMaterial> {
		let cols = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1);
		let (w, h) = (cols * 6 + 5, lines.len() * 10 + 3);
		let bg = paper.map_or([ink[0], ink[1], ink[2], 0], |p| [p[0], p[1], p[2], 255]);
		let mut data = bg.repeat(w * h);
		for (row, line) in lines.iter().enumerate() {
			let x0 = (w - line.chars().count() * 6 + 1) / 2;
			for (i, c) in line.chars().enumerate() {
				for (y, bits) in crate::slender::pages::glyph(c).iter().enumerate() {
					for x in (0..5).filter(|x| bits >> (4 - x) & 1 == 1) {
						let p = ((3 + row * 10 + y) * w + x0 + i * 6 + x) * 4;
						data[p..p + 4].copy_from_slice(&[ink[0], ink[1], ink[2], 255]);
					}
				}
			}
		}
		let image = self.images.add(Image::new(
			bevy::render::render_resource::Extent3d {
				width:                 w as u32,
				height:                h as u32,
				depth_or_array_layers: 1
			},
			bevy::render::render_resource::TextureDimension::D2,
			data,
			bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
			bevy::asset::RenderAssetUsages::default()
		));
		self.mats.add(StandardMaterial {
			base_color_texture: Some(image.clone()),
			emissive: LinearRgba::rgb(glow, glow, glow),
			emissive_texture: (glow > 0.0).then_some(image),
			perceptual_roughness: 0.8,
			alpha_mode: if paper.is_some() { AlphaMode::Opaque } else { AlphaMode::Mask(0.5) },
			..default()
		})
	}

	fn table(
		&mut self,
		min: Vec3,
		max: Vec3,
		top: &Mat
	) {
		self.b.wall(Vec3::new(min.x, max.y - 0.05, min.z), max, top);
		for (x, z) in [
			(min.x + 0.06, min.z + 0.06),
			(max.x - 0.06, min.z + 0.06),
			(min.x + 0.06, max.z - 0.06),
			(max.x - 0.06, max.z - 0.06)
		] {
			self.b.rod(
				Vec3::new(x, min.y, z),
				Vec3::new(x, max.y - 0.05, z),
				0.025,
				&self.k.steel
			);
		}
		self.b.invisible(min, max);
	}

	/// A square light panel in the ceiling's grid, and its light if it has any.
	fn tube(
		&mut self,
		at: Vec3,
		bad: Option<f32>
	) {
		// In the middle of one of the ceiling's tiles.
		let snap = |a: f32| ((a / TILE).floor() + 0.5) * TILE;
		let at = Vec3::new(snap(at.x), at.y, snap(at.z));
		let panel = if bad.is_some() {
			self.mats.add(StandardMaterial {
				base_color_texture: Some(self.face.clone()),
				emissive: GLOW,
				emissive_texture: Some(self.face.clone()),
				..default()
			})
		} else {
			self.dead.clone()
		};
		self.b.commands.spawn((
			Mesh3d(self.panel.clone()),
			MeshMaterial3d(panel.clone()),
			Transform::from_translation(at)
		));
		let Some(bad) = bad else { return };
		// (The gym's hang from the beams, three times as high.)
		let high = at.y % LEVEL > 3.5;
		self.b.commands.spawn((
			SpotLight {
				color: Color::srgb(0.86, 1.0, 0.9),
				intensity: if high { 900_000.0 } else { 90_000.0 },
				range: if high { 22.0 } else { 9.0 },
				radius: 0.2,
				inner_angle: 0.5,
				outer_angle: 1.25,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_translation(at - Vec3::Y * 0.05).looking_to(Vec3::NEG_Y, Vec3::X),
			Tube {
				panel,
				seed: self.rng.range(0.0, 100.0),
				bad,
				glow: GLOW
			}
		));
	}
}

pub fn dress(
	b: &mut Builder,
	k: &Kit,
	assets: &AssetServer,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng
) {
	let raw = &k.raw;
	let panel = b.meshes.add(crate::world::box_mesh(
		Vec3::new(TILE - 0.02, 0.03, TILE - 0.02),
		Vec3::splat(TILE * 0.5),
		1.0 / TILE
	));
	let face = super::surfaces::panel(images);
	let dead = mats.add(StandardMaterial {
		base_color: Color::srgb(0.6, 0.62, 0.62),
		base_color_texture: Some(face.clone()),
		perceptual_roughness: 0.3,
		..default()
	});
	let mut p = Put {
		b,
		k,
		assets,
		mats,
		images,
		rng,
		walls: Vec::new(),
		panel,
		face,
		dead
	};
	lockers(&mut p);
	let mut blackboards = [
		vec!["DO NOT LET HIM IN", "", "HE IS NOT STAFF"],
		vec!["HOMEWORK", "", "FIND THE WAY OUT"],
		vec!["TODAY WE COUNT", "THE ONES LEFT", "", "19 18 17 16"],
		vec!["BE QUIET", "HE HEARS DRAWERS"],
		vec!["IF THE LIGHTS GO", "STAY IN YOUR SEATS"],
		vec!["ATTENDANCE", "", "0"],
		vec!["I WILL NOT RUN", "I WILL NOT RUN", "I WILL NOT RUN", "I WILL RUN"]
	]
	.into_iter()
	.cycle();
	for r in rooms() {
		room(&mut p, &r, &mut blackboards);
		// Its name by the door, where you can read it from the corridor.
		let name = r.name.to_uppercase();
		let words = name.len() as f32;
		p.sign(
			&[&name],
			Vec3::new(r.door() + 1.15, r.y() + 1.75, r.side * (CORR - 0.012)),
			Vec2::new((words * 0.055).max(0.4), 0.15),
			Vec3::new(0.0, 0.0, -r.side),
			[235, 232, 220],
			Some([34, 46, 78]),
			0.0
		);
		// One room in three has a light that still tries.
		let lit = p.rng.chance(0.33).then(|| p.rng.range(0.3, 0.9));
		let n = ((r.x1 - r.x0) / 2.4).floor().max(1.0) as usize;
		for i in 0..n {
			let x = r.x0 + (i as f32 + 0.5) * (r.x1 - r.x0) / n as f32;
			for z in [3.6f32, 6.3] {
				let on = lit.filter(|_| z < 5.0 && (i == 1 || i == 5));
				p.tube(Vec3::new(x, r.y() + 3.29, r.side * z), on);
			}
		}
	}
	// The corridors' lights, most of them dead.
	for f in 0..FLOORS {
		let mut x = corridor_from(f) + 1.8;
		let mut i = f;
		while x < X1 - 1.0 {
			let on = (i % 6 == 0).then(|| if i % 12 == 0 { 0.05 } else { 0.55 });
			p.tube(Vec3::new(x, f as f32 * LEVEL + 3.29, 0.1), on);
			x += 2.4;
			i += 1;
		}
	}
	gym(&mut p);
	signs(&mut p);
	for r in rooms() {
		if matches!(r.kind, Kind::Store | Kind::Kitchen | Kind::Changing) {
			continue;
		}
		// Inside, on the corridor wall past the door, and on the wall facing the board.
		let mut x = r.door() + p.rng.range(1.3, 2.4);
		while x < r.x1 - 0.7 {
			let y = r.y() + p.rng.range(1.55, 1.75);
			p.walls.push((Vec3::new(x, y, r.side * (CORR + T)), Vec3::Z * r.side, 0.72));
			x += p.rng.range(1.6, 4.2);
		}
		p.walls.push((
			Vec3::new(if r.x1 == X1 { X1 } else { r.x1 - T * 0.5 }, r.y() + 1.6, r.side * 3.2),
			Vec3::NEG_X,
			0.72
		));
	}
	for z in [-2.3f32, 2.2, 3.2] {
		p.walls.push((Vec3::new(GYM - T, 1.7, z), Vec3::NEG_X, 0.75));
	}
	super::yard::posters(&mut p);
	super::yard::build(&mut p, raw);
}

/// Rows of them down both sides of every corridor, between the doors.
fn lockers(p: &mut Put) {
	let (body, gaps, handles) = locker_meshes(p.b.meshes);
	let rooms = rooms();
	let mut spots = Vec::new();
	for f in 0..FLOORS {
		let y = f as f32 * LEVEL;
		for side in [-1.0f32, 1.0] {
			let mut busy: Vec<(f32, f32)> = rooms
				.iter()
				.filter(|r| r.floor == f && r.side == side)
				.map(|r| (r.door() - 0.9, r.door() + 1.9))
				.collect();
			if side < 0.0 {
				busy.extend(STAIRS.iter().map(|s| (s - 0.2, s + STAIR_W + 0.2)));
				if f == 0 {
					busy.push((-2.6, 5.6));
				}
			}
			let m = p.k.lockers[(f + usize::from(side > 0.0)) % 3].clone();
			let mut x = corridor_from(f) + 1.0;
			while x + 0.9 < X1 - 0.5 {
				if let Some(s) = busy.iter().find(|s| x < s.1 && x + 0.9 > s.0) {
					x = s.1;
					continue;
				}
				if p.rng.chance(0.2) {
					// Bare wall: a poster at eye height.
					p.walls.push((Vec3::new(x + 0.45, y + 1.6, side * CORR), Vec3::Z * -side, 0.72));
					x += 0.9;
					continue;
				}
				let at = Vec3::new(x + 0.45, y, side * (CORR - 0.2));
				let turn = Quat::from_rotation_y(if side > 0.0 { PI } else { 0.0 });
				for (mesh, m) in [(&body, &m), (&gaps, &p.k.dark), (&handles, &p.k.chrome)] {
					p.b.commands.spawn((
						Mesh3d(mesh.clone()),
						MeshMaterial3d(m.clone()),
						Transform::from_translation(at).with_rotation(turn),
						Loose
					));
				}
				// One door hanging open, here and there.
				let ajar = p.rng.chance(0.12);
				if !ajar {
					// Any of the others will have you.
					let spot = super::hide::Spot::new(at, side);
					p.b.commands.spawn((Transform::from_translation(at), spot.prompt(spots.len()), Loose));
					spots.push(spot);
				}
				if ajar {
					let a = p.rng.range(0.5, 1.5);
					let hinge = at + Vec3::new(-0.15, 0.95, -side * 0.21);
					let out = Vec3::new(a.cos(), 0.0, -side * a.sin()) * 0.14;
					p.b.deco(
						Mesh::from(Cuboid::new(0.28, 1.7, 0.015))
							.with_generated_tangents()
							.unwrap_or_else(|_| Cuboid::new(0.28, 1.7, 0.015).into()),
						&m,
						Transform::from_translation(hinge + out).with_rotation(Quat::from_rotation_y(side * a))
					);
				}
				p.b.invisible(at - Vec3::new(0.45, 0.0, 0.2), at + Vec3::new(0.45, 1.85, 0.2));
				// And now and then one up over the lockers.
				if p.rng.chance(0.2) {
					p.walls.push((Vec3::new(x + 0.45, y + 2.5, side * CORR), Vec3::Z * -side, 0.62));
				}
				x += 0.9;
			}
		}
	}
	p.b.commands.insert_resource(super::hide::Spots(spots));
}

/// Three lockers side by side, fronts towards +z: the painted steel, everything dark on it,
/// and the handles.
fn locker_meshes(meshes: &mut Assets<Mesh>) -> (Handle<Mesh>, Handle<Mesh>, Handle<Mesh>) {
	let mut steel: Option<Mesh> = None;
	let mut body = Mesh::from(Cuboid::new(0.9, 1.85, 0.38)).translated_by(Vec3::new(0.0, 0.925, -0.01));
	let mut dark: Option<Mesh> = None;
	let mut put = |size: Vec3, at: Vec3| {
		let m = Mesh::from(Cuboid::from_size(size)).translated_by(at);
		match &mut dark {
			Some(d) => {
				let _ = d.merge(&m);
			}
			d => *d = Some(m)
		}
	};
	put(Vec3::new(0.9, 0.08, 0.385), Vec3::new(0.0, 0.04, -0.005));
	for i in 0..3 {
		let x = -0.3 + i as f32 * 0.3;
		let _ = body.merge(&Mesh::from(Cuboid::new(0.275, 1.7, 0.02)).translated_by(Vec3::new(x, 0.96, 0.188)));
		for j in 0..4 {
			put(
				Vec3::new(0.15, 0.012, 0.006),
				Vec3::new(x, 1.66 - j as f32 * 0.035, 0.199)
			);
			put(
				Vec3::new(0.15, 0.012, 0.006),
				Vec3::new(x, 0.32 - j as f32 * 0.035, 0.199)
			);
		}
		// A recessed plate with the latch standing out of it, and the number above.
		put(Vec3::new(0.05, 0.17, 0.004), Vec3::new(x + 0.095, 1.0, 0.199));
		for (size, at) in [
			(Vec3::new(0.02, 0.11, 0.022), Vec3::new(x + 0.095, 1.0, 0.212)),
			(Vec3::new(0.06, 0.028, 0.004), Vec3::new(x, 1.45, 0.2))
		] {
			let m = Mesh::from(Cuboid::from_size(size)).translated_by(at);
			match &mut steel {
				Some(s) => {
					let _ = s.merge(&m);
				}
				s => *s = Some(m)
			}
		}
	}
	// (The dents in the metal need tangents.)
	let _ = body.generate_tangents();
	(meshes.add(body), meshes.add(dark.unwrap()), meshes.add(steel.unwrap()))
}

fn room<'a>(
	p: &mut Put,
	r: &Room,
	boards: &mut impl Iterator<Item = Vec<&'a str>>
) {
	let (y, s) = (r.y(), r.side);
	let at = |x: f32, z: f32| Vec3::new(x, y, s * z);
	// Facing into the room from the west wall, and back at it.
	let (west, east) = (r.x0 + T * 0.5, r.x1 - T * 0.5);
	match r.kind {
		Kind::Class => {
			board(p, west, y, s, &boards.next().unwrap());
			p.model("metal_office_desk", at(west + 0.75, 5.0), FRAC_PI_2, Vec2::new(0.8, 0.4), 0.78);
			let mut x = west + 3.6;
			while x < east - 1.4 {
				for z in [3.9f32, 5.2, 6.5] {
					if p.rng.chance(0.14) {
						continue;
					}
					let turn = p.rng.range(-0.12, 0.12);
					p.model("SchoolDesk_01", at(x, z), FRAC_PI_2 + turn, Vec2::new(0.35, 0.27), 0.78);
					let back = p.rng.range(0.5, 0.75);
					p.model("SchoolChair_01", at(x + back, z), -FRAC_PI_2 + turn * 3.0, Vec2::ZERO, 0.0);
				}
				x += 1.75;
			}
		}
		Kind::Lab => {
			board(p, west, y, s, &boards.next().unwrap());
			let mut x = west + 3.7;
			while x < east - 1.4 {
				let top = p.k.raw.clone();
				let (a, c) = (at(x - 0.4, 3.8), at(x + 0.4, 6.9));
				p.table(
					Vec3::new(a.x, y, a.z.min(c.z)),
					Vec3::new(c.x, y + 0.92, a.z.max(c.z)),
					&top
				);
				for z in [4.3f32, 5.4, 6.4] {
					let yaw = p.rng.f() * 6.0;
					p.model("metal_stool_01", at(x + 0.75, z), yaw, Vec2::splat(0.18), 0.5);
				}
				let side = if p.rng.chance(0.5) { "bleach_bottle" } else { "medical_box" };
				let yaw = p.rng.f() * 6.0;
				p.model(side, at(x, 4.6) + Vec3::Y * 0.92, yaw, Vec2::ZERO, 0.0);
				x += 2.3;
			}
		}
		Kind::Library => {
			let mut x = r.x0 + 4.4;
			while x < r.x1 - 5.0 {
				for z in [4.6f32, 6.4] {
					for (dx, yaw) in [(-0.2, -FRAC_PI_2), (0.2, FRAC_PI_2)] {
						p.model("wooden_bookshelf_worn", at(x + dx, z), yaw, Vec2::new(0.75, 0.2), 1.9);
					}
				}
				x += 2.3;
			}
			let top = p.k.wood.clone();
			let (a, c) = (at(r.x1 - 4.2, 4.3), at(r.x1 - 2.2, 5.4));
			p.table(
				Vec3::new(a.x, y, a.z.min(c.z)),
				Vec3::new(c.x, y + 0.75, a.z.max(c.z)),
				&top
			);
			p.model("book_encyclopedia_set_01", at(r.x1 - 3.4, 4.8) + Vec3::Y * 0.75, 0.4, Vec2::ZERO, 0.0);
			p.model("painted_wooden_chair_01", at(r.x1 - 3.2, 6.0), 0.3, Vec2::splat(0.2), 0.9);
		}
		Kind::Cafeteria => {
			let mut x = r.x0 + 4.6;
			while x < r.x1 - 2.2 {
				let top = p.k.white_top();
				let wood = p.k.wood.clone();
				let (z0, z1) = if s > 0.0 { (3.9, 6.9) } else { (-6.9, -3.9) };
				p.table(
					Vec3::new(x - 0.4, y, z0),
					Vec3::new(x + 0.4, y + 0.76, z1),
					&top
				);
				for d in [-0.72f32, 0.72] {
					p.table(
						Vec3::new(x + d - 0.15, y, z0),
						Vec3::new(x + d + 0.15, y + 0.45, z1),
						&wood
					);
				}
				x += 2.75;
			}
			p.model("metal_trash_can", at(r.x0 + 0.7, 3.2), 0.0, Vec2::splat(0.25), 0.7);
		}
		Kind::Kitchen => {
			let steel = Mat {
				handle: p.k.steel.clone(),
				tile:   1.0
			};
			let (z0, z1) = if s > 0.0 { (4.4, 5.3) } else { (-5.3, -4.4) };
			p.table(Vec3::new(r.x0 + 3.4, y, z0), Vec3::new(r.x1 - 1.4, y + 0.92, z1), &steel);
			for (i, name) in ["pot_enamel_01", "bleach_bottle", "pot_enamel_01"].into_iter().enumerate() {
				p.model(
					name,
					at(r.x0 + 4.0 + i as f32 * 1.1, 4.8) + Vec3::Y * 0.92,
					i as f32,
					Vec2::ZERO,
					0.0
				);
			}
			p.model("steel_frame_shelves_02", at((r.x0 + r.x1) * 0.5, 7.6), 0.0, Vec2::new(0.6, 0.25), 1.8);
		}
		Kind::Music => {
			for i in 0..7 {
				let a = 0.35 + i as f32 * 0.4;
				let c = at(east - 1.85, 5.0);
				let out = Vec3::new(a.cos(), 0.0, s * a.sin() - s * 0.4) * 1.5;
				p.model("SchoolChair_01", c + out, a * s, Vec2::splat(0.2), 0.8);
			}
			// An upright piano against the wall.
			let (z0, z1) = if s > 0.0 { (4.3, 5.8) } else { (-5.8, -4.3) };
			p.b.solid(Vec3::new(west, y, z0), Vec3::new(west + 0.45, y + 1.25, z1), &p.k.dark);
			p.b.solid(Vec3::new(west + 0.45, y + 0.62, z0), Vec3::new(west + 0.7, y + 0.72, z1), &p.k.dark);
			deco(
				p.b,
				Vec3::new(west + 0.5, y + 0.72, z0 + 0.06),
				Vec3::new(west + 0.69, y + 0.735, z1 - 0.06),
				&p.k.line
			);
		}
		Kind::Nurse => {
			p.model("old_bed_frame", at(east - 1.3, 5.2), 0.0, Vec2::new(0.45, 1.0), 0.6);
			p.model("metal_office_desk", at(west + 0.75, 5.0), FRAC_PI_2, Vec2::new(0.8, 0.4), 0.78);
			p.model("medical_box", at(west + 0.7, 5.2) + Vec3::Y * 0.77, 1.2, Vec2::ZERO, 0.0);
			p.model("wheelchair_01", at(west + 4.0, 4.4), 2.4, Vec2::splat(0.3), 0.9);
		}
		Kind::Office => {
			let mut x = r.x0 + 4.3;
			while x < r.x1 - 1.6 {
				p.model("metal_office_desk", at(x, 5.2), 0.0, Vec2::new(0.8, 0.4), 0.78);
				p.model("painted_wooden_chair_01", at(x, 6.2), PI, Vec2::splat(0.2), 0.9);
				p.model("desk_lamp_arm_01", at(x + 0.5, 5.2) + Vec3::Y * 0.77, 0.7, Vec2::ZERO, 0.0);
				x += 2.5;
			}
			p.model("potted_plant_01", at(r.x0 + 0.6, 4.6), 0.0, Vec2::splat(0.2), 0.8);
			p.model("wooden_bookshelf_worn", at(west + 0.25, 5.9), FRAC_PI_2, Vec2::new(0.75, 0.2), 1.9);
		}
		Kind::Changing => {
			p.model("painted_wooden_bench", at(r.x0 + 4.0, 4.4), 0.0, Vec2::new(0.57, 0.24), 0.45);
			p.model("painted_wooden_bench", at(r.x0 + 4.0, 5.9), 0.0, Vec2::new(0.57, 0.24), 0.45);
		}
		Kind::Store => {
			p.model("steel_frame_shelves_02", at(r.x0 + 4.0, 5.2), 0.0, Vec2::new(0.6, 0.25), 1.8);
			p.model("cardboard_box_01", at(r.x0 + 3.7, 4.1), 0.5, Vec2::splat(0.25), 0.4);
			p.model("wooden_broom", at(r.x0 + 0.3, 4.8), 0.0, Vec2::ZERO, 0.0);
			p.model("trashbag", at(r.x0 + 4.7, 4.0), 2.0, Vec2::splat(0.25), 0.5);
		}
		Kind::Computers => {
			let mut x = r.x0 + 3.9;
			while x < r.x1 - 1.2 {
				for z in [4.2f32, 5.9] {
					p.model("SchoolDesk_01", at(x, z), FRAC_PI_2, Vec2::new(0.35, 0.27), 0.78);
					p.model("Television_01", at(x, z) + Vec3::Y * 0.74, FRAC_PI_2, Vec2::ZERO, 0.0);
					p.model("SchoolChair_01", at(x + 0.65, z), -FRAC_PI_2, Vec2::ZERO, 0.0);
				}
				x += 1.7;
			}
		}
		Kind::Art => {
			for (i, (x, z)) in [(4.4f32, 4.4f32), (6.4, 5.8), (8.6, 4.5)].into_iter().enumerate() {
				p.model(
					"standing_chalkboard_01",
					at(r.x0 + x, z),
					0.6 + i as f32 * 1.1,
					Vec2::splat(0.35),
					1.4
				);
				p.model("metal_stool_01", at(r.x0 + x + 0.7, z + 0.5), 0.0, Vec2::splat(0.18), 0.5);
			}
			p.model("spray_paint_bottles", at(r.x0 + 5.6, 4.0), 0.4, Vec2::ZERO, 0.0);
		}
	}
	if matches!(r.kind, Kind::Class | Kind::Lab | Kind::Office | Kind::Library) {
		// (It faces out along its own +z.)
		p.model(
			"wall_clock",
			Vec3::new(east - 0.02, y + 2.5, s * 5.0),
			-FRAC_PI_2,
			Vec2::ZERO,
			0.0
		);
	}
}

/// A chalkboard on the west wall with something on it.
fn board(
	p: &mut Put,
	x: f32,
	y: f32,
	s: f32,
	lines: &[&str]
) {
	let z = s * 5.0;
	deco(
		p.b,
		Vec3::new(x, y + 0.95, z - 1.5),
		Vec3::new(x + 0.03, y + 2.35, z + 1.5),
		&p.k.trim
	);
	deco(
		p.b,
		Vec3::new(x + 0.01, y + 1.0, z - 1.45),
		Vec3::new(x + 0.035, y + 2.3, z + 1.45),
		&p.k.board
	);
	deco(
		p.b,
		Vec3::new(x, y + 0.92, z - 1.5),
		Vec3::new(x + 0.1, y + 0.95, z + 1.5),
		&p.k.trim
	);
	let cols = lines.iter().map(|l| l.len()).max().unwrap_or(1) as f32 * 6.0 + 5.0;
	let rows = lines.len() as f32 * 10.0 + 3.0;
	let scale = (2.6 / cols).min(1.15 / rows);
	p.sign(
		lines,
		Vec3::new(x + 0.04, y + 1.65, z),
		Vec2::new(cols, rows) * scale,
		Vec3::X,
		[214, 218, 208],
		None,
		0.0
	);
}

fn gym(p: &mut Put) {
	for (i, x) in [-46.0f32, -36.0].into_iter().enumerate() {
		let bad = if i == 0 { 0.35 } else { 0.8 };
		p.tube(Vec3::new(x, 2.0 * LEVEL - 0.95, 0.0), Some(bad));
	}
	// The balls nobody put away.
	let ball = p.mats.add(StandardMaterial {
		base_color: Color::srgb(0.55, 0.22, 0.07),
		perceptual_roughness: 0.75,
		..default()
	});
	for (x, z) in [(-43.0f32, 3.1f32), (-38.2, -2.6), (-50.6, -6.4)] {
		p.b.deco(Sphere::new(0.12).into(), &ball, Transform::from_xyz(x, 0.134, z));
	}
}

fn signs(p: &mut Put) {
	let green = [40, 255, 120];
	let dark = Some([4, 26, 12]);
	let size = Vec2::new(0.55, 0.2);
	// The ways out.
	let mid = (FRONT.0 + FRONT.1) * 0.5;
	p.sign(&["EXIT"], Vec3::new(mid, 2.85, -Z + 0.02), size, Vec3::Z, green, dark, 2.5);
	p.sign(
		&["EXIT"],
		Vec3::new(X0 + 0.02, 2.65, (FIRE.0 + FIRE.1) * 0.5),
		size,
		Vec3::X,
		green,
		dark,
		2.5
	);
	for s in STAIRS {
		for f in 0..FLOORS {
			let n = format!("FLOOR {f}");
			let n = if f == 0 { "GROUND" } else { n.as_str() };
			p.sign(
				&["STAIRS", n],
				Vec3::new(s + 3.0, f as f32 * LEVEL + 3.15, -CORR + 0.012),
				Vec2::new(0.9, 0.28),
				Vec3::Z,
				[235, 232, 220],
				Some([34, 46, 78]),
				0.0
			);
		}
	}
	// Across the front.
	p.sign(
		&["HOLLOWAY HIGH SCHOOL"],
		Vec3::new(mid, 4.1, -Z - 0.32),
		Vec2::new(9.0, 0.93),
		Vec3::NEG_Z,
		[226, 222, 206],
		None,
		0.0
	);
	p.sign(
		&["GO HAWKS"],
		Vec3::new(GYM - T - 0.015, 6.0 + 1.6, 0.0),
		Vec2::new(5.0, 1.2),
		Vec3::NEG_X,
		[150, 30, 26],
		None,
		0.0
	);
}
