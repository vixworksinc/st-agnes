//! Everyone else: a few cars here and there, who keep to their lane and the limit, leave room,
//! slow for bends, and stop for you if you're in the way.

use bevy::{light::NotShadowCaster, prelude::*};

use super::{
	autos::Garage,
	drive::Block,
	land::{Country, LIFT},
	roads::{self, net, Lane},
	Journey, Laid
};
use crate::textures::Rng;

/// How far off they come and go.
const FAR: f32 = 440.0;
const MOST: usize = 12;
/// The lorry's, after the garage's cars.
const LORRY: usize = 99;

pub struct Car {
	/// Which one it is, for telling the others in the van.
	pub id:   u16,
	pub lane: usize,
	pub s:    f32,
	pub v:    f32,
	pub kit:  usize,
	pub paint: usize,
	/// Some are a little slower than others; nobody's faster than the limit.
	calm:     f32,
	pub brake: bool,
	pub rolled: f32,
	e:        Option<Entity>
}

#[derive(Resource)]
pub struct Traffic {
	pub cars: Vec<Car>,
	last:     u16,
	rng:      Rng,
	/// How much road there'll be before the next one, per lane, at either end.
	next:     Vec<[f32; 2]>,
	/// Somebody's had to stand on it because of you.
	pub horn: bool,
	honked:   f32
}

impl Default for Traffic {
	fn default() -> Self {
		Traffic { cars: Vec::new(), last: 0, rng: Rng::new(6411), next: vec![[0.0; 2]; net().lanes.len()], horn: false, honked: 9.0 }
	}
}

impl Traffic {
	/// Riding along: they're wherever the host has them.
	pub fn told(
		&mut self,
		commands: &mut Commands,
		them: &[(u16, u8, u8, u8, bool, f32, f32)]
	) {
		self.cars.retain(|c| {
			let keep = them.iter().any(|t| t.0 == c.id);
			if let (false, Some(e)) = (keep, c.e) {
				commands.entity(e).despawn();
			}
			keep
		});
		for (id, lane, kit, paint, brake, s, v) in them.iter().copied() {
			if lane as usize >= net().lanes.len() || !(kit < 4 || kit as usize == LORRY) {
				continue;
			}
			if let Some(c) = self.cars.iter_mut().find(|c| c.id == id) {
				c.s += (s - c.s) * if (s - c.s).abs() > 10.0 { 1.0 } else { 0.2 };
				(c.v, c.brake) = (v, brake);
			} else {
				self.cars.push(Car { id, lane: lane as usize, s, v, kit: kit as usize, paint: paint as usize, calm: 1.0, brake, rolled: 0.0, e: None });
			}
		}
	}
}

/// What each is, against the middle of its wheelbase: ahead, behind, half its width.
fn size(
	kit: usize,
	g: &Garage
) -> (f32, f32, f32) {
	if kit == LORRY {
		(g.tractor.reach.0, hitch(g) + 13.6, 1.3)
	} else {
		let k = &g.cars[kit];
		(k.reach.0, k.reach.1, k.half)
	}
}

/// From the tractor's middle back to where the trailer hangs on it.
fn hitch(g: &Garage) -> f32 {
	g.tractor.axles[2] - 0.6
}

/// How hard to go or stop, for how fast it's going, how fast it wants to, and what's ahead
/// (how far off, and how fast).
pub fn pace(
	v: f32,
	want: f32,
	ahead: Option<(f32, f32)>
) -> f32 {
	const GO: f32 = 1.5;
	const STOP: f32 = 2.4;
	let free = 1.0 - (v / want.max(0.5)).powi(4);
	let near = ahead.map_or(0.0, |(gap, u)| {
		let room = 4.0 + (v * 1.8 + v * (v - u) / (2.0 * (GO * STOP).sqrt())).max(0.0);
		(room / gap.max(0.3)).powi(2)
	});
	(GO * (free - near)).clamp(-7.5, GO)
}

/// As fast as the bends in the next stretch allow, and never over the limit.
fn allowed(
	l: &Lane,
	s: f32,
	calm: f32
) -> f32 {
	let mut want = l.speed * calm;
	let mut d = 0.0;
	while d < 90.0 {
		let (a, b) = (roads::at(&l.pts, s + d), roads::at(&l.pts, s + d + 9.0));
		let bend = a.t.angle_to(b.t).abs() / 9.0;
		let v = (2.1 / bend.max(1e-4)).sqrt();
		want = want.min((v * v + 2.0 * 1.6 * d).sqrt());
		d += 15.0;
	}
	want
}

/// Is the van in this lane ahead of there (or just about to be)? How far, how fast.
fn in_the_way(
	l: &Lane,
	s: f32,
	v: f32,
	nose: f32,
	van: &super::drive::Van
) -> Option<(f32, f32)> {
	let f = super::drive::ahead(van.yaw);
	let vel = van.vel();
	if van.at.distance(roads::at(&l.pts, s).flat()) > 30.0 + v * 6.0 {
		return None;
	}
	let mut best: Option<(f32, f32)> = None;
	let mut d = 0.0;
	while d < 20.0 + v * 5.0 && s + d < l.pts[l.pts.len() - 1].s {
		let q = roads::at(&l.pts, s + d);
		for (along, soon) in [(2.4f32, 0.0f32), (0.0, 0.0), (-2.4, 0.0), (2.4, 0.7), (2.4, 1.3)] {
			let p = van.at + f * along + vel * soon;
			let o = p - q.flat();
			if o.dot(q.t).abs() < 2.1 && o.dot(q.right()).abs() < 1.95 {
				let gap = d - nose - 0.6;
				if best.is_none_or(|b| gap < b.0) && d > 0.0 {
					best = Some((gap, vel.dot(q.t)));
				}
			}
		}
		if best.is_some() {
			break;
		}
		d += 3.0;
	}
	best
}

#[derive(Component)]
pub struct Axle(f32);
#[derive(Component)]
pub struct Stop;
#[derive(Component)]
pub struct Trailer;
/// The lights of whoever's nearest.
#[derive(Component)]
pub struct Beams(usize);

#[derive(Resource)]
pub struct Lit {
	bulb: Handle<Mesh>,
	on:   Handle<StandardMaterial>,
	tail: Handle<StandardMaterial>
}

pub fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	commands.insert_resource(Traffic::default());
	commands.insert_resource(Lit {
		bulb: meshes.add(Sphere::new(0.075).mesh().uv(12, 8)),
		on:   mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(30.0, 26.0, 19.0), ..default() }),
		tail: mats.add(StandardMaterial { base_color: Color::srgb(0.45, 0.0, 0.0), emissive: LinearRgba::rgb(2.6, 0.05, 0.03), ..default() })
	});
	for i in 0..3 {
		commands.spawn((
			Beams(i),
			Country,
			SpotLight { color: Color::srgb(1.0, 0.90, 0.74), intensity: 0.0, range: 70.0, inner_angle: 0.1, outer_angle: 0.46, shadow_maps_enabled: false, ..default() },
			Transform::from_xyz(0.0, -500.0, 0.0)
		));
	}
}

/// Move everyone on, and tell the van what's round it.
pub fn drive(
	mut commands: Commands,
	time: Res<Time>,
	title: Res<crate::title::Title>,
	garage: Option<Res<Garage>>,
	mut j: ResMut<Journey>,
	tr: Option<ResMut<Traffic>>
) {
	let (Some(garage), Some(mut tr)) = (garage, tr) else { return };
	let dt = time.delta_secs().min(0.05);
	let tr = &mut *tr;
	let j = &mut *j;
	j.blocks.clear();
	j.lead = None;
	if title.on || !super::away() {
		for c in tr.cars.drain(..) {
			if let Some(e) = c.e {
				commands.entity(e).despawn();
			}
		}
		return;
	}
	// (Somebody else's to say, if somebody else is driving.)
	if crate::net::is_client() {
		return;
	}
	if j.here == roads::Site::Mall {
		j.blocks.extend(super::store::parked().filter(|b| b.at.distance(j.van.at) < 60.0));
	}
	let n = net();
	let me = j.van.at;
	// Who's gone, and who was too near where you're being put back.
	let black = j.crash.is_some_and(|(t, _)| t > 2.2);
	tr.cars.retain(|c| {
		let l = &n.lanes[c.lane];
		let far = roads::at(&l.pts, c.s).flat().distance(me);
		let keep = far < FAR + 40.0 && c.s < l.pts[l.pts.len() - 1].s - 2.0 && !(black && far < 75.0);
		if !keep {
			if let Some(e) = c.e {
				commands.entity(e).despawn();
			}
		}
		keep
	});
	// Who's coming.
	let first = tr.cars.is_empty();
	for (i, l) in n.lanes.iter().enumerate() {
		let near = |q: &roads::Pt| q.flat().distance(me) < FAR;
		let Some(lo) = l.pts.iter().step_by(5).find(|q| near(q)).map(|q| q.s) else { continue };
		let hi = l.pts.iter().rev().step_by(5).find(|q| near(q)).map_or(lo, |q| q.s);
		let gap = l.gap * 3.4;
		let last = &mut tr.last;
		let mut add = |s: f32, rng: &mut Rng, cars: &mut Vec<Car>| {
			*last = last.wrapping_add(1);
			let kit = if l.heavy && rng.chance(0.22) { LORRY } else { [0, 0, 0, 1, 1, 2, 3][rng.below(7)] };
			let calm = if kit == LORRY { 0.88 } else { rng.range(0.90, 1.0) };
			cars.push(Car { id: *last, lane: i, s, v: allowed(l, s, calm), kit, paint: rng.below(60), calm, brake: false, rolled: 0.0, e: None });
		};
		if first {
			let mut s = lo + tr.rng.range(0.0, gap);
			while s < hi {
				if roads::at(&l.pts, s).flat().distance(me) > 110.0 {
					add(s, &mut tr.rng, &mut tr.cars);
				}
				s += gap * tr.rng.range(0.6, 1.7);
			}
			tr.next[i] = [tr.rng.range(0.5, 1.6) * gap, tr.rng.range(0.5, 1.6) * gap];
			continue;
		}
		let mine = tr.cars.iter().filter(|c| c.lane == i);
		let (min, max) = mine.fold((hi + 250.0, lo - 250.0), |(a, b), c| (a.min(c.s), b.max(c.s)));
		for (end, s, room) in [(0, lo + 3.0, min - lo), (1, hi - 3.0, hi - max)] {
			if room > tr.next[i][end] && tr.cars.len() < MOST && roads::at(&l.pts, s).flat().distance(me) > 260.0 {
				tr.next[i][end] = gap * tr.rng.range(0.6, 1.7);
				add(s, &mut tr.rng, &mut tr.cars);
			}
		}
	}
	// On they go.
	let ahead: Vec<Option<(f32, f32)>> = tr
		.cars
		.iter()
		.map(|c| {
			let nose = size(c.kit, &garage).0;
			let car = tr
				.cars
				.iter()
				.filter(|o| o.lane == c.lane && o.s > c.s + 0.01)
				.map(|o| (o.s - size(o.kit, &garage).1 - c.s - nose, o.v))
				.min_by(|a, b| a.0.total_cmp(&b.0));
			let van = in_the_way(&n.lanes[c.lane], c.s, c.v, nose, &j.van);
			match (car, van) {
				(Some(a), Some(b)) => Some(if a.0 < b.0 { a } else { b }),
				(a, b) => a.or(b)
			}
		})
		.collect();
	tr.honked += dt;
	let leg = j.leg();
	for (c, front) in tr.cars.iter_mut().zip(ahead) {
		let l = &n.lanes[c.lane];
		let a = pace(c.v, allowed(l, c.s, c.calm), front);
		c.v = (c.v + a * dt).max(0.0);
		c.s += c.v * dt;
		c.rolled += c.v * dt;
		c.brake = a < -0.7 || c.v < 0.2;
		if a < -5.0 && tr.honked > 4.0 && front.is_some_and(|f| f.0 < 25.0) {
			tr.honked = 0.0;
			tr.horn = true;
		}
		let q = roads::at(&l.pts, c.s);
		let (f, b, half) = size(c.kit, &garage);
		if q.flat().distance(me) < 60.0 {
			j.blocks.push(Block { at: q.flat(), yaw: super::drive::yaw_of(q.t), half, long: (f, b), vel: q.t * c.v });
		}
		// (For whoever's driving who knows the way.)
		if let (true, Some(leg)) = (j.pilot && q.flat().distance(me) < 130.0, leg) {
			let (s, off) = leg.nearest(q.flat(), None);
			let gap = s - j.s - b - 2.4;
			let fwd = roads::at(&leg.pts, s).t.dot(q.t);
			if off < 2.0 && gap > -2.0 && j.lead.is_none_or(|l| gap < l.0) {
				j.lead = Some((gap, c.v * fwd));
			}
		}
	}
}

/// Put them where they are.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn show(
	mut commands: Commands,
	j: Res<Journey>,
	garage: Option<Res<Garage>>,
	lit: Option<Res<Lit>>,
	tr: Option<ResMut<Traffic>>,
	mut cars: Query<(&mut Transform, &Children), With<Body>>,
	mut axles: Query<(&Axle, &mut Transform), Without<Body>>,
	mut stops: Query<&mut Visibility, With<Stop>>,
	mut trailers: Query<&mut Transform, (With<Trailer>, Without<Body>, Without<Axle>)>,
	mut beams: Query<(&Beams, &mut SpotLight, &mut Transform), (Without<Body>, Without<Axle>, Without<Trailer>)>
) {
	let (Some(g), Some(lit), Some(mut tr)) = (garage, lit, tr) else { return };
	let n = net();
	let mut near: Vec<(f32, Transform)> = Vec::new();
	for c in &mut tr.cars {
		let l = &n.lanes[c.lane];
		let q = roads::at(&l.pts, c.s);
		let place = |s: f32, long: f32| {
			let (a, b) = (roads::at(&l.pts, s + long).p, roads::at(&l.pts, s - long).p);
			let mid = (a + b) * 0.5;
			Transform::from_translation(j.local(Vec2::new(mid.x, mid.z), mid.y + LIFT)).looking_to((a - b).normalize_or(Vec3::NEG_Z), Vec3::Y)
		};
		let at = place(c.s, 1.4);
		let kit = if c.kit == LORRY { &g.tractor } else { &g.cars[c.kit] };
		near.push((q.flat().distance(j.van.at), at * Transform::from_xyz(0.0, kit.lamps.y, -kit.lamps.z - 0.25)));
		let haul = || {
			// The trailer follows on behind, its own way round the bend.
			let front = c.s - hitch(&g) + 0.9;
			let (a, b) = (roads::at(&l.pts, front).p, roads::at(&l.pts, front - 11.8).p);
			Transform::from_translation(j.local(Vec2::new(a.x, a.z), a.y + LIFT)).looking_to((a - b).normalize_or(Vec3::NEG_Z), Vec3::Y)
		};
		let Some(e) = c.e else {
			let mesh = |m: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| (Laid, Mesh3d(m.clone()), MeshMaterial3d(mat.clone()), t);
			let e = commands
				.spawn((Body, Country, at, Visibility::Inherited))
				.with_children(|p| {
					p.spawn(mesh(&kit.body, &kit.paints[c.paint % kit.paints.len()], default()));
					p.spawn(mesh(&kit.under, &g.plain, default()));
					for z in &kit.axles {
						p.spawn((Axle(kit.r), mesh(&kit.axle, &g.plain, Transform::from_xyz(0.0, kit.r, *z))));
					}
					p.spawn((NotShadowCaster, mesh(&kit.brakes, &lit.tail, default())));
					p.spawn((Stop, NotShadowCaster, mesh(&kit.brakes, &g.stop, Transform::from_xyz(0.0, 0.0, 0.006)), Visibility::Hidden));
					for s in [-1.0f32, 1.0] {
						p.spawn((NotShadowCaster, mesh(&lit.bulb, &lit.on, Transform::from_xyz(s * kit.lamps.x, kit.lamps.y, -kit.lamps.z).with_scale(Vec3::new(1.0, 0.8, 0.3)))));
					}
					if c.kit == LORRY {
						p.spawn((Trailer, mesh(&g.trailer, &g.plain, Transform::from_matrix((at.to_matrix().inverse()) * haul().to_matrix()))));
					}
				})
				.id();
			c.e = Some(e);
			continue;
		};
		let Ok((mut t, kids)) = cars.get_mut(e) else { continue };
		*t = at;
		for k in kids {
			if let Ok((a, mut t)) = axles.get_mut(*k) {
				t.rotation = Quat::from_rotation_x(-(c.rolled / a.0) % std::f32::consts::TAU);
			} else if let Ok(mut v) = stops.get_mut(*k) {
				v.set_if_neq(if c.brake { Visibility::Inherited } else { Visibility::Hidden });
			} else if let Ok(mut t) = trailers.get_mut(*k) {
				*t = Transform::from_matrix(at.to_matrix().inverse() * haul().to_matrix());
			}
		}
	}
	near.sort_by(|a, b| a.0.total_cmp(&b.0));
	for (Beams(i), mut s, mut t) in &mut beams {
		match near.get(*i) {
			Some((d, at)) => {
				*t = *at;
				t.rotate_local_x(-0.05);
				s.intensity = 7.0e6 * (1.0 - j.day()) * ((170.0 - d) / 50.0).clamp(0.0, 1.0);
			}
			None => s.intensity = 0.0
		}
	}
}

#[derive(Component)]
pub struct Body;

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn nobody_runs_into_the_one_in_front() {
		// The one ahead stands on its brakes at motorway speed.
		let (mut gap, mut v, mut u) = (60.0f32, 28.0f32, 28.0f32);
		for _ in 0..3000 {
			let a = pace(v, 28.0, Some((gap, u)));
			u = (u - 6.0 / 60.0).max(0.0);
			v = (v + a / 60.0).max(0.0);
			gap += (u - v) / 60.0;
			assert!(gap > 0.5, "{gap}");
		}
		assert!(v < 0.2, "stopped: {v}");
	}

	#[test]
	fn nobody_goes_over_the_limit() {
		let mut v = 0.0f32;
		for _ in 0..6000 {
			v += pace(v, 26.0, None) / 60.0;
			assert!(v <= 26.05);
		}
		assert!(v > 25.0);
		for l in &net().lanes {
			assert!(l.speed <= 29.1);
		}
	}
}
