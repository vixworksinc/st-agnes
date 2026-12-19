//! Whoever came looking before you. They're on the floor under one of the pages (the same one
//! for the whole team), so you can't have all eight without kneeling in it: when the police
//! come (`endgame`), that's what they see.

use bevy::{prelude::*, camera::visibility::RenderLayers};

use super::dress::Loose;
use crate::{
	characters::clips::{self, DEATH_SECS},
	customize::{
		schema::{Appearance, Slot},
		skeleton::Dims
	},
	player::Player,
	slender::Slender,
	story::{Outcome, Story, Subtitles},
	textures::Rng,
	world::Aabb
};

/// The page they're under, and how far you've got with them.
#[derive(Component)]
pub struct Dead {
	pub page: usize,
	seen:     bool,
	bloody:   bool
}

fn look() -> Appearance {
	let mut a = Appearance::default();
	let mut set = |s: Slot, style: u8, c: [f32; 3]| {
		let p = &mut a.clothing[s as usize];
		p.style = style;
		p.primary = c;
		p.secondary = c.map(|v| v * 0.6);
		p.wear = 0.7;
	};
	set(Slot::Jacket, 0, [0.3, 0.3, 0.3]);
	set(Slot::Shirt, 1, [0.46, 0.5, 0.52]);
	set(Slot::Trousers, 1, [0.2, 0.18, 0.14]);
	set(Slot::Shoes, 1, [0.1, 0.08, 0.07]);
	set(Slot::Gloves, 0, [0.0; 3]);
	a.skin.blood = 1.0;
	a
}

/// Where they'd have to have been standing, and facing, to lie clear of everything by one of `pages`.
fn place(
	cols: &[Aabb],
	pages: &[(usize, Vec3, Vec3)],
	d: &Dims,
	rng: &mut Rng
) -> Option<(usize, Vec3, f32)> {
	let end = clips::dying(DEATH_SECS);
	let first = rng.below(pages.len().max(1));
	for k in 0..pages.len() {
		let (n, at, normal) = pages[(first + k) % pages.len()];
		// (`at` is 1.5 m up the wall.)
		let floor = at.y - 1.5;
		let turn = rng.range(0.0, std::f32::consts::TAU);
		for i in 0..96 {
			let yaw = turn + i as f32 * 0.65;
			let out = [1.0, 1.25, 1.5][i % 3];
			let under = Vec3::new(at.x, floor, at.z) + normal * out;
			let parts = crate::body::dying(&end, Vec3::ZERO, yaw, d);
			let mid = parts.iter().map(|(_, t)| t.translation).sum::<Vec3>() / parts.len() as f32;
			let feet = under - Vec3::new(mid.x, 0.0, mid.z);
			let clear = parts.iter().all(|(_, t)| {
				let p = feet + t.translation;
				let (lo, hi) = (Vec3::new(p.x - 0.14, floor + 0.08, p.z - 0.14), Vec3::new(p.x + 0.14, floor + 0.5, p.z + 0.14));
				!cols.iter().any(|c| c.min.cmplt(hi).all() && c.max.cmpgt(lo).all())
			});
			if clear {
				return Some((n, feet, yaw));
			}
		}
	}
	None
}

pub fn spawn(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	cols: &[Aabb],
	pages: &[(usize, Vec3, Vec3)],
	rng: &mut Rng
) {
	let look = look();
	let d = Dims::from(&look);
	let Some((page, feet, yaw)) = place(cols, pages, &d, rng) else {
		error!("school: nowhere by a page for the body");
		return;
	};
	let end = clips::dying(DEATH_SECS);
	let parts = crate::body::dying(&end, feet, yaw, &d);
	for (part, e) in crate::customize::spawn_figure(commands, meshes, mats, &look, RenderLayers::layer(0)) {
		if let Some((_, t)) = parts.iter().find(|(p, _)| *p == part) {
			commands.entity(e).insert((*t, Loose));
		} else {
			commands.entity(e).despawn();
		}
	}
	let (neck, _) = crate::body::throat(&end, feet, yaw, &d);
	let at = Vec3::new(neck.translation.x, feet.y, neck.translation.z);
	let (_, wall, normal) = pages.iter().find(|p| p.0 == page).copied().unwrap_or((page, at, Vec3::Z));
	crate::blood::scene(commands, meshes, mats, at, wall, normal, yaw);
	info!("school: somebody's dead under page {page} at {at:.1}");
	commands.spawn((Dead { page, seen: false, bloody: false }, Transform::from_translation(at)));
}

/// What you say when you find them, and when you've had to reach over them.
pub fn found(
	player: Res<Player>,
	slender: Res<Slender>,
	story: Res<Story>,
	mut subs: ResMut<Subtitles>,
	mut dead: Query<(&mut Dead, &Transform)>
) {
	if story.outcome != Outcome::Playing {
		return;
	}
	for (mut d, t) in &mut dead {
		let near = (player.pos - t.translation).length();
		if !d.seen && near < 3.2 && player.hide.is_none() {
			d.seen = true;
			subs.say("Oh God. Oh God, there's somebody on the floor. They're dead.", 3.6);
		}
		if !d.bloody && slender.got[d.page] {
			d.bloody = true;
			if near < 5.0 {
				subs.say("It's on my hands. It's all over me. Don't look at it. Keep going.", 4.0);
			}
		}
	}
}
