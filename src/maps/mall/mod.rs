//! Wintergrove Mall: the third place you can go. Three floors of shops round an atrium, shut
//! for years and the power long since cut off: dark, dirty, falling apart. The hospital's guards walk it (`guard`), eight
//! security tapes lie about in the shops, and the police are waiting out front at the end.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::school::{
	dress::{Loose, Tube},
	hide, ways
};
use crate::{
	interact::{Action, Interactable},
	maps::extension::LEVEL,
	player::Player,
	slender::{spawn::Page, Slender, PAGES},
	story::{Outcome, Story, StoryAction, Subtitles},
	textures::Rng,
	world::{Aabb, Builder, Colliders, MapChoice}
};

mod build;
mod decay;
mod scare;
mod fronts;
mod goods;
pub(crate) mod kit;
pub mod plan;
mod test;

/// Is there power? Not properly: deserted in a hurry and left, most of it's dead, but a lamp
/// in every few still comes on (stuttering), and the odd sign or screen still glows. `true`
/// brings all of it back.
pub const POWER: bool = false;

/// Where a pipe can go in the back corridor you're in, just ahead of `x`: the spot on the pipe,
/// out from its wall, and the floor. None if you're not in one.
pub fn burst_site(
	p: Vec3,
	ahead: f32,
	high: bool
) -> Option<(Vec3, Vec3, f32)> {
	let f = (p.y / crate::maps::extension::LEVEL).round();
	let fy = f * crate::maps::extension::LEVEL;
	if !(plan::STAFF + 0.3..plan::Z1 - 0.2).contains(&p.z) || (p.y - fy).abs() > 0.3 || f < 0.0 || f as usize >= plan::FLOORS {
		return None;
	}
	let x = (p.x + ahead * 1.6).clamp(decay::PIPES.0 + 1.0, decay::PIPES.1 - 1.0);
	// The valves either side need the wall clear.
	if ![x - 0.9, x, x + 0.9].into_iter().all(|x| decay::far_clear(f as usize, x)) {
		return None;
	}
	let (h, r) = decay::PIPE_AT[high as usize];
	Some((Vec3::new(x, fy + h, plan::Z1 - 0.13 - r), Vec3::NEG_Z, fy))
}
/// The share of lamps still going, and of the glowing bits (signs, screens, LEDs).
pub const SURVIVE: f32 = 0.13;
pub const STILL_LIT: f32 = 0.12;

/// The fittings of the lamps still going: their glow stays when the rest goes dark.
pub static SURVIVORS: std::sync::Mutex<Vec<AssetId<StandardMaterial>>> = std::sync::Mutex::new(Vec::new());

pub struct MallPlugin;

impl Plugin for MallPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(
			Update,
			(
				super::school::lights,
				near_only,
				story,
				ways::doors,
				tapes,
				shared_tapes,
				scare::escalator,
				hide::hide.after(crate::interact::interact)
			)
				.run_if(resource_equals(MapChoice::Mall))
		)
		.add_systems(
			Update,
			test::run
				.before(crate::interact::interact)
				.run_if(|| std::env::args().any(|a| a == "--mall-test"))
		)
		.add_systems(PostUpdate, test::keep.run_if(|| std::env::args().any(|a| a == "--mall-test")));
	}
}

/// Where a tape could have been left, by shop.
#[derive(Resource)]
pub struct Tapes(Vec<(&'static str, Vec3)>);

#[allow(clippy::too_many_arguments)]
pub fn build(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut colliders: ResMut<Colliders>,
	mut player: ResMut<Player>,
	cam: Query<Entity, With<crate::player::WorldCamera>>,
	assets: Res<AssetServer>
) {
	let started = std::time::Instant::now();
	player.set_spawn(Vec3::new(1.5, 0.0, -24.0), PI);
	player.hide = None;
	let mut rng = Rng::new(1999);
	let mut b = Builder {
		commands:  &mut commands,
		meshes:    &mut meshes,
		colliders: &mut colliders.0
	};
	super::abandoned::plot(&mut b, &mut mats, &mut images, &mut rng, &assets, &cam);
	clear_ground(&mut commands, &mut colliders.0);
	// Every material from here on is the mall's: with the power off, none of it glows.
	let theirs: std::collections::HashSet<AssetId<StandardMaterial>> = mats.ids().collect();
	SURVIVORS.lock().unwrap_or_else(|e| e.into_inner()).clear();
	static KEPT: std::sync::Mutex<Option<kit::Look>> = std::sync::Mutex::new(None);
	let look = {
		let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
		match kept.as_ref().filter(|k| mats.contains(&k.mats[&kit::M::White].0)) {
			Some(k) => k.clone(),
			None => {
				let block = super::school::surfaces::blocks(&mut mats, &mut images);
				kept.insert(kit::look(&mut mats, &mut images, &block)).clone()
			}
		}
	};
	let mut p = fronts::Build {
		commands: &mut commands,
		meshes:   &mut meshes,
		mats:     &mut mats,
		images:   &mut images,
		assets:   &assets,
		look:     &look,
		rng:      &mut rng,
		lot:      kit::Lot {
			geo:  Default::default(),
			cols: &mut colliders.0
		},
		tapes:    Vec::new(),
		spots:    Vec::new()
	};
	build::shell(&mut p);
	p.lot.flush(p.commands, p.meshes, &look);
	// (A mesh for each few shops: what's out of sight needn't be drawn.)
	for (i, u) in plan::units().iter().enumerate() {
		fronts::front(&mut p, u);
		goods::furnish(&mut p, u);
		if i % 2 == 1 {
			p.lot.flush(p.commands, p.meshes, &look);
		}
	}
	p.lot.flush(p.commands, p.meshes, &look);
	decay::decay(&mut p);
	let (tapes, spots) = (std::mem::take(&mut p.tapes), std::mem::take(&mut p.spots));
	if !POWER {
		let alive: std::collections::HashSet<_> = SURVIVORS.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect();
		// The fittings everything shares (the warm and cool discs) are all dead.
		let shared: std::collections::HashSet<_> = look.mats.values().map(|(h, _)| h.id()).collect();
		let mut luck = Rng::new(4242);
		for (id, m) in mats.iter_mut() {
			if m.emissive == LinearRgba::BLACK || alive.contains(&id) {
				continue;
			}
			if !theirs.contains(&id) && (shared.contains(&id) || !luck.chance(STILL_LIT)) {
				m.emissive = LinearRgba::BLACK;
				m.emissive_texture = None;
			}
		}
	}
	commands.insert_resource(Tapes(tapes));
	commands.insert_resource(hide::Spots(spots));

	// Air full of dust, so the moon through the boards and the broken dome shows as rays.
	if std::env::var("NOFOG").is_err() {
		let density = images.add(crate::textures::fog_density(48, 1999));
		commands.spawn((
			bevy::light::FogVolume {
				density_factor: 0.09,
				density_texture: Some(density),
				scattering: 0.65,
				absorption: 0.03,
				scattering_asymmetry: 0.55,
				light_tint: Color::srgb(0.75, 0.84, 1.0),
				light_intensity: 1.0,
				..default()
			},
			Transform::from_xyz((plan::X0 + plan::X1) * 0.5, build::TOP * 0.5, (plan::Z0 + plan::Z1) * 0.5)
				.with_scale(Vec3::new(plan::X1 - plan::X0, build::TOP, plan::Z1 - plan::Z0))
		));
	}
	// Dust hanging in the air everywhere inside: the shops and the back corridors too.
	commands.insert_resource(super::abandoned::DustBounds(vec![Aabb::new(
		Vec3::new(plan::X0, 0.0, plan::Z0),
		Vec3::new(plan::X1, build::TOP, plan::Z1)
	)]));
	let rooms = plan::units()
		.iter()
		.filter(|u| u.open())
		.map(|u| {
			let (a, b) = (Vec3::new(u.x0 + 0.1, u.y(), u.z(0.2)), Vec3::new(u.x1 - 0.1, u.y() + 3.5, u.z(plan::DEEP)));
			(u.name.to_string(), Aabb::new(a.min(b), a.max(b)))
		})
		.collect();
	commands.insert_resource(crate::story::RoomList(rooms));
	let (nodes, edges) = plan::graph();
	let station = Vec3::new(-8.0, 0.0, -4.0);
	let office = (0..nodes.len())
		.min_by(|x, y| nodes[*x].distance(station).total_cmp(&nodes[*y].distance(station)))
		.unwrap_or(0);
	commands.insert_resource(crate::guard::NavGraph::new(nodes, edges, office, 0));
	info!("mall built in {:.2}s, {} colliders", started.elapsed().as_secs_f32(), colliders.0.len());
}

/// What the clearing has lying where the mall stands: the hospital's only half as deep.
fn clear_ground(
	commands: &mut Commands,
	cols: &mut [Aabb]
) {
	let (a, b) = crate::story::building();
	let within = move |lo: Vec3, hi: Vec3| {
		let m = (lo + hi) * 0.5;
		let s = hi - lo;
		m.x > a.x - 1.0 && m.x < b.x + 1.0 && m.z > a.y && m.z < b.y + 1.0 && s.x < 9.0 && s.z < 9.0
	};
	// (Moved away and not taken out: they're known by their number.)
	for c in cols.iter_mut().filter(|c| within(c.min, c.max)) {
		*c = Aabb::new(Vec3::splat(-9999.0), Vec3::splat(-9999.0));
	}
	commands.queue(move |world: &mut World| {
		let mut q = world.query_filtered::<(Entity, &Transform, Option<&Mesh3d>), (Without<ChildOf>, Without<Camera>, Without<crate::body::BodyPart>, Or<(With<Mesh3d>, With<WorldAssetRoot>, With<Interactable>)>)>();
		let all: Vec<(Entity, Transform, Option<Handle<Mesh>>)> = q.iter(world).map(|(e, t, m)| (e, *t, m.map(|m| m.0.clone()))).collect();
		let meshes = world.resource::<Assets<Mesh>>();
		let gone: Vec<Entity> = all
			.into_iter()
			.filter(|(_, t, m)| match m.as_ref().and_then(|m| meshes.get(m)).and_then(|m| {
				use bevy::camera::primitives::MeshAabb;
				m.get_aabb()
			}) {
				Some(a) => {
					let c = t.transform_point(a.center.into());
					let h = Vec3::from(a.half_extents) * t.scale;
					let h = Vec3::splat(h.x.max(h.z));
					within(c - h, c + h)
				}
				None => m.is_none() && within(t.translation, t.translation)
			})
			.map(|(e, ..)| e)
			.collect();
		info!("mall: {} things cleared off the ground (your body kept)", gone.len());
		for e in gone {
			world.entity_mut(e).despawn();
		}
	});
}

/// Furniture only where you could see it: across the atrium, yes; in a shop on another floor, no.
fn near_only(
	cam: Query<&GlobalTransform, With<crate::player::WorldCamera>>,
	mut loose: Query<(&Transform, &mut Visibility), With<Loose>>
) {
	let Ok(cam) = cam.single() else { return };
	let eye = cam.translation();
	for (t, mut v) in &mut loose {
		let p = t.translation;
		let flat = Vec2::new(p.x - eye.x, p.z - eye.z).length();
		let same = (p.y - eye.y + 1.6).abs() < 3.0;
		let open = p.z > plan::NORTH && p.z < plan::SOUTH;
		let outside = !crate::story::inside_building(p);
		let want = if outside || flat < 60.0 && (same || open) {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
		if *v != want {
			*v = want;
		}
	}
}

/// The opening, and the way in round the back.
fn story(
	time: Res<Time>,
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut controls: ResMut<crate::Controls>,
	mut said: Local<bool>
) {
	if std::env::args().any(|a| a == "--shots" || a == "--mall-test") {
		story.intro_done = true;
		story.intro_t = 10.0;
		return;
	}
	if !story.intro_done {
		controls.walk_only = false;
		*said = false;
		if !controls.locked {
			return;
		}
		let before = story.intro_t;
		story.intro_t += time.delta_secs();
		let t = story.intro_t;
		if before < 2.5 && t >= 2.5 {
			subs.say("Wintergrove. Shut in ninety-nine, and they still pay three men to walk round it.", 4.4);
			subs.say("Eight security tapes, left about in the shops. I want to know what's on them.", 4.0);
		}
		if t > 8.5 || crate::story::inside_building(player.pos) {
			story.intro_done = true;
			story.intro_t = story.intro_t.max(8.5);
		}
		return;
	}
	let p = player.pos;
	if !*said && !story.been_inside && p.z > plan::Z1 && (p.x + 1.1).abs() < 7.0 && p.z < plan::Z1 + 8.0 {
		*said = true;
		subs.say("The loading door's jammed part way. I could crouch and get under it.", 3.6);
	}
}

/// The eight tapes, each in a shop of its own, the same for everyone in the game.
#[allow(clippy::too_many_arguments)]
fn tapes(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	spots: Option<Res<Tapes>>,
	title: Res<crate::title::Title>,
	net: Res<crate::net::Net>,
	there: Query<(), With<Page>>
) {
	let Some(spots) = spots else { return };
	if !there.is_empty() || title.on || (crate::net::is_client() && !net.ready) {
		return;
	}
	let mut rng = Rng::new(crate::archives::file_seed());
	let mut order: Vec<usize> = (0..spots.0.len()).collect();
	for i in (1..order.len()).rev() {
		order.swap(i, rng.below(i + 1));
	}
	let shell = mats.add(StandardMaterial {
		base_color: Color::srgb(0.025, 0.025, 0.028),
		perceptual_roughness: 0.42,
		..default()
	});
	let window = mats.add(StandardMaterial {
		base_color: Color::srgb(0.16, 0.14, 0.12),
		perceptual_roughness: 0.1,
		..default()
	});
	let reel = mats.add(StandardMaterial {
		base_color: Color::srgb(0.86, 0.86, 0.84),
		perceptual_roughness: 0.5,
		..default()
	});
	let mut used: Vec<&str> = Vec::new();
	let mut on = [0usize; plan::FLOORS];
	for i in order {
		let (shop, at) = spots.0[i];
		let floor = ((at.y / LEVEL) as usize).min(plan::FLOORS - 1);
		if used.len() == PAGES || used.contains(&shop) || on[floor] >= 3 {
			continue;
		}
		let n = used.len();
		info!("mall: tape {n} in {shop} at {at:.1}");
		let hand = kit::Hand {
			font:  "segoepr.ttf",
			space: 0.0,
			lean:  0.0,
			mark:  kit::Mark::None
		};
		let (w, ink) = kit::write(&format!("CAM {}   11/09/99", n + 1), hand, 64);
		let (pw, ph) = (512usize, 96usize);
		let mut data = Vec::with_capacity(pw * ph * 4);
		for y in 0..ph {
			for x in 0..pw {
				let (u, v) = ((x as i32 - 24) * 64 / 54, (y as i32 - 22) * 64 / 54);
				let a = if u >= 0 && v >= 0 && (u as usize) < w && v < 64 { ink[v as usize * w + u as usize] } else { 0.0 };
				let line = if y < 12 { [176.0, 40.0, 36.0] } else { [232.0, 228.0, 214.0] };
				data.extend(line.map(|c: f32| (c * (1.0 - a) + 24.0 * a) as u8));
				data.push(255);
			}
		}
		let t = kit::picture(&mut images, pw, ph, data);
		let label = mats.add(StandardMaterial {
			base_color_texture: Some(t),
			perceptual_roughness: 0.8,
			..default()
		});
		let turn = rng.range(-0.7, 0.7);
		let half = Vec3::new(0.16, 0.0, 0.16);
		commands
			.spawn((
				Page {
					index:  n,
					bounds: Aabb::new(at - half - Vec3::Y * 0.02, at + half + Vec3::Y * 0.12),
					taken:  false
				},
				Mesh3d(meshes.add(Cuboid::new(0.188, 0.026, 0.104))),
				MeshMaterial3d(shell.clone()),
				Transform::from_translation(at + Vec3::Y * 0.0135).with_rotation(Quat::from_rotation_y(turn)),
				Visibility::default()
			))
			.with_children(|p| {
				let up = Quat::from_rotation_x(-PI * 0.5);
				p.spawn((
					Mesh3d(meshes.add(Rectangle::new(0.15, 0.028))),
					MeshMaterial3d(label),
					Transform::from_xyz(0.0, 0.0134, 0.034).with_rotation(up)
				));
				p.spawn((
					Mesh3d(meshes.add(Rectangle::new(0.12, 0.04))),
					MeshMaterial3d(window.clone()),
					Transform::from_xyz(0.0, 0.0134, -0.012).with_rotation(up)
				));
				for x in [-0.035, 0.035] {
					p.spawn((
						Mesh3d(meshes.add(Circle::new(0.012))),
						MeshMaterial3d(reel.clone()),
						Transform::from_xyz(x, 0.0137, -0.012).with_rotation(up)
					));
				}
			});
		used.push(shop);
		on[floor] += 1;
	}
	if used.len() < PAGES {
		error!("mall: only {} tapes found a place", used.len());
	}
}

/// A tape someone else took is gone from here too, and counts.
fn shared_tapes(
	mut events: MessageReader<StoryAction>,
	mut slender: ResMut<Slender>,
	mut subs: ResMut<Subtitles>,
	mut pages: Query<(&mut Page, &mut Visibility)>
) {
	for e in events.read() {
		let (StoryAction::Page(i), _) = e.split() else { continue };
		let i = i % PAGES;
		if slender.got[i] {
			continue;
		}
		slender.got[i] = true;
		slender.counter = 8.0;
		for (mut p, mut v) in &mut pages {
			if p.index == i {
				p.taken = true;
				*v = Visibility::Hidden;
			}
		}
		subs.say(&format!("They've found a tape. {} of {PAGES}.", slender.count()), 3.0);
	}
}

/// The front doors, chained: glass in black frames. The right-hand pair opens for the police.
fn front_doors(p: &mut fronts::Build) {
	let z = plan::Z0 - 0.2;
	let one = [1.0f32; 4];
	let col = p.lot.cols.len();
	p.lot.hard(Vec3::new(0.0, 0.0, z - 0.05), Vec3::new(3.0, 2.6, z + 0.05));
	p.commands.insert_resource(ways::FrontDoors(col));
	p.lot.hard(Vec3::new(-3.0, 0.0, z - 0.05), Vec3::new(0.0, 2.6, z + 0.05));
	let (mut frame, mut glass) = (kit::Geo::default(), kit::Geo::default());
	let (w, h) = (0.73f32, 1.26f32);
	for s in [-1.0f32, 1.0] {
		frame.bx(Vec3::new(s * w, -h, -0.025), Vec3::new(s * (w - 0.07), h, 0.025), one);
		frame.bx(Vec3::new(-w, s * h, -0.025), Vec3::new(w, s * (h - if s < 0.0 { 0.2 } else { 0.08 }), 0.025), one);
		frame.rod(Vec3::new(-w + 0.1, -0.16, s * 0.07), Vec3::new(w - 0.1, -0.16, s * 0.07), 0.016, 10, one);
		for x in [-w + 0.1, w - 0.1] {
			frame.rod(Vec3::new(x, -0.16, 0.0), Vec3::new(x, -0.16, s * 0.07), 0.012, 8, one);
		}
	}
	glass.bx(Vec3::new(-w + 0.07, -h + 0.2, -0.005), Vec3::new(w - 0.07, h - 0.08, 0.005), one);
	let (frame, glass) = (p.meshes.add(frame.mesh(1.0)), p.meshes.add(glass.mesh(1.0)));
	let (black, clear) = (p.look.mats[&kit::M::Black].0.clone(), p.look.mats[&kit::M::Glass].0.clone());
	for (i, x) in [-2.25f32, -0.75, 0.75, 2.25].into_iter().enumerate() {
		let shut = Transform::from_xyz(x, h + 0.02, z);
		let mut e = p.commands.spawn((Mesh3d(frame.clone()), MeshMaterial3d(black.clone()), shut));
		e.with_children(|c| {
			c.spawn((Mesh3d(glass.clone()), MeshMaterial3d(clear.clone()), bevy::light::NotShadowCaster, Transform::default()));
		});
		if i >= 2 {
			// (Swung out on its outer edge.)
			let (hinge, turn) = if i == 2 { (0.02f32, 1.35f32) } else { (2.98, -1.35) };
			let out = Quat::from_rotation_y(turn) * Vec3::new(w * if i == 2 { 1.0 } else { -1.0 }, 0.0, 0.0);
			e.insert(ways::Leaf(Some(
				Transform::from_translation(Vec3::new(hinge, h + 0.02, z) + out).with_rotation(Quat::from_rotation_y(turn))
			)));
		}
	}
	let steel = p.look.mats[&kit::M::Steel].0.clone();
	let link = p.meshes.add(Torus::new(0.014, 0.026));
	for i in 0..13 {
		let a = i as f32 / 12.0 * 2.0 - 1.0;
		let turn = Quat::from_rotation_z(a * 0.5) * Quat::from_rotation_x(if i % 2 == 0 { 0.0 } else { 1.57 });
		p.commands.spawn((
			Mesh3d(link.clone()),
			MeshMaterial3d(steel.clone()),
			Transform::from_xyz(1.5 + a * 0.22, 1.06 + a * a * 0.09, z - 0.085).with_rotation(turn),
			ways::Leaf(None)
		));
	}
	p.commands.spawn((
		Transform::default(),
		ways::Leaf(None),
		Interactable {
			prompt: "Try the doors".into(),
			bounds: Aabb::new(Vec3::new(-3.0, 0.0, z - 0.15), Vec3::new(3.0, 2.6, z + 0.06)),
			action: Action::Story(StoryAction::TryDoor)
		}
	));
}
