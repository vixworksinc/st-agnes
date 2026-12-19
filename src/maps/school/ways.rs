//! The ways in and out. The front doors are chained until the police have them open; the
//! fire door's barred for good. Round the back, the bricks have come away between the music
//! room's windows: a gap just wide enough to squeeze through.

use bevy::render::mesh::VertexAttributeValues;

use super::{
	build::{deco, Hole, Kit},
	plan::{FIRE, FRONT, X0, Z},
	*
};
use crate::interact::{Action, Interactable};

/// The middle of the gap (x, in the back wall), and half the width and the height that's clear.
pub const GAP: f32 = 0.75;
const CLEAR: f32 = 0.48;
const HIGH: f32 = 2.1;
/// A course of the brick, and how high the gap's straight sides go.
const COURSE: f32 = 1.7 / 19.0;
const SIDES: f32 = 1.55;

/// What to leave out of the back wall.
pub fn gap() -> Hole {
	(GAP - CLEAR, GAP + CLEAR, 0.0, HIGH)
}

/// The front doors' collider.
#[derive(Resource)]
pub struct FrontDoors(pub usize);

/// A part of the front doors: where it is once they're open (none: the chain, gone).
#[derive(Component)]
pub(crate) struct Leaf(pub Option<Transform>);

pub fn build(
	b: &mut Builder,
	k: &Kit,
	rng: &mut Rng
) {
	gap_edges(b, k, rng);
	front(b, k);
	// The fire door, shut, a bar across it.
	b.solid(
		Vec3::new(X0 - 0.22, 0.0, FIRE.0),
		Vec3::new(X0 - 0.14, 2.4, FIRE.1),
		&k.band.handle
	);
	deco(
		b,
		Vec3::new(X0 - 0.12, 1.0, FIRE.0 + 0.1),
		Vec3::new(X0 - 0.04, 1.07, FIRE.1 - 0.1),
		&k.steel
	);
}

/// The broken edge: every course stops somewhere else, and what came out lies about.
fn gap_edges(
	b: &mut Builder,
	k: &Kit,
	rng: &mut Rng
) {
	let boxed = |min: Vec3, max: Vec3, tile: f32| {
		let mid = (min + max) * 0.5;
		let mut m = crate::world::box_mesh(max - min, mid, 1.0 / tile);
		if let Some(VertexAttributeValues::Float32x4(t)) = m.attribute_mut(Mesh::ATTRIBUTE_TANGENT) {
			t.iter_mut().for_each(|t| t[3] = -t[3]);
		}
		m.translated_by(mid)
	};
	let add = |to: &mut Option<Mesh>, m: Mesh| match to {
		Some(o) => {
			let _ = o.merge(&m);
		}
		None => *to = Some(m)
	};
	let (mut brick, mut white) = (None, None);
	for i in 0..(HIGH / COURSE).ceil() as usize {
		let (y0, y1) = (i as f32 * COURSE, ((i + 1) as f32 * COURSE).min(HIGH));
		let up = ((y0 - SIDES) / (HIGH - SIDES - 0.08)).clamp(0.0, 1.0);
		let arch = (1.0 - up * up).sqrt();
		for side in [-1.0f32, 1.0] {
			// Every other course sticks out further.
			let half = 0.33 + if i % 2 == 0 { 0.0 } else { 0.07 } + rng.range(-0.03, 0.05);
			let edge = half * arch;
			let x = |v: f32| GAP + side * v;
			let (lo, hi) = (x(edge).min(x(CLEAR)), x(edge).max(x(CLEAR)));
			if hi - lo > 0.005 {
				let face = Z + 0.3 + rng.range(-0.025, 0.012);
				add(
					&mut brick,
					boxed(Vec3::new(lo, y0, Z + 0.1), Vec3::new(hi, y1, face), k.brick.tile)
				);
			}
			// (The plaster's fallen further back.)
			let back = (edge + 0.06).min(CLEAR);
			let (lo, hi) = (x(back).min(x(CLEAR)), x(back).max(x(CLEAR)));
			if hi - lo > 0.005 {
				add(
					&mut white,
					boxed(Vec3::new(lo, y0, Z), Vec3::new(hi, y1, Z + 0.1), k.white.tile)
				);
			}
		}
	}
	// The bricks that were in it, out in the grass and in on the floor: never in the way.
	for _ in 0..46 {
		let (x, z) = if rng.range(0.0, 1.0) < 0.75 {
			(GAP + rng.range(-1.3, 1.3), Z + rng.range(0.35, 1.7))
		} else {
			(GAP + rng.range(-0.8, 0.8), Z - rng.range(0.1, 0.9))
		};
		let size = Vec3::new(rng.range(0.1, 0.215), 0.065, 0.1);
		let turn = Quat::from_rotation_y(rng.range(0.0, 6.28)) * Quat::from_rotation_z(rng.range(-0.25, 0.25));
		let off = Vec3::new(rng.range(0.0, 1.0), rng.range(0.0, 1.0), 0.0);
		let m = crate::world::box_mesh(size, off, 1.0 / k.brick.tile);
		let y = if z > Z { rng.range(0.02, 0.05) } else { 0.035 };
		add(&mut brick, m.rotated_by(turn).translated_by(Vec3::new(x, y, z)));
	}
	for (m, mat) in [(brick, &k.brick), (white, &k.white)] {
		if let Some(m) = m {
			b.deco(m, &mat.handle, Transform::default());
		}
	}
	// Something's still on in there: it shows through from the yard.
	b.commands.spawn((
		PointLight {
			color: Color::srgb(1.0, 0.76, 0.48),
			intensity: 26_000.0,
			range: 7.0,
			shadows_enabled: true,
			..default()
		},
		Transform::from_xyz(GAP + 0.3, 1.7, Z - 1.3)
	));
}

fn front(
	b: &mut Builder,
	k: &Kit
) {
	let (x0, x1) = FRONT;
	let col = b.colliders.len();
	b.invisible(Vec3::new(x0, 0.0, -Z - 0.25), Vec3::new(x1, 2.6, -Z - 0.15));
	b.commands.insert_resource(FrontDoors(col));
	for (x, turn, s) in [(x0 + 0.04, 1.25f32, 1.0f32), (x1 - 0.04, -0.35, -1.0)] {
		// (Once they're open: one wide, one only ajar.)
		let out = Vec3::new(turn.cos() * turn.signum(), 0.0, -turn.abs().sin()) * 0.72;
		let open =
			Transform::from_translation(Vec3::new(x, 1.28, -Z - 0.2) + out).with_rotation(Quat::from_rotation_y(turn));
		let leaf = b.piece(
			Vec3::new(x + s * 0.725, 1.28, -Z - 0.2),
			Vec3::new(1.44, 2.5, 0.05),
			Quat::IDENTITY,
			&k.band,
			Vec3::ZERO
		);
		b.commands.entity(leaf).insert(Leaf(Some(open)));
	}
	// Pull handles, and the chain through them.
	let mid = (x0 + x1) * 0.5;
	for x in [mid - 0.16, mid + 0.16] {
		let h = b.deco(
			Cuboid::new(0.03, 0.42, 0.03).into(),
			&k.steel,
			Transform::from_xyz(x, 1.15, -Z - 0.28)
		);
		b.commands.entity(h).insert(Leaf(None));
	}
	for i in 0..11 {
		let a = i as f32 / 10.0 * 2.0 - 1.0;
		let turn = Quat::from_rotation_z(a * 0.5) * Quat::from_rotation_x(if i % 2 == 0 { 0.0 } else { 1.57 });
		let link = b.deco(
			Torus::new(0.014, 0.026).into(),
			&k.steel,
			Transform::from_xyz(mid + a * 0.18, 1.1 + a * a * 0.07, -Z - 0.305).with_rotation(turn)
		);
		b.commands.entity(link).insert(Leaf(None));
	}
	b.commands.spawn((
		Transform::default(),
		Leaf(None),
		Interactable {
			prompt: "Try the doors".into(),
			bounds: Aabb::new(Vec3::new(x0, 0.0, -Z - 0.35), Vec3::new(x1, 2.6, -Z - 0.1)),
			action: Action::Story(crate::story::StoryAction::TryDoor)
		}
	));
}

/// The police come: the chain's off and the doors are open.
pub(crate) fn doors(
	mut commands: Commands,
	eg: Res<crate::endgame::Endgame>,
	front: Option<Res<FrontDoors>>,
	mut cols: ResMut<Colliders>,
	mut leaves: Query<(Entity, &Leaf, &mut Transform)>
) {
	let Some(front) = front else { return };
	if eg.phase != crate::endgame::Phase::Police {
		return;
	}
	if let Some(c) = cols.0.get_mut(front.0) {
		*c = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
	}
	commands.remove_resource::<FrontDoors>();
	for (e, l, mut t) in &mut leaves {
		match l.0 {
			Some(open) => *t = open,
			None => commands.entity(e).despawn()
		}
	}
}

/// Sideways through the gap: no running. And seeing it for the first time.
pub(super) fn squeeze(
	player: Res<Player>,
	story: Res<Story>,
	mut controls: ResMut<crate::Controls>,
	mut subs: ResMut<Subtitles>,
	mut was: Local<(bool, bool)>
) {
	let p = player.pos;
	let (ref mut said, ref mut tight) = *was;
	let near = (p.x - GAP).abs() < 5.0 && p.z > Z && p.z < Z + 7.0 && p.y < 2.0;
	if !near {
		// (A new run sees it afresh.)
		*said &= story.been_inside;
	} else if !*said && !story.been_inside && story.intro_done {
		*said = true;
		subs.say("The wall's come down there. I could just about squeeze through.", 3.4);
	}
	let now = (p.x - GAP).abs() < 0.8 && (p.z - Z - 0.15).abs() < 0.75 && p.y < 2.0;
	if now != *tight {
		*tight = now;
		controls.walk_only = now;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_gap_is_between_the_windows_and_wide_enough() {
		let g = gap();
		assert!(g.1 - g.0 > 0.8 && g.3 > 1.9);
		let music = super::super::plan::rooms()
			.into_iter()
			.find(|r| r.name == "Music room")
			.unwrap();
		assert!(music.side > 0.0 && music.floor == 0);
		for w in super::super::build::windows(music.x0, music.x1, 0.0) {
			assert!(w.1 < g.0 - 0.1 || w.0 > g.1 + 0.1, "through the window at {w:?}");
		}
	}
}
