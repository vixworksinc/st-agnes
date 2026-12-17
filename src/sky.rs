//! The outdoor sky: a dome that follows the camera, drawn by `sky.wgsl`
//! (gradient, sun disk, raymarched volumetric clouds that drift with the wind).

use bevy::asset::{weak_handle, RenderAssetUsages};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::MeshVertexBufferLayoutRef;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderRef, ShaderType, SpecializedMeshPipelineError, TextureDimension,
    TextureFormat,
};
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};

use crate::player::WorldCamera;
use crate::textures::{hash, vnoise3};
use crate::world::MapChoice;

const SKY_SHADER: Handle<Shader> = weak_handle!("6f1c2b3a-9d7e-4c1f-8a2b-5e6d7c8b9a01");
const NOISE: usize = 64;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, follow.before(TransformSystem::TransformPropagate))
            .add_systems(Update, tick);
    }
}

#[allow(dead_code)]
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct SkyParams {
    pub sun: Vec4,
    pub wind: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct SkyMaterial {
    #[uniform(0)]
    pub params: SkyParams,
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    pub noise: Handle<Image>,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(SKY_SHADER)
    }
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // We're inside the sphere.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
struct SkyDome;

/// Direction toward the moon on the abandoned map (opposite of the light's travel):
/// high behind you at the start, so the front of the building is moonlit and the
/// stars and the Milky Way are over it.
pub fn sun_towards() -> Vec3 {
    Vec3::new(-0.5, 0.62, -0.6).normalize()
}

fn setup(
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<SkyMaterial>>,
    map: Res<MapChoice>,
) {
    if *map != MapChoice::Abandoned {
        return;
    }
    let _ = shaders.insert(&SKY_SHADER, Shader::from_wgsl(include_str!("sky.wgsl"), "sky.wgsl"));
    let started = std::time::Instant::now();
    let noise = images.add(cloud_noise());
    info!("cloud noise in {:.2}s", started.elapsed().as_secs_f32());
    let mat = mats.add(SkyMaterial {
        params: SkyParams { sun: sun_towards().extend(0.0), wind: Vec4::new(9.0, 0.42, 4.0, 0.0) },
        noise,
    });
    commands.spawn((
        SkyDome,
        Mesh3d(meshes.add(Sphere::new(3500.0).mesh().uv(48, 24))),
        MeshMaterial3d(mat),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

fn follow(cam: Query<&Transform, (With<WorldCamera>, Without<SkyDome>)>, mut dome: Query<&mut Transform, With<SkyDome>>) {
    if let (Ok(c), Ok(mut d)) = (cam.single(), dome.single_mut()) {
        d.translation = c.translation;
    }
}

fn tick(time: Res<Time>, dome: Query<&MeshMaterial3d<SkyMaterial>>, mut mats: ResMut<Assets<SkyMaterial>>) {
    for h in &dome {
        if let Some(m) = mats.get_mut(&h.0) {
            m.params.sun.w = time.elapsed_secs();
        }
    }
}

/// Tileable 3D cloud noise. R: Perlin-Worley (billowy base shapes), G: fine Worley for eroding edges.
fn cloud_noise() -> Image {
    let n = NOISE;
    let worley = |x: f32, y: f32, z: f32, cells: i32, seed: u32| -> f32 {
        let (xi, yi, zi) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
        let mut best = 9.0f32;
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (cx, cy, cz) = (xi + dx, yi + dy, zi + dz);
                    let w = |a: i32| a.rem_euclid(cells);
                    let jx = hash(w(cx), w(cy), w(cz), seed);
                    let jy = hash(w(cx), w(cy), w(cz), seed + 1);
                    let jz = hash(w(cx), w(cy), w(cz), seed + 2);
                    let d = Vec3::new(cx as f32 + jx - x, cy as f32 + jy - y, cz as f32 + jz - z).length_squared();
                    best = best.min(d);
                }
            }
        }
        best.sqrt().min(1.0)
    };
    let slices: Vec<Vec<u8>> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..n)
            .map(|z| {
                s.spawn(move || {
                    let mut out = Vec::with_capacity(n * n * 4);
                    for y in 0..n {
                        for x in 0..n {
                            let (u, v, w) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32, (z as f32 + 0.5) / n as f32);
                            let mut perlin = 0.0;
                            let mut amp = 0.5;
                            for o in 0..4 {
                                let f = 4 << o;
                                perlin += vnoise3(u * f as f32, v * f as f32, w * f as f32, f, 11 + o as u32) * amp;
                                amp *= 0.5;
                            }
                            let wf = |cells: i32, seed: u32| 1.0 - worley(u * cells as f32, v * cells as f32, w * cells as f32, cells, seed);
                            let w_low = wf(4, 21) * 0.625 + wf(8, 22) * 0.25 + wf(16, 23) * 0.125;
                            let base = (perlin / 0.94 - (1.0 - w_low) * 0.65).clamp(0.0, 1.0) * 1.35;
                            let w_hi = wf(12, 31) * 0.625 + wf(24, 32) * 0.25 + wf(32, 33) * 0.125;
                            out.extend_from_slice(&[(base.clamp(0.0, 1.0) * 255.0) as u8, (w_hi * 255.0) as u8, 0, 255]);
                        }
                    }
                    out
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let data: Vec<u8> = slices.into_iter().flatten().collect();
    let mut img = Image::new(
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: n as u32 },
        TextureDimension::D3,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    img
}
