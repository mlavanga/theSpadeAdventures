//! `ts_i18n` (pure, no engine dependency): every text that the player reads, in Italian, English and Spanish, and the letters it is written
//! with.
//!
//! The texts are in `assets/i18n/<language>/*.ftl` (Fluent): one file per crate that shows text, and `gioco.ftl` for names that several need.
//! Italian is the original. One name for one thing in all three: `docs/design/terms.md`.
//!
//! - The next text: an entry in every language and `key!("its-name")` in the code. A name without an Italian entry does not compile, and the
//!   tests name what the other languages lack.
//! - The next hero, weapon, power, enemy or difficulty: its entries in `gioco.ftl`. The tests say which ones are missing.
//! - The next file: one line in [`files`].
//! - The next language: a value in [`Language`], its folder, one line beside [`FILES`] and in [`TEXTS`], and how it writes numbers in [`read`].
//! - [`speak`] changes the language of everything that is asked for from then on. Whoever has written something on the screen compares
//!   [`language`] with the one in which he wrote it.

pub mod names;

#[cfg(test)]
mod languages;
#[cfg(test)]
mod lint;

use std::borrow::Cow;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use unic_langid::LanguageIdentifier;

/// A number or a word that is put into a text.
pub use fluent_bundle::FluentValue as Value;
pub use ts_core::Language;

/// All texts of one language.
macro_rules! files {
    ($language:literal) => {
        [
            include_str!(concat!("../../../assets/i18n/", $language, "/gioco.ftl")),
            include_str!(concat!("../../../assets/i18n/", $language, "/ui.ftl")),
            include_str!(concat!("../../../assets/i18n/", $language, "/hud.ftl")),
            include_str!(concat!("../../../assets/i18n/", $language, "/story.ftl")),
            include_str!(concat!("../../../assets/i18n/", $language, "/dialoghi.ftl")),
        ]
    };
}

/// The original. Its names are those that every language has.
const FILES: [&str; 5] = files!("it");
const ENGLISH: [&str; 5] = files!("en");
const SPANISH: [&str; 5] = files!("es");

/// The font of the interface, Cantarell. It has every letter of the three languages.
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

/// Every text that there is.
pub fn keys() -> impl Iterator<Item = Key> {
    NAMES.iter().map(|name| Key(name))
}

type Texts = FluentBundle<FluentResource>;

/// Each language is read when somebody asks for its first text. In the order of [`Language`].
static TEXTS: [LazyLock<Texts>; 3] = [
    LazyLock::new(|| read(Language::It, FILES)),
    LazyLock::new(|| read(Language::En, ENGLISH)),
    LazyLock::new(|| read(Language::Es, SPANISH)),
];

/// Place of the present language in [`Language::ALL`].
static NOW: AtomicU8 = AtomicU8::new(0);

/// From now on every text comes in this language.
pub fn speak(language: Language) {
    NOW.store(language as u8, Ordering::Relaxed);
}

/// The language in which texts come now. Italian, until somebody has chosen another one.
pub fn language() -> Language {
    Language::ALL[usize::from(NOW.load(Ordering::Relaxed))]
}

fn read(language: Language, files: [&str; 5]) -> Texts {
    let name = language.key();
    let mut bundle = FluentBundle::new_concurrent(vec![name.parse::<LanguageIdentifier>().unwrap_or_default()]);
    // The font has no picture for the invisible marks around values, and none of these languages needs them.
    bundle.set_use_isolating(false);
    bundle.set_formatter(Some(match language {
        Language::En => |value, _| written(value, "."),
        Language::It | Language::Es => |value, _| written(value, ","),
    }));
    for file in files {
        let texts = match FluentResource::try_new(file.to_owned()) {
            Ok(texts) => texts,
            Err((_, errors)) => panic!("assets/i18n/{name}: {errors:?}"),
        };
        if let Err(errors) = bundle.add_resource(texts) {
            panic!("assets/i18n/{name}: {errors:?}");
        }
    }
    bundle
}

/// A number with at most one decimal, which stands after this sign.
fn written(value: &Value<'_>, sign: &str) -> Option<String> {
    let Value::Number(number) = value else {
        return None;
    };
    let tenths = (number.value * 10.0).round() / 10.0;
    Some(tenths.to_string().replace('.', sign))
}

/// A text without values.
pub fn text(key: Key) -> Cow<'static, str> {
    format(language(), key, None)
}

/// A text with its values, for example `fill(key!("partita-livello"), &[("livello", 3.into())])`.
pub fn fill(key: Key, values: &[(&'static str, Value<'_>)]) -> String {
    fill_in(language(), key, values)
}

/// The same in one certain language, whatever the player reads now.
pub fn fill_in(language: Language, key: Key, values: &[(&'static str, Value<'_>)]) -> String {
    let args: FluentArgs = values.iter().map(|(name, value)| (*name, value.clone())).collect();
    format(language, key, Some(&args)).into_owned()
}

fn format(language: Language, key: Key, args: Option<&FluentArgs<'_>>) -> Cow<'static, str> {
    let texts: &'static Texts = &TEXTS[language as usize];
    let Some(pattern) = texts.get_message(key.0).and_then(|message| message.value()) else {
        return Cow::Borrowed(key.0);
    };
    // A missing value leaves its name in the text. The tests of whoever fills a text look for that.
    match texts.format_pattern(pattern, args, &mut Vec::new()) {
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
            let message = TEXTS[0].get_message(name);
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
