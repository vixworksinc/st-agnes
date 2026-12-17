//! The endgame's ECS: phase driver, the back door, the police, the dawn.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{
	pbr::{DirectionalLight, DistanceFog, NotShadowCaster},
	prelude::*
};

use super::{
	logic::{self, Act, Inputs, Phase},
	BackDoor, Endgame, Prop
};
use crate::{
	archives::Archives,
	backrooms::{self, spawn::Presence},
	interact::Interactable,
	player::{Player, WorldCamera},
	story::{Noise, Outcome, Story, StoryAction, Subtitles},
	world::{Aabb, Colliders},
	Controls
};

/// One officer: position and heading are kept here and written to the transform.
#[derive(Component)]
pub(super) struct Officer {
	idx:     usize,
	pos:     Vec3,
	yaw:     f32,
	hunting: bool,
	stride:  f32
}

/// A flashing light on a police car.
#[derive(Component)]
pub(super) struct CarLight {
	phase: f32,
	red:   bool
}

/// Advance the phase from what is true, and run the clocks.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
	time: Res<Time>,
	archives: Res<Archives>,
	player: Res<Player>,
	controls: Res<Controls>,
	mut story: ResMut<Story>,
	mut eg: ResMut<Endgame>,
	mut pres: ResMut<Presence>,
	mut subs: ResMut<Subtitles>,
	mut noise: EventWriter<Noise>
) {
	let dt = time.delta_secs().min(0.1);
	let playing = story.outcome == Outcome::Playing;
	if (archives.all_done() || eg.testing) && story.fall.is_none() && (controls.locked || eg.testing) {
		eg.files_t += dt;
	}
	if !playing {
		return;
	}
	let before = eg.phase;
	let inputs = Inputs {
		all_files:    archives.all_done() || eg.testing,
		since_files:  eg.files_t,
		door_open:    eg.door_open,
		in_backrooms: backrooms::inside(player.pos),
		surfaced:     pres.surfaced
	};
	// A player who is being dragged down the lift shaft is in another ending.
	let next = if story.fall.is_some() {
		before
	} else {
		logic::advance(before, &inputs)
	};
	eg.since += dt;
	if next != before {
		eg.phase = next;
		eg.since = 0.0;
		match next {
			Phase::Police => {
				subs.say("Sirens. Blue and red across the windows.", 3.5);
				subs.say("The guard called it in. They're all round the building.", 4.0);
				subs.say("Not the front. There has to be a service door somewhere.", 4.5);
				// A long way off, so the guard does not run to it (the sound plays whatever the place).
				noise.write(Noise(Vec3::new(0.0, 1.0, 90.0), crate::ending::SIREN));
			}
			Phase::Escape => {
				subs.say("Cold air. The trees. Run.", 3.0);
			}
			Phase::Backrooms => {
				subs.say("The ground gave way.", 3.0);
			}
			Phase::Dawn => {
				pres.surfaced = false;
				story.dawn = true;
				subs.say("Light. Real light. It's morning.", 4.5);
			}
			Phase::Free => {}
		}
	}
	if eg.phase == Phase::Dawn {
		eg.dawn_t += dt;
		// Stand in the morning a while, then the credits.
		if eg.dawn_t > 9.0 && story.outcome == Outcome::Playing {
			story.fell = true;
			story.outcome = Outcome::Escaped;
		}
	}
}

/// The back door: opened by the player (once the police are out) or by a teammate.
#[allow(clippy::too_many_arguments)]
pub(super) fn door(
	mut commands: Commands,
	mut events: EventReader<StoryAction>,
	mut eg: ResMut<Endgame>,
	story: Res<Story>,
	door: Option<Res<BackDoor>>,
	mut cols: ResMut<Colliders>,
	mut transforms: Query<&mut Transform>,
	mut subs: ResMut<Subtitles>
) {
	for ev in events.read() {
		if story.outcome != Outcome::Playing {
			continue;
		}
		let (ev, mate) = ev.split();
		match ev {
			StoryAction::BackDoor if !mate => {
				if eg.phase >= Phase::Police {
					eg.door_open = true;
					eg.alert = true;
				} else {
					subs.say(
						"A service door, chained from this side. Rusted through, but I've no reason to.",
						4.0
					);
				}
			}
			StoryAction::Endgame(n) => {
				eg.phase = eg.phase.with_shared(n);
				if n >= 2 {
					eg.door_open = true;
					eg.alert = true;
				}
			}
			_ => {}
		}
	}
	if eg.door_open && !eg.door_done {
		if let Some(d) = &door {
			eg.door_done = true;
			if let Ok(mut t) = transforms.get_mut(d.hinge) {
				t.rotate_y(-1.5);
			}
			if let Some(c) = cols.0.get_mut(d.col) {
				*c = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
			}
			commands.entity(d.hinge).remove::<Interactable>();
		}
	}
}

/// Put the cars, the officers and the flashing light up when the police come; take it all
/// down once you are in the backrooms.
#[allow(clippy::too_many_arguments)]
pub(super) fn police_up(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	assets: Res<AssetServer>,
	mut eg: ResMut<Endgame>,
	props: Query<Entity, With<Prop>>
) {
	if eg.phase >= Phase::Backrooms || eg.phase == Phase::Free {
		if eg.phase >= Phase::Backrooms {
			for e in &props {
				commands.entity(e).despawn();
			}
		}
		return;
	}
	if eg.spawned {
		return;
	}
	eg.spawned = true;
	crate::ending::police(&mut commands, &mut meshes, &mut mats);
	for (i, (at, yaw)) in logic::CARS.iter().enumerate() {
		spawn_car(&mut commands, &mut meshes, &mut mats, *at, *yaw, i);
	}
	for (i, post) in logic::POSTS.iter().enumerate() {
		spawn_officer(&mut commands, &mut meshes, &mut mats, &assets, i, *post);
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
	let white = mats.add(StandardMaterial {
		base_color: Color::srgb(0.75, 0.77, 0.8),
		perceptual_roughness: 0.4,
		metallic: 0.5,
		..default()
	});
	let navy = mats.add(StandardMaterial {
		base_color: Color::srgb(0.02, 0.03, 0.08),
		perceptual_roughness: 0.25,
		..default()
	});
	let tyre = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		perceptual_roughness: 0.9,
		..default()
	});
	let bar_r = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		emissive: LinearRgba::rgb(30.0, 1.0, 1.0),
		..default()
	});
	let bar_b = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		emissive: LinearRgba::rgb(1.0, 3.0, 36.0),
		..default()
	});
	let root = commands
		.spawn((
			Prop,
			Transform::from_xyz(at.x, 0.0, at.y).with_rotation(Quat::from_rotation_y(yaw)),
			Visibility::default()
		))
		.id();
	let mut part = |commands: &mut Commands, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t))
			.id();
		commands.entity(root).add_child(e);
		e
	};
	part(
		commands,
		Cuboid::new(1.9, 0.75, 4.5).into(),
		&white,
		Transform::from_xyz(0.0, 0.7, 0.0)
	);
	part(
		commands,
		Cuboid::new(1.7, 0.6, 2.2).into(),
		&navy,
		Transform::from_xyz(0.0, 1.35, 0.1)
	);
	part(
		commands,
		Cuboid::new(1.92, 0.28, 4.52).into(),
		&navy,
		Transform::from_xyz(0.0, 0.55, 0.0)
	);
	for (x, z) in [(-0.95, -1.4), (0.95, -1.4), (-0.95, 1.4), (0.95, 1.4)] {
		part(
			commands,
			Cylinder::new(0.34, 0.24).into(),
			&tyre,
			Transform::from_xyz(x, 0.34, z).with_rotation(Quat::from_rotation_z(FRAC_PI_2))
		);
	}
	part(
		commands,
		Cuboid::new(0.55, 0.12, 0.28).into(),
		&bar_r,
		Transform::from_xyz(-0.33, 1.72, 0.1)
	);
	part(
		commands,
		Cuboid::new(0.55, 0.12, 0.28).into(),
		&bar_b,
		Transform::from_xyz(0.33, 1.72, 0.1)
	);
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
					range: 60.0,
					shadows_enabled: false,
					..default()
				},
				Transform::from_xyz(x, 2.1, 0.1)
			))
			.id();
		commands.entity(root).add_child(l);
	}
}

fn spawn_officer(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	assets: &AssetServer,
	idx: usize,
	post: Vec2
) {
	let navy = mats.add(StandardMaterial {
		base_color: Color::srgb(0.03, 0.05, 0.14),
		perceptual_roughness: 0.8,
		..default()
	});
	let vest = mats.add(StandardMaterial {
		base_color: Color::srgb(0.85, 0.9, 0.2),
		perceptual_roughness: 0.4,
		reflectance: 0.9,
		..default()
	});
	let skin = mats.add(StandardMaterial {
		base_color: Color::srgb(0.62, 0.45, 0.36),
		perceptual_roughness: 0.7,
		..default()
	});
	let black = mats.add(StandardMaterial {
		base_color: Color::srgb(0.01, 0.01, 0.012),
		perceptual_roughness: 0.5,
		..default()
	});
	let pos = Vec3::new(post.x, 0.0, post.y);
	let yaw = if idx < 2 { 0.0 } else { FRAC_PI_2 };
	let root = commands
		.spawn((
			Prop,
			Officer {
				idx,
				pos,
				yaw,
				hunting: false,
				stride: 0.0
			},
			Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
			Visibility::default()
		))
		.id();
	let mut part = |commands: &mut Commands, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
		let e = commands
			.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t, NotShadowCaster))
			.id();
		commands.entity(root).add_child(e);
		e
	};
	// Legs, torso with a hi-vis band, head, cap, arms.
	for x in [-0.1, 0.1] {
		part(
			commands,
			Cuboid::new(0.16, 0.85, 0.2).into(),
			&navy,
			Transform::from_xyz(x, 0.42, 0.0)
		);
	}
	part(
		commands,
		Cuboid::new(0.5, 0.66, 0.3).into(),
		&navy,
		Transform::from_xyz(0.0, 1.18, 0.0)
	);
	part(
		commands,
		Cuboid::new(0.52, 0.08, 0.32).into(),
		&vest,
		Transform::from_xyz(0.0, 1.08, 0.0)
	);
	part(
		commands,
		Cuboid::new(0.1, 0.5, 0.31).into(),
		&vest,
		Transform::from_xyz(0.14, 1.2, 0.0)
	);
	part(
		commands,
		Sphere::new(0.12).into(),
		&skin,
		Transform::from_xyz(0.0, 1.66, 0.0)
	);
	part(
		commands,
		Cylinder::new(0.14, 0.07).into(),
		&black,
		Transform::from_xyz(0.0, 1.76, 0.0)
	);
	part(
		commands,
		Cuboid::new(0.26, 0.02, 0.12).into(),
		&black,
		Transform::from_xyz(0.0, 1.73, -0.12)
	);
	part(
		commands,
		Cuboid::new(0.12, 0.55, 0.12).into(),
		&navy,
		Transform::from_xyz(-0.32, 1.18, 0.0)
	);
	// The right arm out in front with the torch.
	part(
		commands,
		Cuboid::new(0.12, 0.55, 0.12).into(),
		&navy,
		Transform::from_xyz(0.32, 1.28, -0.22).with_rotation(Quat::from_rotation_x(1.25))
	);
	part(
		commands,
		Cylinder::new(0.04, 0.3).into(),
		&black,
		Transform::from_xyz(0.32, 1.32, -0.55).with_rotation(Quat::from_rotation_x(FRAC_PI_2))
	);
	let torch = commands
		.spawn((
			SpotLight {
				color: Color::srgb(1.0, 0.95, 0.85),
				intensity: 2_500_000.0,
				range: 45.0,
				outer_angle: 0.33,
				inner_angle: 0.1,
				shadows_enabled: false,
				..default()
			},
			Transform::from_xyz(0.32, 1.32, -0.7).looking_to(Vec3::new(0.0, -0.1, -1.0), Vec3::Y)
		))
		.id();
	commands.entity(root).add_child(torch);
	if idx == 0 {
		// The megaphone, in the left hand.
		let m = commands
			.spawn((
				SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("models/Megaphone_01/Megaphone_01.gltf"))),
				Transform::from_xyz(-0.36, 1.3, -0.3)
					.with_rotation(Quat::from_rotation_y(std::f32::consts::PI))
					.with_scale(Vec3::splat(0.5))
			))
			.id();
		commands.entity(root).add_child(m);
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

fn outside(p: Vec3) -> bool {
	crate::outside::from_building(p.x, p.z) > 0.3
}

/// The officers: stand and sweep, pace, hunt, arrest.
#[allow(clippy::too_many_arguments)]
pub(super) fn police(
	time: Res<Time>,
	player: Res<Player>,
	pres: Res<Presence>,
	eg: Res<Endgame>,
	mut story: ResMut<Story>,
	mut officers: Query<(&mut Officer, &mut Transform)>
) {
	let dt = time.delta_secs().min(0.1);
	let t = time.elapsed_secs();
	let me = player.pos;
	let in_open = outside(me) && player.hide.is_none() && !backrooms::inside(me);
	for (mut o, mut tr) in &mut officers {
		let to = Vec3::new(me.x - o.pos.x, 0.0, me.z - o.pos.z);
		let dist = to.length();
		let act = logic::decide(eg.phase, dist, in_open, o.hunting || eg.alert);
		o.hunting = act == Act::Hunt;
		match act {
			Act::Arrest
				if pres.fall.is_none() && !eg.testing && story.outcome == Outcome::Playing && !crate::mods::god() =>
			{
				story.arrested = true;
				story.outcome = Outcome::Caught(
					"ARRESTED. The police were waiting outside. You had every file on your phone, and nowhere left to run.".into()
				);
			}
			Act::Hunt | Act::Arrest => {
				let dir = to.normalize_or_zero();
				o.yaw = f32::atan2(-dir.x, -dir.z);
				step(&mut o.pos, dir, logic::OFFICER_SPEED * dt);
				o.stride += logic::OFFICER_SPEED * dt;
			}
			Act::Hold => {
				let post = logic::POSTS[o.idx.min(logic::OFFICERS - 1)];
				if o.idx >= 2 {
					// Pacing the front.
					let want = Vec3::new(post.x + (t * 0.32 + o.idx as f32 * 2.0).sin() * 7.0, 0.0, post.y);
					let d = want - o.pos;
					if d.length() > 0.05 {
						let dir = d.normalize();
						let v = (d.length() / dt).min(1.6);
						step(&mut o.pos, dir, v * dt);
						o.stride += v * dt;
						o.yaw = f32::atan2(-dir.x, -dir.z) + (t * 0.8 + o.idx as f32).sin() * 0.35;
					}
				} else {
					// Standing by the cars, looking around.
					o.yaw = (t * 0.45 + o.idx as f32 * 1.7).sin() * 1.1 + if o.idx == 0 { 0.4 } else { -0.4 };
				}
			}
		}
		let bob = (o.stride * 1.9).sin().abs() * 0.05;
		tr.translation = o.pos + Vec3::Y * bob;
		tr.rotation = Quat::from_rotation_y(o.yaw);
	}
}

/// Move without walking through the building: slide round it.
fn step(
	pos: &mut Vec3,
	dir: Vec3,
	len: f32
) {
	let blocked = |p: Vec3| crate::outside::from_building(p.x, p.z) < 0.9;
	let try_to = |p: Vec3| (!blocked(p)).then_some(p);
	let full = *pos + dir * len;
	if let Some(p) = try_to(full)
		.or_else(|| try_to(*pos + Vec3::new(dir.x, 0.0, 0.0).normalize_or_zero() * len))
		.or_else(|| try_to(*pos + Vec3::new(0.0, 0.0, dir.z).normalize_or_zero() * len))
	{
		*pos = p;
		return;
	}
	// In a corner: go round along the wall.
	let side = Vec3::new(-dir.z, 0.0, dir.x);
	for s in [side, -side] {
		if let Some(p) = try_to(*pos + s * len) {
			*pos = p;
			return;
		}
	}
}

/// The megaphone, a line now and then (a harder one once you are running).
pub(super) fn megaphone(
	time: Res<Time>,
	eg: Res<Endgame>,
	mut subs: ResMut<Subtitles>,
	mut next: Local<f32>,
	mut n: Local<usize>
) {
	if !(Phase::Police..Phase::Backrooms).contains(&eg.phase) {
		*next = 0.0;
		return;
	}
	*next -= time.delta_secs();
	if *next > 0.0 {
		return;
	}
	if eg.phase == Phase::Escape {
		*next = 4.5;
		let lines = [
			"STOP! POLICE! STOP RIGHT THERE!",
			"HE'S RUNNING FOR THE TREES!",
			"GET HIM! DON'T LET HIM GET AWAY!"
		];
		subs.say(lines[*n % lines.len()], 2.5);
	} else {
		*next = 14.0;
		subs.say(logic::MEGAPHONE[*n % logic::MEGAPHONE.len()], 3.5);
	}
	*n += 1;
}

/// The true ending's morning: the sun comes up while you stand in the woods.
#[allow(clippy::too_many_arguments)]
pub(super) fn dawn(
	eg: Res<Endgame>,
	mut ambient: ResMut<AmbientLight>,
	mut clear: ResMut<ClearColor>,
	mut suns: Query<(&mut DirectionalLight, &mut Transform), Without<WorldCamera>>,
	mut cam: Query<Option<&mut DistanceFog>, With<WorldCamera>>
) {
	if eg.phase != Phase::Dawn {
		return;
	}
	let k = (eg.dawn_t / 7.0).clamp(0.0, 1.0);
	let k = k * k * (3.0 - 2.0 * k);
	ambient.color = Color::srgb(1.0, 0.8, 0.62);
	ambient.brightness = ambient.brightness.max(260.0 * k);
	clear.0 = Color::srgb(0.8 * k + 0.02, 0.55 * k + 0.02, 0.4 * k + 0.03);
	for (mut s, mut t) in &mut suns {
		s.color = Color::srgb(1.0, 0.68, 0.4);
		s.illuminance = s.illuminance.max(9000.0 * k);
		// Low in the east, rising.
		*t = Transform::from_xyz(60.0, 8.0 + 30.0 * k, 10.0).looking_at(Vec3::ZERO, Vec3::Y);
	}
	for mut f in cam.iter_mut().flatten() {
		f.color = Color::srgb(0.9 * k + 0.02, 0.62 * k + 0.02, 0.45 * k + 0.03);
		f.falloff = bevy::pbr::FogFalloff::Exponential { density: 0.006 };
	}
	let _ = TAU;
}
