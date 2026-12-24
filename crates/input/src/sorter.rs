//! Who gets a key that is pressed on the page: the browser, the game, or the page of the keys that asks for one. The browser does not wait
//! for the next frame, so this is decided right when a key goes down. `dom` only does what is said here.

use bevy::prelude::KeyCode;

use super::keys::{self, Keys};

/// Who acts on a key that goes down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Owner {
    /// It does what it does on every page. The engine hears it as well, for the menus.
    Browser,
    /// It does what it does on every page, and nothing else.
    BrowserAlone,
    /// It becomes an input event, and the engine hears it as well.
    Game(KeyCode),
    /// It only says its name.
    Listener,
    Nobody,
}

impl Owner {
    /// Whether the default action of the key is prevented.
    pub fn is_kept_from_browser(self) -> bool {
        !matches!(self, Self::Browser | Self::BrowserAlone)
    }

    /// Whether the event stops before it reaches the engine, whose keys the menus read.
    pub fn is_kept_from_engine(self) -> bool {
        !matches!(self, Self::Browser | Self::Game(_))
    }
}

/// A key that goes down on the page, or that is held and repeats itself.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stroke<'a> {
    pub code: &'a str,
    pub is_repeated: bool,
    pub ctrl: bool,
    pub meta: bool,
}

#[derive(Default)]
pub struct Sorter {
    pub keys: Keys,
    /// Keys that mean nothing until they go up, because what they had to say is said. The engine never heard that they went down, and it
    /// would take a repetition for a press.
    silent: Vec<String>,
}

impl Sorter {
    /// Every combination with Ctrl or Meta stays with the browser: reload, close, address bar, tabs, page zoom and developer tools keep
    /// working. So does every key that nobody uses.
    pub fn key_down(&mut self, key: Stroke) -> Owner {
        if !key.is_repeated {
            // Nobody has said that it went up in between.
            self.silent.retain(|silent| silent != key.code);
        } else if self.silent.iter().any(|silent| silent == key.code) {
            return Owner::Nobody;
        }
        // Ctrl itself goes down with Ctrl.
        let is_modifier = ["Control", "Meta"].iter().any(|name| key.code.starts_with(name));
        let is_shortcut = (key.ctrl || key.meta) && !is_modifier;
        match self.keys.is_listening {
            true if is_shortcut => Owner::BrowserAlone,
            // It went down before anybody asked: the Enter that has opened the question.
            true if key.is_repeated => Owner::Nobody,
            true => {
                self.silence(key.code);
                Owner::Listener
            }
            false if is_shortcut => Owner::Browser,
            false => self.used(key.code).map_or(Owner::Browser, Owner::Game),
        }
    }

    /// Nobody hears of this key until it has gone up.
    pub fn silence(&mut self, code: &str) {
        if !self.silent.iter().any(|silent| silent == code) {
            self.silent.push(code.into());
        }
    }

    /// Whether a key that goes up is kept from the browser. The game and the engine hear of it in any case, and whatever modifiers are down
    /// by now: a release that gets lost leaves the key held.
    pub fn key_up(&mut self, code: &str) -> bool {
        let count = self.silent.len();
        self.silent.retain(|silent| silent != code);
        self.silent.len() < count || self.used(code).is_some()
    }

    fn used(&self, code: &str) -> Option<KeyCode> {
        keys::from_dom_code(code).filter(|key| self.keys.is_used(*key))
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::default;
    use ts_core::{Bound, Control, Settings};

    use super::*;

    fn sorter(settings: &Settings, is_listening: bool) -> Sorter {
        Sorter {
            keys: Keys::new(settings, is_listening),
            ..Sorter::default()
        }
    }

    fn after(control: Control, code: &str) -> Settings {
        let mut settings = Settings::default();
        let (code, label) = (code.into(), String::new());
        settings.bind(control, Bound { code, label });
        settings
    }

    fn down(sorter: &mut Sorter, code: &str) -> Owner {
        let owner = sorter.key_down(Stroke { code, ..default() });
        sorter.key_up(code);
        owner
    }

    #[test]
    fn the_page_takes_the_keys_of_the_game_and_leaves_all_others() {
        let mut sorter = Sorter::default();
        for code in Control::ALL.iter().flat_map(|control| control.usual()) {
            let key = keys::from_dom_code(code).expect("a known key");
            assert_eq!(down(&mut sorter, code), Owner::Game(key));
        }
        // The browser would open its menu, and Alt turns the camera.
        assert_eq!(down(&mut sorter, "AltLeft"), Owner::Game(KeyCode::AltLeft));
        for code in [
            "F1",
            "F5",
            "F11",
            "F12",
            "Backspace",
            "KeyL",
            "Slash",
            "Quote",
            "ControlLeft",
            "",
        ] {
            assert_eq!(down(&mut sorter, code), Owner::Browser, "{code}");
        }
    }

    #[test]
    fn the_old_key_of_a_control_goes_back_to_the_browser() {
        for control in Control::ALL.iter().copied() {
            let old = control.usual()[0];
            let mut sorter = sorter(&after(control, "Backspace"), false);
            assert_eq!(down(&mut sorter, "Backspace"), Owner::Game(KeyCode::Backspace));
            let expected = match old {
                "Escape" => Owner::Game(KeyCode::Escape),
                _ => Owner::Browser,
            };
            assert_eq!(down(&mut sorter, old), expected, "{old}");
            sorter.key_down(Stroke { code: old, ..default() });
            assert_eq!(sorter.key_up(old), old == "Escape", "{old} goes up");
            assert!(sorter.key_up("Backspace"));
        }
    }

    /// Among them: copying, the list of visited pages, and what hides or shrinks a window on a Mac.
    #[test]
    fn the_browser_keeps_its_shortcuts() {
        for code in [
            "KeyR", "KeyW", "KeyT", "Tab", "KeyP", "KeyF", "Enter", "Digit1", "KeyA", "KeyC", "KeyH", "KeyM", "KeyG",
        ] {
            for (settings, is_listening, expected) in [
                (Settings::default(), false, Owner::Browser),
                (after(Control::Schiva, code), false, Owner::Browser),
                // While a key is chosen, a menu would take Ctrl+Enter for Enter.
                (Settings::default(), true, Owner::BrowserAlone),
            ] {
                for ctrl in [true, false] {
                    let key = Stroke {
                        code,
                        ctrl,
                        meta: !ctrl,
                        ..default()
                    };
                    let owner = sorter(&settings, is_listening).key_down(key);
                    assert_eq!(owner, expected, "{key:?}");
                    assert!(!owner.is_kept_from_browser(), "{key:?}");
                    assert_eq!(owner.is_kept_from_engine(), is_listening, "{key:?}");
                }
            }
        }
    }

    /// F5 does not reload the page that asks for a key, and Tab does not leave it. The player is told that F5 is not free.
    #[test]
    fn while_a_key_is_chosen_every_key_only_says_its_name() {
        let mut sorter = sorter(&Settings::default(), true);
        for code in [
            "KeyR",
            "Enter",
            "Tab",
            "Space",
            "Backspace",
            "Escape",
            "F5",
            "F11",
            "AltLeft",
            "",
        ] {
            assert_eq!(down(&mut sorter, code), Owner::Listener, "{code}");
        }
        for (code, ctrl) in [("ControlLeft", true), ("ControlRight", true), ("MetaLeft", false)] {
            let key = Stroke {
                code,
                ctrl,
                meta: !ctrl,
                ..default()
            };
            assert_eq!(sorter.key_down(key), Owner::Listener, "{code}");
        }
        assert!(Owner::Listener.is_kept_from_browser() && Owner::Listener.is_kept_from_engine());
        assert!(Owner::Nobody.is_kept_from_browser() && Owner::Nobody.is_kept_from_engine());
    }

    /// From the Enter that opens the question to the next time that the chosen key is pressed.
    #[test]
    fn an_answer_that_is_held_says_nothing_more() {
        for (answer, is_free) in [("KeyK", true), ("Enter", true), ("Escape", false), ("F5", false)] {
            let mut sorter = Sorter::default();
            let press = |sorter: &mut Sorter, code, is_repeated| {
                sorter.key_down(Stroke {
                    code,
                    is_repeated,
                    ..default()
                })
            };
            assert_eq!(press(&mut sorter, "Enter", false), Owner::Game(KeyCode::Enter));
            sorter.keys.is_listening = true;
            assert_eq!(
                press(&mut sorter, "Enter", true),
                Owner::Nobody,
                "it has opened the question"
            );
            assert!(sorter.key_up("Enter"));

            assert_eq!(press(&mut sorter, answer, false), Owner::Listener);
            assert_eq!(press(&mut sorter, answer, true), Owner::Nobody);
            let chosen = if is_free {
                after(Control::Azione, answer)
            } else {
                Settings::default()
            };
            sorter.keys = Keys::new(&chosen, false);
            for _ in 0..3 {
                assert_eq!(
                    press(&mut sorter, answer, true),
                    Owner::Nobody,
                    "the menus take it for a press"
                );
            }
            assert!(sorter.key_up(answer), "{answer} was never the browser's");

            let owner = press(&mut sorter, answer, false);
            let expected = keys::from_dom_code(answer).map_or(Owner::Browser, Owner::Game);
            assert_eq!(owner, expected, "{answer} is itself again");
        }
    }

    /// While Cmd is down, a Mac does not say which keys go up.
    #[test]
    fn a_key_is_not_silent_for_ever_if_nobody_says_that_it_went_up() {
        let mut sorter = sorter(&Settings::default(), true);
        assert_eq!(
            sorter.key_down(Stroke {
                code: "KeyW",
                ..default()
            }),
            Owner::Listener
        );
        sorter.keys.is_listening = false;
        for is_repeated in [false, true] {
            let key = Stroke {
                code: "KeyW",
                is_repeated,
                ..default()
            };
            assert_eq!(sorter.key_down(key), Owner::Game(KeyCode::KeyW));
        }
    }
}
