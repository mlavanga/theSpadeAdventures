//! Who may attack. A hero who is attacked from all sides at once has no chance to dodge.

use ts_collision::STEP_SECONDS;
use ts_rules::Trial;

/// No difficulty lets more attack at the same time.
const MOST: usize = 4;
/// For how long the next turn is kept for somebody who has asked for it: see [`Turns::keep`].
const KEPT: f32 = 1.5;

/// The turns of all enemies that fight. An enemy takes one before it comes close, and gives it back after its strike.
#[derive(Clone, Debug, Default)]
pub struct Turns {
    holders: [Option<u32>; MOST],
    rest: f32,
    /// Who gets the next one, and for how many seconds it is still kept for it.
    kept: Option<(u32, f32)>,
}

impl Turns {
    /// Once in every step of the simulation.
    pub fn step(&mut self) {
        self.rest = (self.rest - STEP_SECONDS).max(0.0);
        self.kept = self.kept.map(|(id, left)| (id, left - STEP_SECONDS));
        self.kept = self.kept.filter(|(_, left)| *left > 0.0);
    }

    /// Whether the enemy with this number has a turn now.
    pub fn take(&mut self, id: u32, trial: &Trial) -> bool {
        if self.holders.contains(&Some(id)) {
            return true;
        }
        if self.rest > 0.0 || self.holders.iter().flatten().count() >= trial.attackers {
            return false;
        }
        if self.kept.is_some_and(|(other, _)| other != id) {
            return false;
        }
        let Some(free) = self.holders.iter_mut().find(|holder| holder.is_none()) else {
            return false;
        };
        *free = Some(id);
        self.rest = trial.apart;
        self.kept = None;
        true
    }

    /// Keeps the next turn for an enemy that could attack now, but has not got one. Most ask in every step. Whoever has to wait for a gap
    /// between the others would find all turns taken whenever there is one.
    pub fn keep(&mut self, id: u32) {
        if self.kept.is_none_or(|(other, _)| other == id) {
            self.kept = Some((id, KEPT));
        }
    }

    pub fn give_back(&mut self, id: u32) {
        self.kept = self.kept.filter(|(other, _)| *other != id);
        for holder in &mut self.holders {
            if *holder == Some(id) {
                *holder = None;
            }
        }
    }

    pub fn is_held_by(&self, id: u32) -> bool {
        self.holders.contains(&Some(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_attack_at_once_as_the_difficulty_says_and_the_next_one_waits() {
        for difficulty in ts_core::Difficulty::ALL {
            let trial = ts_rules::trial(*difficulty);
            let mut turns = Turns::default();
            let steps = (trial.apart / STEP_SECONDS) as u32 + 2;
            for id in 0..trial.attackers as u32 {
                assert!(!turns.is_held_by(id));
                assert!(
                    turns.take(id, trial) && turns.take(id, trial),
                    "who has a turn keeps it"
                );
                assert!(!turns.take(9, trial), "not in the same moment");
                (0..steps).for_each(|_| turns.step());
            }
            assert!(!turns.take(9, trial), "{difficulty:?}: one too many");
            turns.give_back(0);
            assert!(turns.take(9, trial) && !turns.is_held_by(0));
        }
    }

    #[test]
    fn a_turn_is_kept_for_whoever_waits_for_a_gap_but_not_for_long() {
        let trial = ts_rules::trial(ts_core::Difficulty::Facile);
        let steps = |seconds: f32| (seconds / STEP_SECONDS) as u32 + 2;
        // Everybody wants the only turn that there is, and number 3 has asked for the next one.
        let begin = || {
            let mut turns = Turns::default();
            assert!(turns.take(0, trial));
            (0..steps(trial.apart)).for_each(|_| turns.step());
            assert!(!turns.take(3, trial));
            turns.keep(3);
            // Nobody takes it away from the first one who has asked.
            turns.keep(4);
            turns
        };
        let mut turns = begin();
        assert!(turns.take(0, trial), "whoever has a turn keeps it");
        turns.give_back(0);
        assert!(
            !turns.take(0, trial) && !turns.take(4, trial),
            "it is kept for number 3"
        );
        assert!(turns.take(3, trial));
        turns.give_back(3);
        (0..steps(trial.apart)).for_each(|_| turns.step());
        assert!(turns.take(4, trial), "it was kept once");
        // There was no gap in time, or it has fallen meanwhile.
        let mut turns = begin();
        turns.give_back(0);
        (0..steps(KEPT)).for_each(|_| turns.step());
        assert!(turns.take(4, trial));
        let mut turns = begin();
        turns.give_back(0);
        turns.give_back(3);
        assert!(turns.take(4, trial));
    }
}
