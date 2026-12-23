//! Tells the page when the game's own loading screen is on the canvas, so that the page takes its line of text away.

use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::view::ExtractedWindow;
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::platform;

/// Shaders arrive over the first frames, so one frame without waiting shaders proves nothing.
const QUIET_FRAMES: u32 = 3;
/// The loading screen may go on compiling shaders in the background. Then the player sees it at the latest after so many frames.
const LONGEST_WAIT: u32 = 120;

pub struct ReadyPlugin;

#[derive(Resource, Default)]
struct Frames {
    drawn: u32,
    quiet: u32,
    is_told: bool,
}

impl Plugin for ReadyPlugin {
    fn build(&self, app: &mut App) {
        app.sub_app_mut(RenderApp)
            .init_resource::<Frames>()
            .add_systems(Core3d, count.after(Core3dSystems::PostProcess))
            .add_systems(Render, tell.in_set(RenderSystems::Cleanup));
    }
}

/// Counts only if there was a picture of the window to draw into.
fn count(mut frames: ResMut<Frames>, windows: Query<&ExtractedWindow>) {
    if windows.iter().any(|window| window.swap_chain_texture_view.is_some()) {
        frames.drawn += 1;
    }
}

fn tell(mut frames: ResMut<Frames>, cache: Res<PipelineCache>) {
    if frames.is_told || frames.drawn == 0 {
        return;
    }
    frames.quiet = if cache.waiting_pipelines().next().is_none() {
        frames.quiet + 1
    } else {
        0
    };
    if frames.quiet >= QUIET_FRAMES || frames.drawn >= LONGEST_WAIT {
        frames.is_told = true;
        platform::ready();
    }
}
