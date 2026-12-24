//! What a store holds and what it answers. The browser speaks of the same things with the server.

use crate::Document;

/// What is kept. There is one place for each: a second saved game is impossible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Save,
    Settings,
}

impl Slot {
    pub const ALL: [Self; 2] = [Self::Save, Self::Settings];

    /// Stem of file and table names.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::Settings => "settings",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// `None` if the slot is empty.
    pub document: Option<Document>,
    /// Rises with every change, also when the slot is emptied.
    pub revision: u64,
    pub trouble: Option<Trouble>,
}

/// Something was wrong with the data. Each case comes with its cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The backup copy has taken its place.
    Restored(String),
    /// There is no backup copy either.
    Lost(String),
}

impl Trouble {
    /// The header with which the server tells the game about it, in one of two words. The cause is nobody else's business.
    pub const HEADER: &str = "x-thespade-trouble";

    pub fn word(&self) -> &'static str {
        match self {
            Self::Restored(_) => "restored",
            Self::Lost(_) => "lost",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        let cause = || "told by the server".into();
        match word {
            "restored" => Some(Self::Restored(cause())),
            "lost" => Some(Self::Lost(cause())),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    Stored {
        revision: u64,
    },
    /// Somebody else has changed the slot since. Here is what it contains now.
    Stale(Reading),
}

impl Reading {
    /// Of a slot in which this was found.
    pub fn intact(document: Document, trouble: Option<Trouble>) -> Self {
        Self {
            revision: document.revision,
            document: (!document.is_empty()).then_some(document),
            trouble,
        }
    }
}
