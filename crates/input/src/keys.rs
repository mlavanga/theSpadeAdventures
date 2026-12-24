//! Default key bindings (plan 5.7) and which keys the page takes away from the browser. Keys are named by their place on the
//! keyboard, so the layout does not matter.

use bevy::prelude::{KeyCode, Vec2};

use super::presses::Action;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    /// Acts on the next fixed step.
    Act(Action),
    /// Runs as long as the key is down: to the right and ahead.
    Go(Vec2),
    Pause,
    Fullscreen,
    /// Nothing by itself, but the browser must not act on it.
    Nothing,
}

const AHEAD: Command = Command::Go(Vec2::Y);
const BACK: Command = Command::Go(Vec2::NEG_Y);
const LEFT: Command = Command::Go(Vec2::NEG_X);
const RIGHT: Command = Command::Go(Vec2::X);

/// The keys the game listens to, with the names of the DOM.
const KEYS: [(&str, KeyCode, Command); 23] = [
    ("Enter", KeyCode::Enter, Command::Act(Action::Main)),
    ("NumpadEnter", KeyCode::NumpadEnter, Command::Act(Action::Main)),
    ("Tab", KeyCode::Tab, Command::Act(Action::Power1)),
    ("KeyQ", KeyCode::KeyQ, Command::Act(Action::Power1)),
    ("ShiftLeft", KeyCode::ShiftLeft, Command::Act(Action::Power2)),
    ("ShiftRight", KeyCode::ShiftRight, Command::Act(Action::Power2)),
    ("KeyE", KeyCode::KeyE, Command::Act(Action::Power2)),
    ("Space", KeyCode::Space, Command::Act(Action::Dodge)),
    ("Digit1", KeyCode::Digit1, Command::Act(Action::Weapon1)),
    ("Digit2", KeyCode::Digit2, Command::Act(Action::Weapon2)),
    ("KeyW", KeyCode::KeyW, AHEAD),
    ("KeyS", KeyCode::KeyS, BACK),
    ("KeyA", KeyCode::KeyA, LEFT),
    ("KeyD", KeyCode::KeyD, RIGHT),
    ("ArrowUp", KeyCode::ArrowUp, AHEAD),
    ("ArrowDown", KeyCode::ArrowDown, BACK),
    ("ArrowLeft", KeyCode::ArrowLeft, LEFT),
    ("ArrowRight", KeyCode::ArrowRight, RIGHT),
    ("Escape", KeyCode::Escape, Command::Pause),
    ("KeyP", KeyCode::KeyP, Command::Pause),
    ("KeyF", KeyCode::KeyF, Command::Fullscreen),
    // The browser opens its menu for Alt, which turns the camera together with the pointer.
    ("AltLeft", KeyCode::AltLeft, Command::Nothing),
    ("AltRight", KeyCode::AltRight, Command::Nothing),
];

pub fn command(key: KeyCode) -> Option<Command> {
    Some(KEYS.iter().find(|(_, bound, _)| *bound == key)?.2)
}

/// The key with this DOM code, if the game listens to it.
#[cfg(any(target_arch = "wasm32", test))]
pub fn from_dom_code(code: &str) -> Option<KeyCode> {
    KEYS.iter().find(|(name, ..)| *name == code).map(|(_, key, _)| *key)
}

/// The key that the game takes from the browser when `code` goes down: its default action is prevented and it becomes an
/// input event. Everything else stays with the browser, and so does every combination with Ctrl or Meta: reload, close,
/// address bar, tabs, page zoom and developer tools keep working.
#[cfg(any(target_arch = "wasm32", test))]
pub fn taken_from_browser(code: &str, ctrl: bool, meta: bool) -> Option<KeyCode> {
    from_dom_code(code).filter(|_| !ctrl && !meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_scheme_is_the_one_of_the_plan() {
        for (keys, expected) in [
            (&[KeyCode::Enter, KeyCode::NumpadEnter][..], Command::Act(Action::Main)),
            (&[KeyCode::Tab, KeyCode::KeyQ], Command::Act(Action::Power1)),
            (
                &[KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::KeyE],
                Command::Act(Action::Power2),
            ),
            (&[KeyCode::Space], Command::Act(Action::Dodge)),
            (&[KeyCode::Digit1], Command::Act(Action::Weapon1)),
            (&[KeyCode::Digit2], Command::Act(Action::Weapon2)),
            (&[KeyCode::Escape, KeyCode::KeyP], Command::Pause),
            (&[KeyCode::KeyF], Command::Fullscreen),
            (&[KeyCode::KeyW, KeyCode::ArrowUp], Command::Go(Vec2::Y)),
            (&[KeyCode::KeyD, KeyCode::ArrowRight], Command::Go(Vec2::X)),
        ] {
            assert!(keys.iter().all(|key| command(*key) == Some(expected)), "{keys:?}");
        }
        assert_eq!(command(KeyCode::KeyG), None);
    }

    /// The engine names its keys like the DOM, so the table cannot drift apart unnoticed.
    #[test]
    fn dom_codes_lead_to_the_key_of_the_same_name() {
        for (code, key, _) in KEYS {
            assert_eq!(format!("{key:?}"), code);
            assert_eq!(taken_from_browser(code, false, false), Some(key));
        }
        assert_eq!(from_dom_code("KeyG"), None);
        assert_eq!(from_dom_code(""), None);
    }

    #[test]
    fn the_browser_keeps_its_shortcuts() {
        for code in ["F1", "F5", "F11", "F12", "Backspace", "KeyL", "Slash", "Quote"] {
            assert_eq!(taken_from_browser(code, false, false), None, "{code}");
        }
        for code in ["KeyR", "KeyW", "KeyT", "Tab", "KeyP", "KeyF", "Enter", "Digit1", "KeyA"] {
            assert_eq!(taken_from_browser(code, true, false), None, "Ctrl+{code}");
            assert_eq!(taken_from_browser(code, false, true), None, "Meta+{code}");
        }
    }
}
