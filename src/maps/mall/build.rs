//! The building: the atrium and its balconies, the columns, the escalators and the fountain,
//! the staff corridors, the roof with its dome, and the front.

use super::{
	fronts::Build,
	kit::{rgb, M},
	plan::*,
	*
};
use crate::maps::school::build::{cut, Hole};

const ONE: [f32; 4] = [1.0; 4];
/// Points round the atrium's edge.
const N: usize = 128;
pub const TOP: f32 = FLOORS as f32 * LEVEL;

fn up(
	p: Vec2,
	y: f32
) -> Vec3 {
	Vec3::new(p.x, y, p.y)
}

/// A wall along x (or z), its two faces at `w`, with holes in it.
fn wall(
	p: &mut Build,
	m: M,
	along_x: bool,
	u: (f32, f32),
	w: (f32, f32),
	y: (f32, f32),
	holes: &[Hole]
) {
	for (u0, u1, y0, y1) in cut(u, y, holes, &[]) {
		let (a, b) = if along_x {
			(Vec3::new(u0, y0, w.0), Vec3::new(u1, y1, w.1))
		} else {
			(Vec3::new(w.0, y0, u0), Vec3::new(w.1, y1, u1))
		};
		p.lot.solid(m, a, b);
	}
}

pub fn shell(p: &mut Build) {
	ground(p);
	for f in 0..FLOORS {
		storey(p, f);
	}
	for f in 1..FLOORS {
		balcony(p, f);
	}
	for c in columns() {
		column(p, c);
	}
	for r in RIDES {
		escalators(p, r);
	}
	fountain(p);
	furniture(p);
	staff(p);
	dome(p);
	outside(p);
	entrance(p);
	super::front_doors(p);
	car_park(p);
	lights(p);
	boards(p);
}

/// The concourse's windows at the west end, three a floor, (z0, z1, y0, y1): the moon's on
/// that side, so it comes in through them.
pub fn west_windows() -> Vec<Hole> {
	(0..FLOORS)
		.flat_map(|f| {
			let y = f as f32 * LEVEL;
			[4.5f32, 10.0, 15.5].map(|z| (z - 1.1, z + 1.1, y + 1.3, y + 3.7))
		})
		.collect()
}

/// Boarded over from outside, long ago: planks nailed across with gaps between (and one or
/// two gone), so the moonlight comes through in blades.
fn boards(p: &mut Build) {
	let x = X0 - 0.3;
	let dir = -crate::sky::sun_towards();
	// The blades of light through the gaps: one sheet each, swept in along the moonlight.
	let (mut pos, mut uv) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new());
	let mut blade = |lo: f32, hi: f32, z0: f32, z1: f32, floor: f32| {
		let y = (lo + hi) * 0.5;
		let len = ((y - floor) / -dir.y).min(7.0);
		let (a, b) = (Vec3::new(X0 + 0.02, y, z0 + 0.05), Vec3::new(X0 + 0.02, y, z1 - 0.05));
		for (q, t) in [(a, [0.0, 0.0]), (b, [1.0, 0.0]), (b + dir * len, [1.0, 1.0]), (a + dir * len, [0.0, 1.0])] {
			pos.push(q.into());
			uv.push(t);
		}
	};
	for (z0, z1, y0, y1) in west_windows() {
		let floor = (y0 / LEVEL).floor() * LEVEL;
		// A frame, a sill, and nobody getting through.
		p.lot.bx(M::Black, Vec3::new(X0 - 0.3, y0 - 0.06, z0 - 0.06), Vec3::new(X0 + 0.03, y0, z1 + 0.06));
		p.lot.tint(M::Timber, Vec3::new(X0 - 0.3, y0 - 0.02, z0), Vec3::new(X0 + 0.09, y0 + 0.02, z1), rgb(150, 140, 128));
		p.lot.hard(Vec3::new(x - 0.06, y0, z0), Vec3::new(x, y1, z1));
		let mut h = y0 + p.rng.range(0.0, 0.08);
		while h < y1 - 0.05 {
			let w = p.rng.range(0.14, 0.24);
			let gap = p.rng.range(0.02, 0.1);
			if h + w < y1 - 0.02 {
				blade(h + w, h + w + gap, z0, z1, floor);
			}
			if p.rng.chance(0.85) {
				let top = (h + w).min(y1 + 0.04);
				let tilt = p.rng.range(-0.035, 0.035);
				let shade = p.rng.range(0.55, 0.95);
				let c = rgb((150.0 * shade) as u8, (118.0 * shade) as u8, (86.0 * shade) as u8);
				let mid = Vec3::new(x - 0.035, (h + top) * 0.5, (z0 + z1) * 0.5);
				p.lot.m(M::Timber).turned(mid, Vec3::new(0.018, (top - h) * 0.5, (z1 - z0) * 0.5 + 0.18), Quat::from_rotation_x(tilt), c);
			}
			h += w + gap;
		}
		// The moon through it: a beam from out in the night, along the way the moonlight
		// runs, cut into blades by the boards (it casts their shadows) and lit in the dust.
		let mid = Vec3::new(x, (y0 + y1) * 0.5, (z0 + z1) * 0.5);
		moonbeam(p, mid, 5.0, 0.42, 260_000.0, 16.0);
	}
	// Soft across each blade, strongest at the boards and gone by the floor.
	let (w, hgt) = (16usize, 64usize);
	let mut data = Vec::with_capacity(w * hgt * 4);
	for j in 0..hgt {
		for i in 0..w {
			let (u, v) = ((i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / hgt as f32);
			let edge = (u.min(1.0 - u) * 6.0).min(1.0);
			let a = (1.0 - v).powf(1.6) * edge * (0.75 + 0.25 * (v * 9.0 + u * 3.0).sin().abs());
			data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
		}
	}
	let tex = kit::picture(p.images, w, hgt, data);
	let n = pos.len();
	let mut mesh = Mesh::new(bevy::render::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
	mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n]);
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
	mesh.insert_indices(bevy::render::mesh::Indices::U32((0..n as u32 / 4).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|i| k * 4 + i)).collect()));
	let m = p.mats.add(StandardMaterial {
		base_color: Color::linear_rgba(0.1, 0.13, 0.2, 1.0),
		base_color_texture: Some(tex),
		alpha_mode: AlphaMode::Add,
		unlit: true,
		double_sided: true,
		cull_mode: None,
		fog_enabled: false,
		..default()
	});
	p.commands.spawn((Mesh3d(p.meshes.add(mesh)), MeshMaterial3d(m), bevy::pbr::NotShadowCaster, bevy::pbr::NotShadowReceiver, Transform::default(), super::Loose));
	// And down through the dome over the atrium.
	let v = void(FLOORS);
	for x in [v.c.x - v.a * 0.5, v.c.x, v.c.x + v.a * 0.5] {
		moonbeam(p, Vec3::new(x, TOP + 2.0, MID), 8.0, 0.5, 900_000.0, 34.0);
	}
}

/// Moonlight coming in at `at` from `back` metres out, the way the moon's light travels.
fn moonbeam(
	p: &mut Build,
	at: Vec3,
	back: f32,
	angle: f32,
	power: f32,
	range: f32
) {
	let dir = -crate::sky::sun_towards();
	p.commands.spawn((
		SpotLight {
			color: crate::render::darkness::MOON_COLOR,
			intensity: power,
			range,
			radius: 0.0,
			inner_angle: angle * 0.6,
			outer_angle: angle,
			shadows_enabled: true,
			..default()
		},
		bevy::pbr::VolumetricLight,
		Transform::from_translation(at - dir * back).looking_to(dir, Vec3::Y),
		super::Loose
	));
}

/// The concourse floor at a storey: the tiles, dark along the shops and round the atrium.
fn tiles(
	p: &mut Build,
	y: f32,
	hole: Option<Oval>
) {
	let edge = 1.2;
	let xs: Vec<f32> = match hole {
		Some(v) => {
			let mut xs: Vec<f32> = v.ring(N).iter().filter(|q| q.y <= MID + 0.01).map(|q| q.x).collect();
			xs.extend([X0, X1]);
			xs.sort_by(f32::total_cmp);
			xs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
			xs
		}
		None => vec![X0, X1]
	};
	let half = |x: f32| hole.map_or(0.0, |v| if (x - v.c.x).abs() >= v.a { 0.0 } else { v.half(x) });
	let field = M::Field;
	for w in xs.windows(2) {
		let (a, b) = (w[0], w[1]);
		let (ha, hb) = (half(a), half(b));
		let q = |x: f32, z: f32| Vec3::new(x, y, z);
		p.lot.m(field).flat([q(a, NORTH + edge), q(b, NORTH + edge), q(b, MID - hb), q(a, MID - ha)], Vec3::Y, ONE);
		p.lot.m(field).flat([q(a, MID + ha), q(b, MID + hb), q(b, SOUTH - edge), q(a, SOUTH - edge)], Vec3::Y, ONE);
		if hole.is_some() {
			// The ceiling of the floor below.
			let d = LEVEL - SOFFIT;
			let q = |x: f32, z: f32| Vec3::new(x, y - d, z);
			p.lot.m(M::White).flat([q(a, NORTH), q(b, NORTH), q(b, MID - hb), q(a, MID - ha)], Vec3::NEG_Y, ONE);
			p.lot.m(M::White).flat([q(a, MID + ha), q(b, MID + hb), q(b, SOUTH), q(a, SOUTH)], Vec3::NEG_Y, ONE);
			let d = (ha + hb) * 0.5;
			for (z0, z1) in [(NORTH, MID - d), (MID + d, SOUTH)] {
				p.lot.hard(Vec3::new(a, y - LEVEL + SOFFIT, z0), Vec3::new(b, y, z1));
			}
		}
	}
	for (z0, z1) in [(NORTH, NORTH + edge), (SOUTH - edge, SOUTH)] {
		let q = |x: f32, z: f32| Vec3::new(x, y, z);
		p.lot.m(M::Edge).flat([q(X0, z0), q(X1, z0), q(X1, z1), q(X0, z1)], Vec3::Y, ONE);
		let (z0, z1) = if z0 == NORTH { (z1, z1 + 0.15) } else { (z0 - 0.15, z0) };
		p.lot.m(M::Rose).flat([q(X0, z0), q(X1, z0), q(X1, z1), q(X0, z1)].map(|p| p + Vec3::Y * 0.004), Vec3::Y, ONE);
	}
}

fn ground(p: &mut Build) {
	tiles(p, 0.0, None);
	p.lot.hard(Vec3::new(X0 - 0.3, -0.6, Z0 - 0.3), Vec3::new(X1 + 0.3, 0.0, Z1 + 0.3));
	p.lot.m(M::Edge).flat(
		[(X0, Z0), (X1, Z0), (X1, NORTH), (X0, NORTH)].map(|(x, z)| Vec3::new(x, 0.0, z)),
		Vec3::Y,
		ONE
	);
	// Rings in the stone round the fountain, each cut to its curve.
	let (c, r) = FOUNTAIN;
	for (i, (a, b, m)) in [
		(r + 0.0, r + 0.5, M::Dark),
		(r + 0.5, r + 0.95, M::Cream),
		(r + 0.95, r + 1.35, M::Rose),
		(r + 1.35, r + 1.5, M::Dark),
		(r + 2.7, r + 2.95, M::Rose),
		(r + 2.95, r + 3.05, M::Dark)
	]
	.into_iter()
	.enumerate()
	{
		let ring = |s: f32| Oval { c, a: s * 1.25, b: s }.ring(96);
		p.lot.m(m).washer(&ring(a), &ring(b), 0.005 + i as f32 * 0.0004, true, ONE);
	}
}

/// What's the same on every floor: the ends of the concourse, the floors under the shops, the
/// hallway through to the staff corridor.
fn storey(
	p: &mut Build,
	f: usize
) {
	let y = f as f32 * LEVEL;
	let h = (y, y + LEVEL - 0.3);
	for (x0, x1, n) in [(X0 - 0.1, X0, Vec3::X), (X1, X1 + 0.1, Vec3::NEG_X)] {
		let holes = if n.x > 0.0 { west_windows() } else { vec![] };
		wall(p, M::White, false, (Z0, Z1), (x0, x1), (y - 0.3, y + LEVEL - 0.3), &holes);
		let x = if n.x > 0.0 { x1 } else { x0 };
		// Stone up to the waist, and big framed panels over it: nobody leaves a wall that size bare.
		let (a, b) = (Vec3::new(x, y, NORTH + 0.3), Vec3::new(x + n.x * 0.03, y + 1.0, SOUTH - 0.3));
		p.lot.bx(M::Granite, a, b);
		p.lot.bx(M::Dark, Vec3::new(x, y + 1.0, NORTH + 0.3), Vec3::new(x + n.x * 0.045, y + 1.05, SOUTH - 0.3));
		p.lot.bx(M::Dark, Vec3::new(x, y, NORTH + 0.3), Vec3::new(x + n.x * 0.045, y + 0.14, SOUTH - 0.3));
		// (The west end has its windows instead.)
		for i in (0..4).filter(|_| n.x < 0.0) {
			let z = 4.0 + i as f32 * 4.0;
			let q = |dz: f32, h: f32, t: f32| Vec3::new(x + n.x * t, y + h, z + dz);
			p.lot.bx(M::Black, q(-1.5, 1.45, 0.0), q(1.5, 3.65, 0.035));
			p.lot.bx(M::Cream, q(-1.44, 1.51, 0.0), q(1.44, 3.59, 0.045));
			let hand = kit::Hand {
				font:  ["times.ttf", "georgiai.ttf", "BebasNeue-Regular.ttf", "segoesc.ttf"][(i + f) % 4],
				space: 0.08,
				lean:  0.0,
				mark:  kit::Mark::None
			};
			let words = ["WINTERGROVE", "STAY A WHILE", "OPEN EVERY DAY", "THREE FLOORS OF IT", "BRING THE FAMILY", "YOU ARE HERE"][(i + f * 2) % 6];
			p.letters(words, hand, q(0.0, 2.55, 0.045), n, 0.4, 2.4, [74, 44, 34], None);
		}
	}
	// Under the shops, and over the staff corridor.
	let well: Vec<Hole> = if f > 0 {
		vec![(FLIGHT.1, FLIGHT.0 - 0.4, FLIGHT_Z, Z1)]
	} else {
		vec![]
	};
	if f > 0 {
		for (x0, x1, z0, z1) in cut((X0, X1), (SOUTH, Z1), &well, &[]).into_iter().chain([(X0, X1, Z0, NORTH)]) {
			p.lot.solid(M::Concrete, Vec3::new(x0, y - 0.3, z0), Vec3::new(x1, y, z1));
		}
	} else {
		p.lot.m(M::Concrete).flat([(X0, SOUTH), (X1, SOUTH), (X1, Z1), (X0, Z1)].map(|(x, z)| Vec3::new(x, 0.0, z)), Vec3::Y, ONE);
	}
	// The outer walls' inside faces.
	let mut holes: Vec<Hole> = vec![];
	if f == 0 {
		holes.push((-3.0, 3.0, 0.0, 2.6));
	}
	wall(p, M::White, true, (X0, X1), (Z0 - 0.1, Z0), (y - 0.3, y + LEVEL - 0.3), &holes);
	let dock: Vec<Hole> = if f == 0 { vec![(DOCK.0, DOCK.1, 0.0, 3.2)] } else { vec![] };
	wall(p, M::Block, true, (X0, X1), (Z1, Z1 + 0.1), (y - 0.3, y + LEVEL - 0.3), &dock);
	// The staff corridor's near wall.
	let doors: Vec<Hole> = units()
		.iter()
		.filter(|u| u.floor == f && u.side > 0.0 && u.open())
		.map(|u| (u.door() - 0.55, u.door() + 0.55, y, y + 2.15))
		.chain([(PASSAGE.0, PASSAGE.1, y, y + 2.6)])
		.collect();
	wall(p, M::Block, true, (X0, X1), (STAFF, STAFF + 0.12), h, &doors);
	// The hallway, tiled like the rest, its sides solid.
	for (x0, x1) in [(-12.0, PASSAGE.0), (PASSAGE.1, -4.0)] {
		p.lot.solid(M::White, Vec3::new(x0, y, SOUTH), Vec3::new(x1, y + SOFFIT, STAFF));
		p.lot.bx(M::Granite, Vec3::new(x0, y, SOUTH - 0.03), Vec3::new(x1, y + 1.0, SOUTH));
		p.lot.bx(M::Dark, Vec3::new(x0, y + 1.0, SOUTH - 0.045), Vec3::new(x1, y + 1.05, SOUTH));
		p.lot.bx(M::Dark, Vec3::new(x0 - 0.015, y, SOUTH - 0.045), Vec3::new(x1 + 0.015, y + 0.14, STAFF));
	}
	let (l, r) = PASSAGE;
	let q = |x: f32, z: f32, h: f32| Vec3::new(x, y + h, z);
	p.lot.m(M::Field).flat([q(l, SOUTH, 0.004), q(r, SOUTH, 0.004), q(r, STAFF, 0.004), q(l, STAFF, 0.004)], Vec3::Y, ONE);
	p.lot.solid(M::White, q(l, SOUTH, 2.9), q(r, STAFF, SOFFIT));
	let hand = kit::Hand {
		font:  "segoeuib.ttf",
		space: 0.04,
		lean:  0.0,
		mark:  kit::Mark::None
	};
	p.letters("TOILETS    STAIRS    STAFF ONLY", hand, Vec3::new((l + r) * 0.5, y + 3.3, SOUTH), Vec3::NEG_Z, 0.19, 2.7, [240, 240, 236], Some(0.0));
}

fn balcony(
	p: &mut Build,
	f: usize
) {
	let y = f as f32 * LEVEL;
	let v = void(f);
	tiles(p, y, Some(v));
	let (edge, lip) = (v.ring(N), v.grown(0.2).ring(N));
	let low = y - LEVEL + SOFFIT;
	// The white band: smooth, in long panels with a hair of a joint between.
	p.lot.m(M::White).band(&edge, true, (low - 0.06, y + 0.16), 1.0, ONE);
	p.lot.m(M::White).washer(&edge, &v.grown(0.06).ring(N), low - 0.06, false, ONE);
	p.lot.m(M::White).band(&v.grown(0.06).ring(N), true, (low - 0.06, low), -1.0, ONE);
	p.lot.m(M::Granite).washer(&edge, &lip, y + 0.16, true, ONE);
	p.lot.m(M::Granite).band(&lip, true, (y, y + 0.16), -1.0, ONE);
	// A run of dark tile round it underfoot.
	p.lot.m(M::Dark).washer(&lip, &v.grown(0.62).ring(N), y + 0.004, true, ONE);
	p.lot.m(M::Rose).washer(&v.grown(0.62).ring(N), &v.grown(0.76).ring(N), y + 0.004, true, ONE);
	let mid = v.grown(0.1).ring(N);
	let gap = |q: Vec2| {
		RIDES.iter().any(|(from, to, g)| {
			let end = if *g + 1 == f {
				*to
			} else if *g == f {
				*from
			} else {
				return false;
			};
			(q.x - end).abs() < 1.6 && (q.y - MID).abs() < 1.78
		})
	};
	let inner = v.grown(-0.004).ring(N);
	let mut run: Vec<Vec3> = Vec::new();
	let mut since = 9.0f32;
	for i in 0..=N {
		let (a, b) = (mid[i % N], mid[(i + 1) % N]);
		let d = a.distance(b);
		if i < N && since > 1.9 {
			let (s, t) = (inner[i], (inner[(i + 1) % N] - inner[i]).normalize());
			let q = Quat::from_rotation_arc(Vec3::X, Vec3::new(t.x, 0.0, t.y));
			p.lot.m(M::Black).turned(up(s, y - 0.32), Vec3::new(0.003, 0.46, 0.002), q, ONE);
		}
		if gap(a) || gap(b) {
			if run.len() > 1 {
				p.lot.m(M::Timber).tube(&run, 0.032, 10, ONE);
			}
			run.clear();
			since = 9.0;
			continue;
		}
		run.push(up(a, y + 1.12));
		if i == N {
			break;
		}
		let (lo, hi) = (a.min(b), a.max(b));
		p.lot.hard(Vec3::new(lo.x - 0.03, y, lo.y - 0.03), Vec3::new(hi.x + 0.03, y + 1.14, hi.y + 0.03));
		let t = (b - a) / d;
		let q = Quat::from_rotation_arc(Vec3::X, Vec3::new(t.x, 0.0, t.y));
		p.lot.m(M::Glass).turned(up((a + b) * 0.5, y + 0.64), Vec3::new(d * 0.5, 0.4, 0.005), q, ONE);
		for h in [0.21, 1.06] {
			p.lot.m(M::Black).turned(up((a + b) * 0.5, y + h), Vec3::new(d * 0.5 + 0.002, 0.014, 0.014), q, ONE);
		}
		since += d;
		if since > 1.45 {
			since = 0.0;
			p.lot.m(M::Black).turned(up(a, y + 0.63), Vec3::new(0.012, 0.47, 0.03), q, ONE);
		}
	}
	if run.len() > 1 {
		p.lot.m(M::Timber).tube(&run, 0.032, 10, ONE);
	}
}

fn column(
	p: &mut Build,
	c: Vec2
) {
	let o = |y: f32, r: f32| (Vec3::Y * y, r, r);
	let at = up(c, 0.0);
	p.lot.m(M::Granite).skin(at, Quat::IDENTITY, &[o(0.32, 0.46), o(TOP - 0.7, 0.46)], 36, ONE);
	p.lot.m(M::Dark).skin(at, Quat::IDENTITY, &[o(0.0, 0.56), o(0.22, 0.56), o(0.3, 0.5), o(0.33, 0.47)], 36, ONE);
	for f in 0..FLOORS {
		let y = f as f32 * LEVEL;
		if f > 0 {
			p.lot.m(M::Steel).skin(at + Vec3::Y * y, Quat::IDENTITY, &[o(0.165, 0.49), o(0.2, 0.49), o(0.22, 0.465)], 36, ONE);
		}
		p.lot.m(M::Steel).skin(at + Vec3::Y * (y + SOFFIT), Quat::IDENTITY, &[o(-0.1, 0.465), o(-0.07, 0.49), o(-0.06, 0.49)], 36, ONE);
	}
	p.lot.hard(at - Vec3::new(0.42, 0.0, 0.42), at + Vec3::new(0.42, TOP - 0.7, 0.42));
}

fn escalators(
	p: &mut Build,
	(from, to, f): (f32, f32, usize)
) {
	const K: usize = 24;
	let y0 = f as f32 * LEVEL;
	let d = (to - from).signum();
	let run = (to - from) / K as f32;
	let rise = LEVEL / K as f32;
	let v = |x: f32, y: f32, z: f32| Vec3::new(x, y0 + y, z);
	// Along the slope, with a level stretch at each end: how high the steps' noses are there.
	let line = [(from - d * 0.95, 0.0f32), (from + d * 0.1, 0.0), (to - d * 0.1, LEVEL), (to + d * 0.95, LEVEL)];
	for z in LANES {
		for i in 0..K {
			let (a, b) = (from + run * i as f32, from + run * (i + 1) as f32);
			let h = rise * (i + 1) as f32;
			p.lot.bx(M::Black, v(a, h - 0.24, z - STEP_W), v(b, h - 0.006, z + STEP_W));
			// Grooved treads.
			for k in 0..17 {
				let w = z - STEP_W + 0.03 + k as f32 * 0.0606;
				p.lot.bx(M::Steel, v(a, h - 0.008, w), v(b, h, w + 0.03));
			}
			p.lot.tint(M::Gloss, v(a, h - 0.002, z - STEP_W), v(a + d * 0.03, h + 0.001, z + STEP_W), rgb(214, 160, 20));
			p.lot.hard(v(a, 0.0, z - STEP_W), v(b, h, z + STEP_W));
		}
		for (x, y) in [(from - d * 0.95, 0.0), (to, LEVEL)] {
			p.lot.bx(M::Steel, v(x, y - 0.04, z - STEP_W), v(x + d * 0.95, y + 0.008, z + STEP_W));
			p.lot.hard(v(x, y - 0.3, z - STEP_W), v(x + d * 0.95, y + 0.008, z + STEP_W));
		}
		for s in [-1.0f32, 1.0] {
			let w = z + s * (STEP_W + 0.05);
			// Skirt, glass and the rubber rail, rounded over at the ends.
			for k in line.windows(2) {
				let ((x0, h0), (x1, h1)) = (k[0], k[1]);
				for (m, lo, hi, n) in [(M::Steel, -0.1, 0.22, -s), (M::Steel, -0.1, 0.22, s), (M::Glass, 0.22, 0.9, s)] {
					let o = if m == M::Steel { n * 0.05 } else { 0.0 };
					p.lot.m(m).flat([v(x0, h0 + lo, w + o), v(x1, h1 + lo, w + o), v(x1, h1 + hi, w + o), v(x0, h0 + hi, w + o)], Vec3::Z * n, ONE);
				}
				let up = Vec3::new(-(h1 - h0) / (x1 - x0), 1.0, 0.0).normalize();
				p.lot.m(M::Steel).flat([v(x0, h0 + 0.22, w - 0.05), v(x1, h1 + 0.22, w - 0.05), v(x1, h1 + 0.22, w + 0.05), v(x0, h0 + 0.22, w + 0.05)], up, ONE);
			}
			let (e0, e1) = (line[0], line[3]);
			let bend = |x: f32, h: f32, out: f32, low: bool| -> Vec<Vec3> {
				(0..=6)
					.map(|i| {
						let a = i as f32 / 6.0 * std::f32::consts::PI;
						let a = if low { std::f32::consts::PI - a } else { a };
						v(x + out * a.sin() * 0.34, h + 0.58 + a.cos() * 0.34, w)
					})
					.collect()
			};
			let mut rail = bend(e0.0, e0.1, -d, true);
			rail.extend([v(line[1].0, line[1].1 + 0.92, w), v(line[2].0, line[2].1 + 0.92, w)]);
			rail.extend(bend(e1.0, e1.1, d, false));
			p.lot.m(M::Black).tube(&rail, 0.034, 8, ONE);
			for i in 0..K {
				let h = rise * (i + 1) as f32;
				let (a, b) = (from + run * i as f32, from + run * (i + 1) as f32);
				p.lot.hard(v(a, 0.0, w - 0.05), v(b, h + 0.92, w + 0.05));
			}
			for (x, y) in [(from - d * 0.95, 0.0), (to, LEVEL)] {
				p.lot.hard(v(x, y, w - 0.05), v(x + d * 0.95, y + 0.92, w + 0.05));
			}
		}
	}
	// The white casing under them, like the balconies', with a strip of light along it.
	let (z0, z1) = (LANES[0] - STEP_W - 0.11, LANES[1] + STEP_W + 0.11);
	let under = |h: f32| (h - 0.95).max(if f == 0 { -0.02 } else { 0.0 });
	const J: usize = 30;
	let at = |i: usize| {
		let x = line[0].0 + (line[3].0 - line[0].0) * i as f32 / J as f32;
		let k = ((x - line[1].0) / (line[2].0 - line[1].0)).clamp(0.0, 1.0);
		(x, k * LEVEL)
	};
	for i in 0..J {
		let ((xa, ha), (xb, hb)) = (at(i), at(i + 1));
		for (z, s) in [(z0, -1.0f32), (z1, 1.0)] {
			p.lot.m(M::White).flat([v(xa, under(ha), z), v(xb, under(hb), z), v(xb, hb + 0.2, z), v(xa, ha + 0.2, z)], Vec3::Z * s, ONE);
		}
		let n = Vec3::new((under(hb) - under(ha)) / (xb - xa), -1.0, 0.0).normalize();
		if under(hb) > 0.01 {
			p.lot.m(M::White).flat([v(xa, under(ha), z0), v(xb, under(hb), z0), v(xb, under(hb), z1), v(xa, under(ha), z1)], n, ONE);
			p.lot.m(M::Warm).flat(
				[v(xa, under(ha), MID - 0.07), v(xb, under(hb), MID - 0.07), v(xb, under(hb), MID + 0.07), v(xa, under(ha), MID + 0.07)].map(|p| p + n * 0.004),
				n,
				ONE
			);
		}
		p.lot.m(M::White).flat(
			[v(xa, ha + 0.2, LANES[0] + STEP_W + 0.1), v(xb, hb + 0.2, LANES[0] + STEP_W + 0.1), v(xb, hb + 0.2, LANES[1] - STEP_W - 0.1), v(xa, ha + 0.2, LANES[1] - STEP_W - 0.1)],
			Vec3::Y,
			ONE
		);
	}
	for i in 0..K {
		let h = rise * (i + 1) as f32;
		let (a, b) = (from + run * i as f32, from + run * (i + 1) as f32);
		p.lot.hard(v(a, 0.0, LANES[0]), v(b, h, LANES[1]));
	}
}

fn fountain(p: &mut Build) {
	let (c, r) = FOUNTAIN;
	let ring = |s: f32| Oval { c, a: s * 1.25, b: s }.ring(96);
	let (a, b, e) = (ring(r), ring(r - 0.42), ring(1.0));
	p.lot.m(M::Granite).band(&a, true, (0.0, 0.44), -1.0, ONE);
	p.lot.m(M::Dark).washer(&ring(r + 0.04), &ring(r - 0.46), 0.5, true, ONE);
	p.lot.m(M::Dark).band(&ring(r + 0.04), true, (0.44, 0.5), -1.0, ONE);
	p.lot.m(M::Dark).washer(&ring(r + 0.04), &a, 0.44, false, ONE);
	p.lot.m(M::Dark).band(&b, true, (0.1, 0.5), 1.0, ONE);
	p.lot.m(M::Water).washer(&b, &e, 0.36, true, ONE);
	// A tiered middle, dry, and trees standing in it.
	p.lot.m(M::Granite).band(&e, true, (0.2, 0.72), -1.0, ONE);
	p.lot.m(M::Dark).washer(&ring(1.05), &ring(0.72), 0.75, true, ONE);
	p.lot.m(M::Dark).band(&ring(1.05), true, (0.7, 0.75), -1.0, ONE);
	p.lot.m(M::Cloth).washer(&ring(0.74), &ring(0.02), 0.7, true, rgb(38, 28, 20));
	for (x, z, s) in [(0.0f32, 0.0f32, 2.3f32), (-0.55, 0.2, 1.5), (0.5, -0.22, 1.6), (0.12, 0.42, 1.25)] {
		let turn = p.rng.range(0.0, 6.0);
		p.model("potted_plant_01", Vec3::new(c.x + x, 0.3, c.y + z), turn, s, Vec2::ZERO, 0.0);
	}
	for i in 0..10 {
		let t = i as f32 / 10.0 * std::f32::consts::TAU;
		let w = up(c + Vec2::new(t.cos() * 2.0, t.sin() * 1.6), 0.36);
		p.lot.m(M::Steel).rod(w - Vec3::Y * 0.05, w + Vec3::Y * 0.07, 0.02, 8, ONE);
	}
	// Solid, following its curve.
	let n = 24;
	for i in 0..n {
		let x = -1.0 + (i as f32 + 0.5) * 2.0 / n as f32;
		let h = Oval { c, a: r * 1.25, b: r }.half(c.x + x * r * 1.25);
		let w = r * 1.25 / n as f32;
		p.lot.hard(Vec3::new(c.x + x * r * 1.25 - w, 0.0, c.y - h), Vec3::new(c.x + x * r * 1.25 + w, 0.5, c.y + h));
	}
	p.lot.hard(Vec3::new(c.x - 1.1, 0.0, c.y - 0.85), Vec3::new(c.x + 1.1, 1.6, c.y + 0.85));
}

fn bench(
	p: &mut Build,
	at: Vec3,
	along: Vec3
) {
	let across = along.cross(Vec3::Y);
	let q = Quat::from_rotation_arc(Vec3::X, along);
	for i in 0..6 {
		p.lot.m(M::Timber).turned(at + across * (-0.2 + i as f32 * 0.08) + Vec3::Y * 0.44, Vec3::new(0.9, 0.018, 0.032), q, ONE);
	}
	for s in [-0.66f32, 0.66] {
		p.lot.m(M::Black).turned(at + along * s + Vec3::Y * 0.21, Vec3::new(0.03, 0.21, 0.2), q, ONE);
	}
	let h = along.abs() * 0.9 + across.abs() * 0.24;
	p.lot.hard(at - h, at + h + Vec3::Y * 0.46);
}

fn planter(
	p: &mut Build,
	at: Vec3
) {
	let o = |y: f32, r: f32| (Vec3::Y * y, r, r);
	p.lot.m(M::White).skin(at, Quat::IDENTITY, &[o(0.0, 0.34), o(0.04, 0.36), o(0.58, 0.48), o(0.62, 0.48), o(0.62, 0.42), o(0.56, 0.41)], 32, ONE);
	p.lot.m(M::Cloth).rod(at + Vec3::Y * 0.5, at + Vec3::Y * 0.57, 0.41, 24, rgb(36, 27, 20));
	let turn = p.rng.range(0.0, 6.0);
	let s = p.rng.range(1.15, 1.5);
	p.model("potted_plant_01", at + Vec3::Y * 0.24, turn, s, Vec2::ZERO, 0.0);
	p.lot.hard(at - Vec3::new(0.42, 0.0, 0.42), at + Vec3::new(0.42, 1.5, 0.42));
}

fn furniture(p: &mut Build) {
	// Down the middle of the ground floor, clear of where people cross.
	for (x, z) in [(-30.0, 4.6), (-30.0, 15.4), (-10.0, 4.6), (-10.0, 15.4)] {
		bench(p, Vec3::new(x, 0.0, z), Vec3::X);
		planter(p, Vec3::new(x - 1.6, 0.0, z));
		planter(p, Vec3::new(x + 1.6, 0.0, z));
	}
	for x in [-1.6, 3.0] {
		bench(p, Vec3::new(x, 0.0, MID), Vec3::Z);
		planter(p, Vec3::new(x, 0.0, MID - 1.7));
		planter(p, Vec3::new(x, 0.0, MID + 1.7));
	}
	for f in 1..FLOORS {
		let y = f as f32 * LEVEL;
		for (x, z) in [(-45.0, 5.5), (-45.0, 14.5), (4.6, 5.5), (4.6, 14.5)] {
			planter(p, Vec3::new(x, y, z));
		}
		for z in [7.4, 12.6] {
			bench(p, Vec3::new(10.6, y, z), Vec3::Z);
		}
	}
	// "You are here": one on every floor, lit.
	for f in 0..FLOORS {
		let at = Vec3::new(-46.2, f as f32 * LEVEL, MID + if f == 0 { 5.0 } else { 2.6 });
		p.lot.solid(M::Black, at - Vec3::new(0.12, 0.0, 0.5), at + Vec3::new(0.12, 2.1, 0.5));
		let face = p.mats.add(StandardMaterial {
			base_color: Color::srgb(0.9, 0.9, 0.86),
			emissive: LinearRgba::rgb(1.6, 1.5, 1.3),
			..default()
		});
		let names: Vec<&str> = units().iter().filter(|u| u.floor == f).map(|u| u.name).collect();
		for n in [Vec3::X, Vec3::NEG_X] {
			p.hang(face.clone(), at + n * 0.122 + Vec3::Y * 1.1, n, Vec2::new(0.9, 1.9));
			let hand = |font| kit::Hand {
				font,
				space: 0.03,
				lean: 0.0,
				mark: kit::Mark::None
			};
			p.letters(["GROUND FLOOR", "FIRST FLOOR", "SECOND FLOOR"][f], hand("segoeuib.ttf"), at + n * 0.1 + Vec3::Y * 1.9, n, 0.08, 0.74, [110, 40, 30], None);
			for (i, w) in names.iter().take(13).enumerate() {
				p.letters(w, hand("segoeui.ttf"), at + n * 0.1 + Vec3::Y * (1.74 - i as f32 * 0.12), n, 0.045, 0.7, [30, 30, 34], None);
			}
		}
	}
}

fn staff(p: &mut Build) {
	for f in 0..FLOORS {
		let y = f as f32 * LEVEL;
		let q = |x: f32, h: f32, z: f32| Vec3::new(x, y + h, z);
		// Pipes and ducting overhead, and a stripe along the block.
		for (z, h, r) in [(30.6f32, 4.1f32, 0.06f32), (30.35, 4.2, 0.04), (28.4, 4.25, 0.05)] {
			p.lot.m(M::Steel).rod(q(X0, h, z), q(X1, h, z), r, 12, ONE);
		}
		p.lot.bx(M::Steel, q(X0, 3.7, 28.9), q(X1, 4.1, 29.4));
		// (Stopping at each doorway, as the wall does.)
		let gaps: Vec<Hole> = units()
			.iter()
			.filter(|u| u.floor == f && u.side > 0.0 && u.open())
			.map(|u| (u.door() - 0.6, u.door() + 0.6, y, y + 3.0))
			.chain([(PASSAGE.0 - 0.05, PASSAGE.1 + 0.05, y, y + 3.0)])
			.collect();
		for (x0, x1, _, _) in cut((X0, X1), (y + 1.12, y + 1.2), &gaps, &[]) {
			p.lot.tint(M::Gloss, q(x0, 1.12, STAFF + 0.12), q(x1, 1.2, STAFF + 0.123), rgb(70, 92, 104));
		}
		for u in units().iter().filter(|u| u.floor == f && u.side > 0.0 && u.open()) {
			let d = u.door();
			let hand = kit::Hand {
				font:  "arialbd.ttf",
				space: 0.02,
				lean:  0.0,
				mark:  kit::Mark::None
			};
			p.letters(u.name, hand, q(d - 1.5, 1.75, STAFF + 0.12), Vec3::Z, 0.1, 1.3, [50, 56, 60], None);
		}
		// Lamps: one in four still any good.
		for i in 0..10 {
			let x = -48.5 + i as f32 * 6.4;
			let glow = LinearRgba::rgb(8.0, 9.5, 9.0);
			let on = (i + f) % 3 == 0;
			let m = p.mats.add(StandardMaterial {
				base_color: Color::srgb(0.6, 0.62, 0.6),
				emissive: if on { glow } else { LinearRgba::BLACK },
				..default()
			});
			p.lot.bx(M::White, q(x - 0.66, 3.28, 29.72), q(x + 0.66, 3.36, 29.98));
			let mut g = kit::Geo::default();
			g.rod(q(x - 0.6, 3.25, 29.85), q(x + 0.6, 3.25, 29.85), 0.02, 8, ONE);
			let mesh = p.meshes.add(g.mesh(1.0));
			p.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), Transform::default()));
			if on {
				let bad = p.rng.range(0.0, 0.6);
				p.lamp(q(x, 3.2, 29.85), Vec3::NEG_Y, Color::srgb(0.86, 1.0, 0.94), 70_000.0, 8.0, Some((m, glow)), bad);
			}
		}
		lockers(p, f);
	}
	// The stairs between them.
	const K: usize = 28;
	let (from, to) = FLIGHT;
	for f in 0..FLOORS - 1 {
		let y = f as f32 * LEVEL;
		let (run, rise) = ((to - from) / K as f32, LEVEL / K as f32);
		for i in 0..K {
			let (a, b) = (from + run * i as f32, from + run * (i + 1) as f32);
			let h = y + rise * (i + 1) as f32;
			p.lot.solid(M::Concrete, Vec3::new(a, h - 0.3, FLIGHT_Z), Vec3::new(b, h, Z1));
			p.lot.tint(M::Gloss, Vec3::new(a, h, FLIGHT_Z), Vec3::new(a - 0.04, h + 0.002, Z1), rgb(206, 160, 30));
		}
		let rail = |h: f32| [Vec3::new(from, y + h, FLIGHT_Z + 0.03), Vec3::new(to, y + LEVEL + h, FLIGHT_Z + 0.03)];
		for h in [0.5, 0.98] {
			p.lot.m(M::Steel).tube(&rail(h), 0.022, 8, ONE);
		}
		for i in 0..K {
			let a = from + run * i as f32;
			let h = y + rise * (i + 1) as f32;
			p.lot.hard(Vec3::new(a, h - 0.3, FLIGHT_Z), Vec3::new(a + run, h + 1.0, FLIGHT_Z + 0.06));
			if i % 4 == 1 {
				p.lot.m(M::Steel).rod(Vec3::new(a, h, FLIGHT_Z + 0.03), Vec3::new(a, h + 1.0, FLIGHT_Z + 0.03), 0.014, 6, ONE);
			}
		}
		// Round the hole they come up through.
		let up = y + LEVEL;
		let side = if f + 2 < FLOORS { vec![] } else { vec![(FLIGHT.0 - 0.4, FLIGHT_Z, Z1)] };
		for (x, z0, z1) in side {
			p.lot.hard(Vec3::new(x - 0.03, up, z0), Vec3::new(x + 0.03, up + 1.0, z1));
			for h in [0.5, 0.98] {
				p.lot.m(M::Steel).rod(Vec3::new(x, up + h, z0), Vec3::new(x, up + h, z1), 0.022, 8, ONE);
			}
		}
		p.lot.hard(Vec3::new(to, up, FLIGHT_Z - 0.03), Vec3::new(from - 0.4, up + 1.0, FLIGHT_Z + 0.03));
		for h in [0.5, 0.98] {
			p.lot.m(M::Steel).rod(Vec3::new(to, up + h, FLIGHT_Z), Vec3::new(from - 0.4, up + h, FLIGHT_Z), 0.022, 8, ONE);
		}
		for i in 0..7 {
			let x = to + (from - 0.4 - to) * i as f32 / 6.0;
			p.lot.m(M::Steel).rod(Vec3::new(x, up, FLIGHT_Z), Vec3::new(x, up + 1.0, FLIGHT_Z), 0.014, 6, ONE);
		}
	}
	// The loading door, jammed not quite half open, and what was being loaded.
	let one = ONE;
	let (a, b) = DOCK;
	let h = 3.2 - DOCK_GAP;
	let k = (h / 0.1) as usize;
	for i in 0..k {
		let y = DOCK_GAP + 0.06 + i as f32 * (h - 0.06) / k as f32;
		p.lot.m(M::Steel).turned(Vec3::new((a + b) * 0.5, y + 0.045, Z1 + 0.2), Vec3::new((b - a) * 0.5, 0.05, 0.008), Quat::from_rotation_x(0.16), one);
	}
	p.lot.bx(M::Black, Vec3::new(a, DOCK_GAP, Z1 + 0.17), Vec3::new(b, DOCK_GAP + 0.07, Z1 + 0.23));
	p.lot.hard(Vec3::new(a, DOCK_GAP, Z1 + 0.15), Vec3::new(b, 3.2, Z1 + 0.25));
	for x in [a - 0.06, b] {
		p.lot.bx(M::Steel, Vec3::new(x, 0.0, Z1 - 0.02), Vec3::new(x + 0.06, 3.26, Z1 + 0.32));
	}
	for (i, (x, z)) in [(2.0f32, 30.4f32), (2.55, 30.5), (2.2, 30.0), (3.1, 30.45), (-4.3, 30.5)].into_iter().enumerate() {
		let turn = i as f32 * 0.7;
		p.model("cardboard_box_01", Vec3::new(x, 0.0, z), turn, 1.25, Vec2::new(0.26, 0.32), 0.42);
	}
	p.commands.spawn((
		PointLight {
			color: Color::srgb(1.0, 0.82, 0.58),
			intensity: if super::POWER { 60_000.0 } else { 0.0 },
			range: 9.0,
			shadows_enabled: super::POWER,
			..default()
		},
		Transform::from_xyz(-1.1, 2.9, 29.3)
	));
}

/// Staff lockers, along the outer wall: get in one.
fn lockers(
	p: &mut Build,
	f: usize
) {
	let y = f as f32 * LEVEL;
	let xs: &[f32] = match f {
		0 => &[-36.0, -35.1, -19.0, -18.1, 7.5, 8.4],
		1 => &[-34.0, -33.1, -14.0, -13.1, 5.5, 6.4],
		_ => &[-30.0, -29.1, -15.0, -14.1, 3.5, 4.4]
	};
	for x in xs {
		let at = Vec3::new(*x, y, Z1 - 0.22);
		p.lot.tint(M::Gloss, at + Vec3::new(-0.45, 0.0, -0.18), at + Vec3::new(0.45, 1.86, 0.21), rgb(74, 88, 96));
		for i in 0..3 {
			let c = at + Vec3::new(-0.3 + i as f32 * 0.3, 0.0, -0.185);
			p.lot.tint(M::Gloss, c + Vec3::new(-0.139, 0.09, -0.012), c + Vec3::new(0.139, 1.8, 0.0), rgb(86, 102, 110));
			for k in 0..4 {
				for h in [1.6, 0.26] {
					let h = h - k as f32 * 0.034;
					p.lot.bx(M::Black, c + Vec3::new(-0.07, h, -0.0135), c + Vec3::new(0.07, h + 0.01, -0.011));
				}
			}
			p.lot.bx(M::Steel, c + Vec3::new(0.085, 0.95, -0.03), c + Vec3::new(0.105, 1.07, -0.012));
		}
		p.lot.hard(at - Vec3::new(0.45, 0.0, 0.2), at + Vec3::new(0.45, 1.86, 0.2));
		let spot = crate::maps::school::hide::Spot::new(at, 1.0);
		let i = p.spots.len();
		p.commands.spawn((Transform::from_translation(at), spot.prompt(i), Loose));
		p.spots.push(spot);
	}
}

fn dome(p: &mut Build) {
	let y = TOP - LEVEL + SOFFIT;
	let v = void(FLOORS);
	// The top floor's ceiling, with the hole in it.
	let xs: Vec<f32> = {
		let mut xs: Vec<f32> = v.ring(N).iter().filter(|q| q.y <= MID + 0.01).map(|q| q.x).chain([X0, X1]).collect();
		xs.sort_by(f32::total_cmp);
		xs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
		xs
	};
	let half = |x: f32| if (x - v.c.x).abs() >= v.a { 0.0 } else { v.half(x) };
	for (lift, n, m) in [(0.0, Vec3::NEG_Y, M::White), (1.1, Vec3::Y, M::Concrete)] {
		for w in xs.windows(2) {
			let q = |x: f32, z: f32| Vec3::new(x, y + lift, z);
			let (ha, hb) = (half(w[0]), half(w[1]));
			let (n0, s0) = if lift > 0.0 { (Z0 - 0.3, Z1 + 0.3) } else { (NORTH, SOUTH) };
			p.lot.m(m).flat([q(w[0], n0), q(w[1], n0), q(w[1], MID - hb), q(w[0], MID - ha)], n, ONE);
			p.lot.m(m).flat([q(w[0], MID + ha), q(w[1], MID + hb), q(w[1], s0), q(w[0], s0)], n, ONE);
		}
	}
	p.lot.hard(Vec3::new(X0 - 0.3, y + 0.9, Z0 - 0.3), Vec3::new(X1 + 0.3, y + 1.1, Z1 + 0.3));
	// Steps up to the glass, light hidden behind each lip.
	let mut r = 0.0;
	let mut h = y;
	for (i, (rise, inn)) in [(0.5f32, 0.75f32), (0.45, 0.75), (0.5, 0.6)].into_iter().enumerate() {
		let a = v.grown(r).ring(N);
		p.lot.m(M::White).band(&a, true, (h, h + rise), 1.0, ONE);
		h += rise;
		let b = v.grown(r - inn).ring(N);
		p.lot.m(M::White).washer(&a, &b, h, false, ONE);
		if i < 2 {
			p.lot.m(M::White).band(&b, true, (h - 0.14, h), -1.0, ONE);
			p.lot.m(M::White).band(&v.grown(r - inn - 0.05).ring(N), true, (h - 0.14, h + 0.02), 1.0, ONE);
			p.lot.m(M::White).washer(&b, &v.grown(r - inn - 0.05).ring(N), h - 0.14, false, ONE);
			p.lot.m(M::Warm).band(&v.grown(r - 0.02).ring(N), true, (h - 0.05, h - 0.01), 1.0, ONE);
		}
		r -= inn;
	}
	// The glass over it, and its ribs.
	let o = v.grown(r);
	const K: usize = 7;
	let rings: Vec<(Vec<Vec2>, f32)> = (0..=K)
		.map(|i| {
			let a = i as f32 / K as f32 * std::f32::consts::FRAC_PI_2;
			let s = a.cos().max(0.02);
			(Oval { c: o.c, a: o.a * s, b: o.b * s }.ring(N), h + a.sin() * 2.6)
		})
		.collect();
	for w in rings.windows(2) {
		for i in 0..N {
			let j = (i + 1) % N;
			let q = [up(w[0].0[i], w[0].1), up(w[0].0[j], w[0].1), up(w[1].0[j], w[1].1), up(w[1].0[i], w[1].1)];
			let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
			let n = if n.y < 0.0 { n } else { -n };
			p.lot.m(M::Glass).flat(q, n, ONE);
		}
	}
	for (r, h) in &rings[..K] {
		let mut line: Vec<Vec3> = r.iter().map(|q| up(*q, *h)).collect();
		line.push(line[0]);
		p.lot.m(M::White).tube(&line, 0.045, 6, ONE);
	}
	for i in (0..N).step_by(8) {
		let line: Vec<Vec3> = rings.iter().map(|(r, h)| up(r[i], *h)).collect();
		p.lot.m(M::White).tube(&line, 0.04, 6, ONE);
	}
}

/// Out front and round the sides: stone below, pale panels above, the same white bands as in.
fn outside(p: &mut Build) {
	let top = TOP + 0.9;
	let front: [Hole; 1] = [(-5.0, 5.0, -0.3, 9.2)];
	let dock: [Hole; 1] = [(DOCK.0, DOCK.1, 0.0, 3.2)];
	for (m, y) in [(M::Granite, (-0.3, 4.2)), (M::White, (4.2, top))] {
		wall(p, m, true, (X0 - 0.3, X1 + 0.3), (Z0 - 0.3, Z0 - 0.1), y, &front);
		wall(p, m, true, (X0 - 0.3, X1 + 0.3), (Z1 + 0.1, Z1 + 0.3), y, &dock);
		for (i, x) in [(X0 - 0.3, X0 - 0.1), (X1 + 0.1, X1 + 0.3)].into_iter().enumerate() {
			let holes = if i == 0 { west_windows() } else { vec![] };
			wall(p, m, false, (Z0 - 0.1, Z1 + 0.1), x, y, &holes);
		}
	}
	let mut frame = |m: M, y0: f32, y1: f32, o: f32| {
		for (a, b) in [
			((X0 - 0.3 - o, Z0 - 0.3 - o), (-5.0, Z0 - 0.3)),
			((5.0, Z0 - 0.3 - o), (X1 + 0.3 + o, Z0 - 0.3)),
			((X0 - 0.3 - o, Z1 + 0.3), (X1 + 0.3 + o, Z1 + 0.3 + o)),
			((X0 - 0.3 - o, Z0 - 0.3), (X0 - 0.3, Z1 + 0.3)),
			((X1 + 0.3, Z0 - 0.3), (X1 + 0.3 + o, Z1 + 0.3))
		] {
			p.lot.bx(m, Vec3::new(a.0, y0, a.1), Vec3::new(b.0, y1, b.1));
		}
	};
	frame(M::Dark, 4.15, 4.35, 0.06);
	frame(M::White, 9.2, 9.6, 0.14);
	frame(M::White, top - 0.35, top, 0.22);
	// Joints between the panels, every four metres and at each storey.
	for i in 0..17 {
		let x = X0 + i as f32 * 4.0;
		if x.abs() > 5.2 {
			p.lot.bx(M::Black, Vec3::new(x - 0.008, 4.35, Z0 - 0.303), Vec3::new(x + 0.008, top - 0.35, Z0 - 0.29));
		}
		p.lot.bx(M::Black, Vec3::new(x - 0.008, 4.35, Z1 + 0.29), Vec3::new(x + 0.008, top - 0.35, Z1 + 0.303));
	}
	// A tall glass wall over the doors, in a white portal.
	let z = Z0 - 0.3;
	for x in [-5.6f32, 5.0] {
		p.lot.solid(M::White, Vec3::new(x, 0.0, z - 1.1), Vec3::new(x + 0.6, 10.2, z));
	}
	p.lot.solid(M::White, Vec3::new(-5.6, 9.2, z - 1.1), Vec3::new(5.6, 10.6, z));
	p.lot.solid(M::White, Vec3::new(-5.0, 2.6, z - 0.9), Vec3::new(5.0, 2.95, z + 0.2));
	p.lot.bx(M::Glass, Vec3::new(-5.0, 2.95, z + 0.1), Vec3::new(5.0, 9.2, z + 0.112));
	p.lot.hard(Vec3::new(-5.0, 2.6, z + 0.05), Vec3::new(5.0, 9.2, z + 0.2));
	for i in 0..=8 {
		let x = -5.0 + i as f32 * 1.25;
		p.lot.bx(M::Black, Vec3::new(x - 0.03, 2.95, z + 0.04), Vec3::new(x + 0.03, 9.2, z + 0.16));
	}
	for h in [4.5f32, 6.05, 7.6] {
		p.lot.bx(M::Black, Vec3::new(-5.0, h - 0.025, z + 0.06), Vec3::new(5.0, h + 0.025, z + 0.16));
	}
	let hand = kit::Hand {
		font:  "georgiab.ttf",
		space: 0.12,
		lean:  0.0,
		mark:  kit::Mark::Leaf
	};
	p.letters("WINTERGROVE MALL", hand, Vec3::new(0.0, 9.9, z - 1.1), Vec3::NEG_Z, 0.78, 10.2, [255, 232, 196], Some(0.12));
	// The names on the road side.
	for (i, n) in ["GREENFARE", "GRANDISON", "HARLOWE"].iter().enumerate() {
		let b = super::fronts::brand(n);
		p.letters(n, b.hand, Vec3::new(-44.0 + i as f32 * 14.0, 7.0, z), Vec3::NEG_Z, 1.05, 8.0, [120, 110, 96], if i == 1 { Some(0.4) } else { None });
	}
	for x in [-30.0f32, -14.0] {
		p.lot.bx(M::Black, Vec3::new(x - 0.14, 3.6, z - 0.22), Vec3::new(x + 0.14, 3.75, z));
		p.lot.bx(M::Warm, Vec3::new(x - 0.12, 3.59, z - 0.2), Vec3::new(x + 0.12, 3.6, z - 0.04));
		p.lamp(Vec3::new(x, 3.5, z - 0.2), Vec3::NEG_Y, Color::srgb(1.0, 0.8, 0.55), 120_000.0, 8.0, None, 0.0);
	}
	p.lamp(Vec3::new(0.0, 2.5, z - 0.5), Vec3::NEG_Y, Color::srgb(1.0, 0.84, 0.62), 160_000.0, 8.0, None, 0.0);
	p.lot.bx(M::Warm, Vec3::new(-4.6, 2.585, z - 0.52), Vec3::new(4.6, 2.6, z - 0.44));
	// Washes of light up the front, from the paving.
	for (x, power) in [(-24.0f32, 500_000.0f32), (-9.5, 700_000.0), (-3.2, 900_000.0), (3.2, 900_000.0), (9.0, 600_000.0)] {
		let foot = Vec3::new(x, 0.12, z - 3.2);
		p.lot.bx(M::Black, foot - Vec3::new(0.16, 0.12, 0.1), foot + Vec3::new(0.16, 0.06, 0.1));
		p.lamp(foot + Vec3::Y * 0.15, Vec3::new(0.0, 1.0, 0.42).normalize(), Color::srgb(1.0, 0.86, 0.66), power, 17.0, None, 0.0);
	}
	// Plant on the roof, and by the back.
	for (x, zz) in [(-47.0f32, 24.0f32), (-30.0, 26.0), (6.0, 25.0)] {
		p.lot.bx(M::Steel, Vec3::new(x, TOP + 0.35, zz), Vec3::new(x + 3.0, TOP + 1.9, zz + 2.0));
	}
	p.model("exterior_aircon_unit", Vec3::new(6.5, 2.9, Z1 + 0.5), std::f32::consts::PI, 1.0, Vec2::ZERO, 0.0);
	p.lamp(Vec3::new(-1.1, 3.6, Z1 + 0.9), Vec3::NEG_Y, Color::srgb(1.0, 0.82, 0.58), 900_000.0, 13.0, None, 0.0);
	p.lot.bx(M::Black, Vec3::new(-1.35, 3.65, Z1 + 0.3), Vec3::new(-0.85, 3.8, Z1 + 1.05));
	p.lot.bx(M::Warm, Vec3::new(-1.3, 3.64, Z1 + 0.6), Vec3::new(-0.9, 3.65, Z1 + 1.0));
}

/// The hall inside the front doors.
fn entrance(p: &mut Build) {
	for x in [(-4.0f32, -3.9f32), (3.9, 4.0)] {
		wall(p, M::White, false, (Z0, NORTH), x, (0.0, SOFFIT), &[]);
	}
	for x in [-3.9f32, 3.87] {
		p.lot.bx(M::Granite, Vec3::new(x, 0.0, Z0), Vec3::new(x + 0.03, 1.0, NORTH));
	}
	let q = |x: f32, z: f32, h: f32| Vec3::new(x, h, z);
	p.lot.m(M::White).flat([q(-4.0, Z0, 3.6), q(4.0, Z0, 3.6), q(4.0, NORTH, 3.6), q(-4.0, NORTH, 3.6)], Vec3::NEG_Y, ONE);
	p.lot.bx(M::White, q(-4.0, NORTH - 0.2, 3.6), q(4.0, NORTH, SOFFIT));
	p.lot.hard(q(-4.0, Z0, 3.6), q(4.0, NORTH, SOFFIT));
	p.lot.m(M::Field).flat([q(-4.0, Z0, 0.004), q(4.0, Z0, 0.004), q(4.0, NORTH, 0.004), q(-4.0, NORTH, 0.004)], Vec3::Y, ONE);
	p.lot.tint(M::Cloth, q(-3.0, Z0 + 0.3, 0.0), q(3.0, Z0 + 2.2, 0.012), rgb(52, 48, 46));
	let hand = kit::Hand {
		font:  "georgiab.ttf",
		space: 0.1,
		lean:  0.0,
		mark:  kit::Mark::Leaf
	};
	p.letters("WELCOME TO WINTERGROVE", hand, q(0.0, NORTH, 3.87), Vec3::Z, 0.3, 6.6, [255, 226, 180], Some(0.0));
	for x in [-3.3f32, 3.3] {
		planter(p, q(x, -5.0, 0.0));
	}
	for (x, z) in [(-2.0f32, -6.0f32), (2.0, -6.0), (-2.0, -2.5), (2.0, -2.5)] {
		p.lot.m(M::Warm).rod(q(x, z, 3.598), q(x, z, 3.59), 0.08, 16, ONE);
	}
	p.lamp(q(0.0, -4.0, 3.5), Vec3::NEG_Y, Color::srgb(1.0, 0.82, 0.58), 200_000.0, 9.0, None, 0.0);
}

/// Down the concourse: small round lamps sunk in the ceilings, all the way along. Some are out
/// and some can't make up their minds.
fn lights(p: &mut Build) {
	let glow = LinearRgba::rgb(13.0, 9.6, 6.0);
	for f in 0..FLOORS {
		let y = f as f32 * LEVEL + SOFFIT;
		for (side, z) in [(0usize, NORTH + 1.75), (1, SOUTH - 1.75)] {
			for b in 0..8 {
				let x0 = X0 + b as f32 * 8.0;
				let k = (b * 5 + f * 3 + side * 4) % 9;
				let (on, bad) = match k {
					0 | 5 => (false, 0.0),
					3 => (true, 0.5),
					7 => (true, 0.16),
					_ => (true, 0.0)
				};
				let m = if bad > 0.0 || (on && !super::POWER) {
					Some(p.mats.add(StandardMaterial {
						base_color: Color::srgb(0.7, 0.68, 0.64),
						emissive: glow,
						..default()
					}))
				} else {
					None
				};
				let mut g = kit::Geo::default();
				for i in 0..4 {
					let a = Vec3::new(x0 + 1.0 + i as f32 * 2.0, y, z);
					p.lot.m(M::Steel).rod(a - Vec3::Y * 0.004, a, 0.11, 18, ONE);
					let (c, d) = (a - Vec3::Y * 0.007, a - Vec3::Y * 0.003);
					match (&m, on) {
						(Some(_), _) => g.rod(c, d, 0.082, 16, ONE),
						(None, true) => p.lot.m(M::Warm).rod(c, d, 0.082, 16, ONE),
						_ => p.lot.m(M::Paint).rod(c, d, 0.082, 16, rgb(120, 118, 112))
					}
				}
				if let Some(m) = &m {
					let mesh = p.meshes.add(g.mesh(1.0));
					p.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), Transform::default()));
				}
				if on {
					p.lamp(Vec3::new(x0 + 4.0, y - 0.1, z), Vec3::NEG_Y, Color::srgb(1.0, 0.83, 0.62), 620_000.0, 10.5, m.map(|m| (m, glow)), bad);
				}
			}
		}
	}
	// What the dome throws down, and what comes back up off the floor.
	for (x, y, power) in [(-31.0f32, 12.6f32, 1_600_000.0f32), (-20.0, 12.6, 1_600_000.0), (-8.0, 12.6, 1_600_000.0), (-30.0, 5.4, 700_000.0), (-12.0, 4.4, 700_000.0)].into_iter().filter(|_| super::POWER) {
		p.commands.spawn((
			PointLight {
				color: Color::srgb(1.0, 0.84, 0.64),
				intensity: power,
				range: 22.0,
				radius: 0.15,
				shadows_enabled: false,
				..default()
			},
			Transform::from_xyz(x, y, MID)
		));
	}
}

/// Out front: tarmac, bays, lamps on poles, and the few cars nobody came back for.
fn car_park(p: &mut Build) {
	let (x0, x1, z0, z1) = crate::maps::school::yard::YARD;
	let tar = rgb(84, 84, 88);
	p.lot.tint(M::Concrete, Vec3::new(x0, -0.05, z0), Vec3::new(x1, 0.03, z1), tar);
	// Paving along the front, a kerb, and a crossing to the doors.
	p.lot.tint(M::Concrete, Vec3::new(x0, -0.05, z1), Vec3::new(x1, 0.05, Z0 - 0.3), rgb(196, 190, 180));
	p.lot.tint(M::Concrete, Vec3::new(x0, -0.05, z1 - 0.16), Vec3::new(x1, 0.09, z1), rgb(170, 166, 158));
	let white = rgb(196, 194, 184);
	let mut line = |a: (f32, f32), b: (f32, f32), c: [f32; 4]| p.lot.tint(M::Paint, Vec3::new(a.0, 0.028, a.1), Vec3::new(b.0, 0.034, b.1), c);
	for i in 0..7 {
		let x = -1.9 + i as f32;
		line((x, -17.4), (x + 0.5, -13.0), white);
	}
	for i in 0..5 {
		let x = 10.4 + i as f32 * 2.7;
		line((x, -18.0), (x + 0.1, -13.0), white);
	}
	for i in 0..5 {
		let x = -16.6 + i as f32 * 2.7;
		line((x, -18.0), (x + 0.1, -13.0), white);
	}
	for (x, z, turn) in [(14.5f32, -15.4f32, 0.02f32), (-12.6, -15.5, 3.12)] {
		p.model("covered_car", Vec3::new(x, 0.03, z), turn, 1.0, Vec2::new(0.95, 2.25), 1.5);
	}
	for (x, z, reach, works) in [(-8.0f32, -13.4f32, -1.0f32, Some(0.0f32)), (9.4, -13.4, -1.0, Some(0.35)), (-13.0, -27.2, 1.0, Some(0.06)), (19.5, -27.2, 1.0, None)] {
		let foot = Vec3::new(x, 0.0, z);
		let head = foot + Vec3::new(0.0, 5.9, reach * 1.3);
		p.lot.m(M::Black).tube(&[foot, foot + Vec3::Y * 5.2, foot + Vec3::new(0.0, 5.75, reach * 0.35), head], 0.06, 10, ONE);
		p.lot.bx(M::Black, head - Vec3::new(0.17, 0.05, 0.36), head + Vec3::new(0.17, 0.05, 0.36));
		p.lot.solid(M::Concrete, foot - Vec3::new(0.25, 0.0, 0.25), foot + Vec3::new(0.25, 0.6, 0.25));
		p.lot.hard(foot - Vec3::new(0.07, 0.0, 0.07), foot + Vec3::new(0.07, 5.2, 0.07));
		let glow = LinearRgba::rgb(14.0, 10.5, 6.6);
		let lens = p.mats.add(StandardMaterial {
			base_color: Color::srgb(0.6, 0.58, 0.5),
			emissive: if works.is_some() { glow } else { LinearRgba::BLACK },
			..default()
		});
		let mut g = kit::Geo::default();
		g.bx(head - Vec3::new(0.13, 0.06, 0.3), head + Vec3::new(0.13, -0.04, 0.3), ONE);
		let mesh = p.meshes.add(g.mesh(1.0));
		p.commands.spawn((Mesh3d(mesh), MeshMaterial3d(lens.clone()), bevy::pbr::NotShadowCaster, Transform::default()));
		if let Some(bad) = works {
			p.lamp(head - Vec3::Y * 0.1, Vec3::NEG_Y, Color::srgb(1.0, 0.84, 0.62), 800_000.0, 19.0, Some((lens, glow)), bad);
		}
	}
	// The yard round the back.
	p.lot.tint(M::Concrete, Vec3::new(-9.0, -0.05, Z1 + 0.3), Vec3::new(8.0, 0.02, Z1 + 11.0), tar);
	for x in [DOCK.0 - 0.45, DOCK.1 + 0.45] {
		p.lot.m(M::Gloss).rod(Vec3::new(x, 0.0, Z1 + 1.1), Vec3::new(x, 1.0, Z1 + 1.1), 0.07, 14, rgb(206, 160, 30));
		p.lot.hard(Vec3::new(x - 0.07, 0.0, Z1 + 1.03), Vec3::new(x + 0.07, 1.0, Z1 + 1.17));
	}
	let hand = kit::Hand {
		font:  "arialbd.ttf",
		space: 0.02,
		lean:  0.0,
		mark:  kit::Mark::None
	};
	p.letters("DELIVERIES ONLY", hand, Vec3::new(-3.9, 2.4, Z1 + 0.3), Vec3::Z, 0.2, 2.4, [226, 222, 210], None);
}
