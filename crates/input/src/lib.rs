//! `ts_input` (engine): pointer and key mapping, Enter resolver, remapping.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, _app: &mut App) {}
}
