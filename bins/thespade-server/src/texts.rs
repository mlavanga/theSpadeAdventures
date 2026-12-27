//! What the server says to the player, in the language of the computer on which it runs: `texts/it.toml` and its neighbours. This program may
//! not use `ts_i18n` (plan 6.2, rule 4).

use std::fmt::Display;
use std::sync::LazyLock;

use serde::Deserialize;
use ts_core::Language;

/// A language for this program alone: `it`, `en` or `es`.
const OWN: &str = "THESPADE_LANGUAGE";

/// One field per text, so that the compiler finds a wrong name and the test below a missing text.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Texts {
    pub ready: String,
    pub this_computer: String,
    pub other_devices: String,
    pub only_here: String,
    pub firewall: String,
    pub no_network: String,
    pub folders: String,
    pub how_to_stop: String,
    pub goodbye: String,
    pub config_made: String,
    pub config_not_made: String,
    pub unknown_entry: String,
    pub port_taken: String,
    pub runs_already: String,
    pub no_window: String,
    pub browser_not_opened: String,
    pub restored: String,
    pub lost: String,
    pub storage_failed: String,
    pub foreign_name: String,
    pub failed: String,
    pub press_enter: String,
    pub no_game: String,
    pub config_unreadable: String,
    pub config_wrong: String,
    pub variable_wrong: String,
    pub wrong_name: String,
    pub no_port: String,
    pub unknown_option: String,
    pub missing_value: String,
    pub wrong_port: String,
    pub usage: String,
}

pub static TEXTS: LazyLock<Texts> = LazyLock::new(|| {
    let own = std::env::var(OWN).ok();
    let wishes: Vec<String> = own.into_iter().chain(sys_locale::get_locales()).collect();
    texts(Language::preferred(wishes.iter().map(String::as_str)))
});

pub fn texts(language: Language) -> Texts {
    toml::from_str(file(language)).unwrap_or_else(|error| panic!("texts/{}.toml: {error}", language.key()))
}

fn file(language: Language) -> &'static str {
    match language {
        Language::It => include_str!("../texts/it.toml"),
        Language::En => include_str!("../texts/en.toml"),
        Language::Es => include_str!("../texts/es.toml"),
    }
}

/// Puts the values into their places: `{port}` becomes the value named `port`.
pub fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    values.iter().fold(text.to_owned(), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), &value.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names in curly braces and the options of the command line.
    fn values(text: &str) -> Vec<&str> {
        let names = text.split('{').skip(1).filter_map(|rest| Some(rest.split_once('}')?.0));
        let options = text.split([' ', '\n', '.', ',']).filter(|word| word.starts_with("--"));
        let mut values: Vec<_> = names.chain(options).collect();
        values.sort_unstable();
        values
    }

    #[test]
    fn every_language_has_the_same_texts_with_the_same_values() {
        let read = |language| file(language).parse::<toml::Table>().unwrap();
        let italian = read(Language::It);
        for language in Language::ALL {
            // This fails if a text is missing or has a wrong name.
            assert!(texts(*language).usage.contains("--web"));
            for (name, text) in &read(*language) {
                let [here, there] = [text, &italian[name]].map(|text| values(text.as_str().unwrap()));
                assert_eq!(here, there, "{language:?}: {name}");
                assert!(
                    *language == Language::It || *text != italian[name],
                    "{language:?}: {name} is Italian"
                );
            }
        }
    }

    #[test]
    fn values_take_their_places() {
        assert_eq!(fill("{a} e {b}, {a}", &[("a", &1), ("b", &"due")]), "1 e due, 1");
    }
}
