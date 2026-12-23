//! Looks into the render world, because asking for an effect does not mean that it is drawn: a plugin may have refused the
//! device, a pipeline may not compile, and WebGL2 cuts the number of cascades. Everything here is read, nothing is changed.

use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::material::descriptor::PipelineDescriptor;
use bevy::pbr::LightEntity;
use bevy::prelude::*;
use bevy::render::batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport};
use bevy::render::camera::ExtractedCamera;
use bevy::render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy};
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice, ViewQuery};
use bevy::render::view::{ExtractedWindow, ViewTarget};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::ShaderDefVal;

use crate::effects::Effect;
use crate::platform;
use crate::state::{Adapter, Cascades, Limits, Pipelines, SHARED};

/// The scene counts as complete when nothing was left to compile for this many frames in a row. Shaders arrive from the
/// asset system over the first frames, so a single quiet frame proves nothing.
const QUIET_FRAMES: u32 = 3;
/// Frames between two reports. A report allocates, so it must not run on every frame.
const REPORT_EVERY: u32 = 30;

pub struct ProbePlugin;

impl Plugin for ProbePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(RenderErrorHandler(stop_and_tell));
        app.sub_app_mut(RenderApp)
            .add_systems(Core3d, count_frame.after(Core3dSystems::PostProcess))
            .add_systems(Render, observe.in_set(RenderSystems::Cleanup));
    }
}

/// The engine would quit by itself. Stopping keeps the page alive long enough to say what went wrong.
fn stop_and_tell(error: &RenderError, _: &mut World, _: &mut World) -> RenderErrorPolicy {
    let message = format!("{:?}: {}", error.ty, error.description);
    let first = SHARED.edit(|state| {
        let first = state.error.is_none();
        state.error.get_or_insert_with(|| message.clone());
        first
    });
    // Outside the lock, because the page may ask for the state while it handles the event.
    if first {
        platform::announce_failure(&message);
    }
    RenderErrorPolicy::StopRendering
}

/// Runs inside the camera's own render schedule, and counts only if there was a picture on the window to draw into.
fn count_frame(_view: ViewQuery<&ViewTarget>, windows: Query<&ExtractedWindow>) {
    if windows.iter().any(|window| window.swap_chain_texture_view.is_some()) {
        SHARED.count_frame();
    }
}

fn observe(
    mut quiet: Local<u32>,
    mut next_report: Local<u32>,
    cache: Res<PipelineCache>,
    support: Res<GpuPreprocessingSupport>,
    device: Res<RenderDevice>,
    info: Res<RenderAdapterInfo>,
    cameras: Query<&ExtractedCamera>,
    shadow_views: Query<&LightEntity>,
) {
    let mut became_ready = false;
    if !SHARED.is_ready() {
        *quiet = if SHARED.frames() > 0 && scene_is_compiled(&cache) {
            *quiet + 1
        } else {
            0
        };
        became_ready = *quiet == QUIET_FRAMES;
    }
    if !became_ready && SHARED.frames() < *next_report {
        return;
    }
    *next_report = SHARED.frames() + REPORT_EVERY;

    let limits = device.limits();
    let hdr = cameras.iter().any(|camera| camera.hdr);
    let cascades = shadow_views
        .iter()
        .filter(|view| matches!(view, LightEntity::Directional { .. }))
        .count();
    SHARED.edit(|state| {
        state.backend = format!("{:?}", info.backend);
        state.adapter = Adapter {
            name: info.name.clone(),
            device_type: format!("{:?}", info.device_type),
            driver: info.driver.clone(),
            driver_info: info.driver_info.clone(),
        };
        state.batching = match support.max_supported_mode {
            GpuPreprocessingMode::None => "none",
            GpuPreprocessingMode::PreprocessingOnly => "preprocessing-only",
            GpuPreprocessingMode::Culling => "culling",
        };
        state.limits = Limits {
            storage_textures_per_stage: limits.max_storage_textures_per_shader_stage,
            storage_buffers_per_stage: limits.max_storage_buffers_per_shader_stage,
            compute_workgroup_size_x: limits.max_compute_workgroup_size_x,
            texture_dimension_2d: limits.max_texture_dimension_2d,
            texture_array_layers: limits.max_texture_array_layers,
            sampled_textures_per_stage: limits.max_sampled_textures_per_shader_stage,
            bind_groups: limits.max_bind_groups,
        };
        state.pipelines = Pipelines::of(&cache);
        for (name, effect) in &mut state.effects {
            let Some(kind) = Effect::ALL.into_iter().find(|kind| kind.name() == *name) else {
                continue;
            };
            effect.pipelines = compiled_for(kind, &cache);
            let prepared = match kind {
                Effect::Shadows => cascades > 0,
                Effect::Hdr => hdr,
                _ => !effect.pipelines.is_empty(),
            };
            effect.active = effect.requested && prepared;
        }
        state.active = state
            .effects
            .iter()
            .filter_map(|(name, effect)| effect.active.then_some(*name))
            .collect();
        state.cascades = Cascades {
            requested: state.cascades.requested,
            active: cascades,
        };
    });
    if became_ready {
        SHARED.set_ready();
        platform::announce_ready();
    }
}

fn scene_is_compiled(cache: &PipelineCache) -> bool {
    cache.waiting_pipelines().next().is_none()
        && cache.pipelines().any(|pipeline| {
            matches!(pipeline.state, CachedPipelineState::Ok(_)) && draws_opaque_meshes(label(&pipeline.descriptor))
        })
}

/// The material puts its own name in front of the label.
fn draws_opaque_meshes(label: &str) -> bool {
    label.ends_with("opaque_mesh_pipeline")
}

impl Pipelines {
    fn of(cache: &PipelineCache) -> Self {
        let failed = |pipeline: &bevy::render::render_resource::CachedPipeline| match &pipeline.state {
            CachedPipelineState::Err(error) => Some(format!("{}: {error}", label(&pipeline.descriptor))),
            _ => None,
        };
        Self {
            ready: cache
                .pipelines()
                .filter(|pipeline| matches!(pipeline.state, CachedPipelineState::Ok(_)))
                .count(),
            waiting: cache.waiting_pipelines().count(),
            failed: cache.pipelines().filter_map(failed).collect(),
        }
    }
}

/// Labels of the compiled pipelines that draw this effect.
fn compiled_for(effect: Effect, cache: &PipelineCache) -> Vec<String> {
    let mut labels: Vec<String> = cache
        .pipelines()
        .filter(|pipeline| matches!(pipeline.state, CachedPipelineState::Ok(_)))
        .filter(|pipeline| draws(effect, &pipeline.descriptor))
        .map(|pipeline| label(&pipeline.descriptor).to_owned())
        .collect();
    labels.sort_unstable();
    labels.dedup();
    labels
}

/// Most effects are passes with pipelines of their own. Fog, contact shadows and the use of ambient occlusion are switches in
/// the shader of the meshes. The names are those of the pinned engine (`bevy_pbr`, `bevy_anti_alias`, `bevy_post_process`).
fn draws(effect: Effect, descriptor: &PipelineDescriptor) -> bool {
    let label = label(descriptor);
    match effect {
        Effect::Shadows | Effect::Hdr => false,
        Effect::Fxaa => label == "fxaa",
        Effect::Smaa => label.starts_with("SMAA"),
        Effect::Taa => label == "taa_pipeline",
        Effect::Bloom => label.starts_with("bloom_"),
        Effect::Fog => has_switch(descriptor, "DISTANCE_FOG"),
        Effect::VolumetricFog => label == "volumetric lighting pipeline",
        Effect::Ssao => label.starts_with("ssao_"),
        // `pbr_functions.wesl` marches the ray only if the depth of the prepass can be read as well.
        Effect::ContactShadows => has_switch(descriptor, "CONTACT_SHADOWS") && has_switch(descriptor, "DEPTH_PREPASS"),
        Effect::Atmosphere => label.starts_with("render_sky_pipeline"),
    }
}

fn label(descriptor: &PipelineDescriptor) -> &str {
    match descriptor {
        PipelineDescriptor::RenderPipelineDescriptor(pipeline) => pipeline.label.as_deref(),
        PipelineDescriptor::ComputePipelineDescriptor(pipeline) => pipeline.label.as_deref(),
        PipelineDescriptor::MeshPipelineDescriptor(pipeline) => pipeline.label.as_deref(),
    }
    .unwrap_or("unnamed")
}

fn has_switch(descriptor: &PipelineDescriptor, name: &str) -> bool {
    let PipelineDescriptor::RenderPipelineDescriptor(pipeline) = descriptor else {
        return false;
    };
    pipeline.fragment.as_ref().is_some_and(|fragment| {
        fragment
            .shader_defs
            .iter()
            .any(|switch| matches!(switch, ShaderDefVal::Bool(key, true) if key == name))
    })
}

#[cfg(test)]
mod tests {
    use bevy::material::descriptor::{ComputePipelineDescriptor, FragmentState, RenderPipelineDescriptor};

    use super::*;

    fn pass(label: &'static str) -> PipelineDescriptor {
        PipelineDescriptor::RenderPipelineDescriptor(Box::new(RenderPipelineDescriptor {
            label: Some(label.into()),
            ..default()
        }))
    }

    fn mesh(switches: &[&'static str]) -> PipelineDescriptor {
        PipelineDescriptor::RenderPipelineDescriptor(Box::new(RenderPipelineDescriptor {
            label: Some("pbr_opaque_mesh_pipeline".into()),
            fragment: Some(FragmentState {
                shader_defs: switches.iter().map(|&switch| switch.into()).collect(),
                ..default()
            }),
            ..default()
        }))
    }

    #[test]
    fn a_pass_is_recognised_by_its_label() {
        assert!(draws(Effect::Fxaa, &pass("fxaa")));
        assert!(draws(Effect::Smaa, &pass("SMAA edge detection")));
        assert!(draws(Effect::Bloom, &pass("bloom_upsampling_pipeline")));
        assert!(draws(Effect::Atmosphere, &pass("render_sky_pipeline_1")));
        assert!(!draws(Effect::Fxaa, &pass("taa_pipeline")));
        assert!(!draws(Effect::Atmosphere, &pass("transmittance_lut_pipeline")));
        let ssao = PipelineDescriptor::ComputePipelineDescriptor(Box::new(ComputePipelineDescriptor {
            label: Some("ssao_ssao_pipeline".into()),
            ..default()
        }));
        assert!(draws(Effect::Ssao, &ssao));
    }

    #[test]
    fn the_meshes_of_the_scene_are_recognised_by_their_label() {
        assert!(draws_opaque_meshes(label(&mesh(&["DISTANCE_FOG"]))));
        assert!(!draws_opaque_meshes(label(&pass("fxaa"))));
    }

    #[test]
    fn contact_shadows_need_the_depth_of_the_prepass_too() {
        assert!(draws(
            Effect::ContactShadows,
            &mesh(&["DEPTH_PREPASS", "CONTACT_SHADOWS"])
        ));
        assert!(!draws(Effect::ContactShadows, &mesh(&["CONTACT_SHADOWS"])));
    }

    #[test]
    fn a_switch_of_the_mesh_shader_is_recognised_by_its_name() {
        assert!(draws(Effect::Fog, &mesh(&["DISTANCE_FOG"])));
        assert!(!draws(Effect::Fog, &mesh(&["CONTACT_SHADOWS"])));
        assert!(!draws(Effect::Fog, &pass("fxaa")));
    }
}
