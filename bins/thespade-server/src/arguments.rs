//! The command line. `cargo xtask` and the packages rely on it.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

use crate::texts::{TEXTS, fill};

#[derive(Debug, Default, PartialEq)]
pub struct Arguments {
    pub config: Option<PathBuf>,
    pub web: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub port: Option<u16>,
    pub open: bool,
    /// Started with a double click: its window closes as soon as the program ends.
    pub window: bool,
    /// Only a word about the program
    pub says: Option<Says>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Says {
    Help,
    Version,
}

impl Arguments {
    /// Everything after the name of the program. `--port 80` and `--port=80` mean the same.
    pub fn read(words: impl IntoIterator<Item = OsString>) -> Result<Self> {
        let mut words = words.into_iter().peekable();
        // A double click gives no arguments.
        let is_double_click = words.peek().is_none();
        let mut arguments = Self {
            open: is_double_click,
            window: is_double_click,
            ..Self::default()
        };
        while let Some(word) = words.next() {
            let word_text = word.to_string_lossy().into_owned();
            let (option, attached) = match word_text.split_once('=') {
                Some((option, value)) if option.starts_with("--") => (option.to_owned(), Some(OsString::from(value))),
                _ => (word_text, None),
            };
            let mut value = || {
                let value = attached.clone().or_else(|| words.next());
                value
                    .filter(|value| !value.is_empty())
                    .with_context(|| fill(&TEXTS.missing_value, &[("option", &option)]))
            };
            match option.as_str() {
                "--config" => arguments.config = Some(value()?.into()),
                "--web" => arguments.web = Some(value()?.into()),
                "--data" => arguments.data = Some(value()?.into()),
                "--port" => {
                    let value = value()?.to_string_lossy().into_owned();
                    let port = value.parse().ok();
                    arguments.port = Some(port.with_context(|| fill(&TEXTS.wrong_port, &[("value", &value)]))?);
                }
                "--open" => arguments.open = true,
                "--window" => (arguments.open, arguments.window) = (true, true),
                "--help" | "-h" => arguments.says = Some(Says::Help),
                "--version" | "-V" => arguments.says = Some(Says::Version),
                _ => bail!(fill(&TEXTS.unknown_option, &[("option", &option)])),
            }
        }
        Ok(arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<Arguments> {
        Arguments::read(words.iter().map(OsString::from))
    }

    #[test]
    fn a_double_click_opens_the_browser() {
        let double_click = Arguments {
            open: true,
            window: true,
            ..Arguments::default()
        };
        assert_eq!(read(&[]).unwrap(), double_click);
        assert_eq!(read(&["--window"]).unwrap(), double_click);
        assert!(!read(&["--port", "81"]).unwrap().open);
        assert!(read(&["--port", "81", "--open"]).unwrap().open);
    }

    #[test]
    fn values_follow_or_are_attached() {
        let expected = Arguments {
            config: Some("a b.toml".into()),
            web: Some("web".into()),
            data: Some("C:\\Dati di gioco".into()),
            port: Some(8081),
            ..Arguments::default()
        };
        let apart = [
            "--config",
            "a b.toml",
            "--web",
            "web",
            "--data",
            "C:\\Dati di gioco",
            "--port",
            "8081",
        ];
        assert_eq!(read(&apart).unwrap(), expected);
        let attached = [
            "--config=a b.toml",
            "--web=web",
            "--data=C:\\Dati di gioco",
            "--port=8081",
        ];
        assert_eq!(read(&attached).unwrap(), expected);
    }

    #[test]
    fn mistakes_are_explained() {
        for (words, part) in [
            (&["--prot", "80"][..], "--prot"),
            (&["--port", "80000"], "80000"),
            (&["--port"], "--port"),
            (&["--web="], "--web"),
            (&["gioco"], "gioco"),
        ] {
            assert!(read(words).unwrap_err().to_string().contains(part), "{words:?}");
        }
    }
}
