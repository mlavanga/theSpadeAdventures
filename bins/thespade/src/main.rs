//! Composition root of TheSpade Adventures: registers every plugin. Native and WebAssembly share this entry point.

use bevy::prelude::*;

fn main() {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();

    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins((
            ts_animation::AnimationPlugin,
            ts_app::AppPlugin,
            ts_audio::AudioPlugin,
            ts_camera::CameraPlugin,
            ts_combat::CombatPlugin,
            ts_enemies::EnemiesPlugin,
            ts_hud::HudPlugin,
            ts_input::InputPlugin,
        ))
        .add_plugins((
            ts_materials::MaterialsPlugin,
            ts_net::NetPlugin,
            ts_player::PlayerPlugin,
            ts_powers::PowersPlugin,
            ts_render::RenderPlugin,
            ts_story::StoryPlugin,
            ts_ui::UiPlugin,
            ts_world::WorldPlugin,
        ))
        .run();
}
