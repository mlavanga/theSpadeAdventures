//! Desktop only: without "60 frames per second" every picture is shown several times.
//!
//! Between the game and the screen is a queue, from which the screen takes one picture with every refresh. So each picture goes into it as
//! often as it should stay, and the game waits for free places, as it always does. A clock beside the screen would drift against it, and
//! pictures would stay for one refresh or for three.

use bevy::camera::NormalizedRenderTarget;
use bevy::core_pipeline::Core3d;
use bevy::core_pipeline::blit::{BlitPipeline, BlitPipelineKey};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::{ExtractedWindow, ResolvedCompositingSpace, ViewTarget, prepare_windows};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::{Monitor, OnMonitor, PrimaryMonitor, PrimaryWindow};

use crate::finish::Shorten;
use crate::pace::{Pace, apply};

/// For how many refreshes a picture stays.
#[derive(Resource, Clone, Copy, PartialEq, ExtractResource)]
#[extract_app(RenderApp)]
struct Stay(u32);

pub fn plugin(app: &mut App) {
    app.insert_resource(Stay(1))
        .add_plugins(ExtractResourcePlugin::<Stay>::default())
        .add_systems(PreUpdate, follow.after(apply));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            // A picture that went straight into the window is gone with it and cannot be sent again.
            .configure_sets(Core3d, Shorten.run_if(|stay: Res<Stay>| stay.0 == 1))
            .add_systems(Render, repeat.after(RenderSystems::PostCleanup));
    }
}

fn follow(
    mut pace: ResMut<Pace>,
    mut stay: ResMut<Stay>,
    windows: Query<&OnMonitor, With<PrimaryWindow>>,
    monitors: Query<(&Monitor, Has<PrimaryMonitor>)>,
) {
    let own = windows.iter().find_map(|window| monitors.get(window.0).ok());
    let monitor = own.or_else(|| monitors.iter().max_by_key(|(_, is_primary)| *is_primary));
    // In millihertz. Some systems do not know it, or say 0.
    let rate = monitor
        .and_then(|(monitor, _)| monitor.refresh_rate_millihertz)
        .filter(|rate| *rate > 0);
    pace.director.set_refresh(1.0e6 / rate.unwrap_or(60_000) as f32);
    let times = if pace.is_even() { pace.director.stay() } else { 1 };
    stay.set_if_neq(Stay(times));
}

/// The picture is on its way to the screen. Sends it again.
fn repeat(world: &mut World) {
    let stay = world.resource::<Stay>().0;
    for _ in 1..stay {
        // Waits for a free place in the queue.
        if world.run_system_cached(prepare_windows).is_err() || world.run_system_cached(show).is_err() {
            return;
        }
    }
}

fn show(
    views: Query<(&ViewTarget, &ExtractedCamera, Option<&ResolvedCompositingSpace>)>,
    mut windows: Query<(MainEntity, &mut ExtractedWindow)>,
    blit: Res<BlitPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<BlitPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut known: Local<Option<(TextureViewId, BindGroup)>>,
) {
    for (entity, mut window) in &mut windows {
        // The last camera has the whole picture, with the interface.
        let is_here = |camera: &ExtractedCamera| matches!(&camera.target, Some(NormalizedRenderTarget::Window(target)) if target.entity() == entity);
        let view = views
            .iter()
            .filter(|(_, camera, _)| is_here(camera))
            .max_by_key(|(_, camera, _)| camera.sorted_camera_index_for_target);
        let (Some((picture, _, space)), Some(target)) = (view, &window.swap_chain_texture_view) else {
            continue;
        };
        if window.swap_chain_texture.is_none() {
            continue;
        }
        let Some(target_format) = window.swap_chain_texture_view_format else {
            continue;
        };
        // The same as for the first time, so nothing has to be compiled.
        let key = BlitPipelineKey {
            target_format,
            blend_state: None,
            samples: 1,
            source_space: ResolvedCompositingSpace::space(space),
        };
        let Some(pipeline) = cache.get_render_pipeline(pipelines.specialize(&cache, &blit, key)) else {
            continue;
        };
        let picture = picture.main_texture_view();
        if known.as_ref().is_none_or(|(id, _)| *id != picture.id()) {
            *known = Some((picture.id(), blit.create_bind_group(&device, picture, &cache)));
        }
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("repeat") });
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("repeat"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: target,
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
            if let Some((_, group)) = known.as_ref() {
                pass.set_bind_group(0, group, &[]);
            }
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        window.present(&queue);
    }
}
