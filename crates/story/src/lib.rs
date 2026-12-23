//! `ts_story` (engine): quests, dialogue, checkpoints, tutorial.

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct StoryPlugin;

impl Plugin for StoryPlugin {
    fn build(&self, _app: &mut App) {}
}
