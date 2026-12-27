//! The numbers of `assets/data/hero.ron`. What they mean is written there.

use std::sync::LazyLock;

use serde::Deserialize;
use ts_core::Difficulty;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub gravity: f32,
    pub run: Run,
    pub wade: Wade,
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
    pub journey: Journey,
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

/// How water and mud slow down whoever runs through them, and when they splash.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wade {
    from: f32,
    pub deep: f32,
    pub speed: f32,
    pub wet: f32,
    /// In metres per second.
    pub foot: f32,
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

impl Leap {
    /// Metres over the ground to the lower end of a vine. Farther than this no sway could make up for.
    pub fn farthest(&self) -> f32 {
        self.reach + 4.0
    }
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
    pub down: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Near {
    pub seed: f32,
    pub heart: f32,
    pub fight: f32,
    /// To somebody of the village, to talk.
    pub talk: f32,
    /// To somebody of the village, for whoever was sent to her.
    pub beside: f32,
}

/// How the hero goes a far way by himself.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journey {
    pub far: f32,
    pub vines: f32,
    pub swing: f32,
    pub looks: Looks,
    pub corner: f32,
    pub alone: f32,
    pub stuck: f32,
    pub hangs: f32,
    pub tries: u32,
    pub lords: Vec<String>,
    pub apart: f32,
}

/// Squares of the far map per step.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Looks {
    pub menu: u32,
    pub game: u32,
    pub asked: u32,
}

impl Wade {
    /// Share of the usual speed that is left where the water is this many metres deep. Dry land may have a negative depth.
    pub fn pace(&self, depth: f32) -> f32 {
        let share = ((depth - self.from) / (self.deep - self.from)).clamp(0.0, 1.0);
        1.0 - share * (1.0 - self.speed)
    }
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

    /// `ts_nav` finds every place within 32 m, so whatever is farther needs the far map, and a question must get on.
    #[test]
    fn a_journey_begins_where_the_search_ends_and_every_question_is_answered() {
        let journey = &tuning().journey;
        assert!((32.0..=40.0).contains(&journey.far), "{} m", journey.far);
        assert!(journey.looks.asked > 0 && journey.tries > 0);
        assert!((0.0..=1.0).contains(&journey.vines), "nobody takes a vine to lose time");
        assert!(
            journey.hangs > tuning().leap.waits + tuning().moment.waits,
            "a vine may keep him waiting"
        );
        let lords = ts_core::EnemyKind::ALL.iter().filter(|kind| kind.is_boss()).count();
        assert_eq!(journey.lords.len(), lords);
    }

    #[test]
    fn whoever_stops_before_a_person_can_talk_to_her_and_does_not_touch_her() {
        let near = &tuning().near;
        let touch = 2.0 * ts_collision::Shape::HERO.radius;
        assert!(near.beside > touch + 0.5, "{} m apart is too close", near.beside);
        assert!(near.beside < near.talk - 0.5, "{} m apart is too far", near.beside);
    }

    #[test]
    fn deep_water_slows_him_down_and_a_puddle_does_not() {
        let wade = &tuning().wade;
        for dry in [f32::NEG_INFINITY, -3.0, 0.0, 0.1, 0.2] {
            assert_eq!(wade.pace(dry), 1.0, "at {dry} m");
        }
        for deep in [0.35, 0.5, 0.85, 3.0] {
            assert!((wade.pace(deep) - 0.65).abs() < 1e-6, "{} at {deep} m", wade.pace(deep));
        }
    }

    /// The bottom is uneven. Where he gets into deeper water he slows down little by little, and never stops and goes.
    #[test]
    fn the_water_slows_him_down_little_by_little() {
        let wade = &tuning().wade;
        let paces: Vec<f32> = (0..=100).map(|cm| wade.pace(0.01 * cm as f32)).collect();
        for pair in paces.windows(2) {
            assert!(pair[1] <= pair[0], "faster in deeper water");
            assert!(
                pair[0] - pair[1] < 0.05,
                "from {} to {} within a centimetre",
                pair[0],
                pair[1]
            );
        }
    }
}
