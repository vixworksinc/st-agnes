//! Your hands on the wheel: fingers closed round the rim, going round with it, one letting go
//! and taking a new hold when it's been taken too far; and the arms behind them.

use std::f32::consts::{PI, TAU};

use bevy::{light::NotShadowCaster, prelude::*};

use super::{
	autos,
	cabin,
	land::{par, Sheet},
	Journey, Stage
};
use crate::customize::{ik::two_bone, schema::Slot, Look};

/// How thick the rim is.
const ROUND: f32 = 0.0165;
const UPPER: f32 = 0.30;
const FORE: f32 = 0.255;
/// The wrist's end, in the hand's own space (out from the hub, up along the rim, towards you).
const WRIST: Vec3 = Vec3::new(0.019, -0.060, 0.118);

/// A piece of an arm, left (false) or right.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Limb {
	Hand(bool),
	Fore(bool),
	Elbow(bool),
	Upper(bool)
}

#[derive(Resource)]
pub struct Skins {
	coat:  Handle<StandardMaterial>,
	skin:  Handle<StandardMaterial>,
	glove: Handle<StandardMaterial>
}

struct Bone {
	a:  Vec3,
	b:  Vec3,
	ra: f32,
	rb: f32
}

impl Bone {
	fn d(
		&self,
		p: Vec3
	) -> (f32, f32) {
		let ab = self.b - self.a;
		let t = ((p - self.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
		(p.distance(self.a + ab * t) - (self.ra + (self.rb - self.ra) * t), t)
	}
}

fn melt(
	a: f32,
	b: f32,
	k: f32
) -> f32 {
	let h = (k - (a - b).abs()).max(0.0) / k;
	a.min(b) - h * h * k * 0.25
}

struct Shape {
	fingers: Vec<[Bone; 3]>,
	palm:    Vec<Bone>,
	thumb:   [Bone; 3]
}

impl Shape {
	fn new() -> Self {
		// Round the rim, from the side that faces you towards the outside and over the far side.
		let at = |deg: f32, r: f32, y: f32| {
			let a = deg.to_radians();
			Vec3::new(r * a.sin(), y, r * a.cos())
		};
		let bone = |a: Vec3, b: Vec3, ra: f32, rb: f32| Bone { a, b, ra, rb };
		let heel = Vec3::new(0.021, -0.040, 0.088);
		let mut fingers = Vec::new();
		let mut palm = vec![bone(heel, WRIST + Vec3::new(0.0, -0.010, 0.022), 0.0235, 0.0245)];
		for (y, r, l) in [(0.0315f32, 0.0088f32, 0.95f32), (0.0110, 0.0093, 1.0), (-0.0095, 0.0088, 0.96), (-0.0285, 0.0077, 0.84)] {
			let a0 = 84.0 - 6.0 * (1.0 - l) * 6.0;
			let knuckle = at(a0, 0.0355, y);
			let mid = at(a0 + 76.0 * l, ROUND + r + 0.0035, y - 0.002);
			let last = at(a0 + 142.0 * l, ROUND + r + 0.0008, y - 0.004);
			let tip = at(a0 + 196.0 * l, ROUND + r * 0.92, y - 0.005);
			fingers.push([bone(knuckle, mid, r * 1.12, r * 1.02), bone(mid, last, r * 1.02, r * 0.95), bone(last, tip, r * 0.95, r * 0.84)]);
			palm.push(bone(knuckle + Vec3::new(-0.002, 0.0, 0.002), heel + Vec3::new(0.003, y * 0.35, -0.004), r * 1.22, 0.0165));
		}
		palm.push(bone(at(38.0, 0.0335, -0.012), heel + Vec3::new(-0.006, 0.002, -0.006), 0.0145, 0.019));
		let root = Vec3::new(0.012, -0.034, 0.064);
		let (j1, j2, end) = (Vec3::new(-0.004, -0.004, 0.0405), Vec3::new(-0.0085, 0.0235, 0.0315), Vec3::new(-0.0070, 0.0455, 0.0275));
		Shape { fingers, palm, thumb: [bone(root, j1, 0.0180, 0.0122), bone(j1, j2, 0.0118, 0.0104), bone(j2, end, 0.0104, 0.0086)] }
	}

	/// How far outside it a place is; how close to a joint's back; how much of a nail.
	fn d(
		&self,
		p: Vec3,
		glove: bool
	) -> (f32, f32, f32) {
		let mut palm = f32::MAX;
		for b in &self.palm {
			palm = melt(palm, b.d(p).0, 0.016);
		}
		let mut crease = 0.0f32;
		let mut digits = f32::MAX;
		for f in self.fingers.iter().chain([&self.thumb]) {
			let mut one = f32::MAX;
			for (i, b) in f.iter().enumerate() {
				one = melt(one, b.d(p).0, 0.0035);
				if i > 0 {
					// The wrinkles over each joint.
					let dir = (b.b - b.a).normalize();
					let along = (p - b.a).dot(dir);
					let near = (-(along / 0.0042).powi(2)).exp() * (-((p.distance(b.a) - b.ra) / 0.004).powi(2)).exp();
					crease = crease.max(near);
					if !glove {
						one += 0.00035 * near * (along * TAU / 0.0021).cos();
					}
				}
			}
			digits = melt(digits, one, 0.0022);
		}
		let mut d = melt(palm, digits, 0.011);
		// The thumb's nail, the only one you can see.
		let q = p - Vec3::new(-0.0082, 0.0435, 0.0352);
		let nail = (1.0 - (q / Vec3::new(0.0068, 0.0082, 0.0045)).length()).clamp(0.0, 0.25) * 4.0;
		if glove {
			d -= 0.0014 + 0.0004 * crease;
		} else {
			d -= 0.0003 * nail;
		}
		(d, crease, if glove { 0.0 } else { nail })
	}
}

/// The hand as a surface, right or left.
fn hand(
	right: bool,
	glove: bool,
	tone: [f32; 3]
) -> Sheet {
	let s = Shape::new();
	const H: f32 = 0.0019;
	let lo = Vec3::new(-0.046, -0.100, -0.046);
	let hi = Vec3::new(0.068, 0.066, 0.152);
	let n = ((hi - lo) / H).ceil().as_uvec3();
	let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize);
	let field: Vec<Vec<f32>> = par(nz, |k| {
		(0..nx * ny).map(|i| s.d(lo + Vec3::new((i % nx) as f32, (i / nx) as f32, k as f32) * H, glove).0).collect()
	});
	let f = |x: usize, y: usize, z: usize| field[z][y * nx + x];
	let mut m = Sheet::default();
	let mut ids = vec![u32::MAX; nx * ny * nz];
	let id = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
	let flip = if right { 1.0 } else { -1.0 };
	for z in 0..nz - 1 {
		for y in 0..ny - 1 {
			for x in 0..nx - 1 {
				let c = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0), (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1)];
				let v = c.map(|(a, b, d)| f(x + a, y + b, z + d));
				let inside = v.iter().filter(|v| **v < 0.0).count();
				if inside == 0 || inside == 8 {
					continue;
				}
				let (mut sum, mut k) = (Vec3::ZERO, 0.0);
				for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
					if (v[a] < 0.0) != (v[b] < 0.0) {
						let t = v[a] / (v[a] - v[b]);
						let p = |i: usize| Vec3::new(c[i].0 as f32, c[i].1 as f32, c[i].2 as f32);
						sum += p(a).lerp(p(b), t);
						k += 1.0;
					}
				}
				let p = lo + (Vec3::new(x as f32, y as f32, z as f32) + sum / k) * H;
				let e = 0.0007;
				let g = |o: Vec3| s.d(p + o, glove).0 - s.d(p - o, glove).0;
				let nor = Vec3::new(g(Vec3::X * e), g(Vec3::Y * e), g(Vec3::Z * e)).normalize_or(Vec3::Z);
				let (_, crease, nail) = s.d(p, glove);
				let col = if glove {
					[1.0, 1.0, 1.0, 1.0]
				} else {
					// Redder at the joints and the ends, veins of shade between the fingers.
					let far = (0.02 - p.z).clamp(0.0, 0.06) / 0.06;
					let warm = crease * 0.5 + far * 0.35;
					let mut c = Vec3::from(tone);
					c = c.lerp(c * Vec3::new(1.05, 0.72, 0.66), warm.min(0.8));
					c = c.lerp(c * Vec3::new(1.12, 0.98, 0.95) + 0.05, nail);
					[c.x, c.y, c.z, 1.0]
				};
				let out = |v: Vec3| Vec3::new(v.x * flip, v.y, v.z);
				ids[id(x, y, z)] = m.v(out(p), out(nor), Vec2::new(p.y, p.x + p.z) * 7.0, col);
			}
		}
	}
	let mut quad = |a: usize, b: usize, c: usize, d: usize, turn: bool| {
		let q = [ids[a], ids[b], ids[c], ids[d]];
		if q.contains(&u32::MAX) {
			return;
		}
		if turn == right {
			m.idx.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
		} else {
			m.idx.extend([q[0], q[2], q[1], q[0], q[3], q[2]]);
		}
	};
	for z in 1..nz - 1 {
		for y in 1..ny - 1 {
			for x in 1..nx - 1 {
				let here = f(x, y, z) < 0.0;
				if here != (f(x + 1, y, z) < 0.0) {
					quad(id(x, y - 1, z - 1), id(x, y, z - 1), id(x, y, z), id(x, y - 1, z), here);
				}
				if here != (f(x, y + 1, z) < 0.0) {
					quad(id(x - 1, y, z - 1), id(x - 1, y, z), id(x, y, z), id(x, y, z - 1), here);
				}
				if here != (f(x, y, z + 1) < 0.0) {
					quad(id(x - 1, y - 1, z), id(x, y - 1, z), id(x, y, z), id(x - 1, y, z), here);
				}
			}
		}
	}
	m
}

/// A sleeve, a metre of it along +y, folded where the cloth gathers.
fn sleeve(
	r0: f32,
	r1: f32,
	long: f32,
	cuff: bool
) -> Sheet {
	let mut m = Sheet::default();
	let (nu, nv) = (40usize, 44usize);
	let r = |u: f32, v: f32| {
		let a = u * TAU;
		let base = r0 + (r1 - r0) * v;
		let fold = ((v * 26.0 + (a * 2.0).sin() * 1.1 + (a + 1.3).cos() * 1.4).sin() * 0.5 + 0.5).powi(2);
		let some = 0.4 + 0.6 * ((a * 1.0 + v * 3.0).sin() * 0.5 + 0.5);
		let mut r = base + 0.0038 * fold * some;
		if cuff && v < 0.09 {
			r = base + 0.0022 - if v < 0.004 { 0.006 } else { 0.0 } - if (v - 0.082).abs() < 0.006 { 0.0018 } else { 0.0 };
		}
		r
	};
	let at = |u: f32, v: f32| {
		let a = u * TAU;
		Vec3::new(a.cos() * r(u, v), v * long, a.sin() * r(u, v))
	};
	for i in 0..=nu {
		for j in 0..=nv {
			let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
			let e = 0.004;
			let n = (at(u, v + e) - at(u, v - e)).cross(at(u + e, v) - at(u - e, v)).normalize_or(Vec3::X);
			m.v(at(u, v) / Vec3::new(1.0, long, 1.0), n, Vec2::new(u * 0.3, v * long) * 5.0, [1.0; 4]);
		}
	}
	let w = nv as u32 + 1;
	for i in 0..nu as u32 {
		for j in 0..nv as u32 {
			let a = i * w + j;
			m.idx.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
		}
	}
	m
}

pub fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	look: Res<Look>,
	van: Query<Entity, With<super::scene::VanBody>>
) {
	let Ok(van) = van.single() else { return };
	let linear = |c: [f32; 3]| Color::srgb(c[0], c[1], c[2]).to_linear();
	// (Bare only while you're nobody in particular: after that they're gloved.)
	let t = linear(crate::customize::Appearance::default().skin.tone);
	let tone = [t.red, t.green, t.blue];
	let (grain, weave) = (cabin::leather(), cabin::knit());
	let grain_n = images.add(grain.normal);
	let skin = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.52, reflectance: 0.38, ..default() });
	let glove = mats.add(StandardMaterial {
		base_color: Color::linear_rgb(0.016, 0.016, 0.018),
		normal_map_texture: Some(grain_n),
		perceptual_roughness: 0.42,
		reflectance: 0.5,
		..default()
	});
	let worn = if matches!(look.0.style(Slot::Jacket), 0 | 7) { Slot::Shirt } else { Slot::Jacket };
	let c = linear(look.0.piece(worn).primary);
	let coat = mats.add(StandardMaterial {
		base_color: Color::linear_rgb(c.red, c.green, c.blue),
		normal_map_texture: Some(images.add(weave.normal)),
		perceptual_roughness: 0.93,
		reflectance: 0.2,
		..default()
	});
	let fore = meshes.add(sleeve(0.0345, 0.050, FORE, true).kept(true));
	let upper = meshes.add(sleeve(0.050, 0.064, UPPER, false).kept(true));
	let elbow = meshes.add(Sphere::new(0.0515).mesh().uv(28, 18));
	commands.entity(van).with_children(|p| {
		for right in [false, true] {
			let bare = meshes.add(hand(right, false, tone).kept(false));
			let dressed = meshes.add(hand(right, true, tone).kept(true));
			p.spawn((Limb::Hand(right), Bare(bare.clone(), dressed), NotShadowCaster, super::Laid, Mesh3d(bare), MeshMaterial3d(skin.clone()), Transform::default(), Visibility::Hidden));
			for (l, m) in [(Limb::Fore(right), &fore), (Limb::Elbow(right), &elbow), (Limb::Upper(right), &upper)] {
				p.spawn((l, NotShadowCaster, super::Laid, Mesh3d(m.clone()), MeshMaterial3d(coat.clone()), Transform::default(), Visibility::Hidden));
			}
		}
	});
	commands.insert_resource(Skins { skin, glove, coat });
}

/// The hand's two shapes: as it is, and gloved.
#[derive(Component)]
pub struct Bare(Handle<Mesh>, Handle<Mesh>);

/// Where a hand has hold of the rim (an angle on the wheel itself), and the new hold it's
/// reaching for, if it is.
#[derive(Clone, Copy)]
pub struct Hold {
	on:   f32,
	from: f32,
	t:    f32
}

const HOME: [f32; 2] = [PI - 0.30, 0.30];
/// How far round a hand goes before it has to let go.
const REACH: f32 = 1.05;

/// Move the holds on: `turn` is how far round the wheel is. Where each hand is now, and how far
/// it's off the rim.
pub fn shuffle(
	holds: &mut [Hold; 2],
	turn: f32,
	dt: f32
) -> [(f32, f32); 2] {
	let busy = holds.iter().any(|h| h.t < 1.0);
	let off = [0, 1].map(|i| holds[i].on + turn - HOME[i]);
	if !busy {
		let i = if off[0].abs() > off[1].abs() { 0 } else { 1 };
		// (Back where they live, once it's nearly straight again.)
		let slack = if turn.abs() < 0.06 { 0.10 } else { REACH };
		if off[i].abs() > slack {
			let h = &mut holds[i];
			h.from = h.on + turn;
			h.t = 0.0;
			// Ahead of where it lives, so it's some way to go.
			let lead = if turn.abs() < 0.06 { 0.0 } else { -off[i].signum() * 0.45 };
			h.on = HOME[i] + lead - turn;
		}
	}
	[0, 1].map(|i| {
		let h = &mut holds[i];
		h.t = (h.t + dt / 0.26).min(1.0);
		let k = h.t * h.t * (3.0 - 2.0 * h.t);
		(h.from + (h.on + turn - h.from) * k, (h.t * PI).sin())
	})
}

/// Along +y from one place to another.
fn along(
	a: Vec3,
	b: Vec3
) -> Transform {
	let d = b - a;
	Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y))).with_scale(Vec3::new(1.0, d.length(), 1.0))
}

#[allow(clippy::type_complexity)]
pub fn hold(
	time: Res<Time>,
	j: Res<Journey>,
	skins: Option<Res<Skins>>,
	mut limbs: Query<(&Limb, &mut Transform, &mut Visibility, Option<&Bare>, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
	mut holds: Local<Option<[Hold; 2]>>,
	mut dressed: Local<bool>,
	look: Res<Look>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let Some(skins) = skins else { return };
	if look.is_changed() || skins.is_changed() {
		let worn = if matches!(look.0.style(Slot::Jacket), 0 | 7) { Slot::Shirt } else { Slot::Jacket };
		let c = look.0.piece(worn).primary;
		if let Some(mut m) = mats.get_mut(&skins.coat) {
			m.base_color = Color::srgb(c[0], c[1], c[2]);
		}
	}
	let show = j.aboard && j.seat == 0;
	let holds = holds.get_or_insert([0, 1].map(|i| Hold { on: HOME[i], from: HOME[i], t: 1.0 }));
	let turn = -j.van.steer * cabin::LOCK;
	let hands = shuffle(holds, turn, time.delta_secs().min(0.05));
	let glove = j.stage > Stage::Store;
	let face = autos::facing(autos::RAKE);
	let mut made = [[Transform::default(); 4]; 2];
	for (i, (a, lift)) in hands.into_iter().enumerate() {
		let right = i == 1;
		let side = if right { 1.0 } else { -1.0 };
		let out = Vec3::new(a.cos(), a.sin(), 0.0);
		let up = Vec3::new(-a.sin(), a.cos(), 0.0) * side;
		let q = face * Quat::from_mat3(&Mat3::from_cols(out * side, up, Vec3::Z));
		let at = autos::HUB + face * (out * (autos::RIM + 0.016 * lift) + Vec3::Z * 0.034 * lift);
		let h = Transform::from_translation(at).with_rotation(q);
		let wrist = h.transform_point(Vec3::new(WRIST.x * side, WRIST.y, WRIST.z));
		let shoulder = autos::SEATS[0] + autos::EYE + Vec3::new(side * 0.19, -0.245, 0.05);
		let (elbow, wrist) = two_bone(shoulder, wrist, UPPER, FORE, Vec3::new(side * 0.55, -1.0, 0.15));
		made[i] = [h, along(wrist + (wrist - elbow).normalize() * 0.012, elbow), Transform::from_translation(elbow), along(elbow, shoulder)];
	}
	let change = *dressed != glove;
	*dressed = glove;
	for (l, mut t, mut v, bare, mut m, mut mat) in &mut limbs {
		v.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
		let (r, k) = match *l {
			Limb::Hand(r) => (r, 0),
			Limb::Fore(r) => (r, 1),
			Limb::Elbow(r) => (r, 2),
			Limb::Upper(r) => (r, 3)
		};
		*t = made[r as usize][k];
		if let (Some(b), true) = (bare, change) {
			m.0 = if glove { b.1.clone() } else { b.0.clone() };
			mat.0 = if glove { skins.glove.clone() } else { skins.skin.clone() };
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_hands_go_round_with_the_wheel_and_never_cross() {
		let mut h = [0, 1].map(|i| Hold { on: HOME[i], from: HOME[i], t: 1.0 });
		let mut t = 0.0f32;
		while t < 14.0 {
			let turn = 4.4 * (t * 0.9).sin();
			let [l, r] = shuffle(&mut h, turn, 1.0 / 60.0);
			assert!((l.0 - HOME[0]).abs() < 2.2 && (r.0 - HOME[1]).abs() < 2.2, "{t}: {} {}", l.0, r.0);
			assert!(h.iter().filter(|h| h.t < 1.0).count() < 2, "both off the wheel");
			t += 1.0 / 60.0;
		}
	}

	#[test]
	fn held_still_it_goes_exactly_with_the_rim() {
		let mut h = [0, 1].map(|i| Hold { on: HOME[i], from: HOME[i], t: 1.0 });
		let [l, _] = shuffle(&mut h, 0.5, 0.016);
		assert!((l.0 - HOME[0] - 0.5).abs() < 1e-4);
	}
}
