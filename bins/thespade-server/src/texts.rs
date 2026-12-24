//! What the server says to the player. The texts are in `texts/it.toml`. This program may not use `ts_i18n` (plan 6.2, rule 4).

use std::fmt::Display;
use std::sync::LazyLock;

use serde::Deserialize;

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
    pub failed: String,
    pub press_enter: String,
    pub no_game: String,
    pub config_unreadable: String,
    pub config_wrong: String,
    pub variable_wrong: String,
    pub no_port: String,
    pub unknown_option: String,
    pub missing_value: String,
    pub wrong_port: String,
    pub usage: String,
}

pub static TEXTS: LazyLock<Texts> = LazyLock::new(|| {
    toml::from_str(include_str!("../texts/it.toml")).unwrap_or_else(|error| panic!("texts/it.toml: {error}"))
});

/// Puts the values into their places: `{port}` becomes the value named `port`.
pub fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    values.iter().fold(text.to_owned(), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), &value.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_there() {
        assert!(TEXTS.usage.contains("--web"));
        assert_eq!(fill("{a} e {b}, {a}", &[("a", &1), ("b", &"due")]), "1 e due, 1");
    }
}
