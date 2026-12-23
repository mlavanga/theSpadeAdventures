//! Tells a click from a drag. A trackpad has no spare buttons, so the secondary button does two jobs: a short click
//! dodges, a drag turns the camera. Alt with the primary button turns the camera as well, because holding down the right
//! corner of a trackpad while another finger drags is awkward.

use bevy::prelude::Vec2;

use super::raw::PointerButton;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    /// The primary button went down here: run there, lock on, climb
    Click(Vec2),
    /// A short click of the secondary button
    Dodge,
    /// Turn the camera by this movement in CSS pixels
    Orbit(Vec2),
}

/// In the game these values belong in `assets/data/`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerTuning {
    /// A press that stays within this many CSS pixels is a click
    pub click_travel: f32,
    /// ... if it also ends within this many milliseconds. This is generous, because a tap with two fingers can arrive as
    /// a longer press: where a tap may begin a drag, the system waits for the fingers to come back.
    pub click_time: f64,
    pub radians_per_pixel: f32,
}

impl Default for PointerTuning {
    fn default() -> Self {
        Self {
            click_travel: 6.0,
            click_time: 400.0,
            radians_per_pixel: 0.005,
        }
    }
}

/// A press that is going to be a drag of the camera or a dodge.
#[derive(Clone, Copy, Debug)]
struct Turn {
    button: PointerButton,
    since: f64,
    /// Up to where the movement has been handed out
    from: Vec2,
    dragged: bool,
}

#[derive(Default, Debug)]
pub struct Pointer {
    turn: Option<Turn>,
}

impl Pointer {
    pub fn down(&mut self, button: PointerButton, position: Vec2, alt: bool, at: f64) -> Option<Gesture> {
        if button == PointerButton::Primary && !alt {
            return Some(Gesture::Click(position));
        }
        self.turn.get_or_insert(Turn {
            button,
            since: at,
            from: position,
            dragged: false,
        });
        None
    }

    pub fn moved(&mut self, position: Vec2, tuning: &PointerTuning) -> Option<Gesture> {
        let turn = self.turn.as_mut()?;
        let delta = position - turn.from;
        turn.dragged |= delta.length() > tuning.click_travel;
        if !turn.dragged {
            return None;
        }
        turn.from = position;
        (delta != Vec2::ZERO).then_some(Gesture::Orbit(delta))
    }

    pub fn up(&mut self, button: PointerButton, position: Vec2, at: f64, tuning: &PointerTuning) -> Option<Gesture> {
        let since = self.turn.filter(|turn| turn.button == button)?.since;
        let rest = self.moved(position, tuning);
        let dragged = self.turn.take()?.dragged;
        let dodge = button == PointerButton::Secondary && !dragged && at - since <= tuning.click_time;
        if dodge { Some(Gesture::Dodge) } else { rest }
    }

    /// Ends a drag without a click: the pointer was taken away or the focus is gone.
    pub fn cancel(&mut self) {
        self.turn = None;
    }
}

#[cfg(test)]
mod tests {
    use super::PointerButton::{Primary, Secondary};
    use super::*;

    const START: Vec2 = Vec2::new(300.0, 200.0);

    fn tuning() -> PointerTuning {
        PointerTuning::default()
    }

    /// Moves in steps of 4 px and returns the whole movement handed out as camera turn.
    fn drag(pointer: &mut Pointer, from: Vec2, to: Vec2) -> Vec2 {
        let steps = (to.distance(from) / 4.0).ceil();
        let mut turned = Vec2::ZERO;
        for step in 1..=steps as u32 {
            match pointer.moved(from.lerp(to, step as f32 / steps), &tuning()) {
                Some(Gesture::Orbit(delta)) => turned += delta,
                other => assert_eq!(other, None),
            }
        }
        turned
    }

    #[test]
    fn a_short_click_of_the_secondary_button_dodges() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.down(Secondary, START, false, 1000.0), None);
        assert_eq!(pointer.up(Secondary, START, 1080.0, &tuning()), Some(Gesture::Dodge));
    }

    #[test]
    fn a_tap_with_two_fingers_may_tremble_and_last_a_fifth_of_a_second() {
        let mut pointer = Pointer::default();
        pointer.down(Secondary, START, false, 1000.0);
        assert_eq!(pointer.moved(START + Vec2::new(3.0, -2.0), &tuning()), None);
        let end = START + Vec2::new(2.0, 1.0);
        assert_eq!(pointer.up(Secondary, end, 1220.0, &tuning()), Some(Gesture::Dodge));
    }

    #[test]
    fn a_drag_with_the_secondary_button_turns_the_camera_and_does_not_dodge() {
        let mut pointer = Pointer::default();
        let end = START + Vec2::new(200.0, -80.0);
        pointer.down(Secondary, START, false, 0.0);
        let turned = drag(&mut pointer, START, end);
        assert!(turned.abs_diff_eq(end - START, 1e-3), "{turned}");
        assert_eq!(pointer.up(Secondary, end, 100.0, &tuning()), None);
        assert_eq!(pointer.moved(START, &tuning()), None);
    }

    #[test]
    fn a_drag_that_returns_to_its_start_is_not_a_click() {
        let mut pointer = Pointer::default();
        pointer.down(Secondary, START, false, 0.0);
        drag(&mut pointer, START, START + Vec2::X * 50.0);
        drag(&mut pointer, START + Vec2::X * 50.0, START);
        assert_eq!(pointer.up(Secondary, START, 90.0, &tuning()), None);
    }

    /// Slow frames: the browser reports press and release, but no movement in between.
    #[test]
    fn a_release_far_away_counts_as_a_drag() {
        let mut pointer = Pointer::default();
        pointer.down(Secondary, START, false, 0.0);
        let up = pointer.up(Secondary, START + Vec2::X * 90.0, 60.0, &tuning());
        assert_eq!(up, Some(Gesture::Orbit(Vec2::X * 90.0)));
    }

    #[test]
    fn a_long_press_that_does_not_move_does_nothing() {
        let mut pointer = Pointer::default();
        pointer.down(Secondary, START, false, 0.0);
        assert_eq!(pointer.up(Secondary, START, 900.0, &tuning()), None);
    }

    #[test]
    fn alt_and_the_primary_button_turn_the_camera_and_are_no_click() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.down(Primary, START, true, 0.0), None);
        let turned = drag(&mut pointer, START, START + Vec2::Y * 60.0);
        assert!(turned.abs_diff_eq(Vec2::Y * 60.0, 1e-3), "{turned}");
        assert_eq!(pointer.up(Primary, START + Vec2::Y * 60.0, 100.0, &tuning()), None);
        pointer.down(Primary, START, true, 200.0);
        assert_eq!(
            pointer.up(Primary, START, 250.0, &tuning()),
            None,
            "a click with Alt is no dodge"
        );
    }

    #[test]
    fn a_click_acts_when_the_button_goes_down() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.down(Primary, START, false, 0.0), Some(Gesture::Click(START)));
        assert_eq!(pointer.moved(START + Vec2::X * 100.0, &tuning()), None);
        assert_eq!(pointer.up(Primary, START + Vec2::X * 100.0, 50.0, &tuning()), None);
    }

    /// The hero runs towards the pointer while the primary button is down; the camera must turn meanwhile.
    #[test]
    fn the_camera_turns_while_the_primary_button_is_down() {
        let mut pointer = Pointer::default();
        pointer.down(Primary, START, false, 0.0);
        pointer.down(Secondary, START, false, 100.0);
        assert_eq!(drag(&mut pointer, START, START + Vec2::X * 40.0), Vec2::X * 40.0);
        assert_eq!(pointer.up(Primary, START + Vec2::X * 40.0, 150.0, &tuning()), None);
        let turned = pointer.moved(START + Vec2::X * 60.0, &tuning());
        assert_eq!(turned, Some(Gesture::Orbit(Vec2::X * 20.0)));
        assert_eq!(pointer.down(Primary, START, false, 200.0), Some(Gesture::Click(START)));
    }

    #[test]
    fn a_cancelled_press_neither_dodges_nor_turns() {
        let mut pointer = Pointer::default();
        pointer.down(Secondary, START, false, 0.0);
        pointer.cancel();
        assert_eq!(pointer.moved(START + Vec2::X * 100.0, &tuning()), None);
        assert_eq!(pointer.up(Secondary, START, 50.0, &tuning()), None);
    }
}
