//! The keys that the player can change (`ts_core::Control`): which of them was pressed, and what is written on it.

use std::fmt;

use bevy::prelude::*;
use ts_core::{Control, Settings};
use ts_i18n::{Key, text};

use super::{IVORY, blank_cap, keys, strong};

/// Keys that write nothing and have a name instead.
const NAMED: [(KeyCode, Key); 7] = [
    (KeyCode::Enter, keys::ENTER),
    (KeyCode::NumpadEnter, keys::ENTER),
    (KeyCode::Tab, keys::TAB),
    (KeyCode::ShiftLeft, keys::SHIFT),
    (KeyCode::ShiftRight, keys::SHIFT),
    (KeyCode::Space, keys::SPACE),
    (KeyCode::Escape, keys::ESCAPE),
];

/// A key by the name that it has in the DOM, and so in [`Settings`]. The engine uses the same names.
struct Code(KeyCode);

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, formatter)
    }
}

/// Whether a key of this control has just gone down.
pub fn is_pressed(keys: &ButtonInput<KeyCode>, settings: &Settings, control: Control) -> bool {
    let mut pressed = keys.get_just_pressed();
    pressed.any(|key| settings.control_of(&Code(*key).to_string()) == Some(control))
}

/// What is written on the key of this control.
pub fn label(settings: &Settings, control: Control) -> String {
    let chosen = settings.keys.get(control.key()).map(|key| &key.label);
    if let Some(label) = chosen.filter(|label| !label.is_empty()) {
        return label.clone();
    }
    let wanted = settings.code_of(control);
    if let Some((_, name)) = NAMED.iter().find(|(key, _)| Code(*key).to_string() == wanted) {
        return text(*name).into_owned();
    }
    // Letters and digits stand at the end of their codes.
    let sign = wanted.chars().next_back().filter(|last| !last.is_lowercase());
    sign.map_or_else(|| wanted.to_owned(), String::from)
}

/// A picture of the key of this control.
pub fn cap_of(settings: &Settings, control: Control, size: f32) -> impl Bundle {
    (
        blank_cap(size),
        children![strong(label(settings, control), size, IVORY)],
    )
}

#[cfg(test)]
mod tests {
    use ts_core::Bound;

    use super::*;

    #[test]
    fn every_key_says_what_is_written_on_it() {
        let mut settings = Settings::default();
        let labels: Vec<_> = Control::ALL.iter().map(|control| label(&settings, *control)).collect();
        let usual = [
            "W", "S", "A", "D", "Invio", "Tab", "Maiusc", "Spazio", "1", "2", "H", "G", "M", "C", "Esc", "F",
        ];
        assert_eq!(labels, usual);
        for (control, code, written) in [
            (Control::Azione, KeyCode::Semicolon, "Ò"),
            (Control::Cura, KeyCode::Space, ""),
        ] {
            let key = Bound {
                code: format!("{code:?}"),
                label: written.into(),
            };
            settings.bind(control, key);
        }
        assert_eq!(label(&settings, Control::Azione), "Ò", "as it is on this keyboard");
        assert_eq!(label(&settings, Control::Cura), "Spazio");
        assert_eq!(label(&settings, Control::Schiva), "H", "the two have swapped");
    }
}
