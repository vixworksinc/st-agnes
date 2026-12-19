//! The endgame, the same on both levels: everything's found, the police come, and there is no
//! getting away from them.
//!
//! 1. The last file (or page). A few seconds later there are sirens, blue and red on the
//!    windows, two cars and four officers out the front.
//! 2. You go out to them (`standoff`). They stop you where you stand, torches in your face,
//!    and hear none of it; your hands go up, and the credits roll.
//!
//! The easter egg works before the last file: stand against the edge of the woods and the
//! ground goes. With the police here the edge only holds you back.
//!
//! Co-op: `Shared::Endgame(1)` goes over the net's shared-world channel, so the police have come
//! for everyone.
//!
//! * `logic`: phases and objectives (pure, tested).
//! * `systems`: the police arriving, the chained back door.
//! * `standoff`: the end.
//! * `test`: `--endgame-test`.

use bevy::prelude::*;

use crate::world::MapChoice;

mod car;
pub mod logic;
pub mod standoff;
mod systems;
mod test;

pub use logic::Phase;

/// Where the endgame is.
#[derive(Resource, Default)]
pub struct Endgame {
	pub phase:     Phase,
	/// Seconds since the last file was photographed.
	pub files_t:   f32,
	/// The police and their cars have been put up.
	pub spawned:   bool,
	/// Seconds since the officers told you to stop.
	pub held:      Option<f32>,
	/// Where you were standing when they did, and which way.
	pub from:      Vec3,
	/// `--endgame-test`: pretend every file is photographed.
	pub testing:   bool
}

/// The back door's hinge entity and its collider (named `back_door` in `east_wall.ron`).
#[derive(Resource)]
pub struct BackDoor {
	pub hinge: Entity,
	pub col:   usize
}

/// Everything the endgame puts up that goes away again (cars, officers, lights).
#[derive(Component)]
pub struct Prop;

pub struct EndgamePlugin;

impl Plugin for EndgamePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_plugins(crate::characters::officer::OfficerPlugin);
		app.add_systems(Update, empty_hands.after(crate::player::movement));
		app.init_resource::<Endgame>().add_systems(
			Update,
			(
				systems::drive,
				systems::door,
				systems::police_up,
				standoff::run,
				systems::car_lights,
				systems::megaphone
			)
				.chain()
				.run_if(|m: Res<MapChoice>| matches!(*m, MapChoice::Abandoned | MapChoice::School | MapChoice::Mall))
		);
		app.add_systems(
			PostUpdate,
			(
				standoff::scene.before(bevy::transform::TransformSystems::Propagate),
				standoff::clear_screen.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)
			)
				.run_if(|m: Res<MapChoice>| matches!(*m, MapChoice::Abandoned | MapChoice::School | MapChoice::Mall))
		);
		if std::env::args().any(|a| a == "--endgame-test") {
			app.add_systems(Update, test::run.run_if(resource_equals(MapChoice::Abandoned)));
		}
	}
}

static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Have the police got you (from the first shout on)?
pub fn held() -> bool {
	HELD.load(std::sync::atomic::Ordering::Relaxed)
}

/// Nothing in your hands once they have you, nor on the road: whatever you'd be holding in
/// front of you isn't drawn.
fn empty_hands(
	title: Res<crate::title::Title>,
	player: Res<crate::player::Player>,
	mut vm: Query<&mut bevy::camera::visibility::RenderLayers, (With<crate::viewmodel::VmCamera>, Without<crate::player::WorldCamera>)>,
	mut hid: Local<bool>
) {
	use bevy::camera::visibility::RenderLayers;
	if title.on {
		*hid = false;
		return;
	}
	let empty = crate::journey::away() || held();
	let none = RenderLayers::layer(7);
	for mut l in &mut vm {
		if empty && *l != none {
			*l = none.clone();
		} else if !empty && *hid && !player.third_person {
			*l = RenderLayers::layer(crate::viewmodel::VM_LAYER);
		}
	}
	*hid = empty;
}
