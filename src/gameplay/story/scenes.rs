//! Scripted story beats: the opening, subtitles, scripted looks, and one-off remarks.

use super::{ui::SubtitleText, *};
use crate::hud::TEXT;

/// The opening: fade in from black with letterbox bars, a location card, a couple of
/// lines. You can walk (not run). It ends when you've tried the front door, or got the axe.
pub(super) fn intro(
	time: Res<Time>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut controls: ResMut<Controls>
) {
	if std::env::args().any(|a| a == "--shots") {
		story.intro_done = true;
		story.intro_t = 10.0;
	}
	if story.intro_done {
		controls.walk_only = false;
		return;
	}
	controls.walk_only = true;
	if !controls.locked {
		return;
	}
	let t0 = story.intro_t;
	story.intro_t += time.delta_secs();
	let t = story.intro_t;
	let crossed = |at: f32| t0 < at && t >= at;
	if crossed(3.0) {
		subs.say("There it is. Nobody's been inside in five years.", 3.6);
	}
	if crossed(8.0) && story.door_tries == 0 {
		subs.say("Front door first.", 2.4);
	}
	if crossed(40.0) && story.door_tries == 0 {
		subs.say("Should try the door.", 2.4);
	}
	// The scene ends once the last of the door lines is up.
	if (story.door_tries > 0 && story.look.is_none() && subs.queue.len() <= 1) || story.has_axe {
		story.intro_done = true;
	}
}

pub(super) fn subtitles(
	time: Res<Time>,
	mut subs: ResMut<Subtitles>,
	mut text: Query<(&mut Text, &mut TextColor), With<SubtitleText>>
) {
	let Ok((mut t, mut c)) = text.single_mut() else { return };
	let Some((line, secs)) = subs.queue.front().cloned() else {
		if !t.0.is_empty() {
			t.0.clear();
		}
		return;
	};
	subs.shown += time.delta_secs();
	let fade = (subs.shown / 0.25).min(1.0).min(((secs - subs.shown) / 0.35).max(0.0));
	if t.0 != line {
		t.0 = line;
	}
	c.0 = TEXT.with_alpha(fade);
	if subs.shown >= secs {
		subs.queue.pop_front();
		subs.shown = 0.0;
	}
}

/// A scripted look: ease the camera toward a point, hold, give control back.
pub(super) fn look_at(
	time: Res<Time>,
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut controls: ResMut<Controls>
) {
	let Some((target, left)) = story.look else { return };
	let dt = time.delta_secs();
	let eye = player.pos + Vec3::Y * 1.62;
	let d = (target - eye).normalize_or_zero();
	let want_yaw = (-d.x).atan2(-d.z);
	let want_pitch = d.y.asin();
	let mut dy = want_yaw - player.yaw;
	dy = (dy + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
	let k = 1.0 - (-dt * 3.0).exp();
	player.yaw += dy * k;
	player.pitch += (want_pitch - player.pitch) * k;
	player.vel.x = 0.0;
	player.vel.z = 0.0;
	controls.frozen = true;
	let left = left - dt;
	if left <= 0.0 {
		story.look = None;
		if story.outcome == Outcome::Playing {
			controls.frozen = false;
		}
	} else {
		story.look = Some((target, left));
	}
}

/// R after the end: start a fresh run (relaunches the game with the same options).
pub(super) fn restart(
	keys: Res<ButtonInput<KeyCode>>,
	story: Res<Story>,
	mut menu: ResMut<crate::settings::Menu>
) {
	if story.outcome == Outcome::Playing
		|| story.ended < 0.5
		|| crate::spectate::active()
		|| !keys.just_pressed(KeyCode::KeyR)
	{
		return;
	}
	// (The story over: back to the menu, not the hospital again.)
	if crate::journey::on() && story.outcome == Outcome::Escaped {
		menu.to_title = true;
	}
	// A fresh run in the same window (settings.rs rebuilds the world).
	menu.restart = true;
}

/// Walking up to the caved-in staircase on the ground floor: say so, once a run.
pub(super) fn stairs_blocked(
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut said: Local<bool>
) {
	if story.outcome != Outcome::Playing || !story.been_inside {
		*said = false;
		return;
	}
	let p = player.pos;
	// In front of the rubble in the stairwell (x -18.3..-12.3, the mound is z < -2.4).
	if !*said && p.y < 1.5 && p.x > -18.4 && p.x < -12.2 && p.z > -5.5 && p.z < -1.0 {
		*said = true;
		story.seen_caved_stairs = true;
		subs.say(
			"Oh shit... the whole staircase came down. I can't get up this way.",
			4.0
		);
		subs.say("The lift, maybe. If I can get those doors open.", 3.0);
	}
}

/// At the edge of where you can go in the woods: a reason why, now and then.
pub(super) fn edge_of_woods(
	player: Res<Player>,
	eg: Res<crate::endgame::Endgame>,
	story: Res<Story>,
	mut subs: ResMut<Subtitles>,
	time: Res<Time>,
	mut wait: Local<f32>
) {
	*wait -= time.delta_secs();
	if crate::journey::away() || story.outcome != Outcome::Playing || *wait > 0.0 || eg.phase >= crate::endgame::Phase::Police {
		return;
	}
	if crate::outside::from_building(player.pos.x, player.pos.z) > 39.0 {
		*wait = 25.0;
		subs.say(
			"No. I'm not getting lost out here in the dark. The building's what I came for.",
			4.0
		);
	}
}
