//! What a source reports before it means anything to the game. Both sources produce these events in the order in which
//! the player caused them.

use bevy::prelude::{KeyCode, Vec2};

use super::wheel::WheelUnit;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RawEvent {
    /// When it happened, in milliseconds on the clock of [`super::now`]. In the browser this is the time stamp of the DOM
    /// event, which is earlier than the frame that handles it.
    pub at: f64,
    pub input: RawInput,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RawInput {
    KeyDown {
        key: KeyCode,
        repeat: bool,
    },
    KeyUp {
        key: KeyCode,
    },
    PointerDown {
        button: PointerButton,
        position: Vec2,
        /// Whether Alt is down: Alt and the primary button together turn the camera
        alt: bool,
    },
    PointerMoved {
        position: Vec2,
    },
    PointerUp {
        button: PointerButton,
        position: Vec2,
    },
    /// The system took the pointer away: a drag ends here and is no click.
    PointerLost,
    /// `delta` grows when the page would scroll down, as in the DOM.
    Wheel {
        delta: f32,
        unit: WheelUnit,
        pinch: bool,
    },
    FocusGained,
    FocusLost,
    FullscreenEntered,
    FullscreenLeft,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerButton {
    Primary,
    Secondary,
}
