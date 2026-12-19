//! The building's dying services. A few strip lights still have power and
//! stutter on and off, buzzing. And, very rarely, a corridor pipe lets go right
//! beside you: a bang, a roar of steam in your face, the lights on that stretch
//! blowing out, and you have to wrench both valves shut before the guard comes
//! to see what that was.

use bevy::prelude::*;

use crate::{
	guard::{Guard, Mode},
	interact::{Action, Interactable},
	player::Player,
	story::{Noise, Outcome, Story, StoryAction},
	textures::Rng
};

mod burst;
mod steam;
mod tests;

use burst::burst;
use steam::{steam, valves};
pub use tests::climb_test;
use tests::test;

pub struct HazardsPlugin;

impl Plugin for HazardsPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Burst>()
			.add_systems(
				Update,
				(burst, valves, steam).run_if(|m: Res<crate::world::MapChoice>| matches!(*m, crate::world::MapChoice::Abandoned | crate::world::MapChoice::Mall))
			)
			.add_systems(
			Update,
			(
				flicker,
				climb_test.run_if(|| std::env::args().any(|a| a == "--climb-test")),
				test.run_if(|| std::env::args().any(|a| a == "--burst-test"))
			)
				.run_if(resource_equals(crate::world::MapChoice::Abandoned))
		);
	}
}

/// A strip light that still has some power.
#[derive(Component)]
pub struct Flicker {
	pub base: f32,
	seed:     u64,
	/// Seconds until the state changes, whether it's in a stuttering burst, and on/off.
	next:     f32,
	burst:    f32,
	on:       bool,
	/// Blown by the pipe: dark for good.
	pub dead: bool
}

impl Flicker {
	pub fn new(
		base: f32,
		seed: u64
	) -> Self {
		Self {
			base,
			seed,
			next: 0.0,
			burst: 0.0,
			on: false,
			dead: false
		}
	}
}

/// A light fitting that still works, flickering: spawn under a tube. It shines down
/// into its own room (a wide spot, not a point light), so it does not light the floor
/// above through the slab, and it is a weak old tube: it lights the room under it,
/// not the building.
pub fn flicker_light(
	commands: &mut Commands,
	at: Vec3,
	seed: u64
) {
	commands.spawn((
		SpotLight {
			color: Color::srgb(0.82, 0.92, 1.0),
			intensity: 0.0,
			range: 6.0,
			radius: 0.3,
			inner_angle: 0.55,
			outer_angle: 1.2,
			shadow_maps_enabled: false,
			..default()
		},
		Transform::from_translation(at).looking_to(Vec3::NEG_Y, Vec3::X),
		Flicker::new(FLICKER_LUMENS, seed)
	));
}

/// A working tube's brightness at full (lumens).
pub const FLICKER_LUMENS: f32 = 4_500.0;

fn flicker(
	time: Res<Time>,
	player: Res<Player>,
	mut lights: Query<(&mut SpotLight, &mut Flicker, &Transform)>,
	mut noise: MessageWriter<Noise>
) {
	let dt = time.delta_secs();
	for (mut light, mut f, t) in &mut lights {
		let mut rng = Rng::new(f.seed);
		f.seed = f
			.seed
			.wrapping_mul(6364136223846793005)
			.wrapping_add(1442695040888963407);
		f.next -= dt;
		if f.dead {
			// Blown by a burst pipe: dark a while, then it stutters back to life.
			light.intensity = 0.0;
			if f.next <= 0.0 {
				f.dead = false;
				f.burst = rng.range(1.5, 3.0);
			}
			continue;
		}
		f.burst -= dt;
		if f.next <= 0.0 {
			if f.burst > 0.0 {
				// Stuttering: snapping on and off every few hundredths of a second.
				f.on = !f.on;
				f.next = if f.on {
					rng.range(0.02, 0.12)
				} else {
					rng.range(0.03, 0.25)
				};
				if f.on && rng.chance(0.6) && t.translation.distance(player.pos) < 14.0 {
					noise.write(Noise(t.translation, 0.31));
				}
			} else if rng.chance(0.3) {
				// A spell on, buzzing, before it starts to go again.
				f.on = true;
				f.next = rng.range(0.8, 3.0);
			} else if rng.chance(0.7) {
				f.burst = rng.range(0.8, 3.0);
				f.next = 0.0;
			} else {
				f.on = false;
				f.next = rng.range(0.8, 3.0);
			}
		}
		// Even "on" it isn't steady: a weak tube wavers.
		let waver = if f.on {
			0.75 + 0.25 * (time.elapsed_secs() * 47.0 + f.base).sin().abs()
		} else {
			0.0
		};
		light.intensity = f.base * waver;
	}
}

/// The pipe that's gone, while it's going.
#[derive(Resource, Default)]
pub struct Burst {
	/// Seconds before one can happen at all, then between them.
	cooldown:   f32,
	started:    bool,
	pub active: Option<Leak>,
	rng:        Option<Rng>
}

pub struct Leak {
	pub at:     Vec3,
	/// Out from the wall.
	pub out:    Vec3,
	pub valves: [(Entity, u32); 2],
	pub t:      f32,
	puffs:      f32,
	hiss:       f32
}

/// Turns each valve needs.
const TURNS: u32 = 3;

#[derive(Component)]
struct Puff {
	vel:  Vec3,
	age:  f32,
	life: f32
}

#[derive(Resource)]
struct SteamKit {
	mesh:  Handle<Mesh>,
	mats:  Vec<Handle<StandardMaterial>>,
	wheel: Handle<Mesh>,
	red:   Handle<StandardMaterial>
}

impl SteamKit {
	fn clone_parts(&self) -> SteamKit {
		SteamKit {
			mesh:  self.mesh.clone(),
			mats:  self.mats.clone(),
			wheel: self.wheel.clone(),
			red:   self.red.clone()
		}
	}
}
