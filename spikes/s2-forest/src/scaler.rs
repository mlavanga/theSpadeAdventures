//! Two ways to draw the 3D image with fewer pixels than the window while the interface keeps all of them.
//!
//! `override`: the target keeps the size of the window, the main pass fills only its top left part
//! ([`MainPassResolutionOverride`]) and our own pass stretches that part before the interface. A new scale is one number
//! per frame, no texture changes.
//!
//! `image`: the 3D camera draws into an image of the smaller size, post-processing included. A second camera shows the
//! image as the lowest interface node. A new scale means a new image, new targets and a new depth buffer.

use crate::{
    config::{Config, Scaler, internal_size},
    forest::Eye,
};
use bevy::{
    anti_alias::fxaa::fxaa,
    asset::embedded_asset,
    camera::{MainPassResolutionOverride, RenderTarget},
    core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d},
    ecs::query::QueryItem,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        diagnostic::RecordDiagnostics,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
        },
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        sync_component::SyncComponent,
        view::{PostProcessBindGroupCache, PostProcessBindGroupCacheBuilder, ViewTarget},
    },
    window::PrimaryWindow,
};

/// Main texture format of a camera with `Hdr`; without it the engine uses `Rgba8UnormSrgb`.
const HDR: TextureFormat = TextureFormat::Rgba16Float;

/// Pixels that the 3D image is drawn with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Resource)]
pub struct InternalSize(pub UVec2);

/// The image of the `image` scaler, for the camera that shows it.
#[derive(Resource)]
struct SmallImage(Handle<Image>);

pub struct ScalerPlugin;

impl Plugin for ScalerPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "upscale.wesl");
        let has_bloom = app.world().resource::<Config>().bloom;
        app.init_resource::<InternalSize>()
            .add_plugins((
                ExtractComponentPlugin::<MainPassSize>::default(),
                UniformComponentPlugin::<Upscale>::default(),
            ))
            .add_systems(First, follow_window);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(Render, prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups));
        // FXAA finds the jagged edges only in the pixels as they were drawn, so it goes first. Bloom needs the whole target
        // filled, so it goes after the stretch, and FXAA behind it does next to nothing.
        if has_bloom {
            render_app.add_systems(Core3d, upscale.in_set(Core3dSystems::EarlyPostProcess));
        } else {
            render_app.add_systems(Core3d, upscale.after(fxaa).in_set(Core3dSystems::PostProcess));
        }
    }
}

/// Gives the 3D camera its target and spawns what else the scaler needs.
pub fn spawn(commands: &mut Commands, eye: Entity, scaler: Scaler, images: &mut Assets<Image>) {
    match scaler {
        Scaler::Override => {
            commands
                .entity(eye)
                .insert((MainPassSize::default(), IsDefaultUiCamera));
        }
        Scaler::Image => {
            let mut image = Image::new_target_texture(2, 2, TextureFormat::Rgba8UnormSrgb, None);
            // A new size starts empty: no pixels to upload, none to copy from the old texture.
            image.data = None;
            image.copy_on_resize = false;
            let image = images.add(image);
            commands.entity(eye).insert(RenderTarget::Image(image.clone().into()));
            commands.spawn((Camera2d, Camera { order: 1, ..default() }, Msaa::Off, IsDefaultUiCamera));
            let node = Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            };
            commands.spawn((ImageNode::new(image.clone()), node, GlobalZIndex(-1)));
            commands.insert_resource(SmallImage(image));
        }
    }
}

/// Applies the window size and the wanted scale.
fn follow_window(
    config: Res<Config>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut internal: ResMut<InternalSize>,
    small_image: Option<Res<SmallImage>>,
    mut images: ResMut<Assets<Image>>,
    mut main_pass: Query<&mut MainPassSize, With<Eye>>,
) {
    let size = internal_size(window.physical_size(), config.scale);
    if size.min_element() == 0 || !internal.set_if_neq(InternalSize(size)) {
        return;
    }
    for mut main_pass in &mut main_pass {
        main_pass.0 = size;
    }
    if let Some(mut image) = small_image.and_then(|small| images.get_mut(&small.0)) {
        image.resize(Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        });
    }
}

/// On the 3D camera: the main pass draws into this many pixels. Nothing happens if that is the whole target.
#[derive(Component, Default)]
struct MainPassSize(UVec2);

#[derive(Clone, Component, Copy, ShaderType)]
struct Upscale {
    share: Vec2,
    last: Vec2,
}

impl SyncComponent<RenderApp> for MainPassSize {
    type Target = (Upscale, MainPassResolutionOverride);
}

impl ExtractComponent<RenderApp> for MainPassSize {
    type QueryData = (&'static MainPassSize, &'static Camera);
    type QueryFilter = ();
    type Out = (Upscale, MainPassResolutionOverride);

    fn extract_component((size, camera): QueryItem<Self::QueryData>) -> Option<Self::Out> {
        let target = camera.physical_target_size()?;
        // While the window changes its size, the target can lag behind by a frame.
        let size = size.0.min(target);
        if size == target || size.min_element() == 0 {
            return None;
        }
        let target = target.as_vec2();
        let upscale = Upscale {
            share: size.as_vec2() / target,
            last: (size.as_vec2() - 1.5) / target,
        };
        Some((upscale, MainPassResolutionOverride(size)))
    }
}

#[derive(Resource)]
struct UpscalePipelines {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    plain: CachedRenderPipelineId,
    hdr: CachedRenderPipelineId,
}

fn init_pipelines(
    mut commands: Commands,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
) {
    let entries = (
        texture_2d(TextureSampleType::Float { filterable: true }),
        sampler(SamplerBindingType::Filtering),
        uniform_buffer::<Upscale>(true),
    );
    let entries = BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, entries);
    let layout = BindGroupLayoutDescriptor::new("upscale", &entries);
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    let shader: Handle<Shader> = assets.load("embedded://spike_s2_forest/upscale.wesl");
    let pipeline = |format: TextureFormat| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("upscale".into()),
            layout: vec![layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        })
    };
    let (plain, hdr) = (pipeline(TextureFormat::Rgba8UnormSrgb), pipeline(HDR));
    commands.insert_resource(UpscalePipelines {
        layout,
        sampler,
        plain,
        hdr,
    });
}

#[derive(Component)]
struct UpscaleBindGroups(PostProcessBindGroupCache);

fn prepare_bind_groups(
    mut commands: Commands,
    mut views: Query<(Entity, &ViewTarget, Option<&mut UpscaleBindGroups>), With<Upscale>>,
    pipelines: Option<Res<UpscalePipelines>>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<Upscale>>,
    device: Res<RenderDevice>,
) {
    let (Some(pipelines), Some(uniform)) = (pipelines, uniforms.uniforms().binding()) else {
        return;
    };
    for (entity, target, groups) in &mut views {
        let builder = PostProcessBindGroupCacheBuilder::new(|texture: &TextureView| {
            let entries = BindGroupEntries::sequential((texture, &pipelines.sampler, uniform.clone()));
            let layout = cache.get_bind_group_layout(&pipelines.layout);
            (texture.id(), device.create_bind_group("upscale", &layout, &entries))
        });
        match groups {
            Some(mut groups) if groups.0.should_update(target) => groups.0.update(target, builder),
            Some(_) => {}
            None => {
                commands
                    .entity(entity)
                    .insert(UpscaleBindGroups(builder.generate_bind_groups(target)));
            }
        }
    }
}

fn upscale(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<Upscale>, &UpscaleBindGroups), With<MainPassResolutionOverride>>,
    pipelines: Option<Res<UpscalePipelines>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, uniform, groups) = view.into_inner();
    let Some(pipelines) = pipelines else {
        return;
    };
    let is_hdr = target.main_texture_format() == HDR;
    let Some(pipeline) = cache.get_render_pipeline(if is_hdr { pipelines.hdr } else { pipelines.plain }) else {
        return;
    };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let write = target.post_process_write();
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("upscale"),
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
    let span = diagnostics.pass_span(&mut pass, "upscale");
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, groups.0.get_current_bind_group(write.source), &[uniform.index()]);
    pass.draw(0..3, 0..1);
    span.end(&mut pass);
}
