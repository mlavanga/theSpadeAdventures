//! Source for the native game: the window messages of the engine, in the order in which they happened.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::window::{WindowEvent, WindowMode};
use ts_contracts::KeyHeard;
use ts_core::Control;

use super::keys;
use super::mapper::Mapper;
use super::raw::{PointerButton, RawEvent, RawInput, Touch};
use super::wheel::WheelUnit;

pub const IS_MAC: bool = cfg!(target_os = "macos");

/// Whether the player will most likely play with his fingers. What he uses first settles it.
pub const IS_FOR_FINGERS: bool = cfg!(target_os = "android");

/// While the page of the keys asks for a key, the next one only says its name. This runs before the engine reads the keys, from which the
/// menus learn of them: until that key has gone up, nobody else hears of it, however long it is held and in whatever frame it goes up.
pub fn take_answers(
    mut messages: MessageMutator<KeyboardInput>,
    mut mapper: ResMut<Mapper>,
    // Keys that were pressed as an answer, until they go up
    mut asked: Local<Vec<KeyCode>>,
) {
    for event in messages.read() {
        let key = event.key_code;
        if !event.repeat {
            // It goes up, or it goes down again, and nobody has said that it went up in between.
            asked.retain(|asked| *asked != key);
            if event.state == ButtonState::Pressed && mapper.keys.is_listening {
                mapper.hear(heard(event));
                asked.push(key);
            }
        }
        if asked.contains(&key) {
            // No event can be taken out of the queue. But a key that is not down can go up without any effect.
            event.state = ButtonState::Released;
        }
    }
}

/// The engine does not say when something happened, only in which frame somebody reads of it. If a frame takes very long, for example on a phone
/// that has much to load, a short tap must still be one: from one frame to the next the clock of this source goes on by no more than so many
/// milliseconds.
const LONGEST_FRAME: f64 = 50.0;

#[derive(Default)]
pub struct Clock {
    now: f64,
    read: f64,
}

impl Clock {
    fn tick(&mut self, now: f64) -> f64 {
        self.read += (now - self.now).min(LONGEST_FRAME);
        self.now = now;
        self.read
    }
}

pub fn read(
    mut messages: MessageReader<WindowEvent>,
    windows: Query<&Window>,
    keys: Res<ButtonInput<KeyCode>>,
    mut mapper: ResMut<Mapper>,
    mut cursor: Local<Vec2>,
    mut clock: Local<Clock>,
) {
    let at = clock.tick(super::now());
    for message in messages.read() {
        let input = match message {
            WindowEvent::KeyboardInput(event) => match event.state {
                // An answer: `take_answers` has heard it.
                ButtonState::Pressed if mapper.keys.is_listening => continue,
                ButtonState::Pressed => RawInput::KeyDown {
                    key: event.key_code,
                    repeat: event.repeat,
                },
                ButtonState::Released => RawInput::KeyUp { key: event.key_code },
            },
            WindowEvent::CursorMoved(event) => {
                *cursor = event.position;
                RawInput::PointerMoved { position: *cursor }
            }
            WindowEvent::MouseButtonInput(event) => {
                let button = match event.button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    _ => continue,
                };
                let position = *cursor;
                match event.state {
                    ButtonState::Pressed => RawInput::PointerDown {
                        button,
                        position,
                        alt: keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]),
                        ctrl: keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]),
                    },
                    ButtonState::Released => RawInput::PointerUp { button, position },
                }
            }
            WindowEvent::TouchInput(event) => RawInput::Finger {
                id: event.id,
                does: match event.phase {
                    TouchPhase::Started => Touch::Down,
                    TouchPhase::Moved => Touch::Moved,
                    TouchPhase::Ended => Touch::Up,
                    TouchPhase::Canceled => Touch::Lost,
                },
                position: event.position,
            },
            WindowEvent::MouseWheel(event) => {
                let (unit, scale) = match event.unit {
                    // Window systems count the clicks of the wheel.
                    MouseScrollUnit::Line => (WheelUnit::Notch, 1.0),
                    // Physical pixels
                    MouseScrollUnit::Pixel => {
                        let window = windows.get(event.window);
                        (WheelUnit::Pixel, window.map_or(1.0, Window::scale_factor))
                    }
                };
                RawInput::Wheel {
                    delta: -event.y / scale,
                    unit,
                    pinch: false,
                }
            }
            // A share of the magnification, where a browser reports a delta of -100 for each whole.
            WindowEvent::PinchGesture(event) if event.0.is_finite() => RawInput::Wheel {
                delta: -100.0 * event.0,
                unit: WheelUnit::Pixel,
                pinch: true,
            },
            WindowEvent::WindowFocused(event) if !event.focused => RawInput::FocusLost,
            _ => continue,
        };
        mapper.handle(RawEvent { at, input });
    }
}

fn heard(event: &KeyboardInput) -> KeyHeard {
    let code = format!("{:?}", event.key_code);
    match &event.logical_key {
        Key::Character(sign) => keys::heard(&code, sign),
        Key::Dead(Some(accent)) => keys::heard(&code, &accent.to_string()),
        _ => keys::heard(&code, ""),
    }
}

/// Works in every state of the game.
pub fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mapper: Res<Mapper>, mut windows: Query<&mut Window>) {
    let mut pressed = keys.get_just_pressed();
    if pressed.any(|key| mapper.keys.control_of(*key) == Some(Control::Schermo)) {
        for mut window in &mut windows {
            window.mode = match window.mode {
                WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
                _ => WindowMode::Windowed,
            };
        }
    }
}

/// Size of the area in which pointer positions are counted.
pub fn area(windows: &Query<&Window>) -> Option<Vec2> {
    windows.iter().next().map(Window::size)
}
