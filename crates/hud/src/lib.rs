//! `ts_hud` (engine): bars, power icons, Enter prompt, compass, banners.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, _app: &mut App) {}
}
