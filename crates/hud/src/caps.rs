//! How the player does something is said by the picture of a key. Every other module only names the [`Control`]; which key that is, and what
//! stands on it, is written here and follows the options. Whoever plays with his fingers sees no key: then the texts name the buttons.

use bevy::prelude::*;
use ts_contracts::Options;
use ts_core::{Control, HeroId, Settings};
use ts_i18n::{Key, Value, fill, key, names, text};

use crate::form::Form;
use crate::look::keyboard::label;
use crate::look::{IVORY, blank_cap, strong};

/// These letters stand on the key of this control.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Of(Control),
    /// Something that no key does, such as a click, or nothing yet.
    Other(Option<Key>),
}

impl Cap {
    fn label(self, settings: &Settings) -> String {
        match self {
            Self::Of(control) => label(settings, control),
            Self::Other(name) => name.map(|name| text(name).into_owned()).unwrap_or_default(),
        }
    }
}

/// A picture of the key of this control.
pub fn cap(control: Control, size: f32) -> impl Bundle {
    (blank_cap(size), children![letters(Cap::Of(control), size)])
}

pub fn letters(cap: Cap, size: f32) -> impl Bundle {
    (strong("", size, IVORY), cap)
}

/// Right in the first picture after the player has chosen another key, or after a hint speaks of another one.
pub fn write(options: Res<Options>, mut caps: Query<(Ref<Cap>, &mut Text)>) {
    for (cap, mut letters) in &mut caps {
        if options.is_changed() || cap.is_changed() {
            let label = cap.label(&options.0);
            if letters.0 != label {
                letters.0 = label;
            }
        }
    }
}

/// A text of the quests, which may speak of the keys that the player uses. `name` comes from data.
pub fn say(name: &str, form: Form, settings: &Settings, hero: HeroId, values: &[(&'static str, Value)]) -> String {
    let Some(key) = Key::find(name) else {
        warn!("no text {name}");
        return name.into();
    };
    let keys = Control::ALL.iter().map(|control| {
        let label = if form.is_touch() {
            text(on_glass(*control, hero)).into_owned()
        } else {
            label(settings, *control)
        };
        (control.key(), label.into())
    });
    let values: Vec<_> = keys.chain(values.iter().cloned()).collect();
    fill(key, &values)
}

/// What a finger touches instead of the key of this control, as it stands in a sentence, in the same words as on the pages of `ts_ui`. The
/// superpowers have the names of the hero's own.
fn on_glass(control: Control, hero: HeroId) -> Key {
    match control {
        Control::PotereUno => names::power(hero.powers()[0]),
        Control::PotereDue => names::power(hero.powers()[1]),
        Control::Schiva => key!("tocco-nome-schivata"),
        Control::Cura => key!("tocco-nome-fiala"),
        Control::ArmaUno | Control::ArmaDue => key!("tocco-nome-armi"),
        Control::Mappa => key!("tocco-nome-mappa"),
        Control::Scheda => key!("tocco-nome-scheda"),
        Control::Pausa => key!("tocco-nome-pausa"),
        _ => key!("tocco-nome-azione"),
    }
}
