//! `ts_app` (engine): engine app shell, states, loading, test hooks, URL parameters.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct AppPlugin;

impl Plugin for AppPlugin {
    fn build(&self, _app: &mut App) {}
}
