//! What your actions do to the world: the front door, the shed, the axe, windows.

use super::*;

pub(super) fn actions(
	mut commands: Commands,
	mut events: MessageReader<StoryAction>,
	mut story: ResMut<Story>,
	mut windows: ResMut<Windows>,
	props: Res<StoryProps>,
	mut cols: ResMut<Colliders>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<Subtitles>,
	mut transforms: Query<&mut Transform>,
	mut vis: Query<&mut Visibility>,
	eg: Res<crate::endgame::Endgame>
) {
	for ev in events.read() {
		if story.outcome != Outcome::Playing {
			continue;
		}
		let (ev, mate) = ev.split();
		match ev {
			StoryAction::Teammate(_) => {}
			StoryAction::Cabinet(_) => {}
			StoryAction::Hatch
			| StoryAction::ShaftLadder
			| StoryAction::LiftDoors
			| StoryAction::CamerasOff
			| StoryAction::Vent(_)
			| StoryAction::Valve(_)
			| StoryAction::Note(_)
			| StoryAction::Readable(_)
			| StoryAction::BackDoor
			| StoryAction::Endgame(_)
			| StoryAction::Lift(_)
			| StoryAction::Power(_)
			| StoryAction::TopLights
			| StoryAction::Page(_) => {}
			StoryAction::TryDoor if crate::world::pages() => {
				story.door_tries += 1;
				if story.door_tries == 1 {
					subs.clear();
					subs.say("Chained. From the inside.", 2.4);
					subs.say("There has to be another way in. I'll try round the back.", 3.4);
				} else {
					subs.say("Still chained.", 1.6);
				}
			}
			// (They're on the other side of it.)
			StoryAction::TryDoor if eg.phase == crate::endgame::Phase::Police => {
				subs.say("Chained. I'll have to go out the way I came in.", 3.0)
			}
			StoryAction::TryDoor => try_door(&mut story, &mut subs),
			StoryAction::OpenShed => open_shed(&mut commands, &mut story, &props, &mut cols, &mut transforms),
			StoryAction::TakeAxe => take_axe(&mut commands, &mut story, &props, &mut subs, &mut vis),
			StoryAction::BreakWindow(i) => break_window(
				&mut commands,
				&mut story,
				&mut windows,
				&props,
				&mut cols,
				&mut noise,
				&mut subs,
				i,
				mate
			)
		}
	}
}

fn try_door(
	story: &mut Story,
	subs: &mut Subtitles
) {
	story.door_tries += 1;
	if story.has_axe {
		if story.door_tries >= 2 && story.look.is_none() {
			story.outcome = Outcome::Caught("You forced the alarmed door. Security was there in minutes.".into());
		} else {
			subs.say(
				"I could pry it with the axe... and set off the alarm. Not a chance.",
				3.5
			);
			story.door_tries = 1;
		}
	} else if story.door_tries == 1 {
		subs.clear();
		subs.say("Locked.", 1.6);
		subs.say("Chained up, and padlocked.", 2.4);
		subs.say("...And that box on the frame is an alarm contact. Great.", 3.4);
		subs.say("There has to be another way in. I'll go round the back.", 3.6);
		story.look = Some((Vec3::new(2.5, 1.7, -8.3), 2.2));
	} else {
		subs.say("Still locked.", 1.6);
	}
}

fn open_shed(
	commands: &mut Commands,
	story: &mut Story,
	props: &StoryProps,
	cols: &mut Colliders,
	transforms: &mut Query<&mut Transform>
) {
	if story.shed_open {
		return;
	}
	story.shed_open = true;
	if let Some((hinge, col)) = props.shed_door {
		if let Ok(mut t) = transforms.get_mut(hinge) {
			t.rotate_y(-1.9);
		}
		cols.0[col] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
		commands.entity(hinge).remove::<crate::interact::Interactable>();
	}
}

fn take_axe(
	commands: &mut Commands,
	story: &mut Story,
	props: &StoryProps,
	subs: &mut Subtitles,
	vis: &mut Query<&mut Visibility>
) {
	story.has_axe = true;
	if let Some(axe) = props.axe {
		if let Ok(mut v) = vis.get_mut(axe) {
			*v = Visibility::Hidden;
		}
		commands.entity(axe).remove::<crate::interact::Interactable>();
	}
	subs.say("That'll do. Now a window, somewhere out of sight.", 3.5);
}

#[allow(clippy::too_many_arguments)]
fn break_window(
	commands: &mut Commands,
	story: &mut Story,
	windows: &mut Windows,
	props: &StoryProps,
	cols: &mut Colliders,
	noise: &mut MessageWriter<Noise>,
	subs: &mut Subtitles,
	i: usize,
	mate: bool
) {
	let Some(pane) = windows.0.get_mut(i) else { return };
	if pane.broken {
		return;
	}
	if !story.has_axe && !mate {
		subs.say("Too thick to kick through. I need something heavy.", 3.0);
		return;
	}
	pane.broken = true;
	story.windows_broken += 1;
	if !mate {
		story.swing = 1.0;
	}
	cols.0[pane.collider] = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
	commands.entity(pane.glass).despawn();
	let c = (pane.bounds.min + pane.bounds.max) * 0.5;
	scatter_glass(commands, props, &pane.bounds, c, i);
	// Loud, but walls and floors swallow it: it carries to the nearby rooms, not the whole building.
	noise.write(Noise(c, 22.5));
	if !mate {
		subs.say("...That was loud. If anyone's in there, they heard it.", 3.5);
	}
}

/// Glass all over the floor on both sides.
fn scatter_glass(
	commands: &mut Commands,
	props: &StoryProps,
	bounds: &Aabb,
	c: Vec3,
	i: usize
) {
	let mut rng = crate::textures::Rng::new(77 + i as u64);
	for _ in 0..40 {
		let side = if rng.chance(0.7) { -1.0 } else { 1.0 };
		let p = Vec3::new(
			rng.range(bounds.min.x, bounds.max.x),
			if side < 0.0 { 0.005 } else { 0.005 },
			c.z + side * rng.range(0.3, 1.8)
		);
		let s = rng.range(0.03, 0.12);
		commands.spawn((
			Mesh3d(props.shard_mesh.clone()),
			MeshMaterial3d(props.glass_mat.clone()),
			Transform::from_translation(p)
				.with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.28)))
				.with_scale(Vec3::new(s, 1.0, s * rng.range(0.5, 1.5)))
		));
	}
}

/// Walking through the alarmed front door ends the run on the spot.
pub(super) fn door_trap(
	player: Res<Player>,
	props: Res<StoryProps>,
	mut story: ResMut<Story>
) {
	if story.outcome != Outcome::Playing || std::env::args().any(|a| a == "--shots") {
		return;
	}
	if let Some(trap) = props.door_trap {
		let p = player.pos + Vec3::Y * 0.9;
		if trap.contains(p) {
			story.outcome = Outcome::Caught("You went through the alarmed door. Security was waiting.".into());
		}
	}
	if inside_building(player.pos) {
		story.been_inside = true;
	}
}

pub(super) fn check_end(
	archives: Res<crate::archives::Archives>,
	mut story: ResMut<Story>,
	mut controls: ResMut<Controls>,
	time: Res<Time>
) {
	if std::env::args().any(|a| a == "--shots") {
		return;
	}
	if story.outcome == Outcome::Playing && controls.locked {
		story.run_time += time.delta_secs();
		// (Getting out is no longer the end: the police are outside, and the way out is
		// through the back door and the backrooms. See endgame/.)
	}
	if story.outcome != Outcome::Playing {
		controls.frozen = true;
		story.ended += time.delta_secs();
	}
}
