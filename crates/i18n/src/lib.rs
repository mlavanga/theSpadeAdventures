//! `ts_i18n` (pure, no engine dependency): every text that the player reads, in Italian, and the letters it is written with.
//!
//! The texts are in `assets/i18n/it/*.ftl` (Fluent): one file per crate that shows text, and `gioco.ftl` for names that several need.
//!
//! - The next text: an entry there and `key!("its-name")` in the code. A name without an entry does not compile.
//! - The next hero, weapon, power, enemy or difficulty: its entries in `gioco.ftl`. The tests say which ones are missing.
//! - The next file: one line in [`FILES`]. The next language: a folder beside `it` and a choice between two lists of files.

pub mod names;

#[cfg(test)]
mod lint;

use std::borrow::Cow;
use std::sync::LazyLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use unic_langid::LanguageIdentifier;

/// A number or a word that is put into a text.
pub use fluent_bundle::FluentValue as Value;

const FILES: [&str; 5] = [
    include_str!("../../../assets/i18n/it/gioco.ftl"),
    include_str!("../../../assets/i18n/it/ui.ftl"),
    include_str!("../../../assets/i18n/it/hud.ftl"),
    include_str!("../../../assets/i18n/it/story.ftl"),
    include_str!("../../../assets/i18n/it/dialoghi.ftl"),
];

/// The font of the interface, Cantarell. It has every Italian letter.
pub static FONT_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Cantarell-Regular.otf");
pub static FONT_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Cantarell-Bold.otf");

/// Name of a text that exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(&'static str);

/// The key with this name. It does not compile if there is no such text.
#[macro_export]
macro_rules! key {
    ($name:literal) => {
        const { $crate::Key::new($name) }
    };
}

impl Key {
    /// Use [`key!`], which checks the name while compiling.
    pub const fn new(name: &'static str) -> Self {
        let mut file = 0;
        while file < FILES.len() {
            if defines(FILES[file].as_bytes(), name.as_bytes()) {
                return Self(name);
            }
            file += 1;
        }
        panic!("no file in assets/i18n/it has a text with this name");
    }

    /// For names that come from data files or from other parts of the game.
    pub fn find(name: &str) -> Option<Self> {
        let index = NAMES.binary_search(&name).ok()?;
        Some(Self(NAMES[index]))
    }

    pub const fn name(self) -> &'static str {
        self.0
    }
}

/// Whether a line begins with `name =`.
const fn defines(text: &[u8], name: &[u8]) -> bool {
    let mut at = 0;
    let mut is_start = true;
    while at + name.len() + 1 < text.len() {
        if is_start && text[at + name.len()] == b' ' && text[at + name.len() + 1] == b'=' {
            let mut same = 0;
            while same < name.len() && text[at + same] == name[same] {
                same += 1;
            }
            if same == name.len() {
                return true;
            }
        }
        is_start = text[at] == b'\n';
        at += 1;
    }
    false
}

/// Every name, sorted.
static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let lines = FILES.iter().flat_map(|file| file.lines());
    let begins = |line: &&str| line.starts_with(|first: char| first.is_ascii_lowercase());
    let mut names: Vec<_> = lines
        .filter(begins)
        .filter_map(|line| Some(line.split_once(" =")?.0))
        .collect();
    names.sort_unstable();
    names
});

static TEXTS: LazyLock<FluentBundle<FluentResource>> = LazyLock::new(|| {
    let italian_language: LanguageIdentifier = "it".parse().unwrap_or_default();
    let mut bundle = FluentBundle::new_concurrent(vec![italian_language]);
    // The font has no picture for the invisible marks around values, and Italian needs none.
    bundle.set_use_isolating(false);
    bundle.set_formatter(Some(|value, _| match value {
        Value::Number(number) => Some(italian(number.value)),
        _ => None,
    }));
    for file in FILES {
        let texts = match FluentResource::try_new(file.to_owned()) {
            Ok(texts) => texts,
            Err((_, errors)) => panic!("assets/i18n/it: {errors:?}"),
        };
        if let Err(errors) = bundle.add_resource(texts) {
            panic!("assets/i18n/it: {errors:?}");
        }
    }
    bundle
});

/// At most one decimal, after a comma.
fn italian(number: f64) -> String {
    let tenths = (number * 10.0).round() / 10.0;
    tenths.to_string().replace('.', ",")
}

/// A text without values.
pub fn text(key: Key) -> Cow<'static, str> {
    format(key, None)
}

/// A text with its values, for example `fill(key!("partita-livello"), &[("livello", 3.into())])`.
pub fn fill(key: Key, values: &[(&'static str, Value<'_>)]) -> String {
    let args: FluentArgs = values.iter().map(|(name, value)| (*name, value.clone())).collect();
    format(key, Some(&args)).into_owned()
}

fn format(key: Key, args: Option<&FluentArgs<'_>>) -> Cow<'static, str> {
    let Some(pattern) = TEXTS.get_message(key.0).and_then(|message| message.value()) else {
        return Cow::Borrowed(key.0);
    };
    // A missing value leaves its name in the text. The tests of whoever fills a text look for that.
    match TEXTS.format_pattern(pattern, args, &mut Vec::new()) {
        Cow::Borrowed(text) => Cow::Owned(text.to_owned()),
        Cow::Owned(text) => Cow::Owned(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_while_compiling_and_found_while_running() {
        assert_eq!(text(key!("titolo")), "TheSpade Adventures");
        assert!(Key::find("titolo").is_some_and(|key| key == key!("titolo")));
        assert_eq!(Key::find("titol"), None);
        assert!(!defines(FILES[0].as_bytes(), b"titol"));
        assert!(!defines(FILES[0].as_bytes(), b"itolo"));
        assert!(NAMES.iter().all(|name| Key::new(name).name() == *name));
    }

    #[test]
    fn every_name_is_there_once_and_has_a_text() {
        for pair in NAMES.windows(2) {
            assert_ne!(pair[0], pair[1], "this name is there twice");
        }
        for name in NAMES.iter() {
            let message = TEXTS.get_message(name);
            assert!(message.is_some_and(|message| message.value().is_some()), "{name}");
        }
    }

    #[test]
    fn numbers_are_written_the_italian_way() {
        let seconds = |seconds: f32| fill(key!("misura-secondi"), &[("secondi", seconds.into())]);
        // A space that keeps the number and its unit on one line.
        assert_eq!(seconds(1.4), "1,4\u{a0}s");
        assert_eq!(seconds(12.0), "12\u{a0}s");
        assert_eq!(seconds(0.26), "0,3\u{a0}s");
    }

    #[test]
    fn a_text_can_depend_on_a_value() {
        let time = |hours: u32, minutes: u32| {
            fill(
                key!("partita-tempo"),
                &[("ore", hours.into()), ("minuti", minutes.into())],
            )
        };
        assert_eq!(time(0, 42), "Tempo di gioco: 42\u{a0}min");
        assert_eq!(time(2, 5), "Tempo di gioco: 2\u{a0}h 5\u{a0}min");
        let fallen = |hero: &'static str| fill(key!("caduta-titolo"), &[("eroe", hero.into())]);
        assert_eq!(
            (fallen("iara"), fallen("zeno")),
            ("Sei caduta".into(), "Sei caduto".into())
        );
    }
}
