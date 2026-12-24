//! Source for the native game: the window messages of the engine, in the order in which they happened.

use bevy::input::ButtonState;
use bevy::input::mouse::MouseScrollUnit;
use bevy::prelude::*;
use bevy::window::{WindowEvent, WindowMode};

use super::keys::{self, Command};
use super::mapper::Mapper;
use super::raw::{PointerButton, RawEvent, RawInput};
use super::wheel::WheelUnit;

pub const IS_MAC: bool = cfg!(target_os = "macos");

pub fn read(
    mut messages: MessageReader<WindowEvent>,
    windows: Query<&Window>,
    keys: Res<ButtonInput<KeyCode>>,
    mut mapper: ResMut<Mapper>,
    mut cursor: Local<Vec2>,
) {
    let at = super::now();
    for message in messages.read() {
        let input = match message {
            WindowEvent::KeyboardInput(event) => match event.state {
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

/// Works in every state of the game.
pub fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut windows: Query<&mut Window>) {
    let mut pressed = keys.get_just_pressed();
    if pressed.any(|key| keys::command(*key) == Some(Command::Fullscreen)) {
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
