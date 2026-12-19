//! Breaks up the repeat of the scanned textures on the inside walls and floors
//! (`antitile.wesl`): two randomly shifted reads cross-faded in world-space
//! blobs, plus large-scale light/dark patches and grime low on the walls.
//!
//! Like the facade, the map builds with plain `StandardMaterial`s and registers
//! which ones to upgrade in `WallSwap`; `swap` moves every mesh using one of
//! them onto its extended twin.

use bevy::{asset::uuid_handle, pbr::ExtendedMaterial, pbr::MaterialExtension, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

use super::parallax::{self, ParallaxQuality};

const SHADER: Handle<Shader> = uuid_handle!("6c1f0e7a-2d4b-4a9e-8f3c-5b7d9e1a2c40");

pub type WallMaterial = ExtendedMaterial<StandardMaterial, AntiTile>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct AntiTile {
	/// x: seed, y: blob scale (1/m), z: storey height (m), w: grime strength.
	#[uniform(100)]
	pub params:     Vec4,
	/// Bare brick, shown where the plaster has come off (colour, then normal map).
	#[texture(101)]
	#[sampler(102)]
	pub brick:      Handle<Image>,
	#[texture(103)]
	pub brick_n:    Handle<Image>,
	/// Parallax (see `parallax.wesl`): depth scale, layers, relief steps, fade distance.
	#[uniform(104)]
	pub par:        Vec4,
	#[texture(105)]
	#[sampler(106)]
	pub depth:      Option<Handle<Image>>,
	/// The material's own depth scale, before the quality setting.
	pub base_scale: f32
}

impl MaterialExtension for AntiTile {
	fn fragment_shader() -> ShaderRef {
		ShaderRef::Handle(SHADER)
	}
	fn deferred_fragment_shader() -> ShaderRef {
		ShaderRef::Handle(SHADER)
	}
}

/// Materials to upgrade: (plain, grime strength), and their upgraded twins once made.
#[derive(Resource, Default, Clone)]
pub struct WallSwap {
	pub from:  Vec<(Handle<StandardMaterial>, f32)>,
	to:        Vec<Handle<WallMaterial>>,
	/// The brick under the plaster: colour and normal map.
	pub brick: (Handle<Image>, Handle<Image>)
}

/// The last upgrade list made, so a rebuild that keeps its materials (the editor's) can put it back:
/// a restart removes the resource.
static LAST: std::sync::Mutex<Option<WallSwap>> = std::sync::Mutex::new(None);

/// Remember `w` as the upgrade list of the materials just made.
pub fn remember(w: &WallSwap) {
	*LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(w.clone());
}

/// The upgrade list last remembered.
pub fn remembered() -> Option<WallSwap> {
	LAST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

impl WallSwap {
	pub fn new(from: Vec<(Handle<StandardMaterial>, f32)>) -> Self {
		Self {
			from,
			to: Vec::new(),
			brick: Default::default()
		}
	}
}

pub struct AntiTilePlugin;

impl Plugin for AntiTilePlugin {
	fn build(
		&self,
		app: &mut App
	) {
		let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
		let _ = shaders.insert(
			&SHADER,
			Shader::from_wesl(include_str!("antitile.wesl"), "embedded://st_agnes/antitile.wesl")
		);
		app.add_plugins(MaterialPlugin::<WallMaterial>::default())
			.add_systems(Update, swap);
	}
}

fn swap(
	mut commands: Commands,
	swap: Option<ResMut<WallSwap>>,
	std_mats: Res<Assets<StandardMaterial>>,
	quality: Res<ParallaxQuality>,
	mut wall_mats: ResMut<Assets<WallMaterial>>,
	q: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<MeshMaterial3d<StandardMaterial>>>
) {
	let Some(mut swap) = swap else { return };
	if swap.to.len() != swap.from.len() {
		let mut to = Vec::new();
		for (i, (h, grime)) in swap.from.iter().enumerate() {
			let Some(mut base) = std_mats.get(h).cloned() else {
				return;
			};
			let (depth, base_scale) = parallax::take_depth(&mut base);
			to.push(wall_mats.add(WallMaterial {
				base,
				extension: AntiTile {
					params: Vec4::new(i as f32 * 13.7, 0.42, crate::maps::extension::LEVEL, *grime),
					brick: swap.brick.0.clone(),
					brick_n: swap.brick.1.clone(),
					par: quality.uniform(base_scale),
					depth,
					base_scale
				}
			}));
		}
		swap.to = to;
	}
	for (e, m) in &q {
		if let Some(i) = swap.from.iter().position(|(h, _)| *h == m.0) {
			commands
				.entity(e)
				.remove::<MeshMaterial3d<StandardMaterial>>()
				.insert(MeshMaterial3d(swap.to[i].clone()));
		}
	}
}
