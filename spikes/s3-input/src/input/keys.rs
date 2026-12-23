//! Default key bindings (plan 5.7) and which keys the page takes away from the browser.

use bevy::prelude::KeyCode;

use super::presses::Action;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    /// Acts on the next fixed step
    Act(Action),
    Pause,
    Fullscreen,
}

/// The keys the game listens to. `code` is the DOM name of the physical key, so the layout of the keyboard does not
/// matter. Alt has no command of its own; it is here because the browser must not open its menu while the camera turns.
const KEYS: [(&str, KeyCode, Option<Command>); 11] = [
    ("Enter", KeyCode::Enter, Some(Command::Act(Action::Main))),
    ("NumpadEnter", KeyCode::NumpadEnter, Some(Command::Act(Action::Main))),
    ("Tab", KeyCode::Tab, Some(Command::Act(Action::Power1))),
    ("ShiftLeft", KeyCode::ShiftLeft, Some(Command::Act(Action::Power2))),
    ("ShiftRight", KeyCode::ShiftRight, Some(Command::Act(Action::Power2))),
    ("Space", KeyCode::Space, Some(Command::Act(Action::Dodge))),
    ("Escape", KeyCode::Escape, Some(Command::Pause)),
    ("KeyP", KeyCode::KeyP, Some(Command::Pause)),
    ("KeyF", KeyCode::KeyF, Some(Command::Fullscreen)),
    ("AltLeft", KeyCode::AltLeft, None),
    ("AltRight", KeyCode::AltRight, None),
];

pub fn command(key: KeyCode) -> Option<Command> {
    KEYS.iter().find(|(_, bound, _)| *bound == key)?.2
}

/// The key with this DOM code, if the game listens to it.
pub fn from_dom_code(code: &str) -> Option<KeyCode> {
    KEYS.iter().find(|(name, ..)| *name == code).map(|(_, key, _)| *key)
}

/// The key that the game takes from the browser when `code` goes down: its default action is prevented and it becomes an
/// input event. Everything else stays with the browser, and so does every combination with Ctrl or Meta: reload, close,
/// address bar, tabs, page zoom and developer tools keep working.
pub fn taken_from_browser(code: &str, ctrl: bool, meta: bool) -> Option<KeyCode> {
    from_dom_code(code).filter(|_| !ctrl && !meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_scheme_is_the_one_of_the_plan() {
        let scheme = [
            (KeyCode::Enter, Command::Act(Action::Main)),
            (KeyCode::NumpadEnter, Command::Act(Action::Main)),
            (KeyCode::Tab, Command::Act(Action::Power1)),
            (KeyCode::ShiftLeft, Command::Act(Action::Power2)),
            (KeyCode::ShiftRight, Command::Act(Action::Power2)),
            (KeyCode::Space, Command::Act(Action::Dodge)),
            (KeyCode::Escape, Command::Pause),
            (KeyCode::KeyP, Command::Pause),
            (KeyCode::KeyF, Command::Fullscreen),
        ];
        for (key, expected) in scheme {
            assert_eq!(command(key), Some(expected));
        }
        assert_eq!(command(KeyCode::KeyQ), None);
        assert_eq!(command(KeyCode::AltLeft), None);
    }

    /// The engine names its keys like the DOM, so the table cannot drift apart unnoticed.
    #[test]
    fn dom_codes_lead_to_the_key_of_the_same_name() {
        for (code, key, _) in KEYS {
            assert_eq!(format!("{key:?}"), code);
            assert_eq!(from_dom_code(code), Some(key));
        }
        assert_eq!(from_dom_code("KeyQ"), None);
        assert_eq!(from_dom_code(""), None);
    }

    #[test]
    fn the_game_takes_its_own_keys() {
        for (code, key, _) in KEYS {
            assert_eq!(taken_from_browser(code, false, false), Some(key));
        }
    }

    #[test]
    fn the_browser_keeps_its_shortcuts() {
        for code in [
            "F1",
            "F3",
            "F5",
            "F6",
            "F7",
            "F11",
            "F12",
            "ArrowLeft",
            "Backspace",
            "KeyL",
            "Slash",
            "Quote",
        ] {
            assert_eq!(taken_from_browser(code, false, false), None, "{code}");
        }
        for code in [
            "KeyR", "KeyW", "KeyT", "KeyL", "Tab", "KeyP", "KeyF", "Enter", "Digit0", "Equal", "Minus",
        ] {
            assert_eq!(taken_from_browser(code, true, false), None, "Ctrl+{code}");
            assert_eq!(taken_from_browser(code, false, true), None, "Meta+{code}");
        }
    }
}
