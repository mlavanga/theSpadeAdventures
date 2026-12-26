//! The browser: `web/boot.js` starts the program and listens to the two events that are sent here.

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use js_sys::{Array, Function, Object, Reflect};
use ts_contracts::CANVAS;
use ts_i18n::Language;
use wasm_bindgen::prelude::*;

const FAILED: &str = "thespade:failed";

/// Next to the bundle on the server, relative to the page.
pub fn assets() -> String {
    "assets".into()
}

pub fn window() -> Window {
    Window {
        title: crate::TITLE.into(),
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        // `ts_input` listens to the page itself and decides which keys the browser may still have.
        prevent_default_event_handling: false,
        ..default()
    }
}

/// Whatever the graphics chip offers.
pub fn graphics() -> RenderPlugin {
    RenderPlugin::default()
}

/// The language of the page. `boot.js` has chosen it: what the player had last, otherwise what the browser prefers.
pub fn language() -> Language {
    let page = || web_sys::window()?.document()?.document_element()?.get_attribute("lang");
    Language::preferred(page().as_deref())
}

/// The page writes its messages in the same language, and remembers it for the next time.
pub fn speaks(language: Language) {
    send("thespade:language", language.key());
}

/// `boot.js` has looked at the browser and its graphics card already, and has told the player if the game cannot start.
pub fn begin() -> bool {
    true
}

pub fn prepare(_: &mut App) {
    // A panic ends the program without a word to the page. The page gets the message only: the place in the source belongs to the
    // console, because it is a path of the machine that built this.
    let to_console = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        to_console(info);
        send(FAILED, info.payload_as_str().unwrap_or("panic"));
    }));
}

pub fn ready() {
    send("thespade:ready", "");
}

/// Nothing comes after the game but another page.
pub fn end(exit: AppExit) -> AppExit {
    exit
}

/// The page tells the player and offers to load the game again.
pub fn fail(message: &str, _: &mut World) {
    send(FAILED, message);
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

/// `window.__thespade.state()` of the page.
#[cfg(feature = "testhooks")]
#[wasm_bindgen]
pub fn state() -> String {
    crate::hooks::state()
}

/// `window.__thespade.command(json)` of the page.
#[cfg(feature = "testhooks")]
#[wasm_bindgen]
pub fn command(json: &str) -> String {
    crate::hooks::command(json)
}
