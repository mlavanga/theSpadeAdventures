//! Spike S3 input capture in the browser. Throw-away experiment (plan section 9, M0).

use bevy::prelude::*;
use spike_s3_input::input::{InputPlugin, Source};
use spike_s3_input::page::PagePlugin;
use spike_s3_input::scene::ScenePlugin;

const CANVAS: &str = "#game";

fn main() {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();
    let window = Window {
        title: "S3".into(),
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        // The input layer decides which keys the browser loses
        prevent_default_event_handling: false,
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .add_plugins((InputPlugin(source()), PagePlugin, ScenePlugin))
        .run();
}

/// `?source=engine` replaces the page's own listeners by the messages of the engine, to compare the two.
#[cfg(target_arch = "wasm32")]
fn source() -> Source {
    let search = web_sys::window().and_then(|window| window.location().search().ok());
    let engine = search.is_some_and(|search| search.contains("source=engine"));
    if engine {
        Source::Engine
    } else {
        Source::Dom { canvas: CANVAS }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn source() -> Source {
    Source::Engine
}
