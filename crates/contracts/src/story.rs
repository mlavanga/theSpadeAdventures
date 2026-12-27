//! The people of the village, what they say, and where the way leads.

use bevy::prelude::*;
use ts_core::PersonId;

/// Somebody who lives in the village. Created by `ts_story` with a `Transform` whose origin lies between the feet, dressed by
/// `ts_animation`. People have no [`Body`](crate::Body): enemies ignore them and nothing can hurt them. `ts_player` keeps the hero from
/// walking through them.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Transform, Visibility)]
pub struct Person {
    pub id: PersonId,
    pub does: Does,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Does {
    #[default]
    Stands,
    Talks,
    /// The heart of the forest burns again, or all lords have fallen and Mirta knows it, for as long as the hero stays in the village.
    Dances,
}

/// What somebody says at the moment. Written by `ts_story` during [`Phase::Talking`](crate::Phase), shown by `ts_ui`.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Talk(pub Option<Speech>);

/// One page of a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speech {
    pub who: PersonId,
    /// Name of the text, as in [`Banner`](crate::Banner).
    pub text: &'static str,
    /// Names of the answers to choose from, the usual one first. Never empty.
    pub answers: Vec<&'static str>,
}

/// The player has chosen this answer of the [`Speech`], counted from 0. Written by `ts_ui`, read by `ts_story`.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer(pub u8);

impl Answer {
    /// Esc: the player does not want to hear the rest.
    pub const SKIP: Self = Self(u8::MAX);
}

/// The compass is to show the quest with this name from now on. Written by `ts_ui`, read by `ts_story`.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Follow(pub &'static str);

/// The seeds are planted and the light climbs the great tree. Until the epilogue comes nothing is left to do. Written by `ts_story`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Finale(pub bool);

/// Where the golden marker stands. Written by `ts_hud`, for the map and for whoever leads the hero there.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct GoalAt(pub Option<Vec3>);
