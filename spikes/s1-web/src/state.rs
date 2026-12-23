//! What `state()` answers in the browser and what the native program writes to a file: the same JSON (plan section 6.8).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::effects::Effects;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub ready: bool,
    /// `gl` or `gpu` in the browser, `native` otherwise.
    pub bundle: &'static str,
    pub frames: u32,
    /// The graphics interface the engine really uses, with the engine's name for it.
    pub backend: String,
    pub adapter: Adapter,
    /// How the engine prepares and batches meshes: `none` (on the processor), `preprocessing-only` or `culling`.
    pub batching: &'static str,
    pub limits: Limits,
    /// Pixels of the canvas element, or of the native window.
    pub canvas: Size<u32>,
    /// The same area in CSS pixels, or in logical pixels.
    pub css: Size<f64>,
    pub dpr: f64,
    /// Pixels the engine believes it draws. Equal to `canvas` when nothing stretches the picture.
    pub engine_size: Size<u32>,
    /// The requested list in its canonical form.
    pub fx: String,
    pub effects: BTreeMap<&'static str, EffectState>,
    /// Names of the effects that the renderer has really prepared.
    pub active: Vec<&'static str>,
    pub cascades: Cascades,
    pub pipelines: Pipelines,
    /// The error that stopped the renderer.
    pub error: Option<String>,
    /// Warnings and errors of the engine, and what its renderer said about the device.
    pub log: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adapter {
    pub name: String,
    pub device_type: String,
    pub driver: String,
    pub driver_info: String,
}

/// The limits that decide which effects exist.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub storage_textures_per_stage: u32,
    pub storage_buffers_per_stage: u32,
    pub compute_workgroup_size_x: u32,
    pub texture_dimension_2d: u32,
    pub texture_array_layers: u32,
    pub sampled_textures_per_stage: u32,
    pub bind_groups: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Size<T> {
    pub width: T,
    pub height: T,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EffectState {
    pub requested: bool,
    /// Requested, and the renderer holds what the effect needs.
    pub active: bool,
    /// Compiled pipelines that belong to the effect.
    pub pipelines: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Cascades {
    pub requested: usize,
    /// Shadow views of the sun that the renderer draws.
    pub active: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Pipelines {
    pub ready: usize,
    pub waiting: usize,
    pub failed: Vec<String>,
}

/// One program has one state. The render world writes it, the browser's exports and the native driver read it.
pub static SHARED: Shared = Shared {
    frames: AtomicU32::new(0),
    ready: AtomicBool::new(false),
    state: Mutex::new(None),
    command: Mutex::new(None),
};

pub struct Shared {
    frames: AtomicU32,
    ready: AtomicBool,
    state: Mutex<Option<State>>,
    command: Mutex<Option<Effects>>,
}

impl Shared {
    pub fn count_frame(&self) {
        self.frames.fetch_add(1, Ordering::Relaxed);
    }

    pub fn frames(&self) -> u32 {
        self.frames.load(Ordering::Relaxed)
    }

    pub fn set_ready(&self) {
        self.ready.store(true, Ordering::Relaxed);
    }

    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Relaxed)
    }

    /// Nothing may be logged inside `change`: the log recorder edits the state too.
    pub fn edit<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        change(lock(&self.state).get_or_insert_default())
    }

    /// The last known state with the current number of frames.
    pub fn snapshot(&self) -> State {
        let mut state = lock(&self.state).clone().unwrap_or_default();
        state.ready = self.is_ready();
        state.frames = self.frames();
        state
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn request(&self, effects: Effects) {
        *lock(&self.command) = Some(effects);
    }

    pub fn take_request(&self) -> Option<Effects> {
        lock(&self.command).take()
    }
}

/// A panic elsewhere must not hide the state: it is what explains the panic.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a `command(json)` asks for. The only command of this spike is `{"fx": "<list>"}`. A native run has no page to
/// send commands from.
#[cfg(any(test, target_arch = "wasm32"))]
pub fn read_command(json: &str) -> Result<Effects, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let list = value.get("fx").and_then(|list| list.as_str());
    list.ok_or("the only command is {\"fx\": \"<list of effects>\"}")?
        .parse()
        .map_err(|error: crate::effects::EffectsError| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_has_every_field_the_brief_names() {
        let state = State {
            bundle: "gl",
            backend: "Gl".into(),
            effects: [("fxaa", EffectState::default())].into(),
            ..State::default()
        };
        let json = serde_json::to_value(&state).unwrap();
        for (pointer, what) in [
            ("/backend", "backend"),
            ("/adapter/name", "adapter name"),
            ("/canvas/width", "canvas size"),
            ("/css/height", "CSS size"),
            ("/dpr", "DPR"),
            ("/frames", "frames drawn"),
            ("/batching", "mesh batching mode"),
            ("/active", "active effects"),
            ("/effects/fxaa/active", "state of one effect"),
            ("/cascades/active", "cascade count"),
            ("/limits/storageTexturesPerStage", "limits"),
            ("/engineSize/width", "size the engine draws"),
            ("/ready", "ready"),
            ("/log", "engine messages"),
        ] {
            assert!(json.pointer(pointer).is_some(), "{what} is missing at {pointer}");
        }
    }

    #[test]
    fn a_snapshot_has_the_current_frame_count_even_before_the_first_report() {
        let shared = Shared {
            frames: AtomicU32::new(0),
            ready: AtomicBool::new(false),
            state: Mutex::new(None),
            command: Mutex::new(None),
        };
        assert_eq!(shared.snapshot(), State::default());
        shared.edit(|state| state.backend = "Gl".into());
        shared.count_frame();
        shared.count_frame();
        shared.set_ready();
        let state = shared.snapshot();
        assert_eq!((state.frames, state.ready, state.backend.as_str()), (2, true, "Gl"));
    }

    #[test]
    fn a_command_is_handed_over_once() {
        let shared = Shared {
            frames: AtomicU32::new(0),
            ready: AtomicBool::new(false),
            state: Mutex::new(None),
            command: Mutex::new(None),
        };
        shared.request(Effects::NONE);
        assert_eq!(shared.take_request(), Some(Effects::NONE));
        assert_eq!(shared.take_request(), None);
    }

    #[test]
    fn a_command_names_the_effects_and_a_wrong_one_is_explained() {
        assert_eq!(
            read_command(r#"{"fx": "shadows:2,taa"}"#).unwrap().to_string(),
            "shadows:2,taa"
        );
        assert!(read_command(r#"{"fx": "sparkles"}"#).unwrap_err().contains("sparkles"));
        assert!(read_command(r#"{"jump": true}"#).unwrap_err().contains("fx"));
        assert!(read_command("{").is_err());
    }
}
