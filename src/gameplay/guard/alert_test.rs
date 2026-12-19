//! `--alert-test`: come to a floor he's on (he should be gone), stand there ten seconds,
//! open a filing cabinet (he should run there), let him have you, and log how the chase
//! music dies away. Then quit.

use super::{think::storey, *};

pub(super) fn testing() -> bool {
	std::env::args().any(|a| a == "--alert-test")
}

#[derive(Default)]
pub(super) struct State {
	stage: usize,
	/// Seconds into the stage; and when it last logged.
	t:     f32,
	said:  f32,
	which: usize,
	spot:  Vec3
}

#[allow(clippy::too_many_arguments)]
pub(super) fn test(
	time: Res<Time>,
	nav: Option<Res<NavGraph>>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	archives: Res<crate::archives::Archives>,
	music: Res<crate::audio::ChaseLevel>,
	mut act: MessageWriter<crate::story::StoryAction>,
	mut guards: Query<&mut Guard>,
	mut s: Local<State>,
	mut exit: MessageWriter<AppExit>
) {
	let Some(nav) = nav else { return };
	if time.elapsed_secs() > 5.0 && (s.t * 0.5).floor() != ((s.t - time.delta_secs()) * 0.5).floor() {
		let all: Vec<String> = guards.iter().map(|g| format!("{}: floor {} {:?}", g.id, storey(g.pos.y), g.mode)).collect();
		info!("alert-test: all of them: {}", all.join(", "));
	}
	// The one nearest, or the one on his way.
	let Some(mut g) = guards.iter_mut().min_by(|a, b| {
		let k = |g: &Guard| if g.called { -1.0 } else { g.pos.distance(player.pos) };
		k(a).total_cmp(&k(b))
	}) else {
		return;
	};
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	if time.elapsed_secs() < 5.0 || archives.cabinets.is_empty() {
		return;
	}
	s.t += time.delta_secs();
	let tick = s.t - s.said >= 1.0;
	let away = g.pos.distance(player.pos);
	match s.stage {
		0 => {
			let mid = |y: f32| (1..4).contains(&storey(y));
			s.which = archives.cabinets.iter().position(|c| mid(c.file_pos.y - 1.0)).unwrap_or(0);
			let c = &archives.cabinets[s.which];
			let node = nav.nearest(c.file_pos - Vec3::Y + c.front * 0.9);
			s.spot = nav.nodes[node];
			let floor = storey(s.spot.y);
			// The far end of your floor.
			let far = (0..nav.nodes.len())
				.filter(|n| storey(nav.nodes[*n].y) == floor)
				.max_by(|a, b| nav.nodes[*a].distance(s.spot).total_cmp(&nav.nodes[*b].distance(s.spot)))
				.unwrap_or(node);
			g.pos = nav.nodes[far];
			g.at = far;
			g.path.clear();
			// At the cabinet, as you'd be.
			let by = c.file_pos + c.front * 0.9;
			s.spot = Vec3::new(by.x, s.spot.y + 0.3, by.z);
			player.pos = s.spot;
			story.escapes = 2;
			info!("alert-test: both on floor {floor}, {:.0} m apart, you at {:.1}", g.pos.distance(s.spot), s.spot);
			*s = State {
				stage: 1,
				which: s.which,
				spot: s.spot,
				..default()
			};
		}
		1 => {
			if tick {
				info!("alert-test: {:.0} s: he's on floor {} ({:?})", s.t, storey(g.pos.y), g.mode);
				s.said = s.t;
			}
			if s.t > 10.0 {
				info!("alert-test: cabinet {} opened, he's {away:.0} m off", s.which);
				act.write(crate::story::StoryAction::Cabinet(s.which));
				(s.stage, s.t, s.said) = (2, 0.0, 0.0);
			}
		}
		2 => {
			if tick {
				info!(
					"alert-test: {:.0} s: {away:.0} m off, at {:.1}, path {}, floor {}, {:?}, called {}, music {:.2}",
					s.t,
					g.pos,
					g.path.len(),
					storey(g.pos.y),
					g.mode,
					g.called,
					music.0
				);
				s.said = s.t;
			}
			if matches!(story.outcome, Outcome::Caught(_)) {
				info!("alert-test: caught, music {:.2}", music.0);
				(s.stage, s.t, s.said) = (3, 0.0, 0.0);
			}
		}
		_ => {
			if s.t - s.said >= 0.5 {
				info!("alert-test: {:.1} s dead, music {:.2}", s.t, music.0);
				s.said = s.t;
			}
			if s.t > 5.0 {
				exit.write(AppExit::Success);
			}
		}
	}
}
