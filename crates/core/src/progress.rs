//! What the single saved game and the settings contain.

use serde::{Deserialize, Serialize};

use crate::HeroId;
use crate::cast::keyed;

/// Ancient seeds to be found before the heart of the forest can be rekindled.
pub const SEEDS: u8 = 3;

keyed! {
    /// Affects enemies that appear after the change (plan 5.6). The default is `Facile`.
    Difficulty { Facile = "facile", Medio = "medio", Difficile = "difficile" }
}

keyed! {
    /// `Auto` follows the measured speed of the machine.
    Quality { Auto = "auto", Basso = "basso", Medio = "medio", Alto = "alto" }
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
            seconds_played: 0.0,
        }
    }

    pub fn has_seed(&self, seed: u8) -> bool {
        self.seeds_found & (1 << seed) != 0
    }

    pub fn seed_count(&self) -> u8 {
        self.seeds_found.count_ones() as u8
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
    /// From 0 to 1.
    pub volume: f32,
    pub camera_shake: f32,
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
            camera_shake: 0.6,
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
