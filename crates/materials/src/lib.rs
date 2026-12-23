//! `ts_materials` (engine): forest shaders: terrain, bark, foliage with wind, vine, water.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct MaterialsPlugin;

impl Plugin for MaterialsPlugin {
    fn build(&self, _app: &mut App) {}
}
