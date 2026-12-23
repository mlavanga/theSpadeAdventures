//! The door to the outside (plan section 6.8): state and commands for the page in the browser, switches, result file and
//! screenshot natively. Both hand out the same JSON.

#[cfg(target_arch = "wasm32")]
pub use browser::*;
#[cfg(not(target_arch = "wasm32"))]
pub use native::*;

#[cfg(target_arch = "wasm32")]
mod browser {
    use crate::{config::Config, run::Phase};
    use bevy::prelude::*;
    use std::{collections::BTreeMap, sync::Mutex};
    use wasm_bindgen::prelude::*;

    static STATE: Mutex<String> = Mutex::new(String::new());
    static COMMANDS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

    /// The last published state as JSON.
    #[wasm_bindgen]
    pub fn state() -> String {
        STATE.lock().map(|state| state.clone()).unwrap_or_default()
    }

    /// Changes switches of the running app, for example `{"scale": 0.8, "freeze": 5}`.
    #[wasm_bindgen]
    pub fn command(json: &str) -> Result<(), String> {
        let values: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(json).map_err(|error| error.to_string())?;
        let mut commands = COMMANDS.lock().map_err(|error| error.to_string())?;
        for (name, value) in values {
            if !["scale", "freeze", "sweep"].contains(&name.as_str()) {
                return Err(format!("{name} needs a reload"));
            }
            let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
            Config::default().set(&name, &value)?;
            commands.push((name, value));
        }
        Ok(())
    }

    pub fn read_config() -> Result<Config, String> {
        let window = web_sys::window().ok_or("no window")?;
        Config::from_query(&window.location().search().unwrap_or_default())
    }

    /// The page shows the message, and scripts that wait for it see the failure at once.
    pub fn refuse(error: &str) {
        panic!("{error}");
    }

    pub fn plugin(app: &mut App) {
        app.add_systems(First, |mut config: ResMut<Config>| {
            let Ok(mut commands) = COMMANDS.lock() else {
                return;
            };
            for (name, value) in commands.drain(..) {
                if let Err(error) = config.set(&name, &value) {
                    error!("{error}");
                }
            }
        });
    }

    pub fn publish(phase: Phase, is_new: bool, json: String) {
        if let Ok(mut state) = STATE.lock() {
            *state = json;
        }
        if is_new && let Err(error) = tell_page(phase) {
            error!("the page did not take the phase {phase:?}: {error:?}");
        }
    }

    /// Calls `window.__onPhase(name)`.
    fn tell_page(phase: Phase) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("no window")?;
        let listener: js_sys::Function = js_sys::Reflect::get(&window, &"__onPhase".into())?.dyn_into()?;
        let name = format!("{phase:?}").to_lowercase();
        listener.call1(&JsValue::NULL, &name.into()).map(drop)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use crate::{config::Config, run::Phase};
    use bevy::{
        prelude::*,
        render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    };
    use std::sync::Mutex;

    static RESULT: Mutex<Option<String>> = Mutex::new(None);

    pub fn read_config() -> Result<Config, String> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        Config::from_args(args.iter().map(String::as_str))
    }

    pub fn refuse(error: &str) {
        eprintln!("{error}");
    }

    pub fn plugin(app: &mut App) {
        app.add_systems(Last, finish.after(crate::run::publish));
    }

    pub fn publish(phase: Phase, is_new: bool, json: String) {
        if phase == Phase::Done
            && is_new
            && let Ok(mut result) = RESULT.lock()
        {
            *result = Some(json);
        }
    }

    /// Once the run is over: result file, then screenshot, then exit.
    fn finish(config: Res<Config>, mut commands: Commands, mut exit: MessageWriter<AppExit>) {
        let Some(result) = RESULT.lock().ok().and_then(|mut result| result.take()) else {
            return;
        };
        match &config.out {
            Some(path) => {
                if let Err(error) = std::fs::write(path, result) {
                    error!("cannot write {path}: {error}");
                    exit.write(AppExit::error());
                    return;
                }
            }
            None => println!("{result}"),
        }
        let wants_exit = config.exit;
        if let Some(path) = &config.shot {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path.clone()))
                .observe(move |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                    if wants_exit {
                        exit.write(AppExit::Success);
                    }
                });
        } else if wants_exit {
            exit.write(AppExit::Success);
        }
    }
}
