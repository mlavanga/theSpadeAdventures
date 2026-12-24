//! The smallest game that saves, to try `web/`, the server and this crate together in a browser before the whole game runs there. It draws
//! nothing. The page speaks with it as with the real one: `window.__thespade.state()` and `command('{"save":3}')`.
//!
//! ```text
//! cargo build --profile web --target wasm32-unknown-unknown -p ts_net --example page
//! ```

fn main() {
    #[cfg(target_arch = "wasm32")]
    page::run();
    #[cfg(not(target_arch = "wasm32"))]
    println!("This one is for the browser.");
}

#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimePlugin;
    use js_sys::{Array, Function, Object, Reflect};
    use serde_json::{Value, json};
    use ts_contracts::{AppState, ContractsPlugin, Game, Options, Overwrite, SaveNow, SavedGame, Saving};
    use ts_core::{Difficulty, HeroId, Progress};
    use ts_net::NetPlugin;
    use wasm_bindgen::prelude::*;

    thread_local! {
        static APP: RefCell<App> = RefCell::new(App::new());
    }

    pub fn run() {
        APP.with_borrow_mut(|app| {
            app.add_plugins((
                TimePlugin,
                StatesPlugin,
                bevy::log::LogPlugin::default(),
                ContractsPlugin,
            ));
            app.add_plugins(NetPlugin::default());
            app.add_systems(OnEnter(AppState::Title), || send("thespade:ready"));
            app.finish();
            app.cleanup();
        });
        frame();
    }

    /// Like the engine: one step for each picture, so nothing happens while the page is hidden.
    fn frame() {
        APP.with_borrow_mut(App::update);
        if let Some(window) = web_sys::window() {
            let next = Closure::once_into_js(frame);
            let _ = window.request_animation_frame(next.unchecked_ref());
        }
    }

    fn send(name: &str) {
        let event = || -> Result<web_sys::Event, JsValue> {
            let kind: Function = Reflect::get(&js_sys::global(), &"CustomEvent".into())?.dyn_into()?;
            Reflect::construct(&kind, &Array::of2(&name.into(), &Object::new()))?.dyn_into()
        };
        if let (Some(window), Ok(event)) = (web_sys::window(), event()) {
            let _ = window.dispatch_event(&event);
        }
    }

    #[wasm_bindgen]
    pub fn state() -> String {
        APP.with_borrow(|app| {
            let world = app.world();
            json!({
                "screen": format!("{:?}", world.resource::<State<AppState>>().get()),
                "saving": format!("{:?}", world.resource::<Saving>()),
                "saved": world.resource::<SavedGame>().0,
                "options": world.resource::<Options>().0,
            })
        })
        .to_string()
    }

    /// `{"choose":level}` chooses a game in the menu, `{"enter":true}` opens the curtain, `{"level":n}` changes the game, `{"save":true}` stores it, `{"overwrite":true}` answers a conflict and
    /// `{"volume":0.5}` changes an option.
    #[wasm_bindgen]
    pub fn command(json: &str) {
        let order: Value = serde_json::from_str(json).unwrap_or_default();
        let number = |name: &str| order[name].as_u64().map(|level| level as u32);
        APP.with_borrow_mut(|app| {
            let world = app.world_mut();
            if let Some(level) = number("choose") {
                let progress = Progress::new(HeroId::Iara, Difficulty::Facile, 7);
                world.insert_resource(Game(Progress { level, ..progress }));
            }
            if order["enter"] == true {
                world.resource_mut::<NextState<AppState>>().set(AppState::InGame);
            }
            if let Some(level) = number("level") {
                world.resource_mut::<Game>().0.level = level;
            }
            if let Some(volume) = order["volume"].as_f64() {
                world.resource_mut::<Options>().0.volume = volume as f32;
            }
            if order["save"] == true {
                world.write_message(SaveNow);
            }
            if order["overwrite"] == true {
                world.write_message(Overwrite);
            }
        });
    }
}
