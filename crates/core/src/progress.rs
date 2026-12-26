//! What the single saved game and the settings contain.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::cast::keyed;
use crate::{Bound, EnemyKind, HeroId};

/// Ancient seeds to be found before the heart of the forest can be rekindled.
pub const SEEDS: u8 = 3;
/// The forest of this program. Whoever moves places in `assets/data/world.ron` raises it: then nobody wakes up inside a tree.
pub const MAP: u32 = 2;

keyed! {
    /// Affects enemies that appear after the change (plan 5.6). The default is `Facile`.
    Difficulty { Facile = "facile", Medio = "medio", Difficile = "difficile" }
}

keyed! {
    /// `Auto` follows the measured speed of the machine. `Ultra` is only offered where the machine can do it.
    Quality { Auto = "auto", Basso = "basso", Medio = "medio", Alto = "alto", Ultra = "ultra" }
}

keyed! {
    /// The languages of all texts (`ts_i18n`). The key of each is its folder in `assets/i18n`, and what systems and browsers call it.
    Language { It = "it", En = "en", Es = "es" }
}

impl Language {
    /// The one for a device whose owner prefers these, the best one first: `es-MX`, `en_US.UTF-8`. Whoever prefers others gets along best with
    /// English. A device that says nothing gets the language in which the game was written.
    pub fn preferred<'a>(tags: impl IntoIterator<Item = &'a str>) -> Self {
        let mut has_said = false;
        for tag in tags {
            let word = tag.split(['-', '_', '.', '@']).next().unwrap_or_default();
            // `C` and `POSIX` are what computers have that nobody has ever told a language.
            if word.len() < 2 || word.eq_ignore_ascii_case("posix") {
                continue;
            }
            has_said = true;
            let known = Self::ALL
                .iter()
                .find(|language| word.eq_ignore_ascii_case(language.key()));
            if let Some(language) = known {
                return *language;
            }
        }
        if has_said { Self::En } else { Self::It }
    }
}

/// A quest that somebody has given to the hero.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Errand {
    /// Its name in `assets/data/quests.ron`.
    pub name: String,
    /// The task that is open, or [`Errand::DONE`].
    pub step: u8,
    /// How far that task is. What it counts depends on the task. In a finished first lesson, `passi`, it keeps what Mirta has said (`ts_quests`).
    pub count: u32,
}

impl Errand {
    /// The step of a quest that is finished.
    pub const DONE: u8 = u8::MAX;
}

/// One playthrough. The saved game is exactly this, plus version and checksum.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub hero: HeroId,
    /// Which of the two weapons is in hand: 0 or 1.
    pub weapon: u8,
    pub difficulty: Difficulty,
    /// Seed of everything random in this game, such as ambushes. The forest itself is always the same.
    pub seed: u64,
    pub level: u32,
    /// Experience gained since the last level.
    pub experience: u32,
    /// Share of full life and energy, from 0 to 1.
    pub life: f32,
    pub energy: f32,
    /// Where the hero stands, or `None` for the start of the forest.
    pub place: Option<[f32; 3]>,
    /// The last altar, where the hero gets up after a defeat, or `None` for the start of the forest.
    pub altar: Option<[f32; 3]>,
    /// Bit `n` is set once the ancient seed `n` has been found.
    pub seeds_found: u8,
    /// Keys of the places where the hero has been, the first one first, for example `luogo-fangaia`.
    pub places_found: Vec<String>,
    /// The seeds are planted and the heart of the forest burns again. The hero may stay in the forest.
    pub is_won: bool,
    pub enemies_defeated: u32,
    /// Bit `n` is set once the lord with this number has been beaten, see [`EnemyKind::lord`].
    pub bosses_defeated: u8,
    /// Quests that were accepted, finished ones as well, each of them once.
    pub errands: Vec<Errand>,
    /// The quest that the compass shows. `None`: the ancient seeds.
    pub follows: Option<String>,
    /// Flasks of Linfa that are full.
    pub sap: u8,
    /// The [`MAP`] for which `place` and `altar` were written.
    pub map: u32,
    pub seconds_played: f32,
}

impl Progress {
    pub fn new(hero: HeroId, difficulty: Difficulty, seed: u64) -> Self {
        Self {
            hero,
            weapon: 0,
            difficulty,
            seed,
            level: 1,
            experience: 0,
            life: 1.0,
            energy: 1.0,
            place: None,
            altar: None,
            seeds_found: 0,
            places_found: Vec::new(),
            is_won: false,
            enemies_defeated: 0,
            bosses_defeated: 0,
            errands: Vec::new(),
            follows: None,
            sap: 0,
            map: MAP,
            seconds_played: 0.0,
        }
    }

    pub fn has_seed(&self, seed: u8) -> bool {
        self.seeds_found & (1 << seed) != 0
    }

    pub fn seed_count(&self) -> u8 {
        self.seeds_found.count_ones() as u8
    }

    /// Whether this lord of a zone has been beaten.
    pub fn has_beaten(&self, boss: EnemyKind) -> bool {
        boss.lord().is_some_and(|lord| self.bosses_defeated & (1 << lord) != 0)
    }

    /// Notes that an enemy has been beaten, if it is one of the lords.
    pub fn beat(&mut self, enemy: EnemyKind) {
        if let Some(lord) = enemy.lord() {
            self.bosses_defeated |= 1 << lord;
        }
    }

    pub fn errand(&self, name: &str) -> Option<&Errand> {
        self.errands.iter().find(|errand| errand.name == name)
    }

    pub fn has_finished(&self, errand: &str) -> bool {
        self.errand(errand).is_some_and(|errand| errand.step == Errand::DONE)
    }
}

/// Kept apart from the saved game: they survive a new game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// What the player chose last, for the next new game. The running game follows [`Progress::difficulty`].
    pub difficulty: Difficulty,
    pub quality: Quality,
    /// 60 frames per second with fewer pixels, or 30 with more.
    pub is_smooth: bool,
    /// From 0 to 1: the one above all others, then the three kinds of sound.
    pub volume: f32,
    pub music: f32,
    pub ambience: f32,
    pub effects: f32,
    pub camera_shake: f32,
    /// The picture moves as little as possible.
    pub is_calm: bool,
    pub has_large_texts: bool,
    /// `None` until the player has chosen one: then all texts are in the language of the device.
    pub language: Option<Language>,
    /// The keys that the player has changed, by [`Control::key`](crate::Control::key). Unknown names do no harm.
    pub keys: BTreeMap<String, Bound>,
    /// Keys of the hints that this player does not need any more, for example `impara-corri`, each of them once.
    pub learnt: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Facile,
            quality: Quality::Auto,
            is_smooth: true,
            volume: 0.8,
            music: 1.0,
            ambience: 1.0,
            effects: 1.0,
            camera_shake: 0.6,
            is_calm: false,
            has_large_texts: false,
            language: None,
            keys: BTreeMap::new(),
            learnt: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_are_counted_once() {
        let mut progress = Progress::new(HeroId::Iara, Difficulty::Facile, 1);
        progress.seeds_found |= 1 << 2;
        progress.seeds_found |= 1 << 2;
        assert!(progress.has_seed(2) && !progress.has_seed(0));
        assert_eq!(progress.seed_count(), 1);
    }

    #[test]
    fn only_the_lords_are_noted() {
        let mut progress = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
        progress.beat(EnemyKind::TrollDiPietra);
        assert_eq!(progress.bosses_defeated, 0);
        progress.beat(EnemyKind::ReDellaFangaia);
        assert!(progress.has_beaten(EnemyKind::ReDellaFangaia));
        assert!(!progress.has_beaten(EnemyKind::Mapinguari) && !progress.has_beaten(EnemyKind::TrollDiPietra));
    }

    #[test]
    fn a_quest_is_finished_with_its_last_step() {
        let mut progress = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
        let errand = |step| Errand {
            name: "rami".into(),
            step,
            count: 0,
        };
        assert!(progress.errand("rami").is_none() && !progress.has_finished("rami"));
        progress.errands = vec![errand(1)];
        assert!(!progress.has_finished("rami"));
        progress.errands = vec![errand(Errand::DONE)];
        assert!(progress.has_finished("rami"));
    }

    #[test]
    fn everybody_gets_the_language_that_he_understands_best() {
        for (tags, language) in [
            (vec!["it-IT"], Language::It),
            (vec!["IT"], Language::It),
            (vec!["en_US.UTF-8"], Language::En),
            (vec!["es-419", "en-US"], Language::Es),
            (vec!["de-CH", "it-CH", "en"], Language::It),
            (vec!["de_DE.UTF-8"], Language::En),
            (vec!["C.UTF-8"], Language::It),
            (vec!["C", "POSIX", ""], Language::It),
            // Asturian and Italian Sign Language are neither Spanish nor Italian.
            (vec!["ast", "ise"], Language::En),
            (vec![], Language::It),
        ] {
            assert_eq!(Language::preferred(tags.iter().copied()), language, "{tags:?}");
        }
    }

    #[test]
    fn missing_settings_get_their_default() {
        let settings: Settings = serde_json::from_str(r#"{"volume":0.2}"#).unwrap();
        assert_eq!(
            settings,
            Settings {
                volume: 0.2,
                ..Settings::default()
            }
        );
    }
}
