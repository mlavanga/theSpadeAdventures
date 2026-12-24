//! The running game, the settings and the single saved game.

use bevy::prelude::*;
use ts_core::{Progress, Settings};

/// The game that is being played. `ts_ui` creates it when the player starts or continues a game. Afterwards everybody keeps
/// its own part up to date: `ts_story` seeds, places, ending, level and experience, `ts_combat` weapon and defeated enemies, and
/// `ts_player` place, life, energy and time when it reads a [`Keep`].
#[derive(Resource, Clone, Debug)]
pub struct Game(pub Progress);

/// Written by `ts_ui`, stored by `ts_net`.
#[derive(Resource, Clone, Debug, Default)]
pub struct Options(pub Settings);

/// What *Continua* would load. Written by `ts_net`: read at the start, and from every [`Keep`] on the state that is to be
/// stored, whether it is still on its way, stored, or could not be stored ([`Saving::Failed`]). Only during a
/// [`Saving::Conflict`] it is the game of the other device. It can change while the menu is open, because `ts_net` reads it
/// again when the player comes back to the page.
#[derive(Resource, Clone, Debug, Default)]
pub struct SavedGame(pub Option<Progress>);

/// Why the player does not find the saved game that he expects. Written by `ts_net` together with [`SavedGame`], so that the menu can say
/// it instead of having no *Continua*. It is over as soon as a game has been stored.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveTrouble {
    /// Nothing is wrong, or there was nothing to read.
    #[default]
    None,
    /// The last one was damaged. The one before has taken its place, and is the one in [`SavedGame`].
    Restored,
    /// It is damaged, and there is no older one. The next game that is saved takes its place.
    Lost,
    /// A newer version of the game has written it. It stays as it is, and this version cannot save anything.
    TooNew,
}

/// How the last save went, for the indicator on the screen. Written by `ts_net`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Saving {
    #[default]
    Idle,
    Busy,
    Failed,
    /// Another device has stored a game since this one was loaded, and [`SavedGame`] holds that game now. `ts_ui` asks the
    /// player: [`Overwrite`] it, or go back to the menu, where it can be continued.
    Conflict,
}

/// The player's answer to [`Saving::Conflict`]: replace the game of the other device. Written by `ts_ui`, read by `ts_net`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Overwrite;

/// The hero has reached an altar or the player wants to save: bring [`Game`] up to date. *Continua* goes on where the hero stands now, and if
/// that is at an altar, he gets up there after a defeat. Written by `ts_story` and `ts_ui`, read by `ts_player` in `PostUpdate`, because it
/// also counts during a pause and in the frame in which the player leaves.
#[derive(Message, Clone, Copy, Debug)]
pub struct Keep;

/// [`Game`] is up to date and has to be stored. Written by `ts_player` after a [`Keep`], read by `ts_net`.
#[derive(Message, Clone, Copy, Debug)]
pub struct SaveNow;

/// The player goes on after a defeat: the hero stands at the last altar, with full life and energy. It keeps its level, its experience and
/// its seeds. Written by `ts_ui`, which also sets the phase to `Running`. `ts_player` creates the hero anew and `ts_enemies` removes every
/// enemy, both in `PostUpdate`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Respawn;

/// The hero took an ancient seed. Written by `ts_story`.
#[derive(Message, Clone, Copy, Debug)]
pub struct SeedFound(pub u8);
