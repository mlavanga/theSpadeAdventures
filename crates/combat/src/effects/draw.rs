//! Draws every sprite with a single call. There is no mesh and no material behind it, only one buffer that is written anew in
//! each frame. This works on WebGL2 as well.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::core_3d::{CORE_3D_DEPTH_FORMAT, Transparent3d, TransparentSortingInfo3d};
use bevy::ecs::query::ROQueryItem;
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::{Read, SRes};
use bevy::mesh::VertexBufferLayout;
use bevy::pbr::{MeshPipelineKey, ViewKeyCache};
use bevy::prelude::*;
use bevy::render::render_phase::{
    AddRenderCommand, DrawFunctionId, DrawFunctions, PhaseItem, PhaseItemExtraIndex, RenderCommand,
    RenderCommandResult, SetItemPipeline, TrackedRenderPass, ViewSortedRenderPhases,
};
use bevy::render::render_resource::binding_types::uniform_buffer;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::{ExtractedView, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems};

use super::sprite::{Canvas, Sprite};

/// Whether sprites have been drawn at least once. Written while rendering.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct Drawn(Arc<AtomicBool>);

impl Drawn {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Says whether there is a graphics card to draw with.
pub(crate) fn build(app: &mut App) -> bool {
    let drawn = Drawn::default();
    let painter = app.world_mut().spawn_empty().id();
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        app.world_mut().despawn(painter);
        return false;
    };
    render_app
        .insert_resource(Painter(painter.into()))
        .insert_resource(drawn.clone())
        .init_gpu_resource::<Sprites>()
        .init_gpu_resource::<SpecializedRenderPipelines<Brush>>()
        .add_render_command::<Transparent3d, DrawSprites>()
        .add_systems(RenderStartup, prepare_brush)
        .add_systems(ExtractSchedule, extract)
        .add_systems(
            Render,
            (
                queue.in_set(RenderSystems::Queue),
                upload.in_set(RenderSystems::PrepareResources),
                bind.in_set(RenderSystems::PrepareBindGroups),
            ),
        );
    app.insert_resource(drawn);
    embedded_asset!(app, "sprites.wesl");
    true
}

/// After everything else that is transparent. The sky is one of those things and covers all that is there, so it has to come before.
/// `AlwaysOnTop` of the engine does the opposite of what it says: it is drawn first.
const LAST: TransparentSortingInfo3d = TransparentSortingInfo3d::Sorted {
    mesh_center: Vec3::ZERO,
    depth_bias: f32::INFINITY,
};

/// The sprites are nobody's mesh, but the engine wants to know to whom they belong.
#[derive(Resource, Clone, Copy)]
struct Painter(MainEntity);

#[derive(Resource)]
struct Sprites {
    buffer: RawBufferVec<Sprite>,
    view: Option<BindGroup>,
}

impl Default for Sprites {
    fn default() -> Self {
        Self {
            buffer: RawBufferVec::new(BufferUsages::VERTEX),
            view: None,
        }
    }
}

#[derive(Resource)]
struct Brush {
    shader: Handle<Shader>,
    view: BindGroupLayoutDescriptor,
}

/// Whatever makes a different pipeline. The key of the engine would change with settings that do not matter here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct BrushKey {
    format: TextureFormat,
    samples: u32,
    /// The picture gets its final colours at once, so light must not go beyond white.
    is_final: bool,
}

fn prepare_brush(mut commands: Commands, assets: Res<AssetServer>) {
    let entries = BindGroupLayoutEntries::single(ShaderStages::VERTEX, uniform_buffer::<ViewUniform>(true));
    commands.insert_resource(Brush {
        shader: load_embedded_asset!(assets.as_ref(), "sprites.wesl"),
        view: BindGroupLayoutDescriptor::new("effects_view", &entries),
    });
}

impl SpecializedRenderPipeline for Brush {
    type Key = BrushKey;

    fn specialize(&self, key: BrushKey) -> RenderPipelineDescriptor {
        let formats = [VertexFormat::Float32x4; 4];
        let sprite = VertexBufferLayout::from_vertex_formats(VertexStepMode::Instance, formats);
        let shader_defs = if key.is_final { vec!["FINAL".into()] } else { Vec::new() };
        RenderPipelineDescriptor {
            label: Some("effects".into()),
            layout: vec![self.view.clone()],
            vertex: VertexState {
                shader: self.shader.clone(),
                buffers: vec![sprite],
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                targets: vec![Some(ColorTargetState {
                    format: key.format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleStrip,
                ..default()
            },
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: key.samples,
                ..default()
            },
            ..default()
        }
    }
}

fn extract(canvas: Extract<Res<Canvas>>, mut sprites: ResMut<Sprites>) {
    sprites.buffer.clear();
    sprites.buffer.extend(canvas.sprites.iter().copied());
}

fn queue(
    painter: Res<Painter>,
    sprites: Res<Sprites>,
    brush: Res<Brush>,
    mut brushes: ResMut<SpecializedRenderPipelines<Brush>>,
    cache: Res<PipelineCache>,
    functions: Res<DrawFunctions<Transparent3d>>,
    keys: Res<ViewKeyCache>,
    views: Query<&ExtractedView>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
) {
    let draw_function = functions.read().id::<DrawSprites>();
    for view in &views {
        let id = &view.retained_view_entity;
        let (Some(phase), Some(key)) = (phases.get_mut(id), keys.get(id)) else {
            continue;
        };
        let key = BrushKey {
            format: key.target_format(),
            samples: key.msaa_samples(),
            is_final: key.contains(MeshPipelineKey::TONEMAP_IN_SHADER),
        };
        // Prepared even while there is nothing to draw: after a change of the quality no fight has to wait for it.
        let pipeline = brushes.specialize(&cache, &brush, key);
        if sprites.buffer.is_empty() {
            continue;
        }
        phase.add_transient(item(painter.0, pipeline, draw_function));
    }
}

/// All sprites together, as one thing among the transparent ones.
fn item(painter: MainEntity, pipeline: CachedRenderPipelineId, draw_function: DrawFunctionId) -> Transparent3d {
    Transparent3d {
        sorting_info: LAST,
        distance: 0.0,
        pipeline,
        entity: (Entity::PLACEHOLDER, painter),
        draw_function,
        batch_range: 0..1,
        extra_index: PhaseItemExtraIndex::None,
        indexed: false,
    }
}

fn upload(device: Res<RenderDevice>, queue: Res<RenderQueue>, mut sprites: ResMut<Sprites>) {
    sprites.buffer.write_buffer(&device, &queue);
}

fn bind(
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    brush: Res<Brush>,
    uniforms: Res<ViewUniforms>,
    mut sprites: ResMut<Sprites>,
) {
    let layout = cache.get_bind_group_layout(&brush.view);
    let view = uniforms.uniforms.binding();
    sprites.view = view.map(|view| device.create_bind_group("effects_view", &layout, &BindGroupEntries::single(view)));
}

type DrawSprites = (SetItemPipeline, DrawBuffer);

struct DrawBuffer;

impl<P: PhaseItem> RenderCommand<P> for DrawBuffer {
    type Param = (SRes<Sprites>, SRes<Drawn>);
    type ViewQuery = Read<ViewUniformOffset>;
    type ItemQuery = ();

    fn render<'w>(
        _: &P,
        view: ROQueryItem<'w, '_, Self::ViewQuery>,
        _: Option<()>,
        (sprites, drawn): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let sprites = sprites.into_inner();
        let (Some(group), Some(buffer)) = (&sprites.view, sprites.buffer.buffer()) else {
            return RenderCommandResult::Skip;
        };
        pass.set_bind_group(0, group, &[view.offset]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..4, 0..sprites.buffer.len() as u32);
        drawn.0.store(true, Ordering::Relaxed);
        RenderCommandResult::Success
    }
}

#[cfg(test)]
mod tests {
    use bevy::render::render_phase::{RenderCommandState, SortedRenderPhase};
    use bevy::render::view::{ColorGrading, RetainedViewEntity};

    use super::*;

    /// What comes later covers what is there. The sky is transparent only by name: where no trunk stands behind an effect, it would cut a
    /// hole into every light that had been drawn before. The engine puts them in order here, just as it does for every picture.
    #[test]
    fn neither_the_sky_nor_anything_else_is_drawn_over_the_sprites() {
        let mut world = World::new();
        let draw = RenderCommandState::<Transparent3d, DrawSprites>::new(&mut world);
        let draw_function = DrawFunctions::<Transparent3d>::default().write().add(draw);
        let thing = |entity| item(entity, CachedRenderPipelineId::INVALID, draw_function);
        let sprites = MainEntity::from(world.spawn_empty().id());
        let others = [
            // See `AirMaterial` in ts_materials.
            ("the sky", Vec3::ZERO, -1.0e6),
            ("the light of a far seed", vec3(3.0, 5.0, -140.0), 0.0),
            ("a ring in front of the camera", vec3(0.2, 1.0, 8.5), 0.0),
            (
                "something wide with its middle behind the camera",
                vec3(0.0, 0.0, 70.0),
                0.0,
            ),
            ("something that is raised above others", Vec3::ZERO, 1.0e6),
        ]
        .map(|(name, mesh_center, depth_bias)| {
            let sorting_info = TransparentSortingInfo3d::Sorted {
                mesh_center,
                depth_bias,
            };
            (name, MainEntity::from(world.spawn_empty().id()), sorting_info)
        });
        let place = Transform::from_xyz(0.0, 2.0, 10.0);
        for way in [
            Vec3::NEG_Z,
            Vec3::Z,
            Vec3::X,
            vec3(0.3, -0.9, -0.2),
            vec3(-0.5, 0.8, 0.1),
        ] {
            let view = ExtractedView {
                retained_view_entity: RetainedViewEntity::new(sprites, None, 0),
                clip_from_view: Mat4::IDENTITY,
                world_from_view: place.looking_to(way, Vec3::Y).into(),
                clip_from_world: None,
                target_format: TextureFormat::Rgba16Float,
                viewport: UVec4::ZERO,
                color_grading: ColorGrading::default(),
                invert_culling: false,
            };
            let mut phase = SortedRenderPhase::default();
            phase.add_transient(thing(sprites));
            for (_, entity, sorting_info) in others {
                phase.add_retained(Transparent3d {
                    sorting_info,
                    ..thing(entity)
                });
            }
            phase.recalculate_sort_keys(&view);
            phase.sort();
            let name = |item: &Transparent3d| {
                let other = others.iter().find(|other| other.1 == item.main_entity());
                other.map_or("the sprites", |other| other.0)
            };
            let order: Vec<_> = phase.items.values().map(name).collect();
            assert_eq!(order.len(), 6);
            assert_eq!(order.first(), Some(&"the sky"), "looking to {way}: {order:?}");
            assert_eq!(order.last(), Some(&"the sprites"), "looking to {way}: {order:?}");
        }
    }
}
