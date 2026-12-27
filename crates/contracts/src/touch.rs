//! Playing with the fingers, on a phone or a tablet, in the browser and in the app (`docs/design/touch-and-android.md`).

use bevy::prelude::*;
use ts_core::Control;

/// This is the app for a phone or a tablet. Its owner plays with his fingers, it always fills the screen, and the system may put it out of sight at
/// any moment. A browser on such a device finds that out by itself.
pub const IS_HANDHELD: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// What the player plays with; whatever was used last counts. Written by `ts_input`. The display, the hints and the pages show keys or
/// things to touch.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Means {
    #[default]
    Keys,
    Touch,
}

/// This part of the display does for a finger what the key of this control does. `ts_hud` puts it on its buttons, `ts_input` finds the
/// finger on them.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pad(pub Control);

/// What the fingers hold down, for the display. Written by `ts_input`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Fingers {
    /// The stick for running: its middle, and where the thumb is. Logical pixels of the window.
    pub stick: Option<[Vec2; 2]>,
    /// Every [`Pad`] with a finger on it.
    pub pads: Vec<Control>,
}

/// The display on phones and tablets is made for a screen of this size, in logical pixels, and grows with larger ones. `ts_ui` sets the
/// scale while the game runs.
pub const TOUCH_DESIGN: Vec2 = Vec2::new(900.0, 420.0);
