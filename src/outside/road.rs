//! The road: a two-lane country road of cracked asphalt that comes out of the forest, runs past
//! the car park, and a spur that ends in it. A crowned strip with gutters and sloping gravel
//! shoulders, one mesh per stretch, textured from a single baked set (see `asphalt_road`).
//! Beside it: signs, guard rails, dead lamps, reflector posts, a dead car, branches and litter.

use std::sync::OnceLock;

use bevy::{
	asset::RenderAssetUsages,
	pbr::{NotShadowCaster, ParallaxMappingMethod},
	prelude::*,
	render::mesh::{Indices, PrimitiveTopology}
};

use crate::{
	textures::{self as tex, Rng, ROAD_HALF, ROAD_TILE},
	world::{Builder, Mat}
};

/// Where the spur leaves the road, and where it meets the car park.
const SPUR_X: f32 = -6.0;
const SPUR_END: f32 = -33.9;
/// Radius of the corners where the spur flares into the road.
const FLARE: f32 = 5.0;
/// The crown of the road above its edges, and the height of the edges.
const CROWN: f32 = 0.04;
const BASE: f32 = 0.012;
/// Across-the-road stations (texture metres from the centre line) the strips are cut at.
const STATIONS: [f32; 21] = [
	-8.0, -6.5, -5.0, -4.0, -3.6, -3.3, -3.2, -2.5, -1.6, -0.8, 0.0, 0.8, 1.6, 2.5, 3.2, 3.3, 3.6, 4.0, 5.0, 6.5, 8.0
];

/// The road's centre line, sampled about every 2 m: (position, unit tangent, distance along).
fn centreline() -> &'static [(Vec2, Vec2, f32)] {
	static LINE: OnceLock<Vec<(Vec2, Vec2, f32)>> = OnceLock::new();
	LINE.get_or_init(|| {
		let pts = [
			Vec2::new(-162.0, -76.0),
			Vec2::new(-150.0, -72.0),
			Vec2::new(-110.0, -62.0),
			Vec2::new(-70.0, -51.0),
			Vec2::new(-35.0, -48.0),
			Vec2::new(0.0, -48.0),
			Vec2::new(30.0, -48.0),
			Vec2::new(60.0, -48.5),
			Vec2::new(100.0, -60.0),
			Vec2::new(150.0, -73.0),
			Vec2::new(162.0, -77.0)
		];
		let mut line: Vec<(Vec2, Vec2, f32)> = Vec::new();
		let mut dist = 0.0;
		let mut prev: Option<Vec2> = None;
		for i in 1..pts.len() - 2 {
			let (p0, p1, p2, p3) = (pts[i - 1], pts[i], pts[i + 1], pts[i + 2]);
			let n = (p1.distance(p2) / 2.0).ceil() as usize;
			for k in 0..n {
				let t = k as f32 / n as f32;
				let (t2, t3) = (t * t, t * t * t);
				let p = 0.5
					* ((2.0 * p1)
						+ (-p0 + p2) * t
						+ (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
						+ (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
				if let Some(q) = prev {
					dist += q.distance(p);
				}
				prev = Some(p);
				line.push((p, Vec2::X, dist));
			}
		}
		let last = pts[pts.len() - 2];
		dist += prev.map_or(0.0, |q| q.distance(last));
		line.push((last, Vec2::X, dist));
		for i in 0..line.len() {
			let a = line[i.saturating_sub(1)].0;
			let b = line[(i + 1).min(line.len() - 1)].0;
			line[i].1 = (b - a).normalize_or_zero();
		}
		line
	})
}

/// Where the road is at world x: the centre, tangent and the point's index.
fn centre_at(x: f32) -> (Vec2, Vec2) {
	let line = centreline();
	let i = line.partition_point(|s| s.0.x < x).clamp(1, line.len() - 1);
	let (a, b) = (line[i - 1], line[i]);
	let t = ((x - a.0.x) / (b.0.x - a.0.x).max(1e-3)).clamp(0.0, 1.0);
	(a.0.lerp(b.0, t), a.1.lerp(b.1, t).normalize_or_zero())
}

/// Is this point on the road, its shoulders or the spur (plus `margin` metres)? Trees and plants keep off.
pub fn near_road(
	p: Vec2,
	margin: f32
) -> bool {
	let reach = ROAD_HALF + margin;
	if p.y < -40.0 && centreline().iter().any(|s| s.0.distance(p) < reach) {
		return true;
	}
	(p.x - SPUR_X).abs() < reach && p.y < -44.0 + 14.0 && p.y > -50.0
}

/// Height of the road surface at `ax` metres from the centre line (texture metres).
fn profile(
	ax: f32,
	crown: f32,
	base: f32
) -> f32 {
	if ax <= ROAD_HALF {
		let t = ax / ROAD_HALF;
		base + crown * (1.0 - t * t)
	} else if ax <= 3.6 {
		// The gutter: a shallow dip at the edge.
		base - 0.006 * ((ax - ROAD_HALF) / 0.4)
	} else {
		// The shoulder falls away to below the ground, so it runs into it with no edge.
		let t = ((ax - 3.6) / 4.4).clamp(0.0, 1.0);
		base - 0.006 - 0.04 * t.powf(0.8)
	}
}

/// One cross-section of a strip.
struct Row {
	p:     Vec2,
	/// Unit direction of travel.
	t:     Vec2,
	/// Distance along, metres.
	s:     f32,
	/// How much wider the cross-section is than the road's (the corners flare out).
	scale: f32,
	crown: f32,
	base:  f32
}

/// A strip of road from cross-sections: UVs in the road texture's own metres, a slight
/// brightness drift in the vertex colours so the 16 m repeat doesn't read.
fn strip(
	rows: &[Row],
	seed: u32
) -> Mesh {
	let n = STATIONS.len();
	let mut pos: Vec<[f32; 3]> = Vec::new();
	let mut nrm: Vec<[f32; 3]> = Vec::new();
	let mut uv: Vec<[f32; 2]> = Vec::new();
	let mut col: Vec<[f32; 4]> = Vec::new();
	let mut idx: Vec<u32> = Vec::new();
	for r in rows {
		let right = Vec2::new(-r.t.y, r.t.x);
		for &x in &STATIONS {
			let ax = x.abs();
			let p = r.p + right * x * r.scale;
			let y = profile(ax, r.crown, r.base);
			let eps = 0.05;
			let slope = (profile(ax + eps, r.crown, r.base) - profile((ax - eps).max(0.0), r.crown, r.base))
				/ (eps + eps.min(ax))
				* x.signum()
				/ r.scale;
			let nn = Vec3::new(-slope * right.x, 1.0, -slope * right.y).normalize();
			pos.push([p.x, y, p.y]);
			nrm.push(nn.to_array());
			uv.push([r.s / ROAD_TILE, 0.5 - x / ROAD_TILE]);
			let drift = 0.8 + 0.4 * tex::fbm2(p.x / 90.0 + 3.0, p.y / 90.0 + 3.0, 64, 4, seed);
			let fade = 1.0 - 0.15 * tex::smoothstep(0.0, 1.0, (ax - 3.0) / 5.0);
			col.push([drift * fade, drift * fade * 0.99, drift * fade * 0.97, 1.0]);
		}
	}
	for i in 0..rows.len().saturating_sub(1) {
		for k in 0..n - 1 {
			let a = (i * n + k) as u32;
			let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
			idx.extend_from_slice(&[a, b, c, b, d, c]);
		}
	}
	let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
		.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
		.with_inserted_indices(Indices::U32(idx));
	m.generate_tangents().ok();
	m
}

/// The road surface material: the baked asphalt set with parallax for the potholes and cracks.
fn road_material(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Handle<StandardMaterial> {
	let set = tex::asphalt_road(3107);
	mats.add(StandardMaterial {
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
		..default()
	})
}

/// Height of the surface at `lateral` metres to the right of the centre line.
fn surface(lateral: f32) -> f32 {
	profile(lateral.abs(), CROWN, BASE)
}

/// A model's first mesh and material, as the hospital's junk loads them.
fn model(
	assets: &AssetServer,
	name: &str,
	mesh: usize
) -> (Handle<Mesh>, Handle<StandardMaterial>) {
	let path = format!("models/{name}/{name}.gltf");
	(
		assets.load::<Mesh>(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.clone())),
		assets.load::<StandardMaterial>(
			GltfAssetLabel::Material {
				index:             0,
				is_scale_inverted: false
			}
			.from_asset(path)
		)
	)
}

#[allow(clippy::too_many_arguments)]
pub fn road(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	rng: &mut Rng,
	assets: &AssetServer,
	raw: &Mat,
	metal: &Handle<StandardMaterial>
) {
	let road_m = road_material(mats, images);
	surfaces(b, &road_m);
	skid_marks(b, mats);
	signs(b, mats, metal);
	lamps(b, mats, metal);
	guard_rail(b, mats, metal);
	reflector_posts(b, mats, rng);
	spur_kerbs(b, rng, raw);
	litter(b, rng, assets);
	wreck(b, rng, assets);
}

/// The road and the spur, in stretches short enough to cull.
fn surfaces(
	b: &mut Builder,
	road_m: &Handle<StandardMaterial>
) {
	let line = centreline();
	for (n, chunk) in line.chunks(36).enumerate() {
		// One row of overlap so the stretches meet without a gap.
		let end = ((n + 1) * 36 + 1).min(line.len());
		let slice = &line[n * 36..end];
		let rows: Vec<Row> = slice
			.iter()
			.map(|&(p, t, s)| Row {
				p,
				t,
				s,
				scale: 1.0,
				crown: CROWN,
				base: BASE
			})
			.collect();
		let _ = chunk;
		let e = b.deco(strip(&rows, 11), road_m, Transform::IDENTITY);
		b.commands.entity(e).insert(NotShadowCaster);
	}
	// The spur: from just inside the road's edge up to the car park, flaring out into corners.
	let (c, _) = centre_at(SPUR_X);
	let edge_z = c.y + ROAD_HALF;
	let mut zs: Vec<f32> = vec![c.y + 0.6];
	let mut z = edge_z;
	while z > SPUR_END + 0.05 {
		zs.push(z);
		z -= if z - edge_z < FLARE + 0.5 { 0.5 } else { 2.0 };
	}
	// zs ran backwards (towards -z); walk the spur the way it faces, from the road to the lot.
	zs.push(SPUR_END);
	zs.sort_by(|a, b| b.partial_cmp(a).unwrap());
	zs.dedup_by(|a, b| (*a - *b).abs() < 0.02);
	let rows: Vec<Row> = zs
		.iter()
		.map(|&z| {
			let d = edge_z - z;
			let off = if d <= 0.0 {
				FLARE
			} else if d >= FLARE {
				0.0
			} else {
				FLARE - (FLARE * FLARE - (FLARE - d) * (FLARE - d)).sqrt()
			};
			// The crown comes up as it leaves the road, and goes flat again at the car park.
			let up = tex::smoothstep(0.5, 8.0, d) * tex::smoothstep(0.0, 4.0, z - SPUR_END);
			Row {
				p:     Vec2::new(SPUR_X, z),
				t:     Vec2::new(0.0, -1.0),
				s:     d + 300.0,
				scale: (ROAD_HALF + off) / ROAD_HALF,
				crown: CROWN * up,
				base:  0.0105 + (0.0115 - 0.0105) * (1.0 - tex::smoothstep(0.0, 4.0, z - SPUR_END))
			}
		})
		.collect();
	let e = b.deco(strip(&rows, 12), road_m, Transform::IDENTITY);
	b.commands.entity(e).insert(NotShadowCaster);
}

/// Black rubber laid down in a skid: two curved streaks, fading in and out.
fn skid_marks(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>
) {
	let mat = mats.add(StandardMaterial {
		base_color: Color::WHITE,
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.55,
		reflectance: 0.3,
		depth_bias: 6.0,
		..default()
	});
	for (x0, lat0, drift, flip) in [(-34.0f32, 1.55f32, 3.1f32, 1.0f32), (4.0, -1.7, -2.4, 1.0)] {
		for tyre in [0.0f32, 1.48] {
			let n = 30;
			let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
			for i in 0..=n {
				let f = i as f32 / n as f32;
				let x = x0 + f * 18.0 * flip;
				let (c, t) = centre_at(x);
				let right = Vec2::new(-t.y, t.x);
				let lat = lat0 + tyre * lat0.signum() * 0.0 + tyre + drift * f * f;
				let alpha = 0.55 * tex::smoothstep(0.0, 0.18, f) * tex::smoothstep(1.0, 0.7, f);
				for (w, a) in [(-0.13, 0.0), (0.0, alpha), (0.13, 0.0)] {
					let p = c + right * (lat + w);
					pos.push([p.x, surface(lat + w) + 0.004, p.y]);
					nrm.push([0.0f32, 1.0, 0.0]);
					col.push([0.015f32, 0.015, 0.016, a]);
				}
			}
			for i in 0..n {
				for k in 0..2u32 {
					let a = (i * 3) as u32 + k;
					idx.extend_from_slice(&[a, a + 1, a + 3, a + 1, a + 4, a + 3]);
				}
			}
			let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
				.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
				.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
				.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
				.with_inserted_indices(Indices::U32(idx));
			let e = b.deco(m, &mat, Transform::IDENTITY);
			b.commands.entity(e).insert(NotShadowCaster);
		}
	}
}

/// Faded road signs on their posts: a stop sign at the spur, a warning diamond, a bent one.
fn signs(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	metal: &Handle<StandardMaterial>
) {
	let faded = |mats: &mut Assets<StandardMaterial>, c: Color| {
		mats.add(StandardMaterial {
			base_color: c,
			perceptual_roughness: 0.55,
			metallic: 0.3,
			reflectance: 0.4,
			..default()
		})
	};
	let red = faded(mats, Color::srgb(0.36, 0.09, 0.08));
	let white = faded(mats, Color::srgb(0.55, 0.54, 0.5));
	let yellow = faded(mats, Color::srgb(0.5, 0.41, 0.12));
	let black = faded(mats, Color::srgb(0.03, 0.03, 0.03));
	let (c, _) = centre_at(SPUR_X);
	// Stop sign facing the lot's traffic, on the spur's west verge.
	let post = Vec3::new(SPUR_X - 4.9, 0.0, c.y + 7.5);
	b.rod(post, post + Vec3::Y * 2.3, 0.03, metal);
	let face = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(std::f32::consts::FRAC_PI_8);
	b.deco(
		Cylinder::new(0.37, 0.02).mesh().resolution(8).into(),
		&white,
		Transform::from_translation(post + Vec3::new(0.0, 2.2, 0.035)).with_rotation(face)
	);
	b.deco(
		Cylinder::new(0.33, 0.02).mesh().resolution(8).into(),
		&red,
		Transform::from_translation(post + Vec3::new(0.0, 2.2, 0.045)).with_rotation(face)
	);
	b.deco(
		Cuboid::new(0.46, 0.08, 0.01).into(),
		&white,
		Transform::from_translation(post + Vec3::new(0.0, 2.2, 0.058))
	);
	b.invisible(post - Vec3::new(0.1, 0.0, 0.1), post + Vec3::new(0.1, 2.0, 0.1));
	// A warning diamond on the far verge, tilted on a bent post.
	let (c2, _) = centre_at(18.0);
	let post2 = Vec3::new(18.0, 0.0, c2.y - 5.0);
	let lean = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(0.05);
	let top = post2 + lean * Vec3::Y * 2.1;
	b.rod(post2, top, 0.03, metal);
	b.deco(
		Cuboid::new(0.62, 0.62, 0.015).into(),
		&yellow,
		Transform::from_translation(top + lean * Vec3::new(0.0, 0.1, 0.03))
			.with_rotation(lean * Quat::from_rotation_z(std::f32::consts::FRAC_PI_4))
	);
	b.deco(
		Cuboid::new(0.07, 0.3, 0.017).into(),
		&black,
		Transform::from_translation(top + lean * Vec3::new(0.0, 0.14, 0.04)).with_rotation(lean)
	);
	b.invisible(post2 - Vec3::new(0.1, 0.0, 0.1), post2 + Vec3::new(0.1, 2.0, 0.1));
	// A speed sign knocked flat in the grass.
	b.deco(
		Cylinder::new(0.3, 0.015).into(),
		&white,
		Transform::from_xyz(-52.0, -0.01, centre_at(-52.0).0.y + 5.6).with_rotation(Quat::from_rotation_z(0.08))
	);
}

/// Street lamps, all dead: heads dark, one snapped and hanging.
fn lamps(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	metal: &Handle<StandardMaterial>
) {
	let head = mats.add(StandardMaterial {
		base_color: Color::srgb(0.05, 0.05, 0.05),
		perceptual_roughness: 0.4,
		metallic: 0.6,
		..default()
	});
	let glass = mats.add(StandardMaterial {
		base_color: Color::srgb(0.1, 0.12, 0.12),
		perceptual_roughness: 0.15,
		reflectance: 0.6,
		..default()
	});
	let (c, _) = centre_at(SPUR_X);
	let spots = [
		(
			Vec3::new(-24.0, 0.0, centre_at(-24.0).0.y + 5.0),
			Vec2::new(0.0, -1.0),
			0.0
		),
		(
			Vec3::new(14.0, 0.0, centre_at(14.0).0.y + 5.0),
			Vec2::new(0.0, -1.0),
			0.0
		),
		(Vec3::new(SPUR_X + 5.2, 0.0, c.y + 12.0), Vec2::new(-1.0, 0.0), 0.0),
		(
			Vec3::new(44.0, 0.0, centre_at(44.0).0.y + 5.0),
			Vec2::new(0.0, -1.0),
			0.32
		)
	];
	for (base, arm_dir, lean) in spots {
		let lean_dir = Vec3::new(arm_dir.y.abs() * 0.0 + 1.0, 0.0, 0.0) * lean;
		let tip = base + Vec3::new(0.0, 7.0 - lean * 2.0, 0.0) + lean_dir * 5.0;
		b.rod(base, tip, 0.075, metal);
		let arm = tip + Vec3::new(arm_dir.x, 0.0, arm_dir.y) * 2.0 + Vec3::Y * 0.35;
		b.rod(tip, arm, 0.045, metal);
		let dir = Vec3::new(arm_dir.x, 0.0, arm_dir.y);
		let yaw = Quat::from_rotation_arc(Vec3::Z, dir);
		b.deco(
			Cuboid::new(0.34, 0.1, 0.7).into(),
			&head,
			Transform::from_translation(arm - Vec3::Y * 0.06).with_rotation(yaw)
		);
		b.deco(
			Cuboid::new(0.28, 0.02, 0.6).into(),
			&glass,
			Transform::from_translation(arm - Vec3::Y * 0.12).with_rotation(yaw)
		);
		b.invisible(base - Vec3::new(0.14, 0.0, 0.14), base + Vec3::new(0.14, 3.0, 0.14));
		// A concrete foot.
		b.deco(
			Cylinder::new(0.22, 0.3).into(),
			metal,
			Transform::from_translation(base + Vec3::Y * 0.1)
		);
	}
}

/// A W-beam guard rail along the far verge of the straight, with a stretch knocked down.
fn guard_rail(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	metal: &Handle<StandardMaterial>
) {
	let rust = mats.add(StandardMaterial {
		base_color: Color::srgb(0.42, 0.34, 0.27),
		perceptual_roughness: 0.75,
		metallic: 0.7,
		..default()
	});
	let post_m = mats.add(StandardMaterial {
		base_color: Color::srgb(0.18, 0.15, 0.12),
		perceptual_roughness: 0.95,
		..default()
	});
	let _ = metal;
	let mut x = 34.0;
	let mut n = 0;
	while x < 54.0 {
		let (c, t) = centre_at(x + 1.0);
		let z = c.y - 5.2 - 0.0;
		let yaw = Quat::from_rotation_y(-t.y.atan2(t.x));
		let fallen = n == 4 || n == 5;
		if !fallen {
			b.deco(
				Cuboid::new(0.12, 0.85, 0.12).into(),
				&post_m,
				Transform::from_xyz(x, 0.4, z + 0.05).with_rotation(yaw)
			);
		}
		if n != 7 {
			let (pos, rot) = if fallen {
				(
					Vec3::new(x + 1.0, 0.16, z + 0.45 * (n - 3) as f32),
					yaw * Quat::from_rotation_x(0.1) * Quat::from_rotation_y(0.2 * (n - 4) as f32 + 0.1)
				)
			} else {
				(Vec3::new(x + 1.0, 0.68, z - 0.07), yaw)
			};
			b.deco(
				Cuboid::new(2.0, 0.3, 0.05).into(),
				&rust,
				Transform::from_translation(pos).with_rotation(rot)
			);
			if !fallen {
				// The beam's pressed ridges.
				for dy in [-0.07f32, 0.07] {
					b.deco(
						Cuboid::new(2.0, 0.035, 0.08).into(),
						&rust,
						Transform::from_translation(pos + Vec3::new(0.0, dy, -0.01)).with_rotation(rot)
					);
				}
				b.invisible(Vec3::new(x, 0.2, z - 0.15), Vec3::new(x + 2.0, 0.9, z + 0.12));
			}
		}
		x += 2.0;
		n += 1;
	}
}

/// White delineator posts along both edges, a few missing or knocked over.
fn reflector_posts(
	b: &mut Builder,
	mats: &mut Assets<StandardMaterial>,
	rng: &mut Rng
) {
	let white = mats.add(StandardMaterial {
		base_color: Color::srgb(0.5, 0.5, 0.47),
		perceptual_roughness: 0.7,
		..default()
	});
	let amber = mats.add(StandardMaterial {
		base_color: Color::srgb(0.55, 0.3, 0.05),
		perceptual_roughness: 0.3,
		reflectance: 0.8,
		..default()
	});
	let post = b.meshes.add(Cuboid::new(0.08, 1.0, 0.05));
	let cap = b.meshes.add(Cuboid::new(0.07, 0.16, 0.055));
	let line = centreline();
	let mut next = 6.0;
	for &(p, t, s) in line {
		if s < next {
			continue;
		}
		next = s + 20.0;
		if (p.x - SPUR_X).abs() < 9.0 {
			continue;
		}
		let right = Vec2::new(-t.y, t.x);
		for (side, tilt_ok) in [(1.0f32, true), (-1.0, false)] {
			if rng.chance(0.25) {
				continue;
			}
			let q = p + right * side * 4.5;
			let fall = if tilt_ok && rng.chance(0.2) {
				rng.range(0.5, 1.2)
			} else {
				rng.range(-0.06, 0.06)
			};
			let rot = Quat::from_rotation_y(-t.y.atan2(t.x)) * Quat::from_rotation_x(fall);
			let y = if fall.abs() > 0.4 { 0.22 } else { 0.5 };
			let at = Vec3::new(q.x, y - 0.03, q.y);
			b.commands.spawn((
				Mesh3d(post.clone()),
				MeshMaterial3d(white.clone()),
				Transform::from_translation(at).with_rotation(rot)
			));
			b.commands.spawn((
				Mesh3d(cap.clone()),
				MeshMaterial3d(amber.clone()),
				Transform::from_translation(at + rot * Vec3::new(0.0, 0.3, 0.03)).with_rotation(rot)
			));
		}
	}
}

/// Broken kerb stones where the spur meets the car park.
fn spur_kerbs(
	b: &mut Builder,
	rng: &mut Rng,
	raw: &Mat
) {
	for side in [-1.0f32, 1.0] {
		let mut z = -41.0;
		while z < SPUR_END - 0.6 {
			z += rng.range(1.0, 3.0);
			if rng.chance(0.35) {
				continue;
			}
			let len = rng.range(0.6, 1.6);
			b.piece(
				Vec3::new(SPUR_X + side * (ROAD_HALF + 0.5), 0.05, z),
				Vec3::new(0.18, 0.16, len),
				Quat::from_rotation_y(rng.range(-0.15, 0.15)) * Quat::from_rotation_x(rng.range(-0.1, 0.1)),
				raw,
				Vec3::new(z, 0.0, side)
			);
		}
	}
}

/// Branches down in the road and on the verge, bottles, bags and cans.
fn litter(
	b: &mut Builder,
	rng: &mut Rng,
	assets: &AssetServer
) {
	let branches: Vec<_> = (0..3).map(|i| model(assets, "dry_branches_medium_01", i)).collect();
	let junk: Vec<(_, f32)> = [
		("trashbag", 0.0),
		("can_rusted", 0.0),
		("plastic_bottle_gallon", 0.0),
		("cardboard_box_01", 0.18)
	]
	.iter()
	.map(|&(n, lift)| (model(assets, n, 0), lift))
	.collect();
	let line = centreline();
	for _ in 0..26 {
		let &(p, t, _) = &line[rng.below(line.len())];
		if (p.x - SPUR_X).abs() < 8.0 {
			continue;
		}
		let right = Vec2::new(-t.y, t.x);
		let lat = rng.range(-5.2, 5.2);
		let q = p + right * lat;
		let (mesh, mat) = &branches[rng.below(3)];
		let scale = rng.range(1.2, 2.2);
		b.commands.spawn((
			Mesh3d(mesh.clone()),
			MeshMaterial3d(mat.clone()),
			Transform::from_xyz(q.x, surface(lat) + 0.05 * scale, q.y)
				.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
				.with_scale(Vec3::splat(scale))
		));
	}
	for _ in 0..22 {
		let &(p, t, _) = &line[rng.below(line.len())];
		if (p.x - SPUR_X).abs() < 6.0 {
			continue;
		}
		let right = Vec2::new(-t.y, t.x);
		// Mostly in the gutters and on the shoulders.
		let lat = rng.range(3.0, 5.4) * if rng.chance(0.5) { 1.0 } else { -1.0 };
		let q = p + right * lat;
		let ((mesh, mat), lift) = &junk[rng.below(junk.len())];
		let lying = rng.chance(0.4);
		let rot = Quat::from_rotation_y(rng.range(0.0, 6.28))
			* if lying {
				Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
			} else {
				Quat::IDENTITY
			};
		b.commands.spawn((
			Mesh3d(mesh.clone()),
			MeshMaterial3d(mat.clone()),
			Transform::from_xyz(q.x, surface(lat) + lift * 0.0 + if lying { 0.05 } else { 0.0 }, q.y)
				.with_rotation(rot)
		));
	}
}

/// An abandoned car nosed off the verge, wheels gone, with tyres lying round it.
fn wreck(
	b: &mut Builder,
	rng: &mut Rng,
	assets: &AssetServer
) {
	let (c, t) = centre_at(-62.0);
	let right = Vec2::new(-t.y, t.x);
	let at = c - right * 5.6;
	let yaw = (-t.y).atan2(t.x) + std::f32::consts::FRAC_PI_2 + 0.55;
	crate::hospital::vehicles::covered_car(b, assets, rng, Vec3::new(at.x, -0.02, at.y), yaw, false);
	crate::hospital::vehicles::junk(b, assets, rng, Vec3::new(at.x, 0.0, at.y), 2);
}
