//! The weather: a storm, always. Black cloud (`sky.wesl`), pouring rain (`rain.wesl`) that stops
//! at roofs, and every so often lightning a long way off. `Storm` says how bright the lightning
//! is now; the sky, the moonlight, the haze, the rain, the title and the thunder
//! (`audio::weather`) all go by it.

use bevy::{asset::uuid_handle, asset::RenderAssetUsages, pbr::DistanceFog, pbr::FogFalloff, pbr::MaterialPipeline, pbr::MaterialPipelineKey, light::NotShadowCaster, light::NotShadowReceiver, prelude::*, mesh::Indices, mesh::MeshVertexBufferLayoutRef, mesh::PrimitiveTopology, render::render_resource::AsBindGroup, render::render_resource::Extent3d, render::render_resource::RenderPipelineDescriptor, shader::ShaderRef, render::render_resource::ShaderType, render::render_resource::SpecializedMeshPipelineError, render::render_resource::TextureDimension, render::render_resource::TextureFormat, camera::visibility::NoFrustumCulling};

use super::{darkness::MOON_LUX, sky::SkyMaterial};
use crate::{
	gameplay::backrooms,
	player::{Player, WorldCamera},
	textures::Rng,
	world::{Colliders, MapChoice}
};

const RAIN_SHADER: Handle<Shader> = uuid_handle!("2e8d4f60-51c7-4b7e-9a35-c1f07d62be14");
/// Streaks and splashes.
const STREAKS: usize = 14_000;
const SPLASHES: usize = 4_500;
const LIGHTS: usize = 8;
/// The height map: this many cells each way, centred on the origin, this big.
const CELLS: usize = 320;
const CELL: f32 = 0.5;
/// Which way it blows (m/s).
const WIND: Vec2 = Vec2::new(1.9, 0.9);

/// One strike comes in every stretch of this many seconds.
const EVERY: f32 = 24.0;

/// One flash of lightning.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
	pub n:       i32,
	/// When, in seconds.
	pub at:      f32,
	/// How long until you hear it.
	pub delay:   f32,
	/// Which way it is.
	pub towards: Vec2
}

/// The strike of the stretch `t` is in.
pub fn strike(t: f32) -> Strike {
	let n = (t / EVERY).floor();
	let pick = |k: f32| ((n * 12.9898 + k * 78.233).sin() * 43_758.547).fract().abs();
	let way = pick(3.0) * std::f32::consts::TAU;
	Strike {
		n: n as i32,
		at: n * EVERY + 3.0 + pick(1.0) * 11.0,
		delay: 2.2 + pick(2.0) * 4.0,
		towards: Vec2::new(way.cos(), way.sin())
	}
}

/// How bright it is, 0 to 1: a flicker, then the flash proper, all over in a fifth of a second.
pub fn flash(t: f32) -> f32 {
	let t = t - strike(t).at;
	let one = |at: f32, fade: f32| if t < at { 0.0 } else { (-(t - at) / fade).exp() };
	(one(0.0, 0.025) * 0.6 + one(0.08, 0.06)).min(1.0)
}

/// The lightning now.
#[derive(Resource, Default)]
pub struct Storm {
	pub t:     f32,
	pub flash: f32,
	/// The rain's own clock: it never stops, whatever the lightning does.
	pub rain:  f32
}

pub struct StormPlugin;

impl Plugin for StormPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&RAIN_SHADER, Shader::from_wesl(include_str!("rain.wesl"), "embedded://st_agnes/rain.wesl"));
		app.add_plugins(MaterialPlugin::<RainMaterial>::default())
			.init_resource::<Storm>()
			.add_systems(Startup, setup)
			.add_systems(Update, (tick, light, roofs, fall).chain().run_if(crate::world::haunted));
		if std::env::args().any(|a| a == "--storm-shot") {
			app.add_systems(Update, shot.before(tick));
		}
	}
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
struct RainParams {
	now:   Vec4,
	place: [Vec4; LIGHTS],
	color: [Vec4; LIGHTS],
	aim:   [Vec4; LIGHTS]
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct RainMaterial {
	#[uniform(0)]
	params:  RainParams,
	#[texture(1, sample_type = "float", filterable = false, visibility(vertex))]
	heights: Handle<Image>
}

impl Material for RainMaterial {
	fn vertex_shader() -> ShaderRef {
		ShaderRef::Handle(RAIN_SHADER)
	}
	fn fragment_shader() -> ShaderRef {
		ShaderRef::Handle(RAIN_SHADER)
	}
	fn alpha_mode(&self) -> AlphaMode {
		AlphaMode::Premultiplied
	}
	fn specialize(
		_pipeline: &MaterialPipeline,
		descriptor: &mut RenderPipelineDescriptor,
		layout: &MeshVertexBufferLayoutRef,
		_key: MaterialPipelineKey<Self>
	) -> Result<(), SpecializedMeshPipelineError> {
		descriptor.primitive.cull_mode = None;
		descriptor.vertex.buffers = vec![layout.0.get_layout(&[
			Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
			Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
			Mesh::ATTRIBUTE_UV_1.at_shader_location(2)
		])?];
		Ok(())
	}
}

#[derive(Component)]
struct Rain;

/// How high the top of what's there is, every half metre (0: open ground).
#[derive(Resource)]
pub struct Roofs {
	top:   Vec<f32>,
	image: Handle<Image>,
	/// How many colliders there were when it was made.
	from:  usize
}

impl Roofs {
	fn at(
		&self,
		p: Vec3
	) -> f32 {
		let c = |v: f32| (v / CELL + CELLS as f32 * 0.5).floor();
		let (x, z) = (c(p.x), c(p.z));
		if x < 0.0 || z < 0.0 || x >= CELLS as f32 || z >= CELLS as f32 {
			return 0.0;
		}
		self.top[z as usize * CELLS + x as usize]
	}
}

/// The tops of everything wide enough to keep the rain off.
fn tops(cols: &[crate::world::Aabb]) -> Vec<f32> {
	let mut top = vec![0.0f32; CELLS * CELLS];
	let cell = |v: f32| ((v / CELL + CELLS as f32 * 0.5).floor().max(0.0) as usize).min(CELLS);
	for c in cols {
		let size = c.max - c.min;
		// (Posts, trunks and the world's own edges aside.)
		if size.x < 0.6 || size.z < 0.6 || c.max.y <= 0.0 || c.max.y > 45.0 || c.min.x < -900.0 {
			continue;
		}
		for z in cell(c.min.z)..(cell(c.max.z - 0.01) + 1).min(CELLS) {
			for x in cell(c.min.x)..(cell(c.max.x - 0.01) + 1).min(CELLS) {
				let t = &mut top[z * CELLS + x];
				*t = t.max(c.max.y);
			}
		}
	}
	top
}

fn heights_image(top: &[f32]) -> Image {
	Image::new(
		Extent3d {
			width:                 CELLS as u32,
			height:                CELLS as u32,
			depth_or_array_layers: 1
		},
		TextureDimension::D2,
		top.iter().flat_map(|t| t.to_le_bytes()).collect(),
		TextureFormat::R32Float,
		RenderAssetUsages::RENDER_WORLD
	)
}

/// Every quad: what it is and where it starts, at random.
fn quads(scale: f32) -> Mesh {
	let mut rng = Rng::new(771);
	let (mut seed, mut corner, mut kind, mut idx) = (vec![], vec![], vec![], vec![]);
	let n = |c: usize| (c as f32 * scale) as usize;
	for i in 0..n(STREAKS) + n(SPLASHES) {
		let at = [rng.f(), rng.f(), rng.f()];
		let k = [if i < n(STREAKS) { 0.0f32 } else { 1.0 }, rng.f()];
		let b = seed.len() as u32;
		for c in [[-1.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]] {
			seed.push(at);
			corner.push(c);
			kind.push(k);
		}
		idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
	}
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, seed)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corner)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, kind)
		.with_inserted_indices(Indices::U32(idx))
}

fn setup(
	mut commands: Commands,
	mut shaders: ResMut<Assets<Shader>>,
	mut images: ResMut<Assets<Image>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut mats: ResMut<Assets<RainMaterial>>,
	quality: Option<Res<super::vfx::VfxQuality>>,
	map: Res<MapChoice>
) {
	let scale = quality.map_or(1.0, |q| q.0.scale());
	if !map.haunted() || scale <= 0.0 {
		return;
	}
	let top = vec![0.0; CELLS * CELLS];
	let image = images.add(heights_image(&top));
	commands.spawn((
		Rain,
		Mesh3d(meshes.add(quads(scale))),
		MeshMaterial3d(mats.add(RainMaterial {
			params:  RainParams::default(),
			heights: image.clone()
		})),
		Transform::default(),
		NoFrustumCulling,
		NotShadowCaster,
		NotShadowReceiver
	));
	commands.insert_resource(Roofs { top, image, from: 0 });
}

fn tick(
	time: Res<Time>,
	mut storm: ResMut<Storm>,
	mut skies: ResMut<Assets<SkyMaterial>>
) {
	storm.t += time.delta_secs();
	storm.rain += time.delta_secs();
	storm.flash = flash(storm.t);
	let s = strike(storm.t);
	for (_, m) in skies.iter_mut() {
		m.params.storm = Vec4::new(storm.flash, s.towards.x, s.towards.y, s.n as f32);
	}
}

/// The light that gets through the cloud, and the haze of the rain (thinner indoors).
pub fn light(
	time: Res<Time>,
	storm: Res<Storm>,
	title: Res<crate::title::Title>,
	player: Res<Player>,
	roofs: Option<Res<Roofs>>,
	mut suns: Query<&mut DirectionalLight>,
	mut cam: Query<&mut DistanceFog, With<WorldCamera>>,
	mut out: Local<f32>
) {
	// (The title sets its own, and the yellow rooms have no weather.)
	if title.on || backrooms::inside(player.pos) || crate::journey::away() {
		return;
	}
	for mut s in &mut suns {
		s.illuminance = MOON_LUX * 0.7 + 1_500.0 * storm.flash;
	}
	let open = roofs.is_none_or(|r| r.at(player.pos) < player.pos.y + 0.5);
	*out += ((open as u8 as f32) - *out) * (time.delta_secs() * 2.5).min(1.0);
	let l = storm.flash * *out;
	for mut f in &mut cam {
		f.color = Color::srgb(0.012 + 0.13 * l, 0.015 + 0.16 * l, 0.022 + 0.21 * l);
		f.falloff = FogFalloff::Exponential { density: 0.0035 + 0.0085 * *out };
	}
}

/// Find the roofs again whenever the level's been built anew.
fn roofs(
	cols: Res<Colliders>,
	roofs: Option<ResMut<Roofs>>,
	mut images: ResMut<Assets<Image>>,
	rain: Query<&MeshMaterial3d<RainMaterial>, With<Rain>>,
	mut mats: ResMut<Assets<RainMaterial>>
) {
	let Some(mut r) = roofs else { return };
	if cols.0.len() == r.from {
		return;
	}
	r.from = cols.0.len();
	r.top = tops(&cols.0);
	r.image = images.add(heights_image(&r.top));
	for h in &rain {
		if let Some(mut m) = mats.get_mut(&h.0) {
			m.heights = r.image.clone();
		}
	}
}

/// Let it rain: the time, the wind, and whatever lights it.
#[allow(clippy::too_many_arguments)]
fn fall(
	storm: Res<Storm>,
	player: Res<Player>,
	roofs: Option<Res<Roofs>>,
	cam: Query<&GlobalTransform, With<WorldCamera>>,
	points: Query<(&PointLight, &GlobalTransform, &InheritedVisibility)>,
	spots: Query<(&SpotLight, &GlobalTransform, &InheritedVisibility)>,
	mut rain: Query<(&MeshMaterial3d<RainMaterial>, &mut Visibility), With<Rain>>,
	mut mats: ResMut<Assets<RainMaterial>>
) {
	let (Ok((h, mut vis)), Some(roofs), Ok(cam)) = (rain.single_mut(), roofs, cam.single()) else {
		return;
	};
	let here = if backrooms::inside(player.pos) || crate::journey::away() { Visibility::Hidden } else { Visibility::Inherited };
	vis.set_if_neq(here);
	let Some(mut m) = mats.get_mut(&h.0) else { return };
	let eye = cam.translation();
	// (The brightest from here that are out in it: not the ones under a roof.)
	let mut found: Vec<(f32, Vec4, Vec4, Vec4)> = vec![];
	let mut add = |at: Vec3, range: f32, lumens: f32, color: Color, cone: f32, aim: Vec3| {
		let far = (at.distance(eye) - 6.0).max(1.0);
		if lumens < 1.0 || far > range + 10.0 || roofs.at(at) > at.y + 1.0 {
			return;
		}
		let c = color.to_linear().to_vec3() * lumens / (4.0 * std::f32::consts::PI);
		found.push((lumens / (far * far), at.extend(range), c.extend(cone), aim.extend(0.0)));
	};
	for (l, t, v) in &points {
		if v.get() {
			add(t.translation(), l.range, l.intensity, l.color, -1.0, Vec3::Y);
		}
	}
	for (l, t, v) in &spots {
		if v.get() {
			add(t.translation(), l.range, l.intensity, l.color, l.outer_angle.cos(), *t.forward());
		}
	}
	found.sort_by(|a, b| b.0.total_cmp(&a.0));
	let p = &mut m.params;
	// (Blown steadily: a wind that changed would shift every drop at once.)
	p.now = Vec4::new(storm.rain, WIND.x, WIND.y, storm.flash);
	for i in 0..LIGHTS {
		let (a, b, c) = found.get(i).map_or((Vec4::ZERO, Vec4::ZERO, Vec4::ZERO), |f| (f.1, f.2, f.3));
		p.place[i] = a;
		p.color[i] = b;
		p.aim[i] = c;
	}
}

/// `--storm-shot`: out in it, from the front and by the wall, lit and unlit, and from a
/// window; pictures `shots/storm0` to `storm5`.
fn shot(
	mut commands: Commands,
	time: Res<Time>,
	mut storm: ResMut<Storm>,
	mut player: ResMut<Player>,
	mut controls: ResMut<crate::Controls>,
	mut story: ResMut<crate::story::Story>,
	roofs: Option<Res<Roofs>>,
	mut exit: MessageWriter<AppExit>,
	mut st: Local<(usize, f32, u32)>
) {
	controls.locked = true;
	story.intro_done = true;
	story.intro_t = 10.0;
	let s = strike(50.0);
	let way = |d: Vec2| (-d.x).atan2(-d.y);
	// Where from, which way, how far up, and the lightning at its height.
	let views = [
		(Vec3::new(2.0, 0.0, -30.0), way(Vec2::new(0.0, 1.0)), 0.12, false),
		(Vec3::new(2.0, 0.0, -30.0), way(Vec2::new(0.0, 1.0)), 0.12, true),
		(Vec3::new(2.0, 0.0, -24.0), way(s.towards), 0.3, true),
		(Vec3::new(2.0, 0.0, -24.0), way(s.towards), 0.3, false),
		(Vec3::new(4.0, 0.0, -18.0), way(Vec2::new(-0.4, 1.0)), -0.35, false),
		(Vec3::new(-6.0, 0.0, -5.5), way(Vec2::new(0.1, -1.0)), 0.05, false)
	];
	st.1 += time.delta_secs();
	st.2 += 1;
	let Some((at, yaw, pitch, lit)) = views.get(st.0).copied() else {
		if st.1 > 1.0 {
			if let Some(r) = roofs {
				let held = (0..40).filter(|i| r.at(Vec3::new(-14.0 + *i as f32 * 0.65, 0.0, 0.0)) > 2.5).count();
				info!("storm-shot: {held} of 40 places down the corridor have a roof over them");
			}
			exit.write(AppExit::Success);
		}
		return;
	};
	player.pos = at;
	player.vel = Vec3::ZERO;
	player.yaw = yaw;
	player.pitch = pitch;
	// (At its own speed: the picture is taken as it strikes.)
	storm.t = if lit { s.at - 1.51 + st.1 } else { s.at - 8.0 + st.1 };
	let wait = if st.0 == 0 { 6.0 } else { 1.6 };
	if st.1 > wait {
		info!("storm-shot {}: {:.0} fps", st.0, st.2 as f32 / st.1);
		commands
			.spawn(bevy::render::view::screenshot::Screenshot::primary_window())
			.observe(bevy::render::view::screenshot::save_to_disk(format!("shots/storm{}.png", st.0)));
		*st = (st.0 + 1, 0.0, 0);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_lightning_comes_now_and_then_and_goes_out_again() {
		let lit = (0..24_000).filter(|i| flash(*i as f32 * 0.01) > 0.2).count();
		// (Ten stretches: ten flashes of about a fifth of a second.)
		assert!((100..300).contains(&lit), "{lit}");
		assert!((0..24_000).all(|i| (0.0..=1.0).contains(&flash(i as f32 * 0.01))));
		for n in 0..20 {
			let s = strike(n as f32 * EVERY + 1.0);
			// Heard before the next one's seen.
			assert!(s.n == n && s.at + s.delay < (n + 1) as f32 * EVERY && s.delay > 2.0);
		}
	}

	#[test]
	fn roofs_keep_it_off_and_posts_do_not() {
		let b = |a: [f32; 3], c: [f32; 3]| crate::world::Aabb::new(Vec3::from(a), Vec3::from(c));
		let top = tops(&[
			b([-4.0, 3.0, -4.0], [4.0, 3.2, 4.0]),
			b([10.0, 0.0, 10.0], [10.2, 6.0, 10.2])
		]);
		let r = Roofs { top, image: Handle::default(), from: 2 };
		assert_eq!(r.at(Vec3::new(0.0, 1.0, 0.0)), 3.2);
		assert_eq!(r.at(Vec3::new(3.9, 1.0, -3.9)), 3.2);
		assert_eq!(r.at(Vec3::new(5.0, 1.0, 0.0)), 0.0);
		assert_eq!(r.at(Vec3::new(10.1, 1.0, 10.1)), 0.0);
		assert_eq!(r.at(Vec3::new(900.0, 1.0, 0.0)), 0.0);
	}
}
