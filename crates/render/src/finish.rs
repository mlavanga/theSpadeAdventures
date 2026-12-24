//! The 3D image is drawn with fewer pixels than the window has, the interface always with all of them.
//!
//! The target keeps the size of the window, and the main pass fills only its upper left part. A new scale is one number, no texture
//! changes. What has to be known by whoever adds effects: smoothing edges works only on the pixels as they were drawn; what looks at the
//! whole target (bloom) has to come after this pass; below full size nothing may read the depth buffer after the main pass.

use bevy::asset::embedded_asset;
use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d};
use bevy::ecs::query::QueryItem;
use bevy::prelude::*;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::sync_component::SyncComponent;
use bevy::render::view::{ExtractedView, PostProcessBindGroupCache, PostProcessBindGroupCacheBuilder, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use ts_quality::graphics;

/// On the camera: the main pass draws this many pixels, or all of the target as long as this is 0.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct MainPassSize(pub UVec2);

/// See `finish.wesl`.
#[derive(Clone, Component, Copy, ShaderType)]
pub struct Finish {
    share: Vec2,
    texel: Vec2,
    last: Vec2,
    sharpness: f32,
    unused: f32,
}

impl SyncComponent<RenderApp> for MainPassSize {
    type Target = (Finish, MainPassResolutionOverride);
}

impl ExtractComponent<RenderApp> for MainPassSize {
    type QueryData = (&'static MainPassSize, &'static Camera);
    type QueryFilter = ();
    type Out = (Finish, MainPassResolutionOverride);

    fn extract_component((size, camera): QueryItem<Self::QueryData>) -> Option<Self::Out> {
        let target = camera.physical_target_size()?;
        // While the window changes its size, the target can lag behind by a frame.
        let size = if size.0.min_element() == 0 {
            target
        } else {
            size.0.min(target)
        };
        if size.min_element() == 0 {
            return None;
        }
        let texel = 1.0 / target.as_vec2();
        let share = size.as_vec2() * texel;
        let sharpness = graphics().sharpness;
        let finish = Finish {
            share,
            texel,
            last: (size.as_vec2() - 0.5) * texel,
            sharpness: sharpness.full + sharpness.stretched * (1.0 - share.min_element()),
            unused: 0.0,
        };
        Some((finish, MainPassResolutionOverride(size)))
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "finish.wesl");
    app.add_plugins((
        ExtractComponentPlugin::<MainPassSize>::default(),
        UniformComponentPlugin::<Finish>::default(),
    ));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_resource::<SpecializedRenderPipelines<FinishPipeline>>()
            .add_systems(RenderStartup, prepare_pipeline)
            .add_systems(Render, choose_pipelines.in_set(RenderSystems::Prepare))
            .add_systems(Render, prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core3d, draw.in_set(Core3dSystems::PostProcess));
    }
}

#[derive(Resource)]
struct FinishPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    vertex: VertexState,
    shader: Handle<Shader>,
}

impl SpecializedRenderPipeline for FinishPipeline {
    /// What the camera draws into. A camera with HDR has another format than one without it.
    type Key = TextureFormat;

    fn specialize(&self, format: TextureFormat) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("finish".into()),
            layout: vec![self.layout.clone()],
            vertex: self.vertex.clone(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

fn prepare_pipeline(
    mut commands: Commands,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
) {
    let entries = (
        texture_2d(TextureSampleType::Float { filterable: true }),
        sampler(SamplerBindingType::Filtering),
        uniform_buffer::<Finish>(true),
    );
    let entries = BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, entries);
    commands.insert_resource(FinishPipeline {
        layout: BindGroupLayoutDescriptor::new("finish", &entries),
        sampler: device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
        vertex: fullscreen.to_vertex_state(),
        shader: assets.load("embedded://ts_render/finish.wesl"),
    });
}

/// The pipeline for the format of this view.
#[derive(Component)]
struct Chosen(CachedRenderPipelineId);

fn choose_pipelines(
    mut commands: Commands,
    views: Query<(Entity, &ExtractedView), With<Finish>>,
    pipeline: Option<Res<FinishPipeline>>,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<FinishPipeline>>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    for (entity, view) in &views {
        let id = pipelines.specialize(&cache, &pipeline, view.target_format);
        commands.entity(entity).insert(Chosen(id));
    }
}

#[derive(Component)]
struct FinishBindGroups(PostProcessBindGroupCache);

fn prepare_bind_groups(
    mut commands: Commands,
    mut views: Query<(Entity, &ViewTarget, Option<&mut FinishBindGroups>), With<Finish>>,
    pipeline: Option<Res<FinishPipeline>>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<Finish>>,
    device: Res<RenderDevice>,
) {
    let (Some(pipeline), Some(uniform)) = (pipeline, uniforms.uniforms().binding()) else {
        return;
    };
    for (entity, target, groups) in &mut views {
        let builder = PostProcessBindGroupCacheBuilder::new(|texture: &TextureView| {
            let entries = BindGroupEntries::sequential((texture, &pipeline.sampler, uniform.clone()));
            let layout = cache.get_bind_group_layout(&pipeline.layout);
            (texture.id(), device.create_bind_group("finish", &layout, &entries))
        });
        match groups {
            Some(mut groups) if groups.0.should_update(target) => groups.0.update(target, builder),
            Some(_) => {}
            None => {
                let groups = FinishBindGroups(builder.generate_bind_groups(target));
                commands.entity(entity).insert(groups);
            }
        }
    }
}

fn draw(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<Finish>, &FinishBindGroups, &Chosen)>,
    cache: Res<PipelineCache>,
    mut context: RenderContext,
) {
    let (target, uniform, groups, chosen) = view.into_inner();
    let Some(pipeline) = cache.get_render_pipeline(chosen.0) else {
        return;
    };
    let write = target.post_process_write();
    let mut pass = context.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("finish"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: write.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, groups.0.get_current_bind_group(write.source), &[uniform.index()]);
    pass.draw(0..3, 0..1);
}
