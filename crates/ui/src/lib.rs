//! `ts_ui` (engine): menus, options, codex, focus navigation.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, _app: &mut App) {}
}
