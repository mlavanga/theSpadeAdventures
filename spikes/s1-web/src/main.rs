//! Spike S1 (plan section 9, M0): do both web bundles start, and which effects does each backend really have? The scene is
//! the same in the `gl` bundle, in the `gpu` bundle and natively; `state()` says what the renderer made of the request.
//! `web/` holds the page that chooses the bundle, `REPORT.md` the answers.

use bevy::audio::AudioPlugin;
use bevy::prelude::*;

#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod platform;
#[cfg(not(target_arch = "wasm32"))]
#[path = "native.rs"]
mod platform;

mod effects;
mod log;
mod probe;
mod scene;
mod state;

fn main() -> AppExit {
    let options = platform::options();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(platform::window(&options)),
                ..default()
            })
            .set(log::plugin())
            // Sound belongs to spike S4.
            .disable::<AudioPlugin>(),
    )
    .insert_resource(options.effects)
    .insert_resource(options)
    .add_plugins((scene::ScenePlugin, probe::ProbePlugin));
    platform::prepare(&mut app);
    app.run()
}
