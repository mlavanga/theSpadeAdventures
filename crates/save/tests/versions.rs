//! What this game saves has to load in every later one. `samples/v<version>/` keeps the data folder of each version that players have had.
//!
//! When the content of a saved game changes: append the step to `SAVE_STEPS`, then write the sample of the new version with
//! `cargo test -p ts_save --test versions -- --ignored` and never change it again.

#![expect(clippy::unwrap_used, reason = "the helpers of a test may stop it")]

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_core::{Difficulty, Errand, HeroId, Progress, Quality, Settings};
use ts_save::{Backend, Document, SAVE, SETTINGS, Schema, Slot, Step, Store, Trouble};

const BACKENDS: [Backend; 2] = [Backend::Sqlite, Backend::Json];

/// What is in the samples. Fields that a later version adds get what its step gives them.
fn game() -> Progress {
    Progress {
        weapon: 1,
        level: 7,
        experience: 42,
        life: 0.625,
        energy: 0.3,
        place: Some([-31.25, 12.5, 88.0]),
        altar: Some([-31.25, 12.5, 88.0]),
        seeds_found: 0b110,
        places_found: vec!["luogo-villaggio".into(), "luogo-tana".into()],
        is_won: true,
        enemies_defeated: 23,
        errands: vec![Errand {
            name: "passi".into(),
            step: Errand::DONE,
            count: 0,
        }],
        sap: 3,
        map: 1,
        seconds_played: 1874.5,
        ..Progress::new(HeroId::Iara, Difficulty::Medio, 16_045_690_984_503_098_046)
    }
}

fn settings() -> Settings {
    Settings {
        difficulty: Difficulty::Medio,
        quality: Quality::Alto,
        is_smooth: false,
        volume: 0.45,
        camera_shake: 0.0,
        ..Settings::default()
    }
}

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("samples")
}

/// The data folder of a player who has had this version. The original stays as it is.
fn installed(version: u32) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(samples().join(format!("v{version}"))).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), folder.path().join(entry.file_name())).unwrap();
    }
    folder
}

fn document(version: u32, backend: Backend, slot: Slot) -> Document {
    let folder = installed(version);
    let reading = Store::new(backend, folder.path()).read(slot).unwrap();
    assert_eq!(reading.trouble, None, "{backend:?}, version {version}");
    reading.document.expect("the sample has both slots")
}

#[test]
fn saved_games_and_settings_of_every_version_load() {
    let newest = SAVE.version().max(SETTINGS.version());
    for version in 1..=newest {
        for backend in BACKENDS {
            let read = SAVE.read(&document(version, backend, Slot::Save));
            assert_eq!(read, Ok(game()), "{backend:?}, version {version}");
            let read = SETTINGS.read(&document(version, backend, Slot::Settings));
            assert_eq!(read, Ok(settings()), "{backend:?}, version {version}");
        }
    }
}

/// Another history after version 1, to see what a step can do: the world has several areas, and what was a number has got a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LaterGame {
    hero: HeroId,
    level: u32,
    seed: u64,
    place: Option<LaterPlace>,
    seeds: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LaterPlace {
    area: String,
    at: [f32; 3],
}

/// From version 1 to version 2: the whole migration.
fn areas_and_named_seeds(game: &mut Map<String, Value>) {
    if let Some(place) = game.get_mut("place").filter(|place| !place.is_null()) {
        *place = json!({ "area": "foresta", "at": place });
    }
    let found = game
        .remove("seeds_found")
        .and_then(|bits| bits.as_u64())
        .unwrap_or_default();
    let names = ["fango", "radici", "chioma"].iter().enumerate();
    let found: Vec<_> = names
        .filter(|(seed, _)| found & (1 << seed) != 0)
        .map(|(_, name)| *name)
        .collect();
    game.insert("seeds".into(), json!(found));
}

/// From version 2 to version 3, to see that steps follow each other.
fn a_better_start(game: &mut Map<String, Value>) {
    let level = game.get("level").and_then(Value::as_u64).unwrap_or(1);
    game.insert("level".into(), json!(level + 1));
}

const TO_2: &[Step] = &[areas_and_named_seeds];
const TO_3: &[Step] = &[areas_and_named_seeds, a_better_start];

#[test]
fn imaginary_versions_load_the_game_of_version_1() {
    let later = Schema::<LaterGame>::new(TO_2, |game| game);
    let expected = LaterGame {
        hero: HeroId::Iara,
        level: 7,
        seed: game().seed,
        place: Some(LaterPlace {
            area: "foresta".into(),
            at: [-31.25, 12.5, 88.0],
        }),
        seeds: vec!["radici".into(), "chioma".into()],
    };
    for backend in BACKENDS {
        let old = document(1, backend, Slot::Save);
        assert_eq!(later.read(&old), Ok(expected.clone()));
        let much_later = Schema::<LaterGame>::new(TO_3, |game| game);
        assert_eq!(much_later.read(&old).unwrap().level, 8);
        // What version 2 writes needs no step in version 2 and only the second one in version 3.
        let new = later.write(&expected);
        assert_eq!((new.version, later.read(&new)), (2, Ok(expected.clone())));
        assert_eq!(much_later.read(&new).unwrap().level, 8);
        // A game that knows less refuses it and does not damage it.
        let newer = much_later.write(&expected);
        assert!(later.read(&newer).unwrap_err().to_string().contains("newer"));
    }
}

#[test]
fn a_damaged_sample_is_no_reason_to_lose_the_settings() {
    let folder = installed(1);
    std::fs::write(folder.path().join("save.json"), "{").unwrap();
    let store = Store::new(Backend::Json, folder.path());
    assert!(matches!(
        store.read(Slot::Save).unwrap().trouble,
        Some(Trouble::Lost(_))
    ));
    let document = store.read(Slot::Settings).unwrap().document.unwrap();
    assert_eq!(SETTINGS.read(&document), Ok(settings()));
}

#[test]
#[ignore = "writes the sample of the newest version, once"]
fn write_the_sample_of_this_version() {
    let folder = samples().join(format!("v{}", SAVE.version().max(SETTINGS.version())));
    assert!(!folder.exists(), "players may have this version already");
    for backend in BACKENDS {
        let store = Store::new(backend, &folder);
        store.replace(Slot::Save, None, &SAVE.write(&game())).unwrap();
        store
            .replace(Slot::Settings, None, &SETTINGS.write(&settings()))
            .unwrap();
    }
    std::fs::remove_file(folder.join("thespade.lock")).unwrap();
}
