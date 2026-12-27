//! What `assets/data/story.ron` says.

use std::sync::LazyLock;

use serde::Deserialize;
use ts_contracts::Sound;
use ts_i18n::Key;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tale {
    /// Seconds after the start of a new game, and what is said then. In that order.
    pub opening: Vec<(f32, Line)>,
    /// One for every seed, in the order in which they are found.
    pub seeds: Vec<Line>,
    pub level_up: Line,
    pub altar: Altar,
    /// The flasks are empty.
    pub no_linfa: Line,
    pub village: Village,
    pub ending: Ending,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Altar {
    pub text: Line,
    pub radius: f32,
    pub left_at: f32,
    pub seconds: f32,
    pub share_per_second: f32,
}

/// Lengths in metres.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Village {
    /// How far from the usual place of somebody a better one is looked for, and what makes a place good: no trunk so near, nobody else so
    /// near, and the largest step of the ground within a metre.
    pub search: f32,
    pub free: f32,
    pub apart: f32,
    pub level: f32,
    /// Who stands so far above the ground is high up in the trees.
    pub high: f32,
    /// Who is so far from the village goes his own way.
    pub leaves: f32,
    /// Quests, and what is said when they go on.
    pub further: Vec<(String, Line)>,
    /// Pages on which the hero is told to listen, what he hears then, and how far above whoever speaks.
    pub heard: Vec<(Line, Heard, f32)>,
    pub bell: Bell,
    pub lamps: Lamps,
}

/// The bell of the village.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bell {
    /// The quest that brings it back
    pub after: String,
    pub near: f32,
    pub far: f32,
    pub high: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamps {
    /// The quest that lights them
    pub after: String,
    /// Above the lower end of the ladder
    pub high: f32,
    /// Times as large as a lamp for one hand
    pub size: f32,
    pub seen: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub enum Heard {
    Bell,
    Toucan,
}

impl Heard {
    pub fn sound(self) -> Sound {
        match self {
            Self::Bell => Sound::Bell,
            Self::Toucan => Sound::Toucan,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ending {
    pub text: Line,
    pub seconds: f32,
    /// What whoever stays afterwards hears: the seconds, and the line. In that order.
    pub thanks: Vec<(f32, Line)>,
}

/// The name of a text that exists.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct Line(Key);

impl Line {
    /// As a `Banner` wants it.
    pub fn name(self) -> &'static str {
        self.0.name()
    }
}

impl TryFrom<String> for Line {
    /// The name that no text has.
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        Key::find(&name).map(Self).ok_or(name)
    }
}

pub static TALE: LazyLock<Tale> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/story.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/story.ron: {error}"))
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_story_fits_together() {
        let tale = &*TALE;
        for lines in [&tale.opening, &tale.ending.thanks] {
            assert!(!lines.is_empty());
            assert!(
                lines.is_sorted_by(|a, b| a.0 < b.0),
                "the lines come one after the other"
            );
        }
        assert_eq!(tale.seeds.len(), usize::from(ts_core::SEEDS), "one line for every seed");
        let altar = &tale.altar;
        assert!(altar.radius < altar.left_at, "else it would help without end");
        assert!(altar.seconds * altar.share_per_second >= 1.0, "it heals completely");
        assert!((2.0..8.0).contains(&tale.ending.seconds));
        let village = &tale.village;
        let further = village.further.iter().map(|(quest, _)| quest);
        for quest in further.chain([&village.bell.after, &village.lamps.after]) {
            let mut quests = ts_quests::quests().iter();
            assert!(quests.any(|known| known.name == quest), "nobody asks for {quest}");
        }
        assert!(village.bell.near < village.bell.far, "else it would ring without end");
    }

    /// What the words promise is checked here, where they belong. `ts_hud` shows them and only fills in whether the game can be saved.
    #[test]
    fn the_words_of_an_altar_say_what_it_does() {
        for (saves, is_saved) in [("si", true), ("no", false)] {
            let words = ts_i18n::fill(TALE.altar.text.0, &[("salva", saves.into())]);
            for help in ["cura le tue ferite", "riempie le fiale di Linfa"] {
                assert!(words.contains(help), "{words}");
            }
            assert_eq!(words.contains("salva la partita"), is_saved, "{words}");
        }
    }
}
