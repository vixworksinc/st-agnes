//! The floor itself: white walls, green carpet, a ceiling of light, and a room of desks.
//! None of it is on the room list, so nothing the rest of the building scatters about (the
//! filing cabinets above all) can ever end up here.

use super::*;

/// Floor to ceiling.
pub const HIGH: f32 = 3.0;
/// The light switch, on the room's east wall by the door.
pub const SWITCH: Vec3 = Vec3::new(-33.17, TOP + 1.25, 1.35);
/// How brightly the ceiling panels glow.
pub const PANEL: LinearRgba = LinearRgba::rgb(14.0, 15.0, 14.6);
/// How much the white walls and ceiling give back, with the lights on: the light goes
/// everywhere in here, and the people stand out against it.
pub const GLOW: LinearRgba = LinearRgba::rgb(1.5, 1.62, 1.56);

type Mat = Handle<StandardMaterial>;

struct Put<'a, 'w, 's> {
	commands: &'a mut Commands<'w, 's>,
	meshes:   &'a mut Assets<Mesh>,
	cols:     &'a mut Vec<Aabb>
}

impl Put<'_, '_, '_> {
	/// A solid box.
	fn solid(
		&mut self,
		min: Vec3,
		max: Vec3,
		m: &Mat
	) {
		self.deco(min, max, m);
		self.cols.push(Aabb::new(min, max));
	}

	fn deco(
		&mut self,
		min: Vec3,
		max: Vec3,
		m: &Mat
	) {
		self.commands.spawn((
			Mesh3d(self.meshes.add(Cuboid::from_size(max - min))),
			MeshMaterial3d(m.clone()),
			Transform::from_translation((min + max) * 0.5)
		));
	}

	/// A wall, floor to ceiling, with a grey skirting on both sides.
	fn wall(
		&mut self,
		x: (f32, f32),
		z: (f32, f32),
		m: &Mat,
		skirt: &Mat
	) {
		self.solid(Vec3::new(x.0, TOP, z.0), Vec3::new(x.1, TOP + HIGH, z.1), m);
		self.deco(
			Vec3::new(x.0 - 0.012, TOP, z.0 - 0.012),
			Vec3::new(x.1 + 0.012, TOP + 0.11, z.1 + 0.012),
			skirt
		);
	}
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<StandardMaterial>>,
	mut images: ResMut<Assets<Image>>,
	mut sources: ResMut<Assets<AudioSource>>,
	mut cols: ResMut<Colliders>,
	nav: Option<Res<crate::guard::NavGraph>>,
	mut existing: Option<ResMut<Floor>>
) {
	// (The guards' graph comes with the building: gone for a moment when it's rebuilt.)
	if nav.is_none() {
		if existing.take().is_some() {
			commands.remove_resource::<Floor>();
		}
		return;
	}
	if existing.is_some() {
		return;
	}
	let mut rng = Rng::new(20_26);
	let mut flat = |r: f32, g: f32, b: f32, rough: f32| {
		mats.add(StandardMaterial {
			base_color: Color::srgb(r, g, b),
			perceptual_roughness: rough,
			..default()
		})
	};
	let white = flat(0.86, 0.87, 0.85, 0.62);
	let ceiling = flat(0.8, 0.81, 0.8, 0.9);
	let room_white = flat(0.86, 0.87, 0.85, 0.7);
	let hall_white = flat(0.86, 0.87, 0.85, 0.7);
	let skirt = flat(0.42, 0.45, 0.45, 0.5);
	let carpet = flat(0.1, 0.23, 0.15, 1.0);
	let top = flat(0.88, 0.88, 0.85, 0.35);
	let divider = flat(0.13, 0.3, 0.24, 0.95);
	let plastic = flat(0.7, 0.71, 0.67, 0.45);
	let dark = flat(0.02, 0.03, 0.035, 0.12);
	let chair = flat(0.08, 0.1, 0.1, 0.8);
	let steel = flat(0.5, 0.51, 0.52, 0.4);
	let concrete = flat(0.34, 0.33, 0.31, 0.95);
	let grey = flat(0.5, 0.51, 0.5, 0.95);

	let mut b = Put {
		commands: &mut commands,
		meshes:   &mut meshes,
		cols:     &mut cols.0
	};
	let up = TOP + HIGH;

	// ---- the shell: plain concrete from outside, on the old roof
	for (x, z) in [
		((-52.28, -12.02), (-8.28, -8.0)),
		((-52.28, -12.02), (8.0, 8.28)),
		((-52.28, -52.0), (-8.0, 8.0)),
		((-12.3, -12.02), (-8.0, 8.0))
	] {
		b.solid(Vec3::new(x.0, TOP, z.0), Vec3::new(x.1, up, z.1), &white);
		// (A skin outside it, or it would shine white over the woods.)
		let (dx, dz) = if x.1 - x.0 > 1.0 { (0.0, 0.02 * z.0.signum()) } else { (if x.0 < -30.0 { -0.02 } else { 0.02 }, 0.0) };
		b.deco(
			Vec3::new(x.0 + dx - 0.001, TOP, z.0 + dz),
			Vec3::new(x.1 + dx + 0.001, up, if dz == 0.0 { z.1 } else { z.0 + dz + 0.25 }),
			&concrete
		);
	}
	b.solid(Vec3::new(-52.3, up + 0.02, -8.3), Vec3::new(-12.0, up + 0.35, 8.3), &concrete);
	// The ceiling: over the room, the dark stretch outside it, and the corridor.
	b.deco(Vec3::new(-52.0, up, -8.0), Vec3::new(-33.1, up + 0.02, 8.0), &room_white);
	b.deco(Vec3::new(-33.1, up, -8.0), Vec3::new(-30.5, up + 0.02, 8.0), &ceiling);
	b.deco(Vec3::new(-30.5, up, -8.0), Vec3::new(-12.3, up + 0.02, 8.0), &hall_white);
	// The room's own walls, inside the shell.
	b.deco(Vec3::new(-52.0, TOP, -8.0), Vec3::new(-51.98, up, 8.0), &room_white);
	for (z0, z1) in [(-8.0, -7.98), (7.98, 8.0)] {
		b.deco(Vec3::new(-52.0, TOP, z0), Vec3::new(-33.15, up, z1), &room_white);
	}
	b.deco(Vec3::new(-30.4, TOP, 7.98), Vec3::new(-24.6, up, 8.0), &hall_white);
	b.deco(Vec3::new(-12.32, TOP, -8.0), Vec3::new(-12.3, up, 1.2), &hall_white);

	// ---- the stairs come up inside a bare grey box
	b.wall((-18.5, -18.3), (-8.0, -1.2), &hall_white, &skirt);
	// Over the flight down, so nobody steps off the landing into it.
	b.solid(Vec3::new(-15.4, TOP, -6.4), Vec3::new(-15.2, TOP + 1.05, -2.4), &grey);
	b.solid(Vec3::new(-18.3, TOP, -2.45), Vec3::new(-15.2, TOP + 1.05, -2.3), &grey);
	// Its wall to the corridor, with a doorway (no door).
	b.wall((-18.5, -16.0), (-1.4, -1.2), &hall_white, &skirt);
	b.wall((-14.6, -12.3), (-1.4, -1.2), &hall_white, &skirt);
	b.solid(Vec3::new(-16.0, TOP + 2.2, -1.4), Vec3::new(-14.6, up, -1.2), &hall_white);

	// ---- the corridor: west, a turn south, west again, north again. Nothing on the walls.
	let c = 1.2;
	b.wall((-24.6, -12.3), (c, c + 0.2), &hall_white, &skirt);
	b.wall((-27.2, -18.5), (-c - 0.2, -c), &hall_white, &skirt);
	b.wall((-24.6, -24.4), (c + 0.2, 8.0), &hall_white, &skirt);
	b.wall((-27.2, -27.0), (-c, 5.5), &hall_white, &skirt);
	b.wall((-30.6, -27.2), (5.3, 5.5), &hall_white, &skirt);
	b.wall((-30.6, -30.4), (-c - 0.2, 5.3), &white, &skirt);
	b.wall((-33.0, -30.4), (-c - 0.2, -c), &white, &skirt);
	// The room's wall, and the way in.
	b.wall((-33.15, -33.0), (-8.0, -0.8), &white, &skirt);
	b.wall((-33.15, -33.0), (0.8, 8.0), &white, &skirt);
	b.solid(Vec3::new(-33.15, TOP + 2.2, -0.8), Vec3::new(-33.0, up, 0.8), &white);
	for z in [-0.84, 0.8] {
		b.deco(Vec3::new(-33.18, TOP, z), Vec3::new(-32.97, TOP + 2.24, z + 0.04), &skirt);
	}

	// ---- carpet, wall to wall, but for the stairs' hole
	for (x, z) in [((-52.0, -18.3), (-8.0, 8.0)), ((-18.3, -12.3), (-2.3, 8.0))] {
		b.deco(Vec3::new(x.0, TOP - 0.02, z.0), Vec3::new(x.1, TOP + 0.012, z.1), &carpet);
	}

	// ---- the light switch, and a notice over it
	b.deco(
		SWITCH - Vec3::new(0.015, 0.075, 0.05),
		SWITCH + Vec3::new(0.02, 0.075, 0.05),
		&plastic
	);
	b.deco(SWITCH - Vec3::new(0.035, 0.03, 0.012), SWITCH + Vec3::new(0.0, 0.01, 0.012), &top);
	notice(&mut b, &mut mats, &mut images);
	let switch = b
		.commands
		.spawn((
			Transform::from_translation(SWITCH),
			Interactable {
				prompt: "Turn on the lights".into(),
				bounds: Aabb::new(SWITCH - Vec3::new(0.12, 0.2, 0.18), SWITCH + Vec3::new(0.05, 0.2, 0.18)),
				action: Action::Story(StoryAction::TopLights)
			}
		))
		.id();

	// ---- lights: the room's four banks from the back to the door, and the corridor's
	let room = (0..crowd::ROWS)
		.map(|i| {
			let x = -48.6 + i as f32 * 4.1;
			let m = panel(&mut mats, false);
			let mut lamps = Vec::new();
			for z in [-6.0f32, -2.0, 2.0, 6.0] {
				panel_at(&mut b, x, z, (2.2, 1.3), &m);
			}
			for z in [-5.0f32, 0.0, 5.0] {
				lamps.push(lamp(&mut b, Vec3::new(x, up - 0.05, z), 1.3, 330_000.0, false));
			}
			(lamps, m)
		})
		.collect();
	let m = panel(&mut mats, true);
	let mut lamps = Vec::new();
	// (The last stretch, up to the room, has none.)
	for (x, z) in [
		(-15.3, 0.0),
		(-19.8, 0.0),
		(-25.8, 0.0),
		(-25.8, 6.7)
	] {
		panel_at(&mut b, x, z, (1.5, 0.75), &m);
		lamps.push(lamp(&mut b, Vec3::new(x, up - 0.05, z), 1.2, 120_000.0, true));
	}

	// ---- the desks, and who's at them
	let mut desks = Vec::new();
	let mut shape = Shape::default();
	let black = mats.add(StandardMaterial {
		base_color: Color::BLACK,
		perceptual_roughness: 1.0,
		reflectance: 0.0,
		unlit: true,
		..default()
	});
	for row in 0..crowd::ROWS {
		for across in 0..crowd::ACROSS {
			let s = crowd::seat(row, across);
			desk(&mut b, s, &top, &divider, &plastic, &dark);
			desks.push(Aabb::new(
				s + Vec3::new(0.42, 0.0, -0.75),
				s + Vec3::new(1.16, 1.2, 0.75)
			));
			office_chair(&mut b, s, &chair, &steel);
			let root = b
				.commands
				.spawn((
					Transform::from_translation(s).with_scale(Vec3::splat(rng.range(0.84, 0.93))),
					Visibility::Hidden,
					crowd::Person::new(row, across, &mut rng),
					Gait::default()
				))
				.id();
			crate::characters::outline(b.commands, b.meshes, &black, root, &mut shape.0);
		}
	}
	for d in &desks {
		b.cols.push(*d);
	}
	commands.insert_resource(Floor {
		stage: Stage::Dark,
		t: 0.0,
		below: 0.0,
		room,
		hall: (lamps, m),
		white: (room_white, hall_white),
		switch,
		desks,
		sounds: sound::Sounds::new(&mut sources)
	});
}

/// The body's meshes, made once and used twenty times.
#[derive(Default)]
struct Shape(Vec<Handle<Mesh>>);

fn panel(
	mats: &mut Assets<StandardMaterial>,
	on: bool
) -> Mat {
	mats.add(StandardMaterial {
		base_color: Color::srgb(0.75, 0.77, 0.76),
		emissive: if on { PANEL } else { LinearRgba::BLACK },
		perceptual_roughness: 0.6,
		..default()
	})
}

fn panel_at(
	b: &mut Put,
	x: f32,
	z: f32,
	size: (f32, f32),
	m: &Mat
) {
	let y = TOP + HIGH;
	b.deco(
		Vec3::new(x - size.0 * 0.5, y - 0.03, z - size.1 * 0.5),
		Vec3::new(x + size.0 * 0.5, y + 0.01, z + size.1 * 0.5),
		m
	);
}

/// A light straight down, short enough not to reach the floor below.
fn lamp(
	b: &mut Put,
	at: Vec3,
	angle: f32,
	lumens: f32,
	on: bool
) -> Entity {
	b.commands
		.spawn((
			SpotLight {
				color: Color::srgb(0.95, 1.0, 0.97),
				intensity: lumens,
				range: 7.5,
				radius: 0.4,
				inner_angle: angle * 0.6,
				outer_angle: angle,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_translation(at).looking_to(Vec3::NEG_Y, Vec3::X),
			if on { Visibility::Inherited } else { Visibility::Hidden }
		))
		.id()
}

/// A white desk with low green dividers round it and an old terminal on it, its back to the
/// door.
fn desk(
	b: &mut Put,
	s: Vec3,
	top: &Mat,
	divider: &Mat,
	plastic: &Mat,
	dark: &Mat
) {
	b.deco(s + Vec3::new(0.44, 0.71, -0.72), s + Vec3::new(1.14, 0.75, 0.72), top);
	for z in [-0.72, 0.68] {
		b.deco(s + Vec3::new(0.44, 0.0, z), s + Vec3::new(1.14, 0.71, z + 0.04), top);
	}
	b.deco(s + Vec3::new(1.12, 0.0, -0.75), s + Vec3::new(1.16, 0.98, 0.75), divider);
	// The terminal, off to one side: nothing's in the way of the face.
	let t = s + Vec3::new(0.86, 0.75, 0.42);
	b.deco(t - Vec3::new(0.17, 0.0, 0.2), t + Vec3::new(0.19, 0.33, 0.2), plastic);
	b.deco(t + Vec3::new(-0.178, 0.06, -0.15), t + Vec3::new(-0.17, 0.28, 0.15), dark);
	b.deco(t + Vec3::new(-0.36, 0.0, -0.2), t + Vec3::new(-0.21, 0.025, 0.2), plastic);
}

fn office_chair(
	b: &mut Put,
	s: Vec3,
	cloth: &Mat,
	steel: &Mat
) {
	b.deco(s + Vec3::new(-0.25, 0.4, -0.23), s + Vec3::new(0.2, 0.45, 0.23), cloth);
	b.deco(s + Vec3::new(-0.31, 0.55, -0.2), s + Vec3::new(-0.26, 0.95, 0.2), cloth);
	b.deco(s + Vec3::new(-0.05, 0.05, -0.03), s + Vec3::new(0.01, 0.4, 0.03), steel);
	b.deco(s + Vec3::new(-0.27, 0.03, -0.025), s + Vec3::new(0.23, 0.06, 0.025), steel);
	b.deco(s + Vec3::new(-0.045, 0.03, -0.25), s + Vec3::new(0.005, 0.06, 0.25), steel);
}

/// The notice by the switch.
fn notice(
	b: &mut Put,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) {
	let lines = ["STAFF ARE", "RESTING", "", "LEAVE LIGHTS", "OFF"];
	let (w, h) = (84usize, 56usize);
	let mut data = vec![236u8; w * h * 4];
	for (row, line) in lines.iter().enumerate() {
		let x0 = (w - line.len() * 6) / 2;
		for (n, c) in line.chars().enumerate() {
			for (y, bits) in crate::slender::pages::glyph(c).iter().enumerate() {
				for x in (0..5).filter(|x| bits >> (4 - x) & 1 == 1) {
					let i = ((5 + row * 10 + y) * w + x0 + n * 6 + x) * 4;
					data[i..i + 3].copy_from_slice(&[28, 62, 50]);
				}
			}
		}
	}
	let image = images.add(Image::new(
		bevy::render::render_resource::Extent3d {
			width:                 w as u32,
			height:                h as u32,
			depth_or_array_layers: 1
		},
		bevy::render::render_resource::TextureDimension::D2,
		data,
		bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
		bevy::asset::RenderAssetUsages::default()
	));
	let m = mats.add(StandardMaterial {
		base_color_texture: Some(image),
		perceptual_roughness: 0.6,
		..default()
	});
	b.commands.spawn((
		Mesh3d(b.meshes.add(Rectangle::new(0.42, 0.28))),
		MeshMaterial3d(m),
		Transform::from_translation(SWITCH + Vec3::new(0.008, 0.4, 0.0)).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2))
	));
}
