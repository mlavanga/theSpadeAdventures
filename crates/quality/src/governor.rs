//! Holds the frame rate by turning two dials: the pixels of the 3D image, and the row of the table in `graphics.ron`.
//!
//! It knows nothing about the machine but the time between two frames and the share of it that the main thread works. A screen
//! shows a frame at its own pace, so time to spare cannot be seen; the governor has to try whether one notch more still arrives
//! on time. What was too much is not tried again for a while, and for twice as long after every failure. So it comes to rest.

use crate::{Graphics, Step};

/// One frame as it was measured, in milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// From the start of the frame before to the start of this one.
    pub interval: f32,
    /// How long the main thread worked for it.
    pub busy: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    /// Share of the pixels of the window that the 3D image has, per axis.
    pub scale: f32,
    /// Row of the table.
    pub step: usize,
}

impl Dial {
    fn is_at_least(self, other: Self) -> bool {
        self.scale > other.scale - 0.5 * NOTCH && self.step >= other.step
    }
}

/// The scales that are allowed in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub least: f32,
    pub most: f32,
}

impl Range {
    pub fn of(window: (u32, u32), graphics: &Graphics) -> Self {
        let share = |image: (u32, u32)| {
            let across = image.0 as f32 / window.0.max(1) as f32;
            (across, image.1 as f32 / window.1.max(1) as f32)
        };
        let ((across, down), (most_across, most_down)) = (share(graphics.smallest), share(graphics.largest));
        let most = most_across.min(most_down).min(1.0);
        Self {
            least: across.max(down).min(most),
            most,
        }
    }
}

/// Change of the scale that nobody notices.
const NOTCH: f32 = 0.025;
/// A longer frame is a pause: the page was hidden, or something was loaded.
const PAUSE: f32 = 250.0;
/// Time over which a strong and a slight overload are judged, in milliseconds. The first one is looked at twice in its time.
const QUICK: f32 = 300.0;
const CALM: f32 = 2000.0;
/// The same as [`CALM`] while the governor still looks for the size that suits the machine.
const SIZING: f32 = 600.0;
/// Frames that are under way when a dial turns still show the old cost.
const SETTLING: f32 = 120.0;
/// Shares of the goal: from here on it is a strong overload, a slight one, and up to here there is time to spare.
const STRONG: f32 = 1.18;
const SLIGHT: f32 = 1.025;
const ON_TIME: f32 = 1.012;
/// Shares of the goal that the main thread may take: beyond the first it sets the pace, up to the second the reach may come back to
/// normal, and only below the third it may grow further.
const HELD_UP: f32 = 0.85;
const ROOM: f32 = 0.75;
const PLENTY: f32 = 0.4;
/// First and longest wait before something that was too much is tried again.
const FIRST_WAIT: f32 = 20_000.0;
const LONGEST_WAIT: f32 = 640_000.0;
/// If the lowest dials bring less than this, they are not what the frame is waiting for.
const IN_VAIN: f32 = 0.94;

/// Sums over some frames.
#[derive(Clone, Copy, Debug, Default)]
struct Window {
    time: f32,
    busy: f32,
    longest: f32,
    frames: f32,
}

impl Window {
    fn add(&mut self, frame: Frame) {
        self.time += frame.interval;
        self.busy += frame.busy;
        self.longest = self.longest.max(frame.interval);
        self.frames += 1.0;
    }

    fn join(self, other: Self) -> Self {
        Self {
            time: self.time + other.time,
            busy: self.busy + other.busy,
            longest: self.longest.max(other.longest),
            frames: self.frames + other.frames,
        }
    }

    /// Mean time and work of a frame. The longest frame does not count: a single hitch says nothing.
    fn mean(&self) -> Frame {
        Frame {
            interval: (self.time - self.longest) / (self.frames - 1.0).max(1.0),
            busy: self.busy / self.frames.max(1.0),
        }
    }
}

/// What was too much, and when it may be tried again.
#[derive(Clone, Copy, Debug)]
struct Trouble {
    dial: Dial,
    until: f32,
    wait: f32,
}

#[derive(Debug)]
pub struct Governor {
    steps: &'static [Step],
    /// The row to which the governor returns when it can. It goes further only if every pixel is there and time is left over.
    normal: usize,
    goal: f32,
    range: Range,
    dial: Dial,
    /// Follows the dial within a few frames.
    shown: f32,
    /// The last two halves of the quick window.
    quick: [Window; 2],
    calm: Window,
    settling: f32,
    is_sizing: bool,
    trouble: Option<Trouble>,
    /// The dial and the frame time with which the present overload began.
    fall: Option<(Dial, f32)>,
    /// Milliseconds per frame that neither pixels nor reach can beat: a slow screen, a browser that saves power, or a main thread that is
    /// too slow for the goal.
    pace: f32,
    /// It is the main thread.
    is_held_up: bool,
    clock: f32,
}

impl Governor {
    pub fn new(graphics: &'static Graphics, range: Range, goal: f32, start: Dial) -> Self {
        let mut governor = Self {
            steps: &graphics.steps,
            normal: start.step,
            goal,
            range,
            dial: start,
            shown: start.scale,
            quick: Default::default(),
            calm: Window::default(),
            settling: 0.0,
            is_sizing: true,
            trouble: None,
            fall: None,
            pace: 0.0,
            is_held_up: false,
            clock: 0.0,
        };
        governor.set_range(range, start.scale);
        governor
    }

    /// What has to be drawn now.
    pub fn dial(&self) -> Dial {
        Dial {
            scale: self.shown,
            step: self.dial.step,
        }
    }

    /// The window has another size, and the image that was drawn so far would be this share of it.
    pub fn set_range(&mut self, range: Range, scale: f32) {
        self.range = range;
        self.dial.scale = scale.clamp(range.least, range.most);
        self.shown = self.dial.scale;
        self.forget();
    }

    /// Sets the row to which the governor returns when it can.
    pub fn set_normal(&mut self, step: usize) {
        self.normal = step;
    }

    /// Another frame rate is wanted.
    pub fn set_goal(&mut self, goal: f32) {
        self.goal = goal;
        self.forget();
    }

    /// What was learned no longer holds.
    fn forget(&mut self) {
        self.is_sizing = true;
        self.trouble = None;
        self.fall = None;
        self.free();
        self.begin_anew();
    }

    fn free(&mut self) {
        self.pace = 0.0;
        self.is_held_up = false;
    }

    fn begin_anew(&mut self) {
        self.quick = Default::default();
        self.calm = Window::default();
        self.settling = SETTLING;
    }

    pub fn frame(&mut self, frame: Frame) {
        if frame.interval > PAUSE {
            self.begin_anew();
            return;
        }
        self.clock += frame.interval;
        // Down at once, up without haste.
        let most = frame.interval * if self.dial.scale < self.shown { 0.0012 } else { 0.0001 };
        self.shown += (self.dial.scale - self.shown).clamp(-most, most);
        if self.settling > 0.0 {
            self.settling -= frame.interval;
            return;
        }
        self.quick[1].add(frame);
        self.calm.add(frame);
        if self.quick[1].time >= 0.5 * QUICK {
            let whole = self.quick[0].join(self.quick[1]);
            self.quick = [self.quick[1], Window::default()];
            let mean = whole.mean();
            if whole.time >= 0.9 * QUICK && whole.frames >= 5.0 && mean.interval > STRONG * self.aim() {
                self.lower(mean);
                return;
            }
        }
        if self.calm.time >= if self.is_sizing { SIZING } else { CALM } {
            let mean = self.calm.mean();
            self.calm = Window::default();
            if mean.interval > SLIGHT * self.aim() {
                self.lower(mean);
            } else if mean.interval < ON_TIME * self.aim() {
                self.raise(mean);
            }
        }
    }

    fn aim(&self) -> f32 {
        self.goal.max(self.pace)
    }

    fn lower(&mut self, mean: Frame) {
        let excess = mean.interval / self.aim();
        let Dial { scale, step } = self.dial;
        let (first, first_mean) = *self.fall.get_or_insert((self.dial, mean.interval));
        // With fewer pixels the main thread has the same work.
        let is_held_up = mean.busy > HELD_UP * self.aim();
        let can_shrink = scale > self.range.least;
        if can_shrink && step <= self.normal && (!is_held_up || step == 0) {
            let fitting = scale * (1.0 / excess).sqrt().max(0.8);
            self.turn(Dial {
                scale: fitting.min(scale - NOTCH).max(self.range.least),
                step,
            });
        } else if step > 0 {
            let fitting = self.steps[step].reach / excess.min(1.6);
            let lower = self.steps[..step].iter().rposition(|row| row.reach <= fitting);
            self.turn(Dial {
                scale,
                step: lower.unwrap_or(0),
            });
        } else if mean.interval > IN_VAIN * first_mean {
            // Everything is at its lowest, and that has not helped: somebody else sets the pace. A main thread that is too slow is
            // glad about everything that is not drawn. A slow screen is not, so all of it comes back.
            self.pace = mean.interval;
            self.is_held_up = is_held_up;
            if !is_held_up {
                self.dial = first;
            }
            self.trouble = None;
            self.fall = None;
            self.is_sizing = false;
            self.begin_anew();
        }
    }

    /// Goes down, away from what was too much.
    fn turn(&mut self, dial: Dial) {
        let again = self.trouble.filter(|trouble| self.dial.is_at_least(trouble.dial));
        let wait = again.map_or(FIRST_WAIT, |trouble| (2.0 * trouble.wait).min(LONGEST_WAIT));
        self.trouble = Some(Trouble {
            dial: self.dial,
            until: self.clock + wait,
            wait,
        });
        self.is_sizing = false;
        self.dial = dial;
        self.begin_anew();
    }

    fn raise(&mut self, mean: Frame) {
        self.fall = None;
        if mean.interval < IN_VAIN * self.pace {
            self.free();
        }
        let Some(next) = self.next(mean) else {
            self.is_sizing = false;
            return;
        };
        if let Some(trouble) = self.trouble
            && next.is_at_least(trouble.dial)
            && self.clock < trouble.until
        {
            return;
        }
        self.dial = next;
        self.begin_anew();
    }

    /// The dial above the present one: first the usual reach, then every pixel, then more reach.
    fn next(&self, mean: Frame) -> Option<Dial> {
        let Dial { scale, step } = self.dial;
        let has_room = |share: f32| {
            let above = self.steps.get(step + 1);
            above.is_some_and(|above| mean.busy * above.reach / self.steps[step].reach < share * self.aim())
        };
        let farther = Dial { scale, step: step + 1 };
        if step < self.normal && has_room(ROOM) {
            return Some(farther);
        }
        // Most laptops have one source of power for the processor and the graphics card, so a main thread that is late gets the larger share.
        let Range { least, most } = self.range;
        let most = if self.is_held_up { 0.5 * (least + most) } else { most };
        if scale < most {
            let has_much_time = self.is_sizing || mean.interval < 0.7 * self.aim();
            let more = if has_much_time { 2.0 * NOTCH } else { NOTCH };
            let scale = (scale + more).min(most);
            return Some(Dial { scale, step });
        }
        (step >= self.normal && has_room(PLENTY)).then_some(farther)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::graphics;

    const FULL_HD: (u32, u32) = (1920, 1080);

    /// An imaginary machine. Times in milliseconds, at 1920 x 1080 pixels and a reach of 1.
    #[derive(Clone, Copy, Debug)]
    struct Machine {
        /// The graphics chip: for the pixels, and for everything that does not depend on them.
        pixels: f32,
        shapes: f32,
        /// The main thread: always, and for what it draws.
        rules: f32,
        draws: f32,
        /// Time between two pictures of the screen.
        screen: f32,
    }

    const WEAK: Machine = Machine {
        pixels: 24.0,
        shapes: 9.0,
        rules: 7.0,
        draws: 5.0,
        screen: 16.667,
    };
    /// The laptop on which the game was made, with Chrome.
    const AVERAGE: Machine = Machine {
        pixels: 6.5,
        shapes: 7.5,
        rules: 6.5,
        draws: 3.0,
        screen: 16.667,
    };
    const STRONG: Machine = Machine {
        pixels: 1.0,
        shapes: 0.7,
        rules: 1.5,
        draws: 0.6,
        screen: 16.667,
    };

    struct Run {
        governor: Governor,
        /// Work that the screen has not shown yet.
        backlog: f32,
        dials: Vec<(f32, Dial)>,
        clock: f32,
        frames: u32,
    }

    impl Run {
        fn new(goal: f32) -> Self {
            let graphics = graphics();
            let start = Dial {
                scale: 0.8,
                step: graphics.step_of(1.0),
            };
            let governor = Governor::new(graphics, Range::of(FULL_HD, graphics), goal, start);
            Self {
                governor,
                backlog: 0.0,
                dials: vec![(0.0, start)],
                clock: 0.0,
                frames: 0,
            }
        }

        /// Lets the machine draw for some seconds and gives the mean time per frame.
        fn go(&mut self, machine: Machine, seconds: f32) -> f32 {
            let (from, frames) = (self.clock, self.frames);
            while self.clock < from + seconds * 1000.0 {
                let Dial { scale, step } = self.governor.dial();
                let reach = graphics().steps[step].reach;
                let busy = machine.rules + machine.draws * reach;
                let chip = machine.pixels * scale * scale + machine.shapes * reach;
                // Pictures wait in a queue, so a screen of 60 Hz can show 50 pictures a second on average.
                self.backlog += chip.max(busy + 1.0);
                let pictures = (self.backlog / machine.screen - 0.01).ceil().max(1.0);
                self.backlog = (self.backlog - pictures * machine.screen)
                    .max(-0.99 * machine.screen)
                    .min(0.0);
                let interval = pictures * machine.screen;
                self.governor.frame(Frame { interval, busy });
                self.clock += interval;
                self.frames += 1;
                if self.dials.last().is_none_or(|last| last.1 != self.governor.dial) {
                    self.dials.push((self.clock / 1000.0, self.governor.dial));
                }
            }
            (self.clock - from) / (self.frames - frames) as f32
        }

        fn is_within_limits(&self) -> bool {
            let range = Range::of(FULL_HD, graphics());
            let rows = graphics().steps.len();
            let mut dials = self.dials.iter().map(|(_, dial)| *dial).chain([self.governor.dial()]);
            dials.all(|dial| (range.least..=range.most).contains(&dial.scale) && dial.step < rows)
        }

        /// How often the dials changed their direction since this second.
        fn turns_since(&self, second: f32) -> usize {
            let late: Vec<_> = self
                .dials
                .iter()
                .filter(|(at, _)| *at >= second)
                .map(|(_, dial)| dial)
                .collect();
            let moves: Vec<bool> = late.windows(2).map(|pair| pair[1].is_at_least(*pair[0])).collect();
            moves.windows(2).filter(|pair| pair[0] != pair[1]).count()
        }
    }

    #[test]
    fn a_weak_machine_gets_fewer_pixels_first_and_then_less_forest() {
        let mut run = Run::new(graphics().smooth);
        run.go(WEAK, 20.0);
        let first = run
            .dials
            .iter()
            .position(|(_, dial)| dial.step < graphics().step_of(1.0));
        let smallest = Range::of(FULL_HD, graphics()).least;
        assert!(
            first.is_some_and(|first| run.dials[first].1.scale == smallest),
            "{:?}",
            run.dials
        );
        let mean = run.go(WEAK, 100.0);
        assert!(
            run.governor.dial.scale == smallest && run.governor.dial.step < 5,
            "{:?}",
            run.governor.dial
        );
        assert!(mean < 17.2, "{mean} ms");
        assert!(run.turns_since(30.0) <= 8, "{:?}", run.dials);
        assert!(run.is_within_limits());
    }

    #[test]
    fn this_laptop_keeps_the_whole_forest_and_comes_to_rest() {
        let mut run = Run::new(graphics().smooth);
        run.go(AVERAGE, 30.0);
        let mean = run.go(AVERAGE, 120.0);
        let Dial { scale, step } = run.governor.dial;
        assert_eq!(graphics().steps[step].reach, 1.0, "{:?}", run.dials);
        assert!((0.67..=1.0).contains(&scale), "{scale}");
        assert!(mean < 1000.0 / 58.0, "{mean} ms");
        assert!(run.turns_since(30.0) <= 4, "{:?}", run.dials);
        assert!(run.is_within_limits());
    }

    #[test]
    fn a_strong_machine_gets_every_pixel_within_seconds_and_then_more_forest() {
        let mut run = Run::new(graphics().smooth);
        run.go(STRONG, 6.0);
        assert_eq!(run.governor.dial.scale, 1.0, "{:?}", run.dials);
        let mean = run.go(STRONG, 60.0);
        assert_eq!(graphics().steps[run.governor.dial.step].reach, 3.0, "{:?}", run.dials);
        assert!(mean < 16.8, "{mean} ms");
        assert!(run.is_within_limits());
    }

    #[test]
    fn an_overload_is_answered_within_half_a_second_and_forgotten_later() {
        let mut run = Run::new(graphics().smooth);
        run.go(AVERAGE, 40.0);
        let calm = run.governor.dial;
        let overload = Machine {
            pixels: 14.0,
            shapes: 8.0,
            ..AVERAGE
        };
        for _ in 0..5 {
            // Not always at the same moment of a window.
            run.go(AVERAGE, 0.07);
            let before = run.governor.dial();
            run.go(overload, 0.5);
            assert!(run.governor.dial().scale < before.scale - 0.05, "{:?}", run.dials);
            run.go(overload, 3.0);
            assert!(run.go(overload, 1.0) < 18.5, "{:?}", run.dials);
            run.go(AVERAGE, 90.0);
            assert!(run.governor.dial().scale > calm.scale - 3.0 * NOTCH, "{:?}", run.dials);
        }
        assert!(run.is_within_limits());
    }

    #[test]
    fn a_busy_main_thread_costs_reach_and_not_pixels() {
        let slow = Machine {
            rules: 7.0,
            draws: 12.0,
            pixels: 3.0,
            shapes: 2.0,
            screen: 16.667,
        };
        let mut run = Run::new(graphics().smooth);
        run.go(slow, 60.0);
        let mean = run.go(slow, 60.0);
        let Dial { scale, step } = run.governor.dial;
        assert!(graphics().steps[step].reach < 1.0 && scale > 0.79, "{:?}", run.dials);
        assert!(mean < 17.2, "{mean} ms");
    }

    #[test]
    fn a_main_thread_that_is_too_slow_for_every_reach_gets_as_little_as_possible() {
        let late = Machine {
            rules: 19.0,
            draws: 4.0,
            pixels: 9.0,
            shapes: 3.0,
            screen: 16.667,
        };
        let mut run = Run::new(graphics().smooth);
        run.go(late, 60.0);
        let Dial { scale, step } = run.governor.dial;
        assert!(step == 0 && scale < 0.84, "{:?}", run.dials);
        // What held it up is gone.
        run.go(AVERAGE, 90.0);
        let Dial { step, .. } = run.governor.dial;
        assert_eq!(graphics().steps[step].reach, 1.0, "{:?}", run.dials);
    }

    #[test]
    fn a_single_hitch_and_a_hidden_page_change_nothing() {
        let mut run = Run::new(graphics().smooth);
        run.go(AVERAGE, 40.0);
        let before = run.governor.dial;
        for interval in [120.0, 5000.0] {
            run.governor.frame(Frame { interval, busy: 100.0 });
            run.go(AVERAGE, 1.5);
            assert!(run.governor.dial.is_at_least(before), "{:?}", run.dials);
        }
    }

    #[test]
    fn a_slow_screen_does_not_cost_quality() {
        for screen in [20.0, 25.0, 33.333] {
            let slow = Machine { screen, ..STRONG };
            let mut run = Run::new(graphics().smooth);
            run.go(slow, 12.0);
            let Dial { scale, step } = run.governor.dial;
            assert!(
                scale >= 0.8 && graphics().steps[step].reach >= 1.0,
                "{screen}: {:?}",
                run.dials
            );
            // Back on the mains the screen is as fast as ever.
            run.go(STRONG, 60.0);
            assert_eq!(run.governor.pace, 0.0);
        }
    }

    #[test]
    fn thirty_frames_a_second_are_used_for_sharpness() {
        let mut run = Run::new(graphics().smooth);
        run.go(WEAK, 30.0);
        let smooth = run.governor.dial;
        run.governor.set_goal(graphics().sharp);
        run.go(WEAK, 60.0);
        assert!(run.governor.dial.scale > smooth.scale + 0.2, "{:?}", run.dials);
        assert!(run.go(WEAK, 30.0) < 35.0, "{:?}", run.dials);
    }

    #[test]
    fn the_image_has_between_720_lines_and_the_whole_window() {
        let range = |window| Range::of(window, graphics());
        assert_eq!(
            range(FULL_HD),
            Range {
                least: 2.0 / 3.0,
                most: 1.0
            }
        );
        // A Mac or a 4K screen, a small window, a very wide screen.
        assert_eq!(
            range((3840, 2160)),
            Range {
                least: 1.0 / 3.0,
                most: 2.0 / 3.0
            }
        );
        assert_eq!(range((1000, 600)), Range { least: 1.0, most: 1.0 });
        let wide = range((5120, 1080));
        assert!(wide.least <= wide.most && wide.most == 0.5);
        assert!(range((0, 0)).most <= 1.0);
    }

    proptest! {
        #[test]
        fn no_machine_drives_it_out_of_its_limits(
            pixels in 0.1f32..80.0, shapes in 0.1f32..60.0, rules in 0.5f32..60.0, draws in 0.1f32..40.0,
            screen in prop::sample::select(vec![4.167f32, 6.944, 8.333, 13.333, 16.667, 20.0, 33.333]),
        ) {
            let machine = Machine { pixels, shapes, rules, draws, screen };
            let mut run = Run::new(graphics().smooth);
            run.go(machine, 40.0);
            run.go(STRONG, 10.0);
            run.go(machine, 20.0);
            prop_assert!(run.is_within_limits(), "{:?}", run.dials);
        }
    }
}
