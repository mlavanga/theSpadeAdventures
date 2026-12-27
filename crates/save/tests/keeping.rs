//! The rules of the store, the same with a database and with files.

#![expect(clippy::unwrap_used, reason = "the helpers of a test may stop it")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Barrier;

use ts_core::{Difficulty, HeroId, Progress, Rng};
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
    let damage: [(&str, fn(&Path)); 5] = [
        ("emptied by the file system", |file| fs::write(file, "").unwrap()),
        ("overwritten", |file| {
            fs::write(file, "??? kein JSON, keine Datenbank \u{1F333} ".repeat(400)).unwrap()
        }),
        ("cut in half", |file| {
            let bytes = fs::read(file).unwrap();
            fs::write(file, &bytes[..bytes.len() / 2]).unwrap();
        }),
        ("gone", |file| fs::remove_file(file).unwrap()),
        // One bit is another one. The text is no text any more.
        ("one letter", |file| {
            let mut bytes = fs::read(file).unwrap();
            let places: Vec<_> = (0..bytes.len())
                .filter(|at| bytes[*at..].starts_with(b"toro"))
                .collect();
            assert!(!places.is_empty());
            for at in places {
                bytes[at] |= 0x80;
            }
            fs::write(file, bytes).unwrap();
        }),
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

/// A disk that has worn out in one place, and a file system that finds a wrong checksum, answer every reading with the same error. This file
/// does so too.
#[cfg(target_os = "linux")]
#[test]
fn a_file_that_the_disk_cannot_read_gives_way_and_is_kept() {
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        for level in [2, 3] {
            stored(store.replace(Slot::Save, None, &game(level)));
        }
        let worn_out = |file: &Path| {
            fs::remove_file(file).unwrap();
            std::os::unix::fs::symlink("/proc/self/mem", file).unwrap();
        };
        let current = file(backend, folder);
        worn_out(&current);
        let reading = store.read(Slot::Save).unwrap();
        assert_eq!(level(&reading), Some(2), "{backend:?}");
        assert!(matches!(reading.trouble, Some(Trouble::Restored(_))), "{backend:?}");
        assert!(
            current.with_extension("damaged").is_symlink(),
            "{backend:?}: it is put aside"
        );
        assert_eq!(stored(store.replace(Slot::Save, Some(2), &game(4))), 3, "{backend:?}");
        // Both copies: whoever begins anew can save.
        for file in [current, backup(backend, folder)] {
            worn_out(&file);
        }
        let reading = store.read(Slot::Save).unwrap();
        assert!(matches!(reading.trouble, Some(Trouble::Lost(_))), "{backend:?}");
        for level in [5, 6] {
            stored(store.replace(Slot::Save, None, &game(level)));
        }
        let reading = store.read(Slot::Save).unwrap();
        assert_eq!((level(&reading), reading.trouble), (Some(6), None), "{backend:?}");
    });
}

/// Whatever single bit of the file is another one: there is a game to go on with, and the next one can be saved.
#[test]
fn no_single_bit_stops_reading_or_saving() {
    const TRIALS: u64 = 400;
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        for level in [2, 3] {
            stored(store.replace(Slot::Save, None, &game(level)));
        }
        let files = [file(backend, folder), backup(backend, folder)];
        let sound = files.clone().map(|file| fs::read(file).unwrap());
        let mut dice = Rng::new(27, "bits");
        for _ in 0..TRIALS {
            for (file, bytes) in files.iter().zip(&sound) {
                fs::write(file, bytes).unwrap();
            }
            let mut bytes = sound[0].clone();
            let bit = dice.below(8 * bytes.len());
            bytes[bit / 8] ^= 1 << (bit % 8);
            fs::write(&files[0], bytes).unwrap();
            let name = format!("{backend:?}, bit {bit}");
            let reading = store.read(Slot::Save).unwrap_or_else(|error| panic!("{name}: {error}"));
            match reading.trouble {
                None => assert_eq!(level(&reading), Some(3), "{name}"),
                Some(Trouble::Restored(_)) => assert_eq!(level(&reading), Some(2), "{name}"),
                Some(Trouble::Lost(cause)) => panic!("{name}: {cause}"),
            }
            stored(store.replace(Slot::Save, None, &game(4)));
            assert_eq!(level(&store.read(Slot::Save).unwrap()), Some(4), "{name}");
        }
    });
}

/// A disk without room, or a folder in which nobody may write: the backup copy is worth the same, although it cannot take the place of the
/// other one.
#[cfg(unix)]
#[test]
fn the_backup_copy_is_handed_out_even_if_nothing_can_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let allow = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        for level in [2, 3] {
            stored(store.replace(Slot::Save, None, &game(level)));
        }
        fs::write(file(backend, folder), "???").unwrap();
        let files = [file(backend, folder), backup(backend, folder)];
        for file in &files {
            allow(file, 0o444);
        }
        allow(folder, 0o555);
        // Whoever may do everything, such as `root`, notices nothing.
        let is_locked = fs::write(folder.join("trial"), "").is_err();
        let (reading, written) = (store.read(Slot::Save), store.replace(Slot::Save, None, &game(4)));
        allow(folder, 0o755);
        let reading = reading.unwrap();
        assert_eq!(level(&reading), Some(2), "{backend:?}");
        assert!(matches!(reading.trouble, Some(Trouble::Restored(_))), "{backend:?}");
        assert_eq!(
            written.is_err(),
            is_locked,
            "{backend:?}: nobody says that it is stored"
        );
    });
}

/// The current copy is gone, and the backup copy cannot be used. That was a game, and whoever played it is told.
#[test]
fn a_lost_game_is_mentioned_even_if_its_file_is_gone() {
    with_both(|backend, folder| {
        let store = Store::new(backend, folder);
        for level in [2, 3] {
            stored(store.replace(Slot::Save, None, &game(level)));
        }
        fs::remove_file(file(backend, folder)).unwrap();
        fs::write(backup(backend, folder), "???").unwrap();
        let reading = store.read(Slot::Save).unwrap();
        assert!(
            matches!(reading.trouble, Some(Trouble::Lost(_))),
            "{backend:?}: {reading:?}"
        );
        stored(store.replace(Slot::Save, None, &game(4)));
        assert_eq!(store.read(Slot::Save).unwrap().trouble, None, "{backend:?}");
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

/// The table itself says something else than this crate has written. Reading may still work then.
#[test]
fn a_changed_table_does_not_stop_saving() {
    for (old, new) in [
        ("CHECK (id = 1)", "CHECK (id = 7)"),
        ("payload TEXT", "payloae TEXT"),
        ("revision INTEGER", "revisiom INTEGER"),
        ("NOT NULL,", "NOT NULL ,x,"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::new(Backend::Sqlite, folder.path());
        for level in [2, 3] {
            stored(store.replace(Slot::Save, None, &game(level)));
        }
        let database = rusqlite::Connection::open(folder.path().join("thespade.db")).unwrap();
        database.execute_batch("PRAGMA writable_schema = ON").unwrap();
        let order = "UPDATE sqlite_schema SET sql = replace(sql, ?, ?)";
        assert!(database.execute(order, [old, new]).unwrap() > 0);
        drop(database);
        let reading = store.read(Slot::Save).unwrap();
        assert!(matches!(level(&reading), Some(2 | 3)), "{new}: {reading:?}");
        stored(store.replace(Slot::Save, None, &game(4)));
        assert_eq!(level(&store.read(Slot::Save).unwrap()), Some(4), "{new}");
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
