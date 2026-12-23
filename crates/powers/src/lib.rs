//! `ts_powers` (engine): the 8 powers: effects, energy, cooldowns.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct PowersPlugin;

impl Plugin for PowersPlugin {
    fn build(&self, _app: &mut App) {}
}
