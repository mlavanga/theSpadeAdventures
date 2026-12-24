//! The text of everything that is kept or sent.

use serde::Deserialize;
use thiserror::Error;

/// Content together with what is needed to trust it later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// Of the content, see [`Schema`](crate::Schema).
    pub version: u32,
    /// Counts the changes of the slot. Set by [`Store`](crate::Store).
    pub revision: u64,
    /// Seconds since 1970. Set by [`Store`](crate::Store).
    pub saved_at: u64,
    pub checksum: String,
    /// JSON on one line, or `null` for a slot that has been emptied. It stays text, because the checksum is that of the text: numbers do not
    /// survive every reader unchanged.
    pub content: String,
}

/// Why a text is no document.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum Damage {
    #[error("not a document of this game: {0}")]
    Shape(String),
    #[error("the checksum does not fit the content")]
    Checksum,
}

/// Everything before the content.
#[derive(Deserialize)]
struct Head {
    version: u32,
    #[serde(default)]
    revision: u64,
    #[serde(default)]
    saved_at: u64,
    checksum: String,
}

const CONTENT: &str = "\"content\":";

impl Document {
    pub fn new(version: u32, content: String) -> Self {
        Self {
            version,
            revision: 0,
            saved_at: 0,
            checksum: checksum(version, &content),
            content,
        }
    }

    /// Takes the place of what was in a slot before.
    pub fn emptied() -> Self {
        Self::new(0, "null".into())
    }

    pub fn is_empty(&self) -> bool {
        self.content == "null"
    }

    pub fn check(self) -> Result<Self, Damage> {
        if self.checksum == checksum(self.version, &self.content) {
            Ok(self)
        } else {
            Err(Damage::Checksum)
        }
    }

    /// Valid JSON with the content at the end.
    pub fn to_text(&self) -> String {
        let Self {
            version,
            revision,
            saved_at,
            checksum,
            content,
        } = self;
        format!(
            "{{\n  \"version\": {version},\n  \"revision\": {revision},\n  \"saved_at\": {saved_at},\n  \
             \"checksum\": \"{checksum}\",\n  {CONTENT} {content}\n}}\n"
        )
    }

    /// Reads what [`Self::to_text`] has written and checks it.
    pub fn from_text(text: &str) -> Result<Self, Damage> {
        let shape = |what: &str| Damage::Shape(what.into());
        // Some editors of Windows put a mark before the text.
        let text = text.trim_start_matches('\u{feff}');
        let (head, rest) = text.split_once(CONTENT).ok_or_else(|| shape("no content"))?;
        let content = rest.trim_end().strip_suffix('}').ok_or_else(|| shape("no end"))?;
        let head = head.trim_end().strip_suffix(',').ok_or_else(|| shape("no head"))?;
        let head: Head = serde_json::from_str(&format!("{head}}}")).map_err(|error| shape(&error.to_string()))?;
        Self {
            version: head.version,
            revision: head.revision,
            saved_at: head.saved_at,
            checksum: head.checksum,
            content: content.trim().into(),
        }
        .check()
    }
}

/// FNV-1a. It finds accidents, not forgers: a player who wants to cheat at home may do so.
fn checksum(version: u32, content: &str) -> String {
    let bytes = version.to_le_bytes().into_iter().chain(content.bytes());
    let sum = bytes.fold(0xCBF2_9CE4_8422_2325, |sum: u64, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    });
    format!("{sum:016x}")
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn document() -> Document {
        Document {
            revision: 7,
            saved_at: 1_766_534_400,
            ..Document::new(1, r#"{"hero":"iara","note":"}, \"content\": è"}"#.into())
        }
    }

    #[test]
    fn the_text_is_json_and_comes_back_unchanged() {
        let document = document();
        let text = document.to_text();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            (&value["revision"], &value["content"]["hero"]),
            (&7.into(), &"iara".into())
        );
        assert_eq!(Document::from_text(&text), Ok(document.clone()));
        let from_windows = format!("\u{feff}{}", text.replace('\n', "\r\n"));
        assert_eq!(Document::from_text(&from_windows), Ok(document));
        assert_eq!(
            Document::from_text(&Document::emptied().to_text()).map(|document| document.is_empty()),
            Ok(true)
        );
    }

    #[test]
    fn a_sender_need_not_know_the_revision() {
        let Document { checksum, content, .. } = document();
        let text = format!(r#"{{"version":1,"checksum":"{checksum}","content":{content}}}"#);
        assert_eq!(Document::from_text(&text).map(|document| document.revision), Ok(0));
    }

    #[test]
    fn a_text_that_ends_too_early_is_damaged() {
        let text = document().to_text();
        for end in (0..text.trim_end().len()).filter(|end| text.is_char_boundary(*end)) {
            assert!(Document::from_text(&text[..end]).is_err(), "{end} bytes are enough");
        }
    }

    #[test]
    fn another_version_number_is_damage() {
        let text = document().to_text().replace("\"version\": 1", "\"version\": 2");
        assert_eq!(Document::from_text(&text), Err(Damage::Checksum));
    }

    proptest! {
        #[test]
        fn a_changed_character_of_the_content_is_noticed(at in 0usize..40, new in "[a-z0-9]") {
            let mut document = document();
            let at = (0..=at.min(document.content.len() - 1)).rev().find(|at| document.content.is_char_boundary(*at)).unwrap();
            let old = document.content[at..].chars().next().unwrap();
            prop_assume!(new != old.to_string());
            document.content.replace_range(at..at + old.len_utf8(), &new);
            prop_assert_eq!(document.check(), Err(Damage::Checksum));
        }

        #[test]
        fn no_text_is_a_reason_to_crash(text in ".{0,200}", tail in ".{0,50}") {
            let _ = Document::from_text(&text);
            let _ = Document::from_text(&format!("{{\"version\":1,\"checksum\":\"\",\"content\":{text}}}{tail}"));
        }
    }
}
