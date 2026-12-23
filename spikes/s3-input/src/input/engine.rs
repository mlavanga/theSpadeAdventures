//! Source for the native game: the window messages of the engine, in the order in which they happened.
//!
//! It also runs in the browser, to compare. There it falls short of [`super::dom`]: winit reports neither the end of full
//! screen nor whether a wheel event is a pinch, and no message says when the event happened.

use bevy::input::ButtonState;
use bevy::input::mouse::MouseScrollUnit;
use bevy::prelude::*;
use bevy::window::{WindowEvent, WindowMode};

use super::{FrameInput, Mapper, PointerButton, RawEvent, RawInput, WheelUnit};

/// Native window systems count the clicks of the wheel, browsers lines of text.
const LINE: WheelUnit = if cfg!(target_arch = "wasm32") {
    WheelUnit::Line
} else {
    WheelUnit::Notch
};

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
                    },
                    ButtonState::Released => RawInput::PointerUp { button, position },
                }
            }
            WindowEvent::MouseWheel(event) => {
                let (unit, scale) = match event.unit {
                    MouseScrollUnit::Line => (LINE, 1.0),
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
            WindowEvent::WindowFocused(event) if event.focused => RawInput::FocusGained,
            WindowEvent::WindowFocused(_) => RawInput::FocusLost,
            _ => continue,
        };
        mapper.handle(RawEvent { at, input });
    }
}

pub fn toggle_fullscreen(frame: Res<FrameInput>, mut window: Single<&mut Window>) {
    if frame.toggle_fullscreen {
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}
