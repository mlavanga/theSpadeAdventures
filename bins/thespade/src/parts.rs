//! Every part of the game. `examples/view.rs` uses this file as well.

bevy::app::plugin_group! {
    /// None of them depends on another one, only on `ContractsPlugin`, which has to be there before them.
    pub struct Parts {
        ts_animation:::AnimationPlugin,
        ts_audio:::AudioPlugin,
        ts_camera:::CameraPlugin,
        ts_combat:::CombatPlugin,
        ts_enemies:::EnemiesPlugin,
        ts_hud:::HudPlugin,
        ts_input:::InputPlugin,
        ts_materials:::MaterialsPlugin,
        ts_net:::NetPlugin,
        ts_player:::PlayerPlugin,
        ts_powers:::PowersPlugin,
        ts_render:::RenderPlugin,
        ts_story:::StoryPlugin,
        ts_ui:::UiPlugin,
        ts_world:::WorldPlugin,
    }
}
