//! Interpreter: walks a validated `MapSet` and drives the `world::Builder`, so the
//! geometry and colliders are the ones the Rust map code made.

use std::collections::HashMap;

use bevy::{image::ImageAddressMode, image::ImageSampler, image::ImageSamplerDescriptor, math::Affine2, light::CascadeShadowConfigBuilder, pbr::DistanceFog, pbr::FogFalloff, prelude::*, render::render_resource::TextureFormat};

use super::{
	parse::{join, MapSet},
	schema::*
};
use crate::{
	interact::{Action, Interactable},
	pushable::Pushable,
	story::StoryAction,
	world::{Aabb, Builder, Mat}
};

/// What the game supplies to a map besides the builder.
pub struct Host<'a> {
	pub mats:   &'a mut Assets<StandardMaterial>,
	pub images: &'a mut Assets<Image>,
	pub assets: &'a AssetServer,
	/// Materials the map can name that are not in its files (a story map's scanned surfaces).
	pub lib:    HashMap<String, Mat>
}

/// What a build made that Rust code may want to hook into.
#[derive(Default)]
pub struct Built {
	/// Named entities (items with a `name`, scoped `instance/name` inside a named `Use`/`Group`/`Include`).
	pub entities:  HashMap<String, Entity>,
	/// Index into the collider list of named colliders.
	pub colliders: HashMap<String, usize>,
	/// Problems met while building (items skipped); the map is built without them.
	pub errors:    Vec<String>,
	/// Every `Mark` item: a label and where the map put it (see `Mark`).
	pub marks:     Vec<Marked>,
	/// Every material the map could name: its own and the game's (so Rust can paint with the map's).
	pub mats:      HashMap<String, Mat>
}

/// A `Mark` item placed in the world.
#[derive(Clone, Debug)]
pub struct Marked {
	pub tag:     String,
	pub at:      Vec3,
	/// Degrees, about +Y, as `Group` yaw.
	pub yaw_deg: f32,
	pub size:    Vec3
}

/// The story beats a map can trigger by name.
pub fn story_action(name: &str) -> Option<StoryAction> {
	match name {
		"OpenShed" => Some(StoryAction::OpenShed),
		"TakeAxe" => Some(StoryAction::TakeAxe),
		"TryDoor" => Some(StoryAction::TryDoor),
		"BackDoor" => Some(StoryAction::BackDoor),
		_ => None
	}
}

/// A placement: a linear map (rotation about y and optional mirroring) plus an offset.
///
/// The map is `turn * flip`: `turn` a rotation about y, `flip` a diagonal of +-1 (the mirroring).
/// Kept apart so that a turned item can be given its turn, see `rot`.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
	lin:  Mat3,
	turn: Mat3,
	flip: Mat3,
	off:  Vec3
}

impl Xf {
	pub const ID: Xf = Xf {
		lin:  Mat3::IDENTITY,
		turn: Mat3::IDENTITY,
		flip: Mat3::IDENTITY,
		off:  Vec3::ZERO
	};

	pub fn place(
		at: Vec3,
		yaw_deg: f32,
		mirror: Mirror
	) -> Xf {
		let flip = |on: bool| if on { -1.0 } else { 1.0 };
		let m = Mat3::from_diagonal(Vec3::new(
			flip(matches!(mirror, Mirror::X | Mirror::XZ)),
			1.0,
			flip(matches!(mirror, Mirror::Z | Mirror::XZ))
		));
		let turn = Mat3::from_rotation_y(yaw_deg.to_radians());
		Xf {
			lin: turn * m,
			turn,
			flip: m,
			off: at
		}
	}

	/// `self` applied after `inner`.
	pub fn then(
		self,
		inner: Xf
	) -> Xf {
		// (T1 F1)(T2 F2) = T1 (F1 T2 F1) F1 F2: a mirror turns the other way round.
		let turn = self.turn * (self.flip * inner.turn * self.flip);
		let flip = self.flip * inner.flip;
		Xf {
			lin: self.lin * inner.lin,
			turn,
			flip,
			off: self.lin * inner.off + self.off
		}
	}

	pub fn point(
		&self,
		p: Vec3
	) -> Vec3 {
		self.lin * p + self.off
	}

	/// The orientation of an item that has `q` inside this placement: its own turn mirrored
	/// (a mirrored left turn is a right turn), then the placement's turn on top.
	pub fn rot(
		&self,
		q: Quat
	) -> Quat {
		Quat::from_mat3(&(self.turn * self.flip * Mat3::from_quat(q) * self.flip)).normalize()
	}

	/// Does this keep boxes axis-aligned (quarter turns, mirrors)?
	fn grid(&self) -> bool {
		[self.lin.x_axis, self.lin.y_axis, self.lin.z_axis]
			.iter()
			.all(|c| (c.abs().max_element() - 1.0).abs() < 1e-3)
	}

	/// A box through the placement, for colliders. Refuses rotations that are not quarter turns.
	fn aabb(
		&self,
		min: Vec3,
		max: Vec3
	) -> Result<(Vec3, Vec3), String> {
		if !self.grid() {
			return Err(
				"this has a collider, so its enclosing Group/Use/Include must turn in multiples of 90 degrees".into()
			);
		}
		let (a, b) = (self.point(min), self.point(max));
		Ok((a.min(b), a.max(b)))
	}

	/// The box around a box through any placement (for interaction bounds).
	fn aabb_loose(
		&self,
		min: Vec3,
		max: Vec3
	) -> (Vec3, Vec3) {
		let mut lo = Vec3::splat(f32::MAX);
		let mut hi = Vec3::splat(f32::MIN);
		for i in 0..8 {
			let c = Vec3::new(
				if i & 1 == 0 { min.x } else { max.x },
				if i & 2 == 0 { min.y } else { max.y },
				if i & 4 == 0 { min.z } else { max.z }
			);
			let p = self.point(c);
			lo = lo.min(p);
			hi = hi.max(p);
		}
		(lo, hi)
	}
}

fn v(t: V3) -> Vec3 {
	Vec3::new(t.0, t.1, t.2)
}

/// The mesh with tangents (a normal map needs them), or as it was when it cannot have them.
fn with_tangents(mesh: Mesh) -> Mesh {
	mesh.clone().with_generated_tangents().unwrap_or(mesh)
}

fn col(t: V3) -> Color {
	Color::srgb(t.0, t.1, t.2)
}

fn euler(t: V3) -> Quat {
	Quat::from_euler(EulerRot::YXZ, t.1.to_radians(), t.0.to_radians(), t.2.to_radians())
}

/// A 2x2 grey checker with darker lines: tiles to 1 m cells on a floor.
fn grid_texture() -> Image {
	const N: usize = 256;
	let mut data = Vec::with_capacity(N * N * 4);
	for y in 0..N {
		for x in 0..N {
			let cell = (x / (N / 2) + y / (N / 2)) % 2;
			let mut v: u8 = if cell == 0 { 92 } else { 80 };
			let line = |p: usize| p % (N / 2) < 2 || p % (N / 2) >= N / 2 - 2;
			if line(x) || line(y) {
				v = 50;
			}
			data.extend_from_slice(&[v, v, (v as f32 * 1.04) as u8, 255]);
		}
	}
	let mut img = crate::textures::with_mips(N, N, 4, data, TextureFormat::Rgba8UnormSrgb);
	img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
		address_mode_u: ImageAddressMode::Repeat,
		address_mode_v: ImageAddressMode::Repeat,
		anisotropy_clamp: 16,
		..ImageSamplerDescriptor::linear()
	});
	img
}

/// Sky colour, ambient light and fog on the camera.
pub fn environment(
	commands: &mut Commands,
	cam: Option<Entity>,
	env: &Environment
) {
	if let Some(c) = env.clear_color {
		commands.insert_resource(ClearColor(col(c)));
	}
	if let Some(a) = &env.ambient {
		commands.insert_resource(GlobalAmbientLight {
			color: col(a.color),
			brightness: a.brightness,
			..default()
		});
	}
	if let (Some(f), Some(cam)) = (&env.fog, cam) {
		commands.entity(cam).insert(DistanceFog {
			color: col(f.color),
			falloff: FogFalloff::Linear {
				start: f.start,
				end:   f.end
			},
			..default()
		});
	}
}

/// The sun, once everything else is down.
pub fn sun(
	commands: &mut Commands,
	env: &Environment
) {
	if let Some(s) = &env.sun {
		commands.spawn((
			DirectionalLight {
				color: col(s.color),
				illuminance: s.illuminance,
				shadow_maps_enabled: s.shadows,
				..default()
			},
			Transform::from_translation(v(s.at)).looking_at(v(s.look_at), Vec3::Y),
			crate::body::shadow_layers(),
			CascadeShadowConfigBuilder {
				maximum_distance: s.max_distance,
				..default()
			}
			.build()
		));
	}
}

struct Interp<'a, 'b, 'c, 'w, 's> {
	b:       &'a mut Builder<'b, 'w, 's>,
	host:    &'a mut Host<'c>,
	set:     &'a MapSet,
	mats:    HashMap<String, Mat>,
	prefabs: HashMap<&'a str, (&'a str, &'a [Item])>,
	built:   Built,
	/// (interactable entity, light name, scope, prompt, bounds)
	toggles: Vec<(Entity, String, String, String, Aabb)>
}

/// Build the whole map set into the world (items only; see `environment` and `sun`).
pub fn build(
	b: &mut Builder,
	host: &mut Host,
	set: &MapSet
) -> Built {
	let mut mats = host.lib.clone();
	let mut grid: Option<Handle<Image>> = None;
	for file in set.files.values() {
		for (name, d) in &file.materials {
			// `base`: repaint a material the game supplies, keeping its textures.
			let from = d
				.base
				.as_ref()
				.and_then(|n| host.lib.get(n))
				.and_then(|m| host.mats.get(&m.handle).cloned());
			let mut m = StandardMaterial {
				base_color: Color::srgba(d.color.0, d.color.1, d.color.2, d.alpha),
				perceptual_roughness: d.rough,
				metallic: d.metallic,
				..default()
			};
			if let Some(base) = from {
				m = StandardMaterial {
					metallic: if d.metallic != 0.0 { d.metallic } else { base.metallic },
					base_color: m.base_color,
					perceptual_roughness: if d.keep_rough {
						base.perceptual_roughness
					} else {
						m.perceptual_roughness
					},
					..base
				};
			}
			if let Some(e) = d.emissive {
				m.emissive = LinearRgba::rgb(e.0, e.1, e.2);
			}
			if let Some(r) = d.reflectance {
				m.reflectance = r;
			}
			if d.blend {
				m.alpha_mode = AlphaMode::Blend;
			}
			if d.texture.as_deref() == Some("grid") {
				let h = grid.get_or_insert_with(|| host.images.add(grid_texture())).clone();
				m.base_color_texture = Some(h);
			}
			if let Some(s) = d.uv_scale {
				m.uv_transform = Affine2::from_scale(Vec2::splat(s));
			}
			mats.insert(
				name.clone(),
				Mat {
					handle: host.mats.add(m),
					tile:   d.tile
				}
			);
		}
	}
	let mut prefabs = HashMap::new();
	for (file, m) in &set.files {
		for (name, items) in &m.prefabs {
			prefabs.insert(name.as_str(), (file.as_str(), items.as_slice()));
		}
	}
	let mut it = Interp {
		b,
		host,
		set,
		mats,
		prefabs,
		built: Built::default(),
		toggles: Vec::new()
	};
	if let Some(root) = set.files.get(&set.root) {
		it.items(&set.root, &root.items, Xf::ID, "", None, 0);
	}
	for (e, target, scope, prompt, bounds) in std::mem::take(&mut it.toggles) {
		let light = it
			.built
			.entities
			.get(&format!("{scope}{target}"))
			.or_else(|| it.built.entities.get(&target))
			.copied();
		match light {
			Some(l) => {
				it.b.commands.entity(e).insert(Interactable {
					prompt,
					bounds,
					action: Action::ToggleLight(l)
				});
			}
			None => it.built.errors.push(format!("ToggleLight: no light named {target:?}"))
		}
	}
	it.built.mats = it.mats.clone();
	it.built
}

impl Interp<'_, '_, '_, '_, '_> {
	fn mat(
		&mut self,
		name: &str
	) -> Option<Mat> {
		let m = self.mats.get(name).cloned();
		if m.is_none() {
			self.built.errors.push(format!("unknown material {name:?}"));
		}
		m
	}

	fn fail(
		&mut self,
		file: &str,
		item: &Item,
		msg: String
	) {
		self.built.errors.push(format!("{file}: {}: {msg}", item.kind()));
	}

	fn register(
		&mut self,
		scope: &str,
		name: &Option<String>,
		e: Option<Entity>,
		collider: Option<usize>
	) {
		if let Some(n) = name {
			if let Some(e) = e {
				self.built.entities.insert(format!("{scope}{n}"), e);
			}
			if let Some(c) = collider {
				self.built.colliders.insert(format!("{scope}{n}"), c);
			}
		}
	}

	fn adopt(
		&mut self,
		parent: Option<Entity>,
		e: Entity
	) {
		if let Some(p) = parent {
			self.b.commands.entity(p).add_child(e);
		}
	}

	/// A wall box through the placement (the Rust `wbox`: tiny pieces are skipped).
	#[allow(clippy::too_many_arguments)]
	fn wbox(
		&mut self,
		xf: &Xf,
		along_x: bool,
		u: (f32, f32),
		w: (f32, f32),
		y: (f32, f32),
		m: &Mat
	) -> Result<(), String> {
		if u.1 - u.0 < 0.01 || y.1 - y.0 < 0.01 {
			return Ok(());
		}
		let (min, max) = if along_x {
			(Vec3::new(u.0, y.0, w.0), Vec3::new(u.1, y.1, w.1))
		} else {
			(Vec3::new(w.0, y.0, u.0), Vec3::new(w.1, y.1, u.1))
		};
		let (min, max) = xf.aabb(min, max)?;
		self.b.wall(min, max, m);
		Ok(())
	}

	fn items(
		&mut self,
		file: &str,
		items: &[Item],
		xf: Xf,
		scope: &str,
		parent: Option<Entity>,
		depth: u32
	) {
		if depth > 24 {
			self.built.errors.push(format!("{file}: nesting deeper than 24 levels"));
			return;
		}
		for item in items {
			if let Err(msg) = self.item(file, item, xf, scope, parent, depth) {
				self.fail(file, item, msg);
			}
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn instances(
		&mut self,
		file: &str,
		items: &[Item],
		xf: Xf,
		scope: &str,
		parent: Option<Entity>,
		depth: u32,
		(at, yaw, mirror, repeat, name): (V3, f32, Mirror, &Option<Repeat>, &Option<String>)
	) {
		let place = Xf::place(v(at), yaw, mirror);
		let inner_scope = match name {
			Some(n) => format!("{scope}{n}/"),
			None => scope.to_string()
		};
		for k in 0..count_of(repeat) {
			let step = repeat.as_ref().map(|r| v(r.step) * k as f32).unwrap_or(Vec3::ZERO);
			let here = xf.then(place).then(Xf { off: step, ..Xf::ID });
			self.items(file, items, here, &inner_scope, parent, depth + 1);
		}
	}

	fn item(
		&mut self,
		file: &str,
		item: &Item,
		xf: Xf,
		scope: &str,
		parent: Option<Entity>,
		depth: u32
	) -> Result<(), String> {
		match item {
			Item::Solid { name, min, max, mat } => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let (lo, hi) = xf.aabb(v(*min), v(*max))?;
				let idx = self.b.colliders.len();
				let e = self.b.solid(lo, hi, &m.handle);
				self.register(scope, name, Some(e), Some(idx));
			}
			Item::Wall { name, min, max, mat } => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let (lo, hi) = xf.aabb(v(*min), v(*max))?;
				let idx = self.b.colliders.len();
				let e = self.b.wall(lo, hi, &m);
				self.register(scope, name, Some(e), Some(idx));
			}
			Item::Invisible { name, min, max } => {
				let (lo, hi) = xf.aabb(v(*min), v(*max))?;
				let idx = self.b.colliders.len();
				self.b.invisible(lo, hi);
				self.register(scope, name, None, Some(idx));
			}
			Item::Slope {
				x,
				z_low,
				z_high,
				y_low,
				y_high
			} => {
				if !xf.grid() || xf.lin.x_axis.x.abs() < 0.5 {
					return Err("a Slope can only be mirrored, not turned".into());
				}
				let (a, b) = (
					xf.point(Vec3::new(x.0, 0.0, *z_low)),
					xf.point(Vec3::new(x.1, 0.0, *z_high))
				);
				self.b
					.slope_z(a.x, b.x, a.z, b.z, *y_low + xf.off.y, *y_high + xf.off.y);
			}
			Item::Stairs {
				min,
				max,
				dir,
				count,
				mat
			} => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let (min, max) = (v(*min), v(*max));
				let n = *count as f32;
				let rise = (max.y - min.y) / n;
				for i in 0..*count {
					let k = i as f32;
					let h = (k + 1.0) * rise;
					let (lo, hi) = match dir {
						Dir::X => {
							let tread = (max.x - min.x) / n;
							let x0 = min.x + k * tread;
							(Vec3::new(x0, min.y, min.z), Vec3::new(x0 + tread, min.y + h, max.z))
						}
						Dir::NegX => {
							let tread = (max.x - min.x) / n;
							let x1 = max.x - k * tread;
							(Vec3::new(x1 - tread, min.y, min.z), Vec3::new(x1, min.y + h, max.z))
						}
						Dir::Z => {
							let tread = (max.z - min.z) / n;
							let z0 = min.z + k * tread;
							(Vec3::new(min.x, min.y, z0), Vec3::new(max.x, min.y + h, z0 + tread))
						}
						Dir::NegZ => {
							let tread = (max.z - min.z) / n;
							let z1 = max.z - k * tread;
							(Vec3::new(min.x, min.y, z1 - tread), Vec3::new(max.x, min.y + h, z1))
						}
					};
					let (lo, hi) = xf.aabb(lo, hi)?;
					self.b.solid(lo, hi, &m.handle);
				}
			}
			Item::HoledWall {
				along,
				u,
				w,
				y,
				holes,
				mat
			} => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let ax = *along == Along::X;
				let mut sorted: Vec<&Hole> = holes.iter().collect();
				sorted.sort_by(|a, b| a.u.0.total_cmp(&b.u.0));
				let mut cur = u.0;
				for h in sorted {
					self.wbox(&xf, ax, (cur, h.u.0), *w, *y, &m)?;
					self.wbox(&xf, ax, h.u, *w, (y.0, y.0 + h.bottom), &m)?;
					self.wbox(&xf, ax, h.u, *w, (y.0 + h.top, y.1), &m)?;
					cur = h.u.1;
				}
				self.wbox(&xf, ax, (cur, u.1), *w, *y, &m)?;
			}
			Item::Slab { x, z, y, hole, mat } => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let wall = |this: &mut Self, a: Vec3, b: Vec3| -> Result<(), String> {
					let (lo, hi) = xf.aabb(a, b)?;
					// A hole that touches the slab's edge leaves a zero-width strip: its
					// faces would sit exactly on the neighbouring slab's and z-fight.
					let d = hi - lo;
					if d.x < 0.005 || d.y < 0.005 || d.z < 0.005 {
						return Ok(());
					}
					this.b.wall(lo, hi, &m);
					Ok(())
				};
				match hole {
					None => wall(self, Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1))?,
					Some((hx0, hz0, hx1, hz1)) => {
						wall(self, Vec3::new(x.0, y.0, z.0), Vec3::new(*hx0, y.1, z.1))?;
						wall(self, Vec3::new(*hx1, y.0, z.0), Vec3::new(x.1, y.1, z.1))?;
						wall(self, Vec3::new(*hx0, y.0, z.0), Vec3::new(*hx1, y.1, *hz0))?;
						wall(self, Vec3::new(*hx0, y.0, *hz1), Vec3::new(*hx1, y.1, z.1))?;
					}
				}
			}
			Item::Piece {
				name,
				at,
				size,
				rot,
				mat,
				uv
			} => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let e = self
					.b
					.piece(xf.point(v(*at)), v(*size), xf.rot(euler(*rot)), &m, v(*uv));
				self.adopt(parent, e);
				self.register(scope, name, Some(e), None);
			}
			Item::SplitWall {
				along,
				min,
				max,
				neg,
				pos
			} => {
				let (neg, pos) = (
					self.mat(neg).ok_or("unknown material")?,
					self.mat(pos).ok_or("unknown material")?
				);
				let (min, max) = (v(*min), v(*max));
				// The cut runs through the middle of the thickness (z for a wall along x).
				let (a_max, b_min) = match along {
					Along::X => {
						let mid = (min.z + max.z) / 2.0;
						(Vec3::new(max.x, max.y, mid), Vec3::new(min.x, min.y, mid))
					}
					Along::Z => {
						let mid = (min.x + max.x) / 2.0;
						(Vec3::new(mid, max.y, max.z), Vec3::new(mid, min.y, min.z))
					}
				};
				for (lo, hi, m) in [(min, a_max, &neg), (b_min, max, &pos)] {
					let (lo, hi) = xf.aabb(lo, hi)?;
					self.b.wall(lo, hi, m);
				}
			}
			Item::Deco {
				name,
				shape,
				at,
				rot,
				scale,
				mat,
				interact
			} => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let mesh: Mesh = match shape {
					Shape::Cuboid(s) => Cuboid::new(s.0, s.1, s.2).into(),
					Shape::Sphere(r) => Sphere::new(*r).into(),
					Shape::UvSphere(r, a, b) => Sphere::new(*r).mesh().uv(*a, *b),
					Shape::Cylinder(r, h) => with_tangents(Cylinder::new(*r, *h).into()),
					Shape::Prism(r, h, sides) => Cylinder::new(*r, *h).mesh().resolution(*sides).into(),
					Shape::Quad(w, h) => with_tangents(Rectangle::new(*w, *h).into()),
					Shape::Disc(r, n) => with_tangents(Circle::new(*r).mesh().resolution(*n).into()),
					Shape::Triangle(a, b, c) => Triangle3d::new(v(*a), v(*b), v(*c)).into(),
					Shape::Gable { w, d, rise } => crate::outside::gable(*w, *d, *rise, m.tile)
				};
				let t = Transform::from_translation(xf.point(v(*at)))
					.with_rotation(xf.rot(euler(*rot)))
					.with_scale(v(*scale));
				let e = self.b.deco(mesh, &m.handle, t);
				self.adopt(parent, e);
				if let Some(i) = interact {
					self.interactable(e, i, v(*at), &xf, scope);
				}
				self.register(scope, name, Some(e), None);
			}
			Item::Rod { a, b, radius, mat } => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let e = self.b.rod(xf.point(v(*a)), xf.point(v(*b)), *radius, &m.handle);
				self.adopt(parent, e);
			}
			Item::Polyline { pts, radius, mat } => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let pts: Vec<Vec3> = pts.iter().map(|p| xf.point(v(*p))).collect();
				self.b.polyline(&pts, *radius, &m.handle);
			}
			Item::Prop {
				name,
				model,
				at,
				yaw,
				scale,
				collider,
				push
			} => {
				let path = if model.contains('/') || model.contains('.') {
					model.clone()
				} else {
					format!("models/{model}/{model}.gltf")
				};
				let rot = xf.rot(Quat::from_rotation_y(yaw.to_radians()));
				let t = Transform::from_translation(xf.point(v(*at)))
					.with_rotation(rot)
					.with_scale(Vec3::splat(*scale));
				if let Some(c) = collider {
					let (s, co) = rot.to_euler(EulerRot::YXZ).0.sin_cos();
					let (ex, ez) = (
						co.abs() * c.half.0 + s.abs() * c.half.1,
						s.abs() * c.half.0 + co.abs() * c.half.1
					);
					let p = t.translation;
					let idx = self.b.colliders.len();
					self.b.colliders.push(Aabb {
						min: Vec3::new(p.x - ex, p.y, p.z - ez),
						max: Vec3::new(p.x + ex, p.y + c.height, p.z + ez)
					});
					self.register(scope, name, None, Some(idx));
				}
				let scene = self.host.assets.load(GltfAssetLabel::Scene(0).from_asset(path));
				let mut e = self.b.commands.spawn((WorldAssetRoot(scene), t));
				if let Some(p) = push {
					e.insert(Pushable {
						half:   p.half.0,
						height: p.height,
						vel:    Vec2::ZERO
					});
				}
				let e = e.id();
				self.adopt(parent, e);
				self.register(scope, name, Some(e), None);
			}
			Item::Text {
				text,
				at,
				px,
				depth,
				mat,
				skip,
				tilt
			} => {
				let m = self.mat(mat).ok_or("unknown material")?;
				let fate = |i: usize| {
					if skip.contains(&(i as u32)) {
						None
					} else {
						Some(tilt.get(&(i as u32)).copied().unwrap_or(0.0).to_radians())
					}
				};
				for (c, size, q) in crate::hospital::letter_boxes(text, v(*at), *px, *depth, &fate) {
					let t = Transform::from_translation(xf.point(c)).with_rotation(xf.rot(q));
					let e = self.b.deco(Cuboid::new(size.x, size.y, size.z).into(), &m.handle, t);
					self.adopt(parent, e);
				}
			}
			Item::Part {
				name,
				model,
				mesh,
				material,
				primitive,
				shadow,
				at,
				rot,
				scale
			} => {
				let path = if model.contains('/') || model.contains('.') {
					model.clone()
				} else {
					format!("models/{model}/{model}.gltf")
				};
				let mesh_h = self.host.assets.load::<Mesh>(
					GltfAssetLabel::Primitive {
						mesh:      *mesh as usize,
						primitive: *primitive as usize
					}
					.from_asset(path.clone())
				);
				// (Since Bevy 0.20 the material itself is a GltfMaterial; the StandardMaterial
				// made from it sits under "/std".)
				let label = GltfAssetLabel::Material {
					index:             *material as usize,
					is_scale_inverted: false
				};
				let mat_h = self.host.assets.load::<StandardMaterial>(format!("{path}#{label}/std"));
				let t = Transform::from_translation(xf.point(v(*at)))
					.with_rotation(xf.rot(euler(*rot)))
					.with_scale(Vec3::splat(*scale));
				let mut e = self.b.commands.spawn((Mesh3d(mesh_h), MeshMaterial3d(mat_h), t));
				if !*shadow {
					e.insert(bevy::light::NotShadowCaster);
				}
				let e = e.id();
				self.adopt(parent, e);
				self.register(scope, name, Some(e), None);
			}
			Item::Mark { tag, at, yaw, size } => {
				// Where the mark faces (-Z turned by its yaw) through the placement.
				let facing = xf.lin * (Quat::from_rotation_y(yaw.to_radians()) * Vec3::NEG_Z);
				let yaw_deg = (-facing.x).atan2(-facing.z).to_degrees();
				self.built.marks.push(Marked {
					tag: tag.clone(),
					at: xf.point(v(*at)),
					yaw_deg,
					size: v(*size)
				});
			}
			Item::Point {
				name,
				at,
				color,
				intensity,
				range,
				shadows,
				hidden
			} => {
				let mut e = self.b.commands.spawn((
					PointLight {
						color: col(*color),
						intensity: *intensity,
						range: *range,
						shadow_maps_enabled: *shadows,
						..default()
					},
					Transform::from_translation(xf.point(v(*at)))
				));
				if *hidden {
					e.insert(Visibility::Hidden);
				}
				let e = e.id();
				self.adopt(parent, e);
				self.register(scope, name, Some(e), None);
			}
			Item::Spot {
				name,
				at,
				look_at,
				color,
				intensity,
				range,
				inner,
				outer,
				shadows,
				hidden
			} => {
				let mut e = self.b.commands.spawn((
					SpotLight {
						color: col(*color),
						intensity: *intensity,
						range: *range,
						inner_angle: inner.to_radians(),
						outer_angle: outer.to_radians(),
						shadow_maps_enabled: *shadows,
						..default()
					},
					Transform::from_translation(xf.point(v(*at))).looking_at(xf.point(v(*look_at)), Vec3::Y)
				));
				if *hidden {
					e.insert(Visibility::Hidden);
				}
				let e = e.id();
				self.adopt(parent, e);
				self.register(scope, name, Some(e), None);
			}
			Item::Node {
				name,
				at,
				rot,
				interact,
				children
			} => {
				let e = self
					.b
					.commands
					.spawn((
						Transform::from_translation(xf.point(v(*at))).with_rotation(xf.rot(euler(*rot))),
						Visibility::default()
					))
					.id();
				self.adopt(parent, e);
				if let Some(i) = interact {
					self.interactable(e, i, v(*at), &xf, scope);
				}
				self.register(scope, &Some(name.clone()), Some(e), None);
				self.items(file, children, Xf::ID, &format!("{scope}{name}/"), Some(e), depth + 1);
			}
			Item::Group {
				name,
				at,
				yaw,
				mirror,
				repeat,
				items
			} => {
				self.instances(
					file,
					items,
					xf,
					scope,
					parent,
					depth,
					(*at, *yaw, *mirror, repeat, name)
				);
			}
			Item::Use {
				prefab,
				name,
				at,
				yaw,
				mirror,
				repeat
			} => {
				let (pfile, items) = *self
					.prefabs
					.get(prefab.as_str())
					.ok_or_else(|| format!("unknown prefab {prefab:?}"))?;
				self.instances(
					pfile,
					items,
					xf,
					scope,
					parent,
					depth,
					(*at, *yaw, *mirror, repeat, name)
				);
			}
			Item::Include {
				file: rel,
				name,
				at,
				yaw,
				mirror,
				repeat
			} => {
				let target = join(file, rel);
				let set = self.set;
				let f = set
					.files
					.get(&target)
					.ok_or_else(|| format!("{target:?} was not loaded"))?;
				self.instances(
					&target,
					&f.items,
					xf,
					scope,
					parent,
					depth,
					(*at, *yaw, *mirror, repeat, name)
				);
			}
		}
		Ok(())
	}

	fn interactable(
		&mut self,
		e: Entity,
		i: &InteractDef,
		own: Vec3,
		xf: &Xf,
		scope: &str
	) {
		let centre = i.at.map(v).unwrap_or(own);
		let (lo, hi) = xf.aabb_loose(centre - v(i.size) * 0.5, centre + v(i.size) * 0.5);
		let bounds = Aabb::new(lo, hi);
		match &i.action {
			ActionDef::Message(m) => {
				self.b.commands.entity(e).insert(Interactable {
					prompt: i.prompt.clone(),
					bounds,
					action: Action::Message(m.clone())
				});
			}
			ActionDef::Story(s) => match story_action(s) {
				Some(a) => {
					self.b.commands.entity(e).insert(Interactable {
						prompt: i.prompt.clone(),
						bounds,
						action: Action::Story(a)
					});
				}
				None => self.built.errors.push(format!("unknown story action {s:?}"))
			},
			ActionDef::ToggleLight(l) => {
				self.toggles
					.push((e, l.clone(), scope.to_string(), i.prompt.clone(), bounds));
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn mirror_and_turn_map_points_and_boxes() {
		let xf = Xf::place(Vec3::new(10.0, 0.0, 0.0), 90.0, Mirror::None);
		// Yaw 90 turns +X toward -Z.
		assert!((xf.point(Vec3::X) - Vec3::new(10.0, 0.0, -1.0)).length() < 1e-5);
		let (lo, hi) = xf.aabb(Vec3::new(0.0, 0.0, 0.0), Vec3::new(2.0, 1.0, 1.0)).unwrap();
		assert!((lo - Vec3::new(10.0, 0.0, -2.0)).length() < 1e-5 && (hi - Vec3::new(11.0, 1.0, 0.0)).length() < 1e-5);
		let m = Xf::place(Vec3::ZERO, 0.0, Mirror::X);
		let (lo, hi) = m.aabb(Vec3::new(1.0, 0.0, 0.0), Vec3::new(3.0, 1.0, 1.0)).unwrap();
		assert!(lo.x == -3.0 && hi.x == -1.0);
	}

	#[test]
	fn colliders_refuse_odd_angles() {
		assert!(Xf::place(Vec3::ZERO, 33.0, Mirror::None)
			.aabb(Vec3::ZERO, Vec3::ONE)
			.is_err());
		assert!(Xf::place(Vec3::ZERO, 180.0, Mirror::None)
			.aabb(Vec3::ZERO, Vec3::ONE)
			.is_ok());
	}

	#[test]
	fn a_turned_placement_turns_what_is_in_it() {
		let near = |a: Quat, b: Quat| a.dot(b).abs() > 0.99999;
		let q = Quat::from_rotation_x(0.5);
		for yaw in [90.0f32, 33.0, 180.0, -90.0] {
			let xf = Xf::place(Vec3::ZERO, yaw, Mirror::None);
			// A box with no turn of its own comes out turned by the placement ...
			assert!(
				near(xf.rot(Quat::IDENTITY), Quat::from_rotation_y(yaw.to_radians())),
				"yaw {yaw}"
			);
			// ... and one with a tilt keeps it, the placement's turn on top.
			assert!(
				near(xf.rot(q), Quat::from_rotation_y(yaw.to_radians()) * q),
				"yaw {yaw} tilted"
			);
		}
		// Placements nest: a group turned 90 inside one turned 90 turns 180.
		let two = Xf::place(Vec3::ZERO, 90.0, Mirror::None).then(Xf::place(Vec3::ZERO, 90.0, Mirror::None));
		assert!(near(
			two.rot(Quat::IDENTITY),
			Quat::from_rotation_y(std::f32::consts::PI)
		));
		// A mirror only mirrors the item's own turn (as it always did), and nothing else comes in.
		let m = Xf::place(Vec3::ZERO, 0.0, Mirror::Z);
		assert!(near(m.rot(q), Quat::from_rotation_x(-0.5)));
		assert!(near(m.rot(Quat::IDENTITY), Quat::IDENTITY));
		// Mirrored then turned: the mirrored tilt, the turn on top.
		let mt = Xf::place(Vec3::ZERO, 90.0, Mirror::Z);
		assert!(near(
			mt.rot(q),
			Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-0.5)
		));
		// The points still go where the map says.
		assert!((mt.point(Vec3::X) - (Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2) * Vec3::X)).length() < 1e-5);
	}

	#[test]
	fn mirroring_flips_a_yaw() {
		let m = Xf::place(Vec3::ZERO, 0.0, Mirror::X);
		let q = m.rot(Quat::from_rotation_y(0.4));
		assert!((q.to_euler(EulerRot::YXZ).0 + 0.4).abs() < 1e-5);
	}

	/// Build a map from text through the real interpreter, headless.
	fn built(files: &[(&str, &str)]) -> (Built, Vec<crate::world::Aabb>) {
		use crate::maps::data::{parse, testutil::*, validate};
		let src = parse::MemSource(files.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect());
		let (set, errs) = parse::load(&src, files[0].0);
		assert!(errs.is_empty(), "{errs:?}");
		let errs = validate::validate(&set, &Default::default());
		assert!(errs.is_empty(), "{errs:?}");
		let mut app = test_app();
		let set = std::sync::Arc::new(set);
		let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
		let (s2, slot2) = (set.clone(), slot.clone());
		run(
			&mut app,
			move |mut commands: Commands,
			      mut meshes: ResMut<Assets<Mesh>>,
			      mut mats: ResMut<Assets<StandardMaterial>>,
			      mut images: ResMut<Assets<Image>>,
			      assets: Res<AssetServer>,
			      mut colliders: ResMut<crate::world::Colliders>| {
				let mut b = Builder {
					commands:  &mut commands,
					meshes:    &mut meshes,
					colliders: &mut colliders.0
				};
				let mut host = Host {
					mats:   &mut mats,
					images: &mut images,
					assets: &assets,
					lib:    Default::default()
				};
				*slot2.lock().unwrap() = Some(build(&mut b, &mut host, &s2));
			}
		);
		let built = slot.lock().unwrap().take().unwrap();
		let cols = app.world().resource::<crate::world::Colliders>().0.clone();
		(built, cols)
	}

	#[test]
	fn repeat_mirror_yaw_and_names_in_a_small_map() {
		let (built, cols) = built(&[(
			"a.ron",
			r#"(
				materials: { "m": (color: (1, 1, 1)) },
				prefabs: { "post": [Solid(name: "p", min: (0, 0, 0), max: (1, 2, 1), mat: "m")] },
				items: [
					Group(at: (10, 0, 0), repeat: (count: 3, step: (0, 0, 4)), items: [Use(prefab: "post", name: "row")]),
					Use(prefab: "post", at: (0, 0, 0), yaw: 90, mirror: X, name: "turned"),
					Point(name: "l", at: (0, 3, 0), color: (1, 1, 1), intensity: 1),
				],
			)"#
		)]);
		assert!(built.errors.is_empty(), "{:?}", built.errors);
		assert_eq!(cols.len(), 4);
		assert_eq!((cols[2].min.x, cols[2].min.z), (10.0, 8.0));
		// Turned by a quarter, a 1 x 2 x 1 box keeps its size.
		let t = cols[3];
		assert!((t.max - t.min - Vec3::new(1.0, 2.0, 1.0)).length() < 1e-5, "{t:?}");
		assert!(built.entities.contains_key("row/p") && built.entities.contains_key("turned/p"));
		assert_eq!(built.colliders["turned/p"], 3);
		assert!(built.entities.contains_key("l"));
	}

	#[test]
	fn a_collider_in_a_rotated_group_is_an_error_not_a_panic() {
		let (built, cols) = built(&[(
			"a.ron",
			r#"(materials: { "m": (color: (1, 1, 1)) },
			items: [Group(yaw: 30, items: [Solid(min: (0, 0, 0), max: (1, 1, 1), mat: "m")]),
			        Solid(min: (5, 0, 0), max: (6, 1, 1), mat: "m")])"#
		)]);
		assert_eq!(built.errors.len(), 1, "{:?}", built.errors);
		assert!(built.errors[0].contains("90 degrees"));
		assert_eq!(cols.len(), 1, "the rest of the map is still built");
	}

	#[test]
	fn the_worked_example_builds_and_the_second_ward_is_a_turned_mirror() {
		let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/examples");
		let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
		let (wards, ward) = (read("wards.ron"), read("ward.ron"));
		let (built, cols) = built(&[("wards.ron", &wards), ("ward.ron", &ward)]);
		assert!(built.errors.is_empty(), "{:?}", built.errors);
		// The ground, then the same colliders for each ward.
		let per = (cols.len() - 1) / 2;
		assert_eq!(per * 2 + 1, cols.len());
		// Ward A: x 10..16, z 0..5.2. Ward B is turned 180 about its origin (30, 6) and mirrored in x, which together flip z only: x 30..36, z 0.8..6.
		let hull = |c: &[crate::world::Aabb]| {
			c.iter()
				.fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), a| {
					(lo.min(a.min), hi.max(a.max))
				})
		};
		let (alo, ahi) = hull(&cols[1..1 + per]);
		let (blo, bhi) = hull(&cols[1 + per..]);
		assert!(
			(alo - Vec3::new(10.0, 0.0, 0.0)).length() < 1e-4 && (ahi - Vec3::new(16.0, 3.0, 5.2)).length() < 1e-4,
			"{alo} {ahi}"
		);
		assert!(
			(blo - Vec3::new(30.0, 0.0, 0.8)).length() < 1e-4 && (bhi - Vec3::new(36.0, 3.0, 6.0)).length() < 1e-4,
			"{blo} {bhi}"
		);
	}

	#[test]
	fn a_split_wall_is_two_boxes_cut_through_its_thickness() {
		let (built, cols) = built(&[(
			"a.ron",
			r#"(
				materials: { "in": (color: (1, 0, 0)), "out": (color: (0, 0, 1)) },
				items: [
					SplitWall(along: X, min: (0, 0, 2), max: (4, 3, 2.4), neg: "in", pos: "out"),
					SplitWall(along: Z, min: (5, 0, 0), max: (5.4, 3, 4), neg: "in", pos: "out")
				]
			)"#
		)]);
		assert!(built.errors.is_empty(), "{:?}", built.errors);
		let at = |i: usize| (cols[i].min.to_array(), cols[i].max.to_array());
		// Along x the cut is in z, along z it is in x; the lower half comes first.
		assert_eq!(at(0), ([0.0, 0.0, 2.0], [4.0, 3.0, 2.2]));
		assert_eq!(at(1), ([0.0, 0.0, 2.2], [4.0, 3.0, 2.4]));
		assert_eq!(at(2), ([5.0, 0.0, 0.0], [5.2, 3.0, 4.0]));
		assert_eq!(at(3), ([5.2, 0.0, 0.0], [5.4, 3.0, 4.0]));
	}

	#[test]
	fn flat_shapes_scale_and_triangles_build() {
		let (built, cols) = built(&[(
			"a.ron",
			r#"(
				materials: { "m": (color: (1, 1, 1)) },
				items: [
					Deco(shape: Quad(2, 3), at: (0, 1, 0), rot: (-90, 0, 0), mat: "m"),
					Deco(shape: Disc(1, 16), at: (5, 1, 0), scale: (2, 0.5, 1), mat: "m"),
					Deco(shape: Triangle((0, 0, 0), (0, 1, 0), (0, 0, 1)), at: (9, 1, 0), mat: "m")
				]
			)"#
		)]);
		assert!(built.errors.is_empty(), "{:?}", built.errors);
		assert!(cols.is_empty());
	}
}
