//! Carries presses from the frame in which they happen to the fixed step that acts on them.
//!
//! Frames and fixed steps do not line up: a frame contains no step, one or several, so `ButtonInput::just_pressed` read
//! in a fixed step misses a press or sees it twice. Here every press waits until exactly one step has taken it.

use std::collections::VecDeque;

use bevy::prelude::Vec2;

/// What the player starts with one press (plan 5.7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Main,
    Power1,
    Power2,
    Dodge,
    Weapon1,
    Weapon2,
    Heal,
    Travel,
}

impl Action {
    pub const ALL: [Self; 8] = [
        Self::Main,
        Self::Power1,
        Self::Power2,
        Self::Dodge,
        Self::Weapon1,
        Self::Weapon2,
        Self::Heal,
        Self::Travel,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct ActionSet(u8);

impl ActionSet {
    pub fn contains(self, action: Action) -> bool {
        self.0 & (1 << action as u8) != 0
    }

    #[cfg(test)]
    pub fn iter(self) -> impl Iterator<Item = Action> {
        Action::ALL.into_iter().filter(move |action| self.contains(*action))
    }
}

/// Input of one fixed step. It holds no clock times, so a recorded sequence of steps replays exactly.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct StepInput {
    /// Presses that this step has to act on. A press shorter than a step is in here although nothing is held.
    pub pressed: ActionSet,
    pub is_main_held: bool,
    /// Where the primary button went down for this step.
    pub click: Option<Vec2>,
    pub is_held: bool,
    /// Where the pointer is. `None` over the interface, and as long as it has not been seen.
    pub pointer: Option<Vec2>,
    /// To the right and ahead, at most 1 long.
    pub go: Vec2,
}

/// Presses of one kind that can wait at the same time. Even a hasty player gets here only while the page hangs for a
/// second, and what was pressed during a long hang should not come out as a volley.
const LARGEST_QUEUE: usize = 8;

/// Presses of the same kind in a row. Those of different kinds do not wait for each other.
#[derive(Default)]
pub struct Presses {
    waiting: [u8; Action::ALL.len()],
    clicks: VecDeque<Vec2>,
}

impl Presses {
    pub fn push(&mut self, action: Action) {
        let waiting = &mut self.waiting[action as usize];
        *waiting = (*waiting + 1).min(LARGEST_QUEUE as u8);
    }

    pub fn click(&mut self, position: Vec2) {
        if self.clicks.len() < LARGEST_QUEUE {
            self.clicks.push_back(position);
        }
    }

    /// Puts back the click that was taken last.
    pub fn click_again(&mut self, position: Vec2) {
        self.clicks.push_front(position);
    }

    /// The presses for the next step. An action that was pressed twice since the previous step comes out in this step and in the
    /// one after it.
    pub fn take(&mut self) -> (ActionSet, Option<Vec2>) {
        let mut set = 0;
        for (index, waiting) in self.waiting.iter_mut().enumerate() {
            if *waiting > 0 {
                *waiting -= 1;
                set |= 1 << index;
            }
        }
        (ActionSet(set), self.clicks.pop_front())
    }

    pub fn clear(&mut self) {
        self.waiting = Default::default();
        self.clicks.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(presses: &mut Presses) -> Vec<Action> {
        presses.take().0.iter().collect()
    }

    #[test]
    fn two_presses_of_one_action_come_out_in_two_steps() {
        let mut presses = Presses::default();
        presses.push(Action::Dodge);
        presses.push(Action::Dodge);
        presses.push(Action::Main);
        assert_eq!(taken(&mut presses), [Action::Main, Action::Dodge]);
        assert_eq!(taken(&mut presses), [Action::Dodge]);
        assert_eq!(taken(&mut presses), []);
    }

    #[test]
    fn clicks_keep_their_places_and_their_order() {
        let mut presses = Presses::default();
        presses.click(Vec2::X);
        presses.click(Vec2::Y);
        assert_eq!(presses.take().1, Some(Vec2::X));
        assert_eq!(presses.take().1, Some(Vec2::Y));
        assert_eq!(presses.take().1, None);
    }

    #[test]
    fn a_hanging_page_does_not_release_a_volley() {
        let mut presses = Presses::default();
        (0..100).for_each(|_| presses.push(Action::Main));
        assert_eq!(
            (0..100).filter(|_| !taken(&mut presses).is_empty()).count(),
            LARGEST_QUEUE
        );
    }
}
