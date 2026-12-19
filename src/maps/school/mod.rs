//! Holloway High: the second place you can go. No guards here: the Hollow Gentleman, and eight
//! pages on the walls (`tallman`). The front doors stand open, and once you have the last page
//! the police come for you, as they do at the hospital (`endgame`): they've seen the body (`dead`).

use bevy::prelude::*;

use crate::{
	maps::extension::LEVEL,
	player::Player,
	story::{Outcome, Story, Subtitles},
	textures::Rng,
	world::{Aabb, Builder, Colliders, Mat, MapChoice}
};

pub(crate) mod build;
pub(crate) mod dress;
mod lockers;
pub(crate) mod surfaces;
mod dead;
pub mod hide;
pub mod portal;
pub mod senses;
pub mod tallman;
pub mod ways;
pub mod yard;
pub mod plan;

pub struct SchoolPlugin;

impl Plugin for SchoolPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.add_systems(
			Update,
			(
				lights,
				near_only,
				story,
				(ways::doors, ways::squeeze),
				tallman::pages,
				tallman::shared_pages,
				dead::found,
				hide::hide.after(crate::interact::interact).before(tallman::walk),
				(tallman::walk, portal::turn),
				tallman::noclip
			)
				.run_if(resource_equals(MapChoice::School))
		)
		.add_systems(Update, test.before(crate::interact::interact)
				.run_if(|| std::env::args().any(|a| a == "--school-test")));
	}
}

/// Build all of it.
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
	player.set_spawn(Vec3::new(1.5, 0.0, -24.0), std::f32::consts::PI);
	player.hide = None;
	let mut rng = Rng::new(1997);
	let mut b = Builder {
		commands:  &mut commands,
		meshes:    &mut meshes,
		colliders: &mut colliders.0
	};
	// The same night, woods and road as the hospital's.
	let plot = super::abandoned::plot(&mut b, &mut mats, &mut images, &mut rng, &assets, &cam);
	// (Kept, like the hospital's: making it is most of the wait.)
	static KEPT: std::sync::Mutex<Option<build::Kit>> = std::sync::Mutex::new(None);
	let k = {
		let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
		match kept.as_ref().filter(|k| mats.contains(&k.trim)) {
			Some(k) => k.clone(),
			None => kept.insert(kit(&mut mats, &mut images, plot)).clone()
		}
	};
	build::shell(&mut b, &k);
	ways::build(&mut b, &k, &mut Rng::new(83));
	dress::dress(&mut b, &k, &assets, &mut mats, &mut images, &mut rng);

	let rooms: Vec<(String, Aabb)> = plan::rooms()
		.iter()
		.map(|r| {
			let (a, c) = (r.side * (plan::CORR + plan::T), r.side * plan::Z);
			(
				r.name.to_string(),
				Aabb::new(
					Vec3::new(r.x0 + 0.08, r.y(), a),
					Vec3::new(r.x1 - 0.08, r.y() + 3.3, c)
				)
			)
		})
		.collect();
	b.commands.insert_resource(super::abandoned::DustBounds(vec![Aabb::new(
		Vec3::new(plan::X0, 0.0, -plan::Z),
		Vec3::new(plan::X1, LEVEL, plan::Z)
	)]));
	b.commands.insert_resource(crate::story::RoomList(rooms));
	let (nodes, edges) = plan::graph();
	// (Where he keeps his batteries: the main office.)
	let station = Vec3::new(-7.0, 0.0, -2.8);
	let office = (0..nodes.len())
		.min_by(|x, y| nodes[*x].distance(station).total_cmp(&nodes[*y].distance(station)))
		.unwrap_or(0);
	b.commands
		.insert_resource(crate::guard::NavGraph::new(nodes, edges, office, 0));
	info!("school built in {:.2}s", started.elapsed().as_secs_f32());
}

/// The school's own surfaces, over the ones it shares with the hospital.
fn kit(
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>,
	plot: super::abandoned::Plot
) -> build::Kit {
	let mut sets = crate::photo::load_sets(&[
		"brick_reclaimed",
		"wood_table_worn",
		"long_white_tiles"
	])
	.into_iter();
	let mut scan = |mats: &mut Assets<StandardMaterial>, tint: Color, tile: f32, rough: f32, or: &Mat| match sets.next() {
		Some(Some(s)) => Mat {
			handle: mats.add(StandardMaterial {
				base_color: tint,
				base_color_texture: Some(images.add(s.albedo)),
				normal_map_texture: Some(images.add(s.normal)),
				occlusion_texture: Some(images.add(s.arm)),
				// (Real depth between the bricks.)
				depth_map: s.depth.map(|d| images.add(d)),
				parallax_depth_scale: crate::parallax::scan_depth_scale(0.006),
				max_parallax_layer_count: 24.0,
				parallax_mapping_method: ParallaxMappingMethod::Relief { max_steps: 4 },
				perceptual_roughness: rough,
				..default()
			}),
			tile
		},
		_ => or.clone()
	};
	let brick = scan(mats, Color::linear_rgb(1.75, 1.55, 1.45), 1.7, 0.95, &plot.raw);
	let wood = scan(mats, Color::srgb(0.9, 0.78, 0.62), 1.8, 0.4, &plot.raw);
	let tiles = scan(mats, Color::srgb(0.85, 0.87, 0.85), 1.6, 0.35, &plot.raw);
	let floor = surfaces::terrazzo(mats, images);
	let white = surfaces::blocks(mats, images);
	let ceiling = surfaces::ceiling(mats, images);
	let mut flat = |r: f32, g: f32, b: f32, rough: f32, metal: f32| {
		mats.add(StandardMaterial {
			base_color: Color::srgb(r, g, b),
			perceptual_roughness: rough,
			metallic: metal,
			..default()
		})
	};
	let trim = flat(0.2, 0.24, 0.32, 0.55, 0.0);
	let dark = flat(0.018, 0.018, 0.022, 0.5, 0.0);
	let steel = flat(0.42, 0.43, 0.45, 0.4, 0.8);
	let line = flat(0.72, 0.7, 0.62, 0.5, 0.0);
	let red = flat(0.5, 0.08, 0.05, 0.5, 0.0);
	let yellow = flat(0.62, 0.4, 0.04, 0.6, 0.0);
	let board = flat(0.035, 0.085, 0.06, 0.85, 0.0);
	let chrome = flat(0.72, 0.73, 0.75, 0.16, 1.0);
	let lockers = lockers::paint(mats, images, [[16, 58, 118], [128, 22, 18], [20, 92, 72]]);
	// The doors: the hospital's plaster, painted.
	let painted = |mats: &mut Assets<StandardMaterial>, c: Color| {
		let mut m = mats.get(&plot.wall.handle).cloned().unwrap_or_default();
		m.base_color = c;
		Mat {
			handle: mats.add(m),
			tile:   plot.wall.tile
		}
	};
	build::Kit {
		white,
		band: painted(mats, Color::srgb(0.32, 0.45, 0.62)),
		brick,
		floor,
		wood,
		tiles,
		lino: plot.lino,
		ceiling,
		raw: plot.raw,
		glass: plot.glass,
		trim,
		dark,
		steel,
		line,
		red,
		yellow,
		board,
		chrome,
		lockers
	}
}

/// Strip lights stuttering, each in its own time.
pub(crate) fn lights(
	time: Res<Time>,
	mut tubes: Query<(&dress::Tube, &mut Visibility)>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let t = time.elapsed_secs();
	for (tube, mut v) in &mut tubes {
		// Slow spells of trouble, and within them a fast stutter.
		let spell = ((t * 0.31 + tube.seed).sin() * 0.5 + 0.5) < tube.bad;
		let x = ((t * 15.0 + tube.seed).floor() * 12.9898).sin() * 43_758.547;
		let on = !spell || x - x.floor() > 0.35 + tube.bad * 0.6;
		let want = if on { Visibility::Inherited } else { Visibility::Hidden };
		if *v != want {
			*v = want;
			if let Some(mut m) = mats.get_mut(&tube.panel) {
				m.emissive = if on { tube.glow } else { LinearRgba::BLACK };
			}
		}
	}
}

/// Desks and lockers only where you could see them: your own floor, and not too far off.
fn near_only(
	cam: Query<&GlobalTransform, With<crate::player::WorldCamera>>,
	mut loose: Query<(&Transform, &mut Visibility), With<dress::Loose>>
) {
	let Ok(cam) = cam.single() else { return };
	let eye = cam.translation();
	for (t, mut v) in &mut loose {
		let d = t.translation - eye;
		let (up, flat) = (d.y, Vec2::new(d.x, d.z).length());
		let want = if up > -5.5 && up < 3.4 && flat < 44.0 {
			Visibility::Inherited
		} else {
			Visibility::Hidden
		};
		if *v != want {
			*v = want;
		}
	}
}

/// The opening, and getting out.
fn story(
	time: Res<Time>,
	player: Res<Player>,
	mut story: ResMut<Story>,
	mut subs: ResMut<Subtitles>,
	mut controls: ResMut<crate::Controls>
) {
	if std::env::args().any(|a| a == "--shots" || a == "--school-test") {
		story.intro_done = true;
		story.intro_t = 10.0;
	}
	if !story.intro_done {
		controls.walk_only = false;
		if !controls.locked {
			return;
		}
		let before = story.intro_t;
		story.intro_t += time.delta_secs();
		let t = story.intro_t;
		if before < 2.5 && t >= 2.5 {
			subs.say("Holloway High. Shut since ninety-seven, and the front's chained up.", 4.0);
			subs.say("Eight pages, somewhere in there. Find a way in, and find them.", 3.6);
		}
		if t > 8.5 || crate::story::inside_building(player.pos) {
			story.intro_done = true;
			story.intro_t = story.intro_t.max(8.5);
		}
		return;
	}
	// (How it ends: endgame/.)
}

fn return_next(s: &mut (usize, f32)) {
	*s = (s.0 + 1, 0.0);
}

/// `--school-test` (with `--school`): is every way round clear for walking, are the files there,
/// does getting out with them end it? Then a few pictures of the place on the way.
#[allow(clippy::too_many_arguments)]
fn test(
	mut commands: Commands,
	time: Res<Time>,
	cols: Res<Colliders>,
	nav: Option<Res<crate::guard::NavGraph>>,
	mut player: ResMut<Player>,
	mut story: ResMut<Story>,
	mut controls: ResMut<crate::Controls>,
	(spots, mut hides, mut keys, mut slender, mut pres, world, mut take, mut eg, bodies, mut torch, cops): (
		Option<Res<hide::Spots>>,
		MessageWriter<crate::story::StoryAction>,
		ResMut<ButtonInput<KeyCode>>,
		ResMut<crate::slender::Slender>,
		ResMut<crate::backrooms::spawn::Presence>,
		Res<crate::backrooms::Backrooms>,
		MessageWriter<crate::slender::Take>,
		ResMut<crate::endgame::Endgame>,
		Query<&Transform, With<dead::Dead>>,
		ResMut<crate::viewmodel::FlashlightState>,
		Query<&Transform, With<crate::characters::officer::Cop>>
	),
	(pages, (mut him, mut minds), posters, high): (
		Query<&crate::slender::spawn::Page>,
		(Query<&mut crate::backrooms::gentleman::Gentleman, With<crate::backrooms::gentleman::Above>>, Query<&mut senses::Senses>),
		Query<(&Transform, &dress::Pinned)>,
		Query<(&GlobalTransform, &bevy::camera::primitives::Aabb, Entity), With<Mesh3d>>
	),
	mut s: Local<(usize, f32)>,
	mut was: Local<Vec3>,
	mut exit: MessageWriter<AppExit>
) {
	controls.locked = true;
	// (Whatever's typed at the window meanwhile is none of its business.)
	keys.reset_all();
	let (Some(nav), true) = (nav, time.elapsed_secs() > 6.0) else { return };
	let (step, since) = *s;
	// Where to stand and which way to look, for each picture.
	let views = [
		(Vec3::new(0.5, 0.0, -36.0), Vec3::new(2.0, 3.0, -8.0)),
		(Vec3::new(-4.6, LEVEL, 3.0), Vec3::new(-3.0, LEVEL + 1.35, 4.3)),
		(Vec3::new(5.5, 0.0, -25.5), Vec3::new(15.0, 1.2, -18.0)),
		(Vec3::new(-2.0, 0.0, -24.5), Vec3::new(-11.0, 1.2, -18.5)),
		(Vec3::new(1.5, 0.0, -5.0), Vec3::new(1.0, 1.5, 3.0)),
		(Vec3::new(4.0, 0.0, 0.0), Vec3::new(-30.0, 1.4, 0.0)),
		(Vec3::new(-32.0, 0.0, 2.5), Vec3::new(-50.0, 2.0, -2.0)),
		(Vec3::new(-28.0, 0.0, 2.8), Vec3::new(-16.0, 0.8, 5.5)),
		(Vec3::new(-19.2, LEVEL, -2.8), Vec3::new(-29.0, LEVEL + 1.2, -5.2)),
		(Vec3::new(-28.0, LEVEL, 2.8), Vec3::new(-17.0, LEVEL + 1.0, 5.5)),
		(Vec3::new(-10.0, 2.0 * LEVEL, 0.0), Vec3::new(-50.0, 2.0 * LEVEL + 1.2, 0.0)),
		(Vec3::new(-16.8, LEVEL, -1.0), Vec3::new(-16.0, LEVEL + 1.6, -6.0)),
		// The chained doors; the gap from the yard, up close, and from inside.
		(Vec3::new(1.5, 0.0, -11.4), Vec3::new(1.5, 1.3, -8.2)),
		(Vec3::new(3.2, 0.0, 14.5), Vec3::new(0.6, 1.4, 8.2)),
		(Vec3::new(1.1, 0.0, 10.7), Vec3::new(0.75, 0.9, 8.2)),
		(Vec3::new(1.6, 0.0, 3.6), Vec3::new(0.75, 1.1, 8.2))
	];
	// (`--school-end`: only how it ends.)
	if step < views.len() && std::env::args().any(|a| a == "--school-end") {
		story.been_inside = true;
		*s = (views.len() + 9, 0.0);
		return;
	}
	// (`--school-him`: straight to the tall man.)
	if step < views.len() && std::env::args().any(|a| a == "--school-him") {
		*s = (views.len() + 2, 0.0);
		return;
	}
	if step == 0 && since == 0.0 {
		info!(
			"school-test: {} colliders, {} pages",
			cols.0.len(),
			pages.iter().count()
		);
		let mut bad = 0;
		for (a, next) in nav.adj.iter().enumerate() {
			for b in next.iter().filter(|b| **b > a) {
				let (from, to) = (nav.nodes[a], nav.nodes[*b]);
				let n = (from.distance(to) / 0.1).ceil().max(1.0);
				for i in 0..=n as usize {
					let p = from.lerp(to, i as f32 / n);
					let (lo, hi) = (p + Vec3::new(-0.28, 0.5, -0.28), p + Vec3::new(0.28, 1.75, 0.28));
					let hit = cols.0.iter().find(|c| c.min.cmplt(hi).all() && c.max.cmpgt(lo).all());
					let under = cols.0.iter().any(|c| {
						c.min.x <= p.x && c.max.x >= p.x && c.min.z <= p.z && c.max.z >= p.z && c.max.y < p.y + 0.5 && c.max.y > p.y - 0.5
					});
					if hit.is_some() || !under {
						bad += 1;
						if bad < 15 {
							info!("school-test: BLOCKED at {p:.2} by {hit:.2?}, floor {under}");
						}
						break;
					}
				}
			}
		}
		// The gap: somebody your size can walk straight through it, and not through the front.
		let blocked = |p: Vec3| {
			let (lo, hi) = (p + Vec3::new(-0.3, 0.25, -0.3), p + Vec3::new(0.3, 1.75, 0.3));
			cols.0.iter().find(|c| c.min.cmplt(hi).all() && c.max.cmpgt(lo).all())
		};
		let way = (0..60).find_map(|i| {
			let p = Vec3::new(ways::GAP, 0.0, 11.0 - i as f32 * 0.1);
			blocked(p).map(|c| (p, *c))
		});
		info!("school-test: through the gap, blocked: {way:.2?}; the front doors shut: {}", blocked(Vec3::new(1.5, 0.0, -8.2)).is_some());
		// Every poster flat on a wall: wall behind each corner, nothing in front.
		let inside = |p: Vec3| cols.0.iter().any(|c| p.cmpge(c.min).all() && p.cmple(c.max).all());
		let mut loose = 0;
		for (t, half) in &posters {
			let n = t.rotation * Vec3::Z;
			let fine = [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().all(|(x, y)| {
				let p = t.translation + t.rotation * Vec3::new(x * half.0.x, y * half.0.y, 0.0);
				inside(p - n * 0.04) && !inside(p + n * 0.03)
			});
			if !fine {
				loose += 1;
				info!("school-test: POSTER not on clear wall at {:.2}", t.translation);
			}
		}
		info!("school-test: {loose} posters wrong of {}", posters.iter().count());
		for (t, bounds, name) in &high {
			let p = t.transform_point(bounds.center.into());
			if p.y + bounds.half_extents.y > 16.0 && p.x > -40.0 && p.x < 0.0 && p.z.abs() < 26.0 {
				info!("school-test: on the roof: {p:.1} half {:.1} {name:?}",
					bounds.half_extents);
			}
		}
		for c in &cols.0 {
			let (s, m) = (c.max - c.min, (c.min + c.max) * 0.5);
			if s.x < 0.7 && s.z < 0.7 && s.y > 4.0 && yard::inside(m.x, m.z, -0.3) && s.x > 0.2 {
				info!("school-test: TREE in the yard at {m:.1}");
			}
		}
		info!("school-test: {bad} ways blocked of {}", nav.adj.iter().map(Vec::len).sum::<usize>() / 2);
	}
	if step < views.len() {
		let (at, look) = views[step];
		player.pos = at + Vec3::Y * 0.03;
		player.vel = Vec3::ZERO;
		let d = look - (at + Vec3::Y * 1.6);
		player.yaw = (-d.x).atan2(-d.z);
		player.pitch = (d.y / Vec2::new(d.x, d.z).length()).atan();
		if since > 1.4 {
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/school{step}.png")));
			info!("school-test: picture {step}, {:.0} fps", 1.0 / time.delta_secs().max(1e-4));
			*s = (step + 1, 0.0);
			return;
		}
	} else {
		// One thing after another; each says when it's finished.
		let mut shot = |name: &str| {
			commands
				.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
				.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/school_{name}.png")));
		};
		let hall = Vec3::new(-2.0, 0.03, 0.0);
		let next = match step - views.len() {
			// Through the floor, and straight back out of the nearest door.
			0 => {
				if since == 0.0 {
					player.pos = hall;
					tallman::through(&mut pres, hall);
				}
				let down = crate::backrooms::inside(player.pos) && pres.fall.is_none() && since > 1.0;
				if down {
					let lv = world.level(0).unwrap();
					info!("school-test: in the yellow rooms, the way out {:.1} m off", lv.point_pos(1).distance(player.pos));
					shot("below");
				}
				down
			}
			1 => {
				if let Some(lv) = world.level(0).filter(|_| since > 2.5 && pres.fall.is_none() && crate::backrooms::inside(player.pos)) {
					player.pos = lv.point_pos(1) + Vec3::Y * 0.05;
				}
				let up = !crate::backrooms::inside(player.pos) && pres.fall.is_none();
				if up {
					info!("school-test: back up {:.2} m from where it was", player.pos.distance(hall));
				}
				up
			}
			// A page; then he comes. Look at him, then don't.
			2 => {
				if since == 0.0 {
					take.write(crate::slender::Take(0));
				}
				player.yaw = std::f32::consts::FRAC_PI_2;
				player.pitch = 0.0;
				since > 1.0 && slender.count() == 1
			}
			3 | 4 => {
				// Him down the corridor to the west, me at the east end.
				let Ok(mut g) = him.single_mut() else {
					player.pos = hall;
					if since > 45.0 {
						error!("school-test: FAIL he never came");
						exit.write(AppExit::error());
					}
					s.1 += time.delta_secs();
					return;
				};
				player.pos = hall;
				player.pitch = 0.0;
				let look = step - views.len() == 3;
				player.yaw = if look { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 };
				if *was == Vec3::ZERO {
					g.pos = hall + Vec3::new(if look { -11.0 } else { -14.0 }, -0.03, 0.0);
					g.path.clear();
					g.wait = 0.0;
					*was = g.pos;
					s.1 = 0.0;
				}
				for mut m in &mut minds {
					m.through = senses::Through::No;
					m.next = 99.0;
					m.hunt(hall);
				}
				let done = s.1 > 1.6;
				if done {
					info!("school-test: {} he came {:.1} m in 1.6 s", if look { "watched," } else { "not watched," }, g.pos.distance(*was));
					if look {
						shot("him");
					}
					*was = Vec3::ZERO;
				}
				done
			}
			// Into a locker, with him six metres off and coming: he never finds you.
			5 => {
				let Some(spots) = spots.as_ref() else { return };
				let i = (0..spots.0.len())
					.min_by(|a, b| spots.0[*a].out.distance(hall).total_cmp(&spots.0[*b].out.distance(hall)))
					.unwrap_or(0);
				let spot = spots.0[i];
				if since == 0.0 {
					player.pos = spot.out;
					for mut g in &mut him {
						g.pos = spot.out + Vec3::new(-6.0, -0.03, 0.0);
						g.path.clear();
						g.wait = 0.0;
					}
					hides.write(crate::story::StoryAction::Vent(i));
					*was = Vec3::splat(99.0);
				}
				if since > 1.0 && since - time.delta_secs() <= 1.0 {
					shot("locker");
				}
				if let Ok(g) = him.single() {
					let d = g.pos.distance(spot.inside);
					was.x = was.x.min(d);
					was.y = d;
				} else {
					was.y = -1.0;
				}
				let found = story.struggle.is_some() || story.outcome != Outcome::Playing;
				let done = since > 14.0 || found;
				if done {
					info!(
						"school-test: {} lockers to hide in; hidden {}, found {found}, he came within {:.1} m and is now {}",
						spots.0.len(),
						player.hide.is_some(),
						was.x,
						if was.y < 0.0 { "gone".into() } else { format!("{:.1} m off", was.y) }
					);
					player.hide = None;
					player.pos = spot.out;
				}
				done
			}
			// He gets there: the guard's struggle. Fight him off.
			6 => {
				if story.struggle.is_none() && story.escapes == 0 {
					player.pos = hall;
					for mut m in &mut minds {
						m.through = senses::Through::No;
						m.hunt(hall);
					}
				}
				if let Some(g) = &story.struggle {
					if g.t > 0.6 && g.t - time.delta_secs() <= 0.6 {
						shot("grab");
					}
				}
				keys.clear();
				keys.release(KeyCode::KeyX);
				if (since * 9.0).fract() < 0.5 && story.struggle.as_ref().is_some_and(|g| g.t > 1.0) {
					keys.press(KeyCode::KeyX);
				}
				let free = story.escapes == 1;
				if free {
					*was = him.single().map_or(Vec3::ZERO, |g| g.pos);
					info!("school-test: grabbed, and thrown off after {since:.1} s");
				}
				free
			}
			// Dazed, then at you again; and the last time he doesn't let go.
			7 => {
				if since > 0.2 && since < 0.3 {
					*was = him.single().map_or(Vec3::ZERO, |g| g.pos);
				}
				if since > 0.9 && since - time.delta_secs() <= 0.9 {
					shot("dazed");
				}
				if since > 3.0 && story.escapes == 1 {
					info!("school-test: dazed, moved {:.2} m", him.single().map_or(9.0, |g| g.pos.distance(*was)));
					story.escapes = 2;
				}
				let caught = matches!(story.outcome, Outcome::Caught(_));
				if caught {
					info!("school-test: caught after {since:.1} s: {:?}", story.outcome);
				}
				caught
			}
			8 => {
				if since > 1.2 {
					shot("caught");
				}
				since > 1.2
			}
			// Every page, still inside: not over yet. Then out of the front.
			9 => {
				for mut g in &mut him {
					g.wait = 99.0;
					g.pos = Vec3::new(-28.0, 0.0, 0.0);
				}
				for mut m in &mut minds {
					m.through = senses::Through::No;
					m.forget();
				}
				story.outcome = Outcome::Playing;
				story.tackled = false;
				controls.frozen = false;
				torch.on = true;
				if let Ok(b) = bodies.single() {
					// (Over them, from the middle of the room.)
					let room = plan::rooms().into_iter().find(|r| {
						(r.y() - b.translation.y).abs() < 0.5 && b.translation.x > r.x0 && b.translation.x < r.x1 && b.translation.z * r.side > 0.0
					});
					let mid = room.map_or(b.translation, |r| Vec3::new((r.x0 + r.x1) * 0.5, r.y(), r.side * 4.9));
					player.pos = b.translation + (mid - b.translation).clamp_length_max(2.6) + Vec3::Y * 0.03;
					let d = b.translation + Vec3::Y * 0.3 - (player.pos + Vec3::Y * 1.6);
					player.yaw = (-d.x).atan2(-d.z);
					player.pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
				}
				if since > 1.6 {
					shot("body");
					slender.got = [true; crate::slender::PAGES];
					eg.files_t = 5.0;
				}
				since > 1.6
			}
			// The police: a look at them, then out of the front doors to them, to the end of it.
			10 => {
				if eg.phase == crate::endgame::Phase::Free {
					return;
				}
				for mut g in &mut him {
					g.wait = 99.0;
				}
				let at = |t: f32| since >= t && since - time.delta_secs() < t;
				torch.on = since < 9.0;
				if since < 9.0 {
					let near: Vec<_> = cops.iter().collect();
					if near.is_empty() {
						return;
					}
					// (Close up, with the stand-off kept from starting.)
					eg.spawned = false;
					let n = ((since - 3.0).max(0.0) / 1.5) as usize;
					let c = near[[0, 1, 0, 0][n.min(3)].min(near.len() - 1)];
					let side = [*c.forward() * 2.1, *c.forward() * 2.1, *c.right() * 2.3, *c.forward() * 1.35][n.min(3)];
					player.pos = Vec3::new(c.translation.x + side.x, 0.03, c.translation.z + side.z);
					player.yaw = side.x.atan2(side.z);
					player.pitch = if n == 3 { 0.0 } else { -0.3 };
					for k in 0..4 {
						if at(4.2 + 1.5 * k as f32) && since < 9.0 {
							shot(&format!("cop{k}"));
						}
					}
					eg.spawned = true;
					if eg.held.is_some() {
						eg.held = Some(0.0);
					}
				} else if eg.held.is_none_or(|h| h < 0.2) && since < 9.4 {
					player.pos = Vec3::new(1.4, 0.03, -12.8);
					player.yaw = 0.0;
					player.pitch = 0.0;
				}
				// (Trying to run for it all the while.)
				if since > 12.0 {
					player.vel = Vec3::new(6.0, 0.0, 6.0);
				}
				for (n, t) in [12.2f32, 16.0, 26.0, 29.2, 31.8, 33.4, 36.0].into_iter().enumerate() {
					if at(t) {
						shot(&format!("stand{n}"));
					}
				}
				if story.outcome != Outcome::Playing {
					info!("school-test: {:?} after {since:.1} s, arrested {}, at {:.1}", story.outcome, story.arrested, player.pos);
				}
				story.outcome != Outcome::Playing
			}
			11 => {
				player.vel = Vec3::new(6.0, 0.0, 6.0);
				for (n, t) in [4.0f32, 12.0].into_iter().enumerate() {
					if since >= t && since - time.delta_secs() < t {
						shot(&format!("ending{n}"));
					}
				}
				if since > 13.5 {
					let off = Vec2::new(player.pos.x, player.pos.z).distance(crate::endgame::standoff::SPOT);
					info!("school-test: under the credits, {off:.2} m from where they stopped you");
					exit.write(AppExit::Success);
				}
				false
			}
			// Crept up on from behind for six seconds, he knows nothing; stood in front of, he does.
			12 => {
				let (Ok(mut g), Ok(mut m)) = (him.single_mut(), minds.single_mut()) else { return };
				torch.on = false;
				let start = Vec3::new(-6.0, 0.0, 0.0);
				if since == 0.0 || since >= 6.0 && since - time.delta_secs() < 6.0 {
					if since > 0.0 {
						info!("school-test: followed him for 6 s, {:.1} m: sure {:.2}, after me {}", g.pos.distance(start), was.x, was.y > 0.0);
					}
					(m.through, m.next, m.looking, m.near, m.roam) = (senses::Through::No, 99.0, 0.0, None, None);
					m.forget();
					(g.pos, g.wait) = (start, 0.0);
					g.path.clear();
					m.face = std::f32::consts::FRAC_PI_2;
					*was = Vec3::ZERO;
				}
				let fwd = Quat::from_rotation_y(m.face) * Vec3::NEG_Z;
				was.x = was.x.max(m.meter);
				was.y = was.y.max(if m.known.is_some() { 1.0 } else { 0.0 });
				player.yaw = m.face;
				player.pitch = 0.0;
				if since < 6.0 {
					keys.press(KeyCode::KeyC);
					player.pos = g.pos - fwd * 2.4 + Vec3::Y * 0.03;
					if since > 2.0 && since - time.delta_secs() <= 2.0 {
						shot("behind");
					}
				} else {
					player.pos = start + Vec3::new(-5.0, 0.03, 0.0);
					player.yaw = -std::f32::consts::FRAC_PI_2;
				}
				let done = since > 6.2 && was.y > 0.0 || since > 9.0;
				if done {
					info!("school-test: in front of him: after me {} in {:.1} s", was.y > 0.0, since - 6.0);
				}
				done
			}
			// Into a wall, and out of another.
			13 => {
				let (Ok(mut g), Ok(mut m)) = (him.single_mut(), minds.single_mut()) else { return };
				if since == 0.0 {
					(m.looking, m.next, m.near, m.roam) = (0.0, 0.0, None, None);
					(g.pos, g.wait) = (Vec3::new(-20.0, 0.0, 0.0), 0.0);
					g.path.clear();
					*was = Vec3::ZERO;
				}
				m.forget();
				keys.press(KeyCode::KeyC);
				torch.on = true;
				let mut see = |foot: Vec3, n: Vec3, t: f32, name: &str, player: &mut Player| {
					player.pos = foot + n * 3.4 + n.cross(Vec3::Y) * 0.8 + Vec3::Y * 0.03;
					let d = foot - player.pos;
					player.yaw = (-d.x).atan2(-d.z);
					player.pitch = 0.1;
					for (i, at) in [0.6f32, 1.4, 2.1].into_iter().enumerate() {
						if t >= at && t - time.delta_secs() < at {
							shot(&format!("{name}{i}"));
						}
					}
				};
				match m.through {
					senses::Through::In(t, foot, n) => {
						was.x = 1.0;
						see(foot, n, t, "in", &mut player);
					}
					senses::Through::Out(t, foot, n) => {
						was.y = 1.0;
						see(foot, n, t, "out", &mut player);
					}
					// (Well away meanwhile.)
					_ => player.pos = Vec3::new(-4.0, 2.0 * LEVEL + 0.03, 0.0)
				}
				let done = was.y > 0.0 && m.through == senses::Through::No || since > 45.0;
				if done {
					info!("school-test: through the wall: in {}, out {}, after {since:.1} s, at {:.1}", was.x > 0.0, was.y > 0.0, g.pos);
					m.next = 99.0;
					*was = Vec3::ZERO;
				}
				done
			}
			_ => false
		};
		if next {
			let n = match step - views.len() {
				4 => 12,
				13 => 5,
				n => n + 1
			};
			*s = (views.len() + n, 0.0);
			return;
		}
	}
	s.1 += time.delta_secs();
}
