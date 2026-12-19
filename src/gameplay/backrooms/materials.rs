//! The look of every level: textures, panels, and the haze that replaces the night
//! while you are in there. One `Mood` per style says how it is lit.

use bevy::{light::DirectionalLight, pbr::DistanceFog, pbr::FogFalloff, prelude::*};

use super::{gen::Style, levels, Backrooms};
use crate::{
	player::{Player, WorldCamera},
	textures::*
};

/// Number of flicker phases (each has its own emissive material).
pub const FLICKERS: usize = 4;

pub struct Looks {
	pub wall:    Handle<StandardMaterial>,
	pub trim:    Handle<StandardMaterial>,
	pub floor:   Handle<StandardMaterial>,
	pub ceiling: Handle<StandardMaterial>,
	pub lit:     Handle<StandardMaterial>,
	pub dead:    Handle<StandardMaterial>,
	pub flicker: [Handle<StandardMaterial>; FLICKERS],
	pub exit:    Handle<StandardMaterial>,
	/// Cubicle partitions.
	pub block:   Handle<StandardMaterial>,
	/// Desks, benches.
	pub desk:    Handle<StandardMaterial>,
	/// Dead monitors, black pits.
	pub screen:  Handle<StandardMaterial>,
	pub pipe:    Handle<StandardMaterial>,
	pub water:   Handle<StandardMaterial>,
	/// A pale glow for the cracks and doors.
	pub glow:    Handle<StandardMaterial>,
	/// A dial or lamp.
	pub lamp:    Handle<StandardMaterial>
}

/// Metres one repeat of each texture covers.
pub const WALL_TILE: f32 = 1.5;
pub const FLOOR_TILE: f32 = 2.0;
pub const CEIL_TILE: f32 = 1.2;

/// How a level is lit and fogged.
#[derive(Clone, Copy)]
pub struct Mood {
	pub clear:       Color,
	pub ambient:     Color,
	pub ambient_lux: f32,
	pub fog:         Color,
	pub fog_density: f32,
	/// The pooled lamp lights: colour, intensity, range.
	pub light:       Color,
	pub light_power: f32,
	pub light_range: f32,
	/// The glowing panel surface.
	pub panel:       LinearRgba,
	/// A lamp every this many cells (on the (x + y) diagonal), and how many are dead / flicker.
	pub every:       usize,
	pub dead:        f32,
	pub flicker:     f32
}

pub fn mood(style: Style) -> Mood {
	match style {
		Style::Yellow => Mood {
			clear:       Color::srgb(0.2, 0.17, 0.07),
			ambient:     Color::srgb(1.0, 0.88, 0.5),
			ambient_lux: 55.0,
			fog:         Color::srgb(0.24, 0.2, 0.08),
			fog_density: 0.05,
			light:       Color::srgb(1.0, 0.93, 0.7),
			light_power: 420_000.0,
			light_range: 18.0,
			panel:       LinearRgba::rgb(14.0, 12.5, 7.5),
			every:       3,
			dead:        0.12,
			flicker:     0.14
		},
		Style::Garage => Mood {
			clear:       Color::srgb(0.05, 0.035, 0.02),
			ambient:     Color::srgb(1.0, 0.65, 0.3),
			ambient_lux: 28.0,
			fog:         Color::srgb(0.1, 0.07, 0.04),
			fog_density: 0.028,
			light:       Color::srgb(1.0, 0.6, 0.22),
			light_power: 700_000.0,
			light_range: 24.0,
			panel:       LinearRgba::rgb(16.0, 8.0, 2.4),
			every:       4,
			dead:        0.3,
			flicker:     0.1
		},
		Style::Tunnels => Mood {
			clear:       Color::srgb(0.005, 0.006, 0.006),
			ambient:     Color::srgb(0.5, 0.6, 0.6),
			ambient_lux: 8.0,
			fog:         Color::srgb(0.012, 0.014, 0.014),
			fog_density: 0.07,
			light:       Color::srgb(1.0, 0.7, 0.35),
			light_power: 160_000.0,
			light_range: 12.0,
			panel:       LinearRgba::rgb(7.0, 4.0, 1.4),
			every:       7,
			dead:        0.5,
			flicker:     0.2
		},
		Style::Pools => Mood {
			clear:       Color::srgb(0.12, 0.2, 0.22),
			ambient:     Color::srgb(0.7, 0.95, 1.0),
			ambient_lux: 70.0,
			fog:         Color::srgb(0.2, 0.34, 0.36),
			fog_density: 0.045,
			light:       Color::srgb(0.8, 0.97, 1.0),
			light_power: 380_000.0,
			light_range: 20.0,
			panel:       LinearRgba::rgb(8.0, 14.0, 15.0),
			every:       3,
			dead:        0.05,
			flicker:     0.05
		},
		Style::Offices => Mood {
			clear:       Color::srgb(0.05, 0.06, 0.07),
			ambient:     Color::srgb(0.8, 0.9, 1.0),
			ambient_lux: 38.0,
			fog:         Color::srgb(0.07, 0.08, 0.1),
			fog_density: 0.03,
			light:       Color::srgb(0.85, 0.95, 1.0),
			light_power: 360_000.0,
			light_range: 18.0,
			panel:       LinearRgba::rgb(10.0, 12.0, 14.0),
			every:       3,
			dead:        0.35,
			flicker:     0.2
		}
	}
}

pub fn make(
	style: Style,
	mats: &mut Assets<StandardMaterial>,
	images: &mut Assets<Image>
) -> Looks {
	let mut textured = |p: Pbr, rough: f32| {
		mats.add(StandardMaterial {
			base_color_texture: Some(images.add(p.albedo)),
			normal_map_texture: Some(images.add(p.normal)),
			metallic_roughness_texture: Some(images.add(p.mr)),
			perceptual_roughness: rough,
			..default()
		})
	};
	let (wall, floor, ceiling, pipe) = match style {
		Style::Yellow => (
			textured(
				super::photos::Photo::wallpaper()
					.map(|p| photo_wallpaper(7, p))
					.unwrap_or_else(|| wallpaper(7)),
				1.0
			),
			textured(
				super::photos::Photo::carpet()
					.map(|p| photo_carpet(11, p))
					.unwrap_or_else(|| carpet(11, Vec3::new(0.5, 0.42, 0.2))),
				1.0
			),
			textured(ceiling_tile(13, 0.8), 1.0),
			textured(rust(3, Vec3::new(0.6, 0.55, 0.3)), 0.8)
		),
		Style::Garage => (
			textured(slab(21, Vec3::new(0.62, 0.6, 0.56), true), 1.0),
			textured(slab(22, Vec3::new(0.4, 0.4, 0.4), false), 0.8),
			textured(slab(23, Vec3::new(0.5, 0.48, 0.45), false), 1.0),
			textured(rust(4, Vec3::new(0.7, 0.6, 0.1)), 0.8)
		),
		Style::Tunnels => (
			textured(rust(31, Vec3::new(0.22, 0.3, 0.27)), 0.9),
			textured(slab(32, Vec3::new(0.28, 0.28, 0.27), false), 0.5),
			textured(rust(33, Vec3::new(0.2, 0.25, 0.23)), 0.9),
			textured(rust(34, Vec3::new(0.45, 0.12, 0.1)), 0.7)
		),
		Style::Pools => (
			textured(tiles(41, Vec3::new(0.78, 0.9, 0.88)), 0.25),
			textured(tiles(42, Vec3::new(0.62, 0.82, 0.84)), 0.2),
			textured(tiles(43, Vec3::new(0.8, 0.85, 0.82)), 0.4),
			textured(rust(5, Vec3::new(0.3, 0.55, 0.6)), 0.5)
		),
		Style::Offices => (
			textured(plaster(51, Vec3::new(0.72, 0.7, 0.62)), 1.0),
			textured(carpet(52, Vec3::new(0.3, 0.34, 0.4)), 1.0),
			textured(ceiling_tile(53, 0.3), 1.0),
			textured(rust(6, Vec3::new(0.5, 0.5, 0.5)), 0.7)
		)
	};
	let m = mood(style);
	let water = mats.add(StandardMaterial {
		base_color: Color::srgba(0.3, 0.55, 0.6, 0.55),
		alpha_mode: AlphaMode::Blend,
		perceptual_roughness: 0.06,
		reflectance: 0.7,
		..default()
	});
	let mut flat = |c: Color, emissive: LinearRgba, rough: f32| {
		mats.add(StandardMaterial {
			base_color: c,
			emissive,
			perceptual_roughness: rough,
			..default()
		})
	};
	let trim = match style {
		Style::Yellow => Color::srgb(0.16, 0.12, 0.07),
		Style::Pools => Color::srgb(0.5, 0.62, 0.62),
		_ => Color::srgb(0.12, 0.12, 0.12)
	};
	let panel_base = Color::srgb(0.9, 0.9, 0.85);
	Looks {
		wall,
		floor,
		ceiling,
		pipe,
		water,
		trim: flat(trim, LinearRgba::BLACK, 0.9),
		lit: flat(panel_base, m.panel, 0.9),
		dead: flat(Color::srgb(0.45, 0.44, 0.38), LinearRgba::BLACK, 0.9),
		flicker: std::array::from_fn(|_| flat(panel_base, m.panel, 0.9)),
		exit: flat(Color::srgb(0.1, 0.9, 0.3), LinearRgba::rgb(0.5, 18.0, 4.0), 0.9),
		block: flat(Color::srgb(0.32, 0.36, 0.4), LinearRgba::BLACK, 1.0),
		desk: flat(Color::srgb(0.34, 0.27, 0.2), LinearRgba::BLACK, 0.6),
		screen: flat(Color::srgb(0.02, 0.025, 0.03), LinearRgba::BLACK, 0.1),
		glow: flat(Color::srgb(0.8, 0.95, 1.0), LinearRgba::rgb(6.0, 9.0, 12.0), 0.9),
		lamp: flat(Color::srgb(1.0, 0.8, 0.4), LinearRgba::rgb(10.0, 6.0, 1.5), 0.9)
	}
}

/// Cast concrete, tinted; `stripe` paints a worn yellow parking band along the foot.
fn slab(
	seed: u32,
	tint: Vec3,
	stripe: bool
) -> Pbr {
	bake(512, 3.0, move |u, v| {
		let mut p = concrete_px(u, v, seed);
		p.color *= tint / 0.5;
		let oil = smoothstep(0.62, 0.74, fbm2(u, v, 3, 5, seed + 9));
		p.color = p.color.lerp(Vec3::new(0.04, 0.04, 0.045), oil * 0.7);
		p.rough = (p.rough - 0.4 * oil).max(0.2);
		if stripe {
			let band = smoothstep(0.1, 0.07, (v - 0.78).abs()) * smoothstep(0.35, 0.7, fbm2(u, v, 8, 4, seed + 3));
			p.color = p.color.lerp(Vec3::new(0.75, 0.6, 0.1), band * 0.8);
		}
		p
	})
}

/// Glazed square tiles with grout lines.
fn tiles(
	seed: u32,
	tint: Vec3
) -> Pbr {
	bake(512, 2.0, move |u, v| {
		let n = 6.0;
		let (tu, tv) = ((u * n).fract(), (v * n).fract());
		let edge = tu.min(1.0 - tu).min(tv).min(1.0 - tv);
		let grout = smoothstep(0.05, 0.02, edge);
		let id = hash((u * n) as i32, (v * n) as i32, 1, seed);
		let grime = smoothstep(0.4, 0.8, fbm2(u, v, 4, 5, seed + 1));
		let mould = smoothstep(0.7, 0.85, fbm2(u, v, 6, 4, seed + 2)) * grout;
		let mut c = tint * (0.9 + 0.12 * id);
		c = c.lerp(Vec3::new(0.3, 0.38, 0.32), grime * 0.4);
		c = c.lerp(Vec3::new(0.34, 0.36, 0.34), grout);
		c = c.lerp(Vec3::new(0.1, 0.14, 0.08), mould * 0.7);
		Px {
			color:  c,
			height: 0.7 - 0.5 * grout,
			rough:  0.3 + 0.5 * grout + 0.2 * grime,
			metal:  0.0
		}
	})
}

/// Office wall: flat paint gone dingy, scuffed at the foot.
fn plaster(
	seed: u32,
	paint: Vec3
) -> Pbr {
	bake(512, 1.5, move |u, v| {
		let dirt = fbm2(u, v, 3, 5, seed);
		let scuff = smoothstep(0.7, 0.9, fbm2a(u, v, 16, 3, 4, seed + 1));
		let c = (paint * (0.88 + 0.2 * fbm2(u, v, 24, 3, seed + 2))).lerp(Vec3::new(0.4, 0.36, 0.28), dirt * 0.35);
		Px {
			color:  c.lerp(c * 0.5, scuff * 0.6),
			height: 0.6 + 0.05 * dirt,
			rough:  0.8,
			metal:  0.0
		}
	})
}

/// Yellowed striped wallpaper, water-stained, with damp streaks and a little mould.
fn wallpaper(seed: u32) -> Pbr {
	bake(512, 2.0, move |u, v| {
		let stripe = (u * 8.0).fract();
		let band = smoothstep(0.38, 0.45, stripe) * smoothstep(0.62, 0.55, stripe);
		let motif = smoothstep(0.82, 0.9, vnoise2(u * 16.0, v * 16.0, 16, 16, seed));
		let grain = fbm2(u, v, 64, 2, seed + 1);
		let stain = smoothstep(0.45, 0.8, fbm2(u, v, 3, 5, seed + 2));
		let drip =
			smoothstep(0.55, 0.9, fbm2a(u, v, 24, 2, 4, seed + 3)) * smoothstep(0.3, 0.7, fbm2(u, v, 2, 3, seed + 4));
		let mould = smoothstep(0.72, 0.82, fbm2(u, v, 6, 5, seed + 5)) * stain;
		let mut c = Vec3::new(0.78, 0.66, 0.31).lerp(Vec3::new(0.7, 0.58, 0.26), band);
		c = c.lerp(Vec3::new(0.62, 0.5, 0.2), motif * 0.5);
		c *= 0.9 + 0.2 * grain;
		c = c.lerp(Vec3::new(0.42, 0.3, 0.1), stain * 0.55);
		c = c.lerp(Vec3::new(0.3, 0.2, 0.07), drip * 0.55);
		c = c.lerp(Vec3::new(0.14, 0.14, 0.05), mould * 0.8);
		Px {
			color:  c,
			height: 0.6 + 0.08 * band + 0.05 * grain - 0.1 * drip,
			rough:  0.85 - 0.25 * stain,
			metal:  0.0
		}
	})
}

/// The photographed chevron wallpaper, exactly as it is (only its lighting evened out
/// so it tiles); the printed chevrons stand a touch proud of the ground.
fn photo_wallpaper(
	_seed: u32,
	photo: super::photos::Photo
) -> Pbr {
	bake(1024, 1.2, move |u, v| {
		let base = photo.at(u, v);
		let l = super::photos::luma(base) - photo.mean_l;
		Px {
			color:  base,
			height: 0.6 - 0.25 * l,
			rough:  0.85,
			metal:  0.0
		}
	})
}

/// The photographed loop-pile carpet, with damp patches; the loops give the relief.
fn photo_carpet(
	seed: u32,
	photo: super::photos::Photo
) -> Pbr {
	bake(1024, 3.0, move |u, v| {
		let base = photo.at(u, v);
		let l = super::photos::luma(base) - photo.mean_l;
		let damp = smoothstep(0.5, 0.8, fbm2(u, v, 3, 5, seed + 1));
		let c = base.lerp(base * 0.5, damp * 0.6);
		Px {
			color:  c,
			height: (0.55 + 1.2 * l - 0.12 * damp).clamp(0.0, 1.0),
			rough:  0.95 - 0.3 * damp,
			metal:  0.0
		}
	})
}

/// Short-pile office carpet gone damp and brown.
fn carpet(
	seed: u32,
	base: Vec3
) -> Pbr {
	bake(512, 3.0, move |u, v| {
		let pile = vnoise2(u * 128.0, v * 128.0, 128, 128, seed);
		let weave = 0.5 + 0.5 * ((u * 64.0 * std::f32::consts::TAU).sin() * (v * 64.0 * std::f32::consts::TAU).sin());
		let damp = smoothstep(0.45, 0.75, fbm2(u, v, 3, 5, seed + 1));
		let wear = smoothstep(0.5, 0.8, fbm2(u, v, 5, 4, seed + 2));
		let mut c = base * (0.78 + 0.3 * pile) * (0.9 + 0.1 * weave);
		c = c.lerp(base * 0.48, damp * 0.7);
		c = c.lerp(base * 1.2, wear * 0.25);
		Px {
			color:  c,
			height: 0.5 + 0.3 * pile + 0.1 * weave - 0.15 * damp,
			rough:  0.95 - 0.35 * damp,
			metal:  0.0
		}
	})
}

/// One flicker value 0..1 for a panel phase at time `t` (mostly steady, now and then a stutter).
pub fn flicker(
	t: f32,
	phase: usize
) -> f32 {
	let slot = (t * 6.0 + phase as f32 * 13.7).floor();
	let h = hash(slot as i32, phase as i32, 3, 91);
	if h > 0.8 {
		0.15 + 0.85 * ((t * 47.0 + phase as f32).sin() * 0.5 + 0.5).round()
	} else if h < 0.03 {
		0.0
	} else {
		1.0
	}
}

/// Drive the flickering panels' glow (the ones of the level you are in).
pub fn drive_panels(
	time: Res<Time>,
	player: Res<Player>,
	world: Res<Backrooms>,
	mut mats: ResMut<Assets<StandardMaterial>>
) {
	let Some(lv) = levels::level_at(player.pos).and_then(|l| world.level(l)) else {
		return;
	};
	let Some(looks) = &lv.looks else { return };
	let panel = mood(lv.maze.style).panel;
	for (i, h) in looks.flicker.iter().enumerate() {
		if let Some(mut m) = mats.get_mut(h) {
			let f = flicker(time.elapsed_secs(), i);
			m.emissive = LinearRgba::rgb(panel.red * f, panel.green * f, panel.blue * f);
		}
	}
}

/// What the world looked like before you went in.
pub struct Outside {
	clear:   ClearColor,
	ambient: GlobalAmbientLight,
	fog:     Option<DistanceFog>,
	suns:    Vec<(Entity, f32)>
}

/// The lighting of one place, as numbers that can be blended.
#[derive(Clone, Copy)]
pub struct Grade {
	clear:   LinearRgba,
	ambient: LinearRgba,
	lux:     f32,
	fog:     LinearRgba,
	density: f32,
	/// 1 outside (the moon is up), 0 in the backrooms.
	sun:     f32
}

impl Grade {
	fn lerp(
		self,
		o: Grade,
		k: f32
	) -> Grade {
		let c = |a: LinearRgba, b: LinearRgba| LinearRgba {
			red:   a.red + (b.red - a.red) * k,
			green: a.green + (b.green - a.green) * k,
			blue:  a.blue + (b.blue - a.blue) * k,
			alpha: 1.0
		};
		let f = |a: f32, b: f32| a + (b - a) * k;
		Grade {
			clear:   c(self.clear, o.clear),
			ambient: c(self.ambient, o.ambient),
			lux:     f(self.lux, o.lux),
			fog:     c(self.fog, o.fog),
			density: f(self.density, o.density),
			sun:     f(self.sun, o.sun)
		}
	}

	fn near(
		&self,
		o: &Grade
	) -> bool {
		let d =
			|a: LinearRgba, b: LinearRgba| (a.red - b.red).abs() + (a.green - b.green).abs() + (a.blue - b.blue).abs();
		d(self.clear, o.clear) + d(self.ambient, o.ambient) + d(self.fog, o.fog) < 0.004
			&& (self.lux - o.lux).abs() < 0.2
			&& (self.density - o.density).abs() < 0.0004
			&& (self.sun - o.sun).abs() < 0.01
	}
}

/// Seconds the grading takes to settle on a new place (about 2 s to be indistinguishable).
const GRADE_TAU: f32 = 0.55;

fn grade_of(m: &Mood) -> Grade {
	Grade {
		clear:   m.clear.into(),
		ambient: m.ambient.into(),
		lux:     m.ambient_lux * crate::render::darkness::AMBIENT_BACKROOMS_SCALE,
		fog:     m.fog.into(),
		density: m.fog_density,
		sun:     0.0
	}
}

fn grade_outside(o: &Outside) -> Grade {
	let (fog, density) = match &o.fog {
		Some(f) => (
			f.color.into(),
			match f.falloff {
				FogFalloff::Exponential { density } => density,
				_ => 0.0035
			}
		),
		None => (o.clear.0.into(), 0.0035)
	};
	Grade {
		clear: o.clear.0.into(),
		ambient: o.ambient.color.into(),
		lux: o.ambient.brightness,
		fog,
		density,
		sun: 1.0
	}
}

/// In the backrooms: no night, no moon, the level's own haze and ambience. Moving between
/// places (and out again) eases the grading over a couple of seconds instead of snapping,
/// and a transition thickens the fog on top (`Fx::fog`), so the old world recedes.
#[allow(clippy::too_many_arguments)]
pub fn atmosphere(
	time: Res<Time>,
	fx: Res<super::fx::Fx>,
	player: Res<Player>,
	mut clear: ResMut<ClearColor>,
	mut ambient: ResMut<GlobalAmbientLight>,
	mut cam: Query<Option<&mut DistanceFog>, With<WorldCamera>>,
	mut suns: Query<(Entity, &mut DirectionalLight)>,
	mut saved: Local<Option<Outside>>,
	mut cur: Local<Option<Grade>>
) {
	let here = levels::level_at(player.pos);
	let boost = fx.0.fog;
	if saved.is_none() {
		if here.is_none() && boost <= 0.001 {
			return;
		}
		let fog = cam.iter().next().flatten().map(|f| f.clone());
		*saved = Some(Outside {
			clear: ClearColor(clear.0),
			ambient: ambient.clone(),
			fog,
			suns: suns.iter().map(|(e, s)| (e, s.illuminance)).collect()
		});
	}
	let Some(out) = saved.as_ref() else { return };
	let outside = grade_outside(out);
	let target = match here {
		Some(l) => grade_of(&mood(levels::spec(l).style)),
		None => outside
	};
	let dt = time.delta_secs().min(0.1);
	let now = cur.get_or_insert(outside);
	*now = now.lerp(target, 1.0 - (-dt / GRADE_TAU).exp());
	let g = *now;
	let settled = here.is_none() && boost <= 0.001 && g.near(&outside);
	if settled {
		// Back to the original, exactly, and stop touching it.
		let o = saved.take().expect("checked");
		*cur = None;
		clear.0 = o.clear.0;
		*ambient = o.ambient;
		for (e, lux) in o.suns {
			if let Ok((_, mut s)) = suns.get_mut(e) {
				s.illuminance = lux;
			}
		}
		for mut f in cam.iter_mut().flatten() {
			if let Some(old) = &o.fog {
				*f = old.clone();
			}
		}
		return;
	}
	clear.0 = Color::LinearRgba(g.clear);
	*ambient = GlobalAmbientLight {
		color: Color::LinearRgba(g.ambient),
		brightness: g.lux,
		..out.ambient.clone()
	};
	for (e, lux) in &out.suns {
		if let Ok((_, mut s)) = suns.get_mut(*e) {
			s.illuminance = lux * g.sun;
		}
	}
	for mut f in cam.iter_mut().flatten() {
		*f = DistanceFog {
			color:                      Color::LinearRgba(g.fog),
			directional_light_color:    Color::NONE,
			directional_light_exponent: 30.0,
			falloff:                    FogFalloff::Exponential {
				density: g.density * (1.0 + boost * 7.0) + boost * 0.03
			}
		};
	}
}
