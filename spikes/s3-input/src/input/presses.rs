//! Carries presses from the frame in which they happen to the fixed step that acts on them.
//!
//! Frames and fixed steps do not line up: a frame contains no step, one or several, so `ButtonInput::just_pressed` read
//! in a fixed step misses a press or sees it twice. Here every press waits until exactly one step has taken it.

use std::collections::VecDeque;

use bevy::prelude::Resource;

/// What the player starts with one press (plan 5.7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Enter: attack, grab, talk, pick up
    Main,
    /// Tab
    Power1,
    /// Either Shift key
    Power2,
    /// Space or a short right click
    Dodge,
}

impl Action {
    pub const ALL: [Self; 4] = [Self::Main, Self::Power1, Self::Power2, Self::Dodge];
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct ActionSet(u8);

impl ActionSet {
    pub fn contains(self, action: Action) -> bool {
        self.0 & (1 << action as u8) != 0
    }

    pub fn iter(self) -> impl Iterator<Item = Action> {
        Action::ALL.into_iter().filter(move |action| self.contains(*action))
    }
}

impl FromIterator<Action> for ActionSet {
    fn from_iter<I: IntoIterator<Item = Action>>(actions: I) -> Self {
        Self(actions.into_iter().fold(0, |set, action| set | 1 << action as u8))
    }
}

/// Input of one fixed step. It holds no clock times, so a recorded sequence of steps replays exactly.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct StepInput {
    /// Presses that this step has to act on. A press shorter than a step is in here although nothing is held.
    pub pressed: ActionSet,
    /// Actions whose key is down
    pub held: ActionSet,
}

/// Presses of one action that can wait at the same time. Even a hasty player gets here only while the page hangs for a
/// second, and what was pressed during a long hang should not come out as a volley.
const LARGEST_QUEUE: usize = 8;

#[derive(Default)]
pub struct Presses {
    /// When each press happened, by action, oldest first
    waiting: [VecDeque<f64>; Action::ALL.len()],
}

impl Presses {
    pub fn push(&mut self, action: Action, at: f64) {
        let waiting = &mut self.waiting[action as usize];
        if waiting.len() < LARGEST_QUEUE {
            waiting.push_back(at);
        }
    }

    /// The presses for the next step and when each of them happened. An action that was pressed twice since the previous
    /// step comes out in this step and in the one after it.
    pub fn take(&mut self) -> [Option<f64>; Action::ALL.len()] {
        self.waiting.each_mut().map(VecDeque::pop_front)
    }

    pub fn clear(&mut self) {
        self.waiting.iter_mut().for_each(VecDeque::clear);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_comes_out_exactly_once() {
        let mut presses = Presses::default();
        presses.push(Action::Power1, 100.0);
        assert_eq!(presses.take(), [None, Some(100.0), None, None]);
        assert_eq!(presses.take(), [None; 4]);
    }

    #[test]
    fn two_presses_of_one_action_come_out_in_two_steps_and_in_order() {
        let mut presses = Presses::default();
        presses.push(Action::Dodge, 10.0);
        presses.push(Action::Dodge, 14.0);
        presses.push(Action::Main, 15.0);
        assert_eq!(presses.take(), [Some(15.0), None, None, Some(10.0)]);
        assert_eq!(presses.take(), [None, None, None, Some(14.0)]);
        assert_eq!(presses.take(), [None; 4]);
    }

    #[test]
    fn a_hanging_page_does_not_release_a_volley() {
        let mut presses = Presses::default();
        for at in 0..100 {
            presses.push(Action::Main, f64::from(at));
        }
        let delivered = std::iter::from_fn(|| presses.take()[0]).count();
        assert_eq!(delivered, LARGEST_QUEUE);
    }

    #[test]
    fn a_set_holds_what_was_collected_into_it() {
        let set: ActionSet = [Action::Dodge, Action::Main, Action::Dodge].into_iter().collect();
        assert_eq!(set.iter().collect::<Vec<_>>(), [Action::Main, Action::Dodge]);
        assert_eq!(ActionSet::default().iter().count(), 0);
    }
}
