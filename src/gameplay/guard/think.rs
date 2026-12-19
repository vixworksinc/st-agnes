//! The guard's decisions: battery, hearing, memory, and where to go next.

use super::*;

/// When each floor last had somebody on it.
#[derive(Default)]
pub(super) struct Visits(std::collections::HashMap<i32, f32>);

/// A floor nobody's been on for this long counts as new again.
const FORGOTTEN: f32 = 45.0;

impl Visits {
	/// The floors somebody has just come to.
	fn arrivals(
		&mut self,
		people: &[Vec3],
		now: f32
	) -> Vec<i32> {
		let mut new = Vec::new();
		for p in people {
			let floor = storey(p.y);
			// (Out in the grounds isn't the ground floor.)
			if floor == 0 && !crate::story::inside_building(*p) {
				continue;
			}
			if self.0.insert(floor, now).is_none_or(|t| now - t > FORGOTTEN) {
				new.push(floor);
			}
		}
		new
	}
}

/// Decide where to go next.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
	time: Res<Time>,
	nav: Option<Res<NavGraph>>,
	targets: Res<crate::net::Targets>,
	me: Res<Player>,
	story: Res<Story>,
	net: Res<crate::net::Net>,
	cols: Res<Colliders>,
	archives: Res<crate::archives::Archives>,
	mut noise: MessageReader<Noise>,
	mut visits: Local<Visits>,
	mut guards: Query<&mut Guard>
) {
	let Some(nav) = nav else { return };
	if guards.is_empty() {
		*visits = default();
		return;
	}
	let dt = time.delta_secs().min(0.05);
	let people: Vec<Vec3> = std::iter::once(me.pos)
		.filter(|_| story.outcome == Outcome::Playing)
		.chain(net.remotes.iter().filter(|r| !r.st.caught && !r.st.escaped).map(|r| r.st.pos))
		.collect();
	let arrivals = visits.arrivals(&people, time.elapsed_secs());
	// Each noise brings one of them, not the lot: the nearest who hears it and isn't busy.
	let mut heard: [Vec<Noise>; COUNT] = default();
	for n in noise.read() {
		// (A struggle's thumps: whoever it is has you already.)
		if (31.0..=31.5).contains(&n.1) {
			continue;
		}
		let drawer = n.1 == crate::archives::DRAWER_NOISE;
		let who = guards
			.iter()
			.filter(|g| !g.gone && !g.ambush && !g.held && g.stun <= 0.0 && !busy(g))
			.filter(|g| drawer || hears(g.pos, n.0, n.1))
			.min_by(|a, b| away(a, n.0).total_cmp(&away(b, n.0)));
		if let Some(g) = who {
			heard[g.id as usize].push(*n);
		}
	}
	for mut g in &mut guards {
		if g.ambush || g.gone {
			continue;
		}
		g.hunt = (g.hunt - dt).max(0.0);
		let busy = busy(&g);
		let player = &targets.0[g.id as usize];
		tick_battery(&mut g, &nav, dt, busy);
		let noises = &heard[g.id as usize];
		if let Some(n) = noises.iter().find(|n| n.1 == crate::archives::DRAWER_NOISE) {
			// In front of it, where you are.
			let by = archives
				.cabinets
				.iter()
				.min_by(|a, b| a.file_pos.distance(n.0).total_cmp(&b.file_pos.distance(n.0)))
				.map_or(n.0, |c| c.file_pos + c.front * 0.9);
			cabinet_opened(&mut g, &nav, by, &cols);
		} else if let Some((p, spread)) = listen(&mut g, player, noises, dt) {
			// (Not off a cabinet he's on his way to, for some lesser sound.)
			if !g.called {
				react_to_sound(&mut g, &nav, p, spread, busy);
			}
		}
		g.calm = (g.calm - dt).max(0.0);
		for left in &mut g.keep_off {
			*left = (*left - dt).max(0.0);
		}
		fade_memories(&mut g, dt);
		check_recheck(&mut g, &nav, dt);
		for floor in &arrivals {
			clear_off(&mut g, &nav, *floor, &people, &cols);
		}
		advance_mode(&mut g, &nav, player, dt);
		if g.mode != Mode::Investigate {
			g.called = false;
			g.errand = None;
		}
	}
}

/// Has his hands full with somebody.
fn busy(g: &Guard) -> bool {
	g.pinning || g.killing.is_some() || matches!(g.mode, Mode::Chase | Mode::Tackle(_))
}

/// How far off something is for him, floors counting for the stairs.
fn away(
	g: &Guard,
	p: Vec3
) -> f32 {
	g.pos.distance(p) + (storey(g.pos.y) - storey(p.y)).abs() as f32 * 20.0
}

/// Torch battery. Mid-chase he doesn't stop to change it.
fn tick_battery(
	g: &mut Guard,
	nav: &NavGraph,
	dt: f32,
	busy: bool
) {
	// (Nor while he's leaving a floor alone: the spares may be on it.)
	if g.light_on && g.keep_off.iter().all(|t| *t <= 0.0) {
		g.battery -= dt;
		if g.battery <= 0.0 && !busy {
			g.light_on = false;
			// The one who goes all over, and whoever's on that floor, fetch theirs from the
			// office. Anyone else has spares on him.
			if g.post.is_none_or(|h| h == storey(nav.nodes[nav.office].y)) {
				g.mode = Mode::ToOffice;
				let at = g.at;
				g.path = nav.path(at, nav.office);
			} else {
				g.mode = Mode::Changing(6.0);
				g.path.clear();
			}
		}
	}
	if g.battery < -20.0 && g.light_on {
		g.light_on = false;
	}
}

/// Whether a noise reaches him: plain distance, nothing clever. Ordinary noises only on
/// his own floor and fairly close; real bangs (firecrackers, fights, alarms) carry.
pub fn hears(
	from: Vec3,
	p: Vec3,
	radius: f32
) -> bool {
	let flat = Vec2::new(p.x - from.x, p.z - from.z).length();
	let dy = (p.y - from.y).abs();
	if radius >= 30.0 {
		flat + dy * 1.6 < radius
	} else {
		dy < 2.5 && flat < radius * 0.6
	}
}

/// Noises and footsteps: where he heard something, and how far off his guess is.
fn listen(
	g: &mut Guard,
	player: &crate::net::Target,
	noises: &[Noise],
	dt: f32
) -> Option<(Vec3, f32)> {
	let mut heard_at: Option<(Vec3, f32)> = None;
	for Noise(p, radius) in noises {
		if hears(g.pos, *p, *radius) {
			let spread = if *radius >= 30.0 { 0.8 } else { g.rng.range(2.5, 5.5) };
			heard_at = Some((*p, spread));
		}
	}
	// Footsteps: running close behind him, or walking (not creeping) right at his back.
	let close = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z).length();
	let ears = if player.sprinting && player.speed > 3.0 {
		5.0
	} else if player.speed > 1.0 && !player.crouching {
		2.0
	} else {
		0.0
	};
	if close < ears
		&& (player.pos.y - g.pos.y).abs() < 1.5
		&& player.hide.is_none()
		&& !player.ghost
		&& g.rng.chance(dt * 2.0)
	{
		heard_at = Some((player.pos, 1.5));
	}
	heard_at
}

/// A filing cabinet's drawer: wherever he is, he knows where it was, and comes at once
/// (batteries or not). Only someone he's already got or is after keeps him.
fn cabinet_opened(
	g: &mut Guard,
	nav: &NavGraph,
	p: Vec3,
	cols: &Colliders
) {
	if busy(g) {
		return;
	}
	g.remember(p);
	go_right_to(g, nav, p, cols);
	g.mode = Mode::Investigate;
	g.called = true;
	g.light_on = true;
	g.battery = g.battery.max(BATTERY.0 * 0.5);
	g.calm = 0.0;
	g.keep_off = default();
	g.recheck = None;
	g.last_seen = None;
	g.hunt = g.hunt.max(30.0);
	let end = g.path.back().map_or(g.pos, |n| nav.nodes[*n]);
	info!(
		"guard {}: heard a cabinet at {p:.1}, {:.0} m away: coming by {end:.1} ({:.1} m from it)",
		g.id,
		g.pos.distance(p),
		end.distance(p)
	);
}

fn react_to_sound(
	g: &mut Guard,
	nav: &NavGraph,
	p: Vec3,
	spread: f32,
	busy: bool
) {
	g.remember(p);
	if !busy && !matches!(g.mode, Mode::ToOffice | Mode::Changing(_) | Mode::Watching) {
		let a = g.rng.range(0.0, std::f32::consts::TAU);
		let guess = p + Vec3::new(a.cos(), 0.0, a.sin()) * spread;
		go_near(g, nav, guess);
		g.mode = Mode::Investigate;
		g.calm = 0.0;
		g.hunt = g.hunt.max(30.0);
	}
}

/// Memories fade over about four minutes.
fn fade_memories(
	g: &mut Guard,
	dt: f32
) {
	for m in g.memory.iter_mut() {
		m.1 -= dt / 90.0;
	}
	g.memory.retain(|m| m.1 > 0.0);
}

// Coming back to where he gave up on you, when you'd think he'd gone.
fn check_recheck(
	g: &mut Guard,
	nav: &NavGraph,
	dt: f32
) {
	if let Some((t, p)) = g.recheck {
		let t = t - dt;
		g.recheck = Some((t, p));
		if t <= 0.0 && g.mode == Mode::Patrol && !g.ambush {
			g.recheck = None;
			go_near(g, nav, p);
			g.mode = Mode::Investigate;
			g.hunt = g.hunt.max(20.0);
		}
	}
}

/// Which storey something standing at this height is on.
pub(super) fn storey(y: f32) -> i32 {
	((y + 0.5) / crate::maps::extension::LEVEL).floor() as i32
}

/// Somebody's come to this floor: he isn't on it. He's put somewhere else in the building
/// (or, if someone's looking at him, walks off), and leaves it alone for a while. Not if
/// he's already after somebody.
fn clear_off(
	g: &mut Guard,
	nav: &NavGraph,
	floor: i32,
	people: &[Vec3],
	cols: &Colliders
) {
	if busy(g) || g.called || g.sees || g.held {
		return;
	}
	if let Some(left) = g.keep_off.get_mut(floor.max(0) as usize) {
		*left = KEEP_OFF;
	}
	g.recheck = None;
	g.memory.retain(|m| storey(m.0.y) != floor);
	if storey(g.pos.y) != floor {
		if g.path.iter().any(|n| storey(nav.nodes[*n].y) == floor) {
			g.path.clear();
			g.mode = Mode::Patrol;
		}
		return;
	}
	let taken: Vec<i32> = people.iter().map(|p| storey(p.y)).collect();
	let spots: Vec<usize> = (0..nav.nodes.len())
		.filter(|n| !taken.contains(&storey(nav.nodes[*n].y)) && !nav.path(g.at, *n).is_empty())
		.collect();
	// Nor onto another floor he's leaving alone, if there's anywhere else.
	let clear: Vec<usize> = spots.iter().copied().filter(|n| !avoids(g, storey(nav.nodes[*n].y))).collect();
	let spots = if clear.is_empty() { spots } else { clear };
	// Not far from his own floor, if he has one: he'll be going back there.
	let close: Vec<usize> = spots
		.iter()
		.copied()
		.filter(|n| g.post.is_none_or(|h| (storey(nav.nodes[*n].y) - h).abs() <= 2))
		.collect();
	let spots = if close.is_empty() { spots } else { close };
	if spots.is_empty() {
		return;
	}
	let to = spots[g.rng.below(spots.len())];
	g.mode = Mode::Patrol;
	g.last_seen = None;
	g.hunt = 0.0;
	// (Further off than this, in the dark, he isn't seen to go.)
	// (In the mall's open middle there's no slipping away: he walks.)
	let watched = crate::world::mall() || people.iter().any(|p| p.distance(g.pos) < 14.0 && seen_from(*p, g.pos, cols));
	if watched {
		g.path = nav.path(g.at, to);
	} else {
		g.pos = nav.nodes[to];
		g.at = to;
		g.strayed = false;
		g.path.clear();
	}
	info!(
		"guard {}: someone's come to floor {floor}; he's {} floor {}",
		g.id,
		if watched { "walking off to" } else { "on" },
		storey(nav.nodes[to].y)
	);
}

/// Nothing solid between someone standing at `p` and him, and near enough to make him out.
fn seen_from(
	p: Vec3,
	him: Vec3,
	cols: &Colliders
) -> bool {
	let eye = p + Vec3::Y * 1.6;
	let to = him + Vec3::Y * 1.4 - eye;
	let d = to.length();
	d < 30.0 && !cols.0.iter().filter_map(|c| c.ray(eye, to / d.max(1e-3))).any(|x| x < d - 0.3)
}

fn advance_mode(
	g: &mut Guard,
	nav: &NavGraph,
	player: &crate::net::Target,
	dt: f32
) {
	match g.mode {
		Mode::Pause(t) | Mode::Search(t) | Mode::Changing(t) if t > 0.0 => {
			let left = t - dt;
			g.mode = match g.mode {
				Mode::Pause(_) => Mode::Pause(left),
				Mode::Search(_) => Mode::Search(left),
				_ => Mode::Changing(left)
			};
		}
		Mode::Changing(_) => {
			g.light_on = true;
			g.battery = g.rng.range(BATTERY.0, BATTERY.1);
			g.mode = Mode::Patrol;
		}
		Mode::Search(_) if g.last_seen.is_none() => {
			// Nothing there (he only heard something): back up to his rounds upstairs.
			g.mode = Mode::Patrol;
			if g.post.is_some() {
				g.hunt = 0.0;
			} else {
				send_upstairs(g, nav, player.pos, 45.0);
			}
		}
		Mode::Search(_) => {
			// Nothing. He moves off - and will come back later to check again.
			if let Some(p) = g.last_seen {
				if g.recheck.is_none() && g.hunt <= 0.0 && g.rng.chance(0.35) {
					let t = g.rng.range(50.0, 90.0);
					g.recheck = Some((t, p));
				}
			}
			g.mode = Mode::Patrol;
		}
		Mode::Pause(_) => g.mode = Mode::Patrol,
		Mode::ToOffice if g.path.is_empty() => g.mode = Mode::Changing(6.0),
		Mode::Investigate if g.path.is_empty() && g.errand.is_none() => g.mode = Mode::Search(if g.hunt > 0.0 { 3.5 } else { 6.0 }),
		Mode::Patrol if g.path.is_empty() => plan_patrol(g, nav),
		_ => {}
	}
}

fn plan_patrol(
	g: &mut Guard,
	nav: &NavGraph
) {
	// He roams most of the time: a search round your last spot only some of the time
	// (and less as the hunt wears off), the places he's met you only now and then.
	if g.hunt > 0.0 && g.last_seen.is_some() && g.rng.chance(0.5) {
		search_round(g, nav);
	} else if g.calm <= 0.0 && g.keep_off.iter().all(|t| *t <= 0.0) && !g.memory.is_empty() && g.rng.chance(0.12) {
		revisit_memory(g, nav);
	} else if let Some(home) = off_his_post(g) {
		// Back to his own floor.
		let there: Vec<usize> = (0..nav.nodes.len()).filter(|n| storey(nav.nodes[*n].y) == home).collect();
		if !there.is_empty() {
			let pick = there[g.rng.below(there.len())];
			g.path = nav.path(g.at, pick);
		}
	} else if g.rng.chance(0.3) && !by_the_way_up(nav.nodes[g.at]) {
		g.mode = Mode::Pause(g.rng.range(1.5, 4.0));
	} else {
		wander(g, nav);
	}
	// Not by way of a floor he's leaving alone either.
	if g.hunt <= 0.0 && crosses(g, nav, &g.path) {
		g.path.clear();
		wander(g, nav);
	}
}

/// You've only just got to this floor: for a moment he doesn't notice you, unless you walk
/// right up to him.
pub(super) fn just_come(
	g: &Guard,
	you: Vec3
) -> bool {
	let left = g.keep_off.get(storey(you.y).max(0) as usize).copied().unwrap_or(0.0);
	left > KEEP_OFF - 10.0 && g.pos.distance(you) > 5.0 && !busy(g)
}

/// Is he leaving this floor alone?
fn avoids(
	g: &Guard,
	floor: i32
) -> bool {
	g.keep_off.get(floor.max(0) as usize).is_some_and(|t| *t > 0.0)
}

/// Does this way take him onto a floor he's leaving alone? (Not if he's on one now: then
/// any way out will do.)
fn crosses(
	g: &Guard,
	nav: &NavGraph,
	path: &VecDeque<usize>
) -> bool {
	!avoids(g, storey(g.pos.y)) && path.iter().any(|n| avoids(g, storey(nav.nodes[*n].y)))
}

/// The floor he should be going back to, if he's off it and it isn't being left alone.
fn off_his_post(g: &Guard) -> Option<i32> {
	let home = g.post?;
	(storey(g.pos.y) != home && !avoids(g, home)).then_some(home)
}

/// Where the ladder, the lift and the stairs let you out: he doesn't stand about there.
fn by_the_way_up(p: Vec3) -> bool {
	if crate::world::mall() {
		return false;
	}
	Vec2::new(p.x + 14.5, p.z).length() < 11.0
}

/// On edge: work through the rooms round where he last saw or heard you.
fn search_round(
	g: &mut Guard,
	nav: &NavGraph
) {
	let centre = g.last_seen.unwrap_or(g.pos);
	let near: Vec<usize> = (0..nav.nodes.len())
		.filter(|n| nav.nodes[*n].distance(centre) < 14.0 && *n != g.at && !g.searched.contains(n))
		.collect();
	if !near.is_empty() {
		// Favour the rooms the way you were running.
		let heading = g.last_vel.normalize_or_zero();
		let mut best = (f32::MIN, near[0]);
		for n in &near {
			let d = nav.nodes[*n] - centre;
			let along = Vec3::new(d.x, 0.0, d.z).normalize_or_zero().dot(heading);
			let score = along * 0.8 + g.rng.f() * 0.6 - d.length() * 0.02;
			if score > best.0 {
				best = (score, *n);
			}
		}
		let pick = best.1;
		g.searched.push_back(pick);
		if g.searched.len() > 8 {
			g.searched.pop_front();
		}
		let at = g.at;
		g.path = nav.path(at, pick);
	}
	if g.path.is_empty() || g.rng.chance(0.15) {
		g.mode = Mode::Pause(g.rng.range(0.8, 1.8));
	}
}

/// His rounds take in the places he's run into you before (fresher, likelier).
fn revisit_memory(
	g: &mut Guard,
	nav: &NavGraph
) {
	let total: f32 = g.memory.iter().map(|m| m.1).sum();
	let mut r = g.rng.f() * total;
	let mut target = g.memory[0].0;
	for m in &g.memory {
		r -= m.1;
		if r <= 0.0 {
			target = m.0;
			break;
		}
	}
	go_near(g, nav, target);
	g.searched.clear();
}

/// Wander: a few links at a time, not straight back the way he came.
fn wander(
	g: &mut Guard,
	nav: &NavGraph
) {
	let mut n = g.at;
	let mut prev = usize::MAX;
	for _ in 0..(2 + (g.rng.f() * 4.0) as usize) {
		let upstairs = g.calm > 0.0;
		let off = |m: usize| avoids(g, storey(nav.nodes[m].y));
		// Never onto a floor he's leaving alone (unless he's on it: then any way out).
		let open: Vec<usize> = nav.adj[n].iter().copied().filter(|m| off(n) || !off(*m)).collect();
		let home = g.post.filter(|h| storey(nav.nodes[n].y) == *h);
		// On his own floor he stays on it.
		let open: Vec<usize> = open
			.into_iter()
			.filter(|m| off(n) || home.is_none_or(|h| storey(nav.nodes[*m].y) == h))
			.collect();
		let options: Vec<usize> = open
			.iter()
			.copied()
			.filter(|m| *m != prev && (!upstairs || nav.nodes[*m].y > crate::maps::extension::LEVEL * if crate::world::mall() { 0.5 } else { 1.5 }))
			.collect();
		let options = if options.is_empty() { open } else { options };
		if options.is_empty() {
			break;
		}
		prev = n;
		n = options[(g.rng.f() * options.len() as f32) as usize % options.len()];
		g.path.push_back(n);
	}
}

/// Path to the closest spot to `p` he can actually reach.
pub(super) fn go_near(
	g: &mut Guard,
	nav: &NavGraph,
	p: Vec3
) {
	let at = g.at;
	let mut order: Vec<usize> = (0..nav.nodes.len()).collect();
	order.sort_by(|a, b| nav.nodes[*a].distance(p).total_cmp(&nav.nodes[*b].distance(p)));
	g.path = order
		.into_iter()
		.take(40)
		.map(|n| if n == at { VecDeque::from([n]) } else { nav.path(at, n) })
		.find(|p| !p.is_empty())
		.unwrap_or_default();
}

/// Right up to `p`: by the nearest waypoint with nothing between it and there (the nearest
/// of all can be the other side of a wall), then straight over.
fn go_right_to(
	g: &mut Guard,
	nav: &NavGraph,
	p: Vec3,
	cols: &Colliders
) {
	let floor = storey(p.y - 0.8);
	let clear = |n: usize| {
		let from = nav.nodes[n] + Vec3::Y * 1.2;
		let to = Vec3::new(p.x, from.y, p.z) - from;
		let d = to.length();
		d < 0.1 || !cols.0.iter().filter_map(|c| c.ray(from, to / d)).any(|x| x < d - 0.1)
	};
	let at = g.at;
	let best = (0..nav.nodes.len())
		.filter(|n| storey(nav.nodes[*n].y) == floor && clear(*n))
		.filter(|n| *n == at || !nav.path(at, *n).is_empty())
		.min_by(|a, b| nav.nodes[*a].distance(p).total_cmp(&nav.nodes[*b].distance(p)));
	let Some(n) = best else {
		go_near(g, nav, p);
		return;
	};
	g.path = if n == at { VecDeque::from([n]) } else { nav.path(at, n) };
	let y = nav.nodes[n].y;
	g.errand = Some(Vec3::new(p.x, y, p.z));
}

/// Off to a random spot on floors 2-3, as far from `away` as he can manage,
/// and keep to the upper floors for `calm` seconds.
pub(super) fn send_upstairs(
	g: &mut Guard,
	nav: &NavGraph,
	away: Vec3,
	calm: f32
) {
	let level = crate::maps::extension::LEVEL;
	let at = g.at;
	let mut upper: Vec<usize> = (0..nav.nodes.len())
		.filter(|n| {
			let p = nav.nodes[*n];
			p.y > level * 1.5 && p.distance(away) > 12.0 && storey(p.y) != storey(away.y)
		})
		.collect();
	upper.sort_by(|a, b| nav.nodes[*b].distance(away).total_cmp(&nav.nodes[*a].distance(away)));
	upper.truncate(12);
	if !upper.is_empty() {
		let pick = upper[g.rng.below(upper.len())];
		let path = nav.path(at, pick);
		if !path.is_empty() && !crosses(g, nav, &path) {
			g.path = path;
		}
	}
	g.calm = calm;
	g.hunt = 0.0;
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::maps::extension::LEVEL;

	/// Four floors of ten spots along a corridor, joined at one end.
	fn building() -> NavGraph {
		let (mut nodes, mut edges) = (Vec::new(), Vec::new());
		for f in 0..4usize {
			for i in 0..10usize {
				nodes.push(Vec3::new(-14.0 - 4.0 * i as f32, f as f32 * LEVEL, 0.0));
				if i > 0 {
					edges.push((f * 10 + i - 1, f * 10 + i));
				}
			}
			if f > 0 {
				edges.push((f * 10 - 1, f * 10 + 9));
			}
		}
		NavGraph::new(nodes, edges, 12, 0)
	}

	fn guard(
		nav: &NavGraph,
		at: usize
	) -> Guard {
		super::super::spawn::new_guard(nav.nodes[at], at, 0, Rng::new(7))
	}

	#[test]
	fn small_noises_stay_on_their_floor_and_bangs_carry() {
		let him = Vec3::new(0.0, LEVEL, 0.0);
		assert!(hears(him, Vec3::new(7.0, LEVEL, 0.0), 13.0));
		assert!(!hears(him, Vec3::new(9.0, LEVEL, 0.0), 13.0));
		assert!(!hears(him, Vec3::new(0.0, 0.0, 0.0), 27.0), "through the floor");
		assert!(hears(him, Vec3::new(20.0, 0.0, 0.0), 48.0));
	}

	#[test]
	fn a_cabinet_brings_him_from_anywhere_even_off_for_batteries() {
		let nav = building();
		let mut g = guard(&nav, 39);
		g.mode = Mode::ToOffice;
		g.light_on = false;
		g.keep_off[1] = 50.0;
		cabinet_opened(&mut g, &nav, nav.nodes[14] + Vec3::new(0.5, 1.3, 0.5), &Colliders(Vec::new()));
		assert_eq!(g.mode, Mode::Investigate);
		assert_eq!(g.path.back(), Some(&14));
		assert!(g.light_on && g.called);
		// Not off someone he's after.
		g.mode = Mode::Chase;
		g.path.clear();
		cabinet_opened(&mut g, &nav, nav.nodes[14], &Colliders(Vec::new()));
		assert_eq!(g.mode, Mode::Chase);
	}

	#[test]
	fn none_of_them_is_on_a_floor_you_come_to_and_they_stay_off_it() {
		let nav = building();
		// Something solid between, so he's free to go.
		let cols = Colliders(vec![Aabb::new(Vec3::new(-100.0, 0.0, 2.0), Vec3::new(100.0, 40.0, 3.0))]);
		let you = Vec3::new(-20.0, LEVEL, 6.0);
		for (at, post) in (10..20).flat_map(|n| [(n, None), (n, Some(1))]) {
			let mut g = guard(&nav, at);
			g.calm = 0.0;
			g.post = post;
			clear_off(&mut g, &nav, 1, &[you], &cols);
			assert_ne!(storey(g.pos.y), 1);
			for _ in 0..300 {
				g.mode = Mode::Patrol;
				g.hunt = 0.0;
				plan_patrol(&mut g, &nav);
				assert!(g.path.iter().all(|n| storey(nav.nodes[*n].y) != 1));
				g.at = g.path.back().copied().unwrap_or(g.at);
				g.pos = nav.nodes[g.at];
				g.path.clear();
			}
		}
	}

	#[test]
	fn two_people_on_two_floors_are_both_left_alone() {
		let nav = building();
		let cols = Colliders(vec![Aabb::new(Vec3::new(-100.0, 0.0, 2.0), Vec3::new(100.0, 40.0, 3.0))]);
		let people = [Vec3::new(-20.0, LEVEL, 6.0), Vec3::new(-20.0, LEVEL * 2.0, 6.0)];
		let mut g = guard(&nav, 15);
		g.calm = 0.0;
		clear_off(&mut g, &nav, 1, &people, &cols);
		clear_off(&mut g, &nav, 2, &people, &cols);
		let on = storey(g.pos.y);
		assert!(on == 0 || on == 3);
		for _ in 0..300 {
			g.mode = Mode::Patrol;
			plan_patrol(&mut g, &nav);
			assert!(g.path.iter().all(|n| storey(nav.nodes[*n].y) == on));
			g.path.clear();
		}
	}

	#[test]
	fn a_floor_is_new_again_once_everyone_has_been_gone_a_while() {
		let mut v = Visits::default();
		let up = [Vec3::new(-20.0, LEVEL, 0.0)];
		for t in 0..100 {
			assert_eq!(v.arrivals(&up, t as f32).len(), usize::from(t == 0));
		}
		assert!(v.arrivals(&up, 120.0).is_empty(), "only away a moment");
		assert_eq!(v.arrivals(&up, 200.0), [1]);
	}

	#[test]
	fn one_with_a_post_keeps_to_it_and_goes_back_to_it() {
		let nav = building();
		let mut g = guard(&nav, 35);
		g.post = Some(2);
		g.calm = 0.0;
		for i in 0..400 {
			g.mode = Mode::Patrol;
			plan_patrol(&mut g, &nav);
			g.at = g.path.back().copied().unwrap_or(g.at);
			g.pos = nav.nodes[g.at];
			g.path.clear();
			assert!(i < 1 || storey(g.pos.y) == 2);
		}
	}

	#[test]
	fn he_goes_into_the_cabinets_room_not_the_spot_behind_its_wall() {
		// A corridor spot right behind the wall, and one in the room further off.
		let nav = NavGraph::new(
			vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 6.0)],
			vec![(0, 1), (1, 2)],
			0,
			0
		);
		let cols = Colliders(vec![Aabb::new(Vec3::new(-5.0, 0.0, 1.9), Vec3::new(8.0, 3.0, 2.1))]);
		let mut g = guard(&nav, 1);
		cabinet_opened(&mut g, &nav, Vec3::new(1.0, 1.3, 4.0), &cols);
		assert_eq!(g.path.back(), Some(&2));
		assert_eq!(g.errand, Some(Vec3::new(1.0, 0.0, 4.0)));
	}

	#[test]
	fn if_you_can_see_him_he_walks_instead_of_vanishing() {
		let nav = building();
		let mut g = guard(&nav, 13);
		clear_off(&mut g, &nav, 1, &[nav.nodes[10]], &Colliders(Vec::new()));
		assert_eq!(g.pos, nav.nodes[13]);
		assert_ne!(storey(nav.nodes[*g.path.back().unwrap()].y), 1);
	}
}
