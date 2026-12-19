//! What the mall's made of: shapes gathered by material, stone and wood from photographs, and
//! shop signs drawn from real typefaces.

use std::{collections::HashMap, f32::consts::TAU};

use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, prelude::*, mesh::Indices, mesh::PrimitiveTopology, render::render_resource::Extent3d, render::render_resource::TextureDimension, render::render_resource::TextureFormat};

use crate::{
	textures::{with_mips, Rng},
	world::Aabb
};

/// The mall's surfaces. (The coloured ones take the colour of whatever's put in them.)
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum M {
	/// The concourse's tiles; the dark ones along its edges.
	Field,
	Edge,
	Cream,
	Rose,
	Dark,
	Granite,
	White,
	Black,
	/// Boards underfoot; varnished timber.
	Boards,
	Timber,
	Steel,
	Glass,
	Warm,
	Cool,
	Paint,
	Gloss,
	Cloth,
	Block,
	Concrete,
	Water
}

#[derive(Default)]
pub struct Geo {
	pos: Vec<Vec3>,
	nor: Vec<Vec3>,
	uv:  Vec<Vec2>,
	tan: Vec<[f32; 4]>,
	col: Vec<[f32; 4]>,
	idx: Vec<u32>
}

pub fn rgb(
	r: u8,
	g: u8,
	b: u8
) -> [f32; 4] {
	Color::srgb_u8(r, g, b).to_linear().to_f32_array()
}

const PLAIN: [f32; 4] = [1.0; 4];

impl Geo {
	/// Four corners in order round it, each with the way it faces and where it is on its picture.
	pub fn face(
		&mut self,
		p: [Vec3; 4],
		n: [Vec3; 4],
		uv: [Vec2; 4],
		c: [f32; 4]
	) {
		let base = self.pos.len() as u32;
		let (e1, e2) = (p[1] - p[0], p[3] - p[0]);
		let (d1, d2) = (uv[1] - uv[0], uv[3] - uv[0]);
		let det = d1.x * d2.y - d1.y * d2.x;
		let (t, b) = if det.abs() > 1e-9 {
			((e1 * d2.y - e2 * d1.y) / det, (e2 * d1.x - e1 * d2.x) / det)
		} else {
			(e1, e2)
		};
		for i in 0..4 {
			let t = (t - n[i] * t.dot(n[i])).normalize_or(Vec3::X);
			let w = if n[i].cross(t).dot(b) < 0.0 { -1.0 } else { 1.0 };
			self.pos.push(p[i]);
			self.nor.push(n[i]);
			self.uv.push(uv[i]);
			self.tan.push([t.x, t.y, t.z, w]);
			self.col.push(c);
		}
		let round = e1.cross(p[2] - p[0]) + (p[2] - p[0]).cross(e2);
		let order = if round.dot(n[0] + n[2]) >= 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
		self.idx.extend(order.map(|i| base + i));
	}

	/// A flat patch, its picture laid out in metres from the world's own origin.
	pub fn flat(
		&mut self,
		p: [Vec3; 4],
		n: Vec3,
		c: [f32; 4]
	) {
		let at = |p: Vec3| {
			let a = n.abs();
			if a.y >= a.x && a.y >= a.z {
				Vec2::new(p.x, p.z)
			} else if a.x > a.z {
				Vec2::new(p.z, -p.y)
			} else {
				Vec2::new(p.x, -p.y)
			}
		};
		self.face(p, [n; 4], p.map(at), c);
	}

	pub fn bx(
		&mut self,
		a: Vec3,
		b: Vec3,
		c: [f32; 4]
	) {
		let (a, b) = (a.min(b), a.max(b));
		self.turned((a + b) * 0.5, (b - a) * 0.5, Quat::IDENTITY, c);
	}

	/// A box, `h` half its size, turned.
	pub fn turned(
		&mut self,
		at: Vec3,
		h: Vec3,
		q: Quat,
		c: [f32; 4]
	) {
		for (n, u, v) in [
			(Vec3::X, Vec3::Z, Vec3::Y),
			(Vec3::NEG_X, Vec3::Z, Vec3::Y),
			(Vec3::Y, Vec3::X, Vec3::Z),
			(Vec3::NEG_Y, Vec3::X, Vec3::Z),
			(Vec3::Z, Vec3::X, Vec3::Y),
			(Vec3::NEG_Z, Vec3::X, Vec3::Y)
		] {
			let k = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
			let local = k.map(|(a, b)| (n + u * a + v * b) * h);
			let uv = local.map(|p| {
				let w = p + at;
				if n.y.abs() > 0.5 {
					Vec2::new(w.x, w.z)
				} else {
					Vec2::new(w.dot(u), -w.y)
				}
			});
			self.face(local.map(|p| at + q * p), [q * n; 4], uv, c);
		}
	}

	/// A round bar from `a` to `b`, its ends shut.
	pub fn rod(
		&mut self,
		a: Vec3,
		b: Vec3,
		r: f32,
		n: usize,
		c: [f32; 4]
	) {
		self.tube(&[a, b], r, n, c);
	}

	/// A round bar through several points.
	pub fn tube(
		&mut self,
		line: &[Vec3],
		r: f32,
		n: usize,
		c: [f32; 4]
	) {
		let ring = |i: usize| {
			let d = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec3::Y);
			let side = if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
			let u = d.cross(side).normalize();
			(u, d.cross(u))
		};
		let at = |i: usize, k: usize| {
			let a = k as f32 / n as f32 * TAU;
			let (u, v) = ring(i);
			u * a.cos() + v * a.sin()
		};
		let mut along = 0.0;
		for i in 0..line.len() - 1 {
			let len = line[i].distance(line[i + 1]);
			for k in 0..n {
				let ns = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
				let round = |k: usize| k as f32 / n as f32 * TAU * r;
				self.face(
					[line[i] + ns[0] * r, line[i + 1] + ns[1] * r, line[i + 1] + ns[2] * r, line[i] + ns[3] * r],
					ns,
					[
						Vec2::new(round(k), along),
						Vec2::new(round(k), along + len),
						Vec2::new(round(k + 1), along + len),
						Vec2::new(round(k + 1), along)
					],
					c
				);
			}
			along += len;
		}
		for (i, s) in [(0, -1.0f32), (line.len() - 1, 1.0)] {
			let d = (line[i.max(1)] - line[i.max(1) - 1]).normalize() * s;
			for k in 0..n {
				let p = [line[i], line[i] + at(i, k) * r, line[i] + at(i, k + 1) * r, line[i]];
				self.face(p, [d; 4], p.map(|p| Vec2::new(p.x, p.z)), c);
			}
		}
	}

	/// Skin over ovals one above the other: (middle, half width, half depth), turned by `q`
	/// about the first one's middle.
	pub fn skin(
		&mut self,
		at: Vec3,
		q: Quat,
		ovals: &[(Vec3, f32, f32)],
		n: usize,
		c: [f32; 4]
	) {
		let p = |i: usize, k: usize| {
			let a = k as f32 / n as f32 * TAU;
			let (m, w, d) = ovals[i];
			m + Vec3::new(a.cos() * w, 0.0, a.sin() * d)
		};
		let nor = |i: usize, k: usize| {
			let a = k as f32 / n as f32 * TAU;
			let (_, w, d) = ovals[i];
			let (lo, hi) = (ovals[i.saturating_sub(1)], ovals[(i + 1).min(ovals.len() - 1)]);
			let out = Vec3::new(a.cos() * d.max(0.01), 0.0, a.sin() * w.max(0.01)).normalize();
			let up = Vec3::new(
				hi.0.x - lo.0.x + a.cos() * (hi.1 - lo.1),
				(hi.0.y - lo.0.y).max(1e-3),
				hi.0.z - lo.0.z + a.sin() * (hi.2 - lo.2)
			)
			.normalize();
			(out - up * out.dot(up)).normalize_or(Vec3::Y)
		};
		for i in 0..ovals.len() - 1 {
			for k in 0..n {
				let pts = [p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)];
				let ns = [nor(i, k), nor(i + 1, k), nor(i + 1, k + 1), nor(i, k + 1)];
				self.face(pts.map(|p| at + q * p), ns.map(|n| q * n), pts.map(|p| Vec2::new(p.x + p.z, -p.y)), c);
			}
		}
		for (i, s) in [(0, -1.0f32), (ovals.len() - 1, 1.0)] {
			for k in 0..n {
				let pts = [ovals[i].0, p(i, k), p(i, k + 1), ovals[i].0];
				self.face(pts.map(|p| at + q * p), [q * Vec3::Y * s; 4], pts.map(|p| Vec2::new(p.x, p.z)), c);
			}
		}
	}

	/// An upright band along a line on the floor, facing `s` to the right of the way it goes.
	pub fn band(
		&mut self,
		line: &[Vec2],
		round: bool,
		y: (f32, f32),
		s: f32,
		c: [f32; 4]
	) {
		let n = line.len();
		let at = |i: isize| {
			if round {
				line[i.rem_euclid(n as isize) as usize]
			} else {
				line[i.clamp(0, n as isize - 1) as usize]
			}
		};
		let out = |i: isize| {
			let d = (at(i + 1) - at(i - 1)).normalize_or(Vec2::X);
			Vec3::new(-d.y, 0.0, d.x) * s
		};
		let mut along = 0.0;
		for i in 0..(if round { n } else { n - 1 }) as isize {
			let (a, b) = (at(i), at(i + 1));
			let next = along + a.distance(b);
			let up = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
			self.face(
				[up(a, y.0), up(b, y.0), up(b, y.1), up(a, y.1)],
				[out(i), out(i + 1), out(i + 1), out(i)],
				[
					Vec2::new(along, -y.0),
					Vec2::new(next, -y.0),
					Vec2::new(next, -y.1),
					Vec2::new(along, -y.1)
				],
				c
			);
			along = next;
		}
	}

	/// The flat between two rings with as many points.
	pub fn washer(
		&mut self,
		a: &[Vec2],
		b: &[Vec2],
		y: f32,
		up: bool,
		c: [f32; 4]
	) {
		let n = a.len();
		for i in 0..n {
			let j = (i + 1) % n;
			self.flat(
				[a[i], a[j], b[j], b[i]].map(|p| Vec3::new(p.x, y, p.y)),
				if up { Vec3::Y } else { Vec3::NEG_Y },
				c
			);
		}
	}

	#[allow(clippy::type_complexity)]
	pub fn parts(self) -> (Vec<Vec3>, Vec<Vec3>, Vec<Vec2>, Vec<[f32; 4]>, Vec<u32>) {
		(self.pos, self.nor, self.uv, self.col, self.idx)
	}

	/// Is there anything in it?
	pub fn any(&self) -> bool {
		!self.idx.is_empty()
	}

	pub fn mesh(
		self,
		tile: f32
	) -> Mesh {
		Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
			.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
			.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.into_iter().map(|u| u / tile).collect::<Vec<_>>())
			.with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tan)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
			.with_inserted_indices(Indices::U32(self.idx))
	}
}

#[derive(Clone)]
pub struct Look {
	pub mats: HashMap<M, (Handle<StandardMaterial>, f32)>
}

/// Everything being built: shapes by material, and what's solid.
pub struct Lot<'a> {
	pub geo:  HashMap<M, Geo>,
	pub cols: &'a mut Vec<Aabb>
}

impl Lot<'_> {
	pub fn m(
		&mut self,
		m: M
	) -> &mut Geo {
		self.geo.entry(m).or_default()
	}
	pub fn bx(
		&mut self,
		m: M,
		a: Vec3,
		b: Vec3
	) {
		self.m(m).bx(a, b, PLAIN);
	}
	pub fn tint(
		&mut self,
		m: M,
		a: Vec3,
		b: Vec3,
		c: [f32; 4]
	) {
		self.m(m).bx(a, b, c);
	}
	pub fn hard(
		&mut self,
		a: Vec3,
		b: Vec3
	) {
		self.cols.push(Aabb::new(a, b));
	}
	pub fn solid(
		&mut self,
		m: M,
		a: Vec3,
		b: Vec3
	) {
		self.bx(m, a, b);
		self.hard(a, b);
	}
	/// Put up what's been gathered so far, and start again.
	pub fn flush(
		&mut self,
		commands: &mut Commands,
		meshes: &mut Assets<Mesh>,
		look: &Look
	) {
		for (m, g) in self.geo.drain() {
			if g.idx.is_empty() {
				continue;
			}
			let (mat, tile) = look.mats[&m].clone();
			let mut e = commands.spawn((Mesh3d(meshes.add(g.mesh(tile))), MeshMaterial3d(mat), Transform::default()));
			if matches!(m, M::Glass | M::Warm | M::Cool) {
				e.insert(NotShadowCaster);
			}
		}
	}
}

// ---- surfaces ----------------------------------------------------------------------------

type Raw = (usize, usize, Vec<u8>);

fn raw(
	set: &str,
	what: &str
) -> Option<Raw> {
	let f = crate::photo::assets_dir().join("textures").join(set).join(format!("{set}_{what}_2k.jpg"));
	let img = Image::from_buffer(
		&std::fs::read(&f).ok()?,
		bevy::image::ImageType::Extension("jpg"),
		bevy::image::CompressedImageFormats::NONE,
		true,
		bevy::image::ImageSampler::Default,
		RenderAssetUsages::default()
	)
	.map_err(|e| warn!("{}: {e}", f.display()))
	.ok()?;
	Some((img.width() as usize, img.height() as usize, img.data?))
}

fn finish(
	images: &mut Assets<Image>,
	n: usize,
	data: Vec<u8>,
	colour: bool
) -> Handle<Image> {
	let f = if colour { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
	let mut i = with_mips(n, n, 4, data, f);
	i.asset_usage = RenderAssetUsages::RENDER_WORLD;
	images.add(i)
}

/// A floor of square tiles cut from slabs: each tile's its own piece of stone, with a ground
/// edge and grout round it. `pick` says which slab, and how dark, for a tile.
fn laid(
	images: &mut Assets<Image>,
	slabs: &[Option<Raw>],
	across: usize,
	seed: u64,
	grout: [f32; 3],
	pick: impl Fn(usize, usize) -> (usize, [f32; 3])
) -> [Handle<Image>; 3] {
	const N: usize = 2048;
	let size = N / across;
	let mut rng = Rng::new(seed);
	let mut colour = vec![255u8; N * N * 4];
	let mut rough = vec![255u8; N * N * 4];
	let mut bump = vec![255u8; N * N * 4];
	for j in 0..across {
		for i in 0..across {
			let (slab, tint) = pick(i, j);
			let (ox, oy) = (rng.below(2048), rng.below(2048));
			let flip = rng.chance(0.5);
			let shade = rng.range(0.94, 1.04);
			// (Nobody lays them dead level.)
			let lean = (rng.range(-1.2, 1.2), rng.range(-1.2, 1.2));
			for y in 0..size {
				for x in 0..size {
					let at = ((j * size + y) * N + i * size + x) * 4;
					let (l, r) = (x as f32 + 0.5, (size - x) as f32 - 0.5);
					let (t, b) = (y as f32 + 0.5, (size - y) as f32 - 0.5);
					let e = l.min(r).min(t).min(b);
					let g = ((e - 1.0) / 1.2).clamp(0.0, 1.0);
					let stone = match slabs.get(slab).and_then(|s| s.as_ref()) {
						Some((w, h, d)) => {
							let (u, v) = if flip { (y, x) } else { (x, y) };
							let k = ((oy + v * 2) % h * w + (ox + u * 2) % w) * 4;
							[d[k] as f32, d[k + 1] as f32, d[k + 2] as f32]
						}
						None => [205.0, 192.0, 172.0]
					};
					for c in 0..3 {
						colour[at + c] = (grout[c] * (1.0 - g) + (stone[c] * tint[c] * shade).min(255.0) * g) as u8;
					}
					let k = (235.0 * (1.0 - g) + 255.0 * 0.45 * g) as u8;
					rough[at..at + 3].copy_from_slice(&[k, k, 0]);
					let edge = |near: f32, far: f32| {
						if near < 4.0 {
							(4.0 - near) * 9.0
						} else if far < 4.0 {
							-(4.0 - far) * 9.0
						} else {
							0.0
						}
					};
					bump[at] = (127.5 - edge(l, r) + lean.0) as u8;
					bump[at + 1] = (127.5 + edge(t, b) + lean.1) as u8;
				}
			}
		}
	}
	[
		finish(images, N, colour, true),
		finish(images, N, rough, false),
		finish(images, N, bump, false)
	]
}

pub fn look(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	block: &crate::world::Mat
) -> Look {
	let names = ["marble_cream", "marble_rose", "marble_black", "granite_pink", "wood_floor"];
	let slabs: Vec<Option<Raw>> = std::thread::scope(|s| {
		let jobs: Vec<_> = names.iter().map(|n| s.spawn(move || raw(n, "diff"))).collect();
		jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
	});
	let mut all = HashMap::new();
	// Runs of rose between the cream, stepping along as they go up, and the odd grey one.
	let field = laid(images, &slabs, 8, 3, [92.0, 84.0, 76.0], |i, j| {
		let run = (i + j * 3) % 8;
		match run {
			0 | 1 => (1, [0.86, 0.66, 0.55]),
			4 => (0, [0.8, 0.8, 0.82]),
			_ => (0, [0.98, 0.94, 0.86])
		}
	});
	let edge = laid(images, &slabs, 8, 5, [70.0, 66.0, 62.0], |_, _| (2, [0.95, 0.95, 0.98]));
	for (m, t, tile) in [(M::Field, field, 4.8), (M::Edge, edge, 2.4)] {
		let h = mats.add(StandardMaterial {
			base_color_texture: Some(t[0].clone()),
			metallic_roughness_texture: Some(t[1].clone()),
			normal_map_texture: Some(t[2].clone()),
			// Years of dust over the polish.
			base_color: Color::srgb(0.66, 0.62, 0.57),
			perceptual_roughness: 0.82,
			metallic: 0.0,
			reflectance: 0.3,
			..default()
		});
		all.insert(m, (h, tile));
	}
	let photo = |images: &mut Assets<Image>, set: &str, what: &str, colour: bool| {
		let f = crate::photo::assets_dir().join("textures").join(set).join(format!("{set}_{what}_2k.jpg"));
		crate::photo::load_image(&f, colour).map(|i| images.add(i))
	};
	// The photo sets, through the parallax (`crate::parallax`): real depth in the cracks,
	// the peeling, the grain. Each set's pictures are made once and shared.
	let names = ["marble_cream", "marble_rose", "marble_black", "granite_pink", "wood_floor", "peeling_painted_wall", "concrete_floor_damaged_01"];
	let sets: Vec<_> = crate::photo::load_sets(&names)
		.into_iter()
		.map(|s| {
			s.map(|s| {
				let arm = images.add(s.arm);
				(images.add(s.albedo), images.add(s.normal), arm, s.depth.map(|d| images.add(d)))
			})
		})
		.collect();
	// (material, set, tint, metres a repeat, how deep its relief is)
	for (m, set, tint, tile, deep) in [
		(M::Cream, 0, Color::srgb(0.8, 0.75, 0.68), 2.4, 0.002),
		(M::Rose, 1, Color::srgb(0.68, 0.5, 0.42), 2.4, 0.002),
		(M::Dark, 2, Color::srgb(0.8, 0.8, 0.8), 2.0, 0.002),
		(M::Granite, 3, Color::linear_rgb(0.75, 0.6, 0.54), 1.1, 0.003),
		(M::Boards, 4, Color::srgb(0.66, 0.6, 0.54), 2.4, 0.004),
		(M::Timber, 4, Color::srgb(0.46, 0.3, 0.2), 1.6, 0.004),
		// The white paint: gone grey, coming away in flakes.
		(M::White, 5, Color::srgb(0.74, 0.72, 0.68), 2.2, 0.006),
		(M::Concrete, 6, Color::srgb(0.75, 0.72, 0.68), 2.5, 0.006)
	] {
		let h = match &sets[set] {
			Some((albedo, normal, arm, depth)) => mats.add(StandardMaterial {
				base_color: tint,
				base_color_texture: Some(albedo.clone()),
				normal_map_texture: Some(normal.clone()),
				metallic_roughness_texture: Some(arm.clone()),
				occlusion_texture: Some(arm.clone()),
				// (Dusty: none of it shines the way it did.)
				perceptual_roughness: 1.0,
				metallic: 1.0,
				depth_map: depth.clone(),
				parallax_depth_scale: crate::parallax::scan_depth_scale(deep),
				max_parallax_layer_count: 24.0,
				parallax_mapping_method: bevy::pbr::ParallaxMappingMethod::Relief { max_steps: 4 },
				..default()
			}),
			None => mats.add(StandardMaterial {
				base_color: tint,
				perceptual_roughness: 0.85,
				..default()
			})
		};
		all.insert(m, (h, tile));
	}
	let mut plain = |m: M, c: [f32; 3], rough: f32, metal: f32, glow: LinearRgba| {
		let h = mats.add(StandardMaterial {
			base_color: Color::srgb(c[0], c[1], c[2]),
			perceptual_roughness: rough,
			metallic: metal,
			emissive: glow,
			..default()
		});
		all.insert(m, (h, 1.0));
	};
	let off = LinearRgba::BLACK;
	plain(M::Black, [0.03, 0.03, 0.032], 0.38, 0.6, off);
	plain(M::Steel, [0.62, 0.62, 0.63], 0.32, 1.0, off);
	plain(M::Warm, [1.0, 0.92, 0.8], 0.6, 0.0, LinearRgba::rgb(13.0, 9.6, 6.0));
	plain(M::Cool, [0.95, 0.97, 1.0], 0.6, 0.0, LinearRgba::rgb(9.0, 10.0, 11.0));
	plain(M::Paint, [1.0, 1.0, 1.0], 0.7, 0.0, off);
	plain(M::Gloss, [1.0, 1.0, 1.0], 0.3, 0.0, off);
	plain(M::Cloth, [1.0, 1.0, 1.0], 0.95, 0.0, off);
	plain(M::Water, [0.012, 0.03, 0.034], 0.06, 0.0, off);
	// Filmed over with grime.
	let glass = mats.add(StandardMaterial {
		base_color: Color::srgba(0.5, 0.52, 0.46, 0.3),
		perceptual_roughness: 0.4,
		reflectance: 0.55,
		alpha_mode: AlphaMode::Blend,
		cull_mode: None,
		..default()
	});
	all.insert(M::Glass, (glass, 1.0));
	// (Its own copy: the school's blocks stay clean.)
	let mut grimy = mats.get(&block.handle).cloned().unwrap_or_default();
	grimy.base_color = Color::srgb(0.6, 0.57, 0.52);
	grimy.perceptual_roughness = 0.92;
	all.insert(M::Block, (mats.add(grimy), block.tile));
	Look { mats: all }
}

// ---- lettering ---------------------------------------------------------------------------

/// A shop's own sign: a little picture beside, over or instead of its name.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
	None,
	Ring,
	Disc,
	Leaf,
	Star,
	Crown,
	Bolt,
	Moon,
	Sun,
	House,
	Cross,
	Gem,
	Wave,
	Glasses,
	Glass,
	Book,
	Heart,
	Blocks,
	Petals,
	Peak
}

/// Is this bit of the mark inked? (u, v) from -1 to 1, v down.
fn inked(
	m: Mark,
	u: f32,
	v: f32
) -> bool {
	let r = (u * u + v * v).sqrt();
	let a = v.atan2(u);
	match m {
		Mark::None => false,
		Mark::Ring => (0.74..0.95).contains(&r) || r < 0.26,
		Mark::Disc => (r < 0.95 && r > 0.4 && (r * 22.0).sin() > -0.55) || (r < 0.3 && r > 0.09),
		Mark::Leaf => {
			let (x, y) = ((u + v) * 0.707, (u - v) * 0.707);
			y.abs() < 0.46 * (1.0 - x * x).max(0.0) && (y.abs() > 0.045 || x > 0.72) || (x < -0.85 && x > -1.25 && y.abs() < 0.05)
		}
		Mark::Star => {
			let k = ((a + 1.5708) / 1.2566 + 0.5).rem_euclid(1.0) - 0.5;
			r * (k * 1.2566).cos().max(0.2) < 0.42 + 0.5 * (1.0 - (k.abs() * 2.0)).powi(2)
		}
		Mark::Crown => {
			let peak = ((u * 2.0).rem_euclid(1.0) - 0.5).abs() * 2.0;
			u.abs() < 0.9 && ((v < 0.45 && v > -0.75 + (1.0 - peak) * 0.9) || (0.55..0.75).contains(&v))
		}
		Mark::Bolt => {
			let edge = |x0: f32, y0: f32, x1: f32, y1: f32| (u - x0) * (y1 - y0) - (v - y0) * (x1 - x0);
			(edge(0.35, -0.95, -0.55, 0.15) < 0.0 && v < 0.15 && u - 0.35 < -(v + 0.95) * 0.12 + 0.02 && v > -0.95)
				|| (edge(0.55, -0.15, -0.35, 0.95) > 0.0 && v > -0.15 && u > -0.1 - (v + 0.15) * 0.23)
		}
		Mark::Moon => r < 0.9 && ((u - 0.38).powi(2) + (v + 0.12).powi(2)).sqrt() > 0.72,
		Mark::Sun => r < 0.48 || (r < 0.95 && r > 0.6 && ((a / TAU * 12.0).rem_euclid(1.0) - 0.5).abs() < 0.2),
		Mark::House => {
			(v > -0.85 && v < -0.05 && u.abs() < (v + 0.85) * 1.2) || (v >= -0.05 && v < 0.8 && u.abs() < 0.66 && !(u.abs() < 0.18 && v > 0.2))
		}
		Mark::Cross => (u.abs() < 0.3 && v.abs() < 0.88) || (v.abs() < 0.3 && u.abs() < 0.88),
		Mark::Gem => {
			let w = if v < -0.25 { 0.55 + (v + 0.75) * 0.8 } else { 0.95 * (1.0 - (v + 0.25) / 1.1) };
			v > -0.75 && v < 0.85 && u.abs() < w && (v + 0.25).abs() > 0.045 && (u.abs() - 0.4 * w).abs() > 0.035
		}
		Mark::Wave => (0..3).any(|i| (v - (i as f32 - 1.0) * 0.5 - (u * 5.0).sin() * 0.13).abs() < 0.11) && u.abs() < 0.95,
		Mark::Glasses => {
			let d = ((u.abs() - 0.5).powi(2) + v * v).sqrt();
			(0.3..0.42).contains(&d) || (u.abs() < 0.12 && (v + 0.08).abs() < 0.06)
		}
		Mark::Glass => {
			(v.abs() > 0.78 && v.abs() < 0.95 && u.abs() < 0.68) || (v.abs() <= 0.78 && u.abs() < 0.07 + v.abs() * 0.66 && !(v < 0.0 && v > -0.35))
		}
		Mark::Book => {
			let top = -0.55 + (u.abs() - 0.45).powi(2) * 0.6;
			u.abs() < 0.92 && v > top && v < top + 1.1 && u.abs() > 0.04 && !(u.abs() > 0.2 && u.abs() < 0.75 && ((v - top - 0.25) * 5.0).rem_euclid(1.0) < 0.28 && v < top + 0.9 && v > top + 0.25)
		}
		Mark::Heart => {
			let (x, y) = (u * 1.25, -v * 1.2 + 0.1);
			(x * x + y * y - 1.0).powi(3) - x * x * y.powi(3) < 0.0
		}
		Mark::Blocks => {
			let i = |x: f32| (0.06..0.94).contains(&x.rem_euclid(1.0));
			(v > 0.0 && v < 0.9 && u.abs() < 0.9 && i(u / 0.9)) || (v <= 0.0 && v > -0.86 && u.abs() < 0.42)
		}
		Mark::Petals => r < 0.2 || (r < 0.95 && (a * 3.0).cos().abs().powf(0.6) * 0.95 > r && r > 0.28),
		Mark::Peak => v < 0.7 && (v > -0.8 + (u + 0.2).abs() * 1.7 || v > -0.25 + (u - 0.45).abs() * 1.8) && (v > -0.36 || (u + 0.2).abs() * 3.0 < 0.5)
	}
}

struct Outline {
	lines: Vec<(Vec2, Vec2)>,
	from:  Vec2,
	at:    Vec2,
	shift: f32,
	lean:  f32
}

impl Outline {
	fn put(
		&self,
		x: f32,
		y: f32
	) -> Vec2 {
		Vec2::new(x + self.shift + y * self.lean, y)
	}
	fn curve(
		&mut self,
		f: impl Fn(f32) -> Vec2
	) {
		for i in 1..=8 {
			let p = f(i as f32 / 8.0);
			self.lines.push((self.at, p));
			self.at = p;
		}
	}
}

impl ttf_parser::OutlineBuilder for Outline {
	fn move_to(
		&mut self,
		x: f32,
		y: f32
	) {
		self.at = self.put(x, y);
		self.from = self.at;
	}
	fn line_to(
		&mut self,
		x: f32,
		y: f32
	) {
		let p = self.put(x, y);
		self.lines.push((self.at, p));
		self.at = p;
	}
	fn quad_to(
		&mut self,
		x1: f32,
		y1: f32,
		x: f32,
		y: f32
	) {
		let (a, b, c) = (self.at, self.put(x1, y1), self.put(x, y));
		self.curve(|t| a.lerp(b, t).lerp(b.lerp(c, t), t));
	}
	fn curve_to(
		&mut self,
		x1: f32,
		y1: f32,
		x2: f32,
		y2: f32,
		x: f32,
		y: f32
	) {
		let (a, b, c, d) = (self.at, self.put(x1, y1), self.put(x2, y2), self.put(x, y));
		self.curve(|t| {
			let (p, q, r) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
			p.lerp(q, t).lerp(q.lerp(r, t), t)
		});
	}
	fn close(&mut self) {
		self.lines.push((self.at, self.from));
		self.at = self.from;
	}
}

/// How a name's written: the typeface (Windows' own, or the game's), the space between the
/// letters and how far they lean, and the mark in front.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
	pub font:  &'static str,
	pub space: f32,
	pub lean:  f32,
	pub mark:  Mark
}

/// How much of each pixel is inked, `h` pixels high: (width, ink).
pub fn write(
	text: &str,
	hand: Hand,
	h: usize
) -> (usize, Vec<f32>) {
	let own = crate::photo::assets_dir().join("fonts");
	let data = std::fs::read(std::path::Path::new("C:/Windows/Fonts").join(hand.font))
		.or_else(|_| std::fs::read(own.join(hand.font)))
		.or_else(|_| std::fs::read(own.join("BebasNeue-Regular.ttf")))
		.unwrap_or_default();
	let Ok(face) = ttf_parser::Face::parse(&data, 0) else { return (h, vec![0.0; h * h]) };
	let em = face.units_per_em() as f32;
	let mut o = Outline {
		lines: Vec::new(),
		from:  Vec2::ZERO,
		at:    Vec2::ZERO,
		shift: 0.0,
		lean:  hand.lean
	};
	for c in text.chars() {
		let Some(g) = face.glyph_index(c) else { continue };
		face.outline_glyph(g, &mut o);
		o.shift += face.glyph_hor_advance(g).unwrap_or(0) as f32 + hand.space * em;
	}
	let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
	for (a, b) in &o.lines {
		lo = lo.min(a.min(*b));
		hi = hi.max(a.max(*b));
	}
	if o.lines.is_empty() {
		return (h, vec![0.0; h * h]);
	}
	let pad = h as f32 * 0.08;
	let k = (h as f32 - pad * 2.0) / (hi.y - lo.y);
	let mark = if hand.mark == Mark::None { 0.0 } else { h as f32 * 1.12 };
	let w = ((hi.x - lo.x) * k + pad * 2.0 + mark).ceil() as usize;
	let mut ink = vec![0.0f32; w * h];
	const S: usize = 4;
	let mut hits: Vec<(f32, i32)> = Vec::new();
	for row in 0..h * S {
		let y = hi.y - ((row as f32 + 0.5) / S as f32 - pad) / k;
		hits.clear();
		for (a, b) in &o.lines {
			if (a.y <= y) != (b.y <= y) {
				let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
				hits.push(((x - lo.x) * k + pad + mark, if b.y > a.y { 1 } else { -1 }));
			}
		}
		hits.sort_by(|a, b| a.0.total_cmp(&b.0));
		let mut turn = 0;
		for i in 0..hits.len().saturating_sub(1) {
			turn += hits[i].1;
			if turn == 0 {
				continue;
			}
			let (x0, x1) = (hits[i].0, hits[i + 1].0.min(w as f32));
			for x in x0.max(0.0) as usize..(x1.ceil() as usize).min(w) {
				ink[row / S * w + x] += (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0) / S as f32;
			}
		}
	}
	if mark > 0.0 {
		for y in 0..h {
			for x in 0..h {
				let mut n = 0;
				for s in 0..9 {
					let (dx, dy) = ((s % 3) as f32 / 3.0 + 0.17, (s / 3) as f32 / 3.0 + 0.17);
					let f = |a: f32| (a / h as f32 * 2.0 - 1.0) * 1.12;
					n += inked(hand.mark, f(x as f32 + dx), f(y as f32 + dy)) as usize;
				}
				ink[y * w + x] += n as f32 / 9.0;
			}
		}
	}
	(w, ink.into_iter().map(|a| a.min(1.0)).collect())
}

/// A picture that isn't tiled, `alpha` and all.
pub fn picture(
	images: &mut Assets<Image>,
	w: usize,
	h: usize,
	data: Vec<u8>
) -> Handle<Image> {
	images.add(Image::new(
		Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::RENDER_WORLD
	))
}

/// The same ink, gone soft: the glow a lit letter throws on the wall behind it.
pub fn soft(
	w: usize,
	h: usize,
	ink: &[f32],
	by: usize
) -> (usize, usize, Vec<f32>) {
	// (An eighth the size, and room round it.)
	let (sw, sh) = (w / 8 + by * 2, h / 8 + by * 2);
	let mut a = vec![0.0f32; sw * sh];
	for y in 0..h / 8 {
		for x in 0..w / 8 {
			let s: f32 = (0..64).map(|i| ink[(y * 8 + i / 8) * w + x * 8 + i % 8]).sum();
			a[(y + by) * sw + x + by] = s / 64.0;
		}
	}
	for _ in 0..3 {
		for across in [true, false] {
			let was = a.clone();
			let r = (by / 3).max(1) as isize;
			for y in 0..sh as isize {
				for x in 0..sw as isize {
					let mut s = 0.0;
					for d in -r..=r {
						let (u, v) = if across { (x + d, y) } else { (x, y + d) };
						if u >= 0 && v >= 0 && u < sw as isize && v < sh as isize {
							s += was[v as usize * sw + u as usize];
						}
					}
					a[y as usize * sw + x as usize] = s / (2 * r + 1) as f32;
				}
			}
		}
	}
	(sw, sh, a)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_name_is_written_and_its_mark_drawn() {
		let hand = Hand {
			font:  "BebasNeue-Regular.ttf",
			space: 0.05,
			lean:  0.0,
			mark:  Mark::Star
		};
		let (w, ink) = write("AVELORNE", hand, 64);
		let full = ink.iter().filter(|a| **a > 0.5).count() as f32 / ink.len() as f32;
		assert!(w > 200 && (0.2..0.8).contains(&full), "{w} {full}");
	}

	#[test]
	fn a_box_faces_outwards() {
		let mut g = Geo::default();
		g.turned(Vec3::ONE, Vec3::splat(0.5), Quat::from_rotation_y(0.7), PLAIN);
		for t in g.idx.chunks(3) {
			let [a, b, c] = [0, 1, 2].map(|i| g.pos[t[i] as usize]);
			assert!((b - a).cross(c - a).dot(a - Vec3::ONE) > 0.0);
		}
	}
}
