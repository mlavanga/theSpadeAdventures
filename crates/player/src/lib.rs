//! `ts_player` (engine): the hero of the running game. It runs, wades, leaps, swings, climbs, dodges and falls. The rules are in
//! `ts_traversal` (vines, flights) and `ts_nav` (ways on foot), the numbers in `assets/data/hero.ron`.
//!
//! The next way to move is one more variant of [`motion::Mode`] with its own function there. The next meaning of Enter is one
//! more line in [`action::choose`]. What a click on something new does is decided in [`pointer`].

use bevy::prelude::*;
use ts_contracts::{AppState, Phase, Realm, SimSet};

mod action;
mod hero;
mod marks;
mod motion;
mod people;
mod pointer;
#[cfg(test)]
mod tests;
mod vines;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<vines::Ropes>()
            .add_systems(PreUpdate, motion::know_the_ways.run_if(resource_added::<Realm>))
            .add_systems(OnEnter(AppState::InGame), hero::enter)
            .add_systems(OnExit(AppState::InGame), motion::forget)
            .add_systems(
                FixedUpdate,
                (
                    (vines::follow, action::choose).chain().in_set(SimSet::Intent),
                    motion::advance.in_set(SimSet::Movement),
                )
                    .run_if(resource_exists::<motion::Paths>),
            )
            .add_systems(FixedFirst, motion::rest)
            .add_systems(FixedUpdate, people::listen.run_if(in_state(Phase::Talking)))
            // In every state: the title is the best time for it.
            .add_systems(
                FixedUpdate,
                motion::look_around.run_if(resource_exists::<Realm>.and_then(resource_exists::<motion::Paths>)),
            )
            // After `ts_contracts` has shown the body, and before anybody looks at it.
            .add_systems(
                RunFixedMainLoop,
                motion::show_soles.after(RunFixedMainLoopSystems::AfterFixedMainLoop),
            )
            .add_systems(PostUpdate, (hero::count_time, hero::keep, hero::respawn).chain());
        // Tests run without a renderer.
        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.add_plugins(marks::MarksPlugin);
        }
    }
}
