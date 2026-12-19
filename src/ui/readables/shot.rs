//! `--readables-shot`: opens a newspaper, a book spread, a photograph, an X-ray and
//! a backrooms flyer, then stands in front of a pinned note, a desk paper and a
//! floor paper with the torch on. Screenshots go to `shots/readables_*.png`.

use bevy::{
	app::AppExit,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot}
};

use super::{
	catalogue::Surface,
	nav::PageNav,
	reader::{Open, Reader},
	Library, Scatter
};
use crate::{
	player::Player,
	story::Story,
	viewmodel::{Flashlight, FlashlightState},
	Controls
};

/// One shot: what to do, how many frames to wait, the file name.
enum Step {
	Read(&'static str, usize),
	Stand(&'static str)
}

const STEPS: &[(Step, &str)] = &[
	(Step::Read("morning_paper_94", 0), "newspaper"),
	(Step::Read("morning_paper_94", 1), "newspaper2"),
	(Step::Read("mkultra_lab_notes", 0), "book_spread1"),
	(Step::Read("mkultra_lab_notes", 2), "book_spread2"),
	(Step::Read("figure_door_photo", 0), "photo"),
	(Step::Read("xray_ribcage", 0), "xray"),
	(Step::Read("monitor_sticky", 0), "monitor_note"),
	(Step::Read("br_missing_you", 0), "flyer"),
	(Step::Read("visitors_book", 0), "ledger"),
	(Step::Stand("porters_rota"), "pinned_note"),
	(Step::Stand("pharmacy_orders"), "desk_paper"),
	(Step::Stand("ward_c_pencil"), "floor_paper"),
	(Step::Stand("staff_rota_poster"), "poster_wall")
];

#[allow(clippy::too_many_arguments)]
pub fn run(
	mut commands: Commands,
	scatter: Res<Scatter>,
	lib: Res<Library>,
	mut reader: ResMut<Reader>,
	mut player: ResMut<Player>,
	mut controls: ResMut<Controls>,
	mut story: ResMut<Story>,
	mut torch: ResMut<FlashlightState>,
	mut beam: Query<&mut Visibility, With<Flashlight>>,
	mut state: Local<(usize, u32)>,
	mut exit: MessageWriter<AppExit>
) {
	controls.locked = true;
	story.intro_done = true;
	let _ = std::fs::create_dir_all("shots");
	if !scatter.done() {
		return;
	}
	state.1 += 1;
	let (i, frames) = (state.0, state.1);
	if i >= STEPS.len() {
		if frames > 30 {
			exit.write(AppExit::Success);
		}
		return;
	}
	let (step, name) = &STEPS[i];
	match step {
		Step::Read(id, page) => {
			if frames == 1 {
				let Some(idx) = lib.0.find(id) else {
					error!("readables-shot: no '{id}'");
					state.0 += 1;
					state.1 = 0;
					return;
				};
				let r = &lib.0.items[idx];
				let mut nav = PageNav::new(r.pages.len(), r.kind.spread());
				while nav.cur < *page && nav.next() {}
				reader.name = "Dana".into();
				reader.open = Some(Open { index: idx, nav });
				reader.mark_dirty();
			}
		}
		Step::Stand(id) => {
			if frames == 1 {
				reader.open = None;
				reader.mark_dirty();
				torch.on = true;
				for mut v in &mut beam {
					*v = Visibility::Inherited;
				}
				let Some(idx) = lib.0.find(id) else {
					state.0 += 1;
					state.1 = 0;
					return;
				};
				let Some(p) = scatter.plan.iter().find(|p| p.index == idx) else {
					error!("readables-shot: '{id}' was not placed");
					state.0 += 1;
					state.1 = 0;
					return;
				};
				info!("readables-shot: {id} at {:?} on {:?} in {}", p.pos, p.surface, p.room);
				let eye = 1.65;
				let (feet, yaw, pitch) = match p.surface {
					Surface::Wall => {
						let n = p.normal();
						let dist = 1.3;
						let f = Vec3::new(p.pos.x + n.x * dist, p.floor_y, p.pos.z + n.z * dist);
						(f, n.x.atan2(n.z), ((p.pos.y - (f.y + eye)) / dist).atan())
					}
					_ => {
						// Stand a step away and look down at it.
						let dist = 1.2;
						let f = Vec3::new(p.pos.x + dist * p.yaw.sin(), p.floor_y, p.pos.z + dist * p.yaw.cos());
						let to = Vec3::new(p.pos.x - f.x, 0.0, p.pos.z - f.z);
						(f, (-to.x).atan2(-to.z), ((p.pos.y - (f.y + eye)) / dist).atan())
					}
				};
				player.set_spawn(feet, yaw);
				player.pitch = pitch;
			}
		}
	}
	let settle = match step {
		Step::Read(..) => 30,
		Step::Stand(_) => 70
	};
	if frames == settle {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(format!("shots/readables_{name}.png")));
	}
	if frames > settle + 4 {
		state.0 += 1;
		state.1 = 0;
	}
}
