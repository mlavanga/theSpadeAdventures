//! When a hero lets go of a vine by himself, because somebody has clicked on what lies beyond.

use ts_collision::STEP_SECONDS;

use crate::tuning::{Help, Tuning};

/// Waits for the best moment: as long as every step brings the flight closer to the goal, the next one is better.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// Change of the velocity that the flight needed in the step before.
    need: f32,
    waited: f32,
}

impl Default for Moment {
    fn default() -> Self {
        Self {
            need: f32::MAX,
            waited: 0.0,
        }
    }
}

impl Moment {
    /// Largest change of the velocity that is taken now. It grows for whoever has waited for long: nobody may hang there for ever,
    /// on whatever difficulty.
    pub fn most(&self, help: &Help, tuning: &Tuning) -> f32 {
        let limits = &tuning.moment;
        help.bend.max(limits.least) + (self.waited - limits.waits).max(0.0) * limits.grows
    }

    /// One step. `change` is what the best flight needs now, if there is one. Returns whether to let go.
    pub fn is_now(&mut self, change: Option<f32>, tuning: &Tuning) -> bool {
        self.waited += STEP_SECONDS;
        let before = std::mem::replace(&mut self.need, change.unwrap_or(f32::MAX));
        change.is_some_and(|change| change <= tuning.moment.little || change > before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning;
    use ts_core::Difficulty;

    #[test]
    fn the_best_moment_is_taken_and_not_the_first_one() {
        let tuning = tuning();
        let mut moment = Moment::default();
        let mut let_go = [None, Some(3.0), Some(2.6), Some(2.1), Some(2.2)]
            .into_iter()
            .map(|change| moment.is_now(change, tuning));
        assert_eq!(let_go.position(|now| now), Some(4), "as soon as it gets worse again");
        assert!(Moment::default().is_now(Some(0.1), tuning), "hardly any help is needed");
        let mut moment = Moment::default();
        assert!(!moment.is_now(Some(2.0), tuning) && !moment.is_now(None, tuning));
        assert!(!moment.is_now(Some(2.5), tuning), "a new arc begins");
    }

    #[test]
    fn whoever_waits_for_long_gets_more_help_on_every_difficulty() {
        let tuning = tuning();
        for difficulty in [Difficulty::Facile, Difficulty::Medio, Difficulty::Difficile] {
            let help = tuning.help(difficulty);
            let mut moment = Moment::default();
            let first = moment.most(help, tuning);
            (0..60).for_each(|_| assert!(!moment.is_now(None, tuning)));
            assert_eq!(moment.most(help, tuning), first, "a second is no long time");
            (0..60 * 9).for_each(|_| assert!(!moment.is_now(None, tuning)));
            assert!(
                moment.most(help, tuning) > 8.0,
                "{difficulty:?}: {}",
                moment.most(help, tuning)
            );
        }
    }
}
