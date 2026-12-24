//! Holds the frame rate by turning two dials: the pixels of the 3D image, and the row of the table in `graphics.ron`.
//!
//! It knows nothing about the machine but the time between two frames and the share of it that the main thread works. A screen
//! shows a frame at its own pace, so time to spare cannot be seen; the governor has to try whether one notch more still arrives
//! on time. What was too much is not tried again for a while, and for twice as long after every failure. So it comes to rest.
//!
//! The dials turn at once, and the view follows them within half a second without a jump.

use crate::Graphics;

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
/// A longer frame is a pause if it comes alone: the page was hidden, or something was loaded.
const PAUSE: f32 = 250.0;
/// A frame that takes so many times longer than it should is far too long. [`SEVERAL`] of them among the last [`LATELY`] are an overload,
/// however long they are. They need not follow each other: Chrome hides short frames between those of a graphics card that is much too
/// slow.
const FAR: f32 = 3.0;
const SEVERAL: u32 = 3;
const LATELY: usize = 5;
/// The view changes by no more in one frame than it does in so many milliseconds.
const STRIDE: f32 = 100.0;
/// Time over which a strong and a slight overload are judged, in milliseconds. The first one is looked at twice in its time, and needs at
/// least so many frames.
const QUICK: f32 = 300.0;
const ENOUGH: f32 = 4.0;
const CALM: f32 = 2000.0;
/// The same as [`CALM`] while the governor still looks for the size that suits the machine, and on the way back to the usual reach.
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
/// An overload so soon after a raise comes from it.
const ATTEMPT: f32 = 3000.0;
/// First and longest wait before something that was too much is tried again. Everybody sees the haze, so the usual reach gets its second
/// chance sooner than the pixels, or a reach beyond the usual one.
const FIRST_WAIT: f32 = 20_000.0;
const SHORT_WAIT: f32 = 5000.0;
const LONGEST_WAIT: f32 = 640_000.0;
/// After so long without trouble the last one is forgotten.
const FORGIVEN: f32 = 30_000.0;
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
    fn of(frames: &[Frame]) -> Self {
        let mut window = Self::default();
        frames.iter().for_each(|frame| window.add(*frame));
        window
    }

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

/// Mean time and work of a few frames that are all too long.
fn mean(frames: &[Frame]) -> Frame {
    let sum = |part: fn(&Frame) -> f32| frames.iter().map(part).sum::<f32>() / frames.len().max(1) as f32;
    Frame {
        interval: sum(|frame| frame.interval),
        busy: sum(|frame| frame.busy),
    }
}

/// What was too much, and when it may be tried again.
#[derive(Clone, Copy, Debug)]
struct Trouble {
    dial: Dial,
    until: f32,
    wait: f32,
}

impl Trouble {
    fn is_reached(&self, dial: Dial, part: usize) -> bool {
        // Fewer pixels do not make the forest cheaper, but less forest leaves time for pixels.
        if part == REACH {
            dial.step >= self.dial.step
        } else {
            dial.is_at_least(self.dial)
        }
    }
}

/// An overload that is not over yet.
#[derive(Clone, Copy, Debug)]
struct Fall {
    /// The dial and the frame time with which it began.
    dial: Dial,
    interval: f32,
    /// Whether the trouble with each dial has been noted.
    is_noted: [bool; 2],
}

/// The two dials in lists.
const SCALE: usize = 0;
const REACH: usize = 1;

#[derive(Debug)]
pub struct Governor {
    graphics: &'static Graphics,
    /// The row to which the governor returns when it can. It goes further only if every pixel is there and time is left over.
    normal: usize,
    goal: f32,
    range: Range,
    dial: Dial,
    /// What is drawn: a scale and a reach that follow the dial.
    shown: f32,
    reach: f32,
    /// The last frames, the latest first, and which of the last 32 were far too long, the latest in the lowest bit.
    last: [Frame; LATELY],
    late: u32,
    /// The last two halves of the quick window.
    quick: [Window; 2],
    calm: Window,
    settling: f32,
    /// Milliseconds that are not judged.
    excused: f32,
    is_sizing: bool,
    /// For the scale and for the reach.
    trouble: [Option<Trouble>; 2],
    fall: Option<Fall>,
    /// The dial before the last raise, and when that was.
    raised: Option<(Dial, f32)>,
    /// Milliseconds per frame that neither pixels nor reach can beat: a slow screen, a browser that saves power, or a main thread that is
    /// too slow for the goal.
    pace: f32,
    /// It is the main thread.
    is_held_up: bool,
    clock: f32,
}

impl Governor {
    pub fn new(graphics: &'static Graphics, range: Range, goal: f32, start: Dial) -> Self {
        let nothing = Frame {
            interval: 0.0,
            busy: 0.0,
        };
        let mut governor = Self {
            graphics,
            normal: start.step,
            goal,
            range,
            dial: start,
            shown: start.scale,
            reach: graphics.steps[start.step].reach,
            last: [nothing; LATELY],
            late: 0,
            quick: Default::default(),
            calm: Window::default(),
            settling: 0.0,
            excused: 0.0,
            is_sizing: true,
            trouble: [None; 2],
            fall: None,
            raised: None,
            pace: 0.0,
            is_held_up: false,
            clock: 0.0,
        };
        governor.set_range(range, start.scale);
        governor
    }

    /// What has to be drawn now, with the row that is nearest to [`Self::reach`].
    pub fn dial(&self) -> Dial {
        Dial {
            scale: self.shown,
            step: self.graphics.step_of(self.reach),
        }
    }

    /// How far the forest has to be drawn now, which can be between two rows.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// Something else than the forest takes the time for a moment. What is measured is not judged for a while.
    pub fn excuse(&mut self) {
        self.excused = self.graphics.change.excused;
        self.begin_anew();
        self.late = 0;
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

    pub fn goal(&self) -> f32 {
        self.goal
    }

    /// What was learned no longer holds.
    fn forget(&mut self) {
        self.is_sizing = true;
        self.trouble = [None; 2];
        self.fall = None;
        self.raised = None;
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
        if self.excused > 0.0 {
            self.excused -= frame.interval.min(STRIDE);
        } else {
            self.judge(frame);
        }
        self.follow(frame.interval.min(STRIDE));
    }

    fn judge(&mut self, frame: Frame) {
        let was_late = self.late != 0;
        let is_late = frame.interval > FAR * self.aim();
        self.late = self.late << 1 | u32::from(is_late);
        self.last.rotate_right(1);
        self.last[0] = frame;
        if is_late && self.can_go_down() {
            let lately = self.late & ((1 << LATELY) - 1);
            if lately.count_ones() >= SEVERAL {
                // From the first of them on.
                let since = (u32::BITS - lately.leading_zeros()) as usize;
                self.lower(mean(&self.last[..since]));
                return;
            }
        }
        if is_late && !was_late && frame.interval > PAUSE {
            self.begin_anew();
            return;
        }
        self.clock += frame.interval;
        if self.settling > 0.0 {
            // Until the view has become smaller, the frames still cost what was too much.
            if !self.is_shrinking() {
                self.settling -= frame.interval;
            }
            return;
        }
        self.quick[1].add(frame);
        if self.quick[1].time >= 0.5 * QUICK {
            let whole = self.quick[0].join(self.quick[1]);
            self.quick = [self.quick[1], Window::default()];
            let mean = whole.mean();
            if whole.time >= 0.9 * QUICK && whole.frames >= ENOUGH && mean.interval > STRONG * self.aim() {
                self.lower(mean);
                return;
            }
        }
        // While the view still grows, nobody knows what all of it costs.
        if self.is_growing() {
            return;
        }
        self.calm.add(frame);
        if self.calm.time < SIZING {
            return;
        }
        let mean = self.calm.mean();
        let is_over = self.is_sizing || self.calm.time >= CALM;
        // The last frames as well, because an overload may just have begun.
        let is_on_time =
            [mean, Window::of(&self.last).mean()].map(|mean| mean.interval < ON_TIME * self.aim()) == [true; 2];
        if is_over {
            self.calm = Window::default();
        }
        if is_over && mean.interval > SLIGHT * self.aim() {
            self.lower(mean);
        } else if is_on_time && (is_over || self.dial.step < self.normal) {
            self.raise(mean);
        }
    }

    /// Brings the view nearer to the dial: down quickly, but never in one jump, and up without haste.
    fn follow(&mut self, time: f32) {
        let most = time * if self.dial.scale < self.shown { 0.0012 } else { 0.0001 };
        self.shown += (self.dial.scale - self.shown).clamp(-most, most);
        let change = &self.graphics.change;
        let wanted = self.wanted_reach();
        let seconds = if wanted < self.reach {
            change.nearer
        } else {
            change.farther
        };
        let most = std::f32::consts::LN_2 * time / (1000.0 * seconds);
        let ratio = wanted / self.reach;
        self.reach = if (ratio - 1.0).abs() <= most {
            wanted
        } else {
            self.reach * ratio.clamp(1.0 - most, 1.0 + most)
        };
    }

    fn wanted_reach(&self) -> f32 {
        self.graphics.steps[self.dial.step].reach
    }

    fn is_shrinking(&self) -> bool {
        self.dial.scale < self.shown || self.wanted_reach() < self.reach
    }

    fn is_growing(&self) -> bool {
        self.dial.scale > self.shown || self.wanted_reach() > self.reach
    }

    fn can_go_down(&self) -> bool {
        self.dial.scale > self.range.least || self.dial.step > 0
    }

    fn aim(&self) -> f32 {
        self.goal.max(self.pace)
    }

    fn lower(&mut self, mean: Frame) {
        let excess = mean.interval / self.aim();
        let Dial { scale, step } = self.dial;
        let mut fall = self.fall.unwrap_or(Fall {
            dial: self.dial,
            interval: mean.interval,
            is_noted: [false; 2],
        });
        // With fewer pixels the main thread has the same work.
        let is_held_up = mean.busy > HELD_UP * self.aim();
        let can_shrink = scale > self.range.least;
        let attempt = self.raised.take().filter(|(_, at)| self.clock - at < ATTEMPT);
        let (part, dial) = if let Some((before, _)) = attempt {
            // What has just been tried was too much, and what was there before had been good enough.
            (if before.step < step { REACH } else { SCALE }, before)
        } else if can_shrink && step <= self.normal && (!is_held_up || step == 0) {
            let fitting = scale * (1.0 / excess).sqrt().max(0.8);
            let scale = fitting.min(scale - NOTCH).max(self.range.least);
            (SCALE, Dial { scale, step })
        } else if step > 0 {
            let steps = &self.graphics.steps;
            let fitting = steps[step].reach / excess.min(1.6);
            let lower = steps[..step].iter().rposition(|row| row.reach <= fitting).unwrap_or(0);
            // First goes what is more than usual, then the pixels follow.
            let least = if step > self.normal { self.normal } else { 0 };
            let step = lower.max(least);
            (REACH, Dial { scale, step })
        } else {
            if mean.interval > IN_VAIN * fall.interval {
                // Everything is at its lowest, and that has not helped: somebody else sets the pace. A main thread that is too slow is
                // glad about everything that is not drawn. A slow screen is not, so all of it comes back.
                self.pace = mean.interval;
                self.is_held_up = is_held_up;
                if !is_held_up {
                    self.dial = fall.dial;
                }
                self.trouble = [None; 2];
                self.fall = None;
                self.is_sizing = false;
                self.begin_anew();
            }
            return;
        };
        // The dials between the first and the last one may have been good enough. They are tried when the overload is over.
        if !fall.is_noted[part] {
            fall.is_noted[part] = true;
            self.note(fall.dial, part);
        }
        self.fall = Some(fall);
        self.turn(dial);
    }

    /// This dial was too much. It gets another chance later, and later still if the last trouble was not long ago.
    fn note(&mut self, dial: Dial, part: usize) {
        let is_again = |trouble: &Trouble| self.clock < trouble.until + trouble.wait.max(FORGIVEN);
        let is_usual = part == REACH && dial.step <= self.normal;
        let first = if is_usual { SHORT_WAIT } else { FIRST_WAIT };
        let wait = self.trouble[part]
            .filter(is_again)
            .map_or(first, |trouble| (2.0 * trouble.wait).min(LONGEST_WAIT));
        self.trouble[part] = Some(Trouble {
            dial,
            until: self.clock + wait,
            wait,
        });
    }

    /// Goes down.
    fn turn(&mut self, dial: Dial) {
        self.is_sizing = false;
        self.dial = dial;
        self.late = 0;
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
        let part = if next.step > self.dial.step { REACH } else { SCALE };
        if self.trouble[part].is_some_and(|trouble| trouble.is_reached(next, part) && self.clock < trouble.until) {
            return;
        }
        self.raised = Some((self.dial, self.clock));
        self.dial = next;
        // Frames that are still under way cost less, so the quick window can go on watching: it finds nothing that is not there.
        self.calm = Window::default();
    }

    /// The dial above the present one: first the usual reach, then every pixel, then more reach.
    fn next(&self, mean: Frame) -> Option<Dial> {
        let Dial { scale, step } = self.dial;
        let has_room = |share: f32| {
            let steps = &self.graphics.steps;
            let above = steps.get(step + 1);
            above.is_some_and(|above| mean.busy * above.reach / steps[step].reach < share * self.aim())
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
        /// A browser lets the main thread wait inside its drawing commands while the graphics chip is behind, so it seems to work.
        is_browser: bool,
        /// Milliseconds per frame while the forest is changed to another reach.
        builds: f32,
    }

    const WEAK: Machine = Machine {
        pixels: 24.0,
        shapes: 9.0,
        rules: 7.0,
        draws: 5.0,
        screen: 16.667,
        is_browser: false,
        builds: 1.0,
    };
    /// The laptop on which the game was made, with Chrome.
    const AVERAGE: Machine = Machine {
        pixels: 6.5,
        shapes: 7.5,
        rules: 6.5,
        draws: 3.0,
        screen: 16.667,
        is_browser: false,
        builds: 1.0,
    };
    const STRONG: Machine = Machine {
        pixels: 1.0,
        shapes: 0.7,
        rules: 1.5,
        draws: 0.6,
        screen: 16.667,
        is_browser: false,
        builds: 1.0,
    };

    struct Run {
        governor: Governor,
        /// Work that the screen has not shown yet.
        backlog: f32,
        dials: Vec<(f32, Dial)>,
        clock: f32,
        frames: u32,
        /// The reach of the last frame, and when it changed.
        built: (f32, f32),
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
                built: (1.0, f32::NEG_INFINITY),
            }
        }

        /// Lets the machine draw for some seconds and gives the mean time per frame.
        fn go(&mut self, machine: Machine, seconds: f32) -> f32 {
            let (from, frames) = (self.clock, self.frames);
            while self.clock < from + seconds * 1000.0 {
                let (scale, reach) = (self.governor.dial().scale, self.governor.reach());
                if reach != self.built.0 {
                    self.built = (reach, self.clock);
                }
                let builds = if self.clock - self.built.1 < 300.0 {
                    machine.builds
                } else {
                    0.0
                };
                let busy = machine.rules + machine.draws * reach + builds;
                let chip = machine.pixels * scale * scale + machine.shapes * reach;
                // Pictures wait in a queue, so a screen of 60 Hz can show 50 pictures a second on average.
                self.backlog += chip.max(busy + 1.0);
                let pictures = (self.backlog / machine.screen - 0.01).ceil().max(1.0);
                self.backlog = (self.backlog - pictures * machine.screen)
                    .max(-0.99 * machine.screen)
                    .min(0.0);
                let interval = pictures * machine.screen;
                let is_behind = chip > 0.95 * self.governor.goal();
                let busy = if machine.is_browser && is_behind {
                    busy.max(chip.min(interval))
                } else {
                    busy
                };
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

    /// Frames of the same length until a dial goes down. Returns how many it took.
    fn answer(governor: &mut Governor, interval: f32) -> u32 {
        for frames in 1..500 {
            let (dial, shown) = (governor.dial, (governor.dial().scale, governor.reach()));
            governor.frame(Frame { interval, busy: 8.0 });
            if !governor.dial.is_at_least(dial) {
                assert!(
                    governor.dial().scale < shown.0 || governor.reach() < shown.1,
                    "the view follows in the same frame"
                );
                return frames;
            }
        }
        500
    }

    #[test]
    fn every_overload_is_answered_in_time_at_any_moment_and_for_both_goals() {
        for goal in [graphics().smooth, graphics().sharp] {
            for excess in [1.3, 1.5, 2.0, 2.4, 2.8, 3.2, 4.5, 6.0, 9.0, 12.0, 18.0, 30.0, 60.0] {
                for calm in 0..150 {
                    let mut run = Run::new(goal);
                    // It has found its place, and the present moment is anywhere in its windows.
                    answer(&mut run.governor, 2.0 * goal);
                    for _ in 0..200 + calm {
                        run.governor.frame(Frame {
                            interval: goal,
                            busy: 0.5 * goal,
                        });
                    }
                    let frames = answer(&mut run.governor, excess * goal);
                    let time = frames as f32 * excess * goal;
                    assert!(
                        time <= 500.0 || frames <= 3,
                        "goal {goal} ms, {excess} times as long, after {calm} calm frames: {time} ms, {frames} frames"
                    );
                }
            }
        }
    }

    /// Times between the frames of Chrome 155 on this laptop, in the full screen, while a test program kept the graphics card busy for
    /// about 120 and for about 200 ms with every picture.
    #[test]
    fn short_frames_between_the_long_ones_hide_no_overload() {
        let slow = [
            133.7, 352.3, 170.6, 149.6, 188.9, 333.2, 0.4, 183.3, 16.7, 335.6, 14.6, 352.4,
        ];
        let slower = [
            256.3, 303.7, 266.6, 300.3, 0.3, 288.5, 250.0, 533.2, 285.7, 250.3, 16.7, 535.8,
        ];
        let worst = [
            333.0, 16.7, 352.0, 0.4, 340.0, 16.7, 335.0, 0.3, 350.0, 16.0, 333.0, 0.4,
        ];
        for (name, pattern) in [("slow", slow), ("slower", slower), ("worst", worst)] {
            // The overload begins with a long frame.
            for start in (0..pattern.len()).filter(|start| pattern[*start] > 50.0) {
                let mut run = Run::new(graphics().smooth);
                run.go(AVERAGE, 40.0);
                let before = run.governor.dial;
                let answered = (1..=60).find(|frames| {
                    let interval = pattern[(start + frames - 1) % pattern.len()];
                    run.governor.frame(Frame { interval, busy: 9.0 });
                    run.governor.dial != before
                });
                assert!(
                    answered.is_some_and(|frames| frames <= 5),
                    "{name} from {start}: {answered:?}"
                );
                // And it goes on down to the lowest dials, although some frames are longer than a pause.
                let lowest = (1..=60).find(|frames| {
                    let interval = pattern[(start + frames) % pattern.len()];
                    run.governor.frame(Frame { interval, busy: 9.0 });
                    !run.governor.can_go_down()
                });
                assert!(
                    lowest.is_some_and(|frames| frames <= 40),
                    "{name} from {start}: {lowest:?}"
                );
            }
        }
    }

    #[test]
    fn a_machine_that_is_far_too_weak_gets_all_the_help_there_is() {
        let hopeless = Machine {
            pixels: 25.0 * AVERAGE.pixels,
            shapes: 25.0 * AVERAGE.shapes,
            rules: 3.0 * AVERAGE.rules,
            draws: 3.0 * AVERAGE.draws,
            screen: 16.667,
            is_browser: false,
            builds: 1.0,
        };
        let mut run = Run::new(graphics().smooth);
        let first = run.go(hopeless, 0.9);
        assert!(first > 270.0, "{first} ms");
        run.go(hopeless, 8.0);
        assert!(!run.governor.can_go_down(), "{:?}", run.dials);
        let mean = run.go(hopeless, 60.0);
        assert!(mean < 0.62 * first, "{first} ms at first, {mean} ms in the end");
        assert!(!run.governor.can_go_down() && run.is_within_limits(), "{:?}", run.dials);
    }

    /// The greatest change of the reach from one frame to the next, and the milliseconds until it rests.
    fn watch_the_view(governor: &mut Governor, frame: Frame) -> (f32, f32) {
        let (mut most, mut time, mut clock) = (0.0f32, 0.0, 0.0);
        while clock < 3000.0 {
            let before = governor.reach();
            governor.follow(frame.interval.min(STRIDE));
            clock += frame.interval;
            let change = (governor.reach() / before).ln().abs();
            most = most.max(change);
            if change > 0.0 {
                time = clock;
            }
        }
        (most, time)
    }

    #[test]
    fn the_view_shrinks_quickly_but_never_in_one_jump() {
        for interval in [6.944, 16.667, 33.333, 60.0, 300.0] {
            let mut run = Run::new(graphics().smooth);
            run.go(AVERAGE, 40.0);
            // Four rows at once.
            run.governor.dial.step = 1;
            let (most, time) = watch_the_view(&mut run.governor, Frame { interval, busy: 8.0 });
            assert_eq!(
                run.governor.reach(),
                graphics().steps[1].reach,
                "it arrives, and rests there"
            );
            // Neighbouring rows look alike, and half of that is what one sees of the haze at 30 pictures per second.
            assert!(
                most < if interval < 34.0 { 0.045 } else { 0.125 },
                "{interval} ms: {most}"
            );
            assert!(
                time < if interval < 100.0 { 560.0 } else { 6.0 * interval },
                "{interval} ms: {time} ms"
            );
            // The way back takes its time.
            run.governor.dial.step = 2;
            let (most, time) = watch_the_view(&mut run.governor, Frame { interval, busy: 8.0 });
            assert!(most < 0.03 && time > 380.0, "{interval} ms: {most}, {time} ms");
        }
    }

    #[test]
    fn a_burst_of_work_on_a_new_screen_is_not_judged() {
        let burst = [900.0, 60.0, 55.0, 400.0, 70.0, 60.0, 45.0, 80.0, 50.0, 40.0, 65.0];
        for (is_excused, is_calm) in [(true, true), (false, false)] {
            let mut run = Run::new(graphics().smooth);
            run.go(AVERAGE, 20.0);
            let before = run.governor.dial;
            if is_excused {
                run.governor.excuse();
            }
            for interval in burst {
                run.governor.frame(Frame { interval, busy: 50.0 });
            }
            run.go(AVERAGE, 1.0);
            assert_eq!(run.governor.dial.is_at_least(before), is_calm, "{:?}", run.dials);
        }
        // Afterwards everything is judged again.
        let mut run = Run::new(graphics().smooth);
        run.governor.excuse();
        run.go(WEAK, 1.0);
        assert_eq!(run.dials.len(), 1, "{:?}", run.dials);
        run.go(WEAK, 0.5);
        assert!(run.dials.len() > 1, "{:?}", run.dials);
    }

    /// Something else on the machine worked for a second. The forest comes back without a long wait.
    #[test]
    fn the_usual_reach_returns_soon_after_it_was_lost() {
        let mut run = Run::new(graphics().smooth);
        run.go(AVERAGE, 20.0);
        let disturbed = Machine {
            rules: 40.0,
            draws: 20.0,
            ..AVERAGE
        };
        run.go(disturbed, 1.5);
        assert!(run.governor.reach() < 0.7, "{:?}", run.dials);
        run.go(AVERAGE, 8.0);
        assert_eq!(run.governor.reach(), 1.0, "{:?}", run.dials);
    }

    /// Work of other programs, and places that cost more than others: every half a second something else, and every frame a little.
    fn unrest(clock: f32, frame: u32) -> f32 {
        let chance = |seed: u32| (seed.wrapping_mul(2_654_435_769) >> 16) as f32 / 65_536.0;
        0.85 + 0.45 * chance((clock / 500.0) as u32 + 7) + 0.25 * chance(frame.wrapping_mul(31))
    }

    /// Plays on an uneasy machine. Returns how often the reach and the scale turned around by more than a little.
    fn play_uneasily(run: &mut Run, machine: Machine, seconds: f32) -> (usize, usize) {
        let end = run.clock + 1000.0 * seconds;
        let (mut reaches, mut scales) = (Turns::new(run.governor.reach()), Turns::new(run.governor.dial().scale));
        while run.clock < end {
            let unrest = unrest(run.clock, run.frames);
            let now = Machine {
                pixels: machine.pixels * unrest,
                shapes: machine.shapes * unrest,
                rules: machine.rules * unrest,
                draws: machine.draws * unrest,
                ..machine
            };
            run.go(now, 0.001);
            reaches.see(run.governor.reach());
            scales.see(run.governor.dial().scale);
        }
        (reaches.number, scales.number)
    }

    /// Counts how often a value goes back by a tenth.
    struct Turns {
        extreme: f32,
        is_up: bool,
        number: usize,
    }

    impl Turns {
        fn new(value: f32) -> Self {
            Self {
                extreme: value,
                is_up: false,
                number: 0,
            }
        }

        fn see(&mut self, value: f32) {
            let ratio = value / self.extreme;
            if self.is_up == (ratio > 1.0) {
                self.extreme = value;
            } else if !(0.9..1.1).contains(&ratio) {
                (self.extreme, self.is_up, self.number) = (value, !self.is_up, self.number + 1);
            }
        }
    }

    #[test]
    fn an_uneasy_machine_at_its_limit_does_not_swing() {
        for goal in [graphics().smooth, graphics().sharp] {
            for factor in [0.6, 0.7, 0.8, 0.9, 1.0, 1.15, 1.3, 1.6] {
                for builds in [0.0, 4.0, 10.0] {
                    let factor = factor * goal / graphics().smooth;
                    let machine = Machine {
                        pixels: 6.5 * factor,
                        shapes: 9.0 * factor,
                        rules: 6.5 * factor,
                        draws: 6.0 * factor,
                        screen: 16.667,
                        is_browser: true,
                        builds,
                    };
                    let mut run = Run::new(goal);
                    play_uneasily(&mut run, machine, 30.0);
                    let (reaches, scales) = play_uneasily(&mut run, machine, 120.0);
                    assert!(
                        reaches <= 4 && scales <= 4,
                        "goal {goal}, {factor:.2} times this laptop, builds {builds}: {reaches} and {scales} turns, {:?}",
                        run.dials
                    );
                }
            }
        }
    }

    #[test]
    fn a_busy_main_thread_costs_reach_and_not_pixels() {
        let slow = Machine {
            rules: 7.0,
            draws: 12.0,
            pixels: 3.0,
            shapes: 2.0,
            screen: 16.667,
            is_browser: false,
            builds: 1.0,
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
            is_browser: false,
            builds: 1.0,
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
        // The last one: the page was hidden, and the first pictures after that take long as well.
        for intervals in [
            &[120.0][..],
            &[5000.0],
            &[700.0],
            &[60_000.0, 90.0],
            &[5000.0, 16.7, 300.0],
        ] {
            for interval in intervals {
                let (interval, busy) = (*interval, 100.0);
                run.governor.frame(Frame { interval, busy });
            }
            run.go(AVERAGE, 1.5);
            assert!(run.governor.dial.is_at_least(before), "{intervals:?}: {:?}", run.dials);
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
            is_browser: bool, builds in 0.0f32..10.0,
        ) {
            let machine = Machine { pixels, shapes, rules, draws, screen, is_browser, builds };
            let mut run = Run::new(graphics().smooth);
            run.go(machine, 40.0);
            run.go(STRONG, 10.0);
            run.go(machine, 20.0);
            prop_assert!(run.is_within_limits(), "{:?}", run.dials);
        }
    }
}
