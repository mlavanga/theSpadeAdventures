//! What each key does and which ones can be chosen (plan 5.7). Keys are named by their place on the keyboard, so the layout does not
//! matter. Which key belongs to which control is decided in `ts_core`, from what everybody has ([`Control::usual`]) and what the player
//! has chosen ([`Settings::keys`]).

use bevy::prelude::{KeyCode, Vec2};
use ts_contracts::{KeyHeard, Panel};
use ts_core::{Bound, Control, Settings};

use super::presses::Action;

/// What a control does here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    /// Acts on the next fixed step.
    Act(Action),
    /// Runs as long as the key is down: to the right and ahead.
    Go(Vec2),
    Pause,
    /// Pauses the game and opens this page.
    Open(Panel),
    Fullscreen,
}

impl From<Control> for Command {
    fn from(control: Control) -> Self {
        match control {
            Control::Avanti => Self::Go(Vec2::Y),
            Control::Indietro => Self::Go(Vec2::NEG_Y),
            Control::Sinistra => Self::Go(Vec2::NEG_X),
            Control::Destra => Self::Go(Vec2::X),
            Control::Azione => Self::Act(Action::Main),
            Control::PotereUno => Self::Act(Action::Power1),
            Control::PotereDue => Self::Act(Action::Power2),
            Control::Schiva => Self::Act(Action::Dodge),
            Control::ArmaUno => Self::Act(Action::Weapon1),
            Control::ArmaDue => Self::Act(Action::Weapon2),
            Control::Cura => Self::Act(Action::Heal),
            Control::Viaggio => Self::Act(Action::Travel),
            Control::Mappa => Self::Open(Panel::Map),
            Control::Scheda => Self::Open(Panel::Sheet),
            Control::Pausa => Self::Pause,
            Control::Schermo => Self::Fullscreen,
        }
    }
}

/// Keys with their names in the DOM. The engine calls them by the same words.
macro_rules! named {
    ($($key:ident)+) => { [$((stringify!($key), KeyCode::$key)),+] };
}

/// The keys that a player can choose. Whatever is missing here belongs to the browser or to the system: F1 to F12, Ctrl, Meta, the locks.
const OFFERED: [(&str, KeyCode); 84] = named![
    KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ
    Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9 Digit0
    // Signs. On an Italian keyboard: \ ' ì è + ò à ù < , . - and two that only Brazil and Japan have.
    Backquote Minus Equal BracketLeft BracketRight Semicolon Quote Backslash IntlBackslash Comma Period Slash IntlRo IntlYen
    ArrowUp ArrowDown ArrowLeft ArrowRight Enter Space Tab ShiftLeft ShiftRight
    Backspace Delete Insert Home End PageUp PageDown
    Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 Numpad8 Numpad9 Numpad0
    NumpadEnter NumpadAdd NumpadSubtract NumpadMultiply NumpadDivide NumpadDecimal NumpadComma NumpadEqual
];

/// The game needs these whatever the player has chosen: Esc always pauses, so nobody can lock himself out, and Alt turns the camera
/// together with the pointer, while the browser would open its menu.
#[cfg(any(target_arch = "wasm32", test))]
const FIXED: [(&str, KeyCode); 3] = named![Escape AltLeft AltRight];

pub const ESC: &str = "Escape";

/// On a page these confirm and move the light, whatever they do in the game (`use_keys` in crates/ui/src/items.rs).
const ON_PAGES: [KeyCode; 11] = [
    KeyCode::Enter,
    KeyCode::NumpadEnter,
    KeyCode::Space,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::KeyW,
    KeyCode::KeyS,
    KeyCode::KeyA,
    KeyCode::KeyD,
];

fn is_offered(code: &str) -> bool {
    OFFERED.iter().any(|(name, _)| *name == code)
}

/// The key with this DOM code, if the game knows it.
#[cfg(any(target_arch = "wasm32", test))]
pub fn from_dom_code(code: &str) -> Option<KeyCode> {
    let mut known = OFFERED.iter().chain(&FIXED);
    known.find(|(name, _)| *name == code).map(|(_, key)| *key)
}

/// What the page of the keys gets to know about a key. `written` is what the key writes; names such as `Enter` are no writing.
pub fn heard(code: &str, written: &str) -> KeyHeard {
    let mut signs = written.chars();
    let sign = signs
        .next()
        .filter(|sign| signs.next().is_none() && !sign.is_whitespace() && !sign.is_control());
    let label = sign.map_or_else(String::new, |sign| {
        // The capital of ß would be SS, which is on no key.
        let mut capital = sign.to_uppercase();
        let is_one = capital.len() == 1;
        capital.next().filter(|_| is_one).unwrap_or(sign).into()
    });
    KeyHeard {
        code: code.into(),
        label,
        is_free: is_offered(code),
    }
}

/// Whether a key ends the question for a key: one that can be chosen, or Esc.
pub fn is_settled_by(key: &KeyHeard) -> bool {
    key.is_free || key.code == ESC
}

/// The key that everybody has for a control, of those that can be chosen.
fn usual(control: Control) -> &'static str {
    let mut codes = control.usual().iter().copied();
    codes.find(|code| is_offered(code)).unwrap_or(ESC)
}

/// The control for which this key is shown.
fn owner(settings: &Settings, code: &str) -> Option<Control> {
    let mut all = Control::ALL.iter().copied();
    all.find(|control| settings.code_of(*control) == code)
}

/// The key for a control whose own one is of no use: its usual one, or if that belongs to somebody else by now, the usual one of that
/// somebody, and so on. Nobody comes up twice, because every key has one owner, and this control owns none.
fn substitute(settings: &Settings, control: Control) -> &'static str {
    let mut code = usual(control);
    for _ in Control::ALL {
        let Some(owner) = owner(settings, code) else { break };
        code = usual(owner);
    }
    code
}

/// What the keys mean at the moment.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Keys {
    /// What each of the keys [`OFFERED`] does
    controls: [Option<Control>; OFFERED.len()],
    /// The next key is an answer for the page of the keys ([`ts_contracts::Listening`]).
    pub is_listening: bool,
    /// The game does not run, so there is a page.
    pub is_on_page: bool,
}

impl Default for Keys {
    fn default() -> Self {
        Self::new(&Settings::default(), false)
    }
}

impl Keys {
    pub fn new(settings: &Settings, is_listening: bool) -> Self {
        let mut settings = settings.clone();
        // A file can say anything: a key that nobody may take, or one key for two controls, of which the first one gets it. In an older one Esc
        // may even belong to somebody else, because `ts_core` once named it as the key of the pause that can be handed on.
        for control in Control::ALL.iter().copied() {
            let shown = settings.code_of(control);
            if is_offered(shown) && owner(&settings, shown) == Some(control) {
                continue;
            }
            if control == Control::Pausa {
                // It always has Esc.
                settings.keys.remove(control.key());
                continue;
            }
            let (code, label) = (substitute(&settings, control).into(), String::new());
            settings.keys.insert(control.key().into(), Bound { code, label });
        }
        Self {
            controls: OFFERED.map(|(code, _)| settings.control_of(code)),
            is_listening,
            is_on_page: false,
        }
    }

    pub fn control_of(&self, key: KeyCode) -> Option<Control> {
        if key == KeyCode::Escape {
            return Some(Control::Pausa);
        }
        let place = OFFERED.iter().position(|(_, offered)| *offered == key)?;
        self.controls[place]
    }

    /// Whether this key changes between the window and the full screen now.
    pub fn is_for_fullscreen(&self, key: KeyCode) -> bool {
        self.control_of(key) == Some(Control::Schermo) && !(self.is_on_page && ON_PAGES.contains(&key))
    }

    pub fn command(&self, key: KeyCode) -> Option<Command> {
        self.control_of(key).map(Command::from)
    }

    /// Whether the browser may not have this key, unless Ctrl or Meta is down.
    #[cfg(any(target_arch = "wasm32", test))]
    pub fn is_used(&self, key: KeyCode) -> bool {
        self.control_of(key).is_some() || FIXED.iter().any(|(_, fixed)| *fixed == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys after this control got this one.
    fn after(control: Control, code: &str) -> Keys {
        let mut settings = Settings::default();
        let key = Bound {
            code: code.into(),
            label: String::new(),
        };
        settings.bind(control, key);
        Keys::new(&settings, false)
    }

    #[test]
    fn the_default_scheme_is_the_one_of_the_plan() {
        let default = Keys::default();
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
            (&[KeyCode::KeyH], Command::Act(Action::Heal)),
            (&[KeyCode::KeyG], Command::Act(Action::Travel)),
            (&[KeyCode::KeyM], Command::Open(Panel::Map)),
            (&[KeyCode::KeyC], Command::Open(Panel::Sheet)),
            (&[KeyCode::KeyW, KeyCode::ArrowUp], Command::Go(Vec2::Y)),
            (&[KeyCode::KeyS, KeyCode::ArrowDown], Command::Go(Vec2::NEG_Y)),
            (&[KeyCode::KeyA, KeyCode::ArrowLeft], Command::Go(Vec2::NEG_X)),
            (&[KeyCode::KeyD, KeyCode::ArrowRight], Command::Go(Vec2::X)),
        ] {
            assert!(
                keys.iter().all(|key| default.command(*key) == Some(expected)),
                "{keys:?}"
            );
        }
        assert_eq!(default.command(KeyCode::KeyZ), None);
        assert_eq!(default.command(KeyCode::AltLeft), None);
    }

    /// The desktop program knows only the engine's name of a key, and stores it for both.
    #[test]
    fn a_key_has_one_name_in_the_dom_and_in_the_engine() {
        for (code, key) in OFFERED.iter().chain(&FIXED) {
            assert_eq!(format!("{key:?}"), *code);
            assert_eq!(from_dom_code(code), Some(*key));
        }
        assert_eq!(from_dom_code("F5"), None);
        assert_eq!(from_dom_code(""), None);
    }

    /// Otherwise a swap could hand out a key that cannot be chosen, or nobody could go back to it.
    #[test]
    fn what_everybody_has_can_be_chosen_except_esc() {
        for code in Control::ALL.iter().flat_map(|control| control.usual()) {
            assert_eq!(is_offered(code), *code != ESC, "{code}");
        }
    }

    #[test]
    fn a_control_can_have_every_key_and_nobody_is_ever_without_one() {
        for control in Control::ALL.iter().copied() {
            let old = control.usual()[0];
            for (code, key) in OFFERED.iter().filter(|(code, _)| *code != old) {
                let keys = after(control, code);
                assert_eq!(keys.control_of(*key), Some(control), "{code}");
                assert_eq!(keys.control_of(KeyCode::Escape), Some(Control::Pausa));
                if let Some(old) = from_dom_code(old).filter(|key| *key != KeyCode::Escape) {
                    // If the new key was shown for somebody else, the two have swapped.
                    let loser = Control::ALL.iter().find(|other| other.usual()[0] == *code);
                    assert_eq!(keys.control_of(old), loser.copied(), "{control:?} on {code}");
                }
                for control in Control::ALL.iter().copied() {
                    let mut all = OFFERED.iter().chain(&FIXED).map(|(_, key)| *key);
                    let has_key = all.any(|key| keys.control_of(key) == Some(control));
                    assert!(has_key, "{control:?} has no key after a change to {code}");
                }
            }
        }
    }

    /// Somebody takes P, the key that the pause shows, before the pause itself gets another one.
    #[test]
    fn a_new_key_for_the_pause_works_and_costs_nobody_his_own_after_p_was_given_away() {
        let mut faults = Vec::new();
        for first in Control::ALL
            .iter()
            .copied()
            .filter(|control| *control != Control::Pausa)
        {
            for (code, key) in OFFERED {
                let mut settings = Settings::default();
                for (control, code) in [(first, "KeyP"), (Control::Pausa, code)] {
                    let (code, label) = (code.into(), String::new());
                    settings.bind(control, Bound { code, label });
                }
                let keys = Keys::new(&settings, false);
                let does = keys.control_of(key);
                if does != Some(Control::Pausa) {
                    faults.push(format!("{first:?} on KeyP, Pausa on {code}: {code} does {does:?}"));
                }
                let lost = Control::ALL.iter().filter(|control| **control != Control::Pausa);
                for control in lost.filter(|control| !keys.controls.contains(&Some(**control))) {
                    faults.push(format!("{first:?} on KeyP, Pausa on {code}: {control:?} has no key"));
                }
            }
        }
        assert!(
            faults.is_empty(),
            "{} faults, such as {:#?}",
            faults.len(),
            faults.iter().take(4).collect::<Vec<_>>()
        );
    }

    /// The controls without a key, and those that do not act on the key that is shown for them, if it is one that can be chosen.
    fn faults(settings: &Settings) -> Vec<Control> {
        let keys = Keys::new(settings, false);
        let is_wrong = |control: &Control| {
            let has_none = *control != Control::Pausa && !keys.controls.contains(&Some(*control));
            let shown = from_dom_code(settings.code_of(*control));
            has_none || shown.is_some_and(|key| key != KeyCode::Escape && keys.control_of(key) != Some(*control))
        };
        Control::ALL.iter().copied().filter(is_wrong).collect()
    }

    /// Mostly keys that somebody has already, because these are the ones that go from hand to hand.
    #[test]
    fn after_any_number_of_changes_every_control_acts_on_its_key() {
        let usual: Vec<&str> = Control::ALL
            .iter()
            .flat_map(|control| control.usual().iter().copied())
            .collect();
        let mut settings = Settings::default();
        let mut seed = 20_261_224_u32;
        let mut any = |count: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % count
        };
        for change in 0..3000 {
            if change % 30 == 0 {
                settings = Settings::default();
            }
            let control = Control::ALL[any(Control::ALL.len())];
            let code = match any(4) {
                0 => OFFERED[any(OFFERED.len())].0,
                _ => usual[any(usual.len())],
            };
            if code == ESC {
                continue;
            }
            let (code, label) = (code.into(), String::new());
            settings.bind(control, Bound { code, label });
            assert_eq!(faults(&settings), [], "after change {change}: {:?}", settings.keys);
        }
    }

    /// A file can say anything: a key that nobody may take while somebody else has the usual one, or one key for two controls.
    #[test]
    fn whatever_the_settings_say_nobody_is_without_a_key() {
        let all = || Control::ALL.iter().copied();
        for (one, other) in all().flat_map(|one| all().map(move |other| (one, other))) {
            let taken = one.usual()[0];
            for codes in [[ESC, taken], ["F5", taken], ["", "F5"], ["KeyK", "KeyK"], [ESC, ESC]] {
                let mut settings = Settings::default();
                for (control, code) in [one, other].into_iter().zip(codes) {
                    let (code, label) = (code.into(), String::new());
                    settings.keys.insert(control.key().into(), Bound { code, label });
                }
                let keys = Keys::new(&settings, false);
                for control in all().filter(|control| *control != Control::Pausa) {
                    let has_key = keys.controls.contains(&Some(control));
                    assert!(has_key, "{control:?} has no key: {one:?}, {other:?} on {codes:?}");
                }
                assert_eq!(keys.control_of(KeyCode::Escape), Some(Control::Pausa));
            }
        }
    }

    #[test]
    fn nobody_can_take_ctrl_an_f_key_or_esc() {
        let mut codes: Vec<String> = (1..=12).map(|number| format!("F{number}")).collect();
        codes.extend(
            [
                "ControlLeft",
                "ControlRight",
                "MetaLeft",
                "MetaRight",
                "AltLeft",
                "AltRight",
                "CapsLock",
                "NumLock",
                "PrintScreen",
                "ContextMenu",
                "AudioVolumeUp",
                "Unidentified",
                "",
            ]
            .map(String::from),
        );
        for code in &codes {
            assert!(!heard(code, "").is_free, "{code}");
            // Not even if a file says that somebody has: everything stays as it was.
            assert_eq!(after(Control::Azione, code), Keys::default(), "{code}");
        }
        assert!(!heard(ESC, "").is_free);
        assert_eq!(
            after(Control::Azione, ESC).control_of(KeyCode::Escape),
            Some(Control::Pausa)
        );
    }

    #[test]
    fn a_key_says_what_is_written_on_it() {
        for (code, written, label) in [
            ("KeyR", "r", "R"),
            ("KeyR", "R", "R"),
            ("Semicolon", "ò", "Ò"),
            ("Equal", "ì", "Ì"),
            ("IntlBackslash", "<", "<"),
            ("Numpad5", "5", "5"),
            // The capital of ß is SS.
            ("Minus", "ß", "ß"),
            // These write nothing, and the interface has names for them.
            ("Space", " ", ""),
            ("Enter", "Enter", ""),
            ("ShiftLeft", "Shift", ""),
            ("Numpad5", "Clear", ""),
            // The accent waits for its letter: the browser does not say which one it is.
            ("BracketLeft", "Dead", ""),
        ] {
            let key = heard(code, written);
            assert_eq!(
                (key.code.as_str(), key.label.as_str(), key.is_free),
                (code, label, true)
            );
        }
    }
}
