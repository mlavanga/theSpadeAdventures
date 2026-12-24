//! Who may attack. A hero who is attacked from all sides at once has no chance to dodge.

use ts_collision::STEP_SECONDS;
use ts_rules::Trial;

/// No difficulty lets more attack at the same time.
const MOST: usize = 4;

/// The turns of all enemies that fight. An enemy takes one before it comes close, and gives it back after its strike.
#[derive(Clone, Debug, Default)]
pub struct Turns {
    holders: [Option<u32>; MOST],
    rest: f32,
}

impl Turns {
    /// Once in every step of the simulation.
    pub fn step(&mut self) {
        self.rest = (self.rest - STEP_SECONDS).max(0.0);
    }

    /// Whether the enemy with this number has a turn now.
    pub fn take(&mut self, id: u32, trial: &Trial) -> bool {
        if self.holders.contains(&Some(id)) {
            return true;
        }
        if self.rest > 0.0 || self.holders.iter().flatten().count() >= trial.attackers {
            return false;
        }
        let Some(free) = self.holders.iter_mut().find(|holder| holder.is_none()) else {
            return false;
        };
        *free = Some(id);
        self.rest = trial.apart;
        true
    }

    pub fn give_back(&mut self, id: u32) {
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
}
