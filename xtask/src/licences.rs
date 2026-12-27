//! The licences of the free libraries inside our programs. Nearly all of them ask to be handed on together with the program.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use cargo_metadata::{DependencyKind, Metadata, MetadataCommand, Package, PackageId};

use crate::native::{GAME, SERVER};
use crate::{files, proc};

const HEAD: &str = "LIBRERIE LIBERE DENTRO I PROGRAMMI DI THESPADE ADVENTURES

{inside} le librerie elencate qui sotto. Ognuna appartiene ai suoi autori, che la offrono con la
licenza indicata accanto al nome. I testi delle licenze seguono l'elenco.
";
/// Beginnings of the names of files that say something about rights.
const NAMES: [&str; 6] = ["LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE"];
/// The common licences word for word, for the libraries that only name theirs.
const STANDARD: [(&str, &str); 4] = [
    ("MIT", include_str!("../package/licences/MIT.txt")),
    ("Apache-2.0", include_str!("../package/licences/Apache-2.0.txt")),
    ("MIT-0", include_str!("../package/licences/MIT-0.txt")),
    ("BSL-1.0", include_str!("../package/licences/BSL-1.0.txt")),
];

/// Lists the libraries of the programs for `triple` and of the bundle for the browser, with the texts of their licences.
/// Returns how many there are.
pub fn write(file: &Path, triple: &str) -> Result<usize> {
    let systems = [triple, "wasm32-unknown-unknown"];
    write_for(file, &systems, &[GAME, SERVER], "Il gioco e il suo server contengono")
}

/// The same for the app `package`, which is alone.
pub fn write_for_app(file: &Path, triple: &str, package: &str) -> Result<usize> {
    write_for(file, &[triple], &[package], "Il gioco contiene")
}

fn write_for(file: &Path, systems: &[&str], programs: &[&str], inside: &str) -> Result<usize> {
    let mut libraries = BTreeMap::new();
    for system in systems {
        let metadata = MetadataCommand::new()
            .manifest_path(proc::root().join("Cargo.toml"))
            .other_options(["--filter-platform".to_owned(), (*system).to_owned()])
            .exec()
            .context("cargo metadata")?;
        for package in shipped(&metadata, programs)? {
            let mut texts = texts(package)?;
            if texts.is_empty() {
                texts.insert(standard(package)?);
            }
            let name = format!("{} {}", package.name, package.version);
            libraries.insert(name, (package.license.clone(), package.repository.clone(), texts));
        }
    }
    let mut page = HEAD.replace("{inside}", inside);
    let mut texts: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, (licence, address, own)) in &libraries {
        let licence = licence.as_deref().unwrap_or("licenza nel testo");
        write!(page, "\n{name}: {licence}")?;
        if let Some(address) = address {
            write!(page, ", {address}")?;
        }
        for text in own {
            texts.entry(text).or_default().push(name);
        }
    }
    page.push('\n');
    for (text, names) in texts {
        write!(page, "\n\n{}\n{}\n\n{text}\n", "=".repeat(100), names.join(", "))?;
    }
    files::write(file, page)?;
    Ok(libraries.len())
}

/// Every library that becomes a part of one of these programs.
fn shipped<'a>(metadata: &'a Metadata, programs: &[&str]) -> Result<Vec<&'a Package>> {
    let resolve = metadata.resolve.as_ref().context("no dependencies in the metadata")?;
    let nodes: BTreeMap<&PackageId, _> = resolve.nodes.iter().map(|node| (&node.id, node)).collect();
    let programs = metadata
        .packages
        .iter()
        .filter(|package| programs.contains(&package.name.as_str()));
    let mut open: Vec<&PackageId> = programs.map(|package| &package.id).collect();
    let mut seen = BTreeSet::new();
    while let Some(id) = open.pop() {
        if seen.insert(id) {
            let needed = nodes.get(id).into_iter().flat_map(|node| &node.deps);
            let is_inside =
                |kinds: &[cargo_metadata::DepKindInfo]| kinds.iter().any(|kind| kind.kind == DependencyKind::Normal);
            open.extend(
                needed
                    .filter(|needed| is_inside(&needed.dep_kinds))
                    .map(|needed| &needed.pkg),
            );
        }
    }
    let foreign = metadata.packages.iter().filter(|package| package.source.is_some());
    Ok(foreign.filter(|package| seen.contains(&package.id)).collect())
}

/// What the files of a library say about rights, always in the same form, because many say the same.
fn texts(package: &Package) -> Result<BTreeSet<String>> {
    let folder = package.manifest_path.parent().context("folder of a library")?;
    let mut texts = BTreeSet::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_uppercase();
        if entry.file_type()?.is_file() && NAMES.iter().any(|begin| name.starts_with(begin)) {
            let text = String::from_utf8_lossy(&std::fs::read(entry.path())?).into_owned();
            let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
            texts.insert(lines.join("\n").trim_matches('\n').to_owned());
        }
    }
    Ok(texts)
}

/// The text of a licence that a library offers without a file of its own.
fn standard(package: &Package) -> Result<String> {
    let licence = package.license.as_deref().unwrap_or_default();
    let known = |word: &str| STANDARD.iter().find(|(name, _)| *name == word);
    let (_, text) = licence.split([' ', '/']).find_map(known).with_context(|| {
        format!(
            "{} says nothing about its licence but \"{licence}\". Put the text into xtask/package/licences",
            package.name
        )
    })?;
    let owner = match package.authors.as_slice() {
        [] => format!("the authors of {}", package.name),
        authors => authors.join(", "),
    };
    Ok(text.trim().replace("{owner}", &owner))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_libraries_of_both_programs_are_listed_with_their_texts() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("librerie.txt");
        // Everywhere every library has a text, or this fails.
        for system in ["x86_64-pc-windows-gnu", "aarch64-apple-darwin"] {
            write(&file, system).unwrap();
        }
        let count = write(&file, "x86_64-unknown-linux-gnu").unwrap();
        let page = std::fs::read_to_string(&file).unwrap();
        // The engine, the server, the storage and the bridge to the browser. The tools that only build are not inside.
        for name in ["bevy_ecs 0.20.1", "axum 0.8", "rusqlite 0.", "wasm-bindgen 0.2"] {
            assert!(page.contains(&format!("\n{name}")), "{name} is missing among {count}");
        }
        for name in ["clap 4", "walkdir", "cargo_metadata", "ts_core", "tempfile"] {
            assert!(
                !page.contains(&format!("\n{name}")),
                "{name} is no part of the programs"
            );
        }
        assert!(
            page.contains("Permission is hereby granted, free of charge"),
            "no text of a licence"
        );
        // It brings no file of its own.
        assert!(page.matches("taffy 0.").count() > 1, "the text for taffy is missing");
        assert!(page.contains("\nIl gioco e il suo server contengono le librerie"));
    }

    #[test]
    fn the_app_lists_what_only_android_needs_and_nothing_of_the_server() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("librerie.txt");
        write_for_app(&file, "aarch64-linux-android", "thespade-android").unwrap();
        let page = std::fs::read_to_string(&file).unwrap();
        for name in ["bevy_ecs 0.20.1", "android-activity 0.", "rusqlite 0."] {
            assert!(page.contains(&format!("\n{name}")), "{name} is missing");
        }
        assert!(!page.contains("\naxum 0.") && !page.contains("\nx11rb"));
        assert!(page.contains("\nIl gioco contiene le librerie"));
    }

    /// Nobody here can make that app, so this is the only trial before a Mac makes it.
    #[test]
    fn every_library_that_only_an_iphone_needs_has_a_licence_with_its_text() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("librerie.txt");
        write_for_app(&file, "aarch64-apple-ios", "thespade-ios").unwrap();
        let page = std::fs::read_to_string(&file).unwrap();
        for name in ["bevy_ecs 0.20.1", "objc2-ui-kit 0.", "accesskit_ios 0.", "rusqlite 0."] {
            assert!(page.contains(&format!("\n{name}")), "{name} is missing");
        }
        assert!(!page.contains("\naxum 0.") && !page.contains("\nandroid-activity"));
    }
}
