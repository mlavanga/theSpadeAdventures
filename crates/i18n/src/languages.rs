//! Every language says the same as the Italian original: the same names, the same values, in as little room, with letters that the font has.
//!
//! These tests ask for a language by name. [`speak`](crate::speak) changes it for the whole program, and other tests run at the same time.

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement, VariantKey};
use fluent_syntax::parser::parse;

use crate::{ENGLISH, FILES, Key, Language, SPANISH, fill_in, key};

const OTHERS: [(Language, [&str; 5]); 2] = [(Language::En, ENGLISH), (Language::Es, SPANISH)];

/// What a text asks for: its values, and for a choice the names of the cases.
#[derive(Default)]
struct Needs {
    values: BTreeSet<String>,
    cases: BTreeMap<String, BTreeSet<String>>,
}

impl Needs {
    fn of(pattern: &Pattern<&str>) -> Self {
        let mut needs = Self::default();
        needs.read(pattern);
        needs
    }

    fn read(&mut self, pattern: &Pattern<&str>) {
        for element in &pattern.elements {
            let PatternElement::Placeable { expression } = element else {
                continue;
            };
            match expression {
                Expression::Inline(expression) => self.name(expression),
                Expression::Select { selector, variants } => {
                    self.name(selector);
                    if let InlineExpression::VariableReference { id } = selector {
                        let cases = self.cases.entry(id.name.to_owned()).or_default();
                        for variant in variants {
                            let (VariantKey::Identifier { name } | VariantKey::NumberLiteral { value: name }) =
                                &variant.key;
                            cases.insert((*name).to_owned());
                        }
                    }
                    variants.iter().for_each(|variant| self.read(&variant.value));
                }
            }
        }
    }

    fn name(&mut self, expression: &InlineExpression<&str>) {
        if let InlineExpression::VariableReference { id } = expression {
            self.values.insert(id.name.to_owned());
        }
    }
}

/// Every text of a file with what it needs, in the order of the file.
fn texts(file: &'static str) -> Vec<(&'static str, Needs)> {
    let resource = parse(file).unwrap_or_else(|(_, errors)| panic!("{errors:?}"));
    let messages = resource.body.into_iter().filter_map(|entry| match entry {
        Entry::Message(message) => Some(message),
        _ => None,
    });
    messages
        .filter_map(|message| Some((message.id.name, Needs::of(&message.value?))))
        .collect()
}

#[test]
fn every_language_has_the_same_texts_with_the_same_values() {
    let mut faults = Vec::new();
    for (language, files) in OTHERS {
        for (original, file) in FILES.into_iter().zip(files) {
            let (original, other) = (texts(original), texts(file));
            let names = |texts: &[(&'static str, Needs)]| texts.iter().map(|(name, _)| *name).collect::<BTreeSet<_>>();
            assert_eq!(names(&other).len(), other.len(), "{language:?} has a name twice");
            for name in names(&original).symmetric_difference(&names(&other)) {
                faults.push(format!("{language:?}: {name} is missing or superfluous"));
            }
            let other: BTreeMap<_, _> = other.into_iter().collect();
            for (name, needs) in &original {
                let Some(its) = other.get(name) else { continue };
                // Not every language has other words for a woman and for a man.
                let lost: Vec<_> = needs
                    .values
                    .difference(&its.values)
                    .filter(|name| *name != "eroe")
                    .collect();
                let new: Vec<_> = its.values.difference(&needs.values).collect();
                if !(lost.is_empty() && new.is_empty()) {
                    faults.push(format!("{language:?}: {name} without {lost:?}, with unknown {new:?}"));
                }
                // A case that nobody knows would never be seen.
                for (value, cases) in &its.cases {
                    let known = needs.cases.get(value);
                    if known.is_some_and(|known| !cases.is_subset(known)) {
                        faults.push(format!(
                            "{language:?}: {name} knows other cases of {value} than the original"
                        ));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A picture of every letter is in the font, so that nobody ever sees an empty box.
#[test]
fn the_font_has_every_letter() {
    let fonts = [crate::FONT_REGULAR, crate::FONT_BOLD].map(letters);
    for (language, files) in [(Language::It, FILES)].into_iter().chain(OTHERS) {
        let written: BTreeSet<char> = files
            .iter()
            .flat_map(|file| file.chars())
            .filter(|letter| !letter.is_control())
            .collect();
        for font in &fonts {
            let missing: Vec<_> = written.difference(font).collect();
            assert!(missing.is_empty(), "{language:?}: the font has no {missing:?}");
        }
    }
}

/// The letters that a font has, out of its table `cmap`, format 4 or 12 (OpenType specification).
fn letters(font: &[u8]) -> BTreeSet<char> {
    let short = |at: usize| usize::from(u16::from_be_bytes([font[at], font[at + 1]]));
    let long = |at: usize| (short(at) << 16) | short(at + 2);
    let table = (0..short(4))
        .map(|index| 12 + 16 * index)
        .find(|at| &font[*at..at + 4] == b"cmap");
    let table = long(table.expect("a font without letters") + 8);
    let mut found = BTreeSet::new();
    for map in (0..short(table + 2)).map(|index| table + long(table + 8 + 8 * index)) {
        match short(map) {
            4 => {
                let count = short(map + 6) / 2;
                for part in 0..count {
                    let (end, start) = (short(map + 14 + 2 * part), short(map + 16 + 2 * (count + part)));
                    let (shift, place) = (
                        short(map + 16 + 2 * (2 * count + part)),
                        map + 16 + 2 * (3 * count + part),
                    );
                    for code in start..=end.min(0xfffe) {
                        let picture = match short(place) {
                            0 => (code + shift) & 0xffff,
                            offset => short(place + offset + 2 * (code - start)),
                        };
                        found.extend(char::from_u32(code as u32).filter(|_| picture != 0));
                    }
                }
            }
            12 => {
                for group in (0..long(map + 12)).map(|index| map + 16 + 12 * index) {
                    found.extend((long(group)..=long(group + 4)).filter_map(|code| char::from_u32(code as u32)));
                }
            }
            _ => {}
        }
    }
    found
}

#[test]
fn every_language_writes_its_numbers_and_the_names_of_the_languages_in_its_own_way() {
    let seconds = |language| fill_in(language, key!("misura-secondi"), &[("secondi", 1.4.into())]);
    assert_eq!(seconds(Language::It), "1,4\u{a0}s");
    assert_eq!(seconds(Language::En), "1.4\u{a0}s");
    assert_eq!(seconds(Language::Es), "1,4\u{a0}s");
    // Whoever has landed in a language that he cannot read finds the way back.
    for language in Language::ALL {
        for (name, own) in [
            ("lingua-it", "Italiano"),
            ("lingua-en", "English"),
            ("lingua-es", "Español"),
        ] {
            assert_eq!(fill_in(*language, Key::find(name).unwrap(), &[]), own);
        }
        let label = fill_in(*language, key!("opzione-lingua"), &[]);
        assert!(label.contains("Language"), "{label}");
    }
}
