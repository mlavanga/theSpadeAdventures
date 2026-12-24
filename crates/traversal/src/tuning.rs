//! The numbers of `assets/data/hero.ron`. What they mean is written there.

use std::sync::LazyLock;

use serde::Deserialize;
use ts_core::Difficulty;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub gravity: f32,
    pub run: Run,
    pub dodge: Dodge,
    pub leap: Leap,
    pub swing: Swing,
    pub catch: Catch,
    pub moment: Waiting,
    pub climb: Climb,
    pub press: Press,
    pub chase: Chase,
    pub pointer: Pointer,
    facile: Help,
    medio: Help,
    difficile: Help,
    pub fall: Fall,
    pub near: Near,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub speed: f32,
    pub start: f32,
    pub stop: f32,
    pub turn: f32,
    pub busy: f32,
    pub yields: f32,
    pub stride: f32,
    pub glide: Glide,
    pub caught: f32,
}

/// How steps up and down are shown.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glide {
    pub settle: f32,
    /// Down and up, in m/s2.
    pub bend: (f32, f32),
    pub ahead: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dodge {
    pub length: f32,
    pub seconds: f32,
    pub untouchable: f32,
    pub pause: f32,
    pub patience: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leap {
    pub reach: f32,
    pub speed: f32,
    pub shortest: f32,
    pub rise: f32,
    pub ahead: f32,
    pub best: f32,
    pub waits: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swing {
    pub hands: f32,
    pub pump: f32,
    pub steer: f32,
    pub widest: f32,
    pub air: f32,
    pub settle: f32,
    pub good: f32,
    /// Ahead and up.
    pub off: (f32, f32),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catch {
    pub grip: f32,
    pub early: f32,
    pub again: f32,
    pub clear: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waiting {
    pub little: f32,
    pub least: f32,
    pub waits: f32,
    pub grows: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Climb {
    pub speed: f32,
    pub reach: f32,
    pub aside: f32,
    pub beside: f32,
    pub done: f32,
}

/// When a press is a click, and when the hero follows the pointer.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Press {
    pub hold: f32,
    pub slow: f32,
    pub still: f32,
    pub again: f32,
    pub same: f32,
    pub search: f32,
}

/// How the hero runs to an enemy that was clicked.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chase {
    pub near: f32,
    pub late: f32,
    pub patience: f32,
}

/// How the pointer finds what it shows.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pointer {
    pub reach: f32,
    pub ahead: f32,
    pub hidden: f32,
    pub grip: f32,
    /// At its place, and per metre of distance.
    pub width: (f32, f32),
    pub right_on: f32,
}

/// What the game does for a player who is a little off. Depends on the difficulty.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Help {
    pub bend: f32,
    pub ledge: f32,
    pub catches: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fall {
    pub free: f32,
    pub damage: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Near {
    pub seed: f32,
    pub heart: f32,
    pub fight: f32,
    /// To somebody of the village, to talk.
    pub talk: f32,
}

impl Tuning {
    pub fn help(&self, difficulty: Difficulty) -> &Help {
        match difficulty {
            Difficulty::Facile => &self.facile,
            Difficulty::Medio => &self.medio,
            Difficulty::Difficile => &self.difficile,
        }
    }
}

static TUNING: LazyLock<Tuning> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/hero.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/hero.ron: {error}"))
});

pub fn tuning() -> &'static Tuning {
    &TUNING
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_complete_and_an_easier_game_helps_more() {
        let tuning = tuning();
        let [easy, medium, hard] =
            [Difficulty::Facile, Difficulty::Medio, Difficulty::Difficile].map(|difficulty| tuning.help(difficulty));
        assert!(easy.bend > medium.bend && medium.bend > hard.bend);
        assert!(easy.ledge > medium.ledge && medium.ledge > hard.ledge);
        assert!(easy.catches && !hard.catches);
        assert!(tuning.dodge.untouchable <= tuning.dodge.seconds);
        assert!((0.0..1.0).contains(&tuning.swing.widest), "a rope cannot push");
        assert!((0.0..1.0).contains(&tuning.chase.near), "nobody stops out of reach");
    }
}
