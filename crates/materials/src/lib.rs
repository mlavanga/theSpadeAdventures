//! `ts_materials` (engine): how the forest looks. Every mesh with a [`Surface`](ts_contracts::Surface) gets a material, and the air
//! gets its sky, shafts of light, pollen and falling leaves.
//!
//! The next surface is one value of `ts_contracts::Surface`, one picture in `textures.rs`, one coat in `assets/data/graphics.ron` and
//! one line in `surface::Wardrobe::new`. The next thing in the air is one more kind of shape in `air.rs` and `air.wesl`; it costs no
//! draw call.

mod air;
mod light;
mod loading;
mod surface;
mod textures;

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct MaterialsPlugin;

impl Plugin for MaterialsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((light::plugin, surface::plugin, air::plugin, loading::plugin));
    }
}
