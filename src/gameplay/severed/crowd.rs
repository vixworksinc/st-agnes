//! The twenty: sat at their desks, getting up, and the run down the stairs after you. The
//! foot of the stairs is as far as they go.

use super::*;

/// How many, and how they're set out: rows back from the door, and places across.
pub const ROWS: usize = 4;
pub const ACROSS: usize = 5;

#[derive(Component)]
pub struct Person {
	pub pos: Vec3,
	yaw:     f32,
	/// Out of the room: how far along the route, and which side of it he keeps to.
	along:   Option<f32>,
	side:    f32,
	speed:   f32,
	/// How long after the others he gets up.
	late:    f32,
	/// 1 sat down, 0 stood up.
	sat:     f32,
	row:     usize,
	across:  usize
}

/// A chair: where its sitter's feet are. They face the door, along +x.
pub fn seat(
	row: usize,
	across: usize
) -> Vec3 {
	Vec3::new(-38.2 - row as f32 * 3.3, TOP, (across as f32 - 2.0) * 3.0)
}

/// The way from the middle of the room out to the stairs and down them, as one line. It ends
/// on the landing of the floor below, and so do they.
pub struct Route {
	points:   Vec<Vec3>,
	lengths:  Vec<f32>,
	/// How far along it the room's door is.
	pub door: f32
}

impl Route {
	pub fn new() -> Self {
		let half = TOP - LEVEL * 0.5;
		let low = TOP - LEVEL;
		let points = vec![
			Vec3::new(-35.0, TOP, 0.0),
			// Through the door, along the corridor's three turns.
			Vec3::new(-31.8, TOP, 0.0),
			Vec3::new(-31.8, TOP, 6.7),
			Vec3::new(-25.8, TOP, 6.7),
			Vec3::new(-25.8, TOP, 0.0),
			Vec3::new(-15.3, TOP, 0.0),
			Vec3::new(-15.3, TOP, -1.8),
			// Down the stairs.
			Vec3::new(-13.75, TOP, -2.2),
			Vec3::new(-13.75, half, -6.5),
			Vec3::new(-13.75, half, -7.2),
			Vec3::new(-16.8, half, -7.2),
			Vec3::new(-16.8, half, -6.5),
			Vec3::new(-16.8, low, -2.2),
			Vec3::new(-16.0, low, -2.0),
		];
		let mut lengths = vec![0.0];
		for w in points.windows(2) {
			lengths.push(lengths[lengths.len() - 1] + w[0].distance(w[1]));
		}
		Route {
			door: 2.0,
			points,
			lengths
		}
	}

	pub fn length(&self) -> f32 {
		self.lengths[self.lengths.len() - 1]
	}

	/// The spot `s` metres along, and which way it's heading there.
	pub fn at(
		&self,
		s: f32
	) -> (Vec3, Vec3) {
		let s = s.clamp(0.0, self.length());
		let i = self.lengths[1..].iter().position(|l| s <= *l).unwrap_or(self.points.len() - 2);
		let (a, b) = (self.points[i], self.points[i + 1]);
		let k = (s - self.lengths[i]) / a.distance(b);
		(a.lerp(b, k), (b - a).normalize())
	}

	/// How far along the nearest spot to `p` is, and how far off it `p` is.
	pub fn nearest(
		&self,
		p: Vec3
	) -> (f32, f32) {
		// Off the stairs on the floor below: that's past the end of it, wherever it is.
		if past(p) {
			return (self.length(), self.at(self.length()).0.distance(p));
		}
		self.points
			.windows(2)
			.enumerate()
			.map(|(i, w)| {
				let d = w[1] - w[0];
				let k = ((p - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
				(self.lengths[i] + k * d.length(), (w[0] + d * k).distance(p))
			})
			.min_by(|a, b| a.1.total_cmp(&b.1))
			.unwrap_or((0.0, f32::MAX))
	}
}

/// Off the bottom of the stairs.
pub fn past(p: Vec3) -> bool {
	p.y < TOP - LEVEL + 0.4 && (p.z > -1.4 || p.x < -18.3)
}

impl Person {
	pub fn new(
		row: usize,
		across: usize,
		rng: &mut Rng
	) -> Self {
		Person {
			pos: seat(row, across),
			yaw: -std::f32::consts::FRAC_PI_2,
			along: None,
			side: rng.range(-0.75, 0.75),
			speed: rng.range(5.3, 6.5),
			late: rng.range(0.0, 0.45),
			sat: 1.0,
			row,
			across
		}
	}

	/// A step of the chase towards `you`. `ahead`: how far along the one in front of him is.
	pub fn chase(
		&mut self,
		you: Vec3,
		route: &Route,
		ahead: Option<f32>,
		desks: &[Aabb],
		dt: f32
	) {
		let old = self.pos;
		let step = self.speed * dt;
		let (target, _) = route.nearest(you);
		if self.along.is_none() {
			// In the room still: between the desks to the front, then the door. Or straight
			// at you, if you're in there with them.
			let front = -35.0;
			let aisle = seat(self.row, self.across).z + 1.5 - if self.across == ACROSS - 1 { 3.0 } else { 0.0 };
			let goal = if you.y > TOP - 1.0 && you.x < -33.2 {
				you
			} else if self.pos.x < front - 0.3 && (self.pos.z - aisle).abs() > 0.25 && self.pos.x < -35.6 {
				Vec3::new(self.pos.x - 0.3, TOP, aisle)
			} else if self.pos.x < front - 0.3 {
				Vec3::new(front, TOP, self.pos.z)
			} else {
				Vec3::new(-33.6, TOP, self.side * 0.5)
			};
			let d = (goal - self.pos) * Vec3::new(1.0, 0.0, 1.0);
			if d.length() > 0.6 || goal != you {
				self.pos += d.normalize_or_zero() * step.min(d.length());
			}
			for desk in desks {
				keep_out(&mut self.pos, desk);
			}
			if self.pos.x > -33.9 && self.pos.z.abs() < 0.7 {
				self.along = Some(route.nearest(self.pos).0);
			}
		}
		if let Some(s) = self.along.as_mut() {
			// Right behind each other, not inside each other.
			let room = ahead.map_or(f32::MAX, |a| (a - *s - 0.4).max(0.0));
			let want = (target - *s - 0.55).clamp(-step, step).min(room);
			*s += want;
			let (p, dir) = route.at(*s);
			let across = Vec3::new(-dir.z, 0.0, dir.x).normalize_or_zero();
			let to = p + across * self.side;
			let d = to - self.pos;
			// (A little over his speed: he cuts the corners.)
			self.pos += d.normalize_or_zero() * d.length().min(step * 1.35);
		}
		let moved = self.pos - old;
		let face = if moved.length() > step * 0.2 { moved } else { you - self.pos };
		self.turn(face, dt, 9.0);
	}

	fn turn(
		&mut self,
		to: Vec3,
		dt: f32,
		rate: f32
	) {
		if Vec2::new(to.x, to.z).length() < 0.001 {
			return;
		}
		let want = (-to.x).atan2(-to.z);
		let d = (want - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
		self.yaw += d * (1.0 - (-dt * rate).exp());
	}
}

/// Out of a box by its nearest side.
fn keep_out(
	p: &mut Vec3,
	b: &Aabb
) {
	const R: f32 = 0.28;
	let (x0, x1, z0, z1) = (b.min.x - R, b.max.x + R, b.min.z - R, b.max.z + R);
	if p.x <= x0 || p.x >= x1 || p.z <= z0 || p.z >= z1 {
		return;
	}
	let outs = [(p.x - x0, 0), (x1 - p.x, 1), (p.z - z0, 2), (z1 - p.z, 3)];
	match outs.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|o| o.1) {
		Some(0) => p.x = x0,
		Some(1) => p.x = x1,
		Some(2) => p.z = z0,
		_ => p.z = z1
	}
}

/// Who each stage is about: everyone alive on that floor, the stairs, or the one below.
fn about(
	player: &Player,
	story: &Story,
	net: &crate::net::Net
) -> Vec<Vec3> {
	let low = TOP - LEVEL - 1.0;
	std::iter::once(player.pos)
		.filter(|_| story.outcome == Outcome::Playing)
		.chain(
			net.remotes
				.iter()
				.filter(|r| !r.st.caught && !r.st.escaped && !r.st.ghost)
				.map(|r| r.st.pos)
		)
		.filter(|p| p.y > low && crate::story::inside_building(*p))
		.collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn crowd(
	mut commands: Commands,
	time: Res<Time>,
	mut floor: ResMut<Floor>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	net: Res<crate::net::Net>,
	controls: Res<crate::Controls>,
	mut people: Query<(Entity, &mut Person, &mut Visibility)>,
	mut route: Local<Option<Route>>,
	mut shoved: Local<f32>
) {
	let dt = time.delta_secs().min(0.05);
	// (The pause menu stops it, as it stops the guards; not in co-op.)
	if !controls.locked && !net.active() {
		return;
	}
	let route = route.get_or_insert_with(Route::new);
	floor.t += dt;
	*shoved -= dt;
	let t = floor.t;
	let near = about(&player, &story, &net);
	let towards = |p: Vec3| near.iter().copied().min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
	let show = matches!(floor.stage, Stage::Seen | Stage::Chase | Stage::Stopped);
	for (_, _, mut v) in &mut people {
		let want = if show { Visibility::Inherited } else { Visibility::Hidden };
		if *v != want {
			*v = want;
		}
	}
	match floor.stage {
		Stage::Dark | Stage::Gone => {}
		Stage::Seen => {
			for (_, mut p, _) in &mut people {
				let up = ((t - STARE - p.late) / (RISE - 0.45)).clamp(0.0, 1.0);
				p.sat = 1.0 - up * up * (3.0 - 2.0 * up);
			}
			if near.is_empty() && t > 1.0 {
				// Everybody's gone already (someone joining late, say).
				floor.go(Stage::Gone);
			} else if t > STARE + RISE + 0.35 {
				floor.go(Stage::Chase);
			}
		}
		Stage::Chase => {
			let mut line: Vec<f32> = people.iter().filter_map(|(_, p, _)| p.along).collect();
			line.sort_by(f32::total_cmp);
			let mut low = false;
			let mut caught = None;
			for (_, mut p, _) in &mut people {
				let Some(you) = towards(p.pos) else { continue };
				// The one three places on: they run three abreast.
				let ahead = p.along.and_then(|s| line.iter().filter(|o| **o > s).nth(2).copied());
				p.chase(you, route, ahead, &floor.desks, dt);
				low |= p.pos.y < TOP - LEVEL + 0.5;
				if p.pos.distance(player.pos) < 1.15 {
					caught = Some(p.pos);
				}
			}
			if let (Some(from), true, Outcome::Playing) = (caught, *shoved <= 0.0, &story.outcome) {
				// Hands in your back: on towards the stairs, hard.
				*shoved = 1.1;
				let (s, _) = route.nearest(player.pos);
				let on = if player.pos.x < -33.4 && player.pos.y > TOP - 1.0 {
					Vec3::new(-33.0, TOP, 0.0) - player.pos
				} else {
					route.at(s + 1.5).0 - player.pos
				};
				let away = (on.normalize_or_zero() + (player.pos - from).normalize_or_zero() * 0.3) * Vec3::new(1.0, 0.0, 1.0);
				player.vel += away.normalize_or_zero() * 7.0;
				player.land_impact = 1.0;
				story.fade = story.fade.max(0.25);
			}
			if low {
				// (Sooner, when there's nobody left on the stairs to go after.)
				floor.below += if near.iter().all(|p| past(*p)) { dt * 2.5 } else { dt };
			}
			if floor.below > BELOW || t > LONGEST || near.is_empty() {
				floor.go(Stage::Stopped);
			}
		}
		Stage::Stopped => {
			for (_, mut p, _) in &mut people {
				if let Some(you) = towards(p.pos) {
					let d = you - p.pos;
					p.turn(d, dt, 14.0);
				}
			}
			if t > STAND {
				floor.go(Stage::Gone);
				for (e, ..) in &people {
					commands.entity(e).despawn();
				}
			}
		}
	}
}

/// Their bodies: sat down, stood up, or running.
pub(super) fn pose(
	time: Res<Time>,
	floor: Res<Floor>,
	player: Res<Player>,
	children: Query<&Children>,
	mut people: Query<(Entity, &Person, &mut Transform, &mut Gait), Without<Joint>>,
	mut joints: Query<(&Joint, &mut Transform), Without<Person>>
) {
	if !matches!(floor.stage, Stage::Seen | Stage::Chase | Stage::Stopped) {
		return;
	}
	let dt = time.delta_secs().min(0.05);
	for (e, p, mut at, mut g) in &mut people {
		at.translation = p.pos;
		at.rotation = Quat::from_rotation_y(p.yaw);
		g.step(p.pos, dt, Mood::Normal);
		// Their heads are always on you.
		let d = player.pos - p.pos;
		let look = ((-d.x).atan2(-d.z) - p.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
			- std::f32::consts::PI;
		let mut pose = g.pose(look.clamp(-1.0, 1.0));
		// All together, partway through the stare, every head tips over to one side.
		let tip = if floor.stage == Stage::Seen { ((floor.t - 2.0) / 0.35).clamp(0.0, 1.0) } else { 0.0 };
		sit(&mut pose, p.sat, tip);
		for part in children.iter_descendants(e) {
			if let Ok((j, mut t)) = joints.get_mut(part) {
				gait::apply(&pose, j, &mut t);
			}
		}
	}
}

/// Down onto a chair by `k`: thighs along, shins down, hands in the lap, dead straight.
fn sit(
	p: &mut gait::Pose,
	k: f32,
	tip: f32
) {
	use std::f32::consts::FRAC_PI_2;
	if k <= 0.0 {
		return;
	}
	// (Standing up, the weight goes forward first.)
	let lean = (k * (1.0 - k)) * 1.6;
	p.pelvis_at = p.pelvis_at.lerp(Vec3::new(0.0, gait::ANKLE + gait::SHIN - gait::HIP, 0.0), k);
	p.pelvis = p.pelvis.slerp(Quat::IDENTITY, k);
	p.spine = p.spine.slerp(Quat::IDENTITY, k) * Quat::from_rotation_x(-lean);
	let yaw = p.head.to_euler(EulerRot::YXZ).0;
	p.neck = p.neck.slerp(Quat::IDENTITY, k);
	p.head = p
		.head
		.slerp(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(0.42 * tip), k);
	for i in 0..2 {
		let out = if i == 0 { -0.06 } else { 0.06 };
		p.hip[i] = p.hip[i].slerp(Quat::from_rotation_z(out) * Quat::from_rotation_x(FRAC_PI_2), k);
		p.knee[i] = p.knee[i].slerp(Quat::from_rotation_x(-FRAC_PI_2), k);
		p.ankle[i] = p.ankle[i].slerp(Quat::IDENTITY, k);
		p.shoulder[i] = p.shoulder[i].slerp(Quat::from_rotation_x(0.35), k);
		p.elbow[i] = p.elbow[i].slerp(Quat::from_rotation_x(0.75), k);
	}
}
