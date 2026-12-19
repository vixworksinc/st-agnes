//! The shop fronts: no two alike. Each has its own name, hand, mark and colours, and one of a
//! handful of ways malls build them: a thick painted frame, a dark panelled header over bay
//! windows, a patterned wall open to the concourse, plain glass, an awning, arches.

use super::{
	kit::{self, rgb, Geo, Hand, Lot, Mark, M},
	plan::*,
	*
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Front {
	Frame,
	Bays,
	Open,
	Wall,
	Sheer,
	Awning,
	Arch
}

/// What the front's faced with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin {
	Plain,
	Check,
	Dots,
	Stripes,
	Panels,
	Brick,
	Chevron,
	Grid,
	Wood,
	Marble,
	Cream
}

#[derive(Clone, Copy, Debug)]
pub struct Brand {
	pub hand:  Hand,
	pub front: Front,
	pub skin:  Skin,
	pub a:     [u8; 3],
	pub b:     [u8; 3],
	/// What colour its letters light up.
	pub ink:   [u8; 3]
}

#[rustfmt::skip]
pub fn brand(name: &str) -> Brand {
	use {Front as F, Mark as K, Skin as S};
	let b = |font, space, lean, mark, front, skin, a, b, ink| Brand { hand: Hand { font, space, lean, mark }, front, skin, a, b, ink };
	let white = [255, 250, 240];
	match name {
		"ORSINO" => b("times.ttf", 0.16, 0.0, K::None, F::Bays, S::Panels, [38, 24, 20], [24, 15, 12], [255, 226, 168]),
		"SIDE B RECORDS" => b("ariblk.ttf", -0.02, 0.18, K::Disc, F::Frame, S::Plain, [196, 58, 22], [246, 222, 178], [255, 238, 206]),
		"PIXEL PIER" => b("bahnschrift.ttf", 0.06, 0.0, K::Bolt, F::Open, S::Grid, [26, 16, 58], [150, 40, 200], [90, 240, 255]),
		"AUTOPHOBIA" => b("segoeuil.ttf", 0.2, 0.0, K::None, F::Sheer, S::Plain, [9, 9, 10], [0, 0, 0], [255, 255, 255]),
		"SECURITY" => b("arialbd.ttf", 0.1, 0.0, K::None, F::Wall, S::Plain, [150, 152, 154], [60, 62, 66], white),
		"TELEVISTA" => b("framd.ttf", 0.02, 0.12, K::Ring, F::Sheer, S::Plain, [14, 40, 92], [10, 24, 60], [140, 200, 255]),
		"GREENFARE" => b("trebucbd.ttf", -0.01, 0.0, K::Leaf, F::Open, S::Stripes, [34, 104, 52], [242, 240, 226], [214, 255, 190]),
		"LING LEAN" => b("seguibli.ttf", 0.03, 0.0, K::Star, F::Frame, S::Plain, [86, 34, 140], [20, 12, 34], [214, 150, 255]),
		"REWIND VIDEO" => b("impact.ttf", 0.02, 0.1, K::Ring, F::Frame, S::Plain, [22, 44, 150], [246, 204, 32], [255, 220, 60]),
		"TOYLOFT" => b("comicbd.ttf", 0.02, 0.0, K::Blocks, F::Wall, S::Dots, [240, 186, 30], [255, 250, 238], [255, 90, 70]),
		"NORDHALL" => b("segoeuil.ttf", 0.26, 0.0, K::Peak, F::Sheer, S::Wood, [196, 170, 138], [40, 40, 40], white),
		"WELLMORE PHARMACY" => b("segoeuib.ttf", 0.0, 0.0, K::Cross, F::Sheer, S::Plain, [240, 244, 242], [30, 130, 80], [90, 255, 150]),
		"CINNAMON ROW" => b("segoescb.ttf", 0.0, 0.0, K::Sun, F::Awning, S::Wood, [140, 92, 60], [176, 54, 34], [255, 214, 150]),
		"MIRABELLE" => b("georgiai.ttf", 0.04, 0.0, K::Petals, F::Wall, S::Dots, [232, 120, 152], [255, 240, 242], white),
		"FIRST CHAPTER" => b("georgiab.ttf", 0.04, 0.0, K::Book, F::Bays, S::Panels, [22, 58, 46], [14, 40, 32], [255, 220, 150]),
		"KESTRELLE" => b("segoeuisl.ttf", 0.3, 0.0, K::None, F::Sheer, S::Marble, [250, 250, 250], [12, 12, 12], white),
		"LONGSTRIDE" => b("seguibli.ttf", 0.0, 0.08, K::Bolt, F::Frame, S::Plain, [18, 20, 26], [230, 60, 30], [255, 120, 70]),
		"OPTIQUE 20" => b("corbelb.ttf", 0.08, 0.0, K::Glasses, F::Sheer, S::Plain, [236, 236, 232], [60, 120, 150], [170, 226, 255]),
		"CIRCUITRY" => b("consolab.ttf", 0.06, 0.0, K::None, F::Frame, S::Grid, [26, 30, 34], [34, 120, 110], [120, 255, 220]),
		"SOLENNA" => b("Candarai.ttf", 0.06, 0.0, K::Sun, F::Arch, S::Cream, [255, 246, 226], [190, 140, 80], [255, 220, 160]),
		"HARLOWE" => b("timesbd.ttf", 0.1, 0.0, K::None, F::Bays, S::Panels, [26, 34, 54], [16, 22, 38], white),
		"PETALUNA" => b("segoesc.ttf", 0.0, 0.0, K::Petals, F::Open, S::Check, [64, 100, 190], [250, 250, 252], white),
		"LITTLE ACRES" => b("segoeprb.ttf", 0.0, 0.0, K::House, F::Awning, S::Brick, [236, 228, 210], [70, 140, 120], [255, 244, 214]),
		"HEARTHSTEAD" => b("constanb.ttf", 0.06, 0.0, K::House, F::Bays, S::Wood, [112, 70, 44], [60, 36, 22], [255, 226, 180]),
		"VANTERRE" => b("sylfaen.ttf", 0.14, 0.0, K::Gem, F::Frame, S::Marble, [255, 255, 255], [160, 130, 70], [255, 220, 140]),
		"THE FOOD HALL" => b("BebasNeue-Regular.ttf", 0.08, 0.0, K::None, F::Open, S::Brick, [150, 60, 40], [196, 176, 150], [255, 170, 90]),
		"ELOWEN" => b("calibrili.ttf", 0.2, 0.0, K::Leaf, F::Arch, S::Plain, [128, 146, 124], [236, 238, 228], white),
		"GRANDISON" => b("cambriab.ttf", 0.1, 0.0, K::Crown, F::Frame, S::Cream, [250, 242, 226], [20, 44, 36], [255, 236, 200]),
		"BRASSWAY" => b("javatext.ttf", 0.1, 0.0, K::Ring, F::Bays, S::Panels, [60, 22, 26], [40, 14, 17], [255, 204, 120]),
		"HOURGLASS" => b("palab.ttf", 0.1, 0.0, K::Glass, F::Bays, S::Marble, [255, 255, 255], [10, 10, 10], [255, 226, 170]),
		"MARLOWE" => b("gadugib.ttf", 0.14, 0.0, K::None, F::Frame, S::Chevron, [30, 30, 32], [222, 216, 204], white),
		"ISOLDE" => b("georgia.ttf", 0.18, 0.0, K::Heart, F::Wall, S::Stripes, [122, 30, 52], [244, 226, 222], [255, 206, 200]),
		"THE LONG SHELF" => b("SpecialElite-Regular.ttf", 0.0, 0.0, K::Book, F::Awning, S::Brick, [120, 64, 48], [34, 52, 76], [255, 230, 180]),
		"TESSARO" => b("tahomabd.ttf", 0.12, 0.14, K::Star, F::Open, S::Chevron, [222, 96, 40], [250, 236, 214], [255, 214, 150]),
		"WALKABOUT" => b("verdanaz.ttf", -0.02, 0.0, K::Peak, F::Frame, S::Wood, [150, 110, 76], [30, 70, 60], [255, 240, 200]),
		"SOFT FURNISHINGS" => b("segoeuil.ttf", 0.12, 0.0, K::Wave, F::Open, S::Plain, [206, 196, 180], [110, 120, 130], white),
		_ => b("Candarab.ttf", 0.14, 0.0, K::Gem, F::Arch, S::Plain, [24, 62, 84], [236, 230, 214], [190, 230, 255])
	}
}

fn skin(
	p: &mut Build,
	b: &Brand
) -> (Handle<StandardMaterial>, f32) {
	const N: usize = 512;
	let lib = |m: M| p.look.mats[&m].clone();
	match b.skin {
		Skin::Marble if b.a[0] > 252 => return lib(M::Dark),
		Skin::Cream => return lib(M::Cream),
		_ => {}
	}
	let colour = Color::srgb_u8(b.a[0], b.a[1], b.a[2]);
	if matches!(b.skin, Skin::Wood | Skin::Marble) {
		let (h, tile) = lib(if b.skin == Skin::Wood { M::Timber } else { M::Cream });
		let mut m = p.mats.get(&h).cloned().unwrap_or_default();
		m.base_color = colour;
		return (p.mats.add(m), tile);
	}
	if b.skin == Skin::Plain {
		let m = StandardMaterial {
			base_color: colour,
			perceptual_roughness: 0.28,
			reflectance: 0.5,
			..default()
		};
		return (p.mats.add(m), 1.0);
	}
	let mut rng = Rng::new(b.a[0] as u64 * 91 + b.b[2] as u64);
	let shades: Vec<f32> = (0..64).map(|_| rng.range(0.9, 1.06)).collect();
	let mut data = Vec::with_capacity(N * N * 4);
	let mut bump = Vec::with_capacity(N * N * 4);
	for y in 0..N {
		for x in 0..N {
			let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
			let mut n = (0.0f32, 0.0f32);
			let groove = |w: f32, d: f32| -> f32 { if d.abs() < w { d.signum() * 40.0 } else { 0.0 } };
			// (How much of the second colour, and the shade.)
			let (k, s) = match b.skin {
				Skin::Check => {
					let h = |a: f32| if (a * 4.0).fract() < 0.5 { 0.0 } else { 0.5 };
					(h(u) + h(v), 1.0)
				}
				Skin::Dots => {
					let dot = |cx: f32, cy: f32| {
						let d = |a: f32, c: f32| ((a - c + 0.5).rem_euclid(1.0) - 0.5).abs();
						((0.17 - (d(u, cx).powi(2) + d(v, cy).powi(2)).sqrt()) * 180.0).clamp(0.0, 1.0)
					};
					(dot(0.25, 0.25).max(dot(0.75, 0.75)), 1.0)
				}
				Skin::Stripes => (if (u * 4.0).fract() < 0.5 { 0.0 } else { 1.0 }, 1.0),
				Skin::Chevron => {
					let z = ((u * 4.0).fract() - 0.5).abs() * 0.5 + v * 2.0;
					(if (z * 2.0).fract() < 0.5 { 0.0 } else { 1.0 }, 1.0)
				}
				Skin::Grid => {
					let d = |a: f32| ((a * 4.0).fract() - 0.5).abs();
					(if d(u).max(d(v)) > 0.485 { 1.0 } else { 0.0 }, 1.0)
				}
				Skin::Panels => {
					let (du, dv) = (u - 0.5, (v * 2.0).fract() - 0.5);
					let (eu, ev) = (0.5 - du.abs(), (0.5 - dv.abs()) * 0.5);
					n = (groove(0.006, 0.5 * du.signum() - du), groove(0.006, (0.5 * dv.signum() - dv) * 0.5));
					(if eu.min(ev) < 0.004 { 1.0 } else { 0.0 }, 1.0)
				}
				_ => {
					// Painted brick, in running bond.
					let row = (v * 8.0).floor();
					let c = u * 4.0 + (row % 2.0) * 0.5;
					let (fx, fy) = (c.fract(), (v * 8.0).fract());
					let (ex, ey) = (fx.min(1.0 - fx) * 0.25, fy.min(1.0 - fy) * 0.125);
					let gap = ex.min(ey);
					if gap < 0.010 {
						n = if ex < ey { (if fx < 0.5 { -34.0 } else { 34.0 }, 0.0) } else { (0.0, if fy < 0.5 { 34.0 } else { -34.0 }) };
					}
					let id = (row as usize * 4 + c.floor() as usize % 4) % 64;
					(0.0, if gap < 0.005 { 0.82 } else { shades[id] })
				}
			};
			for c in 0..3 {
				data.push(((b.a[c] as f32 * (1.0 - k) + b.b[c] as f32 * k) * s).clamp(0.0, 255.0) as u8);
			}
			data.push(255);
			bump.extend([(127.5 + n.0) as u8, (127.5 + n.1) as u8, 250, 255]);
		}
	}
	use bevy::render::render_resource::TextureFormat as T;
	let t = p.images.add(crate::textures::with_mips(N, N, 4, data, T::Rgba8UnormSrgb));
	let bump = p.images.add(crate::textures::with_mips(N, N, 4, bump, T::Rgba8Unorm));
	let m = StandardMaterial {
		base_color_texture: Some(t),
		normal_map_texture: matches!(b.skin, Skin::Panels | Skin::Brick).then_some(bump),
		perceptual_roughness: if b.skin == Skin::Brick { 0.6 } else { 0.32 },
		..default()
	};
	let tile = match b.skin {
		Skin::Panels => 1.9,
		Skin::Brick => 0.9,
		Skin::Dots | Skin::Chevron => 1.3,
		_ => 1.0
	};
	(p.mats.add(m), tile)
}

pub struct Build<'a, 'b, 'w, 's> {
	pub commands: &'a mut Commands<'w, 's>,
	pub meshes:   &'a mut Assets<Mesh>,
	pub mats:     &'a mut Assets<StandardMaterial>,
	pub images:   &'a mut Assets<Image>,
	pub assets:   &'a AssetServer,
	pub look:     &'a kit::Look,
	pub rng:      &'a mut Rng,
	pub lot:      Lot<'b>,
	/// Where a tape might have been left, by shop.
	pub tapes:    Vec<(&'static str, Vec3)>,
	pub spots:    Vec<super::super::school::hide::Spot>
}

impl Build<'_, '_, '_, '_> {
	/// A lamp: where its light comes from, which way it points, and how badly it stutters
	/// (its own fitting then goes out with it).
	pub fn lamp(
		&mut self,
		at: Vec3,
		to: Vec3,
		colour: Color,
		power: f32,
		range: f32,
		fitting: Option<(Handle<StandardMaterial>, LinearRgba)>,
		bad: f32
	) {
		// Most are dead; the few left mostly can't make up their minds.
		let mut bad = bad;
		if !super::POWER {
			if !self.rng.chance(super::SURVIVE) {
				return;
			}
			if fitting.is_some() {
				bad = bad.max(self.rng.range(0.2, 0.65));
			}
		}
		if let Some((panel, _)) = &fitting {
			super::SURVIVORS.lock().unwrap_or_else(|e| e.into_inner()).push(panel.id());
		}
		let mut e = self.commands.spawn((
			SpotLight {
				color: colour,
				intensity: power,
				range,
				radius: 0.1,
				inner_angle: 0.5,
				outer_angle: 1.3,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_translation(at).looking_to(to, if to.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
		));
		if let Some((panel, glow)) = fitting {
			e.insert(Tube {
				panel,
				seed: self.rng.range(0.0, 100.0),
				bad,
				glow
			});
		}
	}

	pub fn model(
		&mut self,
		name: &str,
		at: Vec3,
		yaw: f32,
		scale: f32,
		half: Vec2,
		h: f32
	) {
		let scene: Handle<WorldAsset> = self
			.assets
			.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{name}/{name}.gltf")));
		self.commands.spawn((
			WorldAssetRoot(scene),
			Transform::from_translation(at)
				.with_rotation(Quat::from_rotation_y(yaw))
				.with_scale(Vec3::splat(scale)),
			Loose
		));
		if h > 0.0 {
			let (s, c) = yaw.sin_cos();
			let e = Vec3::new(c.abs() * half.x + s.abs() * half.y, 0.0, s.abs() * half.x + c.abs() * half.y);
			self.lot.hard(at - e, at + e + Vec3::Y * h);
		}
	}

	/// A flat picture on a wall.
	pub fn hang(
		&mut self,
		m: Handle<StandardMaterial>,
		at: Vec3,
		n: Vec3,
		size: Vec2
	) -> Entity {
		let mesh = self.meshes.add(Rectangle::new(size.x, size.y));
		self.commands
			.spawn((
				Mesh3d(mesh),
				MeshMaterial3d(m),
				bevy::light::NotShadowCaster,
				Transform::from_translation(at).looking_to(-n, Vec3::Y)
			))
			.id()
	}

	/// A name in letters that stand off the wall, lit from in them or not; no wider than `wide`.
	#[allow(clippy::too_many_arguments)]
	pub fn letters(
		&mut self,
		text: &str,
		hand: Hand,
		at: Vec3,
		n: Vec3,
		tall: f32,
		wide: f32,
		ink: [u8; 3],
		lit: Option<f32>
	) {
		let (w, ink_a) = kit::write(text, hand, 160);
		let tall = tall.min(wide * 160.0 / w as f32);
		let size = Vec2::new(tall * w as f32 / 160.0, tall);
		let data: Vec<u8> = ink_a.iter().flat_map(|a| [255, 255, 255, (a * 255.0) as u8]).collect();
		let t = self.images.add(crate::textures::with_mips(
			w,
			160,
			4,
			data,
			bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb
		));
		let c = Color::srgb_u8(ink[0], ink[1], ink[2]);
		let l = c.to_linear();
		let side = self.mats.add(StandardMaterial {
			base_color: if lit.is_some() { c.darker(0.25) } else { c.darker(0.12) },
			base_color_texture: Some(t.clone()),
			alpha_mode: AlphaMode::Mask(0.5),
			perceptual_roughness: 0.35,
			metallic: if lit.is_some() { 0.0 } else { 0.5 },
			..default()
		});
		let glow = LinearRgba::rgb(l.red * 7.0, l.green * 7.0, l.blue * 7.0);
		let face = self.mats.add(StandardMaterial {
			base_color: c,
			base_color_texture: Some(t),
			alpha_mode: AlphaMode::Blend,
			emissive: if lit.is_some() { glow } else { LinearRgba::BLACK },
			perceptual_roughness: 0.35,
			..default()
		});
		for i in 0..6 {
			self.hang(side.clone(), at + n * (0.012 + i as f32 * 0.008), n, size);
		}
		self.hang(face.clone(), at + n * 0.062, n, size);
		let Some(bad) = lit.filter(|_| super::POWER || self.rng.chance(super::STILL_LIT * 1.5)) else { return };
		let bad = if super::POWER { bad } else { bad.max(self.rng.range(0.15, 0.5)) };
		super::SURVIVORS.lock().unwrap_or_else(|e| e.into_inner()).push(face.id());
		let (sw, sh, a) = kit::soft(w, 160, &ink_a, 9);
		let data: Vec<u8> = a.iter().flat_map(|a| [255, 255, 255, (a.min(1.0) * 255.0) as u8]).collect();
		let t = kit::picture(self.images, sw, sh, data);
		let halo = self.mats.add(StandardMaterial {
			base_color: Color::BLACK,
			base_color_texture: Some(t),
			emissive: glow * 0.16,
			alpha_mode: AlphaMode::Add,
			..default()
		});
		let k = tall / 20.0;
		self.hang(halo, at + n * 0.008, n, Vec2::new(sw as f32 * k, sh as f32 * k));
		let mut e = self.commands.spawn((
			PointLight {
				color: c,
				intensity: 22_000.0,
				range: 4.5,
				radius: 0.2,
				shadow_maps_enabled: false,
				..default()
			},
			Transform::from_translation(at + n * 0.7)
		));
		if bad > 0.0 {
			e.insert(Tube {
				panel: face,
				seed: self.rng.range(0.0, 100.0),
				bad,
				glow
			});
		}
	}

	/// Just the mark, flat on something.
	pub fn stamp(
		&mut self,
		hand: Hand,
		at: Vec3,
		n: Vec3,
		tall: f32,
		c: Color
	) {
		// (The mark takes up the first stretch of the writing.)
		let (w, ink) = kit::write(".", hand, 160);
		let m = (160.0f32 * 1.12) as usize;
		let data: Vec<u8> = (0..160)
			.flat_map(|y| (0..m).map(move |x| (x, y)))
			.flat_map(|(x, y)| [255, 255, 255, if x < w { (ink[y * w + x] * 255.0) as u8 } else { 0 }])
			.collect();
		let t = kit::picture(self.images, m, 160, data);
		let m = self.mats.add(StandardMaterial {
			base_color: c,
			base_color_texture: Some(t),
			alpha_mode: AlphaMode::Blend,
			cull_mode: None,
			perceptual_roughness: 0.6,
			..default()
		});
		self.hang(m, at, n, Vec2::new(tall * 1.12, tall));
	}
}

/// How high the glass goes, and the ceiling inside.
pub const HEAD: f32 = 3.05;

pub fn front(
	p: &mut Build,
	u: &Unit
) {
	let b = brand(u.name);
	let (y, n) = (u.y(), Vec3::Z * -u.side);
	let at = |x: f32, t: f32, h: f32| Vec3::new(x, y + h, u.z(t));
	let d = u.door();
	let mut sk = Geo::default();
	let one = [1.0f32; 4];
	let (l, r) = (u.x0 + 0.2, u.x1 - 0.2);
	// The mall's own piers between one shop and the next.
	for (x0, x1) in [(u.x0, l), (r, u.x1)] {
		p.lot.solid(M::White, at(x0, 0.0, 0.0), at(x1, 0.25, SOFFIT));
		p.lot.bx(M::Dark, at(x0, -0.012, 0.0), at(x1, 0.0, 0.16));
	}
	let security = u.kind == Kind::Security;
	let wide: f32 = if b.front == Front::Open && u.open() { 2.35 } else { 1.35 };
	let door = (d - wide.min(d - l - 0.3), d + if u.x1 - u.x0 > 12.0 && b.front == Front::Open { 9.2 } else { wide });
	let door = if security { (d - 0.6, d + 0.6) } else { door };
	// Where there's glass: either side of the doorway.
	let out = if b.front == Front::Bays { -0.42 } else { 0.0 };
	let post = match b.front {
		Front::Frame => 0.42,
		Front::Arch => 0.34,
		Front::Sheer => 0.05,
		_ => 0.22
	};
	let low = match b.front {
		Front::Wall => 0.75,
		Front::Awning => 0.55,
		_ => 0.14
	};
	let high = if b.front == Front::Wall { 2.55 } else { HEAD };
	let mut skin_box = |t0: f32, t1: f32, x0: f32, x1: f32, h0: f32, h1: f32| {
		if x1 - x0 > 0.005 && h1 - h0 > 0.005 {
			sk.bx(at(x0, t0, h0), at(x1, t1, h1), one);
		}
	};
	let near = if b.front == Front::Frame { -0.16 } else { -0.03 };
	// The header, right across; the doorway's jambs; the far ends.
	skin_box(near, 0.2, l, r, HEAD, SOFFIT - if b.front == Front::Frame { 0.12 } else { 0.0 });
	p.lot.hard(at(l, 0.0, HEAD), at(r, 0.2, SOFFIT));
	let mut glass: Vec<(f32, f32)> = Vec::new();
	for (g0, g1) in [(l, door.0), (door.1, r)] {
		if g1 - g0 < 0.2 {
			continue;
		}
		let open = b.front == Front::Open || security;
		if open || g1 - g0 < post * 2.0 + 0.4 {
			skin_box(near, 0.2, g0, g1, 0.0, HEAD);
			p.lot.hard(at(g0, 0.0, 0.0), at(g1, 0.2, HEAD));
			continue;
		}
		skin_box(near, 0.2, g0, g0 + post, 0.0, HEAD);
		skin_box(near, 0.2, g1 - post, g1, 0.0, HEAD);
		let w = (g0 + post, g1 - post);
		skin_box(near, 0.2, w.0, w.1, 0.0, low);
		skin_box(near, 0.2, w.0, w.1, high, HEAD);
		p.lot.hard(at(g0, 0.05, 0.0), at(g1, 0.17, HEAD));
		glass.push(w);
	}
	for w in &glass {
		let (w0, w1) = *w;
		let t = 0.1 + out;
		p.lot.bx(M::Glass, at(w0, t, low), at(w1, t + 0.012, high));
		let metal = if matches!(b.front, Front::Bays) || b.ink[2] < 180 { M::Black } else { M::Steel };
		if out < 0.0 {
			// A box of glass standing out from the wall, with a lid and a floor.
			for x in [w0, w1 - 0.012] {
				p.lot.bx(M::Glass, at(x, t, low), at(x + 0.012, 0.05, high));
			}
			for (h0, h1) in [(0.0, low + 0.05), (high - 0.06, high + 0.1)] {
				p.lot.bx(metal, at(w0 - 0.03, t - 0.03, h0), at(w1 + 0.03, 0.0, h1));
			}
			p.lot.hard(at(w0, t, 0.0), at(w1, 0.05, high));
		}
		let panes = ((w1 - w0) / 1.25).round().max(1.0) as usize;
		for i in 0..=panes {
			let x = w0 + (w1 - w0) * i as f32 / panes as f32;
			let k = if i == 0 || i == panes { 0.022 } else { 0.007 };
			p.lot.bx(metal, at(x - k, t - 0.02, low), at(x + k, t + 0.03, high));
		}
		for h in [low, high - 0.04] {
			p.lot.bx(metal, at(w0, t - 0.02, h), at(w1, t + 0.03, h + 0.04));
		}
		if b.front == Front::Arch {
			// The wall comes down round the head of the window in a curve.
			const K: usize = 20;
			let rise = 0.85;
			let curve = |i: usize| {
				let a = i as f32 / K as f32 * 2.0 - 1.0;
				(w0 + (w1 - w0) * i as f32 / K as f32, HEAD - rise + rise * (1.0 - a * a).sqrt() - 0.06)
			};
			for i in 0..K {
				let ((x0, h0), (x1, h1)) = (curve(i), curve(i + 1));
				sk.flat([at(x0, near, h0), at(x1, near, h1), at(x1, near, HEAD), at(x0, near, HEAD)], n, one);
				sk.flat([at(x0, near, h0), at(x1, near, h1), at(x1, 0.1, h1), at(x0, 0.1, h0)], Vec3::NEG_Y, one);
				p.lot.m(M::Steel).rod(at(x0, near - 0.005, h0), at(x1, near - 0.005, h1), 0.014, 6, one);
			}
		}
		if b.front == Front::Awning {
			let (c1, c2) = (rgb(b.b[0], b.b[1], b.b[2]), rgb(244, 238, 226));
			let k = ((w1 - w0) / 0.25).round() as usize;
			for i in 0..k {
				let x = |i: usize| w0 - 0.1 + (w1 - w0 + 0.2) * i as f32 / k as f32;
				let c = if i % 2 == 0 { c1 } else { c2 };
				let (a, e) = ((HEAD + 0.02, -0.04), (HEAD - 0.5, -0.85));
				let slope = (Vec3::Y * 0.8 + n * 0.5).normalize();
				for s in [1.0f32, -1.0] {
					p.lot.m(M::Cloth).flat([at(x(i), a.1, a.0), at(x(i + 1), a.1, a.0), at(x(i + 1), e.1, e.0), at(x(i), e.1, e.0)], slope * s, c);
					p.lot.m(M::Cloth).flat([at(x(i), e.1, e.0), at(x(i + 1), e.1, e.0), at(x(i + 1), e.1, e.0 - 0.16), at(x(i), e.1, e.0 - 0.16)], n * s, c);
				}
			}
		}
	}
	if b.front == Front::Wall && !security {
		// A lit pillar of the same stuff by the door.
		let (h, _) = skin(p, &b);
		let mut m = p.mats.get(&h).cloned().unwrap_or_default();
		m.emissive = LinearRgba::rgb(2.2, 2.2, 2.2);
		m.emissive_texture = m.base_color_texture.clone();
		let m = p.mats.add(m);
		p.lot.solid(M::White, at(door.0 - 0.75, -0.14, 0.0), at(door.0, 0.2, HEAD));
		p.hang(m, at(door.0 - 0.375, -0.145, 1.52), n, Vec2::new(0.66, 2.9));
	}
	if !u.open() {
		grille(p, u, door);
	} else if !security {
		// Rolled up over the doorway.
		p.lot.m(M::Steel).rod(at(door.0, 0.34, HEAD + 0.12), at(door.1, 0.34, HEAD + 0.12), 0.1, 10, one);
		for x in [door.0 + 0.01, door.1 - 0.04] {
			p.lot.bx(M::Steel, at(x, 0.22, 0.0), at(x + 0.03, 0.27, HEAD));
		}
	}
	let (mat, tile) = skin(p, &b);
	let mesh = p.meshes.add(sk.mesh(tile));
	p.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default()));

	// The name.
	let dead = p.rng.chance(0.18) && !security;
	let bad = if p.rng.chance(0.24) { p.rng.range(0.25, 0.6) } else { 0.0 };
	let lit = (!dead).then_some(bad);
	let mid = (u.x0 + u.x1) * 0.5;
	if b.front == Front::Frame {
		// On a board of its own, hung out over the doorway.
		let c = rgb(b.b[0], b.b[1], b.b[2]);
		let x = (door.0 + door.1) * 0.5;
		let dark = b.b.iter().map(|c| *c as u32).sum::<u32>() < 330;
		p.lot.tint(M::Gloss, at(x - 1.72, -0.42, HEAD - 0.22), at(x + 1.72, -0.2, HEAD + 0.86), c);
		p.lot.bx(M::Black, at(x - 1.76, -0.4, HEAD - 0.26), at(x + 1.76, -0.22, HEAD + 0.9));
		let ink = if dark { b.ink } else { b.a };
		p.letters(u.name, b.hand, at(x, -0.42, HEAD + 0.32), n, 0.62, 3.1, ink, if dark { lit } else { None });
		for k in [-1.1f32, 0.0, 1.1] {
			p.lot.m(M::Black).tube(&[at(x + k, -0.2, HEAD + 0.96), at(x + k, -0.7, HEAD + 1.02), at(x + k, -0.76, HEAD + 0.92)], 0.014, 6, one);
			p.lot.m(M::Warm).bx(at(x + k - 0.05, -0.79, HEAD + 0.88), at(x + k + 0.05, -0.73, HEAD + 0.92), one);
		}
		p.lamp(at(x, -0.8, HEAD + 0.9), (Vec3::NEG_Y * 0.7 - n * 0.7).normalize(), Color::srgb(1.0, 0.86, 0.68), 30_000.0, 3.5, None, 0.0);
	} else {
		let h = (HEAD + SOFFIT) * 0.5;
		let deep = if security { 0.28 } else { 0.56 };
		p.letters(u.name, b.hand, at(mid, near, h), n, deep, (u.x1 - u.x0 - 1.4).min(6.4), b.ink, lit);
	}
	// And the mark in the corner of the window.
	if let (Some(w), true) = (glass.last(), b.hand.mark != Mark::None && p.rng.chance(0.75)) {
		let pale = Color::srgba(0.95, 0.94, 0.9, 0.85);
		p.stamp(b.hand, at(w.1 - 0.55, 0.09 + out, 1.75), n, 0.42, pale);
	}
}

/// The rolling grille a shut shop's behind.
fn grille(
	p: &mut Build,
	u: &Unit,
	door: (f32, f32)
) {
	let y = u.y();
	let at = |x: f32, t: f32, h: f32| Vec3::new(x, y + h, u.z(t));
	let one = [1.0f32; 4];
	let n = (HEAD / 0.095) as usize;
	for i in 0..n {
		let h = 0.06 + i as f32 * 0.095;
		p.lot.bx(M::Steel, at(door.0, 0.1, h), at(door.1, 0.107, h + 0.007));
	}
	let k = ((door.1 - door.0) / 0.23).round() as usize;
	for i in 0..=k {
		let x = door.0 + (door.1 - door.0) * i as f32 / k as f32;
		p.lot.bx(M::Steel, at(x - 0.004, 0.098, 0.0), at(x + 0.004, 0.109, HEAD));
	}
	p.lot.m(M::Steel).bx(at(door.0, 0.07, 0.0), at(door.1, 0.13, 0.07), one);
	p.lot.hard(at(door.0, 0.05, 0.0), at(door.1, 0.16, HEAD));
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn no_two_shops_look_alike() {
		let mut seen = std::collections::HashSet::new();
		for u in units() {
			let b = brand(u.name);
			assert!(seen.insert(format!("{:?} {:?} {:?} {:?}", b.front, b.skin, b.a, b.hand.font)), "{}", u.name);
		}
		assert_eq!(seen.len(), units().len());
	}
}
