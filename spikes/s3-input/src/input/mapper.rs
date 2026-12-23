//! Turns raw events into what the game reads: [`FrameInput`] once per frame, [`StepInput`] once per fixed step.

use bevy::prelude::{KeyCode, Resource, Vec2};

use super::keys::{self, Command};
use super::pointer::{Gesture, Pointer, PointerTuning};
use super::presses::{Action, ActionSet, Presses, StepInput};
use super::raw::{RawEvent, RawInput};
use super::wheel::WheelTuning;

/// Input that acts within the frame: the camera must not wait for a fixed step, and the shell runs while the game is
/// paused.
#[derive(Resource, Clone, Copy, PartialEq, Default, Debug)]
pub struct FrameInput {
    /// Natural logarithm of the wanted magnification; positive moves the camera closer
    pub zoom: f32,
    /// Camera turn in radians: positive for a drag to the right and for a drag down
    pub orbit: Vec2,
    /// Where the primary button went down, in CSS pixels
    pub click: Option<Vec2>,
    pub toggle_pause: bool,
    pub toggle_fullscreen: bool,
    /// The game has to pause because the player lost control of it. This wins over `toggle_pause`.
    pub interrupted: Option<Interruption>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Interruption {
    FocusLost,
    FullscreenLeft,
}

/// In full screen Escape belongs to the browser and ends it. Some browsers report the key as well: within this many
/// milliseconds it must not continue the game that the end of full screen has just paused.
const ESCAPE_ENDS_FULLSCREEN: f64 = 500.0;

#[derive(Resource)]
pub struct Mapper {
    pub wheel: WheelTuning,
    pub pointer_tuning: PointerTuning,
    /// Keys that are down
    down: Vec<KeyCode>,
    presses: Presses,
    pointer: Pointer,
    frame: FrameInput,
    /// Whether the player controls the hero. If not, because the game is paused or a menu is open, only the shell
    /// listens; the keys are still tracked, so that a key held across a pause is not lost.
    active: bool,
    focused: bool,
    fullscreen: bool,
    fullscreen_left_at: f64,
    last: Option<RawEvent>,
}

impl Default for Mapper {
    fn default() -> Self {
        Self {
            wheel: WheelTuning::default(),
            pointer_tuning: PointerTuning::default(),
            down: Vec::new(),
            presses: Presses::default(),
            pointer: Pointer::default(),
            frame: FrameInput::default(),
            active: true,
            focused: true,
            fullscreen: false,
            fullscreen_left_at: f64::NEG_INFINITY,
            last: None,
        }
    }
}

impl Mapper {
    pub fn handle(&mut self, event: RawEvent) {
        let at = event.at;
        if !matches!(event.input, RawInput::PointerMoved { .. }) {
            self.last = Some(event);
        }
        match event.input {
            RawInput::KeyDown { key, repeat: false } => self.key_down(key, at),
            RawInput::KeyDown { repeat: true, .. } => {}
            RawInput::KeyUp { key } => self.down.retain(|down| *down != key),
            RawInput::PointerDown { button, position, alt } => {
                let gesture = self.pointer.down(button, position, alt, at);
                self.gesture(gesture, at);
            }
            RawInput::PointerMoved { position } => {
                let gesture = self.pointer.moved(position, &self.pointer_tuning);
                self.gesture(gesture, at);
            }
            RawInput::PointerUp { button, position } => {
                let gesture = self.pointer.up(button, position, at, &self.pointer_tuning);
                self.gesture(gesture, at);
            }
            RawInput::PointerLost => self.pointer.cancel(),
            RawInput::Wheel { delta, unit, pinch } if self.active => {
                self.frame.zoom += self.wheel.zoom(delta, unit, pinch);
            }
            RawInput::Wheel { .. } => {}
            RawInput::FocusLost => {
                self.focused = false;
                // Nobody reports what goes up while another window has the focus
                self.down.clear();
                self.pointer.cancel();
                self.frame.interrupted = Some(Interruption::FocusLost);
            }
            RawInput::FocusGained => self.focused = true,
            RawInput::FullscreenEntered => self.fullscreen = true,
            RawInput::FullscreenLeft => {
                self.fullscreen = false;
                self.fullscreen_left_at = at;
                self.frame.interrupted = Some(Interruption::FullscreenLeft);
            }
        }
    }

    fn key_down(&mut self, key: KeyCode, at: f64) {
        let Some(command) = keys::command(key) else { return };
        if !self.down.contains(&key) {
            self.down.push(key);
        }
        match command {
            Command::Act(action) => self.press(action, at),
            Command::Fullscreen => self.frame.toggle_fullscreen ^= true,
            Command::Pause => {
                let ends_fullscreen = key == KeyCode::Escape && at - self.fullscreen_left_at < ESCAPE_ENDS_FULLSCREEN;
                self.frame.toggle_pause ^= !ends_fullscreen;
            }
        }
    }

    fn gesture(&mut self, gesture: Option<Gesture>, at: f64) {
        match gesture {
            Some(Gesture::Click(position)) => self.frame.click = Some(position),
            Some(Gesture::Dodge) => self.press(Action::Dodge, at),
            Some(Gesture::Orbit(delta)) if self.active => {
                self.frame.orbit += delta * self.pointer_tuning.radians_per_pixel;
            }
            Some(Gesture::Orbit(_)) | None => {}
        }
    }

    fn press(&mut self, action: Action, at: f64) {
        if self.active {
            self.presses.push(action, at);
        }
    }

    /// Hands the hero over to the player or takes it back. Presses that still wait are dropped, so nothing fires late
    /// when a paused game continues.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        self.presses.clear();
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Whether the page fills the screen. Only the browser source reports this.
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// The latest event other than a movement of the pointer, to look at while testing.
    pub fn last(&self) -> Option<RawEvent> {
        self.last
    }

    /// Everything since the previous call.
    pub fn take_frame(&mut self) -> FrameInput {
        std::mem::take(&mut self.frame)
    }

    /// Actions whose key is down.
    pub fn held(&self) -> ActionSet {
        let action = |key: &KeyCode| match keys::command(*key) {
            Some(Command::Act(action)) => Some(action),
            _ => None,
        };
        self.down.iter().filter_map(action).collect()
    }

    /// Input of the next fixed step, and when each press in it happened.
    pub fn take_step(&mut self) -> (StepInput, [Option<f64>; Action::ALL.len()]) {
        let at = self.presses.take();
        let is_pressed = |action: &Action| at[*action as usize].is_some();
        let input = StepInput {
            pressed: Action::ALL.into_iter().filter(is_pressed).collect(),
            held: self.held(),
        };
        (input, at)
    }
}

#[cfg(test)]
mod tests {
    use super::super::raw::PointerButton;
    use super::super::wheel::WheelUnit;
    use super::*;

    fn feed(mapper: &mut Mapper, at: f64, inputs: &[RawInput]) {
        for input in inputs {
            mapper.handle(RawEvent { at, input: *input });
        }
    }

    fn down(key: KeyCode) -> RawInput {
        RawInput::KeyDown { key, repeat: false }
    }

    fn repeat(key: KeyCode) -> RawInput {
        RawInput::KeyDown { key, repeat: true }
    }

    fn up(key: KeyCode) -> RawInput {
        RawInput::KeyUp { key }
    }

    fn pointer_down(button: PointerButton) -> RawInput {
        RawInput::PointerDown {
            button,
            position: Vec2::ZERO,
            alt: false,
        }
    }

    fn pressed(mapper: &mut Mapper) -> Vec<Action> {
        mapper.take_step().0.pressed.iter().collect()
    }

    fn held(mapper: &mut Mapper) -> Vec<Action> {
        let held = mapper.held();
        assert_eq!(mapper.take_step().0.held, held);
        held.iter().collect()
    }

    #[test]
    fn a_press_shorter_than_a_step_is_delivered_exactly_once() {
        let mut mapper = Mapper::default();
        feed(&mut mapper, 100.0, &[down(KeyCode::Enter), up(KeyCode::Enter)]);
        let (input, at) = mapper.take_step();
        assert_eq!(input.pressed.iter().collect::<Vec<_>>(), [Action::Main]);
        assert_eq!(input.held, Default::default());
        assert_eq!(at, [Some(100.0), None, None, None]);
        assert_eq!(mapper.take_step(), (StepInput::default(), [None; 4]));
    }

    #[test]
    fn auto_repeat_is_ignored() {
        for key in [KeyCode::Tab, KeyCode::KeyF, KeyCode::KeyP] {
            let mut mapper = Mapper::default();
            feed(&mut mapper, 0.0, &[down(key)]);
            mapper.take_step();
            mapper.take_frame();
            for _ in 0..30 {
                feed(&mut mapper, 600.0, &[repeat(key)]);
                assert_eq!(pressed(&mut mapper), []);
                assert_eq!(mapper.take_frame(), FrameInput::default());
            }
        }
    }

    /// The key went down in another window and its repeats arrive here.
    #[test]
    fn a_repeat_without_a_press_does_nothing() {
        let mut mapper = Mapper::default();
        feed(&mut mapper, 0.0, &[repeat(KeyCode::Enter)]);
        assert_eq!(mapper.take_step().0, StepInput::default());
        feed(&mut mapper, 50.0, &[up(KeyCode::Enter), down(KeyCode::Enter)]);
        assert_eq!(pressed(&mut mapper), [Action::Main]);
    }

    /// Some systems do not report that a key goes up while the Meta key is down.
    #[test]
    fn a_missing_release_does_not_swallow_the_next_press() {
        let mut mapper = Mapper::default();
        for at in [0.0, 500.0] {
            feed(&mut mapper, at, &[down(KeyCode::Enter)]);
            assert_eq!(pressed(&mut mapper), [Action::Main]);
        }
        feed(&mut mapper, 600.0, &[up(KeyCode::Enter)]);
        assert_eq!(held(&mut mapper), []);
    }

    #[test]
    fn each_shift_key_presses_and_either_one_holds() {
        let mut mapper = Mapper::default();
        feed(&mut mapper, 0.0, &[down(KeyCode::ShiftLeft), down(KeyCode::ShiftRight)]);
        assert_eq!(pressed(&mut mapper), [Action::Power2]);
        assert_eq!(pressed(&mut mapper), [Action::Power2]);
        assert_eq!(pressed(&mut mapper), []);
        feed(&mut mapper, 1.0, &[up(KeyCode::ShiftLeft)]);
        assert_eq!(held(&mut mapper), [Action::Power2]);
        feed(&mut mapper, 2.0, &[up(KeyCode::ShiftRight)]);
        assert_eq!(held(&mut mapper), []);
    }

    /// Presses, releases, repeats and steps in any order: every press arrives once and in order.
    #[test]
    fn no_press_is_lost_or_doubled_in_any_order_of_events_and_steps() {
        const KEYS: [(KeyCode, Action); 4] = [
            (KeyCode::Enter, Action::Main),
            (KeyCode::Tab, Action::Power1),
            (KeyCode::ShiftLeft, Action::Power2),
            (KeyCode::ShiftRight, Action::Power2),
        ];
        fn step(mapper: &mut Mapper, received: &mut [Vec<f64>; 4]) {
            let (input, at) = mapper.take_step();
            for action in Action::ALL {
                assert_eq!(input.pressed.contains(action), at[action as usize].is_some());
                received[action as usize].extend(at[action as usize]);
            }
        }
        let mut mapper = Mapper::default();
        let (mut sent, mut received) = ([const { Vec::new() }; 4], [const { Vec::new() }; 4]);
        let mut is_down = [false; KEYS.len()];
        let mut seed = 20_261_223_u32;
        for time in 0..100_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let choice = (seed >> 24) as usize % 12;
            let at = f64::from(time);
            match KEYS.get(choice) {
                Some((key, _)) if is_down[choice] => feed(&mut mapper, at, &[repeat(*key), up(*key)]),
                Some((key, action)) => {
                    feed(&mut mapper, at, &[down(*key)]);
                    sent[*action as usize].push(at);
                }
                None => step(&mut mapper, &mut received),
            }
            if let Some(is_down) = is_down.get_mut(choice) {
                *is_down = !*is_down;
            }
        }
        for _ in 0..8 {
            step(&mut mapper, &mut received);
        }
        assert!(sent.iter().take(3).all(|times| times.len() > 1000));
        assert_eq!(sent, received);
    }

    #[test]
    fn shell_keys_act_on_the_frame() {
        let mut mapper = Mapper::default();
        for key in [KeyCode::KeyF, KeyCode::KeyP] {
            feed(&mut mapper, 5.0, &[down(key), up(key)]);
        }
        let expected = FrameInput {
            toggle_pause: true,
            toggle_fullscreen: true,
            ..FrameInput::default()
        };
        assert_eq!(mapper.take_frame(), expected);
        assert_eq!(mapper.take_frame(), FrameInput::default());
        assert_eq!(mapper.take_step().0, StepInput::default());
    }

    #[test]
    fn a_short_right_click_and_space_both_dodge() {
        let mut mapper = Mapper::default();
        let (button, position) = (PointerButton::Secondary, Vec2::ZERO);
        feed(&mut mapper, 0.0, &[pointer_down(button)]);
        feed(&mut mapper, 90.0, &[RawInput::PointerUp { button, position }]);
        assert_eq!(mapper.take_step().1, [None, None, None, Some(90.0)]);
        feed(&mut mapper, 200.0, &[down(KeyCode::Space)]);
        assert_eq!(pressed(&mut mapper), [Action::Dodge]);
    }

    #[test]
    fn the_wheel_and_drags_of_one_frame_add_up() {
        let mut mapper = Mapper::default();
        let wheel = RawInput::Wheel {
            delta: -60.0,
            unit: WheelUnit::Pixel,
            pinch: false,
        };
        feed(
            &mut mapper,
            0.0,
            &[wheel, wheel, pointer_down(PointerButton::Secondary)],
        );
        for x in [20.0, 60.0, 100.0] {
            feed(&mut mapper, 2.0, &[RawInput::PointerMoved { position: Vec2::X * x }]);
        }
        let frame = mapper.take_frame();
        assert!((frame.zoom - 0.14).abs() < 1e-5, "{}", frame.zoom);
        assert!(frame.orbit.abs_diff_eq(Vec2::X * 0.5, 1e-5), "{}", frame.orbit);
        assert_eq!(pressed(&mut mapper), []);
    }

    #[test]
    fn losing_the_focus_interrupts_and_releases_everything() {
        let mut mapper = Mapper::default();
        feed(
            &mut mapper,
            0.0,
            &[down(KeyCode::ShiftLeft), pointer_down(PointerButton::Secondary)],
        );
        assert_eq!(held(&mut mapper), [Action::Power2]);
        feed(&mut mapper, 10.0, &[RawInput::FocusLost]);
        assert_eq!(mapper.take_frame().interrupted, Some(Interruption::FocusLost));
        assert!(!mapper.is_focused());
        assert_eq!(held(&mut mapper), []);
        let position = Vec2::X * 80.0;
        feed(
            &mut mapper,
            20.0,
            &[RawInput::FocusGained, RawInput::PointerMoved { position }],
        );
        assert_eq!(mapper.take_frame(), FrameInput::default());
        feed(&mut mapper, 30.0, &[down(KeyCode::ShiftLeft)]);
        assert_eq!(pressed(&mut mapper), [Action::Power2]);
    }

    #[test]
    fn a_paused_game_listens_only_to_the_shell() {
        let mut mapper = Mapper::default();
        feed(&mut mapper, 0.0, &[down(KeyCode::Enter)]);
        mapper.set_active(false);
        let wheel = RawInput::Wheel {
            delta: -120.0,
            unit: WheelUnit::Pixel,
            pinch: false,
        };
        let click = pointer_down(PointerButton::Primary);
        feed(
            &mut mapper,
            10.0,
            &[down(KeyCode::Tab), wheel, click, down(KeyCode::KeyP)],
        );
        let expected = FrameInput {
            toggle_pause: true,
            click: Some(Vec2::ZERO),
            ..FrameInput::default()
        };
        assert_eq!(mapper.take_frame(), expected);
        mapper.set_active(true);
        assert_eq!(pressed(&mut mapper), [], "nothing fires late when the game continues");
    }

    #[test]
    fn keys_that_cross_a_pause_do_not_get_stuck() {
        let mut mapper = Mapper::default();
        feed(&mut mapper, 0.0, &[down(KeyCode::ShiftLeft), down(KeyCode::Tab)]);
        mapper.set_active(false);
        feed(&mut mapper, 10.0, &[up(KeyCode::ShiftLeft)]);
        mapper.set_active(true);
        assert_eq!(held(&mut mapper), [Action::Power1]);
        feed(&mut mapper, 20.0, &[repeat(KeyCode::Tab), up(KeyCode::Tab)]);
        assert_eq!(mapper.take_step().0, StepInput::default());
    }

    #[test]
    fn the_escape_key_that_ends_full_screen_does_not_continue_the_game() {
        let mut mapper = Mapper::default();
        feed(&mut mapper, 1000.0, &[RawInput::FullscreenEntered]);
        assert!(mapper.is_fullscreen());
        assert_eq!(mapper.take_frame(), FrameInput::default());
        feed(&mut mapper, 5000.0, &[RawInput::FullscreenLeft]);
        assert!(!mapper.is_fullscreen());
        assert_eq!(mapper.take_frame().interrupted, Some(Interruption::FullscreenLeft));
        for (at, key, toggles) in [
            (5010.0, KeyCode::Escape, false),
            (5020.0, KeyCode::KeyP, true),
            (7000.0, KeyCode::Escape, true),
        ] {
            feed(&mut mapper, at, &[down(key), up(key)]);
            assert_eq!(mapper.take_frame().toggle_pause, toggles, "{key:?} at {at}");
        }
    }

    #[test]
    fn two_presses_of_the_pause_key_in_one_frame_change_nothing() {
        let mut mapper = Mapper::default();
        for _ in 0..2 {
            feed(&mut mapper, 0.0, &[down(KeyCode::KeyP), up(KeyCode::KeyP)]);
        }
        assert!(!mapper.take_frame().toggle_pause);
    }
}
