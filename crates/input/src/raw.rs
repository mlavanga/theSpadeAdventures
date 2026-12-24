//! What a source reports before it means anything to the game. Both sources produce these events in the order in which the
//! player caused them. Some come from the browser alone.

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
    /// Keys may have gone up without a word: none counts as held any longer.
    #[cfg_attr(not(any(target_arch = "wasm32", test)), expect(dead_code))]
    KeysLost,
    PointerDown {
        button: PointerButton,
        position: Vec2,
        /// Whether Alt is down: Alt and the primary button together turn the camera.
        alt: bool,
        ctrl: bool,
    },
    PointerMoved {
        position: Vec2,
    },
    PointerUp {
        button: PointerButton,
        position: Vec2,
    },
    /// The system took the pointer away: a drag ends here and is no click.
    #[cfg_attr(not(any(target_arch = "wasm32", test)), expect(dead_code))]
    PointerLost,
    /// A finger on a touch screen, or a pen, which does the same. `id` tells it from the others as long as it is there.
    Finger {
        id: u64,
        does: Touch,
        position: Vec2,
    },
    /// No finger is on the screen any more, also if nobody has said that it lifted.
    FingersLost,
    /// `delta` grows when the page would scroll down, as in the DOM.
    Wheel {
        delta: f32,
        unit: WheelUnit,
        pinch: bool,
    },
    FocusLost,
    /// The browser ended full screen, without the key of the game for it.
    #[cfg_attr(not(any(target_arch = "wasm32", test)), expect(dead_code))]
    FullscreenLeft,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch {
    Down,
    Moved,
    Up,
    /// The system has taken it away, for example for a gesture of its own.
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerButton {
    Primary,
    Secondary,
}
