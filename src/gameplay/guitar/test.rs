//! `--guitar-test`: walk up to the guitar, open the song list, then play the first
//! song with a bot that presses each lane key on the note (through the real input
//! path), turns on star power at x4, and saves screenshots to shots/guitar_*.png.
//! Logs the score, the mean hit error and how many notes were perfect.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{hiding_place, judge::NoteState, Guitar, Screen};
use crate::{player::Player, story::Story, Controls};

const KEYS: [KeyCode; 5] = [
	KeyCode::KeyA,
	KeyCode::KeyS,
	KeyCode::KeyD,
	KeyCode::KeyF,
	KeyCode::KeyG
];

#[derive(Default)]
pub struct Plan {
	shots:      u8,
	star_at:    Option<f32>,
	result_at:  Option<f32>,
	pressed:    bool,
	menu_since: Option<f32>
}

fn shot(
	commands: &mut Commands,
	name: &str
) {
	let _ = std::fs::create_dir_all("shots");
	commands
		.spawn(Screenshot::primary_window())
		.observe(save_to_disk(format!("shots/guitar_{name}.png")));
}

#[allow(clippy::too_many_arguments)]
pub fn run(
	mut commands: Commands,
	time: Res<Time>,
	mut keys: ResMut<ButtonInput<KeyCode>>,
	mut g: ResMut<Guitar>,
	mut controls: ResMut<Controls>,
	mut story: ResMut<Story>,
	mut player: ResMut<Player>,
	mut plan: Local<Plan>,
	mut exit: MessageWriter<AppExit>
) {
	let t = time.elapsed_secs();
	story.intro_done = true;
	story.intro_t = 10.0;
	if g.screen == Screen::Off {
		controls.locked = true;
	}
	for k in KEYS.iter().chain([&KeyCode::Enter, &KeyCode::Tab]) {
		keys.release(*k);
	}
	if t > 220.0 {
		warn!("guitar-test: timed out");
		exit.write(AppExit::Success);
		return;
	}
	match g.screen {
		Screen::Off => {
			// Stand two metres back, looking down at it.
			if t > 9.0 && plan.shots == 0 {
				let spot = hiding_place().1;
				player.set_spawn(Vec3::new(spot.x, spot.y, spot.z + 2.0), 0.0);
				player.pitch = -0.5;
			}
			if t > 14.0 && plan.shots == 0 {
				plan.shots = 1;
				shot(&mut commands, "prop");
			}
			if t > 16.0 && plan.shots == 1 {
				plan.shots = 2;
				g.screen = Screen::Menu;
				// `--guitar-test 4`: the fourth song.
				g.sel = std::env::args()
					.skip_while(|a| a != "--guitar-test")
					.nth(1)
					.and_then(|n| n.parse::<usize>().ok())
					.map_or(0, |n| n.clamp(1, super::chart::SONGS.len()) - 1);
				g.dirty = true;
			}
		}
		Screen::Menu => {
			let since = *plan.menu_since.get_or_insert(t);
			if t - since > 1.5 && plan.shots == 2 {
				plan.shots = 3;
				shot(&mut commands, "menu");
			}
			if t - since > 2.5 && !plan.pressed {
				plan.pressed = true;
				keys.press(KeyCode::Enter);
			}
		}
		Screen::Play => {
			let Some(run) = g.run.as_ref() else { return };
			let now = run.now + time.delta_secs();
			// The bot: press the lanes of the next note half a frame early.
			let lead = time.delta_secs() * 0.5;
			if let Some(i) = run.judge.state.iter().position(|s| *s == NoteState::Pending) {
				let n = run.judge.notes[i];
				if n.t - now <= lead {
					for (lane, k) in KEYS.iter().enumerate() {
						if n.mask & (1 << lane) != 0 {
							keys.press(*k);
						}
					}
				}
			}
			let first = run.judge.notes[0].t;
			if now > first + 6.0 && plan.shots == 3 {
				plan.shots = 4;
				shot(&mut commands, "highway");
			}
			if run.score.streak >= 30 && run.score.star >= 0.5 && !run.score.star_on && plan.star_at.is_none() {
				keys.press(KeyCode::Tab);
				plan.star_at = Some(t);
			}
			if let Some(at) = plan.star_at {
				if t - at > 1.0 && plan.shots == 4 {
					plan.shots = 5;
					shot(&mut commands, "star");
				}
			}
		}
		Screen::Result => {
			let at = *plan.result_at.get_or_insert(t);
			if t - at > 2.5 && plan.shots < 6 {
				plan.shots = 6;
				shot(&mut commands, "result");
				if let Some(r) = &g.run {
					info!(
						"guitar-test: passed={} score={} perfect={} good={} miss={} wrong={} best_streak={} mean_err_ms={:?} stars={}",
						r.passed,
						r.score.score,
						r.score.perfect,
						r.score.good,
						r.score.miss,
						r.score.overstrum,
						r.score.best,
						r.score.mean_error().map(|e| e * 1000.0),
						r.score.stars()
					);
				}
			}
			if t - at > 4.0 {
				exit.write(AppExit::Success);
			}
		}
	}
}
