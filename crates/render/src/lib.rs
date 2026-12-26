//! `ts_render` (engine): dresses the camera of the forest, lights heroes and enemies, draws near things first and holds the frame rate.
//!
//! All numbers are in `assets/data/graphics.ron` (`ts_quality`). The next effect after the image is one more step in `finish.wesl`, where
//! it shares the one pass over the window; what has to look farther around works on small images, like the glow. The next thing that may cost time gets a column in `steps` of that file and is applied in
//! `pace::apply`.

mod around;
#[cfg(target_arch = "wasm32")]
mod beat;
mod finish;
mod glow;
mod look;
mod order;
mod pace;
#[cfg(not(target_arch = "wasm32"))]
mod repeat;
mod sight;

use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::mesh::allocator::MeshAllocatorSettings;

pub use finish::Straight;
pub use order::Rings;

/// Largest block of memory for the shapes of the forest, in bytes. A full block grows by half, and while the graphics chip copies it the old and the
/// new one are both there. The engine allows 512 MB: on a phone with a far view one block had 306.
const BLOCK: u64 = 64 << 20;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            look::plugin,
            around::plugin,
            sight::plugin,
            finish::plugin,
            order::plugin,
            pace::plugin,
        ));
        #[cfg(target_arch = "wasm32")]
        app.add_plugins(beat::plugin);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(repeat::plugin);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            let mut settings = MeshAllocatorSettings::default();
            (settings.max_slab_size, settings.large_threshold) = (BLOCK, BLOCK / 2);
            render.insert_resource(settings);
        }
    }
}
