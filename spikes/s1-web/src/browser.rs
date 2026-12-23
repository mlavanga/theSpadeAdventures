//! The browser's side of the spike. `web/boot.js` starts the program and listens to the two events sent here; `state()` and
//! `command()` become `window.__thespade` (plan section 6.8).

use bevy::prelude::*;
use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, UrlSearchParams};

use crate::effects::Effects;
use crate::state::{SHARED, Size, State, read_command};

const CANVAS: &str = "#game";

#[derive(Resource)]
pub struct Options {
    pub effects: Effects,
}

/// Reads the address. A wrong list stops the start: a test must not run with effects that nobody asked for.
pub fn options() -> Options {
    let search = web_sys::window().and_then(|window| window.location().search().ok());
    let list = search
        .and_then(|search| UrlSearchParams::new_with_str(&search).ok())
        .and_then(|parameters| parameters.get("fx"));
    let effects = match list.map(|list| list.parse()) {
        None => Effects::default(),
        Some(Ok(effects)) => effects,
        Some(Err(error)) => wasm_bindgen::throw_str(&error.to_string()),
    };
    Options { effects }
}

pub fn window(_: &Options) -> Window {
    Window {
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        ..default()
    }
}

pub fn prepare(_: &mut App) {
    SHARED.edit(|state| state.bundle = if cfg!(feature = "webgpu") { "gpu" } else { "gl" });
    // A panic ends the program without a word to the page, so the page would wait for its time limit. The page gets the
    // message only: the place in the source belongs to the console, because it is a path of the machine that built this.
    let to_console = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        to_console(info);
        announce_failure(info.payload_as_str().unwrap_or("panic"));
    }));
}

pub fn announce_ready() {
    send("thespade:ready", "");
}

pub fn announce_failure(message: &str) {
    send("thespade:failed", message);
}

/// `new CustomEvent(name, { detail })`. The typed way needs one more web-sys feature, which would rebuild the engine.
fn send(name: &str, detail: &str) {
    let event = || -> Result<web_sys::Event, JsValue> {
        let settings = Object::new();
        Reflect::set(&settings, &"detail".into(), &detail.into())?;
        let kind: Function = Reflect::get(&js_sys::global(), &"CustomEvent".into())?.dyn_into()?;
        Reflect::construct(&kind, &Array::of2(&name.into(), &settings))?.dyn_into()
    };
    if let (Some(window), Ok(event)) = (web_sys::window(), event()) {
        // The answer only says whether a listener cancelled the event.
        let _ = window.dispatch_event(&event);
    }
}

#[wasm_bindgen]
pub fn state() -> String {
    let mut state = SHARED.snapshot();
    describe_canvas(&mut state);
    serde_json::to_string(&state).unwrap_or_default()
}

/// Answers `{"ok": true}` or `{"ok": false, "error": "..."}`.
#[wasm_bindgen]
pub fn command(json: &str) -> String {
    match read_command(json) {
        Ok(effects) => {
            SHARED.request(effects);
            serde_json::json!({ "ok": true })
        }
        Err(error) => serde_json::json!({ "ok": false, "error": error }),
    }
    .to_string()
}

fn describe_canvas(state: &mut State) -> Option<()> {
    let window = web_sys::window()?;
    state.dpr = window.device_pixel_ratio();
    let canvas: HtmlCanvasElement = window.document()?.query_selector(CANVAS).ok()??.dyn_into().ok()?;
    state.canvas = Size {
        width: canvas.width(),
        height: canvas.height(),
    };
    // The exact size has fractions: this laptop's desktop scale is 110 %.
    let measure: Function = Reflect::get(&canvas, &"getBoundingClientRect".into())
        .ok()?
        .dyn_into()
        .ok()?;
    let area = measure.call0(&canvas).ok()?;
    let side = |name: &str| Reflect::get(&area, &name.into()).ok()?.as_f64();
    state.css = Size {
        width: side("width")?,
        height: side("height")?,
    };
    Some(())
}
