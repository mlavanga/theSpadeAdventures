//! The licences of the free libraries inside our programs. Nearly all of them ask to be handed on together with the program.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use cargo_metadata::{DependencyKind, Metadata, MetadataCommand, Package, PackageId};

use crate::native::{GAME, SERVER};
use crate::notices::{self, Texts};
use crate::{files, proc};

const HEAD: &str = "LIBRERIE LIBERE DENTRO I PROGRAMMI DI THESPADE ADVENTURES

{inside} le librerie elencate qui sotto. Ognuna appartiene ai suoi autori, che la offrono con la
licenza indicata accanto al nome. I testi delle licenze seguono l'elenco. Dove una libreria contiene parti
di altri autori, il loro testo porta il nome del file in cui si trovano.
";
/// The common licences word for word, for the libraries that only name theirs.
const STANDARD: [(&str, &str); 4] = [
    ("MIT", include_str!("../package/licences/MIT.txt")),
    ("Apache-2.0", include_str!("../package/licences/Apache-2.0.txt")),
    ("MIT-0", include_str!("../package/licences/MIT-0.txt")),
    ("BSL-1.0", include_str!("../package/licences/BSL-1.0.txt")),
];
/// What the compiler puts into every program besides the libraries.
const RUST: Part = Part {
    name: "Rust, la sua libreria standard",
    licence: "MIT OR Apache-2.0",
    address: "https://github.com/rust-lang/rust",
    text: include_str!("../package/licences/rust.txt"),
};
/// What GNU's linker adds to it for Windows. For the other systems nothing is added, or the authors do not ask to be named.
const MINGW: Part = Part {
    name: "mingw-w64",
    licence: "ZPL-2.1",
    address: "https://www.mingw-w64.org",
    text: include_str!("../package/licences/mingw-w64.txt"),
};

/// A part of a program that is no library of ours.
struct Part {
    name: &'static str,
    licence: &'static str,
    address: &'static str,
    text: &'static str,
}

struct Library {
    licence: Option<String>,
    address: Option<String>,
    texts: Texts,
}

impl From<&Part> for Library {
    fn from(part: &Part) -> Self {
        Self {
            licence: Some(part.licence.into()),
            address: Some(part.address.into()),
            texts: Texts {
                own: BTreeSet::from([part.text.trim().to_owned()]),
                ..Texts::default()
            },
        }
    }
}

/// Lists the libraries of the programs for `triple` and of the bundle for the browser, with the texts of their licences.
/// Returns how many there are.
pub fn write(file: &Path, triple: &str) -> Result<usize> {
    let systems = [triple, "wasm32-unknown-unknown"];
    write_for(file, &systems, &[GAME, SERVER], "Il gioco e il suo server contengono")
}

/// The same for the page alone, beside which it lies wherever the game is only served.
pub fn write_for_page(file: &Path) -> Result<usize> {
    write_for(file, &["wasm32-unknown-unknown"], &[GAME], "Il gioco contiene")
}

/// The same for the app `package`, which is alone.
pub fn write_for_app(file: &Path, triple: &str, package: &str) -> Result<usize> {
    write_for(file, &[triple], &[package], "Il gioco contiene")
}

fn write_for(file: &Path, systems: &[&str], programs: &[&str], inside: &str) -> Result<usize> {
    let mut libraries = BTreeMap::from([(RUST.name.to_owned(), Library::from(&RUST))]);
    if systems.iter().any(|system| system.ends_with("windows-gnu")) {
        libraries.insert(MINGW.name.into(), Library::from(&MINGW));
    }
    for system in systems {
        let metadata = MetadataCommand::new()
            .manifest_path(proc::root().join("Cargo.toml"))
            .other_options(["--filter-platform".to_owned(), (*system).to_owned()])
            .exec()
            .context("cargo metadata")?;
        for package in shipped(&metadata, programs)? {
            let name = format!("{} {}", package.name, package.version);
            if libraries.contains_key(&name) {
                continue;
            }
            let folder = package.manifest_path.parent().context("folder of a library")?;
            let mut texts = notices::of(folder.as_std_path())?;
            if texts.own.is_empty() {
                texts.own.insert(standard(package)?);
            }
            let library = Library {
                licence: package.license.clone(),
                address: package.repository.clone(),
                texts,
            };
            libraries.insert(name, library);
        }
    }
    let mut page = HEAD.replace("{inside}", inside);
    let mut texts: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, library) in &libraries {
        let licence = library.licence.as_deref().unwrap_or("licenza nel testo");
        write!(page, "\n{name}: {licence}")?;
        if let Some(address) = &library.address {
            write!(page, ", {address}")?;
        }
        for text in &library.texts.own {
            texts.entry(text).or_default().push(name.clone());
        }
        for (place, text) in &library.texts.others {
            texts.entry(text).or_default().push(format!("{name} in {place}"));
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
            let page = std::fs::read_to_string(&file).unwrap();
            let is_windows = system.contains("windows");
            for owner in ["the mingw-w64 project", "Lockless Inc."] {
                assert_eq!(page.contains(owner), is_windows, "{owner} for {system}");
            }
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
        // Whoever wrote only a part of a library stands nowhere but in the file with this part.
        for (part, owner) in [
            (
                "bevy_anti_alias 0.20.1 in src/contrast_adaptive_sharpening/",
                "Advanced Micro Devices",
            ),
            ("bevy_anti_alias 0.20.1 in src/smaa/smaa.wesl", "Jorge Jimenez"),
            ("bevy_color 0.20.1 in src/palettes/tailwind.rs", "Tailwind Labs"),
            ("bevy_input 0.20.1 in src/keyboard.rs", "W3C"),
            (
                "bevy_pbr 0.20.1 in src/atmosphere/bruneton_functions.wesl",
                "Eric Bruneton",
            ),
            ("bevy_pbr 0.20.1 in src/ssr/raymarch.wesl", "Tomasz Stachowiak"),
            (
                "bevy_platform 0.20.1 in src/collections/aligned_vec.rs",
                "David Koloski",
            ),
            (
                "in src/unicode_tables/LICENSE-UNICODE",
                "UNICODE, INC. LICENSE AGREEMENT",
            ),
            ("in src/spin/LICENSE", "Mathijs van de Nes"),
            ("in protocols/COPYING", "Kristian Høgsberg"),
            (
                "\nRust, la sua libreria standard\n",
                "The Rust Project Developers (libc and Rust itself",
            ),
        ] {
            assert!(
                page.contains(part) && page.contains(owner),
                "{part}: {owner} is missing"
            );
        }
    }

    /// The compiler brings the libraries of the standard library ready for each system, one file each.
    #[test]
    fn the_text_about_rust_names_every_library_inside_its_own() {
        /// Written by the same project, or, as `getopts`, only inside of tests
        const OF_RUST: [&str; 17] = [
            "alloc",
            "compiler_builtins",
            "core",
            "getopts",
            "panic_abort",
            "panic_unwind",
            "proc_macro",
            "profiler_builtins",
            "rustc_literal_escaper",
            "rustc_std_workspace_alloc",
            "rustc_std_workspace_core",
            "rustc_std_workspace_std",
            "std",
            "std_detect",
            "sysroot",
            "test",
            "unwind",
        ];
        let mut rustc = std::process::Command::new("rustc");
        let home = proc::capture(rustc.current_dir(proc::root()).args(["--print", "sysroot"])).unwrap();
        let home = Path::new(String::from_utf8_lossy(&home.stdout).trim()).join("lib/rustlib");
        let mut count = 0;
        for system in std::fs::read_dir(home).unwrap() {
            let Ok(files) = std::fs::read_dir(system.unwrap().path().join("lib")) else {
                continue;
            };
            for file in files {
                let file = file.unwrap().file_name().into_string().unwrap();
                let Some((name, _)) = file.strip_prefix("lib").and_then(|name| name.rsplit_once('-')) else {
                    continue;
                };
                assert!(
                    OF_RUST.contains(&name) || RUST.text.contains(name),
                    "rust.txt says nothing about {name}"
                );
                count += 1;
            }
        }
        assert!(count > 20, "{count} libraries");
    }

    #[test]
    fn the_page_lists_what_is_inside_of_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("librerie.txt");
        write_for_page(&file).unwrap();
        let page = std::fs::read_to_string(&file).unwrap();
        assert!(page.contains("\nbevy_ecs 0.20.1") && page.contains("\nwasm-bindgen 0.2"));
        assert!(!page.contains("\naxum 0.") && !page.contains("\nx11rb"));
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
