//! The keys that the player can change (`ts_core::Control`): which of them was pressed, and what is written on it.

use std::fmt;

use bevy::prelude::*;
use ts_core::{Control, Settings};
use ts_i18n::{Key, Value, key, text};

use super::{IVORY, blank_cap, keys, strong};

/// Keys that write nothing and have a name instead.
const NAMED: [(KeyCode, Key); 18] = [
    (KeyCode::Enter, keys::ENTER),
    (KeyCode::NumpadEnter, keys::ENTER),
    (KeyCode::Tab, keys::TAB),
    (KeyCode::ShiftLeft, keys::SHIFT),
    (KeyCode::ShiftRight, keys::SHIFT),
    (KeyCode::Space, keys::SPACE),
    (KeyCode::Escape, keys::ESCAPE),
    (KeyCode::ArrowUp, key!("tasto-freccia-su")),
    (KeyCode::ArrowDown, key!("tasto-freccia-giu")),
    (KeyCode::ArrowLeft, key!("tasto-freccia-sinistra")),
    (KeyCode::ArrowRight, key!("tasto-freccia-destra")),
    (KeyCode::Backspace, key!("tasto-backspace")),
    (KeyCode::Delete, key!("tasto-canc")),
    (KeyCode::Insert, key!("tasto-ins")),
    (KeyCode::Home, key!("tasto-inizio")),
    (KeyCode::End, key!("tasto-fine")),
    (KeyCode::PageUp, key!("tasto-pagina-su")),
    (KeyCode::PageDown, key!("tasto-pagina-giu")),
];

/// A key by the name that it has in the DOM, and so in [`Settings`]. The engine uses the same names.
struct Code(KeyCode);

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, formatter)
    }
}

/// Whether this is the name of a key.
pub fn is_named(key: KeyCode, code: &str) -> bool {
    Code(key).to_string() == code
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
    written_on(settings.code_of(control))
}

/// What is written on all the keys that do this: first on the one that can be changed, then on those that everybody has, as long as nobody
/// needs them elsewhere.
pub fn labels(settings: &Settings, control: Control) -> Vec<String> {
    let mut labels = vec![label(settings, control)];
    let usual = control.usual();
    for code in &usual[1..] {
        let label = written_on(code);
        // There are two of some keys. As soon as one of them does something else, a page with their name would lead to the wrong one.
        let mut alike = usual.iter().filter(|other| written_on(other) == label);
        if alike.all(|code| settings.control_of(code) == Some(control)) && !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels
}

/// The keys of all controls for a text that names one of them, as in "premi { $azione }".
pub fn values(settings: &Settings) -> Vec<(&'static str, Value<'static>)> {
    let all = Control::ALL.iter();
    all.map(|control| (control.key(), label(settings, *control).into()))
        .collect()
}

/// The name of a key without knowing the keyboard that it belongs to.
fn written_on(code: &str) -> String {
    if let Some((_, name)) = NAMED.iter().find(|(key, _)| is_named(*key, code)) {
        return text(*name).into_owned();
    }
    // Letters and digits stand at the end of their codes.
    let sign = code.chars().next_back().filter(|last| !last.is_lowercase());
    sign.map_or_else(|| code.to_owned(), String::from)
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
            "W", "S", "A", "D", "Invio", "Tab", "Maiusc", "Spazio", "1", "2", "H", "G", "M", "C", "P", "F",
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

    #[test]
    fn every_key_that_does_something_is_named_once() {
        let mut settings = Settings::default();
        let bind = |settings: &mut Settings, control, code: &str| {
            let key = Bound {
                code: code.into(),
                label: String::new(),
            };
            settings.bind(control, key);
        };
        assert_eq!(
            labels(&settings, Control::PotereDue),
            ["Maiusc", "E"],
            "there are two of the first"
        );
        assert_eq!(labels(&settings, Control::Azione), ["Invio"]);
        assert_eq!(labels(&settings, Control::Pausa), ["P", "Esc"]);
        bind(&mut settings, Control::Cura, "KeyE");
        assert_eq!(
            labels(&settings, Control::PotereDue),
            ["Maiusc"],
            "somebody else needs it"
        );
        bind(&mut settings, Control::Cura, "ArrowUp");
        assert_eq!(labels(&settings, Control::Cura), ["Freccia su"]);
        assert_eq!(labels(&settings, Control::Avanti), ["W"]);
        assert_eq!(labels(&settings, Control::PotereDue), ["Maiusc", "E"]);
        // Enter on the number pad and Shift on the right still do it, but nobody would look there.
        bind(&mut settings, Control::Azione, "KeyJ");
        bind(&mut settings, Control::PotereDue, "KeyU");
        assert_eq!(labels(&settings, Control::Azione), ["J"]);
        assert_eq!(labels(&settings, Control::PotereDue), ["U", "E"]);
    }

    /// `ts_input` offers these for a control, and they write nothing.
    #[test]
    fn a_key_that_writes_nothing_has_a_name() {
        for code in "ArrowUp ArrowDown ArrowLeft ArrowRight Enter Space Tab ShiftLeft ShiftRight Backspace Delete Insert Home End PageUp \
                     PageDown NumpadEnter"
            .split_whitespace()
        {
            assert!(NAMED.iter().any(|(key, _)| is_named(*key, code)), "{code}");
        }
    }
}
