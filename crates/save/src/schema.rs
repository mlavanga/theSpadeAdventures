//! Versions of the content, and how an old one becomes a new one.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use thiserror::Error;
use ts_core::{Progress, Settings};

use crate::Document;

/// Turns the content of one version into that of the next one. It works on plain JSON, because the types of old versions are gone.
pub type Step = fn(&mut Map<String, Value>);

/// From version 1 to 2, from 2 to 3 and so on.
const SAVE_STEPS: &[Step] = &[altar_beside_place];
const SETTINGS_STEPS: &[Step] = &[];

pub const SAVE: Schema<Progress> = Schema::new(SAVE_STEPS, sound_progress);
pub const SETTINGS: Schema<Settings> = Schema::new(SETTINGS_STEPS, sound_settings);

/// Version 1 knew one place, where the hero went on and also got up after a defeat. At first it did not know either which places had been
/// found and whether the game was won.
fn altar_beside_place(game: &mut Map<String, Value>) {
    let place = game.get("place").cloned().unwrap_or_default();
    game.insert("altar".into(), place);
    game.entry("places_found").or_insert(Value::Array(Vec::new()));
    game.entry("is_won").or_insert(Value::Bool(false));
}

/// Reads and writes one kind of content.
pub struct Schema<T: 'static> {
    steps: &'static [Step],
    /// Brings back into its limits what a fault elsewhere may have left: whatever is loaded has to be playable.
    sound: fn(T) -> T,
}

/// The document is intact, but this game cannot use it.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum Unreadable {
    #[error("written by a newer game: version {found}, this one knows up to {known}")]
    TooNew { found: u32, known: u32 },
    #[error("version {version} does not fit: {reason}")]
    Shape { version: u32, reason: String },
}

impl<T: Clone + Serialize + DeserializeOwned> Schema<T> {
    pub const fn new(steps: &'static [Step], sound: fn(T) -> T) -> Self {
        Self { steps, sound }
    }

    /// The newest version, the one that is written.
    pub const fn version(&self) -> u32 {
        self.steps.len() as u32 + 1
    }

    pub fn write(&self, value: &T) -> Document {
        // Both types consist of numbers, names and lists, and JSON has a form for each of them. What is not a number is gone by now.
        let content = serde_json::to_string(&(self.sound)(value.clone())).unwrap_or_else(|_| "null".into());
        Document::new(self.version(), content)
    }

    pub fn read(&self, document: &Document) -> Result<T, Unreadable> {
        let (version, known) = (document.version, self.version());
        if version > known {
            return Err(Unreadable::TooNew { found: version, known });
        }
        let shape = |reason: String| Unreadable::Shape { version, reason };
        let mut content: Map<String, Value> =
            serde_json::from_str(&document.content).map_err(|error| shape(error.to_string()))?;
        let first = version
            .checked_sub(1)
            .ok_or_else(|| shape("versions start at 1".into()))?;
        for step in &self.steps[first as usize..] {
            step(&mut content);
        }
        serde_json::from_value(Value::Object(content))
            .map(self.sound)
            .map_err(|error| shape(error.to_string()))
    }
}

fn share(value: f32, otherwise: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        otherwise
    }
}

fn sound_progress(game: Progress) -> Progress {
    // Nobody starts dead.
    let life = share(game.life, 1.0);
    // The start of the forest is always a good place.
    let sound = |place: Option<[f32; 3]>| place.filter(|place| place.iter().all(|axis| axis.is_finite()));
    Progress {
        weapon: game.weapon.min(1),
        level: game.level.max(1),
        life: if life > 0.0 { life } else { 1.0 },
        energy: share(game.energy, 1.0),
        place: sound(game.place),
        altar: sound(game.altar),
        seconds_played: if game.seconds_played.is_finite() {
            game.seconds_played.max(0.0)
        } else {
            0.0
        },
        ..game
    }
}

fn sound_settings(settings: Settings) -> Settings {
    let usual = Settings::default();
    Settings {
        volume: share(settings.volume, usual.volume),
        camera_shake: share(settings.camera_shake, usual.camera_shake),
        ..settings
    }
}

#[cfg(test)]
mod tests {
    use ts_core::{Difficulty, HeroId, Quality};

    use super::*;

    fn game() -> Progress {
        Progress {
            weapon: 1,
            level: 6,
            life: 0.123_456_79,
            place: Some([12.5, -3.25, 1e-30]),
            altar: Some([-7.75, 0.0, 41.0]),
            seeds_found: 0b101,
            seconds_played: 1234.567,
            // JSON readers that count with floating point numbers would lose the last digits.
            ..Progress::new(HeroId::Zeno, Difficulty::Medio, u64::MAX - 1)
        }
    }

    #[test]
    fn a_game_and_settings_come_back_bit_for_bit() {
        let text = SAVE.write(&game()).to_text();
        assert_eq!(SAVE.read(&Document::from_text(&text).unwrap()), Ok(game()));
        let settings = Settings {
            quality: Quality::Alto,
            volume: 0.3,
            learnt: vec!["impara-corri".into()],
            ..Settings::default()
        };
        assert_eq!(SETTINGS.read(&SETTINGS.write(&settings)), Ok(settings));
    }

    #[test]
    fn the_very_first_games_can_still_be_continued() {
        let content = r#"{"hero":"iara","weapon":1,"difficulty":"medio","seed":7,"level":3,"experience":20,"life":0.5,"energy":1.0,
            "place":[1.0,2.0,3.0],"seeds_found":1,"enemies_defeated":9,"seconds_played":600.0}"#;
        let game = SAVE.read(&Document::new(1, content.into())).unwrap();
        assert_eq!(
            (game.level, game.place, game.altar),
            (3, game.altar, Some([1.0, 2.0, 3.0]))
        );
        assert!(game.places_found.is_empty() && !game.is_won);
    }

    #[test]
    fn a_later_version_is_named_and_not_guessed() {
        let document = Document::new(SAVE.version() + 1, "{}".into());
        assert_eq!(SAVE.read(&document), Err(Unreadable::TooNew { found: 3, known: 2 }));
    }

    #[test]
    fn content_that_does_not_fit_is_an_error() {
        for content in ["null", "[]", "{}", r#"{"hero":"nessuno"}"#, "", "{"] {
            for version in [0, 1] {
                let document = Document::new(version, content.into());
                assert!(
                    matches!(SAVE.read(&document), Err(Unreadable::Shape { .. })),
                    "{content}"
                );
            }
        }
        let deep = "[".repeat(100_000);
        assert!(SAVE.read(&Document::new(1, deep)).is_err());
    }

    #[test]
    fn whatever_is_loaded_can_be_played() {
        let broken = Progress {
            weapon: 9,
            level: 0,
            life: 0.0,
            energy: f32::NAN,
            place: Some([1.0, f32::INFINITY, 1.0]),
            altar: Some([f32::NAN; 3]),
            seconds_played: f32::NAN,
            ..game()
        };
        let loaded = SAVE.read(&SAVE.write(&broken)).unwrap();
        assert_eq!((loaded.weapon, loaded.level), (1, 1));
        assert_eq!((loaded.place, loaded.altar), (None, None));
        assert_eq!((loaded.life, loaded.energy, loaded.seconds_played), (1.0, 1.0, 0.0));
        let loud = Settings {
            volume: 40.0,
            camera_shake: f32::NAN,
            ..Settings::default()
        };
        let loaded = SETTINGS.read(&SETTINGS.write(&loud)).unwrap();
        assert_eq!(
            (loaded.volume, loaded.camera_shake),
            (1.0, Settings::default().camera_shake)
        );
    }
}
