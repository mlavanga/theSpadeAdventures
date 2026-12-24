//! `ts_render` (engine): dresses the camera of the forest, lights heroes and enemies, and holds the frame rate.
//!
//! All numbers are in `assets/data/graphics.ron` (`ts_quality`). The next effect after the image is one more step in `finish.wesl`, where
//! it shares the one pass over the window. The next thing that may cost time gets a column in `steps` of that file and is applied in
//! `pace::apply`.

mod finish;
mod look;
mod pace;

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((look::plugin, finish::plugin, pace::plugin));
    }
}
