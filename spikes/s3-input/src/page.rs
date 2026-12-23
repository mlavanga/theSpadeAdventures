//! Counts what the game received and hands the counts to the page, which shows them and lets the tests read them
//! (`window.__thespade`, plan 6.8). It also pauses the game, as the real shell will.

use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::input::{self, Action, ActionSet, FrameInput, FrameInputReady, Mapper, PressTimes, RawEvent, StepInput};

pub struct PagePlugin;

impl Plugin for PagePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, pause.after(FrameInputReady))
            // Pausing the clock is not enough: the steps of the current frame are already due
            .add_systems(FixedUpdate, record_step.run_if(playing))
            .add_systems(Update, record_frame)
            .add_systems(Last, slow_down);
    }
}

pub fn playing(time: Res<Time<Virtual>>) -> bool {
    !time.is_paused()
}

#[derive(Default)]
struct Page {
    frames: u32,
    steps: u32,
    steps_at_last_frame: u32,
    /// Frames with no fixed step, with one, with two, and with three or more
    steps_per_frame: [u32; 4],
    paused: bool,
    /// Why the game paused by itself the last time
    interruption: Option<input::Interruption>,
    focused: bool,
    fullscreen: bool,
    /// Presses that reached a fixed step, by action
    presses: [u32; Action::ALL.len()],
    /// The same as `ButtonInput::just_pressed` counts them in the fixed step
    just_pressed: [u32; Action::ALL.len()],
    held: ActionSet,
    zoom: f32,
    orbit: Vec2,
    clicks: u32,
    last: Option<RawEvent>,
    /// Milliseconds from each key press to the fixed step that acted on it
    delays: Vec<f64>,
    resume: bool,
    /// Shortest time a frame may take, in milliseconds
    slow: f64,
}

static PAGE: LazyLock<Mutex<Page>> = LazyLock::new(Mutex::default);

fn page() -> MutexGuard<'static, Page> {
    PAGE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pause(frame: Res<FrameInput>, mut mapper: ResMut<Mapper>, mut time: ResMut<Time<Virtual>>) {
    let mut page = page();
    let resume = std::mem::take(&mut page.resume) || frame.click.is_some();
    let was_paused = time.is_paused();
    let paused = if frame.interrupted.is_some() {
        page.interruption = frame.interrupted;
        true
    } else if frame.toggle_pause {
        !was_paused
    } else {
        was_paused && !resume
    };
    if paused != was_paused {
        mapper.set_active(!paused);
        if paused { time.pause() } else { time.unpause() }
    }
    page.paused = paused;
}

fn record_step(step: Res<StepInput>, times: Res<PressTimes>, keys: Res<ButtonInput<KeyCode>>) {
    let now = input::now();
    let mut page = page();
    page.steps += 1;
    for action in step.pressed.iter() {
        page.presses[action as usize] += 1;
    }
    page.delays.extend(times.0.iter().flatten().map(|at| now - at));
    let keys_of = [
        (Action::Main, KeyCode::Enter),
        (Action::Power1, KeyCode::Tab),
        (Action::Power2, KeyCode::ShiftLeft),
        (Action::Power2, KeyCode::ShiftRight),
        (Action::Dodge, KeyCode::Space),
    ];
    for (action, key) in keys_of {
        page.just_pressed[action as usize] += u32::from(keys.just_pressed(key));
    }
}

fn record_frame(frame: Res<FrameInput>, mapper: Res<Mapper>) {
    let mut page = page();
    page.frames += 1;
    let steps = page.steps - page.steps_at_last_frame;
    page.steps_at_last_frame = page.steps;
    if !page.paused {
        page.steps_per_frame[steps.min(3) as usize] += 1;
    }
    page.focused = mapper.is_focused();
    page.fullscreen = mapper.is_fullscreen();
    page.held = mapper.held();
    page.zoom += frame.zoom;
    page.orbit += frame.orbit;
    page.clicks += u32::from(frame.click.is_some());
    page.last = mapper.last();
}

fn slow_down(mut previous: Local<f64>) {
    let slow = page().slow;
    while input::now() - *previous < slow {
        std::hint::spin_loop();
    }
    *previous = input::now();
}

/// Everything the page knows, as JSON.
pub fn state() -> String {
    let page = page();
    let by_action = |counts: [u32; Action::ALL.len()]| {
        let count = |action: Action| (name(action), counts[action as usize].into());
        Action::ALL.into_iter().map(count).collect::<Map<_, Value>>()
    };
    let last = page
        .last
        .map(|event| json!({ "event": format!("{:?}", event.input), "at": event.at }));
    let state = json!({
        "frames": page.frames,
        "steps": page.steps,
        "stepsPerFrame": page.steps_per_frame,
        "paused": page.paused,
        "interruption": page.interruption.map(|reason| format!("{reason:?}")),
        "focused": page.focused,
        "fullscreen": page.fullscreen,
        "presses": by_action(page.presses),
        "justPressed": by_action(page.just_pressed),
        "held": page.held.iter().map(name).collect::<Vec<_>>(),
        "zoom": page.zoom,
        "orbit": page.orbit.to_array(),
        "clicks": page.clicks,
        "last": last,
        "delay": summary(&page.delays),
    });
    state.to_string()
}

fn name(action: Action) -> String {
    format!("{action:?}").to_lowercase()
}

fn summary(delays: &[f64]) -> Value {
    let mut sorted = delays.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |share: f64| sorted.get(((sorted.len() as f64 * share) as usize).min(sorted.len().saturating_sub(1)));
    json!({ "count": sorted.len(), "median": at(0.5), "p95": at(0.95), "max": at(1.0) })
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Command {
    /// Starts counting from zero
    Reset,
    /// Continues a paused game
    Resume,
    /// Makes every frame take at least this long, to see several fixed steps in a frame
    Slow { ms: f64 },
}

/// Carries out a command such as `{"op":"slow","ms":40}`.
pub fn command(json: &str) -> Result<(), String> {
    let command = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut page = page();
    match command {
        Command::Reset => {
            *page = Page {
                steps_at_last_frame: 0,
                paused: page.paused,
                focused: page.focused,
                fullscreen: page.fullscreen,
                slow: page.slow,
                ..Page::default()
            };
        }
        Command::Resume => page.resume = true,
        Command::Slow { ms } => page.slow = ms,
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
mod exports {
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    pub fn state() -> String {
        super::state()
    }

    #[wasm_bindgen]
    pub fn command(json: &str) -> Result<(), String> {
        super::command(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_of_the_delays_takes_the_middle_and_the_largest() {
        let expected = json!({ "count": 5, "median": 3.0, "p95": 9.0, "max": 9.0 });
        assert_eq!(summary(&[9.0, 1.0, 3.0, 2.0, 4.0]), expected);
        let nothing = json!({ "count": 0, "median": null, "p95": null, "max": null });
        assert_eq!(summary(&[]), nothing);
    }

    #[test]
    fn commands_are_checked() {
        assert!(command(r#"{"op":"slow","ms":0}"#).is_ok());
        assert!(command(r#"{"op":"slow"}"#).is_err());
        assert!(command(r#"{"op":"jump"}"#).is_err());
    }
}
