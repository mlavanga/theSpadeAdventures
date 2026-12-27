//! The configuration: `config/thespade.toml`, made from the example on the first start, and variables that win over it. One more entry is one
//! more field here and one more line in the example.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use toml::{Table, Value};
use ts_core::Settings;
use ts_save::Backend;

use crate::names::Name;
use crate::texts::{TEXTS, fill};

const EXAMPLE: &str = include_str!("../../../config/thespade.example.toml");

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: Server,
    pub storage: Storage,
    /// What the options are before the player changes them.
    pub settings: Settings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    pub bind: IpAddr,
    pub port: u16,
    /// Those that the player has given to this computer, besides what it is called at home.
    pub names: Vec<Name>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Storage {
    pub backend: Backend,
    /// Relative to the folder of the game.
    pub folder: PathBuf,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            bind: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: 8080,
            names: Vec::new(),
        }
    }
}

impl Default for Storage {
    fn default() -> Self {
        Self {
            backend: Backend::Sqlite,
            folder: "data".into(),
        }
    }
}

/// Reads the file and the variables. `say` is for what the player should know although the server starts.
pub fn load(file: &Path, variable: impl Fn(&str) -> Option<OsString>, say: &mut impl FnMut(String)) -> Result<Config> {
    let name = file.display();
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            say(match make(file) {
                Ok(()) => fill(&TEXTS.config_made, &[("file", &name)]),
                Err(cause) => fill(&TEXTS.config_not_made, &[("file", &name), ("cause", &cause)]),
            });
            EXAMPLE.into()
        }
        Err(cause) => anyhow::bail!(fill(&TEXTS.config_unreadable, &[("file", &name), ("cause", &cause)])),
    };
    let mistake =
        |cause: toml::de::Error| anyhow::anyhow!(fill(&TEXTS.config_wrong, &[("file", &name), ("cause", &cause)]));
    // Read from the text, so that the message shows the line.
    toml::from_str::<Config>(&text).map_err(mistake)?;
    let mut table: Table = text.parse().map_err(mistake)?;
    let known = Table::try_from(Config::default()).context("the default configuration")?;
    for entry in unknown(&table, &known) {
        say(fill(&TEXTS.unknown_entry, &[("entry", &entry), ("file", &name)]));
    }
    for (section, entries) in &known {
        for (entry, usual) in entries.as_table().into_iter().flatten() {
            let name = format!("THESPADE_{section}_{entry}").to_uppercase();
            let Some(value) = variable(&name).map(|value| value.to_string_lossy().into_owned()) else {
                continue;
            };
            let wrong = || fill(&TEXTS.variable_wrong, &[("name", &name), ("value", &value)]);
            let parsed = match usual {
                Value::String(_) => Value::String(value.clone()),
                _ => format!("x = {value}")
                    .parse::<Table>()
                    .ok()
                    .and_then(|mut table| table.remove("x"))
                    .with_context(wrong)?,
            };
            let place = table.entry(section.clone()).or_insert_with(|| Table::new().into());
            place.as_table_mut().with_context(wrong)?.insert(entry.clone(), parsed);
            // Each on its own, so that the message names the right one.
            Config::deserialize(table.clone()).ok().with_context(wrong)?;
        }
    }
    Config::deserialize(table).map_err(mistake)
}

fn make(file: &Path) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, EXAMPLE)
}

fn unknown(table: &Table, known: &Table) -> Vec<String> {
    let mut names = Vec::new();
    for (section, entries) in table {
        match known.get(section).and_then(Value::as_table) {
            None => names.push(section.clone()),
            Some(known) => {
                let entries = entries.as_table().into_iter().flat_map(Table::keys);
                names.extend(
                    entries
                        .filter(|entry| !known.contains_key(entry.as_str()))
                        .map(|entry| format!("{section}.{entry}")),
                );
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use ts_core::{Difficulty, Language, Quality};

    use super::*;
    use crate::texts::texts;

    fn read(text: &str, variables: &[(&str, &str)]) -> (Result<Config>, Vec<String>) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("thespade.toml");
        std::fs::write(&file, text).unwrap();
        let mut said = Vec::new();
        let variable = |name: &str| {
            let found = variables.iter().find(|(variable, _)| *variable == name);
            found.map(|(_, value)| value.into())
        };
        let config = load(&file, variable, &mut |text| said.push(text));
        (config, said)
    }

    #[test]
    fn the_example_says_what_holds_without_it() {
        let (config, said) = read(EXAMPLE, &[]);
        assert_eq!((config.unwrap(), said), (Config::default(), vec![]));
        let mentioned: Table = EXAMPLE.parse().unwrap();
        let all = Table::try_from(Config::default()).unwrap();
        // The game itself notes which keys the player has chosen and which hints are no longer needed. That is nothing to configure.
        assert_eq!(
            unknown(&all, &mentioned),
            ["settings.keys", "settings.learnt"],
            "the example has every other entry"
        );
    }

    /// The page for a foreign name says which line to change. Whoever does just that has a server that starts and knows the name.
    #[test]
    fn the_advice_about_a_name_fits_the_file() {
        const OLD: &str = "names = []";
        const NEW: &str = r#"names = ["gioco.example.com"]"#;
        let (config, said) = read(&EXAMPLE.replace(&format!("\n{OLD}\n"), &format!("\n{NEW}\n")), &[]);
        assert_eq!(config.unwrap().server.names.len(), 1);
        assert_eq!(said, Vec::<String>::new());
        for &language in Language::ALL {
            let advice = fill(&texts(language).foreign_name, &[("name", &"gioco.example.com")]);
            for line in [OLD, NEW] {
                assert!(advice.contains(line), "{language:?} does not say {line}");
            }
        }
    }

    #[test]
    fn the_first_start_makes_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("config").join("thespade.toml");
        let mut said = Vec::new();
        let config = load(&file, |_| None, &mut |text| said.push(text)).unwrap();
        assert_eq!(config, Config::default());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), EXAMPLE);
        assert_eq!(said.len(), 1);
    }

    #[test]
    fn missing_entries_have_their_usual_value_and_variables_win() {
        let text = "[server]\nport = 9000\n[settings]\nquality = \"alto\"";
        let (config, _) = read(text, &[]);
        let config = config.unwrap();
        assert_eq!((config.server.port, config.server.bind), (9000, Server::default().bind));
        assert_eq!(config.settings.quality, Quality::Alto);
        let variables = [
            ("THESPADE_SERVER_PORT", "9001"),
            ("THESPADE_SERVER_BIND", "127.0.0.1"),
            ("THESPADE_SERVER_NAMES", "[\"gioco.example.com\"]"),
            ("THESPADE_STORAGE_BACKEND", "json"),
            ("THESPADE_STORAGE_FOLDER", "C:\\giochi"),
            ("THESPADE_SETTINGS_DIFFICULTY", "difficile"),
            ("THESPADE_SETTINGS_IS_SMOOTH", "false"),
            ("THESPADE_SETTINGS_VOLUME", "0.25"),
        ];
        let config = read(text, &variables).0.unwrap();
        assert_eq!((config.server.port, config.server.bind.is_loopback()), (9001, true));
        assert_eq!(config.server.names, [Name::read(b"gioco.example.com").unwrap()]);
        assert_eq!(config.storage.backend, Backend::Json);
        assert_eq!(config.storage.folder, PathBuf::from("C:\\giochi"));
        assert_eq!(config.settings.difficulty, Difficulty::Difficile);
        assert!(!config.settings.is_smooth && config.settings.volume == 0.25);
        assert_eq!(config.settings.quality, Quality::Alto);
    }

    #[test]
    fn mistakes_are_named() {
        let error = read("[server]\nport = \"otto\"", &[]).0.unwrap_err().to_string();
        assert!(
            error.contains("port = \"otto\"") && error.contains("thespade.toml"),
            "{error}"
        );
        let error = read("[server]\nnames = [\"http://gioco.example.com\"]", &[])
            .0
            .unwrap_err();
        assert!(error.to_string().contains("\"http://gioco.example.com\""), "{error}");
        let error = read("", &[("THESPADE_SETTINGS_QUALITY", "massimo")]).0.unwrap_err();
        assert!(error.to_string().contains("THESPADE_SETTINGS_QUALITY"), "{error}");
        let error = read("", &[("THESPADE_SERVER_PORT", "x y")]).0.unwrap_err();
        assert!(error.to_string().contains("THESPADE_SERVER_PORT"), "{error}");
        let (config, said) = read("[server]\nprot = 9000\n[sever]\nport = 1", &[]);
        assert_eq!(config.unwrap(), Config::default());
        assert!(
            said.len() == 2 && said[0].contains("server.prot") && said[1].contains("sever"),
            "{said:?}"
        );
    }
}
