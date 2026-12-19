//! Building a customised body: the part meshes sized from the skeleton, each in the
//! material its clothing says, plus anchors that hair, clothes and accessories hang
//! from. `body::solve` poses the parts and anchors every frame.

use bevy::{prelude::*, camera::visibility::RenderLayers};

use super::{face, gear, schema::*, skeleton::Dims};
use crate::body::Part;

/// Everything needed to put pieces onto a figure.
pub struct Ctx<'a, 'w, 's> {
	pub commands: &'a mut Commands<'w, 's>,
	pub meshes:   &'a mut Assets<Mesh>,
	pub mats:     &'a mut Assets<StandardMaterial>,
	pub layers:   RenderLayers,
	pub ball:     Handle<Mesh>,
	pub cube:     Handle<Mesh>,
	pub cyl:      Handle<Mesh>
}

pub fn tf(
	p: [f32; 3],
	s: [f32; 3]
) -> Transform {
	Transform::from_translation(Vec3::from(p)).with_scale(Vec3::from(s))
}

impl Ctx<'_, '_, '_> {
	pub fn solid(
		&mut self,
		c: Rgb,
		rough: f32,
		metal: f32
	) -> Handle<StandardMaterial> {
		self.mats.add(StandardMaterial {
			base_color: Color::srgb(c[0], c[1], c[2]),
			perceptual_roughness: rough,
			metallic: metal,
			..default()
		})
	}

	pub fn glow(
		&mut self,
		c: Rgb
	) -> Handle<StandardMaterial> {
		self.mats.add(StandardMaterial {
			base_color: Color::srgb(c[0], c[1], c[2]),
			emissive: LinearRgba::rgb(c[0] * 8.0, c[1] * 8.0, c[2] * 8.0),
			..default()
		})
	}

	/// Puts a mesh on a parent, as a child (shares the parent's render layers).
	pub fn put(
		&mut self,
		parent: Entity,
		mesh: Handle<Mesh>,
		m: &Handle<StandardMaterial>,
		t: Transform
	) -> Entity {
		let e = self
			.commands
			.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), t, self.layers.clone()))
			.id();
		self.commands.entity(parent).add_child(e);
		e
	}

	pub fn ball(
		&mut self,
		parent: Entity,
		m: &Handle<StandardMaterial>,
		p: [f32; 3],
		s: [f32; 3]
	) -> Entity {
		self.put(parent, self.ball.clone(), m, tf(p, s))
	}

	pub fn cube(
		&mut self,
		parent: Entity,
		m: &Handle<StandardMaterial>,
		p: [f32; 3],
		s: [f32; 3]
	) -> Entity {
		self.put(parent, self.cube.clone(), m, tf(p, s))
	}

	pub fn cube_r(
		&mut self,
		parent: Entity,
		m: &Handle<StandardMaterial>,
		p: [f32; 3],
		s: [f32; 3],
		q: Quat
	) -> Entity {
		self.put(parent, self.cube.clone(), m, tf(p, s).with_rotation(q))
	}

	pub fn cyl_r(
		&mut self,
		parent: Entity,
		m: &Handle<StandardMaterial>,
		p: [f32; 3],
		r: f32,
		h: f32,
		q: Quat
	) -> Entity {
		self.put(parent, self.cyl.clone(), m, tf(p, [r, h, r]).with_rotation(q))
	}

	/// A cylinder of radius `r` and height `h` standing on Y.
	pub fn cyl(
		&mut self,
		parent: Entity,
		m: &Handle<StandardMaterial>,
		p: [f32; 3],
		r: f32,
		h: f32
	) -> Entity {
		self.put(parent, self.cyl.clone(), m, tf(p, [r, h, r]))
	}

	pub fn add_mesh(
		&mut self,
		mesh: Mesh
	) -> Handle<Mesh> {
		self.meshes.add(mesh)
	}
}

/// Colours after wear: faded and darkened toward grime.
pub fn worn(
	c: Rgb,
	wear: f32
) -> Rgb {
	let w = wear.clamp(0.0, 1.0);
	let grime = [0.27, 0.23, 0.18];
	[0, 1, 2].map(|i| (c[i] + (grime[i] - c[i]) * w * 0.4) * (1.0 - 0.28 * w))
}

fn mix(
	a: Rgb,
	b: Rgb,
	t: f32
) -> Rgb {
	[0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// The materials of one character.
pub struct Outfit {
	pub skin:      Handle<StandardMaterial>,
	pub lip:       Handle<StandardMaterial>,
	pub hair:      Handle<StandardMaterial>,
	pub scar:      Handle<StandardMaterial>,
	pub blood:     Handle<StandardMaterial>,
	pub dark:      Handle<StandardMaterial>,
	pub white:     Handle<StandardMaterial>,
	pub iris:      Handle<StandardMaterial>,
	pub metal:     Handle<StandardMaterial>,
	pub gold:      Handle<StandardMaterial>,
	/// Primary and secondary material per slot.
	pub primary:   Vec<Handle<StandardMaterial>>,
	pub secondary: Vec<Handle<StandardMaterial>>
}

impl Outfit {
	pub fn new(
		c: &mut Ctx,
		look: &Appearance
	) -> Self {
		let skin_c = mix(look.skin.tone, [0.22, 0.16, 0.11], look.skin.dirt * 0.5);
		let mut primary = Vec::new();
		let mut secondary = Vec::new();
		for s in SLOTS {
			let p = look.piece(s);
			let rough = if matches!(s, Slot::Shoes | Slot::Gloves | Slot::Mask | Slot::Glasses) {
				0.55
			} else {
				0.9
			};
			primary.push(c.solid(worn(p.primary, p.wear), rough, 0.0));
			secondary.push(c.solid(worn(p.secondary, p.wear), 0.8, 0.0));
		}
		Outfit {
			skin: c.solid(skin_c, 0.72, 0.0),
			lip: c.solid(mix(skin_c, [0.55, 0.2, 0.2], 0.4), 0.5, 0.0),
			hair: c.solid(look.hair.color, 0.6, 0.0),
			scar: c.solid(mix(skin_c, [0.6, 0.35, 0.35], 0.7), 0.6, 0.0),
			blood: c.solid([0.32, 0.02, 0.02], 0.25, 0.0),
			dark: c.solid([0.02, 0.02, 0.02], 0.6, 0.0),
			white: c.solid([0.92, 0.92, 0.9], 0.3, 0.0),
			iris: c.solid(look.face.eye_color, 0.3, 0.0),
			metal: c.solid([0.7, 0.7, 0.72], 0.3, 1.0),
			gold: c.solid([0.85, 0.65, 0.25], 0.3, 1.0),
			primary,
			secondary
		}
	}

	pub fn p(
		&self,
		s: Slot
	) -> Handle<StandardMaterial> {
		self.primary[s as usize].clone()
	}

	pub fn s(
		&self,
		s: Slot
	) -> Handle<StandardMaterial> {
		self.secondary[s as usize].clone()
	}
}

/// What each mesh part is made of: skin where nothing covers it.
fn part_material(
	part: Part,
	look: &Appearance,
	o: &Outfit
) -> Handle<StandardMaterial> {
	let jacket = look.style(Slot::Jacket);
	let shirt = look.style(Slot::Shirt);
	let trousers = look.style(Slot::Trousers);
	let suit = jacket == 5 || trousers == 6;
	let sleeves_jacket = jacket != 0 && jacket != 7;
	let sleeve = |forearm: bool| {
		let upper = matches!(shirt, 1 | 2 | 3 | 5 | 6);
		let long = matches!(shirt, 2 | 3 | 5);
		if sleeves_jacket {
			o.p(Slot::Jacket)
		} else if (forearm && long) || (!forearm && upper) {
			o.p(Slot::Shirt)
		} else {
			o.skin.clone()
		}
	};
	match part {
		Part::Head | Part::HeadRoot => o.skin.clone(),
		Part::Hood => o.p(Slot::Jacket),
		Part::Neck => {
			if shirt == 5 {
				o.p(Slot::Shirt)
			} else {
				o.skin.clone()
			}
		}
		Part::Torso => {
			if jacket != 0 {
				o.p(Slot::Jacket)
			} else {
				o.p(Slot::Shirt)
			}
		}
		Part::Pelvis => o.p(Slot::Trousers),
		Part::Thigh(_) => o.p(Slot::Trousers),
		Part::Shin(_) => {
			if trousers == 3 && !suit {
				o.skin.clone()
			} else {
				o.p(Slot::Trousers)
			}
		}
		Part::Foot(_) => {
			if look.style(Slot::Shoes) == 0 {
				o.skin.clone()
			} else {
				o.p(Slot::Shoes)
			}
		}
		Part::UpperArm(_) => sleeve(false),
		Part::Forearm(_) => sleeve(true),
		Part::Hand(_) => {
			let g = look.style(Slot::Gloves);
			if g == 0 || g == 3 {
				o.skin.clone()
			} else {
				o.p(Slot::Gloves)
			}
		}
		_ => o.p(Slot::Jacket)
	}
}

fn torch_mesh(
	look: &Appearance,
	meshes: &mut Assets<Mesh>
) -> Handle<Mesh> {
	let (r, h) = [
		(0.024, 0.24),
		(0.017, 0.22),
		(0.03, 0.26),
		(0.022, 0.2),
		(0.038, 0.3),
		(0.01, 0.14)
	][look.gear.torch_body as usize % 6];
	meshes.add(Cylinder::new(r, h))
}

fn hood_up(look: &Appearance) -> bool {
	let j = look.style(Slot::Jacket);
	matches!(j, 2 | 3 | 5) || look.style(Slot::Hat) == 3
}

/// Spawns the parts and anchors of a body for `look`; the returned entities are
/// posed by `body::solve` (world-space transforms, no parent).
pub fn spawn_figure(
	commands: &mut Commands,
	meshes: &mut Assets<Mesh>,
	mats: &mut Assets<StandardMaterial>,
	look: &Appearance,
	layers: RenderLayers
) -> Vec<(Part, Entity)> {
	let dims = Dims::from(look);
	let parts = crate::body::part_meshes_for(meshes, &dims);
	let (ball, cube, cyl) = (
		meshes.add(Sphere::new(1.0).mesh().uv(16, 10)),
		meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
		meshes.add(Cylinder::new(1.0, 1.0))
	);
	let torch = torch_mesh(look, meshes);
	let mut c = Ctx {
		commands,
		meshes,
		mats,
		layers: layers.clone(),
		ball,
		cube,
		cyl
	};
	let o = Outfit::new(&mut c, look);
	let mut out: Vec<(Part, Entity)> = Vec::new();
	for (part, mesh) in parts {
		if part == Part::Hood && !hood_up(look) {
			continue;
		}
		let (mesh, m) = match part {
			Part::Torch => {
				let body = if look.gear.torch_body == 3 {
					o.gold.clone()
				} else {
					c.solid(look.gear.torch_color, 0.4, 0.5)
				};
				(torch.clone(), body)
			}
			_ => (mesh, part_material(part, look, &o))
		};
		let e = c
			.commands
			.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::default(), layers.clone()))
			.id();
		out.push((part, e));
	}
	let mut anchor = |c: &mut Ctx, part: Part| {
		let e = c
			.commands
			.spawn((Transform::default(), Visibility::default(), layers.clone()))
			.id();
		out.push((part, e));
		e
	};
	let head = anchor(&mut c, Part::HeadRoot);
	let chest = anchor(&mut c, Part::ChestRoot);
	let hands = [
		anchor(&mut c, Part::HandRoot(false)),
		anchor(&mut c, Part::HandRoot(true))
	];
	let feet = [
		anchor(&mut c, Part::FootRoot(false)),
		anchor(&mut c, Part::FootRoot(true))
	];
	face::dress_head(&mut c, head, look, &o);
	gear::dress_chest(&mut c, chest, look, &o);
	for (i, h) in hands.into_iter().enumerate() {
		gear::dress_hand(&mut c, h, i == 1, look, &o);
	}
	for (i, f) in feet.into_iter().enumerate() {
		gear::dress_foot(&mut c, f, i == 1, look, &o);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn wear_darkens_and_stays_in_range() {
		let c = [0.8, 0.6, 0.4];
		let w = worn(c, 1.0);
		assert!(w.iter().zip(c).all(|(a, b)| *a < b && *a >= 0.0));
		assert_eq!(worn(c, 0.0), c);
		assert!(worn(c, 9.0).iter().all(|v| v.is_finite()));
	}
}
