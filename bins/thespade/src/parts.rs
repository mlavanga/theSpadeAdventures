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
        #[cfg(feature = "testhooks")]
        :ToolsPlugin,
    }
}

/// What the test hooks can do only with a part of the game.
#[cfg(feature = "testhooks")]
#[derive(Default)]
pub struct ToolsPlugin;

#[cfg(feature = "testhooks")]
impl bevy::app::Plugin for ToolsPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        app.insert_resource(ts_app::Summon(ts_enemies::summon));
    }
}
