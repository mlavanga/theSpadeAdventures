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

pub use order::Rings;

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
    }
}
