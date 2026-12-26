//! `ts_materials` (engine): how the forest looks. Every mesh with a [`Surface`](ts_contracts::Surface) gets a material, the air
//! gets its sky, shafts of light, pollen and falling leaves, and heroes and people a material that knows the light between the leaves.
//!
//! A mesh with [`Coarse`](ts_contracts::Coarse) belongs to the distance and gets a simpler shader. Whether anybody sees where it begins says
//! `cargo run -p ts_materials --example far`.
//!
//! The next surface is one value of `ts_contracts::Surface`, one photograph in `tools/surfaces` and `pictures.rs`, one coat in
//! `assets/data/surfaces.ron` and one line in `surface::Wardrobe::new`. The next thing in the air is one more kind of shape in `air.rs` and `air.wesl`; it costs no
//! draw call.

mod air;
mod beams;
mod coat;
mod feet;
mod figure;
#[cfg(test)]
mod leaves;
mod light;
mod loading;
mod mirror;
mod paint;
mod photos;
mod pictures;
mod surface;

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct MaterialsPlugin;

impl Plugin for MaterialsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            light::plugin,
            surface::plugin,
            mirror::plugin,
            figure::plugin,
            air::plugin,
            feet::plugin,
            loading::plugin,
        ));
    }
}
