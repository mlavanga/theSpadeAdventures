//! The rules of the store, the same with a database and with files.

#![expect(clippy::unwrap_used, reason = "the helpers of a test may stop it")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Barrier;

use ts_core::{Difficulty, HeroId, Progress};
use ts_save::{Backend, Document, Reading, SAVE, Slot, Store, StoreError, Trouble, Written};

const BACKENDS: [Backend; 2] = [Backend::Sqlite, Backend::Json];

fn game(level: u32) -> Document {
    SAVE.write(&Progress {
        level,
        ..Progress::new(HeroId::Toro, Difficulty::Facile, 5)
    })
}

fn level(reading: &Reading) -> Option<u32> {
    let document = reading.document.as_ref()?;
    Some(SAVE.read(document).expect("a game").level)
}

fn stored(written: Result<Written, StoreError>) -> u64 {
    match written.expect("the medium works") {
        Written::Stored { revision } => revision,
        Written::Stale(reading) => panic!("stale: {reading:?}"),
    }
}

/// The file that holds the saved game.
fn file(backend: Backend, folder: &Path) -> PathBuf {
    folder.join(match backend {
        Backend::Sqlite => "thespade.db",
        Backend::Json => "save.json",
    })
}

fn backup(backend: Backend, folder: &Path) -> PathBuf {
    folder.join(match backend {
        Backend::Sqlite => "thespade.backup.db",
        Backend::Json => "save.backup.json",
    })
}

fn with_both(test: impl Fn(Backend, &Path)) {
    for backend in BACKENDS {
        let folder = tempfile::tempdir().unwrap();
        // The folder itself does not exist yet, as on the first start.
        test(backend, &folder.path().join("data"));
    }
}

#[test]
fn a_game_survives_the_program() {
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        let empty = store.read(Slot::Save).unwrap();
        assert_eq!((empty.document, empty.revision, empty.trouble), (None, 0, None));
        assert_eq!(stored(store.replace(Slot::Save, Some(0), &game(2))), 1);
        assert_eq!(stored(store.replace(Slot::Save, Some(1), &game(3))), 2);
        drop(store);
        let reading = Store::new(backend, folder).read(Slot::Save).unwrap();
        assert_eq!(
            (level(&reading), reading.revision, reading.trouble.clone()),
            (Some(3), 2, None)
        );
        assert!(reading.document.unwrap().saved_at > 1_700_000_000);
    });
}

#[test]
fn whoever_has_not_seen_the_last_change_is_told_about_it() {
    with_both(|backend, folder| {
        let (laptop, tablet) = (Store::new(backend, folder), Store::new(backend, folder));
        stored(laptop.replace(Slot::Save, Some(0), &game(2)));
        let Written::Stale(reading) = tablet.replace(Slot::Save, Some(0), &game(9)).unwrap() else {
            panic!("the tablet has replaced a game that it did not know");
        };
        assert_eq!((level(&reading), reading.revision), (Some(2), 1));
        assert_eq!(stored(tablet.replace(Slot::Save, Some(1), &game(9))), 2);
        assert_eq!(
            stored(tablet.replace(Slot::Save, None, &game(10))),
            3,
            "without a condition"
        );
    });
}

#[test]
fn a_repeated_message_changes_nothing() {
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        stored(store.replace(Slot::Save, Some(0), &game(2)));
        assert_eq!(stored(store.replace(Slot::Save, Some(1), &game(3))), 2);
        assert_eq!(
            stored(store.replace(Slot::Save, Some(1), &game(3))),
            2,
            "the answer got lost"
        );
        fs::write(file(backend, folder), "").unwrap();
        assert_eq!(
            level(&store.read(Slot::Save).unwrap()),
            Some(2),
            "the backup is the game before"
        );
    });
}

#[test]
fn an_emptied_slot_stays_empty_and_its_revision_goes_on() {
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        stored(store.replace(Slot::Save, None, &game(2)));
        assert_eq!(stored(store.clear(Slot::Save, Some(1))), 2);
        let reading = store.read(Slot::Save).unwrap();
        assert_eq!((reading.document, reading.revision, reading.trouble), (None, 2, None));
        assert!(matches!(
            store.replace(Slot::Save, Some(1), &game(3)),
            Ok(Written::Stale(_))
        ));
        assert_eq!(stored(store.replace(Slot::Save, Some(2), &game(3))), 3);
    });
}

#[test]
fn settings_and_game_do_not_touch_each_other() {
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        let settings = Document::new(1, r#"{"volume":0.2}"#.into());
        stored(store.replace(Slot::Save, None, &game(4)));
        stored(store.replace(Slot::Settings, None, &settings));
        stored(store.clear(Slot::Save, None));
        let reading = store.read(Slot::Settings).unwrap();
        assert_eq!(
            reading.document.map(|document| document.content),
            Some(settings.content)
        );
    });
}

#[test]
fn damaged_data_gives_way_to_the_backup_copy_and_is_reported() {
    let damage: [(&str, fn(&Path)); 4] = [
        ("emptied by the file system", |file| fs::write(file, "").unwrap()),
        ("overwritten", |file| {
            fs::write(file, "??? kein JSON, keine Datenbank \u{1F333} ".repeat(400)).unwrap()
        }),
        ("cut in half", |file| {
            let bytes = fs::read(file).unwrap();
            fs::write(file, &bytes[..bytes.len() / 2]).unwrap();
        }),
        ("gone", |file| fs::remove_file(file).unwrap()),
    ];
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        let settings = Document::new(1, r#"{"volume":0.2}"#.into());
        for (what, damage) in damage {
            let _ = fs::remove_dir_all(folder);
            for volume in [r#"{"volume":0.1}"#, r#"{"volume":0.3}"#] {
                stored(store.replace(Slot::Settings, None, &Document::new(1, volume.into())));
            }
            stored(store.replace(Slot::Settings, None, &settings));
            stored(store.replace(Slot::Save, None, &game(2)));
            stored(store.replace(Slot::Save, None, &game(3)));
            damage(&file(backend, folder));
            let reading = store.read(Slot::Save).unwrap();
            assert_eq!(level(&reading), Some(2), "{backend:?} {what}");
            assert!(
                matches!(reading.trouble, Some(Trouble::Restored(_))),
                "{backend:?} {what}"
            );
            // It is repaired: the next look finds nothing wrong, and the player who had saved last goes on without a question.
            assert_eq!(store.read(Slot::Save).unwrap().trouble, None, "{backend:?} {what}");
            assert_eq!(
                stored(store.replace(Slot::Save, Some(2), &game(4))),
                3,
                "{backend:?} {what}"
            );
            assert!(
                store.read(Slot::Settings).unwrap().document.is_some(),
                "{backend:?} {what}"
            );
        }
    });
}

#[test]
fn if_both_copies_are_damaged_a_new_game_can_still_be_saved() {
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        stored(store.replace(Slot::Save, None, &game(2)));
        stored(store.replace(Slot::Save, None, &game(3)));
        for file in [file(backend, folder), backup(backend, folder)] {
            fs::write(file, "x".repeat(5000)).unwrap();
        }
        let reading = store.read(Slot::Save).unwrap();
        assert!(matches!(reading.trouble, Some(Trouble::Lost(_))));
        assert_eq!((reading.document, reading.revision), (None, 0));
        stored(store.replace(Slot::Save, Some(0), &game(1)));
        stored(store.replace(Slot::Save, Some(1), &game(2)));
        assert_eq!(level(&store.read(Slot::Save).unwrap()), Some(2));
        fs::remove_file(file(backend, folder)).unwrap();
        assert_eq!(
            level(&store.read(Slot::Save).unwrap()),
            Some(1),
            "there is a backup again"
        );
    });
}

#[test]
fn a_changed_row_is_noticed() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::new(Backend::Sqlite, folder.path());
    stored(store.replace(Slot::Save, None, &game(2)));
    stored(store.replace(Slot::Save, None, &game(3)));
    for order in [
        "UPDATE save_slot SET payload = replace(payload, 'toro', 'zeno')",
        "UPDATE save_slot SET payload = x'00ff'",
        "UPDATE save_slot SET schema_version = -4",
    ] {
        let database = rusqlite::Connection::open(folder.path().join("thespade.db")).unwrap();
        database.execute(order, []).unwrap();
        let reading = store.read(Slot::Save).unwrap();
        assert!(matches!(reading.trouble, Some(Trouble::Restored(_))), "{order}");
        assert_eq!(level(&reading), Some(2), "{order}");
    }
}

#[test]
fn the_database_has_no_room_for_a_second_game() {
    let folder = tempfile::tempdir().unwrap();
    stored(Store::new(Backend::Sqlite, folder.path()).replace(Slot::Save, None, &game(2)));
    let database = rusqlite::Connection::open(folder.path().join("thespade.db")).unwrap();
    let second =
        "INSERT INTO save_slot SELECT 2, revision, schema_version, updated_at, payload, checksum FROM save_slot";
    assert!(database.execute(second, []).unwrap_err().to_string().contains("CHECK"));
}

#[test]
fn of_two_writers_at_once_one_wins_and_the_other_one_knows() {
    const WRITERS: u32 = 4;
    const ROUNDS: u64 = 12;
    with_both(|backend, folder| {
        let start = Barrier::new(WRITERS as usize);
        let wins: u64 = std::thread::scope(|scope| {
            let writer = |number: u32| {
                let start = &start;
                move || {
                    // Each has a store of its own, like two programs.
                    let store = Store::new(backend, folder);
                    (0..ROUNDS)
                        .filter(|round| {
                            start.wait();
                            let game = game(1 + number + WRITERS * *round as u32);
                            matches!(
                                store.replace(Slot::Save, Some(*round), &game),
                                Ok(Written::Stored { .. })
                            )
                        })
                        .count() as u64
                }
            };
            let writers: Vec<_> = (0..WRITERS).map(|number| scope.spawn(writer(number))).collect();
            writers.into_iter().map(|writer| writer.join().unwrap()).sum()
        });
        assert_eq!(wins, ROUNDS, "{backend:?}");
        let reading = Store::new(backend, folder).read(Slot::Save).unwrap();
        assert_eq!((reading.revision, reading.trouble), (ROUNDS, None), "{backend:?}");
    });
}

#[test]
fn a_medium_that_does_not_work_is_an_error_and_no_crash() {
    let folder = tempfile::tempdir().unwrap();
    let blocked = folder.path().join("a-file");
    fs::write(&blocked, "").unwrap();
    for backend in BACKENDS {
        let store = Store::new(backend, &blocked);
        let written = store.replace(Slot::Save, None, &game(2));
        assert!(
            matches!(written, Err(StoreError::Unavailable(_))),
            "{backend:?}: {written:?}"
        );
    }
}

#[test]
fn a_write_that_was_interrupted_leaves_the_old_game() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::new(Backend::Json, folder.path());
    stored(store.replace(Slot::Save, None, &game(2)));
    // The power went out before the new file got its name.
    fs::write(folder.path().join("save.new"), "{\"version\": 1, ").unwrap();
    assert_eq!(level(&store.read(Slot::Save).unwrap()), Some(2));
    stored(store.replace(Slot::Save, Some(1), &game(3)));
    assert_eq!(level(&store.read(Slot::Save).unwrap()), Some(3));
    assert!(!folder.path().join("save.new").exists());
}

#[test]
fn a_store_in_memory_follows_the_same_rules_and_forgets() {
    let store = Store::in_memory();
    assert_eq!(stored(store.replace(Slot::Save, Some(0), &game(2))), 1);
    assert_eq!(stored(store.replace(Slot::Save, Some(1), &game(3))), 2);
    assert_eq!(level(&store.read(Slot::Save).unwrap()), Some(3));
    let stale = store.replace(Slot::Save, Some(1), &game(9)).unwrap();
    assert!(matches!(stale, Written::Stale(reading) if level(&reading) == Some(3)));
    assert_eq!(Store::in_memory().read(Slot::Save).unwrap().document, None);
}
