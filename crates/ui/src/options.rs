//! The options: what can be set, in which section it stands, and how a choice changes the settings.

use bevy::prelude::*;
use ts_contracts::{Game, Offers, Options, Phase, SavedGame};
use ts_core::{Difficulty, HeroId, Language, Progress, Quality, Settings};

use crate::fingers::Rolled;
use crate::flow::{Action, Chosen, Pages};
use crate::screen::{Form, FullScreen};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Which [`Section`] of the options is shown
    Section,
    /// Whose superpowers are shown
    Hero,
    /// Also of the running game, or of the saved one: see [`difficulty`]
    Difficulty,
    /// Of all texts
    Language,
    /// For players who feel sick when the view moves much
    Calm,
    /// How large the texts are
    Letters,
    /// The hints of the first minutes, once more
    Hints,
    Quality,
    /// Speed or sharpness
    Pace,
    Shake,
    Screen,
    /// Of everything
    Volume,
    Music,
    /// Voices of the forest
    Forest,
    Effects,
}

/// The options stand in sections, so that none of them needs more room than a screen has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Game,
    Picture,
    Sound,
    Keys,
    /// A name of its own for whoever looks for it in a language that he does not understand
    Language,
}

impl Section {
    /// Whoever plays with fingers has no keys to change.
    pub fn all(is_touch: bool) -> &'static [Self] {
        if is_touch {
            &[Self::Game, Self::Picture, Self::Sound, Self::Language]
        } else {
            &[Self::Game, Self::Picture, Self::Sound, Self::Keys, Self::Language]
        }
    }

    /// What can be set there. The keys have rows of their own.
    pub fn choices(self) -> &'static [Choice] {
        match self {
            Self::Game => &[Choice::Difficulty, Choice::Calm, Choice::Letters, Choice::Hints],
            Self::Picture => &[Choice::Quality, Choice::Pace, Choice::Shake, Choice::Screen],
            Self::Sound => &[Choice::Volume, Choice::Music, Choice::Forest, Choice::Effects],
            Self::Keys => &[],
            Self::Language => &[Choice::Language],
        }
    }
}

/// Which part is shown of the pages that have several. Nobody keeps it: a page begins anew whenever it opens.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Part {
    pub section: Section,
    /// Whose superpowers
    pub hero: HeroId,
}

impl Part {
    /// How the pages begin for a player with this hero.
    pub fn of(hero: HeroId) -> Self {
        Self {
            section: Section::default(),
            hero,
        }
    }

    /// The section on the page. That of the keys is gone as soon as somebody touches the screen.
    pub fn section(self, is_touch: bool) -> Section {
        let is_there = Section::all(is_touch).contains(&self.section);
        if is_there { self.section } else { Section::default() }
    }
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

/// The difficulty that the player has chosen in the main menu for the saved game, which gets it with *Continua*.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Wish(pub Option<Difficulty>);

impl Wish {
    /// The game that *Continua* brings.
    pub fn granted(self, saved: &SavedGame) -> Option<Progress> {
        let mut game = saved.0.clone()?;
        game.difficulty = self.0.unwrap_or(game.difficulty);
        Some(game)
    }
}

/// For the player there is one difficulty: of the running game, otherwise of the one that *Continua* brings, otherwise of the next new one.
/// Every page shows this one, and every step begins there.
pub fn difficulty(running: Option<&Progress>, saved: Option<&Progress>, settings: &Settings) -> Difficulty {
    running.or(saved).map_or(settings.difficulty, |game| game.difficulty)
}

pub fn build(app: &mut App) {
    app.init_resource::<Wish>().insert_resource(Part::of(HeroId::ALL[0]));
}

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

/// *Ultra* is only there for machines that can draw it.
fn qualities(offers: Offers) -> &'static [Quality] {
    let count = Quality::ALL.len() - usize::from(!offers.ultra);
    &Quality::ALL[..count]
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

/// The language of all texts: the one that the player has chosen, otherwise the one that the device has brought.
pub fn language(settings: &Settings) -> Language {
    settings.language.unwrap_or_else(ts_i18n::language)
}

/// How many steps of the scale are lit.
pub fn steps(level: f32) -> u8 {
    (level.clamp(0.0, 1.0) * f32::from(STEPS)).round() as u8
}

/// The settings after a change. Full screen belongs to the window and not to them, and what a page shows belongs to [`Part`].
pub fn changed(settings: &Settings, choice: Choice, change: Change, offers: Offers) -> Settings {
    let mut settings = settings.clone();
    match choice {
        Choice::Difficulty => settings.difficulty = other(Difficulty::ALL, settings.difficulty, change),
        Choice::Language => settings.language = Some(other(Language::ALL, language(&settings), change)),
        Choice::Quality => settings.quality = other(qualities(offers), settings.quality, change),
        Choice::Pace => settings.is_smooth = other(&[true, false], settings.is_smooth, change),
        Choice::Calm => settings.is_calm = other(&[false, true], settings.is_calm, change),
        Choice::Letters => settings.has_large_texts = other(&[false, true], settings.has_large_texts, change),
        // This is done and not chosen: an arrow does nothing.
        Choice::Hints if change == Change::Next => settings.learnt.clear(),
        Choice::Shake => settings.camera_shake = level(settings.camera_shake, change),
        Choice::Volume => settings.volume = level(settings.volume, change),
        Choice::Music => settings.music = level(settings.music, change),
        Choice::Forest => settings.ambience = level(settings.ambience, change),
        Choice::Effects => settings.effects = level(settings.effects, change),
        Choice::Hints | Choice::Section | Choice::Hero | Choice::Screen => {}
    }
    settings
}

pub fn apply(
    mut chosen: MessageReader<Chosen>,
    mut options: ResMut<Options>,
    phase: Option<Res<State<Phase>>>,
    mut game: Option<ResMut<Game>>,
    saved: Res<SavedGame>,
    mut wish: ResMut<Wish>,
    mut full_screen: FullScreen,
    mut pages: ResMut<Pages>,
    offers: Res<Offers>,
    (form, mut part, mut rolled): (Res<Form>, ResMut<Part>, ResMut<Rolled>),
) {
    for Chosen(action) in chosen.read() {
        let Action::Change(choice, change) = *action else {
            continue;
        };
        pages.is_stale = true;
        match choice {
            Choice::Section => {
                let now = part.section(form.is_touch);
                part.section = other(Section::all(form.is_touch), now, change);
                *rolled = Rolled::default();
                continue;
            }
            Choice::Hero => {
                part.hero = other(HeroId::ALL, part.hero, change);
                *rolled = Rolled::default();
                continue;
            }
            Choice::Screen => {
                let now = full_screen.is_on();
                full_screen.set(other(&[false, true], now, change));
                continue;
            }
            _ => {}
        }
        let mut settings = options.0.clone();
        if choice == Choice::Difficulty {
            let running = game.as_ref().filter(|_| phase.is_some()).map(|game| &game.0);
            settings.difficulty = difficulty(running, wish.granted(&saved).as_ref(), &settings);
        }
        settings = changed(&settings, choice, change, *offers);
        if choice == Choice::Difficulty {
            match &mut game {
                Some(game) if phase.is_some() => game.0.difficulty = settings.difficulty,
                _ => wish.0 = saved.0.as_ref().map(|_| settings.difficulty),
            }
        }
        // Only a real change is stored.
        if options.0 != settings {
            options.0 = settings;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(settings: &Settings, choice: Choice, change: Change) -> Settings {
        super::changed(settings, choice, change, Offers::default())
    }

    #[test]
    fn the_highest_quality_is_only_there_for_machines_that_can_draw_it() {
        let best = |offers| {
            let most = Change::To(u8::MAX);
            super::changed(&Settings::default(), Choice::Quality, most, offers).quality
        };
        assert_eq!(best(Offers { ultra: true }), Quality::Ultra);
        assert_eq!(best(Offers { ultra: false }), Quality::Alto);
    }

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
    fn there_is_one_difficulty_and_the_running_game_decides_it() {
        let game = |difficulty| Progress::new(ts_core::HeroId::Zeno, difficulty, 1);
        let saved = SavedGame(Some(game(Difficulty::Medio)));
        let shown = |running: Option<&Progress>, wish: Wish, saved: &SavedGame| {
            difficulty(running, wish.granted(saved).as_ref(), &Settings::default())
        };
        let (none, easier) = (Wish(None), Wish(Some(Difficulty::Facile)));
        let running = game(Difficulty::Difficile);
        assert_eq!(shown(Some(&running), easier, &saved), Difficulty::Difficile);
        assert_eq!(shown(None, none, &saved), Difficulty::Medio);
        assert_eq!(shown(None, easier, &saved), Difficulty::Facile);
        assert_eq!(shown(None, none, &SavedGame(None)), Settings::default().difficulty);
        // The wish changes nothing else in the saved game.
        assert_eq!(easier.granted(&saved), Some(game(Difficulty::Facile)));
    }

    #[test]
    fn a_choice_changes_nothing_else() {
        let settings = Settings::default();
        let expected = Settings {
            is_smooth: false,
            ..Settings::default()
        };
        assert_eq!(changed(&settings, Choice::Pace, Change::Next), expected);
        for choice in [Choice::Screen, Choice::Section, Choice::Hero] {
            assert_eq!(changed(&settings, choice, Change::Next), settings);
        }
        let usual = Settings::default;
        for (choice, expected) in [
            (
                Choice::Calm,
                Settings {
                    is_calm: true,
                    ..usual()
                },
            ),
            (
                Choice::Letters,
                Settings {
                    has_large_texts: true,
                    ..usual()
                },
            ),
            // After everything comes nothing.
            (Choice::Music, Settings { music: 0.0, ..usual() }),
            (
                Choice::Forest,
                Settings {
                    ambience: 0.0,
                    ..usual()
                },
            ),
            (
                Choice::Effects,
                Settings {
                    effects: 0.0,
                    ..usual()
                },
            ),
        ] {
            assert_eq!(changed(&settings, choice, Change::Next), expected, "{choice:?}");
        }
    }

    #[test]
    fn the_hints_come_back_only_when_somebody_asks_for_them() {
        let settings = Settings {
            learnt: vec!["impara-corri".into()],
            ..Settings::default()
        };
        assert_eq!(changed(&settings, Choice::Hints, Change::Less), settings);
        assert_eq!(changed(&settings, Choice::Hints, Change::More), settings);
        assert_eq!(changed(&settings, Choice::Hints, Change::Next).learnt, [""; 0]);
    }

    #[test]
    fn every_choice_stands_in_one_section_and_none_has_more_than_four() {
        let mut all = Vec::<Choice>::new();
        for section in Section::all(false) {
            let choices = section.choices();
            assert!(choices.len() <= 4, "{section:?} needs more room than a phone has");
            all.extend(choices);
        }
        for (index, choice) in all.iter().enumerate() {
            assert!(!all[..index].contains(choice), "{choice:?} is there twice");
        }
        assert_eq!(all.len(), 13);
        assert!(!Section::all(true).contains(&Section::Keys), "fingers have no keys");
        let part = Part {
            section: Section::Keys,
            hero: HeroId::Zeno,
        };
        assert_eq!(
            (part.section(false), part.section(true)),
            (Section::Keys, Section::Game)
        );
    }
}
