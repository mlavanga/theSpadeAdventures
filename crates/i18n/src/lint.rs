//! Looks through the sources of the game: every text that the code asks for exists, none is superfluous, and none is written in the code.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::{Key, NAMES, names};

/// Crates that show text.
const SPEAKERS: [&str; 3] = ["hud", "story", "ui"];
/// First words of names that other parts use without [`key!`](crate::key), because they do not know this crate or take them from data.
const FOREIGN: [&str; 7] = [
    "avviso-",
    "dialogo-",
    "dono-",
    "incarico-",
    "luogo-",
    "risposta-",
    "storia-",
];
/// What only the makers of the game read.
const FOR_MAKERS: [&str; 11] = [
    "panic!", "assert", "error!", "warn!", "info!", "debug!", "expect(", "reason =", "include", "#[path", "#[serde",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(folder: &Path, ending: &str, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.filter_map(|entry| Some(entry.ok()?.path())) {
        if path.is_dir() {
            files(&path, ending, found);
        } else if path.extension().is_some_and(|extension| extension == ending) {
            found.push(path);
        }
    }
}

/// The lines of the game itself: no comments, and nothing from the first test on.
fn code(path: &Path) -> Vec<(usize, String)> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let is_test = path.iter().any(|part| part == "tests" || part == "tests.rs");
    let lines = text
        .lines()
        .enumerate()
        .take_while(|(_, line)| !is_test && line.trim() != "#[cfg(test)]");
    lines
        .filter(|(_, line)| !line.trim_start().starts_with("//"))
        .map(|(number, line)| (number + 1, line.split(" // ").next().unwrap_or_default().to_owned()))
        .collect()
}

/// The words between quotes on a line.
fn literals(line: &str) -> Vec<&str> {
    line.split('"').skip(1).step_by(2).collect()
}

fn sources() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in std::fs::read_dir(root().join("crates")).unwrap() {
        files(&folder.unwrap().path().join("src"), "rs", &mut found);
    }
    found
}

/// The data of the game, and the large map as long as it lies beside its crate.
fn data_files() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in ["assets/data", "crates/worldgen"] {
        files(&root().join(folder), "ron", &mut found);
    }
    found
}

#[test]
fn every_text_that_the_game_asks_for_exists() {
    let data = data_files();
    let mut missing = Vec::new();
    for path in sources().into_iter().chain(data) {
        for (number, line) in code(&path) {
            let is_name = |name: &&str| {
                FOREIGN
                    .iter()
                    .any(|family| name.starts_with(family) && name.len() > family.len())
            };
            for name in literals(&line).into_iter().filter(is_name) {
                if Key::find(name).is_none() {
                    missing.push(format!("{}:{number}: {name}", path.display()));
                }
            }
        }
    }
    // All of them at once: several people write texts at the same time.
    assert!(
        missing.is_empty(),
        "assets/i18n/it does not have\n{}",
        missing.join("\n")
    );
}

#[test]
fn no_text_is_superfluous() {
    let mut files_with_names = sources();
    files_with_names.extend(data_files());
    let mut used: BTreeSet<String> = names::all().iter().map(|key| key.name().to_owned()).collect();
    for path in files_with_names {
        for (_, line) in code(&path) {
            used.extend(literals(&line).into_iter().map(str::to_owned));
        }
    }
    // Data name only the gift. The sheet of the hero adds what it does.
    let gifts = used.iter().filter(|name| name.starts_with("dono-"));
    let effects: Vec<_> = gifts.map(|gift| format!("{gift}-effetto")).collect();
    used.extend(effects);
    let unused: Vec<_> = NAMES.iter().filter(|name| !used.contains(**name)).collect();
    assert!(unused.is_empty(), "nobody shows these texts: {unused:?}");
}

#[test]
fn no_text_is_written_in_the_code() {
    for speaker in SPEAKERS {
        let mut found = Vec::new();
        files(&root().join("crates").join(speaker).join("src"), "rs", &mut found);
        assert!(!found.is_empty(), "{speaker} has no sources");
        for path in found {
            for (number, line) in code(&path) {
                if FOR_MAKERS.iter().any(|call| line.contains(call)) {
                    continue;
                }
                for words in literals(&line) {
                    let is_technical = |letter: char| {
                        letter.is_ascii_lowercase() || letter.is_ascii_digit() || "-_./#:{}".contains(letter)
                    };
                    assert!(
                        words.chars().all(is_technical),
                        "{}:{number}: \"{words}\" belongs into assets/i18n/it",
                        path.display()
                    );
                }
            }
        }
    }
}
