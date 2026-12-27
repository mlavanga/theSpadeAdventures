//! `ts_app` (engine): the frame around the parts of the game. It opens the window or takes the canvas of the page, finds the assets, tells
//! the page when the game is there or has failed, and offers the test hooks of plan 6.8.
//!
//! Everything that differs between the browser, a desktop program and the apps for phones and tablets is in `browser.rs`, `native.rs`, `android.rs`
//! and `ios.rs`, with the same functions.

use bevy::asset::AssetMetaCheck;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy};
use ts_contracts::ContractsPlugin;

#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod platform;
#[cfg(target_os = "android")]
#[path = "android.rs"]
mod platform;
#[cfg(target_os = "ios")]
#[path = "ios.rs"]
mod platform;
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
#[path = "native.rs"]
mod platform;

#[cfg(any(target_os = "android", target_os = "ios", test))]
mod away;
#[cfg(any(target_os = "android", target_os = "ios", test))]
mod chip;
#[cfg(feature = "testhooks")]
mod clock;
mod hole;
#[cfg(feature = "testhooks")]
mod hooks;
mod ready;
mod tongue;

#[cfg(feature = "testhooks")]
pub use hooks::Summon;

pub const TITLE: &str = "TheSpade Adventures";

/// Plays the game until the player closes it. `parts` is every part of the game (`thespade::Parts`).
pub fn run(parts: impl PluginGroup) -> AppExit {
    let tongue = tongue::TonguePlugin::begin();
    if !platform::begin() {
        return AppExit::error();
    }
    let mut app = App::new();
    app.add_plugins(engine())
        // Before all parts, because they report to `Loading` while they are built.
        .add_plugins(ContractsPlugin)
        .add_plugins(parts)
        .add_plugins((tongue, ready::ReadyPlugin, hole::HolePlugin))
        .insert_resource(RenderErrorHandler(stop_and_tell));
    #[cfg(feature = "testhooks")]
    app.add_plugins(hooks::HooksPlugin);
    platform::prepare(&mut app);
    platform::end(app.run())
}

fn engine() -> impl PluginGroup {
    let log = LogPlugin {
        level: if cfg!(debug_assertions) {
            Level::INFO
        } else {
            Level::WARN
        },
        filter: "wgpu=error,naga=warn,calloop=error".into(),
        ..default()
    };
    let assets = AssetPlugin {
        file_path: platform::assets(),
        // There are no such files, and in the browser every question for one costs a request.
        meta_check: AssetMetaCheck::Never,
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(platform::window()),
        ..default()
    };
    let plugins = DefaultPlugins
        .set(log)
        .set(assets)
        .set(window)
        .set(platform::graphics());
    // In the browser `ts_audio` uses the browser's own mixer. The engine's would mix silence on the only thread of the game.
    #[cfg(target_arch = "wasm32")]
    let plugins = plugins.disable::<bevy::audio::AudioPlugin>();
    #[cfg(target_os = "ios")]
    let plugins = if platform::has_sound() {
        plugins
    } else {
        plugins.disable::<bevy::audio::AudioPlugin>()
    };
    plugins
}

/// The engine would quit at once. Stopping leaves the time to say what went wrong.
fn stop_and_tell(error: &RenderError, game: &mut World, _: &mut World) -> RenderErrorPolicy {
    platform::fail(&format!("{:?}: {}", error.ty, error.description), game);
    RenderErrorPolicy::StopRendering
}
