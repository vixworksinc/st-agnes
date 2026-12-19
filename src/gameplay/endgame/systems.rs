//! The endgame's ECS: when they come, what's put up, the chained back door.

use bevy::prelude::*;

use super::{
	logic::{self, Phase},
	standoff, Endgame, Prop
};
use crate::{
	archives::Archives,
	story::{Noise, Outcome, Story, StoryAction, Subtitles},
	Controls
};

/// A flashing light on a police car.
#[derive(Component)]
pub(super) struct CarLight {
	phase: f32,
	red:   bool
}

/// The police come once everything's found, and stay.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
	time: Res<Time>,
	archives: Res<Archives>,
	controls: Res<Controls>,
	story: Res<Story>,
	mut eg: ResMut<Endgame>,
	mut subs: ResMut<Subtitles>,
	mut noise: MessageWriter<Noise>,
	slender: Res<crate::slender::Slender>
) {
	let dt = time.delta_secs().min(0.1);
	let school = crate::world::pages();
	let all = if school {
		slender.count() == crate::slender::PAGES
	} else {
		archives.all_done() || eg.testing
	};
	let all = all || crate::journey::forced();
	if crate::journey::on() {
		crate::journey::found(all);
		// Nobody comes for you till the last of them.
		if !crate::journey::last() {
			return;
		}
	}
	if all && story.fall.is_none() && (controls.locked || eg.testing) {
		eg.files_t += dt;
	}
	// (Being dragged down the lift shaft is another ending.)
	if story.outcome != Outcome::Playing || story.fall.is_some() {
		return;
	}
	let next = logic::advance(eg.phase, all.then_some(eg.files_t), school);
	if next == eg.phase {
		return;
	}
	eg.phase = next;
	if crate::journey::on() {
		subs.say("Sirens. All round the building.", 3.0);
		subs.say("Nobody knew we were here. Nobody except Halden and Pryce.", 4.2);
		subs.say("They've got what they wanted. And now they want us holding it.", 4.4);
	} else if crate::world::mall() {
		subs.say("Sirens. Blue lights, all over the glass.", 2.8);
		subs.say("They've got the front doors open. I've got the tapes. I can just walk out to them.", 4.2);
	} else if school {
		subs.say("Sirens. Is that... the police?", 2.6);
		subs.say("Oh, thank God. Somebody called them. They've got the front doors open.", 4.0);
	} else {
		subs.say("Sirens. Blue and red across the windows.", 3.5);
		subs.say("The guard called it in. They're all round the building.", 4.0);
		subs.say("There's no way past them. It's over. I have to go out there.", 4.5);
	}
	// A long way off, so the guard does not run to it (the sound plays whatever the place).
	noise.write(Noise(Vec3::new(0.0, 1.0, 90.0), crate::ending::SIREN));
}

/// The back door stays chained; and a teammate's police are ours too.
pub(super) fn door(
	mut events: MessageReader<StoryAction>,
	mut eg: ResMut<Endgame>,
	story: Res<Story>,
	mut subs: ResMut<Subtitles>
) {
	for ev in events.read() {
		if story.outcome != Outcome::Playing {
			continue;
		}
		let (ev, mate) = ev.split();
		match ev {
			StoryAction::BackDoor if !mate => subs.say("A service door, chained from the other side. It won't move.", 3.5),
			StoryAction::Endgame(n) => eg.phase = eg.phase.with_shared(n),
			_ => {}
		}
	}
}

/// Put the cars, the officers and the flashing light up when the police come.
pub(super) fn police_up(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	assets: Res<AssetServer>,
	mut eg: ResMut<Endgame>
) {
	if eg.phase == Phase::Free || eg.spawned {
		return;
	}
	eg.spawned = true;
	crate::ending::police(&mut commands, &mut meshes, &mut mats);
	for (i, (at, yaw)) in standoff::CARS.iter().enumerate() {
		spawn_car(&mut commands, &mut meshes, &mut mats, *at, *yaw, i);
	}
	// What their torches and headlights throw back on them off the front of the building.
	for x in [-3.0, 5.5] {
		commands.spawn((
			Prop,
			PointLight {
				color: Color::srgb(1.0, 0.93, 0.82),
				intensity: 420_000.0,
				range: 15.0,
				radius: 0.6,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_xyz(x, 3.6, -15.5)
		));
	}
	for (i, post) in standoff::POSTS.iter().enumerate() {
		// (Looking at the doors.)
		let to = Vec2::new(1.5, -8.0) - *post;
		let at = Vec3::new(post.x, 0.0, post.y);
		crate::characters::officer::spawn(&mut commands, &assets, i, at, (-to.x).atan2(-to.y), Prop);
	}
}

fn spawn_car(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	at: Vec2,
	yaw: f32,
	i: usize
) {
	let root = commands
		.spawn((
			Prop,
			Transform::from_xyz(at.x, 0.0, at.y).with_rotation(Quat::from_rotation_y(yaw)),
			Visibility::default()
		))
		.id();
	super::car::build(commands, meshes, mats, root);
	for (red, x) in [(true, -0.33), (false, 0.33)] {
		let l = commands
			.spawn((
				CarLight {
					phase: i as f32 * 0.37,
					red
				},
				PointLight {
					color: if red {
						Color::srgb(1.0, 0.08, 0.05)
					} else {
						Color::srgb(0.1, 0.2, 1.0)
					},
					intensity: 4_000_000.0,
					// (The school's are nearer, and shouldn't be seen through its walls.)
					range: if crate::world::pages() { 24.0 } else { 60.0 },
					shadow_maps_enabled: false,
					..default()
				},
				Transform::from_xyz(x, 2.1, 0.1)
			))
			.id();
		commands.entity(root).add_child(l);
	}
}

/// Red, blue, red, blue on the cars.
pub(super) fn car_lights(
	time: Res<Time>,
	mut lights: Query<(&CarLight, &mut PointLight)>
) {
	let t = time.elapsed_secs();
	for (l, mut p) in &mut lights {
		let on = (((t * 2.8 + l.phase) % 2.0) < 1.0) == l.red;
		let pulse = 0.6 + 0.4 * ((t * 17.0 + l.phase * 5.0).sin() * 0.5 + 0.5);
		p.intensity = if on { 4_000_000.0 * pulse } else { 0.0 };
	}
}

/// The megaphone at the hospital, a line now and then, until you come out.
pub(super) fn megaphone(
	time: Res<Time>,
	eg: Res<Endgame>,
	story: Res<Story>,
	mut subs: ResMut<Subtitles>,
	mut next: Local<f32>,
	mut n: Local<usize>
) {
	if eg.phase == Phase::Free {
		*next = 12.0;
		return;
	}
	// (The school's do their own shouting: `standoff`.)
	if crate::world::pages() || eg.held.is_some() || story.outcome != Outcome::Playing {
		return;
	}
	*next -= time.delta_secs();
	if *next <= 0.0 {
		*next = 14.0;
		subs.say(logic::MEGAPHONE[*n % logic::MEGAPHONE.len()], 3.5);
		*n += 1;
	}
}
