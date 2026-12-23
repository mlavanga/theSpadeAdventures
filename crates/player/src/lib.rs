//! `ts_player` (engine): kinematic controller: ground, air, swing, climb.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, _app: &mut App) {}
}
