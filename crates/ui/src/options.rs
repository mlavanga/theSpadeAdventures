//! The options: what can be set, and how a choice changes the settings.

use bevy::prelude::*;
use ts_contracts::{Game, Options};
use ts_core::{Difficulty, Quality, Settings};

use crate::flow::{Action, Chosen, Pages};
use crate::screen::FullScreen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Of the running game too
    Difficulty,
    Quality,
    /// Speed or sharpness
    Pace,
    Volume,
    Shake,
    Screen,
}

impl Choice {
    pub const ALL: [Self; 6] = [
        Self::Difficulty,
        Self::Quality,
        Self::Pace,
        Self::Volume,
        Self::Shake,
        Self::Screen,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Less,
    More,
    /// The next one, and after the last one the first
    Next,
    /// So many steps of [`STEPS`]
    To(u8),
}

/// Steps of a scale, from nothing to everything.
pub const STEPS: u8 = 10;

/// Another value out of a list. The list does not go round, unless the player asks for the next one.
fn other<T: Copy + PartialEq>(list: &[T], now: T, change: Change) -> T {
    let index = list.iter().position(|value| *value == now).unwrap_or(0);
    let index = match change {
        Change::Less => index.saturating_sub(1),
        Change::More => (index + 1).min(list.len() - 1),
        Change::Next => (index + 1) % list.len(),
        Change::To(step) => usize::from(step).min(list.len() - 1),
    };
    list[index]
}

fn level(now: f32, change: Change) -> f32 {
    let step = steps(now);
    let step = match change {
        Change::Less => step.saturating_sub(1),
        Change::More => (step + 1).min(STEPS),
        Change::Next => (step + 1) % (STEPS + 1),
        Change::To(step) => step.min(STEPS),
    };
    f32::from(step) / f32::from(STEPS)
}

/// How many steps of the scale are lit.
pub fn steps(level: f32) -> u8 {
    (level.clamp(0.0, 1.0) * f32::from(STEPS)).round() as u8
}

/// The settings after a change. Full screen belongs to the window and not to them.
pub fn changed(settings: &Settings, choice: Choice, change: Change) -> Settings {
    let mut settings = settings.clone();
    match choice {
        Choice::Difficulty => settings.difficulty = other(Difficulty::ALL, settings.difficulty, change),
        Choice::Quality => settings.quality = other(Quality::ALL, settings.quality, change),
        Choice::Pace => settings.is_smooth = other(&[true, false], settings.is_smooth, change),
        Choice::Volume => settings.volume = level(settings.volume, change),
        Choice::Shake => settings.camera_shake = level(settings.camera_shake, change),
        Choice::Screen => {}
    }
    settings
}

pub fn apply(
    mut chosen: MessageReader<Chosen>,
    mut options: ResMut<Options>,
    phase: Option<Res<State<ts_contracts::Phase>>>,
    mut game: Option<ResMut<Game>>,
    mut full_screen: FullScreen,
    mut pages: ResMut<Pages>,
) {
    for Chosen(action) in chosen.read() {
        let Action::Change(choice, change) = *action else {
            continue;
        };
        pages.is_stale = true;
        if choice == Choice::Screen {
            let now = full_screen.is_on();
            full_screen.set(other(&[false, true], now, change));
            continue;
        }
        // Only a real change is stored.
        let settings = changed(&options.0, choice, change);
        if options.0 != settings {
            options.0 = settings;
        }
        if choice == Choice::Difficulty
            && phase.is_some()
            && let Some(game) = &mut game
        {
            game.0.difficulty = options.0.difficulty;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_end_and_go_round_only_when_asked_for_the_next() {
        let settings = Settings::default();
        let after = |settings: &Settings, change| changed(settings, Choice::Difficulty, change);
        assert_eq!(after(&settings, Change::Less).difficulty, Difficulty::Facile);
        let hard = after(&after(&settings, Change::More), Change::More);
        assert_eq!(hard.difficulty, Difficulty::Difficile);
        assert_eq!(after(&hard, Change::More).difficulty, Difficulty::Difficile);
        assert_eq!(after(&hard, Change::Next).difficulty, Difficulty::Facile);
    }

    #[test]
    fn scales_go_in_tenths_and_stay_between_nothing_and_everything() {
        let mut settings = Settings::default();
        for _ in 0..12 {
            settings = changed(&settings, Choice::Volume, Change::More);
        }
        assert_eq!(settings.volume, 1.0);
        settings = changed(&settings, Choice::Volume, Change::Less);
        assert_eq!((settings.volume, steps(settings.volume)), (0.9, 9));
        assert_eq!(changed(&settings, Choice::Volume, Change::To(3)).volume, 0.3);
        assert_eq!(changed(&settings, Choice::Volume, Change::To(0)).volume, 0.0);
    }

    #[test]
    fn a_choice_changes_nothing_else() {
        let settings = Settings::default();
        let expected = Settings {
            is_smooth: false,
            ..Settings::default()
        };
        assert_eq!(changed(&settings, Choice::Pace, Change::Next), expected);
        assert_eq!(changed(&settings, Choice::Screen, Change::Next), settings);
    }
}
