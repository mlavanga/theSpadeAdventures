//! The player gives a control another key. The page asks for one ([`Listening`]), `ts_input` says which key was pressed ([`KeyHeard`]), and
//! what that means for the other controls is decided in `ts_core::Settings`: a key that is taken swaps.

use bevy::prelude::*;
use ts_contracts::{KeyHeard, Listening, Options, PlaySound, Sound};
use ts_core::{Bound, Control};

use crate::flow::{Page, Pages};
use crate::look::keyboard::is_named;
use crate::options::{Part, Section};
use crate::screen::Form;

/// What became of the last key.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Nothing,
    /// These two have each other's key now.
    Swapped([Control; 2]),
    /// It belongs to the browser or to the system. The page still waits for another one.
    Taken,
}

pub fn build(app: &mut App) {
    app.init_resource::<Outcome>();
}

/// The answer of the player: a key, or a click somewhere else.
pub fn settle(
    mut heard: MessageReader<KeyHeard>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut listening: ResMut<Listening>,
    mut options: ResMut<Options>,
    mut outcome: ResMut<Outcome>,
    mut pages: ResMut<Pages>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let mut play = |sound| {
        sounds.write(PlaySound { sound, at: None });
    };
    for KeyHeard { code, label, is_free } in heard.read() {
        let Some(control) = listening.0 else { continue };
        pages.is_stale = true;
        if !is_free {
            // Esc means that he has changed his mind.
            let is_over = is_named(KeyCode::Escape, code);
            *outcome = if is_over { Outcome::Nothing } else { Outcome::Taken };
            if is_over {
                listening.0 = None;
            }
            play(Sound::MenuBack);
            continue;
        }
        listening.0 = None;
        let mut others = Control::ALL.iter().filter(|other| **other != control);
        let other = others.find(|other| options.0.code_of(**other) == code);
        *outcome = other.map_or(Outcome::Nothing, |other| Outcome::Swapped([control, *other]));
        let key = Bound {
            code: code.clone(),
            label: label.clone(),
        };
        options.0.bind(control, key);
        play(Sound::MenuAccept);
    }
    // A click anywhere means that he has changed his mind. It comes with the button that is let go, later in this frame, and may ask for the
    // next key. Drawn anew before that, the page would no longer have what the button went down on, and the engine would drop the click.
    if listening.0.is_some() && buttons.get_just_released().next().is_some() {
        listening.0 = None;
        pages.is_stale = true;
    }
}

/// Nobody waits for a key, or reads what became of it, on another page.
pub fn leave(
    part: Res<Part>,
    form: Res<Form>,
    pages: Res<Pages>,
    mut listening: ResMut<Listening>,
    mut outcome: ResMut<Outcome>,
) {
    let is_here = pages.top() == Some(Page::Options) && part.section(form.is_touch) == Section::Keys;
    if !is_here {
        listening.set_if_neq(Listening(None));
        outcome.set_if_neq(Outcome::Nothing);
    }
}
