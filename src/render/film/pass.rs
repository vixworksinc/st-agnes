//! The render-graph side of the film pass: one fullscreen pass on the world
//! camera, right after tonemapping, reading the picture and writing it back
//! with the lens, the film, the eye and the tape on it.

use bevy::{asset::uuid_handle, core_pipeline::core_3d::graph::Core3d, core_pipeline::core_3d::graph::Node3d, core_pipeline::FullscreenShader, ecs::query::QueryItem, prelude::*, render::extract_component::ComponentUniforms, render::extract_component::DynamicUniformIndex, render::extract_component::ExtractComponentPlugin, render::extract_component::UniformComponentPlugin, render::render_graph::NodeRunError, render::render_graph::RenderGraphExt, render::render_graph::RenderGraphContext, render::render_graph::RenderLabel, render::render_graph::ViewNode, render::render_graph::ViewNodeRunner, render::render_resource::binding_types::sampler, render::render_resource::binding_types::texture_2d, render::render_resource::binding_types::uniform_buffer, render::render_resource::*, render::renderer::RenderContext, render::renderer::RenderDevice, render::view::ViewTarget, render::RenderApp};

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
			.add_render_graph_node::<ViewNodeRunner<FilmNode>>(Core3d, FilmLabel)
			.add_render_graph_edges(
				Core3d,
				(Node3d::Tonemapping, FilmLabel, Node3d::EndMainPassPostProcessing)
			);
	}

	fn finish(
		&self,
		app: &mut App
	) {
		let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
			return;
		};
		render_app.init_resource::<FilmPipeline>();
	}
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct FilmLabel;

#[derive(Default)]
struct FilmNode;

impl ViewNode for FilmNode {
	type ViewQuery = (&'static ViewTarget, &'static DynamicUniformIndex<FilmUniform>);

	fn run(
		&self,
		_graph: &mut RenderGraphContext,
		render_context: &mut RenderContext,
		(view_target, index): QueryItem<Self::ViewQuery>,
		world: &World
	) -> Result<(), NodeRunError> {
		let pipeline = world.resource::<FilmPipeline>();
		let cache = world.resource::<PipelineCache>();
		let Some(render_pipeline) = cache.get_render_pipeline(pipeline.pipeline_id) else {
			return Ok(());
		};
		let uniforms = world.resource::<ComponentUniforms<FilmUniform>>();
		let Some(binding) = uniforms.uniforms().binding() else {
			return Ok(());
		};
		let post = view_target.post_process_write();
		let bind_group = render_context.render_device().create_bind_group(
			"film_bind_group",
			&pipeline.layout,
			&BindGroupEntries::sequential((post.source, &pipeline.sampler, binding.clone()))
		);
		let mut pass = render_context.begin_tracked_render_pass(RenderPassDescriptor {
			label:                    Some("film_pass"),
			color_attachments:        &[Some(RenderPassColorAttachment {
				view:           post.destination,
				depth_slice:    None,
				resolve_target: None,
				ops:            Operations::default()
			})],
			depth_stencil_attachment: None,
			timestamp_writes:         None,
			occlusion_query_set:      None
		});
		pass.set_render_pipeline(render_pipeline);
		pass.set_bind_group(0, &bind_group, &[index.index()]);
		pass.draw(0..3, 0..1);
		Ok(())
	}
}

#[derive(Resource)]
struct FilmPipeline {
	layout:      BindGroupLayout,
	sampler:     Sampler,
	pipeline_id: CachedRenderPipelineId
}

impl FromWorld for FilmPipeline {
	fn from_world(world: &mut World) -> Self {
		let vertex = world.resource::<FullscreenShader>().to_vertex_state();
		let device = world.resource::<RenderDevice>();
		let layout = device.create_bind_group_layout(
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
		let pipeline_id = world
			.resource_mut::<PipelineCache>()
			.queue_render_pipeline(RenderPipelineDescriptor {
				label:                            Some("film_pipeline".into()),
				layout:                           vec![layout.clone()],
				vertex,
				fragment:                         Some(FragmentState {
					shader:      SHADER,
					shader_defs: vec![],
					entry_point: Some("fragment".into()),
					// The world camera is HDR.
					targets:     vec![Some(ColorTargetState {
						format:     ViewTarget::TEXTURE_FORMAT_HDR,
						blend:      None,
						write_mask: ColorWrites::ALL
					})]
				}),
				primitive:                        PrimitiveState::default(),
				depth_stencil:                    None,
				multisample:                      MultisampleState::default(),
				push_constant_ranges:             vec![],
				zero_initialize_workgroup_memory: false
			});
		Self {
			layout,
			sampler,
			pipeline_id
		}
	}
}
