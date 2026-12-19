//! The floor that isn't on any sign. The stairs go on past the top one, up to a clean white
//! corridor that has no business being there, and at the end of it a dark room full of empty
//! desks. Put the light on and the desks aren't empty: twenty people with nothing to them
//! but their outline, sat down, looking at you. Then they get up.
//!
//! They chase whoever's nearest back down the stairs, shoving anyone they catch, and never
//! do worse. At the foot of the stairs they stop, and look, and they're gone. It happens once.
//!
//! In co-op everyone runs their own copy of the crowd from the moment the light goes on
//! (`Shared::TopLights`): it harms nobody, so it needn't match to the centimetre.

use bevy::prelude::*;

use crate::{
	characters::{
		gait::{self, Gait, Mood},
		Joint
	},
	interact::{Action, Interactable},
	maps::extension::{FLOORS, LEVEL},
	player::Player,
	story::{Outcome, Story, StoryAction},
	textures::Rng,
	world::{Aabb, Colliders, MapChoice}
};

mod build;
mod crowd;
mod sound;
#[cfg(test)]
mod tests;

/// The floor's height.
pub const TOP: f32 = FLOORS as f32 * LEVEL;

pub struct SeveredPlugin;

impl Plugin for SeveredPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(
			Update,
			(
				build::build,
				(switch, crowd::crowd, crowd::pose, lights, sound::play)
					.chain()
					.after(crate::interact::interact)
					.run_if(resource_exists::<Floor>)
			)
				.run_if(resource_equals(MapChoice::Abandoned))
		)
		.add_systems(Update, test.run_if(|| std::env::args().any(|a| a == "--severed-test")))
		.add_systems(Update, net_test.run_if(|| std::env::args().any(|a| a == "--net-join")));
	}
}

/// How far things have got up there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
	/// Dark, and the chairs empty.
	Dark,
	/// The light's on: they sit and look, then get up.
	Seen,
	/// After you.
	Chase,
	/// Stopped dead, looking.
	Stopped,
	/// Never there.
	Gone
}

#[derive(Resource)]
pub struct Floor {
	pub stage: Stage,
	/// Seconds into the stage.
	t:         f32,
	/// Seconds they've been at the foot of the stairs.
	below:     f32,
	/// The lights in the room, in the order they come on, and their panels.
	room:      Vec<(Vec<Entity>, Handle<StandardMaterial>)>,
	/// The corridor's.
	hall:      (Vec<Entity>, Handle<StandardMaterial>),
	/// The white of the room's walls, and the corridor's: they brighten with the lights.
	white:     (Handle<StandardMaterial>, Handle<StandardMaterial>),
	switch:    Entity,
	desks:     Vec<Aabb>,
	sounds:    sound::Sounds
}

impl Floor {
	/// Has the light been put on? (For the others in a co-op game.)
	pub fn lit(&self) -> bool {
		self.stage != Stage::Dark
	}

	fn go(
		&mut self,
		stage: Stage
	) {
		info!("severed: {stage:?}");
		self.stage = stage;
		self.t = 0.0;
	}
}

/// Seconds they sit and look; and then how long they take to stand.
const STARE: f32 = 3.4;
const RISE: f32 = 1.5;
/// Seconds between one bank of lights and the next.
const BANK: f32 = 0.28;
/// How long they're at the foot of the stairs before they stop; and the longest they chase.
const BELOW: f32 = 5.0;
const LONGEST: f32 = 45.0;
/// How long they stand there at the end.
const STAND: f32 = 2.4;

/// The light switch.
fn switch(
	mut commands: Commands,
	mut events: MessageReader<StoryAction>,
	mut floor: ResMut<Floor>
) {
	for ev in events.read() {
		if !matches!(ev.split().0, StoryAction::TopLights) || floor.stage != Stage::Dark {
			continue;
		}
		commands.entity(floor.switch).remove::<Interactable>();
		floor.go(Stage::Seen);
	}
}

/// The lights: the room's a bank at a time from the back, everything out at the end.
fn lights(
	time: Res<Time>,
	floor: Res<Floor>,
	mut lamps: Query<&mut Visibility, With<SpotLight>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut was: Local<Vec<bool>>
) {
	let t = floor.t;
	let mut want: Vec<bool> = (0..floor.room.len())
		.map(|i| match floor.stage {
			Stage::Dark | Stage::Gone => false,
			Stage::Seen => {
				// Each stutters as it strikes.
				let since = t - i as f32 * BANK;
				since > 0.16 || (0.0..0.06).contains(&since)
			}
			_ => true
		})
		.collect();
	// The corridor is always lit, until they go.
	want.push(match floor.stage {
		Stage::Gone => false,
		Stage::Stopped => t < STAND - 0.5 || (time.elapsed_secs() * 14.0).sin() > 0.0,
		_ => true
	});
	if *was == want {
		return;
	}
	for (i, on) in want.iter().enumerate() {
		if was.get(i) == Some(on) {
			continue;
		}
		let (lamp, panel) = floor.room.get(i).unwrap_or(&floor.hall);
		for l in lamp {
			if let Ok(mut v) = lamps.get_mut(*l) {
				*v = if *on { Visibility::Inherited } else { Visibility::Hidden };
			}
		}
		if let Some(mut m) = mats.get_mut(panel) {
			m.emissive = if *on { build::PANEL } else { LinearRgba::BLACK };
		}
	}
	let banks = floor.room.len();
	let lit = want[..banks].iter().filter(|on| **on).count() as f32 / banks as f32;
	for (m, k) in [(&floor.white.0, lit), (&floor.white.1, if want[banks] { 0.5 } else { 0.0 })] {
		if let Some(mut m) = mats.get_mut(m) {
			m.emissive = build::GLOW * k;
		}
	}
	*was = want;
}

/// In the two-player self test the guest puts the light on: the host's should come on too
/// (both log the stage).
fn net_test(
	time: Res<Time>,
	net: Res<crate::net::Net>,
	mut since: Local<f32>,
	mut events: MessageWriter<StoryAction>
) {
	let before = *since;
	if net.active() && !net.remotes.is_empty() {
		*since += time.delta_secs();
	}
	if before < 4.0 && *since >= 4.0 {
		events.write(StoryAction::TopLights);
	}
}

/// `--severed-test`: up the last stairs, along to the room, the light on, and away down the
/// stairs with them behind you. Takes pictures and logs how near they get. Then quits.
#[allow(clippy::too_many_arguments)]
fn test(
	mut commands: Commands,
	time: Res<Time>,
	floor: Option<Res<Floor>>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	mut events: MessageWriter<StoryAction>,
	people: Query<&crowd::Person>,
	cols: Res<Colliders>,
	mut s: Local<(f32, usize, f32, f32)>,
	mut exit: MessageWriter<AppExit>
) {
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	let Some(floor) = floor else { return };
	if time.elapsed_secs() < 5.0 {
		return;
	}
	let before = s.0;
	s.0 += time.delta_secs();
	let t = s.0;
	let route = crowd::Route::new();
	let door = route.door;
	let put = |p: &mut Player, at: Vec3, look: Vec3| {
		p.pos = at;
		p.vel = Vec3::ZERO;
		let d = look - (at + Vec3::Y * 1.6);
		p.yaw = (-d.x).atan2(-d.z);
		p.pitch = (d.y / Vec2::new(d.x, d.z).length().max(0.01)).atan();
	};
	let inside = build::SWITCH + Vec3::new(-1.0, -build::SWITCH.y + TOP + 0.02, -1.4);
	// Where you are when: the stairs, the corridor, the dark room; then off down the route.
	if t < 2.0 {
		put(&mut player, Vec3::new(-13.75, TOP + 0.02, -2.0), Vec3::new(-15.3, TOP + 1.5, 0.0));
	} else if t < 4.0 {
		put(&mut player, Vec3::new(-14.0, TOP + 0.02, 0.0), Vec3::new(-25.0, TOP + 1.5, 0.0));
	} else if t < 13.3 {
		put(&mut player, inside, Vec3::new(-43.0, TOP + 1.1, 0.0));
	} else {
		if s.2 == 0.0 {
			s.2 = door;
		}
		s.2 += 6.6 * time.delta_secs();
		// Down to the bottom, and out into the corridor there.
		let (mut at, _) = route.at(s.2);
		let more = s.2 - route.length();
		if more > 0.0 {
			at = at.lerp(Vec3::new(-15.3, TOP - LEVEL, 0.7), (more / 2.8).min(1.0));
		}
		// Look back at them now and then.
		let back = route.at((s.2.min(route.length() + 4.0) - 4.0).max(0.0)).0;
		put(&mut player, at + Vec3::Y * 0.05, back + Vec3::Y * 1.4);
	}
	// Is the whole way clear for someone walking it, from the corridor below to the room?
	if before == 0.0 {
		let mut blocked = 0;
		let steps = (route.length() / 0.1) as usize;
		for i in 0..=steps {
			let p = route.at(i as f32 * 0.1).0;
			let (lo, hi) = (p + Vec3::new(-0.3, 0.5, -0.3), p + Vec3::new(0.3, 1.75, 0.3));
			for c in cols.0.iter().filter(|c| c.min.cmplt(hi).all() && c.max.cmpgt(lo).all()) {
				blocked += 1;
				if blocked < 12 {
					info!("severed-test: BLOCKED at {p:.2} by {:.2} {:.2}", c.min, c.max);
				}
			}
			let under = cols
				.0
				.iter()
				.filter(|c| c.min.x < p.x && c.max.x > p.x && c.min.z < p.z && c.max.z > p.z && c.max.y < p.y + 0.5)
				.map(|c| c.max.y)
				.fold(f32::MIN, f32::max);
			if p.y - under > 0.5 {
				info!("severed-test: NOTHING UNDERFOOT at {p:.2} (next thing down {under:.2})");
			}
		}
		info!("severed-test: the way up: {blocked} blocked of {steps}");
	}
	if before < 5.5 && t >= 5.5 {
		events.write(StoryAction::TopLights);
	}
	for (i, at) in [1.8f32, 3.8, 5.3, 7.6, 10.2, 11.6, 15.0, 17.5, 22.0, 23.2].into_iter().enumerate() {
		if before < at && t >= at {
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/severed{i}.png")));
		}
	}
	if t - s.3 >= 1.0 {
		s.3 = t;
		let near = people.iter().map(|p| p.pos.distance(player.pos)).fold(f32::MAX, f32::min);
		let low = people.iter().map(|p| p.pos.y).fold(f32::MAX, f32::min);
		info!(
			"severed-test: {t:.0} s: {:?}, {} people, nearest {near:.1} m, lowest {low:.1}, you at {:.1}, outcome {:?}, {:.0} fps",
			floor.stage,
			people.iter().count(),
			player.pos,
			matches!(story.outcome, Outcome::Playing),
			1.0 / time.delta_secs().max(0.0001)
		);
	}
	if t > 36.0 || floor.stage == Stage::Gone && t > 20.0 && floor.t > 1.5 {
		exit.write(AppExit::Success);
	}
}
