//! What can be done with a key, and which key that is.

use serde::{Deserialize, Serialize};

use crate::Settings;
use crate::cast::keyed;

keyed! {
    /// Everything that a key does while the game runs. In the menus the arrows, Enter and Esc always work as well, so nobody can lock
    /// himself out.
    Control {
        Avanti = "avanti",
        Indietro = "indietro",
        Sinistra = "sinistra",
        Destra = "destra",
        /// The one key that attacks, grabs, takes and talks, whatever fits.
        Azione = "azione",
        PotereUno = "potere_uno",
        PotereDue = "potere_due",
        Schiva = "schiva",
        ArmaUno = "arma_uno",
        ArmaDue = "arma_due",
        /// Drinks Linfa.
        Cura = "cura",
        /// Sets out for the golden marker.
        Viaggio = "viaggio",
        Mappa = "mappa",
        Scheda = "scheda",
        Pausa = "pausa",
        /// Full screen on and off.
        Schermo = "schermo",
    }
}

/// A key that the player has chosen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bound {
    /// Its place on the keyboard, as the DOM names it: `Semicolon`.
    pub code: String,
    /// What it writes there: `Ò` on an Italian keyboard. Empty for keys that write nothing.
    #[serde(default)]
    pub label: String,
}

impl Control {
    /// The keys of a game in which nothing was changed, as the DOM names them. The first one is shown and can be changed, the others stay
    /// until somebody needs them elsewhere.
    pub const fn usual(self) -> &'static [&'static str] {
        match self {
            Self::Avanti => &["KeyW", "ArrowUp"],
            Self::Indietro => &["KeyS", "ArrowDown"],
            Self::Sinistra => &["KeyA", "ArrowLeft"],
            Self::Destra => &["KeyD", "ArrowRight"],
            Self::Azione => &["Enter", "NumpadEnter"],
            Self::PotereUno => &["Tab", "KeyQ"],
            Self::PotereDue => &["ShiftLeft", "ShiftRight", "KeyE"],
            Self::Schiva => &["Space"],
            Self::ArmaUno => &["Digit1"],
            Self::ArmaDue => &["Digit2"],
            Self::Cura => &["KeyH"],
            Self::Viaggio => &["KeyG"],
            Self::Mappa => &["KeyM"],
            Self::Scheda => &["KeyC"],
            Self::Pausa => &["Escape", "KeyP"],
            Self::Schermo => &["KeyF"],
        }
    }
}

impl Settings {
    /// The key that is shown for this control.
    pub fn code_of(&self, control: Control) -> &str {
        match self.keys.get(control.key()) {
            Some(bound) => &bound.code,
            None => control.usual()[0],
        }
    }

    /// What this key does. A key that is shown for a control comes before the other ones that everybody has.
    pub fn control_of(&self, code: &str) -> Option<Control> {
        let all = || Control::ALL.iter().copied();
        let shown = all().find(|control| self.code_of(*control) == code);
        // The first key of a control that was changed is free.
        shown.or_else(|| all().find(|control| control.usual()[1..].contains(&code)))
    }

    /// Gives a control another key. If that key is shown for another control, the two swap: nothing is ever without a key.
    pub fn bind(&mut self, control: Control, key: Bound) {
        let taken = Control::ALL
            .iter()
            .copied()
            .find(|other| self.code_of(*other) == key.code);
        if let Some(other) = taken.filter(|other| *other != control) {
            let own = self.keys.get(control.key()).cloned().unwrap_or_else(|| Bound {
                code: control.usual()[0].into(),
                label: String::new(),
            });
            self.put(other, own);
        }
        self.put(control, key);
    }

    /// Only what differs from the usual keys is kept.
    fn put(&mut self, control: Control, key: Bound) {
        if key.code == control.usual()[0] {
            self.keys.remove(control.key());
        } else {
            self.keys.insert(control.key().into(), key);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn key(code: &str) -> Bound {
        Bound {
            code: code.into(),
            label: String::new(),
        }
    }

    #[test]
    fn every_key_does_one_thing() {
        let codes: Vec<_> = Control::ALL.iter().flat_map(|control| control.usual()).collect();
        assert_eq!(codes.iter().collect::<BTreeSet<_>>().len(), codes.len());
        let settings = Settings::default();
        for control in Control::ALL {
            for code in control.usual() {
                assert_eq!(settings.control_of(code), Some(*control), "{code}");
            }
        }
        assert_eq!(settings.control_of("KeyZ"), None);
    }

    #[test]
    fn a_new_key_replaces_the_first_one() {
        let mut settings = Settings::default();
        settings.bind(Control::Azione, key("KeyR"));
        assert_eq!(settings.code_of(Control::Azione), "KeyR");
        assert_eq!(settings.control_of("KeyR"), Some(Control::Azione));
        assert_eq!(settings.control_of("Enter"), None, "the old one is free");
        assert_eq!(settings.control_of("NumpadEnter"), Some(Control::Azione));
        settings.bind(Control::Azione, key("Enter"));
        assert!(settings.keys.is_empty(), "back to what everybody has");
    }

    #[test]
    fn a_key_that_is_taken_swaps() {
        let mut settings = Settings::default();
        settings.bind(Control::PotereUno, key("Space"));
        assert_eq!(settings.code_of(Control::PotereUno), "Space");
        assert_eq!(settings.code_of(Control::Schiva), "Tab");
        assert_eq!(settings.control_of("Tab"), Some(Control::Schiva));
        // The second key of another control may be had for nothing.
        settings.bind(Control::Cura, key("KeyQ"));
        assert_eq!(settings.control_of("KeyQ"), Some(Control::Cura));
        for control in Control::ALL {
            let code = settings.code_of(*control);
            assert_eq!(settings.control_of(code), Some(*control), "{control:?}");
        }
    }
}
