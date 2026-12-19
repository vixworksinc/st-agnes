//! A pipe letting go in a corridor: where, when, and the valves that shut it.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn burst(
	mut commands: Commands,
	time: Res<Time>,
	mut b: ResMut<Burst>,
	player: Res<Player>,
	story: Res<Story>,
	guards: Query<&Guard>,
	mut lights: Query<(&mut Flicker, &Transform)>,
	mut noise: MessageWriter<Noise>,
	mut subs: ResMut<crate::story::Subtitles>,
	kit: Option<Res<SteamKit>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	valve_q: Query<(), With<Interactable>>
) {
	let dt = time.delta_secs();
	let test = std::env::args().any(|a| a == "--burst-test");
	if !b.started {
		b.started = true;
		b.cooldown = if test { 1.0 } else { 45.0 };
	}
	let rng = b
		.rng
		.get_or_insert_with(|| Rng::new(time.elapsed_secs().to_bits() as u64 ^ 0x5EA7));
	let roll = rng.f();
	let side_roll = rng.f();
	// A restart wiped the valves: forget the leak.
	if let Some(l) = &b.active {
		if valve_q.get(l.valves[0].0).is_err() {
			b.active = None;
			b.cooldown = 45.0;
		}
	}
	// One that went on a teammate's machine: it goes here too, at the same spot.
	let theirs = crate::net::take_events(crate::net::EV_BURST).pop();
	if b.active.is_some() {
		return;
	}
	let wall = -crate::maps::extension::CORR + crate::maps::extension::PART;
	let Some((at, out, fy)) = choose_site(
		&mut b, &player, &story, &guards, &mut noise, &mut subs, theirs, dt, test, roll, side_roll, wall
	) else {
		return;
	};

	blow_lights(&mut lights, at);
	let kit = steam_kit(kit, &mut commands, &mut meshes, &mut mats, &mut images);
	let valves = spawn_valves(&mut commands, &kit, at, out, fy);
	b.active = Some(Leak {
		at,
		out,
		valves,
		t: 0.0,
		puffs: 0.0,
		hiss: 0.0
	});
	b.cooldown = 0.0;
}

/// Where the pipe goes: a teammate's, at the same spot, or just ahead of you in a wing
/// corridor, walking, with nobody after you.
#[allow(clippy::too_many_arguments)]
fn choose_site(
	b: &mut Burst,
	player: &Player,
	story: &Story,
	guards: &Query<&Guard>,
	noise: &mut MessageWriter<Noise>,
	subs: &mut crate::story::Subtitles,
	theirs: Option<(Vec3, f32)>,
	dt: f32,
	test: bool,
	roll: f32,
	side_roll: f32,
	wall: f32
) -> Option<(Vec3, Vec3, f32)> {
	if let Some((at, _)) = theirs {
		let fy = ((at.y - 1.0) / crate::maps::extension::LEVEL).round() * crate::maps::extension::LEVEL;
		// (Its bang comes from their machine, where it happened.)
		if at.distance(player.pos) < 12.0 {
			subs.say("JESUS-!", 1.4);
		}
		let out = if crate::world::mall() { Vec3::NEG_Z } else { Vec3::Z };
		Some((at, out, fy))
	} else {
		b.cooldown -= dt;
		if b.cooldown > 0.0 || story.outcome != Outcome::Playing || story.struggle.is_some() || player.hide.is_some() {
			return None;
		}
		// Only in a wing corridor (the mall's back corridors), walking, nobody after you: every
		// minute or two.
		let p = player.pos;
		let k = (p.y / crate::maps::extension::LEVEL).round();
		let fy = k * crate::maps::extension::LEVEL;
		let mall = crate::world::mall();
		let corridor = if mall { (crate::maps::mall::plan::STAFF..crate::maps::mall::plan::Z1).contains(&p.z) } else { (-48.0..-17.0).contains(&p.x) && p.z.abs() <= 1.0 };
		if !corridor || (p.y - fy).abs() > 0.3 || (player.speed < 0.5 && !test) {
			return None;
		}
		if guards.iter().any(|g| matches!(g.mode, Mode::Chase | Mode::Tackle(_))) {
			return None;
		}
		if !test && roll > dt / 12.0 {
			return None;
		}
		// It goes just ahead of you, on the pipes along the north wall.
		let ahead = if player.vel.x.abs() > 0.1 {
			player.vel.x.signum()
		} else {
			-player.yaw.sin().signum()
		};
		let (at, out) = if mall {
			let (at, out, _) = crate::maps::mall::burst_site(p, ahead, side_roll < 0.5)?;
			(at, out)
		} else {
			let x = (p.x + ahead * 1.4).clamp(-49.0, -16.0);
			(Vec3::new(x, fy + if side_roll < 0.5 { 1.25 } else { 1.85 }, wall + 0.12), Vec3::Z)
		};
		noise.write(Noise(at, 27.0));
		subs.say("JESUS-!", 1.4);
		crate::net::share(crate::net::EV_BURST, at, 0.0);
		Some((at, out, fy))
	}
}

/// The lights along this stretch blow.
fn blow_lights(
	lights: &mut Query<(&mut Flicker, &Transform)>,
	at: Vec3
) {
	for (mut f, t) in lights.iter_mut() {
		if t.translation.distance(at) < 14.0 {
			f.dead = true;
			f.next = 45.0 + (t.translation.x * 7.3).sin().abs() * 45.0;
		}
	}
}

fn steam_kit(
	kit: Option<Res<SteamKit>>,
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> SteamKit {
	match kit {
		Some(k) => k.clone_parts(),
		None => {
			let puff = images.add(soft_puff_image());
			let k = SteamKit {
				mesh:  meshes.add(Rectangle::new(1.0, 1.0)),
				mats:  (0..6)
					.map(|i| {
						mats.add(StandardMaterial {
							base_color: Color::srgba(0.8, 0.8, 0.78, 0.34 - i as f32 * 0.055),
							base_color_texture: Some(puff.clone()),
							alpha_mode: AlphaMode::Blend,
							unlit: true,
							double_sided: true,
							cull_mode: None,
							..default()
						})
					})
					.collect(),
				wheel: meshes.add(Torus::new(0.07, 0.11)),
				red:   mats.add(StandardMaterial {
					base_color: Color::srgb(0.45, 0.06, 0.04),
					perceptual_roughness: 0.6,
					metallic: 0.6,
					..default()
				})
			};
			let parts = k.clone_parts();
			commands.insert_resource(k);
			parts
		}
	}
}

/// Two valve wheels either side of the break.
fn spawn_valves(
	commands: &mut Commands,
	kit: &SteamKit,
	at: Vec3,
	out: Vec3,
	fy: f32
) -> [(Entity, u32); 2] {
	let mut valves = [(Entity::PLACEHOLDER, 0); 2];
	// On the wall the pipe runs along, a little out from it.
	let wall = at.z - out.z * 0.12;
	for (i, dx) in [-0.9f32, 0.9].into_iter().enumerate() {
		let c = Vec3::new(at.x + dx, fy + 1.45, wall + out.z * 0.2);
		let e = commands
			.spawn((
				Mesh3d(kit.wheel.clone()),
				MeshMaterial3d(kit.red.clone()),
				Transform::from_translation(c).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
				Interactable {
					prompt: "Turn the valve".into(),
					bounds: crate::world::Aabb {
						min: c - Vec3::splat(0.25),
						max: c + Vec3::splat(0.25)
					},
					action: Action::Story(StoryAction::Valve(i))
				}
			))
			.id();
		valves[i] = (e, 0);
	}
	valves
}

/// A round, soft-edged blob (alpha falls off smoothly to nothing at the rim), so a
/// puff of steam is a fuzzy cloud and never a hard faceted ball.
fn soft_puff_image() -> Image {
	use bevy::{
		asset::RenderAssetUsages,
		render::render_resource::{Extent3d, TextureDimension, TextureFormat}
	};
	const N: u32 = 64;
	let mut data = Vec::with_capacity((N * N * 4) as usize);
	for y in 0..N {
		for x in 0..N {
			let d =
				Vec2::new(x as f32 + 0.5 - N as f32 / 2.0, y as f32 + 0.5 - N as f32 / 2.0).length() / (N as f32 / 2.0);
			data.extend_from_slice(&[255, 255, 255, (puff_alpha(d) * 255.0) as u8]);
		}
	}
	Image::new(
		Extent3d {
			width:                 N,
			height:                N,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		data,
		TextureFormat::Rgba8UnormSrgb,
		RenderAssetUsages::RENDER_WORLD
	)
}

/// Opacity at distance `d` from a puff's centre (0 centre, 1 rim): smooth to zero at the rim.
pub(super) fn puff_alpha(d: f32) -> f32 {
	let t = (1.0 - d).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}
