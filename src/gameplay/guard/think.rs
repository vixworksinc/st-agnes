//! The guard's decisions: battery, hearing, memory, and where to go next.

use super::*;

/// Decide where to go next.
pub(super) fn think(
	time: Res<Time>,
	nav: Option<Res<NavGraph>>,
	player: Res<crate::net::Target>,
	mut noise: EventReader<Noise>,
	acoustics: Option<Res<crate::audio::acoustics::Acoustics>>,
	mut guards: Query<&mut Guard>
) {
	let Some(nav) = nav else { return };
	let Ok(mut g) = guards.single_mut() else { return };
	if g.ambush {
		noise.clear();
		return;
	}
	let dt = time.delta_secs().min(0.05);
	g.hunt = (g.hunt - dt).max(0.0);
	let busy = matches!(g.mode, Mode::Chase | Mode::Tackle(_));

	tick_battery(&mut g, &nav, dt, busy);
	let heard_at = listen(&mut g, &player, &mut noise, acoustics.as_deref(), dt);
	if let Some((p, spread)) = heard_at {
		react_to_sound(&mut g, &nav, p, spread, busy);
	}
	g.calm = (g.calm - dt).max(0.0);
	fade_memories(&mut g, dt);
	check_recheck(&mut g, &nav, dt);
	check_arrival(&mut g, &nav, &player);
	advance_mode(&mut g, &nav, &player, dt);
}

/// Torch battery. Mid-chase he doesn't stop to change it.
fn tick_battery(
	g: &mut Guard,
	nav: &NavGraph,
	dt: f32,
	busy: bool
) {
	if g.light_on {
		g.battery -= dt;
		if g.battery <= 0.0 && !busy {
			g.light_on = false;
			g.mode = Mode::ToOffice;
			let at = g.at;
			g.path = nav.path(at, nav.office);
		}
	}
	if g.battery < -20.0 && g.light_on {
		g.light_on = false;
	}
}

/// Noises and footsteps: where he heard something, and how far off his guess is.
fn listen(
	g: &mut Guard,
	player: &crate::net::Target,
	noise: &mut EventReader<Noise>,
	acoustics: Option<&crate::audio::acoustics::Acoustics>,
	dt: f32
) -> Option<(Vec3, f32)> {
	// Noises: drop what he's doing and go look (unless he's sorting his torch out).
	// Floors and walls muffle: height counts extra. He knows roughly where it came
	// from, not exactly - except a bang loud enough to place. Once he's on edge
	// (hunting) his ears are sharper.
	let mut heard_at: Option<(Vec3, f32)> = None;
	for Noise(p, radius) in noise.read() {
		let flat = Vec2::new(p.x - g.pos.x, p.z - g.pos.z).length();
		let reach = if g.hunt > 0.0 { radius * 1.3 } else { *radius };
		// Walls between muffle it: the traced path (through the wall, or round by the
		// doorway) adds metres. Nothing in the way adds nothing, so open-air numbers
		// are what they were; floors keep their own 1.6 rule above.
		let dy = (p.y - g.pos.y).abs();
		let walls = match acoustics {
			Some(a) if dy < 2.5 && *radius < 100.0 => {
				a.hearing_penalty(*p + Vec3::Y * 1.2, g.pos + Vec3::Y * 1.5, reach)
			}
			_ => 0.0
		};
		if flat + dy * 1.6 + walls < reach {
			let spread = if *radius >= 30.0 {
				0.8
			} else if g.hunt > 0.0 {
				g.rng.range(1.0, 3.0)
			} else {
				g.rng.range(2.5, 5.5)
			};
			heard_at = Some((*p, spread));
		}
	}
	// Footsteps: right next to him even walking (not creeping); running, from well
	// down a corridor. He turns round.
	let close = Vec2::new(player.pos.x - g.pos.x, player.pos.z - g.pos.z).length();
	let ears = if player.sprinting && player.speed > 3.0 {
		if g.hunt > 0.0 {
			8.0
		} else {
			6.0
		}
	} else if player.speed > 1.0 && !player.crouching {
		3.2
	} else {
		0.0
	};
	if close < ears
		&& (player.pos.y - g.pos.y).abs() < 1.5
		&& player.hide.is_none()
		&& !player.ghost
		&& g.rng.chance(dt * if player.sprinting { 3.0 } else { 2.0 })
	{
		heard_at = Some((player.pos, if close < 3.2 { 0.6 } else { 1.5 }));
	}
	heard_at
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

/// The first time you climb up to floor 1, don't have him standing right there.
fn check_arrival(
	g: &mut Guard,
	nav: &NavGraph,
	player: &crate::net::Target
) {
	let level = crate::maps::extension::LEVEL;
	if !g.checked_arrival && player.pos.y > level * 0.6 {
		g.checked_arrival = true;
		let near = (g.pos.y - player.pos.y).abs() < 2.0 && g.pos.distance(player.pos) < 30.0;
		if near && !matches!(g.mode, Mode::Chase | Mode::Tackle(_) | Mode::Watching) {
			g.mode = Mode::Patrol;
			send_upstairs(g, nav, player.pos, 60.0);
		}
	}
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
			send_upstairs(g, nav, player.pos, 45.0);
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
		Mode::Investigate if g.path.is_empty() => g.mode = Mode::Search(if g.hunt > 0.0 { 3.5 } else { 6.0 }),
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
	} else if g.calm <= 0.0 && !g.memory.is_empty() && g.rng.chance(0.12) {
		revisit_memory(g, nav);
	} else if g.rng.chance(0.3) {
		g.mode = Mode::Pause(g.rng.range(1.5, 4.0));
	} else {
		wander(g, nav);
	}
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
		let options: Vec<usize> = nav.adj[n]
			.iter()
			.copied()
			.filter(|m| *m != prev && (!upstairs || nav.nodes[*m].y > crate::maps::extension::LEVEL * 1.5))
			.collect();
		let options = if options.is_empty() {
			nav.adj[n].clone()
		} else {
			options
		};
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
		.filter(|n| nav.nodes[*n].y > level * 1.5 && nav.nodes[*n].distance(away) > 12.0)
		.collect();
	upper.sort_by(|a, b| nav.nodes[*b].distance(away).total_cmp(&nav.nodes[*a].distance(away)));
	upper.truncate(12);
	if !upper.is_empty() {
		let pick = upper[g.rng.below(upper.len())];
		let path = nav.path(at, pick);
		if !path.is_empty() {
			g.path = path;
		}
	}
	g.calm = calm;
	g.hunt = 0.0;
}
