//! What a library says about rights deep inside its folders: files with licences beside parts that it has taken from others, and notices at the
//! head of single files. The texts at its root do not name them, and they too ask to be handed on.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use walkdir::{DirEntry, WalkDir};

/// Beginnings of the names of files that say something about rights.
const NAMES: [&str; 6] = ["LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE"];
/// Endings of files with code that can become a part of a program.
const CODE: [&str; 14] = [
    "rs", "wesl", "wgsl", "glsl", "c", "h", "cpp", "hpp", "s", "asm", "js", "mjs", "m", "xml",
];
/// Folders with files that do not.
const BESIDE: [&str; 10] = [
    "tests", "test", "examples", "benches", "docs", "doc", "fuzz", "scripts", "tools", "assets",
];

/// The texts of a library about rights, each with its place, always in the same form, because many say the same.
#[derive(Default)]
pub struct Texts {
    /// From the files at its root
    pub own: BTreeSet<String>,
    /// From everywhere else, by the path of their file
    pub others: BTreeMap<String, String>,
}

pub fn of(folder: &Path) -> Result<Texts> {
    let mut texts = Texts::default();
    let mut code = Vec::new();
    let is_inside = |entry: &DirEntry| {
        let name = entry.file_name().to_string_lossy();
        entry.depth() == 0
            || !(name.starts_with('.') || (entry.file_type().is_dir() && BESIDE.contains(&name.as_ref())))
    };
    let entries = WalkDir::new(folder).sort_by_file_name().into_iter();
    for entry in entries.filter_entry(is_inside) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_uppercase();
        let ending = entry.path().extension().unwrap_or_default().to_string_lossy();
        if CODE.contains(&ending.to_lowercase().as_str()) {
            if name != "BUILD.RS" {
                code.push(entry);
            }
        } else if NAMES.iter().any(|begin| name.starts_with(begin)) {
            let text = tidy(&String::from_utf8_lossy(&std::fs::read(entry.path())?));
            if entry.depth() == 1 {
                texts.own.insert(text);
            } else {
                texts.others.insert(place(folder, &entry), text);
            }
        }
    }
    // Whoever is named at the root is not named again for every file.
    let named: Vec<String> = texts.own.iter().map(|text| letters(text)).collect();
    let mut known = BTreeSet::new();
    for entry in code {
        let bytes = std::fs::read(entry.path())?;
        let text = String::from_utf8_lossy(&bytes);
        if !["opyright", "OPYRIGHT", "©"].iter().any(|word| text.contains(word)) {
            continue;
        }
        for notice in comments(&text, entry.path().extension().is_some_and(|ending| ending == "xml")) {
            let owners = owners(&notice);
            let is_new = owners
                .iter()
                .any(|owner| named.iter().all(|text| !text.contains(owner)));
            if is_new && grants(&notice) && known.insert(owners) {
                let all = texts.others.entry(place(folder, &entry)).or_default();
                *all = tidy(&format!("{all}\n\n{notice}"));
            }
        }
    }
    Ok(texts)
}

fn place(folder: &Path, entry: &DirEntry) -> String {
    let place = entry.path().strip_prefix(folder).unwrap_or(entry.path());
    place.to_string_lossy().replace('\\', "/")
}

/// Without empty lines around it and without spaces at the ends of its lines.
fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    lines.join("\n").trim_matches('\n').to_owned()
}

/// The comments of a file without their marks. Lines without anything between them belong together. In a description of a protocol the
/// rights have an element of their own.
fn comments(text: &str, is_protocol: bool) -> Vec<String> {
    if is_protocol {
        let parts = text.split("<copyright>").skip(1);
        return parts
            .filter_map(|part| Some(part.split_once("</copyright>")?.0))
            .map(|part| part.lines().map(str::trim).collect::<Vec<_>>().join("\n"))
            .collect();
    }
    let mut comments = Vec::new();
    let (mut comment, mut is_open) = (String::new(), false);
    for line in text.lines() {
        let line = line.trim();
        let begins = line.starts_with("/*");
        if is_open || begins || line.starts_with("//") {
            let words = line.trim_start_matches(['/', '*', '!']).trim_end_matches(['/', '*']);
            comment.push_str(words.strip_prefix(' ').unwrap_or(words));
            comment.push('\n');
        } else if !comment.is_empty() {
            comments.push(std::mem::take(&mut comment));
        }
        is_open = (is_open || begins) && !line.contains("*/");
    }
    comments.push(comment);
    comments
}

/// Those whose rights a comment names, without years and punctuation, for these change from file to file.
fn owners(comment: &str) -> Vec<String> {
    let line = |line: &str| {
        let small = line.to_lowercase();
        let has_year = small
            .split(|letter: char| !letter.is_ascii_digit())
            .any(|number| number.len() == 4);
        let is_said = small.contains("copyright") && (has_year || small.contains("(c)"));
        if !(is_said || (small.contains('©') && has_year)) {
            return None;
        }
        // What follows the name is no part of it.
        let from = ["copyright", "(c)", "©"]
            .iter()
            .filter_map(|mark| Some(small.rfind(mark)? + mark.len()));
        let rest = &small[from.max()?..];
        let name = rest.split(". ").next()?;
        let name = name.split("all rights reserved").next()?;
        let name = letters(name);
        (!name.is_empty()).then_some(name)
    };
    comment.lines().filter_map(line).collect()
}

/// Whether a comment says what others may do.
fn grants(comment: &str) -> bool {
    let small = comment.to_lowercase();
    ["licen", "permission", "redistribut"]
        .iter()
        .any(|word| small.contains(word))
}

/// The words of a text, in small letters and with one space between them.
fn letters(text: &str) -> String {
    let words = text.split(|letter: char| !letter.is_alphabetic());
    let words: Vec<String> = words.filter(|word| !word.is_empty()).map(str::to_lowercase).collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files;

    #[test]
    fn a_notice_is_found_wherever_it_stands_and_only_once() {
        let folder = tempfile::tempdir().unwrap();
        let put = |name: &str, text: &str| {
            let file = folder.path().join(name);
            files::create_folder(file.parent().unwrap()).unwrap();
            files::write(&file, text).unwrap();
        };
        put(
            "LICENSE-MIT",
            "MIT License  \n\nCopyright (c) 2015 The Example Developers\n\n",
        );
        put("src/unicode/LICENSE-UNICODE", "Unicode, Inc.\n");
        // Its own people, with other years
        put(
            "src/lib.rs",
            "// Copyright 2012-2014 The Example Developers. See the LICENSE\n// file.\n\nfn a() {}\n",
        );
        let taken = "// Copyright (c) 2022 Somebody Else, Inc. All rights reserved.\n//\n// Permission is hereby granted.\n\n// Another.\n";
        put("src/a.wesl", taken);
        put("src/b.wesl", &taken.replace("2022", "2023"));
        put(
            "src/deep/c.c",
            "int a;\n/*\n * Copyright (C) 1993 by Sun Microsystems, Inc.\n * Licensed under these terms.\n */\nint b; /* (c) */\n",
        );
        put(
            "src/wayland.xml",
            "<copyright>\n  Copyright © 2008 Kristian\n  Permission to use\n</copyright>",
        );
        // Nobody allows anything here, and these files are no part of a program.
        put("src/d.rs", "//! The year of a copyright, for example 2020.\n");
        put("tests/e.rs", taken);
        put("build.rs", taken);
        let texts = of(folder.path()).unwrap();
        assert_eq!(
            Vec::from_iter(texts.own),
            ["MIT License\n\nCopyright (c) 2015 The Example Developers"]
        );
        let others: Vec<(&str, &str)> = texts
            .others
            .iter()
            .map(|(file, text)| (file.as_str(), text.as_str()))
            .collect();
        assert_eq!(
            others,
            [
                (
                    "src/a.wesl",
                    "Copyright (c) 2022 Somebody Else, Inc. All rights reserved.\n\nPermission is hereby granted."
                ),
                (
                    "src/deep/c.c",
                    "Copyright (C) 1993 by Sun Microsystems, Inc.\nLicensed under these terms."
                ),
                ("src/unicode/LICENSE-UNICODE", "Unicode, Inc."),
                ("src/wayland.xml", "Copyright © 2008 Kristian\nPermission to use"),
            ]
        );
    }
}
