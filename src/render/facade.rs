//! The building's outside walls: a `StandardMaterial` extended with the
//! weathering shader in `facade.wesl` (faded render, bare-brick patches, rain
//! streaks, rising damp), worked out in world space so long walls don't repeat.
//!
//! The map builder only knows `StandardMaterial`s, so it builds the outer walls
//! with a placeholder material and registers it in `FacadeSwap`; `swap` then
//! moves every mesh using it onto the extended material.

use bevy::{asset::uuid_handle, pbr::ExtendedMaterial, pbr::MaterialExtension, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

use super::parallax::{self, ParallaxQuality};

const FACADE_SHADER: Handle<Shader> = uuid_handle!("3b7e1d52-8c44-4f0a-9e61-2a9d5c7f0b13");

/// How bright the sky makes a wall in shade, in nits.
const SKY_FILL: f32 = 18.0;

pub type FacadeMaterial = ExtendedMaterial<StandardMaterial, FacadeExt>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct FacadeExt {
	/// x: seed, y: how much render has come away, z: brick row height (m).
	#[uniform(100)]
	pub params:     Vec4,
	/// xyz: toward the sun, w: sky fill (nits).
	#[uniform(101)]
	pub sky:        Vec4,
	/// Parallax (see `parallax.wesl`): depth scale, layers, relief steps, fade distance.
	#[uniform(102)]
	pub par:        Vec4,
	#[texture(103)]
	#[sampler(104)]
	pub depth:      Option<Handle<Image>>,
	/// The material's own depth scale, before the quality setting.
	pub base_scale: f32
}

impl MaterialExtension for FacadeExt {
	fn fragment_shader() -> ShaderRef {
		ShaderRef::Handle(FACADE_SHADER)
	}
	fn deferred_fragment_shader() -> ShaderRef {
		ShaderRef::Handle(FACADE_SHADER)
	}
}

/// Meshes using `from` get moved onto the facade material.
#[derive(Resource)]
pub struct FacadeSwap {
	pub from: Handle<StandardMaterial>,
	pub to:   Option<Handle<FacadeMaterial>>
}

pub struct FacadePlugin;

impl Plugin for FacadePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
		let _ = shaders.insert(
			&FACADE_SHADER,
			Shader::from_wesl(include_str!("facade.wesl"), "embedded://st_agnes/facade.wesl")
		);
		app.add_plugins(MaterialPlugin::<FacadeMaterial>::default())
			.add_systems(Update, swap);
	}
}

fn swap(
	mut commands: Commands,
	swap: Option<ResMut<FacadeSwap>>,
	std_mats: Res<Assets<StandardMaterial>>,
	quality: Res<ParallaxQuality>,
	mut facade_mats: ResMut<Assets<FacadeMaterial>>,
	q: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<MeshMaterial3d<StandardMaterial>>>
) {
	let Some(mut swap) = swap else { return };
	if swap.to.is_none() {
		let Some(mut base) = std_mats.get(&swap.from).cloned() else {
			return;
		};
		let (depth, base_scale) = parallax::take_depth(&mut base);
		swap.to = Some(facade_mats.add(FacadeMaterial {
			base,
			extension: FacadeExt {
				// w: the camera exposure for ev100 9.7 (see abandoned.rs), applied to the
				// skylight glow in the shader, so it reads the same in both renderers.
				params: Vec4::new(0.0, 0.08, 0.077, 1.0 / (1.2 * 2f32.powf(9.7))),
				sky: crate::sky::sun_towards().extend(SKY_FILL),
				par: quality.uniform(base_scale),
				depth,
				base_scale
			}
		}));
	}
	let to = swap.to.clone().unwrap();
	for (e, m) in &q {
		if m.0 == swap.from {
			commands
				.entity(e)
				.remove::<MeshMaterial3d<StandardMaterial>>()
				.insert(MeshMaterial3d(to.clone()));
		}
	}
}
