//! Who may attack. A hero who is attacked from all sides at once has no chance to dodge.

use ts_collision::STEP_SECONDS;

/// Attackers at the same time.
const MOST: usize = 2;
/// Shortest time between the beginnings of two attacks.
const APART: f32 = 0.7;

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
    pub fn take(&mut self, id: u32) -> bool {
        if self.holders.contains(&Some(id)) {
            return true;
        }
        if self.rest > 0.0 {
            return false;
        }
        let Some(free) = self.holders.iter_mut().find(|holder| holder.is_none()) else {
            return false;
        };
        *free = Some(id);
        self.rest = APART;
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
    fn two_attack_at_once_and_the_third_waits() {
        let mut turns = Turns::default();
        assert!(turns.take(1) && turns.take(1), "who has a turn keeps it");
        assert!(!turns.take(2), "not in the same moment");
        (0..60).for_each(|_| turns.step());
        assert!(turns.take(2));
        (0..60).for_each(|_| turns.step());
        assert!(!turns.take(3) && turns.is_held_by(2));
        turns.give_back(1);
        assert!(turns.take(3) && !turns.is_held_by(1));
    }
}
