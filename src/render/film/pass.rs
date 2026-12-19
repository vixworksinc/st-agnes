//! The render side of the film pass: one fullscreen pass on the camera, right after
//! tonemapping, reading the picture and writing it back with the lens, the film, the eye
//! and the tape on it.

use bevy::{
	asset::uuid_handle,
	core_pipeline::{schedule::{Core3d, Core3dSystems}, tonemapping::tonemapping, FullscreenShader},
	prelude::*,
	render::{
		extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponentPlugin, UniformComponentPlugin},
		render_resource::{
			binding_types::{sampler, texture_2d, uniform_buffer},
			*
		},
		renderer::{RenderContext, RenderDevice, ViewQuery},
		view::ViewTarget,
		RenderApp, RenderStartup
	}
};

use super::params::FilmUniform;

pub const SHADER: Handle<Shader> = uuid_handle!("7c1f0e52-3a4b-4d86-9e21-5b8a6d3c9f10");

pub struct FilmPassPlugin;

impl Plugin for FilmPassPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		bevy::asset::load_internal_asset!(app, SHADER, "film.wgsl", Shader::from_wgsl);
		app.add_plugins((
			ExtractComponentPlugin::<FilmUniform>::default(),
			UniformComponentPlugin::<FilmUniform>::default()
		));
		let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
			return;
		};
		render_app
			.add_systems(RenderStartup, init_pipeline)
			.add_systems(Core3d, film.after(tonemapping).in_set(Core3dSystems::PostProcess));
	}
}

fn film(
	view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<FilmUniform>)>,
	pipeline: Option<Res<FilmPipeline>>,
	cache: Res<PipelineCache>,
	uniforms: Res<ComponentUniforms<FilmUniform>>,
	mut ctx: RenderContext
) {
	let (view_target, index) = view.into_inner();
	let Some(pipeline) = pipeline else { return };
	let Some(render_pipeline) = cache.get_render_pipeline(pipeline.pipeline_id) else {
		return;
	};
	let Some(binding) = uniforms.uniforms().binding() else {
		return;
	};
	let post = view_target.post_process_write();
	let bind_group = ctx.render_device().create_bind_group(
		"film_bind_group",
		&cache.get_bind_group_layout(&pipeline.layout),
		&BindGroupEntries::sequential((post.source, &pipeline.sampler, binding.clone()))
	);
	let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
		label:                    Some("film_pass"),
		color_attachments:        &[Some(RenderPassColorAttachment {
			view:           post.destination,
			depth_slice:    None,
			resolve_target: None,
			ops:            Operations::default()
		})],
		depth_stencil_attachment: None,
		timestamp_writes:         None,
		occlusion_query_set:      None,
		multiview_mask:           None
	});
	pass.set_render_pipeline(render_pipeline);
	pass.set_bind_group(0, &bind_group, &[index.index()]);
	pass.draw(0..3, 0..1);
}

#[derive(Resource)]
struct FilmPipeline {
	layout:      BindGroupLayoutDescriptor,
	sampler:     Sampler,
	pipeline_id: CachedRenderPipelineId
}

fn init_pipeline(
	mut commands: Commands,
	device: Res<RenderDevice>,
	fullscreen: Res<FullscreenShader>,
	cache: Res<PipelineCache>
) {
	let layout = BindGroupLayoutDescriptor::new(
		"film_bind_group_layout",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::FRAGMENT,
			(
				texture_2d(TextureSampleType::Float { filterable: true }),
				sampler(SamplerBindingType::Filtering),
				uniform_buffer::<FilmUniform>(true)
			)
		)
	);
	// Clamped edges: the picture's own border is never sampled past.
	let sampler = device.create_sampler(&SamplerDescriptor {
		address_mode_u: AddressMode::ClampToEdge,
		address_mode_v: AddressMode::ClampToEdge,
		mag_filter: FilterMode::Linear,
		min_filter: FilterMode::Linear,
		..default()
	});
	let pipeline_id = cache.queue_render_pipeline(RenderPipelineDescriptor {
		label: Some("film_pipeline".into()),
		layout: vec![layout.clone()],
		vertex: fullscreen.to_vertex_state(),
		fragment: Some(FragmentState {
			shader: SHADER,
			entry_point: Some("fragment".into()),
			// The cameras are HDR.
			targets: vec![Some(ColorTargetState {
				format:     TextureFormat::Rgba16Float,
				blend:      None,
				write_mask: ColorWrites::ALL
			})],
			..default()
		}),
		..default()
	});
	commands.insert_resource(FilmPipeline { layout, sampler, pipeline_id });
}
