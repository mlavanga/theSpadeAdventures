//! Originality lint (plan section 5.1): protected names never appear in content, code or player documentation.

use std::path::Path;

use anyhow::{Context, Result, bail};
use walkdir::{DirEntry, WalkDir};

use crate::proc;

const SCANNED: [&str; 13] = [
    "assets",
    "bins",
    "config",
    "crates",
    "e2e",
    "spikes",
    "store",
    "web",
    "xtask/package",
    "README.md",
    "GUIDA.md",
    "GUIDE.md",
    "GUIA.md",
];
const TEXT: [&str; 14] = [
    "rs", "toml", "ron", "ftl", "md", "json", "js", "mjs", "ts", "html", "css", "wgsl", "wesl", "txt",
];

pub fn check() -> Result<String> {
    let root = proc::root();
    let list = std::fs::read_to_string(root.join("xtask/denylist.txt")).context("xtask/denylist.txt")?;
    let terms = parse(&list);
    let (files, hits) = scan(&root, &terms)?;
    if !hits.is_empty() {
        bail!("protected names found:\n- {}", hits.join("\n- "));
    }
    Ok(format!("{files} files, {} terms", terms.len()))
}

/// Looks for the terms in everything of ours below `root`. Returns the number of text files read and the hits.
fn scan(root: &Path, terms: &[String]) -> Result<(usize, Vec<String>)> {
    let mut hits = Vec::new();
    let mut files = 0;
    for start in SCANNED.map(|path| root.join(path)).iter().filter(|path| path.exists()) {
        for entry in WalkDir::new(start).into_iter().filter_entry(is_ours) {
            let entry = entry?;
            let path = entry.path();
            let shown = path.strip_prefix(root).unwrap_or(path).display().to_string();
            hits.extend(
                find(&shown, terms)
                    .into_iter()
                    .map(|(_, term)| format!("{shown}: file name has \"{term}\"")),
            );
            if entry.file_type().is_file() && is_text(path) {
                files += 1;
                let text = String::from_utf8_lossy(&std::fs::read(path)?).into_owned();
                hits.extend(
                    find(&text, terms)
                        .into_iter()
                        .map(|(line, term)| format!("{shown}:{line}: \"{term}\"")),
                );
            }
        }
    }
    Ok((files, hits))
}

fn parse(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_lowercase)
        .collect()
}

fn is_ours(entry: &DirEntry) -> bool {
    !matches!(
        entry.file_name().to_str(),
        Some("node_modules" | "target" | "vendor" | "baked" | "user" | "test-results" | "playwright-report")
    )
}

fn is_text(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| TEXT.contains(&extension))
}

/// Whole-word, case-insensitive matches as (line number, term).
fn find(text: &str, terms: &[String]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.to_lowercase();
        for term in terms {
            let whole_word = line.match_indices(term.as_str()).any(|(start, _)| {
                let before = line[..start].chars().next_back();
                let after = line[start + term.len()..].chars().next();
                !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
            });
            if whole_word {
                found.push((index + 1, term.clone()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_whole_words_in_any_case() {
        let terms = parse("# comment\nazeroth\nna'vi\n");
        assert_eq!(terms.len(), 2);
        assert_eq!(
            find("first\nWelcome to AZEROTH!", &terms),
            vec![(2, "azeroth".to_string())]
        );
        assert!(find("azerothian navi", &terms).is_empty());
    }

    #[test]
    fn every_folder_with_our_content_is_scanned() {
        let folders = ["assets", "bins", "config", "crates", "e2e", "spikes", "web"];
        let root = tempfile::tempdir().unwrap();
        for folder in folders {
            let folder = root.path().join(folder).join("part");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("notes.md"), "Welcome to Azeroth\n").unwrap();
        }
        let (files, hits) = scan(root.path(), &parse("azeroth")).unwrap();
        for folder in folders {
            assert!(
                hits.iter().any(|hit| hit.starts_with(folder)),
                "{folder} is not scanned: {hits:#?}"
            );
        }
        assert_eq!(files, folders.len());
    }

    #[test]
    fn the_repository_is_clean() {
        check().unwrap();
    }
}
