//! Out front: the bus yard. Cracked tarmac, street lamps that mostly still work, the buses
//! nobody came back for, a bike rack, cones, and benches by the doors.

use std::f32::consts::FRAC_PI_2;

use super::{
	build::deco,
	dress::{Loose, Put, Tube},
	*
};

/// Nothing grows in here: x from, to; z from, to.
pub const YARD: (f32, f32, f32, f32) = (-17.0, 24.0, -28.0, -12.6);
/// Each lamp's foot, which way its arm reaches, and how bad it is (none: dead).
const LAMPS: [(f32, f32, f32, Option<f32>); 5] = [
	(-4.0, -13.2, -1.0, Some(0.03)),
	(8.5, -13.2, -1.0, Some(0.45)),
	(-13.0, -27.4, 1.0, Some(0.08)),
	(7.0, -27.4, 1.0, None),
	(22.5, -20.0, 0.0, Some(0.12))
];
/// Where the buses stand, and which way each points.
const BUSES: [(f32, f32, f32); 4] = [(15.0, -15.2, 0.0), (15.4, -18.9, 0.03), (14.6, -22.6, -0.02), (-10.0, -19.4, 2.75)];

pub fn inside(
	x: f32,
	z: f32,
	margin: f32
) -> bool {
	x > YARD.0 - margin && x < YARD.1 + margin && z > YARD.2 - margin && z < YARD.3 + margin
}

pub fn build(
	p: &mut Put,
	raw: &Mat
) {
	ground(p, raw);
	for l in LAMPS {
		lamp(p, l);
	}
	buses(p);
	// The name over the door, lit from the canopy.
	p.b.commands.spawn((
		SpotLight {
			color: Color::srgb(1.0, 0.84, 0.6),
			intensity: 160_000.0,
			range: 9.0,
			inner_angle: 0.5,
			outer_angle: 1.2,
			shadow_maps_enabled: false,
			..default()
		},
		Transform::from_xyz(1.5, 3.3, -10.9).looking_at(Vec3::new(1.5, 4.3, -8.3), Vec3::Y)
	));
	// A bike rack with nothing chained to it.
	for i in 0..6 {
		let x = -9.6 + i as f32 * 0.6;
		let (a, b) = (Vec3::new(x, 0.0, -11.0), Vec3::new(x, 0.0, -10.2));
		let up = Vec3::Y * 0.8;
		p.b.rod(a, a + up, 0.022, &p.k.steel);
		p.b.rod(b, b + up, 0.022, &p.k.steel);
		p.b.rod(a + up, b + up, 0.022, &p.k.steel);
	}
	p.b.invisible(Vec3::new(-9.65, 0.0, -11.0), Vec3::new(-6.55, 0.8, -10.2));
	for x in [-3.2, 6.4] {
		p.model("painted_wooden_bench", Vec3::new(x, 0.0, -9.3), std::f32::consts::PI, Vec2::new(0.57, 0.24), 0.45);
	}
	p.model("metal_trash_can", Vec3::new(5.1, 0.0, -9.2), 0.4, Vec2::splat(0.25), 0.7);
	cones(p);
	// What's parked here.
	p.b.rod(Vec3::new(8.9, 0.0, -24.9), Vec3::new(8.9, 2.5, -24.9), 0.035, &p.k.steel);
	p.sign(
		&["SCHOOL BUSES", "ONLY"],
		Vec3::new(8.86, 2.15, -24.9),
		Vec2::new(0.95, 0.42),
		Vec3::NEG_X,
		[30, 28, 24],
		Some([214, 152, 24]),
		0.0
	);
}

fn ground(
	p: &mut Put,
	raw: &Mat
) {
	let mut m = p.mats.get(&raw.handle).cloned().unwrap_or_default();
	m.base_color = Color::srgb(0.2, 0.2, 0.215);
	m.perceptual_roughness = 0.8;
	let tarmac = Mat {
		handle: p.mats.add(m),
		tile:   raw.tile
	};
	let mut lay = |x0: f32, x1: f32, z0: f32, z1: f32, y: f32, m: &Mat| {
		let (a, b) = (Vec3::new(x0, -0.05, z0), Vec3::new(x1, y, z1));
		p.b.piece((a + b) * 0.5, b - a, Quat::IDENTITY, m, (a + b) * 0.5);
	};
	lay(YARD.0, YARD.1, YARD.2, YARD.3, 0.035, &tarmac);
	lay(-1.6, 4.6, YARD.3, -8.3, 0.04, raw);
	// Bays for the buses, a crossing to the doors.
	let mut line = |x0: f32, x1: f32, z0: f32, z1: f32, m: &Handle<StandardMaterial>| {
		deco(p.b, Vec3::new(x0, 0.03, z0), Vec3::new(x1, 0.04, z1), m);
	};
	for z in [-13.3f32, -17.0, -20.7, -24.4] {
		line(9.6, 21.0, z - 0.06, z + 0.06, &p.k.yellow);
	}
	for i in 0..6 {
		let x = -1.3 + i as f32 * 1.0;
		line(x, x + 0.5, -17.6, -14.0, &p.k.line);
	}
}

fn lamp(
	p: &mut Put,
	(x, z, reach, works): (f32, f32, f32, Option<f32>)
) {
	const H: f32 = 5.6;
	let foot = Vec3::new(x, 0.0, z);
	// Over the yard, whichever side of it the pole's on.
	let arm = if reach == 0.0 { Vec3::NEG_X } else { Vec3::Z * reach } * 1.5;
	p.b.rod(foot, foot + Vec3::Y * H, 0.06, &p.k.steel);
	p.b.rod(foot + Vec3::Y * H, foot + arm + Vec3::Y * (H + 0.25), 0.04, &p.k.steel);
	p.b.solid(foot - Vec3::new(0.16, 0.0, 0.16), foot + Vec3::new(0.16, 0.5, 0.16), &p.k.steel);
	p.b.invisible(foot - Vec3::new(0.07, 0.0, 0.07), foot + Vec3::new(0.07, H, 0.07));
	let head = foot + arm + Vec3::Y * (H + 0.25);
	let size = if reach == 0.0 { Vec3::new(0.36, 0.08, 0.16) } else { Vec3::new(0.16, 0.08, 0.36) };
	deco(p.b, head - size, head + size, &p.k.dark);
	let glow = LinearRgba::rgb(14.0, 7.6, 2.4);
	let panel = p.mats.add(StandardMaterial {
		base_color: Color::srgb(0.6, 0.55, 0.45),
		emissive: if works.is_some() { glow } else { LinearRgba::BLACK },
		..default()
	});
	let low = Vec3::new(size.x * 0.8, 0.015, size.z * 0.8);
	let under = head - Vec3::Y * 0.09;
	deco(p.b, under - low, under + low, &panel);
	let Some(bad) = works else { return };
	let seed = p.rng.range(0.0, 100.0);
	p.b.commands.spawn((
		SpotLight {
			color: Color::srgb(1.0, 0.72, 0.4),
			intensity: 700_000.0,
			range: 18.0,
			radius: 0.1,
			inner_angle: 0.55,
			outer_angle: 1.15,
			// (Only the one by the doors casts shadows: they're dear.)
			shadow_maps_enabled: x == LAMPS[0].0,
			..default()
		},
		Transform::from_translation(under - Vec3::Y * 0.05).looking_to(Vec3::NEG_Y, Vec3::X),
		Tube {
			panel,
			seed,
			bad,
			glow
		}
	));
}

fn cones(p: &mut Put) {
	let orange = p.mats.add(StandardMaterial {
		base_color: Color::srgb(0.75, 0.2, 0.03),
		perceptual_roughness: 0.6,
		..default()
	});
	for (x, z, down) in [(-5.2f32, -17.2f32, false), (-4.6, -20.6, true), (-13.6, -22.6, false), (9.2, -16.9, false)] {
		let turn = if down { Quat::from_rotation_z(FRAC_PI_2 * 1.12) } else { Quat::IDENTITY };
		let at = Vec3::new(x, if down { 0.17 } else { 0.06 }, z);
		for (mesh, up, m) in [
			(Mesh::from(Cuboid::new(0.36, 0.04, 0.36)), 0.0, &orange),
			(
				Mesh::from(ConicalFrustum {
					radius_top:    0.03,
					radius_bottom: 0.13,
					height:        0.6
				}),
				0.31,
				&orange
			),
			(
				Mesh::from(ConicalFrustum {
					radius_top:    0.076,
					radius_bottom: 0.1,
					height:        0.12
				}),
				0.34,
				&p.k.line
			)
		] {
			p.b.deco(
				mesh,
				m,
				Transform::from_translation(at + turn * (Vec3::Y * up)).with_rotation(turn)
			);
		}
	}
}

/// Which of the bus's materials a part is.
#[derive(Clone, Copy, PartialEq)]
enum Part {
	Yellow,
	Black,
	Glass,
	Red,
	Amber,
	Hub
}

/// An old American school bus, nose along +x, 9.4 m long.
fn parts() -> Vec<(Part, Mesh)> {
	use Part::*;
	let mut out: Vec<(Part, Mesh)> = Vec::new();
	let mut add = |part: Part, m: Mesh| match out.iter_mut().find(|o| o.0 == part) {
		Some(o) => {
			let _ = o.1.merge(&m);
		}
		None => out.push((part, m))
	};
	let bx = |x: (f32, f32), y: (f32, f32), z: (f32, f32)| {
		Mesh::from(Cuboid::new(x.1 - x.0, y.1 - y.0, z.1 - z.0)).translated_by(Vec3::new(
			(x.0 + x.1) * 0.5,
			(y.0 + y.1) * 0.5,
			(z.0 + z.1) * 0.5
		))
	};
	// The body, its windows between pillars, and a roof that curves in.
	add(Yellow, bx((-4.6, 3.3), (0.6, 1.75), (-1.2, 1.2)));
	add(Glass, bx((-4.56, 3.26), (1.75, 2.42), (-1.15, 1.15)));
	for i in 0..8 {
		let x = -4.6 + i as f32 * 1.115;
		add(Yellow, bx((x, x + 0.1), (1.75, 2.42), (-1.2, 1.2)));
	}
	add(Yellow, bx((-4.6, 3.3), (2.08, 2.12), (-1.17, 1.17)));
	for (y, z, x) in [(2.42, 1.2, 3.3), (2.56, 1.12, 3.27), (2.68, 0.98, 3.22), (2.77, 0.76, 3.15)] {
		add(Yellow, bx((-x - 1.3, x), (y, y + 0.14), (-z, z)));
	}
	// The bonnet, wings, grille and bumpers.
	add(Yellow, bx((3.3, 4.65), (0.7, 1.5), (-0.82, 0.82)));
	add(Yellow, bx((3.3, 4.55), (1.5, 1.6), (-0.72, 0.72)));
	for s in [-1.0f32, 1.0] {
		let z = |a: f32, b: f32| if s > 0.0 { (a, b) } else { (-b, -a) };
		add(Yellow, bx((3.4, 4.6), (0.98, 1.12), z(0.8, 1.16)));
		add(Yellow, bx((4.5, 4.62), (0.65, 1.12), z(0.8, 1.16)));
		// Black rub rails the length of it.
		for y in [0.82f32, 1.18, 1.62] {
			add(Black, bx((-4.62, 3.3), (y, y + 0.06), z(1.19, 1.225)));
		}
		add(Amber, bx((4.62, 4.65), (0.86, 1.04), z(0.9, 1.08)));
		add(Red, bx((-4.64, -4.6), (1.3, 1.46), z(0.92, 1.08)));
		add(Red, bx((-4.64, -4.6), (2.5, 2.62), z(0.62, 0.78)));
		add(Red, bx((3.28, 3.33), (2.5, 2.62), z(0.62, 0.78)));
		add(Amber, bx((3.28, 3.33), (2.5, 2.62), z(0.42, 0.56)));
		// Mirrors out on stalks.
		add(Black, bx((3.5, 3.53), (1.75, 2.1), z(1.28, 1.46)));
		add(Black, bx((3.3, 3.52), (1.98, 2.0), z(1.16, 1.36)));
		for x in [-2.9f32, 3.98] {
			let wheel = |r: f32, w: f32, out: f32| {
				Mesh::from(Cylinder::new(r, w))
					.rotated_by(Quat::from_rotation_x(FRAC_PI_2))
					.translated_by(Vec3::new(x, 0.48, s * out))
			};
			add(Black, wheel(0.48, 0.28, 1.03));
			add(Black, wheel(0.54, 0.02, if x < 0.0 { 1.205 } else { 0.83 }));
			add(Hub, wheel(0.24, 0.03, 1.175));
		}
	}
	add(Black, bx((4.65, 4.68), (0.78, 1.42), (-0.5, 0.5)));
	for i in 0..5 {
		let y = 0.84 + i as f32 * 0.12;
		add(Hub, bx((4.67, 4.7), (y, y + 0.04), (-0.48, 0.48)));
	}
	add(Black, bx((4.66, 4.84), (0.48, 0.7), (-1.18, 1.18)));
	add(Black, bx((-4.78, -4.6), (0.5, 0.74), (-1.18, 1.18)));
	add(Black, bx((-4.5, 4.5), (0.4, 0.62), (-0.6, 0.6)));
	// Windscreen, its post, the folding door, the emergency door at the back.
	add(Glass, bx((3.3, 3.34), (1.66, 2.4), (-1.05, 1.05)));
	add(Black, bx((3.33, 3.36), (1.66, 2.4), (-0.03, 0.03)));
	add(Glass, bx((2.5, 3.15), (0.75, 2.4), (1.19, 1.215)));
	add(Black, bx((2.81, 2.84), (0.7, 2.42), (1.2, 1.23)));
	add(Glass, bx((-4.63, -4.6), (1.7, 2.35), (-0.36, 0.36)));
	add(Black, bx((-4.63, -4.6), (0.75, 0.78), (-0.42, 0.42)));
	out
}

fn buses(p: &mut Put) {
	let mut mat = |p: &mut Put, c: [f32; 3], rough: f32, metal: f32, glow: LinearRgba| {
		p.mats.add(StandardMaterial {
			base_color: Color::srgb(c[0], c[1], c[2]),
			perceptual_roughness: rough,
			metallic: metal,
			reflectance: 0.6,
			emissive: glow,
			..default()
		})
	};
	let off = LinearRgba::BLACK;
	let yellow = mat(p, [0.78, 0.46, 0.03], 0.24, 0.1, off);
	let black = mat(p, [0.02, 0.02, 0.022], 0.6, 0.0, off);
	let glass = mat(p, [0.015, 0.02, 0.024], 0.1, 0.0, off);
	let red = mat(p, [0.4, 0.02, 0.015], 0.25, 0.0, off);
	let amber = mat(p, [0.6, 0.24, 0.02], 0.25, 0.0, off);
	let hub = p.k.steel.clone();
	let parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)> = parts()
		.into_iter()
		.map(|(part, m)| {
			let h = match part {
				Part::Yellow => &yellow,
				Part::Black => &black,
				Part::Glass => &glass,
				Part::Red => &red,
				Part::Amber => &amber,
				Part::Hub => &hub
			};
			(p.b.meshes.add(m), h.clone())
		})
		.collect();
	let name = p.lettering(&["SCHOOL BUS"], [22, 20, 16], None, 0.0);
	let plate = p.b.meshes.add(Rectangle::new(1.1, 0.16));
	let side = p.lettering(&["HOLLOWAY HIGH SCHOOL"], [22, 20, 16], None, 0.0);
	let long = p.b.meshes.add(Rectangle::new(3.6, 0.28));
	for (x, z, yaw) in BUSES {
		let at = Transform::from_xyz(x, 0.03, z).with_rotation(Quat::from_rotation_y(yaw));
		for (mesh, m) in &parts {
			p.b.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), at));
		}
		for (mesh, m, t, n) in [
			(&plate, &name, Vec3::new(3.335, 2.61, 0.0), Vec3::X),
			(&plate, &name, Vec3::new(-4.615, 2.61, 0.0), Vec3::NEG_X),
			(&long, &side, Vec3::new(-0.6, 1.43, 1.206), Vec3::Z),
			(&long, &side, Vec3::new(-0.6, 1.43, -1.206), Vec3::NEG_Z)
		] {
			p.b.commands.spawn((
				Mesh3d(mesh.clone()),
				MeshMaterial3d(m.clone()),
				at * Transform::from_translation(t).looking_to(-n, Vec3::Y)
			));
		}
		// Solid all along it, whichever way it's turned.
		for i in 0..9 {
			let c = at * Vec3::new(-3.6 + i as f32 * 0.9, 0.0, 0.0);
			let r = if yaw.sin().abs() < 0.1 { Vec3::new(1.0, 0.0, 1.22) } else { Vec3::new(1.15, 0.0, 1.15) };
			p.b.invisible(c - r, c + r + Vec3::Y * 2.85);
		}
	}
}


/// The posters: the same few all over, as schools do. Flat on a wall, always.
pub fn posters(p: &mut Put) {
	let dir = crate::photo::assets_dir().join("posters");
	let mut sheets = Vec::new();
	for i in 1..=4 {
		let Some(img) = crate::photo::load_image(&dir.join(format!("poster{i}.jpg")), true) else {
			warn!("poster {i} is missing");
			continue;
		};
		let aspect = img.width() as f32 / img.height() as f32;
		let image = p.images.add(img);
		let m = p.mats.add(StandardMaterial {
			base_color: Color::srgb(0.88, 0.86, 0.8),
			base_color_texture: Some(image),
			perceptual_roughness: 0.45,
			..default()
		});
		sheets.push((m, aspect));
	}
	if sheets.is_empty() {
		return;
	}
	for (i, (at, n, h)) in std::mem::take(&mut p.walls).into_iter().enumerate() {
		// (Never the same one twice running.)
		let (m, aspect) = &sheets[(i + i / sheets.len()) % sheets.len()];
		let size = Vec2::new(h * aspect, h).min(Vec2::splat(0.78));
		let size = size.min(Vec2::new(size.y * aspect, size.x / aspect));
		let tilt = p.rng.range(-0.035, 0.035);
		let t = Transform::from_translation(at + n * 0.006).looking_to(-n, Vec3::Y);
		let mesh = p.b.meshes.add(Rectangle::new(size.x, size.y));
		p.b.commands.spawn((
			Mesh3d(mesh),
			MeshMaterial3d(m.clone()),
			t.with_rotation(t.rotation * Quat::from_rotation_z(tilt)),
			Loose,
			super::dress::Pinned(size * 0.5)
		));
	}
}
