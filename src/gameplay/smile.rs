//! The shadow man: something grinning in a dark corner of the hospital. Every so often,
//! while you are inside, it is standing in an unlit corner you weren't looking at, a
//! shade darker than the dark, eyes just catching the light. Look at it for more than a
//! moment, or walk toward it, and it glitches like bad tape and is gone. It never
//! touches you, and it never makes a sound: nothing here plays audio or says a line.
//!
//! Local per player (nothing goes over the net). The model is
//! assets/models/the_smile; without it there is no shadow man.

use bevy::prelude::*;

use crate::{
	guard::{Guard, Mode, NavGraph},
	items::Item,
	player::{Player, WorldCamera},
	story::{Outcome, RoomList, Story},
	textures::Rng,
	world::{Colliders, MapChoice}
};

/// Seconds inside before the first one, and between one and the next.
const FIRST: f32 = 60.0;
const BETWEEN: (f32, f32) = (80.0, 170.0);
/// How far off it stands (metres), and how near you can get.
const NEAR: f32 = 6.5;
const FAR: f32 = 17.0;
const SHY: f32 = 5.0;
/// Seconds of looking at it before it goes, and how long it takes to go.
const LOOKED: f32 = 1.2;
const GLITCH: f32 = 0.32;
/// Tape frames a second while it glitches: it jumps between them, never slides.
const FRAMES: f32 = 24.0;
/// It slips off unnoticed after this long unseen.
const STAY: f32 = 40.0;
/// No lamp this close to its corner (metres).
const DARK: f32 = 4.5;
/// How dark its skin is drawn, and how its eyes catch the light.
const SKIN: f32 = 0.16;
const EYES: f32 = 0.5;

pub struct SmilePlugin;

impl Plugin for SmilePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Next>()
			.add_systems(Update, (appear, lurk).chain().run_if(resource_equals(MapChoice::Abandoned)));
		if testing() {
			app.add_systems(Update, test.before(appear));
		}
	}
}

#[derive(Component)]
struct Smile {
	/// Out of the corner, into the room.
	out:    Vec3,
	looked: f32,
	age:    f32,
	/// Seconds into glitching away, once it has started, and where it stood.
	going:  Option<f32>,
	stood:  Transform
}

#[derive(Resource)]
struct Next {
	secs: f32,
	rng:  Rng
}

impl Default for Next {
	fn default() -> Self {
		let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
		Next {
			secs: FIRST,
			rng:  Rng::new(now.map(|d| d.as_nanos() as u64).unwrap_or(3))
		}
	}
}

/// Its meshes and textures, read once.
#[derive(Clone)]
struct Look {
	body:  Handle<Mesh>,
	eyes:  Handle<Mesh>,
	skin:  Handle<Image>,
	white: Handle<Image>
}

fn load(
	meshes: &mut Assets<Mesh>,
	images: &mut Assets<Image>
) -> Option<Look> {
	let dir = crate::photo::assets_dir().join("models/the_smile");
	let mut mesh = |f: &str| {
		let m = crate::backrooms::gentleman::body(&std::fs::read(dir.join(f)).ok()?)?;
		Some(meshes.add(m))
	};
	let (body, eyes) = (mesh("body.bin")?, mesh("eye.bin")?);
	let mut tex = |f: &str| Some(images.add(crate::photo::load_image(&dir.join(f), true)?));
	Some(Look {
		body,
		eyes,
		skin: tex("body.png")?,
		white: tex("eye.png")?
	})
}

/// Whether nothing solid is between two points.
fn clear(
	cols: &Colliders,
	a: Vec3,
	b: Vec3
) -> bool {
	let len = a.distance(b);
	let dir = (b - a) / len.max(1e-4);
	!cols.0.iter().filter_map(|c| c.ray(a, dir)).any(|t| t + 0.1 < len)
}

/// Whether it can stand at `p`: floor underfoot, and room for it.
fn room_to_stand(
	cols: &Colliders,
	p: Vec3
) -> bool {
	let body = (p + Vec3::new(-0.3, 0.15, -0.3), p + Vec3::new(0.3, 2.25, 0.3));
	let hit = cols.0.iter().any(|c| c.min.cmplt(body.1).all() && c.max.cmpgt(body.0).all());
	let floor = cols
		.0
		.iter()
		.filter_map(|c| c.ray(p + Vec3::Y * 0.6, Vec3::NEG_Y))
		.fold(f32::INFINITY, f32::min);
	!hit && (0.5..0.72).contains(&floor)
}

/// A dark corner on your floor: in the open from where you are, but not in your view.
/// Returns where, and the way out of the corner.
fn corner(
	rooms: &RoomList,
	cols: &Colliders,
	lamps: &[Vec3],
	floor: f32,
	eye: Vec3,
	look: Vec3,
	rng: &mut Rng
) -> Option<(Vec3, Vec3)> {
	let mut found = Vec::new();
	for (_, r) in &rooms.0 {
		if r.min.y > floor + 0.6 || r.max.y < floor + 1.0 {
			continue;
		}
		for (x, sx) in [(r.min.x, 1.0f32), (r.max.x, -1.0)] {
			for (z, sz) in [(r.min.z, 1.0f32), (r.max.z, -1.0)] {
				// As deep in the corner as it fits.
				let Some(p) = [0.45, 0.65, 0.9]
					.iter()
					.map(|d| Vec3::new(x + sx * d, floor, z + sz * d))
					.find(|p| room_to_stand(cols, *p))
				else {
					continue;
				};
				let face = p + Vec3::Y * 2.05;
				let d = Vec2::new(p.x - eye.x, p.z - eye.z).length();
				if !(NEAR..FAR).contains(&d)
					|| (face - eye).normalize_or_zero().dot(look) > 0.5
					|| lamps.iter().any(|l| l.distance(face) < DARK)
					|| !clear(cols, eye, face)
				{
					continue;
				}
				found.push((p, Vec3::new(sx, 0.0, sz).normalize()));
			}
		}
	}
	(!found.is_empty()).then(|| found[rng.below(found.len())])
}

#[allow(clippy::too_many_arguments)]
fn appear(
	mut commands: Commands,
	time: Res<Time>,
	story: Res<Story>,
	player: Res<Player>,
	rooms: Res<RoomList>,
	cols: Res<Colliders>,
	nav: Option<Res<NavGraph>>,
	guards: Query<&Guard>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	lamps: Query<(&PointLight, &GlobalTransform, &ViewVisibility)>,
	already: Query<(), With<Smile>>,
	mut next: ResMut<Next>,
	mut look: Local<Option<Option<Look>>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut images: ResMut<Assets<Image>>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let (Some(nav), Ok(cam)) = (nav, cam.single()) else { return };
	if !already.is_empty()
		|| story.outcome != Outcome::Playing
		|| story.struggle.is_some()
		|| !crate::story::inside_building(player.pos)
		|| guards.iter().any(|g| matches!(g.mode, Mode::Chase | Mode::Tackle(_)))
	{
		return;
	}
	next.secs -= time.delta_secs();
	if next.secs > 0.0 {
		return;
	}
	// Nowhere dark and hidden just now: try again in a moment.
	next.secs = 1.5;
	let lit: Vec<Vec3> = lamps
		.iter()
		.filter(|(l, _, v)| l.intensity > 500.0 && v.get())
		.map(|(_, t, _)| t.translation())
		.collect();
	let floor = nav.nodes[nav.nearest(player.pos)].y;
	if (floor - player.pos.y).abs() > 1.0 {
		return;
	}
	let (eye, ahead) = (cam.translation(), cam.forward().as_vec3());
	let Some((at, out)) = corner(&rooms, &cols, &lit, floor, eye, ahead, &mut next.rng) else {
		return;
	};
	let Some(look) = look.get_or_insert_with(|| load(&mut meshes, &mut images)).clone() else {
		next.secs = f32::INFINITY;
		return;
	};
	next.secs = next.rng.range(BETWEEN.0, BETWEEN.1);
	let skin = mats.add(StandardMaterial {
		base_color: Color::srgb(SKIN, SKIN, SKIN),
		base_color_texture: Some(look.skin.clone()),
		perceptual_roughness: 0.75,
		reflectance: 0.25,
		..default()
	});
	let eyes = mats.add(StandardMaterial {
		base_color_texture: Some(look.white.clone()),
		emissive: LinearRgba::rgb(EYES, EYES, EYES * 0.9),
		emissive_texture: Some(look.white.clone()),
		perceptual_roughness: 0.3,
		..default()
	});
	debug!("smile: in the corner at {at:.1?}, {:.0} m off", at.distance(player.pos));
	let stood = Transform::from_translation(at).looking_to(facing(at, player.pos, out), Vec3::Y);
	commands
		.spawn((
			Smile {
				out,
				looked: 0.0,
				age: 0.0,
				going: None,
				stood
			},
			stood,
			Visibility::default()
		))
		.with_children(|c| {
			c.spawn((Mesh3d(look.body.clone()), MeshMaterial3d(skin)));
			c.spawn((Mesh3d(look.eyes.clone()), MeshMaterial3d(eyes)));
		});
}

/// Square on to you.
fn facing(
	at: Vec3,
	you: Vec3,
	out: Vec3
) -> Vec3 {
	Vec3::new(you.x - at.x, 0.0, you.z - at.z).normalize_or(out)
}

fn lurk(
	mut commands: Commands,
	time: Res<Time>,
	story: Res<Story>,
	player: Res<Player>,
	cols: Res<Colliders>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	mut smiles: Query<(Entity, &mut Smile, &mut Transform, &mut Visibility)>
) {
	let Ok(cam) = cam.single() else { return };
	let dt = time.delta_secs().min(0.05);
	let (eye, ahead) = (cam.translation(), cam.forward().as_vec3());
	for (e, mut s, mut tr, mut vis) in &mut smiles {
		s.age += dt;
		if let Some(t) = s.going {
			if t >= GLITCH {
				commands.entity(e).despawn();
				continue;
			}
			s.going = Some(t + dt);
			// Held still for a tape frame at a time: torn sideways, stretched or squashed,
			// or missing, always about the spot where it stood.
			let frame = (t * FRAMES) as u64;
			let mut r = Rng::new(frame * 7919 + (s.stood.translation.x * 64.0).abs() as u64 + 1);
			*vis = if frame % 3 == 1 { Visibility::Hidden } else { Visibility::Inherited };
			let side = s.stood.right() * r.range(-0.22, 0.22);
			let scale = Vec3::new(r.range(0.7, 1.7), r.range(0.8, 1.12), 1.0);
			*tr = Transform {
				translation: s.stood.translation + side,
				rotation:    s.stood.rotation * Quat::from_rotation_y(r.range(-0.5, 0.5)),
				scale
			};
			continue;
		}
		let face = tr.translation + Vec3::Y * 2.05;
		let off = (face - eye).normalize_or_zero().dot(ahead);
		// In the view at all, and looked straight at.
		let open = off > 0.5 && clear(&cols, eye, face);
		if open && off > 0.94 {
			s.looked += dt;
		}
		if !open {
			let to = facing(tr.translation, player.pos, s.out);
			tr.look_to(to, Vec3::Y);
		}
		let dist = Vec2::new(face.x - player.pos.x, face.z - player.pos.z).length();
		if s.looked > LOOKED || dist < SHY && open {
			s.going = Some(0.0);
			s.stood = *tr;
		} else if !open && (dist < SHY || dist > FAR * 1.6 || s.age > STAY)
			|| story.outcome != Outcome::Playing
		{
			commands.entity(e).despawn();
		}
	}
}

fn testing() -> bool {
	std::env::args().any(|a| a == "--smile-test")
}

/// `--smile-test`: stand in rooms round the hospital until it turns up, look at it (a
/// picture by torchlight or without), check it goes when looked at, and when walked up to.
#[allow(clippy::too_many_arguments)]
fn test(
	mut commands: Commands,
	time: Res<Time>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<Story>,
	mut next: ResMut<Next>,
	nav: Option<Res<NavGraph>>,
	mut items: ResMut<crate::items::Inventory>,
	mut beam: Query<&mut Visibility, With<crate::viewmodel::Flashlight>>,
	mut guards: Query<&mut Guard>,
	smiles: Query<(&Smile, &Transform)>,
	mut st: Local<(usize, usize, f32, bool, usize)>,
	mut exit: MessageWriter<AppExit>
) {
	let Some(nav) = nav else { return };
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	for mut g in &mut guards {
		g.stun = 5.0;
	}
	let (round, spot, t, met, tries) = &mut *st;
	*t += time.delta_secs();
	if time.elapsed_secs() < 5.0 {
		*t = 0.0;
		return;
	}
	if *round >= 4 {
		exit.write(AppExit::Success);
		return;
	}
	// The torch in hand for the even rounds, put away for the odd.
	for mut v in &mut beam {
		*v = if *round % 2 == 0 { Visibility::Inherited } else { Visibility::Hidden };
	}
	items.selected = if *round % 2 == 0 { Item::Flashlight } else { Item::Firecrackers };
	player.vel = Vec3::ZERO;
	if let Ok((s, at)) = smiles.single() {
		let to = at.translation - player.pos;
		if !*met {
			(*met, *t) = (true, 0.0);
		}
		if let Some(g) = s.going {
			if *round < 3 && g > 0.02 && *tries == usize::MAX {
				*tries = usize::MAX - 1;
				commands
					.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
					.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/smile/glitch_{round}.png")));
			}
			return;
		}
		// Round 3 walks up to it, looking a little to one side.
		let aside = if *round == 3 { 0.6 } else { 0.0 };
		if *t > 0.5 {
			player.yaw = (-to.x).atan2(-to.z) + aside;
			player.pitch = (0.4 / to.length()).atan();
		}
		if *round == 3 && *t > 0.6 {
			player.pos += Vec3::new(to.x, 0.0, to.z).normalize_or_zero() * 4.0 * time.delta_secs();
		}
		if *round < 3 && s.looked > 0.8 && *tries != usize::MAX {
			*tries = usize::MAX;
			let _ = std::fs::create_dir_all("shots/smile");
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/smile/{round}.png")));
			info!("smile-test: round {round}, {:.1} m off, at {:.1?}", to.length(), at.translation);
		}
		return;
	}
	if *met {
		info!("smile-test: round {round} gone after {:.1} s", *t);
		(*round, *met, *t, *tries) = (*round + 1, false, 0.0, 0);
		return;
	}
	// Somewhere else, until there is a dark corner in reach.
	next.secs = next.secs.min(0.1);
	if *t > 0.35 {
		*t = 0.0;
		for _ in 0..nav.nodes.len() {
			*spot = (*spot + 7) % nav.nodes.len();
			if crate::story::inside_building(nav.nodes[*spot]) {
				break;
			}
		}
		player.pos = nav.nodes[*spot];
		player.yaw += 1.3;
		*tries += 1;
		if *tries > 120 && *tries != usize::MAX {
			warn!("smile-test: FAILED, no dark corner found");
			exit.write(AppExit::Success);
		}
	}
}
