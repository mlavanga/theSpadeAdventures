//! The 3D image is drawn with fewer pixels than the window has, the interface always with all of them.
//!
//! The target keeps the size of the window, and the main pass fills only its upper left part. A new scale is one number, no texture
//! changes. What has to be known by whoever adds effects: smoothing edges works only on the pixels as they were drawn; what looks at the
//! whole target has to ask only for the part that was drawn, as `pick` in `finish.wesl` does; below full size nothing may read the depth
//! buffer after the main pass.

use bevy::asset::embedded_asset;
use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d};
use bevy::diagnostic::FrameCount;
use bevy::ecs::query::QueryItem;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::sync_component::SyncComponent;
use bevy::render::texture::FallbackImageZero;
use bevy::render::view::{ExtractedView, PostProcessBindGroupCache, PostProcessBindGroupCacheBuilder, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use ts_quality::graphics;

use crate::glow::{self, Small};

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
    glow: f32,
    small: Vec2,
    glows_from: f32,
    step: f32,
    noise: f32,
    scenes: Vec4,
    shade: Vec4,
    sunny: Vec4,
}

impl Finish {
    /// The target has `target` pixels, and the main pass has drawn `size` of them.
    fn new(size: UVec2, target: UVec2) -> Self {
        let graphics = graphics();
        let (sharpness, grade, glow) = (graphics.sharpness, graphics.grade, graphics.glow);
        let texel = 1.0 / target.as_vec2();
        let share = size.as_vec2() * texel;
        Self {
            share,
            texel,
            last: (size.as_vec2() - 0.5) * texel,
            sharpness: sharpness.full + sharpness.stretched * (1.0 - share.min_element()),
            glow: glow.strength,
            small: 1.0 / glow::size_for(target).as_vec2(),
            glows_from: glow.from,
            step: 1.0,
            noise: 0.0,
            scenes: vec4(
                grade.dark.mean,
                grade.dark.middle,
                grade.bright.mean,
                grade.bright.middle,
            ),
            shade: Vec3::from(grade.shade).extend(grade.contrast),
            sunny: Vec3::from(grade.sunny).extend(grade.color),
        }
    }

    /// Width and height of the small images.
    pub fn small(&self) -> UVec2 {
        (1.0 / self.small).round().as_uvec2()
    }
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
        Some((Finish::new(size, target), MainPassResolutionOverride(size)))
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
            .add_systems(Render, follow.in_set(RenderSystems::Queue))
            .add_systems(Render, glow::prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(Render, prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core3d, draw.in_set(Core3dSystems::PostProcess));
    }
}

/// The contrast follows the brightness of the picture little by little, or everything would flicker when a trunk passes the camera.
fn follow(time: Res<Time>, frame: Res<FrameCount>, mut views: Query<(&mut Finish, &Small)>) {
    for (mut finish, small) in &mut views {
        // In new images there is nothing yet from which it could go on.
        if small.size == finish.small() {
            finish.step = graphics().grade.step(time.delta_secs()).max(0.01);
            finish.noise = (f64::from(frame.0) * 0.618_034).fract() as f32;
        }
    }
}

#[derive(Resource)]
struct FinishPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    vertex: VertexState,
    shader: Handle<Shader>,
}

/// The passes, by their names in `finish.wesl`. All of them see the same things.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    Pick,
    Blur,
    /// Into what the camera draws, because a camera with HDR has another format than one without it.
    Finish(TextureFormat),
}

impl SpecializedRenderPipeline for FinishPipeline {
    type Key = Step;

    fn specialize(&self, step: Step) -> RenderPipelineDescriptor {
        let (name, format) = match step {
            Step::Pick => ("pick", glow::FORMAT),
            Step::Blur => ("blur", glow::FORMAT),
            Step::Finish(format) => ("finish", format),
        };
        // The brightness goes only a part of the way to that of the new picture.
        let blend = matches!(step, Step::Blur).then_some(BlendState {
            color: BlendComponent::REPLACE,
            alpha: BlendComponent {
                src_factor: BlendFactor::Constant,
                dst_factor: BlendFactor::OneMinusConstant,
                operation: BlendOperation::Add,
            },
        });
        let is_last = matches!(step, Step::Finish(_));
        let defs = if is_last && glow::is_on() {
            vec!["GLOW".into()]
        } else {
            Vec::new()
        };
        RenderPipelineDescriptor {
            label: Some(name.into()),
            layout: vec![self.layout.clone()],
            vertex: if is_last {
                VertexState {
                    shader: self.shader.clone(),
                    shader_defs: defs.clone(),
                    entry_point: Some("cover".into()),
                    ..default()
                }
            } else {
                self.vertex.clone()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: defs,
                entry_point: Some(name.into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend,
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
        texture_2d(TextureSampleType::Float { filterable: true }),
    );
    let entries = BindGroupLayoutEntries::sequential(ShaderStages::VERTEX_FRAGMENT, entries);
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

/// The pipelines for this view.
#[derive(Component)]
struct Chosen {
    /// Picks what is bright, and blurs it.
    small: Option<[CachedRenderPipelineId; 2]>,
    finish: CachedRenderPipelineId,
}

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
        let mut choose = |step| pipelines.specialize(&cache, &pipeline, step);
        commands.entity(entity).insert(Chosen {
            small: glow::is_on().then(|| [Step::Pick, Step::Blur].map(&mut choose)),
            finish: choose(Step::Finish(view.target_format)),
        });
    }
}

#[derive(Component)]
struct FinishBindGroups {
    /// For the first and the last pass: the picture and the blurred glow.
    picture: PostProcessBindGroupCache,
    /// For the pass that blurs.
    blur: Option<BindGroup>,
    /// The glow that they were made for.
    glow: TextureViewId,
}

fn prepare_bind_groups(
    mut commands: Commands,
    views: Query<(Entity, &ViewTarget, Option<&Small>, Option<&FinishBindGroups>), With<Finish>>,
    pipeline: Option<Res<FinishPipeline>>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<Finish>>,
    device: Res<RenderDevice>,
    dark: Res<FallbackImageZero>,
) {
    let (Some(pipeline), Some(uniform)) = (pipeline, uniforms.uniforms().binding()) else {
        return;
    };
    let group = |picture: &TextureView, glow: &TextureView| {
        let entries = BindGroupEntries::sequential((picture, &pipeline.sampler, uniform.clone(), glow));
        let layout = cache.get_bind_group_layout(&pipeline.layout);
        device.create_bind_group("finish", &layout, &entries)
    };
    for (entity, target, small, groups) in &views {
        let glow = small.map_or(&dark.texture_view, |small| &small.blurred);
        if groups.is_some_and(|groups| groups.glow == glow.id() && !groups.picture.should_update(target)) {
            continue;
        }
        let builder =
            PostProcessBindGroupCacheBuilder::new(|picture: &TextureView| (picture.id(), group(picture, glow)));
        commands.entity(entity).insert(FinishBindGroups {
            picture: builder.generate_bind_groups(target),
            // It must not see what it draws into.
            blur: small.map(|small| group(&small.picked, &small.picked)),
            glow: glow.id(),
        });
    }
}

type Prepared = (
    &'static ViewTarget,
    &'static Finish,
    &'static DynamicUniformIndex<Finish>,
    &'static FinishBindGroups,
    &'static Chosen,
    Option<&'static Small>,
);

fn draw(view: ViewQuery<Prepared>, cache: Res<PipelineCache>, mut context: RenderContext) {
    let (target, numbers, uniform, groups, chosen, small) = view.into_inner();
    let ready = |pipeline| cache.get_render_pipeline(pipeline);
    let Some(finish) = ready(chosen.finish) else {
        return;
    };
    let both = chosen.small.map(|both| both.map(ready));
    // Without the small images the last pass would take the picture for a very dark one.
    if both.is_some_and(|both| both.iter().any(Option::is_none)) {
        return;
    }
    let diagnostics = context.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = |name: &'static str, pipeline: &RenderPipeline, group: &BindGroup, into: &TextureView, load| {
        let mut pass = context.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some(name),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: into,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load,
                    store: StoreOp::Store,
                },
            })],
            ..default()
        });
        let span = diagnostics.pass_span(&mut pass, name);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[uniform.index()]);
        pass.set_blend_constant(LinearRgba::gray(numbers.step).with_alpha(numbers.step).into());
        pass.draw(0..3, 0..1);
        span.end(&mut pass);
    };
    if let (Some(small), Some(blurring), Some([Some(pick), Some(blur)])) = (small, &groups.blur, both) {
        let picture = groups.picture.get_current_bind_group(target.main_texture_view());
        pass("pick", pick, picture, &small.picked, LoadOp::default());
        pass("blur", blur, blurring, &small.blurred, LoadOp::Load);
    }
    let write = target.post_process_write();
    let picture = groups.picture.get_current_bind_group(write.source);
    pass("finish", finish, picture, write.destination, LoadOp::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the fields between this beginning and the next closing brace.
    fn fields(text: &str, beginning: &str) -> Vec<String> {
        let start = text.find(beginning).unwrap() + beginning.len();
        let body = &text[start..start + text[start..].find("\n}").unwrap()];
        let lines = body.lines().map(str::trim).filter(|line| !line.starts_with("//"));
        lines
            .filter_map(|line| Some(line.split_once(": ")?.0.to_owned()))
            .collect()
    }

    /// The buffer has no names: a field in another place would be read as something else.
    #[test]
    fn the_shader_reads_the_numbers_in_the_order_in_which_they_are_written() {
        let written = fields(include_str!("finish.rs"), "pub struct Finish {");
        assert_eq!(written.len(), 12);
        assert_eq!(written, fields(include_str!("finish.wesl"), "struct Finish {"));
    }

    #[test]
    fn the_glow_is_as_wide_and_as_cheap_on_every_screen() {
        let pixels = |target: UVec2| glow::size_for(target).element_product();
        let usual = pixels(uvec2(1920, 1080));
        for target in [uvec2(1280, 720), uvec2(2560, 1440), uvec2(3840, 2160)] {
            assert_eq!(pixels(target), usual, "{target}");
        }
        // Less than a tenth of what the last pass draws on the smallest of them
        assert!(usual < 1280 * 720 / 10, "{usual}");
        // Windows that somebody pulls to a line
        for target in [uvec2(1, 1), uvec2(3000, 1), uvec2(1, 3000)] {
            let size = glow::size_for(target);
            assert!(size.min_element() > 0, "{target}");
            assert_eq!(Finish::new(target, target).small(), size);
        }
    }
}
