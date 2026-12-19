//! The night-shift... well, afternoon-shift security guard.
//!
//! He walks the building on his own along a graph of waypoints (every floor,
//! up and down the stairs), torch in hand. The torch dies every minute or so,
//! and he walks back to the security office for fresh batteries. Loud noises
//! (a window breaking, a camera shutter close by) bring him over to look.
//!
//! He sees in a wide cone (peripheral vision included), much further with his
//! torch on. Stay in his sight for three seconds and he calls the police.

use std::{collections::VecDeque, f32::consts::PI};

use bevy::{pbr::VolumetricLight, prelude::*};

use crate::{
	characters::{
		gait::{self, Gait, Mood},
		Joint
	},
	player::{Player, WorldCamera},
	story::{Detection, Noise, Outcome, Story, DETECT_LIMIT},
	textures::Rng,
	world::{Aabb, Colliders, MapChoice}
};

mod acting;
mod alert_test;
mod ambush;
pub mod dread;
mod dread_fx;
mod gait_test;
mod nav;
mod orders;
mod spawn;
mod think;
mod vision;
mod walk;

use crate::maps::extension::LEVEL;

use ambush::ambush;
use nav::wrap;
pub use nav::NavGraph;
use orders::orders;
pub use orders::{Order, ORDERS};
pub use spawn::new_guard;
use spawn::spawn_guard;
pub use think::hears;
use think::think;
use vision::vision;
use walk::walk;

pub struct GuardPlugin;

/// The guard stops dead while the game is paused (the cursor is free), so he
/// can't walk up and take you down behind the pause menu. Not when hosting a game
/// with others in it: they're still playing (and he leaves the paused host be).
fn live(
	controls: Res<crate::Controls>,
	net: Res<crate::net::Net>
) -> bool {
	controls.locked
		|| (crate::net::is_host() && !net.remotes.is_empty())
		|| std::env::args().any(|a| a == "--shots" || a == "--tackle-test" || a == "--ambush-test")
}

impl Plugin for GuardPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<dread_fx::Dread>()
			.add_event::<dread_fx::DreadCue>()
			.add_systems(Startup, dread_fx::setup)
			.add_systems(
				Update,
				(
					dread_fx::sense,
					dread_fx::layers,
					dread_fx::cues,
					dread_fx::figure,
					dread_fx::follow_steps
				)
					.chain()
					.run_if(crate::world::haunted)
			)
			.add_systems(
				PostUpdate,
				(dread_fx::tilt, dread_fx::torch)
					.before(bevy::transform::TransformSystem::TransformPropagate)
					.run_if(crate::world::haunted)
			)
			.add_systems(
				Update,
				(
					spawn_guard,
					(ambush, think, walk, vision)
						.chain()
						.run_if(live)
						.run_if(crate::net::not_client),
					orders.run_if(crate::net::not_client),
					animate.after(acting::acting).after(vision)
				)
					.run_if(|m: Res<crate::world::MapChoice>| matches!(*m, crate::world::MapChoice::Abandoned | crate::world::MapChoice::Mall))
			);
		app.add_systems(
			Update,
			acting::acting
				.after(walk)
				.before(crate::maps::school::tallman::walk)
				.run_if(crate::world::haunted)
		);
		if std::env::args().any(|a| a == "--struggle-test" || a == "--witness-test" || a == "--tackle-test") {
			app.add_systems(Last, upright);
		}
		if alert_test::testing() {
			app.add_systems(Update, alert_test::test.before(think));
		}
		if gait_test::testing() {
			app.add_systems(Update, gait_test::test.after(walk).before(animate));
		}
	}
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
	Patrol,
	/// Standing still, looking around.
	Pause(f32),
	/// Torch is dead: heading back to the office.
	ToOffice,
	/// Swapping the batteries.
	Changing(f32),
	/// Walking to a noise or where he last saw you.
	Investigate,
	/// Searching the spot.
	Search(f32),
	/// You're in sight: he stops and stares.
	Watching,
	/// He's seen you: running you down.
	Chase,
	/// Lunging at you (seconds since).
	Tackle(f32)
}

/// How many of them there are in the building.
pub const COUNT: usize = 3;
/// Who keeps to which floor (as the map numbers them): the first goes all over the building, the
/// others have 2 and 6.
const POSTS: [Option<i32>; COUNT] = [None, Some(2), Some(6)];
/// At the mall: one for the ground floor, one for the top.
const MALL_POSTS: [Option<i32>; COUNT] = [None, Some(0), Some(2)];

fn posts() -> [Option<i32>; COUNT] {
	if crate::world::mall() { MALL_POSTS } else { POSTS }
}

/// The one who has you, or is nearest to having you.
pub fn yours<G: std::ops::Deref<Target = Guard>>(
	guards: impl Iterator<Item = G>,
	you: Vec3
) -> Option<G> {
	let far = |g: &Guard| {
		g.pos.distance(you)
			- if g.hang || g.pinning {
				1000.0
			} else if matches!(g.mode, Mode::Tackle(_)) {
				3.0
			} else {
				0.0
			}
	};
	guards.min_by(|a, b| far(&**a).total_cmp(&far(&**b)))
}

/// The nearest to you by ear: a floor between you counts for a lot.
pub fn nearest<'a>(
	guards: impl Iterator<Item = &'a Guard>,
	you: Vec3
) -> Option<&'a Guard> {
	let far = |g: &Guard| g.pos.distance(you) + (g.pos.y - you.y).abs() * 3.0;
	guards.min_by(|a, b| far(a).total_cmp(&far(b)))
}

#[derive(Component)]
pub struct Guard {
	/// Which of them he is, 0 to 2 (the same on everyone's machine).
	pub id:          u8,
	/// The floor he keeps to, if he has one.
	post:            Option<i32>,
	/// How far he's noticed whoever he's looking at.
	eyes:            Detection,
	/// Out of the building (the others, while one runs you down at the end).
	pub gone:        bool,
	/// Where he's to walk to when his waypoints run out: they don't reach into every
	/// corner. And whether he's off them, so he goes back the way he came.
	errand:          Option<Vec3>,
	strayed:         bool,
	pub pos:         Vec3,
	pub yaw:         f32,
	pub mode:        Mode,
	pub at:              usize,
	pub path:            VecDeque<usize>,
	battery:         f32,
	pub light_on:    bool,
	look:            f32,
	last_seen:       Option<Vec3>,
	/// Your velocity when he last saw you (to guess where you ran).
	last_vel:        Vec3,
	lost_for:        f32,
	/// Seconds left of being on edge after an alarm: faster, sharper, searching.
	hunt:            f32,
	/// Dazed after you threw him off: he stands there for this long.
	pub stun:        f32,
	/// Whether he can see you this frame.
	pub sees:        bool,
	sweep:           f32,
	/// Where he (and his torch) are looking: his heading plus the sweep.
	pub look_yaw:      f32,
	/// Seconds left of keeping to the upper floors (unless something draws him down).
	calm:            f32,
	rng:             Rng,
	/// The ambush after the last file: running you down along your own path.
	pub ambush:      bool,
	/// Mod menu: stood still where he is / sees no one.
	pub held:        bool,
	/// Pinning you in a struggle (struggle.rs moves him): he doesn't walk meanwhile.
	/// Hanging head-first through the lift car's roof hatch (lift/stuck.rs).
	pub hang:        bool,
	pub pinning:     bool,
	/// How far under your feet his are, to bring his face down to yours in a struggle.
	pub sunk:        f32,
	pub blind:       bool,
	/// Where you went since (and how fast you were going there).
	trail:           VecDeque<(Vec3, f32)>,
	/// A floor he's leaving alone, and for how many more seconds.
	keep_off:        [f32; crate::maps::extension::FLOORS],
	/// On his way to a filing cabinet he heard opened.
	called:          bool,
	/// Where he's seen or heard you before, and how fresh it is (1 down to 0 over
	/// a few minutes): on his rounds he goes back to look.
	memory:          Vec<(Vec3, f32)>,
	/// Rooms just searched, so a hunt moves on instead of going round in circles.
	searched:        VecDeque<usize>,
	/// After giving up on you: when he'll quietly come back to check, and where.
	recheck:         Option<(f32, Vec3)>,
	/// What he's acting out instead of walking (guests are told), and what it comes from.
	pub act:         crate::characters::clips::Act,
	killing:         Option<acting::Killing>,
	/// Seconds into this daze; and whether it's only getting his breath back.
	stunned:         f32,
	winded:          bool
}

impl Guard {
	/// Note a place you were (merging with one he already remembers nearby).
	fn remember(
		&mut self,
		p: Vec3
	) {
		if let Some(m) = self.memory.iter_mut().find(|(q, _)| q.distance(p) < 6.0) {
			m.0 = m.0.lerp(p, 0.3);
			m.1 = 1.0;
		} else {
			if self.memory.len() >= 8 {
				let weakest = self
					.memory
					.iter()
					.enumerate()
					.min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
					.map(|(i, _)| i)
					.unwrap_or(0);
				self.memory.swap_remove(weakest);
			}
			self.memory.push((p, 1.0));
		}
	}
}

#[derive(Component)]
struct GuardTorch;

const WALK: f32 = 1.35;
const HURRY: f32 = 2.4;
/// Coming for a cabinet: a run, if not flat out.
const CALLED: f32 = 4.2;
/// How long he leaves a floor alone once someone comes to it.
const KEEP_OFF: f32 = 45.0;
/// Flat out after you: slower than your sprint, quicker than your walk.
const RUN: f32 = 5.4;
const EYE: f32 = 1.98;
/// A set of batteries lasts a minute.
const BATTERY: (f32, f32) = (60.0, 60.0);
/// How long he keeps to the upper floors at the start.
const UPSTAIRS_FOR: f32 = 60.0;
/// The ambush: just under your sprint, so stopping (or fumbling a ladder) is fatal.
const AMBUSH_RUN: f32 = 6.3;
/// What he sees to either side of where he's looking (radians): you on your feet; and you
/// crouched, when it's only what his torch is on.
const HALF_FOV: f32 = 0.85;
const BEAM: f32 = 0.5;

/// In the tests: says so if he's ever tipped over or standing in the floor.
fn upright(
	time: Res<Time>,
	cols: Option<Res<Colliders>>,
	guards: Query<(&Guard, &Transform)>,
	mut worst: Local<(f32, f32, f32)>
) {
	let (Some(cols), Ok((g, t))) = (cols, guards.single()) else { return };
	if g.hang || g.pinning {
		return;
	}
	let tip = (t.rotation * Vec3::Y).angle_between(Vec3::Y).to_degrees();
	let from = t.translation + Vec3::Y * 1.2;
	// (Not the door frame he's walking through.)
	let solid = cols.0.iter().filter(|b| !b.contains(from));
	let down = solid.filter_map(|b| b.ray(from, Vec3::NEG_Y)).fold(f32::MAX, f32::min);
	let deep = 1.2 - down;
	worst.0 = worst.0.max(tip);
	worst.1 = worst.1.max(deep);
	worst.2 += time.delta_secs();
	if tip > 30.0 || deep > 0.35 {
		warn!("guard-watch: BAD tipped {tip:.0} deg, {deep:.2} m into the floor ({:?}, stun {:.1})", g.mode, g.stun);
	}
	if worst.2 > 2.0 {
		info!("guard-watch: worst of 2 s: tipped {:.0} deg, {:.2} m deep", worst.0, worst.1);
		*worst = default();
	}
}

/// His body: the captured walk (`characters::gait`), from how far he has really moved, so
/// it runs the same on a co-op guest, whose guard is only told where to be.
fn animate(
	time: Res<Time>,
	story: Res<Story>,
	player: Res<Player>,
	parts: Query<&Children>,
	mut guards: Query<(Entity, &Guard, &Transform, &mut Gait), Without<Joint>>,
	mut joints: Query<(&Joint, &mut Transform), (Without<crate::backrooms::StalkerJoint>, Without<acting::Baton>)>,
	mut baton: Query<(&mut Transform, &mut Visibility, &ChildOf), (With<acting::Baton>, Without<Guard>, Without<GuardTorch>)>,
	mut torch: Query<(&mut Visibility, &ChildOf), With<GuardTorch>>
) {
	for (e, g, at, mut gait) in &mut guards {
	let has_you = story.struggle.is_some() && matches!(g.mode, Mode::Tackle(_)) && g.pos.distance(player.pos) < 4.0;
	let mood = if g.pinning || g.hang || has_you {
		Mood::Still
	} else if g.stun > 0.0 && g.winded {
		Mood::Dazed
	} else if matches!(g.mode, Mode::Search(_) | Mode::Pause(_)) {
		Mood::Searching
	} else {
		Mood::Normal
	};
	gait.step(at.translation, time.delta_secs(), mood);
	gait.act(g.act, time.delta_secs());
	let pose = gait.pose(wrap(g.look_yaw - g.yaw));
	for part in parts.iter_descendants(e) {
		if let Ok((j, mut t)) = joints.get_mut(part) {
			gait::apply(&pose, j, &mut t);
		}
	}
	let his = baton.iter_mut().find(|(_, _, of)| of.parent() == e);
	let light = torch.iter_mut().find(|(_, of)| of.parent() == e);
	if let (Some((mut b, mut v, _)), Some((mut l, _))) = (his, light) {
		// (`vision` sees to his torch, but not on a guest.)
		if crate::net::is_client() {
			*l = if g.light_on { Visibility::Inherited } else { Visibility::Hidden };
		}
		acting::hold(&mut b, &mut v, &mut l, &pose, g.act);
		// Over your body it would only shine in the lens.
		// And too far off to be seen, it would still cost its shadows.
		let far = (g.pos.y - player.pos.y).abs() > LEVEL * 1.6 || g.pos.distance(player.pos) > 75.0;
		if story.tackled && g.pos.distance(player.pos) < 5.0 || far {
			*l = Visibility::Hidden;
		}
	}
	}
}
