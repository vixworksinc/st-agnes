//! `--mall --mall-test`: is every way round clear for walking, can you get in under the loading
//! door and nowhere else, are the tapes there, and does getting out with them end it? With
//! pictures of the place on the way. (`--mall-end`: only how it ends.)

use super::*;

const L: f32 = LEVEL;

/// Where to stand and which way to look, for each picture.
const VIEWS: [(Vec3, Vec3); 26] = [
	(Vec3::new(4.0, 0.0, -27.0), Vec3::new(-2.0, 4.6, -8.0)),
	(Vec3::new(1.5, 0.0, -12.6), Vec3::new(0.6, 2.0, -8.2)),
	(Vec3::new(2.0, 0.0, 38.5), Vec3::new(-1.1, 1.4, 31.0)),
	(Vec3::new(0.0, 0.0, -4.6), Vec3::new(-4.0, 2.4, 10.0)),
	(Vec3::new(9.0, 0.0, 7.0), Vec3::new(-30.0, 4.2, 11.0)),
	(Vec3::new(-8.5, 0.0, 15.0), Vec3::new(-22.0, 2.2, 8.5)),
	(Vec3::new(-12.6, 0.0, 4.2), Vec3::new(-20.0, 13.0, 10.0)),
	(Vec3::new(-29.0, 0.0, 11.5), Vec3::new(-42.0, 4.4, 9.0)),
	(Vec3::new(-30.0, 0.0, 3.4), Vec3::new(-36.0, 1.9, -0.5)),
	(Vec3::new(-19.0, 0.0, 3.4), Vec3::new(-25.0, 1.9, -0.5)),
	(Vec3::new(-19.0, 0.0, 16.6), Vec3::new(-26.0, 1.9, 20.5)),
	(Vec3::new(-39.0, 0.0, 16.0), Vec3::new(-45.0, 1.9, 20.5)),
	(Vec3::new(-40.0, 0.0, -1.0), Vec3::new(-35.0, 1.1, -6.5)),
	(Vec3::new(-24.0, 0.0, 20.8), Vec3::new(-26.5, 1.2, 27.0)),
	(Vec3::new(-20.0, L, 2.2), Vec3::new(-34.0, L + 0.4, 12.0)),
	(Vec3::new(-25.0, L, 3.6), Vec3::new(-32.0, L + 1.8, -0.5)),
	(Vec3::new(-29.5, L, 16.2), Vec3::new(-37.0, L + 1.8, 20.5)),
	(Vec3::new(-40.0, L, 21.0), Vec3::new(-34.0, L + 1.1, 27.0)),
	(Vec3::new(-49.5, L, -0.6), Vec3::new(-42.0, L + 1.2, -6.0)),
	(Vec3::new(6.5, 2.0 * L, 6.2), Vec3::new(-24.0, 2.0 * L - 1.5, 11.0)),
	(Vec3::new(-17.0, 2.0 * L, 3.4), Vec3::new(-23.0, 2.0 * L + 1.9, -0.5)),
	(Vec3::new(5.0, 2.0 * L, 3.6), Vec3::new(-2.0, 2.0 * L + 1.9, -0.5)),
	(Vec3::new(-24.0, 0.0, 28.9), Vec3::new(-44.0, 1.4, 29.8)),
	(Vec3::new(-7.2, 0.0, 22.0), Vec3::new(-12.0, 2.6, 8.0)),
	(Vec3::new(-14.2, 0.0, 4.6), Vec3::new(-16.4, 2.0, -0.5)),
	(Vec3::new(-29.6, 0.0, 15.2), Vec3::new(-32.2, 2.1, 20.5))
];

/// (Whoever's using the machine meanwhile may click away from it.)
pub(super) fn keep(
	mut controls: ResMut<crate::Controls>,
	mut cards: Query<&mut Visibility, With<crate::hud::PauseScreen>>
) {
	controls.locked = true;
	for mut v in &mut cards {
		*v = Visibility::Hidden;
	}
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
	mut commands: Commands,
	time: Res<Time>,
	cols: Res<Colliders>,
	nav: Option<Res<crate::guard::NavGraph>>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut slender: ResMut<Slender>,
	mut take: MessageWriter<crate::slender::Take>,
	mut eg: ResMut<crate::endgame::Endgame>,
	mut torch: ResMut<crate::viewmodel::FlashlightState>,
	pages: Query<&Page>,
	mut guards: Query<&mut crate::guard::Guard>,
	mut s: Local<(usize, f32, u32)>,
	mut exit: MessageWriter<AppExit>
) {
	controls.locked = true;
	keys.reset_all();
	let (Some(nav), true) = (nav, time.elapsed_secs() > 6.0) else { return };
	let (step, since, frames) = *s;
	s.1 += time.delta_secs();
	s.2 += 1;
	let only = |what: &str| std::env::args().any(|a| a == what);
	if step < VIEWS.len() && (only("--mall-end") || only("--mall-chase")) {
		story.been_inside = true;
		*s = (VIEWS.len() + if only("--mall-end") { 1 } else { 0 }, 0.0, 0);
		return;
	}
	if step == 0 && since == 0.0 {
		check(&cols, &nav, &pages);
	}
	let mut shot = |name: String| {
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/mall_{name}.png")));
	};
	if step < VIEWS.len() {
		for mut g in &mut guards {
			g.gone = true;
			g.pos = Vec3::new(0.0, -200.0, 0.0);
		}
		torch.on = false;
		let (at, look) = VIEWS[step];
		player.pos = at + Vec3::Y * 0.03;
		player.vel = Vec3::ZERO;
		let d = look - (at + Vec3::Y * 1.6);
		player.yaw = (-d.x).atan2(-d.z);
		player.pitch = (d.y / Vec2::new(d.x, d.z).length()).atan();
		if since > 1.2 {
			shot(step.to_string());
			info!("mall-test: picture {step}, {:.0} fps", frames as f32 / since);
			*s = (step + 1, 0.0, 0);
		}
		return;
	}
	if only("--mall-views") {
		if since > 0.6 {
			exit.write(AppExit::Success);
		}
		return;
	}
	let next = match step - VIEWS.len() {
		// Across the atrium from a guard, upstairs: he comes round by the sides, not over the rail.
		0 => {
			let me = Vec3::new(-20.0, L + 0.03, 1.8);
			for mut g in &mut guards {
				if since == 0.0 {
					g.gone = false;
					g.pos = Vec3::new(-20.0, L, 18.3);
					g.at = nav.nearest(g.pos);
					g.path.clear();
				}
				if story.outcome == Outcome::Playing && story.struggle.is_none() {
					player.pos = me;
					g.mode = crate::guard::Mode::Chase;
					g.sees = true;
				}
				let over = (g.pos.z - plan::MID).abs() < plan::void(1).half(g.pos.x) - 0.2 && g.pos.x > -41.0 && g.pos.x < -11.0;
				if over && g.pos.y > 1.0 {
					error!("mall-test: FAIL a guard's walking on air at {:.1}", g.pos);
				}
			}
			let got = story.struggle.is_some() || story.outcome != Outcome::Playing;
			if got || since > 30.0 {
				info!("mall-test: he got to me: {got}, in {since:.1} s");
				shot("caught".into());
				story.struggle = None;
				for mut g in &mut guards {
					g.gone = true;
					g.pinning = false;
					g.mode = crate::guard::Mode::Patrol;
				}
			}
			got || since > 30.0
		}
		// Every tape; then out of the front.
		1 => {
			if since == 0.0 {
				for mut g in &mut guards {
					g.gone = true;
				}
				story.outcome = Outcome::Playing;
				story.tackled = false;
				controls.frozen = false;
				for i in 0..PAGES {
					take.write(crate::slender::Take(i));
				}
			}
			player.pos = Vec3::new(1.5, 0.03, -3.0);
			player.yaw = 0.0;
			player.pitch = 0.0;
			if since > 1.0 && slender.count() != PAGES {
				slender.got = [true; PAGES];
			}
			if since > 1.0 && eg.files_t < 4.0 {
				info!("mall-test: {} tapes", slender.count());
				eg.files_t = 60.0;
			}
			let came = eg.phase == crate::endgame::Phase::Police && eg.spawned && since > 5.0;
			if came {
				shot("police".into());
			}
			came
		}
		2 => {
			// (Walked, not put there: the doors have to be open.)
			let p = player.pos;
			let to = Vec3::new(p.x, p.y, (p.z - 3.4 * time.delta_secs()).max(-12.5));
			let hit = cols.0.iter().find(|c| c.intersects(&Aabb::new(to + Vec3::new(-0.3, 0.3, -0.3), to + Vec3::new(0.3, 1.75, 0.3))));
			if eg.held.is_none() {
				match hit {
					Some(c) if since > 6.0 => {
						error!("mall-test: FAIL the way out's blocked at {to:.1} by {c:?}");
						exit.write(AppExit::error());
					}
					Some(_) => {}
					None => player.pos = to
				}
				player.yaw = 0.0;
			}
			let held = eg.held.is_some_and(|t| t > 2.5);
			if held {
				shot("held".into());
			}
			held
		}
		_ => {
			if story.outcome != Outcome::Playing && story.ended > 6.0 {
				shot("end".into());
				info!("mall-test: over: {:?}", story.outcome);
				true
			} else {
				if since > 45.0 {
					error!("mall-test: FAIL it never ended");
				}
				since > 45.0
			}
		}
	};
	if next {
		if step - VIEWS.len() >= 4 || (only("--mall-chase") && step == VIEWS.len()) {
			exit.write(AppExit::Success);
		}
		*s = (step + 1, 0.0, 0);
	}
}

/// The ways round, the way in, the tapes.
fn check(
	cols: &Colliders,
	nav: &crate::guard::NavGraph,
	pages: &Query<&Page>
) {
	let mut bad = 0;
	for (a, next) in nav.adj.iter().enumerate() {
		for b in next.iter().filter(|b| **b > a) {
			let (from, to) = (nav.nodes[a], nav.nodes[*b]);
			let n = (from.distance(to) / 0.1).ceil().max(1.0);
			for i in 0..=n as usize {
				let p = from.lerp(to, i as f32 / n);
				let (lo, hi) = (p + Vec3::new(-0.26, 0.5, -0.26), p + Vec3::new(0.26, 1.75, 0.26));
				let hit = cols.0.iter().find(|c| c.min.cmplt(hi).all() && c.max.cmpgt(lo).all());
				let under = cols.0.iter().any(|c| {
					c.min.x <= p.x && c.max.x >= p.x && c.min.z <= p.z && c.max.z >= p.z && c.max.y < p.y + 0.5 && c.max.y > p.y - 0.5
				});
				if hit.is_some() || !under {
					bad += 1;
					if bad < 25 {
						info!("mall-test: BLOCKED at {p:.2} by {hit:.2?}, floor {under}");
					}
					break;
				}
			}
		}
	}
	info!("mall-test: {bad} ways blocked of {}", nav.adj.iter().map(Vec::len).sum::<usize>() / 2);
	let way = |x: f32, z: (f32, f32), tall: f32| {
		(0..=60).find_map(|i| {
			let p = Vec3::new(x, 0.0, z.0 + (z.1 - z.0) * i as f32 / 60.0);
			let (lo, hi) = (p + Vec3::new(-0.3, 0.2, -0.3), p + Vec3::new(0.3, tall, 0.3));
			cols.0.iter().find(|c| c.min.cmplt(hi).all() && c.max.cmpgt(lo).all()).map(|c| (p, *c))
		})
	};
	info!("mall-test: under the loading door crouched, blocked: {:.2?}", way(-1.1, (35.0, 29.0), 1.15));
	info!("mall-test: standing, blocked: {}", way(-1.1, (35.0, 29.0), 1.75).is_some());
	info!("mall-test: the front doors shut: {}", way(1.5, (-11.0, -6.0), 1.75).is_some());
	info!("mall-test: {} tapes", pages.iter().count());
	for p in pages {
		let m = (p.bounds.min + p.bounds.max) * 0.5;
		let over = cols.0.iter().any(|c| c.contains(m));
		let on = cols.0.iter().any(|c| (5..16).any(|i| c.contains(m - Vec3::Y * 0.01 * i as f32)));
		if over || !on {
			error!("mall-test: FAIL tape {} at {m:.2}: inside something {over}, lying on something {on}", p.index);
		}
	}
}
