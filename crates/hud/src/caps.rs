//! How the player does something is said by the picture of a key. Every other module only names the [`Control`]; which key that is, and what
//! stands on it, is written here and follows the options.

use bevy::prelude::*;
use ts_contracts::Options;
use ts_core::{Control, Settings};
use ts_i18n::{Key, Value, fill, text};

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
pub fn say(name: &str, settings: &Settings, values: &[(&'static str, Value)]) -> String {
    let Some(key) = Key::find(name) else {
        warn!("no text {name}");
        return name.into();
    };
    let keys = Control::ALL
        .iter()
        .map(|control| (control.key(), label(settings, *control).into()));
    let values: Vec<_> = keys.chain(values.iter().cloned()).collect();
    fill(key, &values)
}
