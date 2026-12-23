//! `ts_net` (engine): save and settings client (HTTP in the browser, direct storage natively).

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, _app: &mut App) {}
}
