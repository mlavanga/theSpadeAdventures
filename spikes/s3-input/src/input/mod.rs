//! Player input: from keys, wheel and pointer to what the game reads.
//!
//! ```text
//! dom (browser)    ┐              ┌ FrameInput, every frame: camera, pause, full screen
//!                  ├ RawEvent ─ Mapper
//! engine (native)  ┘              └ StepInput, every fixed step: actions
//! ```
//!
//! A source does nothing but translate events of its platform into [`RawEvent`]. What they mean is decided once, in
//! [`Mapper`], which knows neither the browser nor the engine's window and is tested without them.

use bevy::input::InputSystems;
use bevy::prelude::*;

#[cfg(target_arch = "wasm32")]
pub mod dom;
pub mod engine;
pub mod keys;
mod mapper;
mod pointer;
mod presses;
mod raw;
mod wheel;

pub use mapper::{FrameInput, Interruption, Mapper};
pub use pointer::PointerTuning;
pub use presses::{Action, ActionSet, StepInput};
pub use raw::{PointerButton, RawEvent, RawInput};
pub use wheel::{WheelTuning, WheelUnit};

/// Where raw events come from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// The window messages of the engine: the native game, and the browser for comparison
    Engine,
    /// Own listeners on the page around the canvas that this CSS selector finds
    #[cfg(target_arch = "wasm32")]
    Dom { canvas: &'static str },
}

/// Fills [`FrameInput`] in `PreUpdate` and [`StepInput`] in `FixedFirst`.
pub struct InputPlugin(pub Source);

/// `FrameInput` is up to date after this set.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct FrameInputReady;

/// When the presses in [`StepInput`] happened. This is for measuring the delay; game rules must not read a clock.
#[derive(Resource, Default)]
pub struct PressTimes(pub [Option<f64>; Action::ALL.len()]);

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mapper>()
            .init_resource::<FrameInput>()
            .init_resource::<StepInput>()
            .init_resource::<PressTimes>()
            .add_systems(PreUpdate, publish_frame.in_set(FrameInputReady))
            .add_systems(FixedFirst, publish_step);
        match self.0 {
            Source::Engine => {
                app.add_systems(
                    PreUpdate,
                    (
                        engine::read.after(InputSystems).before(FrameInputReady),
                        engine::toggle_fullscreen.after(FrameInputReady),
                    ),
                );
            }
            #[cfg(target_arch = "wasm32")]
            Source::Dom { canvas } => {
                if let Err(error) = dom::listen(canvas) {
                    error!("the page takes no input: {error:?}");
                }
                app.add_systems(
                    PreUpdate,
                    (
                        dom::read.before(FrameInputReady),
                        dom::toggle_fullscreen.after(FrameInputReady),
                    ),
                );
            }
        }
    }
}

fn publish_frame(mut mapper: ResMut<Mapper>, mut frame: ResMut<FrameInput>) {
    *frame = mapper.take_frame();
}

fn publish_step(mut mapper: ResMut<Mapper>, mut step: ResMut<StepInput>, mut times: ResMut<PressTimes>) {
    (*step, times.0) = mapper.take_step();
}

/// Milliseconds on the clock of [`RawEvent::at`].
#[cfg(target_arch = "wasm32")]
pub fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |clock| clock.now())
}

/// Milliseconds on the clock of [`RawEvent::at`].
#[cfg(not(target_arch = "wasm32"))]
pub fn now() -> f64 {
    static START: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
    START.elapsed().as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::WindowEvent;

    use super::*;

    const PRESSES: u32 = 50;

    /// Fixed steps that saw a press of Enter
    #[derive(Resource, Default)]
    struct Seen {
        in_step_input: u32,
        in_button_input: u32,
    }

    fn look(step: Res<StepInput>, keys: Res<ButtonInput<KeyCode>>, mut seen: ResMut<Seen>) {
        seen.in_step_input += u32::from(step.pressed.contains(Action::Main));
        seen.in_button_input += u32::from(keys.just_pressed(KeyCode::Enter));
    }

    /// Runs the real fixed-step loop of the engine with frames of this length. In some frames Enter goes down and up.
    fn presses_seen(frame: Duration) -> Seen {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::input::InputPlugin, InputPlugin(Source::Engine)))
            .add_message::<WindowEvent>()
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
            .init_resource::<Seen>()
            .add_systems(FixedUpdate, look);
        for _ in 0..PRESSES {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                let event = KeyboardInput {
                    key_code: KeyCode::Enter,
                    logical_key: Key::Enter,
                    state,
                    text: None,
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                };
                app.world_mut().write_message(event.clone());
                app.world_mut().write_message(WindowEvent::KeyboardInput(event));
            }
            for _ in 0..7 {
                app.update();
            }
        }
        app.world_mut().remove_resource::<Seen>().unwrap()
    }

    #[test]
    fn a_press_and_release_inside_one_frame_reaches_exactly_one_step_at_any_frame_rate() {
        for milliseconds in [4, 7, 16, 17, 25, 40, 100] {
            let seen = presses_seen(Duration::from_millis(milliseconds));
            assert_eq!(seen.in_step_input, PRESSES, "{milliseconds} ms per frame");
        }
    }

    /// The reason for the press queue. If this fails one day, the engine has learned to do it itself.
    #[test]
    fn just_pressed_in_a_fixed_step_misses_presses_or_counts_them_twice() {
        assert!(presses_seen(Duration::from_millis(4)).in_button_input < PRESSES / 2);
        assert!(presses_seen(Duration::from_millis(40)).in_button_input > PRESSES * 2);
    }
}
