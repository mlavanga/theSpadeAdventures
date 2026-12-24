//! Turns raw events into what the game reads: [`FrameInput`] once per frame, [`StepInput`] once per fixed step.

use bevy::prelude::{KeyCode, Resource, Vec2};
use serde::Deserialize;
use ts_contracts::{FrameInput, KeyHeard, Panel};

use super::keys::{Command, Keys, is_settled_by};
use super::pointer::{Gesture, Pointer, PointerTuning};
use super::presses::{Action, Presses, StepInput};
use super::raw::{PointerButton, RawEvent, RawInput};
use super::wheel::WheelTuning;

/// The part of `assets/data/camera.ron` that is about input.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Tuning {
    pub pointer: PointerTuning,
    pub wheel: WheelTuning,
}

impl Tuning {
    pub fn read() -> Self {
        ron::from_str(include_str!("../../../assets/data/camera.ron")).expect("a test reads assets/data/camera.ron")
    }
}

#[derive(Resource)]
pub struct Mapper {
    tuning: Tuning,
    is_mac: bool,
    /// What the keys mean. A key that is down when this changes means the new thing.
    pub keys: Keys,
    /// Answers for the page that asks for a key
    pub heard: Vec<KeyHeard>,
    /// Keys that are down and mean something to the hero
    down: Vec<KeyCode>,
    presses: Presses,
    pointer: Pointer,
    position: Option<Vec2>,
    /// Where the primary button went down, until it is known whether the interface was there
    new_clicks: Vec<Vec2>,
    /// Steps for which a click has waited until it can be told what it shows
    waited: u32,
    is_held: bool,
    /// The primary button counts as the secondary one until it goes up.
    is_swapped: bool,
    is_over_interface: bool,
    /// Whether the player controls the hero. If not, because the game is paused or a menu is open, nothing is reported.
    is_active: bool,
    /// Natural logarithm of the wanted magnification
    zoom: f32,
    orbit: Vec2,
    toggle_pause: bool,
    /// The page whose key was pressed
    panel: Option<Panel>,
    is_interrupted: bool,
}

impl Mapper {
    pub fn new(tuning: Tuning, is_mac: bool) -> Self {
        Self {
            tuning,
            is_mac,
            keys: Keys::default(),
            heard: Vec::new(),
            down: Vec::with_capacity(16),
            presses: Presses::default(),
            pointer: Pointer::default(),
            position: None,
            new_clicks: Vec::with_capacity(8),
            waited: 0,
            is_held: false,
            is_swapped: false,
            is_over_interface: false,
            is_active: false,
            zoom: 0.0,
            orbit: Vec2::ZERO,
            toggle_pause: false,
            panel: None,
            is_interrupted: false,
        }
    }

    pub fn handle(&mut self, event: RawEvent) {
        let at = event.at;
        match event.input {
            RawInput::KeyDown { key, repeat: false } => self.key_down(key),
            // Also those of a key that went down in another window or in a menu
            RawInput::KeyDown { repeat: true, .. } => {}
            RawInput::KeyUp { key } => self.down.retain(|down| *down != key),
            RawInput::KeysLost => self.down.clear(),
            RawInput::PointerDown {
                button,
                position,
                alt,
                ctrl,
            } => {
                self.position = Some(position);
                self.is_swapped = self.is_mac && ctrl && button == PointerButton::Primary;
                let button = self.meant(button);
                let gesture = self.pointer.down(button, position, alt, at);
                self.gesture(gesture);
            }
            RawInput::PointerMoved { position } => {
                self.position = Some(position);
                let gesture = self.pointer.moved(position, &self.tuning.pointer);
                self.gesture(gesture);
            }
            RawInput::PointerUp { button, position } => {
                self.position = Some(position);
                let meant = self.meant(button);
                if button == PointerButton::Primary {
                    self.is_swapped = false;
                    self.is_held = false;
                }
                let gesture = self.pointer.up(meant, position, at, &self.tuning.pointer);
                self.gesture(gesture);
            }
            RawInput::PointerLost => self.release_pointer(),
            RawInput::Wheel { delta, unit, pinch } => {
                if self.is_active {
                    self.zoom += self.tuning.wheel.zoom(delta, unit, pinch);
                }
            }
            RawInput::FocusLost => {
                // Nobody reports what goes up while another window has the focus
                self.down.clear();
                self.release_pointer();
                self.is_interrupted = self.is_active;
            }
            RawInput::FullscreenLeft => self.is_interrupted = self.is_active,
        }
    }

    /// A trackpad with one button has a second one all the same: on a Mac a click with Ctrl held is a right click, and browsers
    /// report it as the primary button.
    fn meant(&self, button: PointerButton) -> PointerButton {
        if self.is_swapped {
            PointerButton::Secondary
        } else {
            button
        }
    }

    fn release_pointer(&mut self) {
        self.pointer.cancel();
        self.is_held = false;
        self.is_swapped = false;
    }

    /// A key that was pressed for the page that asks for one, and for nobody else. Whoever hits two at once has chosen the first.
    pub fn hear(&mut self, key: KeyHeard) {
        if !self.heard.last().is_some_and(is_settled_by) {
            self.heard.push(key);
        }
    }

    fn key_down(&mut self, key: KeyCode) {
        let Some(command) = self.keys.command(key) else { return };
        // In a menu only a key that makes the hero run is remembered. The others mean something else there.
        if !self.is_active && !matches!(command, Command::Go(_)) {
            return;
        }
        if !self.down.contains(&key) {
            self.down.push(key);
        }
        match command {
            Command::Act(action) => self.presses.push(action),
            // Of the pause and the pages only one can come up: the one that was asked for last.
            Command::Pause => (self.toggle_pause, self.panel) = (!self.toggle_pause, None),
            Command::Open(panel) => (self.toggle_pause, self.panel) = (false, Some(panel)),
            Command::Go(_) | Command::Fullscreen => {}
        }
    }

    fn gesture(&mut self, gesture: Option<Gesture>) {
        if !self.is_active {
            return;
        }
        match gesture {
            Some(Gesture::Click(position)) => {
                self.new_clicks.push(position);
                self.is_held = true;
            }
            Some(Gesture::Dodge) => self.presses.push(Action::Dodge),
            Some(Gesture::Orbit(way)) => {
                self.orbit += Vec2::new(way.x, -way.y) * self.tuning.pointer.radians_per_pixel;
            }
            None => {}
        }
    }

    /// Hands the hero over to the player or takes it back. Presses that still wait are dropped, so nothing fires late when a
    /// paused game continues, and the Enter that continues it in the menu means nothing to the hero. Who holds W runs on.
    pub fn set_active(&mut self, is_active: bool) {
        if self.is_active == is_active {
            return;
        }
        self.is_active = is_active;
        self.presses.clear();
        self.new_clicks.clear();
        self.release_pointer();
        self.down
            .retain(|key| matches!(self.keys.command(*key), Some(Command::Go(_))));
        (self.zoom, self.orbit) = (0.0, Vec2::ZERO);
    }

    /// Says where the buttons of the interface are. What was clicked there since the last frame belongs to them, even if the
    /// pointer has moved on since.
    pub fn leave_to_interface(&mut self, is_button: impl Fn(Vec2) -> bool) {
        self.is_over_interface = self.position.is_some_and(&is_button);
        if self.new_clicks.last().is_some_and(|last| is_button(*last)) {
            self.is_held = false;
        }
        for position in self.new_clicks.drain(..).filter(|position| !is_button(*position)) {
            self.presses.click(position);
        }
    }

    /// Everything since the previous call.
    pub fn take_frame(&mut self) -> FrameInput {
        let frame = FrameInput {
            zoom: (-self.zoom).exp(),
            orbit: self.orbit,
            toggle_pause: self.toggle_pause && !self.is_interrupted,
            is_interrupted: self.is_interrupted,
            panel: self.panel.filter(|_| !self.is_interrupted),
        };
        (self.zoom, self.orbit) = (0.0, Vec2::ZERO);
        (self.toggle_pause, self.panel, self.is_interrupted) = (false, None, false);
        frame
    }

    /// A click that nobody could aim with comes once more in the next step, for a second at most.
    pub fn wait(&mut self, position: Vec2, is_aimed: bool) {
        const LONGEST: u32 = 60;
        if is_aimed || self.waited == LONGEST {
            self.waited = 0;
        } else {
            self.waited += 1;
            self.presses.click_again(position);
        }
    }

    /// Input of the next fixed step.
    pub fn take_step(&mut self) -> StepInput {
        if !self.is_active {
            return StepInput::default();
        }
        let (pressed, click) = self.presses.take();
        let mut step = StepInput {
            pressed,
            click,
            is_held: self.is_held,
            // Whoever holds the button keeps running when the pointer crosses a part of the interface.
            pointer: self.position.filter(|_| self.is_held || !self.is_over_interface),
            ..StepInput::default()
        };
        for command in self.down.iter().filter_map(|key| self.keys.command(*key)) {
            match command {
                Command::Go(way) => step.go += way,
                Command::Act(Action::Main) => step.is_main_held = true,
                _ => {}
            }
        }
        // W and the arrow together are not faster than one of them, and neither are two directions.
        step.go = step.go.clamp(Vec2::NEG_ONE, Vec2::ONE).clamp_length_max(1.0);
        step
    }
}

#[cfg(test)]
mod tests {
    use ts_core::{Bound, Control, Settings};

    use super::super::wheel::WheelUnit;
    use super::*;

    fn mapper() -> Mapper {
        let mut mapper = Mapper::new(Tuning::read(), false);
        mapper.set_active(true);
        mapper
    }

    fn feed(mapper: &mut Mapper, at: f64, inputs: &[RawInput]) {
        for input in inputs {
            mapper.handle(RawEvent { at, input: *input });
        }
        mapper.leave_to_interface(|_| false);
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

    fn button_down(button: PointerButton, position: Vec2) -> RawInput {
        RawInput::PointerDown {
            button,
            position,
            alt: false,
            ctrl: false,
        }
    }

    fn button_up(button: PointerButton, position: Vec2) -> RawInput {
        RawInput::PointerUp { button, position }
    }

    fn pressed(mapper: &mut Mapper) -> Vec<Action> {
        mapper.take_step().pressed.iter().collect()
    }

    fn is_quiet(frame: FrameInput) -> bool {
        let is_still = frame.zoom == 1.0 && frame.orbit == Vec2::ZERO;
        is_still && !frame.toggle_pause && !frame.is_interrupted && frame.panel.is_none()
    }

    #[test]
    fn a_press_shorter_than_a_step_is_delivered_exactly_once() {
        let mut mapper = mapper();
        feed(&mut mapper, 100.0, &[down(KeyCode::Enter), up(KeyCode::Enter)]);
        let step = mapper.take_step();
        assert_eq!(step.pressed.iter().collect::<Vec<_>>(), [Action::Main]);
        assert!(!step.is_main_held);
        assert_eq!(mapper.take_step(), StepInput::default());
    }

    #[test]
    fn auto_repeat_is_ignored() {
        for key in [
            KeyCode::Tab,
            KeyCode::Digit1,
            KeyCode::KeyP,
            KeyCode::KeyH,
            KeyCode::KeyM,
        ] {
            let mut mapper = mapper();
            feed(&mut mapper, 0.0, &[down(key)]);
            mapper.take_step();
            mapper.take_frame();
            for _ in 0..30 {
                feed(&mut mapper, 600.0, &[repeat(key)]);
                assert_eq!(pressed(&mut mapper), []);
                assert!(is_quiet(mapper.take_frame()));
            }
        }
    }

    /// Some systems do not report that a key goes up while the Meta key is down.
    #[test]
    fn a_missing_release_does_not_swallow_the_next_press() {
        let mut mapper = mapper();
        for at in [0.0, 500.0] {
            feed(&mut mapper, at, &[down(KeyCode::Enter)]);
            assert_eq!(pressed(&mut mapper), [Action::Main]);
        }
        feed(&mut mapper, 600.0, &[down(KeyCode::KeyW), RawInput::KeysLost]);
        assert_eq!(mapper.take_step(), StepInput::default());
    }

    #[test]
    fn keys_lead_the_hero_in_eight_directions_at_the_same_speed() {
        let mut mapper = mapper();
        feed(&mut mapper, 0.0, &[down(KeyCode::KeyW), down(KeyCode::ArrowUp)]);
        assert_eq!(mapper.take_step().go, Vec2::Y);
        feed(&mut mapper, 0.0, &[down(KeyCode::KeyD)]);
        assert!(mapper.take_step().go.abs_diff_eq(Vec2::ONE.normalize(), 1e-5));
        feed(&mut mapper, 0.0, &[down(KeyCode::ArrowLeft), up(KeyCode::KeyW)]);
        assert_eq!(mapper.take_step().go, Vec2::Y, "left and right cancel each other");
    }

    /// Presses, releases, repeats and steps in any order: every press arrives once.
    #[test]
    fn no_press_is_lost_or_doubled_in_any_order_of_events_and_steps() {
        const KEYS: [(KeyCode, Action); 6] = [
            (KeyCode::Enter, Action::Main),
            (KeyCode::Tab, Action::Power1),
            (KeyCode::ShiftLeft, Action::Power2),
            (KeyCode::KeyE, Action::Power2),
            (KeyCode::Digit2, Action::Weapon2),
            (KeyCode::KeyH, Action::Heal),
        ];
        let mut mapper = mapper();
        let (mut sent, mut received) = ([0; Action::ALL.len()], [0; Action::ALL.len()]);
        let mut is_down = [false; KEYS.len()];
        let mut seed = 20_261_223_u32;
        let count = |mapper: &mut Mapper, received: &mut [u32; Action::ALL.len()]| {
            mapper
                .take_step()
                .pressed
                .iter()
                .for_each(|action| received[action as usize] += 1);
        };
        for time in 0..100_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let choice = (seed >> 24) as usize % 14;
            match KEYS.get(choice) {
                Some((key, _)) if is_down[choice] => {
                    feed(&mut mapper, f64::from(time), &[repeat(*key), up(*key)]);
                }
                Some((key, action)) => {
                    feed(&mut mapper, f64::from(time), &[down(*key)]);
                    sent[*action as usize] += 1;
                }
                None => count(&mut mapper, &mut received),
            }
            if let Some(is_down) = is_down.get_mut(choice) {
                *is_down = !*is_down;
            }
        }
        for _ in 0..8 {
            count(&mut mapper, &mut received);
        }
        assert!(sent[0] > 1000);
        assert_eq!(sent, received);
    }

    #[test]
    fn a_short_right_click_and_space_both_dodge() {
        let mut mapper = mapper();
        let button = PointerButton::Secondary;
        feed(&mut mapper, 0.0, &[button_down(button, Vec2::ZERO)]);
        feed(&mut mapper, 90.0, &[button_up(button, Vec2::ZERO)]);
        assert_eq!(pressed(&mut mapper), [Action::Dodge]);
        feed(&mut mapper, 200.0, &[down(KeyCode::Space)]);
        assert_eq!(pressed(&mut mapper), [Action::Dodge]);
    }

    #[test]
    fn on_a_mac_a_click_with_ctrl_is_a_right_click() {
        let click = RawInput::PointerDown {
            button: PointerButton::Primary,
            position: Vec2::ZERO,
            alt: false,
            ctrl: true,
        };
        for (is_mac, expected) in [(true, &[Action::Dodge][..]), (false, &[])] {
            let mut mapper = Mapper::new(Tuning::read(), is_mac);
            mapper.set_active(true);
            feed(&mut mapper, 0.0, &[click]);
            // Ctrl may be up again before the button is.
            feed(&mut mapper, 90.0, &[button_up(PointerButton::Primary, Vec2::ZERO)]);
            let step = mapper.take_step();
            assert_eq!(step.pressed.iter().collect::<Vec<_>>(), expected);
            assert_eq!(step.click.is_some(), !is_mac);
            // The next click without Ctrl is an ordinary one.
            feed(&mut mapper, 200.0, &[button_down(PointerButton::Primary, Vec2::ONE)]);
            assert_eq!(mapper.take_step().click, Some(Vec2::ONE));
        }
    }

    #[test]
    fn a_click_is_one_step_long_and_holding_lasts() {
        let mut mapper = mapper();
        let place = Vec2::new(30.0, 40.0);
        feed(&mut mapper, 0.0, &[button_down(PointerButton::Primary, place)]);
        let step = mapper.take_step();
        assert_eq!(
            (step.click, step.is_held, step.pointer),
            (Some(place), true, Some(place))
        );
        let on = place + Vec2::X * 9.0;
        feed(&mut mapper, 20.0, &[RawInput::PointerMoved { position: on }]);
        let step = mapper.take_step();
        assert_eq!((step.click, step.is_held, step.pointer), (None, true, Some(on)));
        feed(&mut mapper, 40.0, &[button_up(PointerButton::Primary, on)]);
        assert!(!mapper.take_step().is_held);
        feed(
            &mut mapper,
            60.0,
            &[button_down(PointerButton::Primary, on), RawInput::PointerLost],
        );
        let step = mapper.take_step();
        assert_eq!((step.click, step.is_held), (Some(on), false));
    }

    #[test]
    fn a_click_on_the_interface_does_not_reach_the_hero() {
        let mut mapper = mapper();
        let click = |mapper: &mut Mapper, is_on_button| {
            let input = button_down(PointerButton::Primary, Vec2::ONE);
            mapper.handle(RawEvent { at: 0.0, input });
            mapper.leave_to_interface(|_| is_on_button);
            mapper.take_step()
        };
        let step = click(&mut mapper, true);
        assert_eq!((step.click, step.is_held, step.pointer), (None, false, None));
        let step = click(&mut mapper, false);
        assert_eq!(
            (step.click, step.is_held, step.pointer),
            (Some(Vec2::ONE), true, Some(Vec2::ONE))
        );
        // Running on while the pointer crosses the interface
        mapper.leave_to_interface(|_| true);
        let step = mapper.take_step();
        assert_eq!((step.is_held, step.pointer), (true, Some(Vec2::ONE)));
    }

    /// A frame may take long, and the pointer does not wait for it.
    #[test]
    fn a_click_belongs_to_where_it_happened_and_not_to_where_the_pointer_is_by_now() {
        let (button, forest) = (Vec2::ONE, Vec2::splat(300.0));
        let up = |position| RawInput::PointerUp {
            button: PointerButton::Primary,
            position,
        };
        for (from, to, reaches_hero) in [(button, forest, None), (forest, button, Some(forest))] {
            let mut mapper = mapper();
            let events = [
                button_down(PointerButton::Primary, from),
                up(from),
                RawInput::PointerMoved { position: to },
            ];
            for input in events {
                mapper.handle(RawEvent { at: 0.0, input });
            }
            mapper.leave_to_interface(|position| position.distance(button) < 10.0);
            let step = mapper.take_step();
            assert_eq!((step.click, step.is_held), (reaches_hero, false));
        }
    }

    #[test]
    fn the_wheel_and_drags_of_one_frame_add_up() {
        let mut mapper = mapper();
        let wheel = RawInput::Wheel {
            delta: -60.0,
            unit: WheelUnit::Pixel,
            pinch: false,
        };
        let press = button_down(PointerButton::Secondary, Vec2::ZERO);
        feed(&mut mapper, 0.0, &[wheel, wheel, press]);
        for x in [20.0, 60.0, 100.0] {
            let position = Vec2::new(x, x);
            feed(&mut mapper, 2.0, &[RawInput::PointerMoved { position }]);
        }
        let frame = mapper.take_frame();
        assert!((frame.zoom - (-0.14_f32).exp()).abs() < 1e-5, "closer: {}", frame.zoom);
        let expected = Vec2::new(100.0, -100.0) * mapper.tuning.pointer.radians_per_pixel;
        assert!(
            frame.orbit.abs_diff_eq(expected, 1e-5),
            "to the right and down: {}",
            frame.orbit
        );
        assert_eq!(pressed(&mut mapper), []);
        assert!(is_quiet(mapper.take_frame()));
    }

    #[test]
    fn losing_the_focus_interrupts_and_releases_everything() {
        let mut mapper = mapper();
        let press = button_down(PointerButton::Primary, Vec2::ZERO);
        feed(&mut mapper, 0.0, &[down(KeyCode::KeyW), down(KeyCode::Enter), press]);
        mapper.take_step();
        feed(&mut mapper, 10.0, &[RawInput::FocusLost]);
        assert!(mapper.take_frame().is_interrupted);
        let step = mapper.take_step();
        assert_eq!((step.go, step.is_held, step.is_main_held), (Vec2::ZERO, false, false));
        assert!(is_quiet(mapper.take_frame()), "once");
    }

    #[test]
    fn in_a_menu_nothing_is_reported_and_nothing_fires_late() {
        let mut mapper = mapper();
        feed(&mut mapper, 0.0, &[down(KeyCode::Enter), down(KeyCode::KeyD)]);
        mapper.set_active(false);
        let wheel = RawInput::Wheel {
            delta: -120.0,
            unit: WheelUnit::Pixel,
            pinch: false,
        };
        let click = button_down(PointerButton::Primary, Vec2::ZERO);
        let menu = [
            down(KeyCode::Tab),
            down(KeyCode::KeyH),
            down(KeyCode::KeyM),
            down(KeyCode::KeyC),
            wheel,
            click,
            down(KeyCode::KeyP),
            RawInput::FocusLost,
        ];
        feed(&mut mapper, 10.0, &menu);
        assert!(is_quiet(mapper.take_frame()));
        assert_eq!(mapper.take_step(), StepInput::default());
        // The Enter that continues the game is still down and repeats. W went down in the menu as well.
        feed(&mut mapper, 20.0, &[down(KeyCode::KeyW), down(KeyCode::Enter)]);
        mapper.set_active(true);
        assert!(is_quiet(mapper.take_frame()), "no page opens late");
        feed(&mut mapper, 30.0, &[repeat(KeyCode::Enter)]);
        let step = mapper.take_step();
        assert_eq!(
            (step.pressed.iter().count(), step.click, step.is_main_held),
            (0, None, false)
        );
        assert!(
            !step.is_held,
            "the button that pressed a button of the menu leads nowhere"
        );
        assert_eq!(step.go, Vec2::Y, "who holds W runs on");
        feed(&mut mapper, 40.0, &[up(KeyCode::Enter), down(KeyCode::Enter)]);
        assert_eq!(pressed(&mut mapper), [Action::Main]);
    }

    /// W is held on the page of the keys while it becomes the key for something else.
    #[test]
    fn a_key_that_is_held_means_what_it_means_by_now() {
        let mut mapper = mapper();
        feed(&mut mapper, 0.0, &[down(KeyCode::KeyW)]);
        assert_eq!(mapper.take_step().go, Vec2::Y);
        mapper.set_active(false);
        let mut settings = Settings::default();
        let (code, label) = ("KeyI".into(), "I".into());
        settings.bind(Control::Avanti, Bound { code, label });
        mapper.keys = Keys::new(&settings, false);
        mapper.set_active(true);
        assert_eq!(mapper.take_step(), StepInput::default());
        feed(&mut mapper, 10.0, &[up(KeyCode::KeyW), down(KeyCode::KeyI)]);
        assert_eq!(mapper.take_step().go, Vec2::Y);
    }

    #[test]
    fn pause_acts_on_the_frame_and_an_interruption_wins() {
        let mut mapper = mapper();
        feed(&mut mapper, 0.0, &[down(KeyCode::Escape), up(KeyCode::Escape)]);
        assert!(mapper.take_frame().toggle_pause);
        for _ in 0..2 {
            feed(&mut mapper, 0.0, &[down(KeyCode::KeyP), up(KeyCode::KeyP)]);
        }
        assert!(is_quiet(mapper.take_frame()), "two presses in one frame change nothing");
        feed(&mut mapper, 0.0, &[down(KeyCode::Escape), RawInput::FullscreenLeft]);
        let frame = mapper.take_frame();
        assert!(frame.is_interrupted && !frame.toggle_pause);
    }

    /// Whoever hits a key twice while the page hangs wants to see the map all the same. One frame never asks for two pages.
    #[test]
    fn a_key_for_a_page_reaches_one_frame() {
        let press = |key| [down(key), up(key)];
        for (key, panel) in [(KeyCode::KeyM, Panel::Map), (KeyCode::KeyC, Panel::Sheet)] {
            for times in [1, 2] {
                let mut mapper = mapper();
                (0..times).for_each(|_| feed(&mut mapper, 0.0, &press(key)));
                assert_eq!(mapper.take_frame().panel, Some(panel));
                assert!(is_quiet(mapper.take_frame()), "once");
                assert_eq!(mapper.take_step(), StepInput::default(), "nothing for the hero");
            }
        }
        let mut mapper = mapper();
        feed(&mut mapper, 0.0, &press(KeyCode::KeyM));
        feed(&mut mapper, 0.0, &press(KeyCode::KeyC));
        assert_eq!(mapper.take_frame().panel, Some(Panel::Sheet), "the last one counts");
        for (other, is_pause) in [(down(KeyCode::Escape), true), (RawInput::FocusLost, false)] {
            feed(&mut mapper, 0.0, &press(KeyCode::KeyM));
            feed(&mut mapper, 0.0, &[other]);
            let frame = mapper.take_frame();
            assert_eq!(
                (frame.panel, frame.toggle_pause, frame.is_interrupted),
                (None, is_pause, !is_pause)
            );
            assert!(is_quiet(mapper.take_frame()), "and the map does not come later");
        }
    }
}
