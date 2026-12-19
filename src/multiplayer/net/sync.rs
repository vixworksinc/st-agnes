//! Systems that share noises, photographed files and building changes.

use super::*;

/// A client passes its noises (firecrackers, windows, talking) to the host's guard.
pub(super) fn forward_noise(
	mut net: ResMut<Net>,
	mut noise: MessageReader<Noise>,
	story: Res<crate::story::Story>
) {
	// Shared happenings, out to everyone.
	let out: Vec<(u8, Vec3, f32)> = std::mem::take(&mut *EVENTS_OUT.lock().unwrap());
	if !net.ready {
		noise.clear();
		ECHOES.lock().unwrap().clear();
		return;
	}
	for (kind, at, v) in out {
		let mut p = vec![EVENT, net.my_id, kind];
		put_v(&mut p, at);
		put_f(&mut p, v);
		net.broadcast(&p);
	}
	// Every sound made here goes to everyone (positioned at where it was made, like
	// the voices), except what each machine already makes for itself.
	for Noise(at, r) in noise.read() {
		let r = *r;
		{
			let mut echoes = ECHOES.lock().unwrap();
			if let Some(i) = echoes
				.iter()
				.position(|(a, b)| a.distance(*at) < 1e-3 && (b - r).abs() < 1e-4)
			{
				echoes.swap_remove(i);
				continue;
			}
		}
		// The cutscene's own sounds play on everyone's cutscene; windows, the lift doors
		// and the hatch come with the shared building change; each machine hisses its own leak.
		let own = [crate::ending::THUD, crate::ending::SIREN, 22.5, 14.0, 10.0, 27.5]
			.iter()
			.any(|x| (r - x).abs() < 0.01)
			|| story.fall.is_some();
		// (Camera alarms are 250: the host's guard has to hear those too.)
		if r > 1.0 && (r < 100.0 || (200.0..300.0).contains(&r)) && !own {
			let mut p = vec![NOISE, net.my_id];
			put_v(&mut p, *at);
			put_f(&mut p, r);
			net.broadcast(&p);
		}
	}
}

/// Shares photographed files: tells the others about each one photographed here,
/// and marks the ones photographed elsewhere. Everyone's six are the same six
/// (the cabinets are placed from the shared seed).
pub(super) fn sync_files(
	mut commands: Commands,
	net: Res<Net>,
	archives: Option<ResMut<crate::archives::Archives>>,
	mut subs: ResMut<crate::story::Subtitles>,
	mut vis: Query<&mut Visibility>,
	mut seen: Local<Vec<bool>>,
	time: Res<Time>,
	mut resend: Local<f32>
) {
	let Some(mut archives) = archives else { return };
	let n = archives.cabinets.len();
	let told = seen.iter().filter(|b| **b).count();
	if seen.len() != n || archives.photographed() < told {
		// New world (start or restart): nothing told yet.
		*seen = vec![false; n];
		FILES_IN.lock().unwrap().clear();
	}
	if !net.active() || !net.ready {
		return;
	}
	for i in FILES_IN.lock().unwrap().drain(..) {
		let i = i as usize;
		if i < n && archives.cabinets[i].state != crate::archives::FileState::Photographed {
			archives.photographed_elsewhere(i, &mut commands, &mut vis);
			let (got, total) = (archives.photographed(), archives.total());
			subs.say(
				&if got == total {
					format!("They got the last file. {got} / {total}. Time to go.")
				} else {
					format!("Someone got another file. {got} / {total}.")
				},
				3.0
			);
		}
		if i < n {
			seen[i] = true;
		}
	}
	// New ones at once; every couple of seconds all of them, for late joiners.
	*resend -= time.delta_secs();
	let all = *resend <= 0.0;
	if all {
		*resend = 2.0;
	}
	for i in 0..n {
		if archives.cabinets[i].state == crate::archives::FileState::Photographed && (!seen[i] || all) {
			seen[i] = true;
			emit(vec![FILE, net.my_id, i as u8]);
		}
	}
}

/// Shares the changes to the building (windows smashed, the lift doors forced, the
/// hatch pushed open, the cameras killed, the shed opened): each one made here is
/// sent to the others, and each one made elsewhere is made here as a teammate's
/// action (story.rs), so the building is the same for everyone.
#[allow(clippy::too_many_arguments)]
pub(super) fn sync_world(
	net: Res<Net>,
	story: Res<Story>,
	windows: Option<Res<crate::story::Windows>>,
	lift: Option<Res<crate::story::Elevator>>,
	sec: Option<Res<crate::security::Security>>,
	power: Res<crate::power::PowerState>,
	eg: Res<crate::endgame::Endgame>,
	(top, slender): (Option<Res<crate::severed::Floor>>, Res<crate::slender::Slender>),
	mut actions: MessageWriter<crate::story::StoryAction>,
	mut known: Local<Vec<crate::story::Shared>>,
	time: Res<Time>,
	mut resend: Local<f32>
) {
	use crate::story::{Shared, StoryAction};
	// What's been done here, as things to share.
	let mut done: Vec<Shared> = Vec::new();
	if let Some(w) = &windows {
		done.extend(
			w.0.iter()
				.enumerate()
				.filter(|(_, p)| p.broken)
				.map(|(i, _)| Shared::Window(i))
		);
	}
	if let Some(l) = &lift {
		if l.doors_open {
			done.push(Shared::LiftDoors);
		}
		if l.hatch_open {
			done.push(Shared::Hatch);
		}
	}
	if sec.as_ref().is_some_and(|s| !s.powered) {
		done.push(Shared::CamerasOff);
	}
	if story.shed_open {
		done.push(Shared::Shed);
	}
	done.extend(
		power
			.on
			.iter()
			.enumerate()
			.filter(|(_, o)| **o)
			.map(|(i, _)| Shared::Power(i))
	);
	done.extend((1..=eg.phase.shared_step()).map(Shared::Endgame));
	if top.is_some_and(|t| t.lit()) {
		done.push(Shared::TopLights);
	}
	if crate::world::pages() {
		done.extend((0..slender.got.len()).filter(|i| slender.got[*i]).map(Shared::Page));
	}
	// A restart puts it all back: forget what was shared.
	known.retain(|k| done.contains(k));
	if !net.active() || !net.ready {
		WORLD_IN.lock().unwrap().clear();
		return;
	}
	// From the others: do it here (once it's done, it shows up in `done` and isn't sent back).
	for (what, which) in WORLD_IN.lock().unwrap().drain(..) {
		let s = match what {
			0 => Shared::Window(which as usize),
			1 => Shared::LiftDoors,
			2 => Shared::Hatch,
			3 => Shared::CamerasOff,
			4 => Shared::Shed,
			5 => Shared::Power(which as usize),
			6 => Shared::Endgame(which),
			7 => Shared::TopLights,
			8 => Shared::Page(which as usize),
			_ => continue
		};
		if !done.contains(&s) && !known.contains(&s) {
			known.push(s);
			actions.write(StoryAction::Teammate(s));
		}
	}
	// Done here, not yet told: tell them. Every couple of seconds, all of it again,
	// for anyone who joined late (they skip what they already have).
	*resend -= time.delta_secs();
	let all = *resend <= 0.0;
	if all {
		*resend = 2.0;
	}
	for s in done {
		if known.contains(&s) && !all {
			continue;
		}
		if !known.contains(&s) {
			known.push(s);
		}
		let (what, which) = match s {
			Shared::Window(i) => (0, i as u8),
			Shared::LiftDoors => (1, 0),
			Shared::Hatch => (2, 0),
			Shared::CamerasOff => (3, 0),
			Shared::Shed => (4, 0),
			Shared::Power(i) => (5, i as u8),
			Shared::Endgame(n) => (6, n),
			Shared::TopLights => (7, 0),
			Shared::Page(i) => (8, i as u8)
		};
		emit(vec![WORLD, net.my_id, what, which]);
	}
}
