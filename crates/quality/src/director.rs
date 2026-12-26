//! Turns the options of the player, the size of the window and the measured frames into what is drawn.

use ts_core::Quality;

use crate::{Dial, Frame, Governor, Graphics, Level, Range, Step, graphics, handheld, rhythm};

/// What is drawn in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    /// Width and height of the 3D image in pixels.
    pub size: (u32, u32),
    pub step: Step,
}

#[derive(Debug)]
pub struct Director {
    /// What this device may draw.
    graphics: &'static Graphics,
    window: (u32, u32),
    quality: Quality,
    is_smooth: bool,
    /// Milliseconds from one refresh of the screen to the next, or 0 as long as nobody knows.
    refresh: f32,
    /// Milliseconds since the last excuse.
    since: f32,
    governor: Governor,
}

impl Default for Director {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Director {
    /// On a phone or a tablet nothing is drawn larger or farther than [`crate::Handheld`] says.
    pub fn new(is_handheld: bool) -> Self {
        let graphics = if is_handheld { handheld() } else { graphics() };
        let window = (1920, 1080);
        let range = Range::of(window, graphics);
        let start = dial_of(graphics, graphics.start, window, range);
        Self {
            graphics,
            window,
            quality: Quality::Auto,
            is_smooth: true,
            refresh: 0.0,
            since: f32::INFINITY,
            governor: Governor::new(graphics, range, graphics.smooth, start),
        }
    }

    /// Applies the options and the window. It may be called in every frame.
    pub fn set(&mut self, window: (u32, u32), quality: Quality, is_smooth: bool) {
        let window = if window.0 == 0 || window.1 == 0 {
            self.window
        } else {
            window
        };
        let (before, is_rated) = (self.window, is_smooth != self.is_smooth);
        // Coming back to the automatic level begins where the fixed one was.
        let left = (quality == Quality::Auto && self.quality != quality).then(|| self.dial());
        (self.window, self.quality, self.is_smooth) = (window, quality, is_smooth);
        let graphics = self.graphics;
        if window != before {
            // The image keeps its pixels, not its share of the window: a large screen does not make the machine faster.
            let lines = self.governor.dial().scale * before.1 as f32;
            self.governor
                .set_range(Range::of(window, graphics), lines / window.1 as f32);
        }
        if is_rated {
            self.governor.set_goal(self.goal());
        }
        if let Some(dial) = left {
            let normal = graphics.step_of(graphics.start.reach);
            let start = Dial {
                step: dial.step.min(normal),
                ..dial
            };
            self.governor = Governor::new(graphics, Range::of(window, graphics), self.goal(), start);
            self.governor.set_normal(normal);
            // The forest is about to change all at once.
            self.excuse();
        }
    }

    /// Tells how many milliseconds lie between two refreshes of the screen.
    pub fn set_refresh(&mut self, refresh: f32) {
        self.refresh = refresh;
        // It is measured again and again, and what the governor has learned is lost with a new goal.
        if (self.goal() / self.governor.goal() - 1.0).abs() > 0.005 {
            self.governor.set_goal(self.goal());
        }
    }

    pub fn is_smooth(&self) -> bool {
        self.is_smooth
    }

    /// For how many refreshes of the screen a picture stays.
    pub fn stay(&self) -> u32 {
        if self.is_smooth {
            1
        } else {
            rhythm::count(self.graphics.sharp, self.refresh)
        }
    }

    /// Milliseconds that a frame should take. Without "60 frames per second" every picture stays for whole refreshes of the screen.
    pub fn goal(&self) -> f32 {
        if self.is_smooth {
            self.graphics.smooth
        } else {
            rhythm::stay(self.graphics.sharp, self.refresh)
        }
    }

    /// The next frames say nothing about the machine: the screen is a new one, the camera has jumped, or nobody looks at the window.
    pub fn excuse(&mut self) {
        self.since = 0.0;
        self.governor.excuse();
    }

    /// Takes the last frame, and how much of the forest around the camera is there, from 0 to 1.
    pub fn frame(&mut self, frame: Frame, built: f32) {
        let change = &self.graphics.change;
        if self.since < change.hurry {
            self.since += frame.interval;
            if built < change.built {
                self.governor.excuse();
            }
        }
        if self.quality == Quality::Auto {
            self.governor.frame(frame);
        }
    }

    pub fn picture(&self) -> Picture {
        let Dial { scale, step } = self.dial();
        // Many effects halve the image, so both sides are even.
        let even = |side: u32| ((side as f32 * scale * 0.5).round() as u32 * 2).clamp(2, side.max(2));
        let size = if scale >= 1.0 {
            self.window
        } else {
            (even(self.window.0), even(self.window.1))
        };
        let step = match self.quality {
            // On its way from one row to another.
            Quality::Auto => self.graphics.at(self.governor.reach()),
            _ => self.graphics.steps[step],
        };
        Picture { size, step }
    }

    fn dial(&self) -> Dial {
        let graphics = self.graphics;
        let level = match self.quality {
            Quality::Auto => return self.governor.dial(),
            Quality::Basso => graphics.basso,
            Quality::Medio => graphics.medio,
            // Ultra draws the same picture with more effects, which are not the business of this crate.
            Quality::Alto | Quality::Ultra => graphics.alto,
        };
        // Half the frames leave time for twice the pixels.
        let lines = if self.is_smooth {
            level.lines
        } else {
            level.lines * 7 / 5
        };
        dial_of(
            graphics,
            Level { lines, ..level },
            self.window,
            Range::of(self.window, graphics),
        )
    }
}

fn dial_of(graphics: &Graphics, level: Level, window: (u32, u32), range: Range) -> Dial {
    Dial {
        scale: (level.lines as f32 / window.1.max(1) as f32).clamp(range.least, range.most),
        step: graphics.step_of(level.reach),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(window: (u32, u32), quality: Quality, is_smooth: bool) -> Picture {
        let mut director = Director::default();
        director.set(window, quality, is_smooth);
        director.picture()
    }

    #[test]
    fn fixed_levels_cost_the_same_on_every_screen() {
        for window in [(1920, 1080), (3840, 2160), (2560, 1440)] {
            assert_eq!(picture(window, Quality::Basso, true).size, (1280, 720));
            assert_eq!(picture(window, Quality::Medio, true).size, (1600, 900));
        }
        assert_eq!(picture((1920, 1080), Quality::Alto, true).size, (1920, 1080));
        assert_eq!(picture((3840, 2160), Quality::Alto, true).size, (2560, 1440));
        assert_eq!(
            picture((1373, 651), Quality::Basso, true).size,
            (1373, 651),
            "a small window is drawn as it is"
        );
    }

    #[test]
    fn fixed_levels_do_not_follow_the_speed() {
        let mut director = Director::default();
        director.set((1920, 1080), Quality::Alto, true);
        let before = director.picture();
        for _ in 0..600 {
            let frame = Frame {
                interval: 50.0,
                busy: 40.0,
            };
            director.frame(frame, 1.0);
        }
        assert_eq!(director.picture(), before);
        // Back to automatic it begins from there and does something about it.
        director.set((1920, 1080), Quality::Auto, true);
        assert_eq!(director.picture().size, before.size);
        for _ in 0..40 {
            let frame = Frame {
                interval: 50.0,
                busy: 8.0,
            };
            director.frame(frame, 1.0);
        }
        assert!(director.picture().size.0 < 1700, "{:?}", director.picture());
    }

    /// Nobody sees more on so small a screen, and it costs memory, battery and heat: on the first real phone the graphics took 1.4 GB.
    #[test]
    fn a_fast_phone_stops_where_nobody_sees_more() {
        let ten_minutes_on = |is_handheld: bool| {
            let mut director = Director::new(is_handheld);
            director.set((3120, 1440), Quality::Auto, true);
            let fast = Frame {
                interval: 16.667,
                busy: 3.0,
            };
            (0..36_000).for_each(|_| director.frame(fast, 1.0));
            director.picture()
        };
        let (phone, computer) = (ten_minutes_on(true), ten_minutes_on(false));
        assert_eq!((phone.size, phone.step.reach), ((2340, 1080), 1.6));
        assert_eq!((computer.size, computer.step.reach), ((2560, 1182), 3.0));
        for quality in [Quality::Alto, Quality::Ultra] {
            let mut phone = Director::new(true);
            phone.set((3200, 2136), quality, false);
            assert_eq!((phone.picture().size.1, phone.picture().step.reach), (1080, 1.6));
        }
    }

    #[test]
    fn options_take_effect_at_once() {
        let mut director = Director::default();
        let window = (1920, 1080);
        director.set(window, Quality::Basso, true);
        let smooth = director.picture();
        director.set(window, Quality::Basso, false);
        assert!(director.picture().size.1 > smooth.size.1 && director.goal() > 33.0);
        director.set(window, Quality::Alto, true);
        assert_eq!((director.picture().size, director.goal()), (window, graphics().smooth));
    }

    #[test]
    fn half_the_frames_fit_the_refreshes_of_every_screen() {
        for (hertz, goal) in [
            (60.0, 33.333),
            (120.0, 33.333),
            (144.0, 34.722),
            (75.0, 26.667),
            (50.0, 40.0),
        ] {
            let mut director = Director::default();
            director.set((1920, 1080), Quality::Auto, false);
            assert_eq!(director.goal(), graphics().sharp, "as long as nobody knows the screen");
            director.set_refresh(1000.0 / hertz);
            assert!((director.goal() - goal).abs() < 0.01, "{hertz} Hz: {}", director.goal());
            assert!(
                (director.governor.goal() - goal).abs() < 0.01,
                "{hertz} Hz: {}",
                director.governor.goal()
            );
            // Small errors of the measurement make no new goal.
            let before = director.governor.goal();
            director.set_refresh(1000.3 / hertz);
            assert_eq!(director.governor.goal(), before);
            director.set((1920, 1080), Quality::Auto, true);
            assert_eq!(director.governor.goal(), graphics().smooth);
        }
    }

    #[test]
    fn the_haze_and_the_air_change_without_a_jump() {
        let mut director = Director::default();
        let (mut last, mut least) = (director.picture().step, 1.0f32);
        for _ in 0..600 {
            // The main thread is far too slow.
            let frame = Frame {
                interval: 33.333,
                busy: 30.0,
            };
            director.frame(frame, 1.0);
            let step = director.picture().step;
            assert!((step.reach / last.reach - 1.0).abs() < 0.045, "{last:?} -> {step:?}");
            assert!((step.air - last.air).abs() < 0.08, "{last:?} -> {step:?}");
            (last, least) = (step, least.min(step.reach));
        }
        assert_eq!(least, 0.5);
    }

    #[test]
    fn building_after_a_jump_is_not_judged_but_not_for_ever() {
        let hurried = Frame {
            interval: 50.0,
            busy: 45.0,
        };
        // Until the reach begins to fall, in milliseconds.
        let judged = |is_excused: bool, building: f32| {
            let mut director = Director::default();
            if is_excused {
                director.excuse();
            }
            (1..400).map(|frames| frames as f32 * hurried.interval).find(|time| {
                director.frame(hurried, if *time < building { 0.7 } else { 1.0 });
                director.picture().step.reach < 1.0
            })
        };
        assert!(judged(false, 0.0).is_some_and(|time| time <= 500.0));
        assert!(judged(true, 0.0).is_some_and(|time| (1000.0..=1500.0).contains(&time)));
        assert!(judged(true, 2500.0).is_some_and(|time| (3400.0..=4000.0).contains(&time)));
        // A machine that never gets ready.
        assert!(judged(true, f32::INFINITY).is_some_and(|time| (4900.0..=5600.0).contains(&time)));
        // The forest lags behind a hero who is quick, without a jump.
        assert!(judged(false, f32::INFINITY).is_some_and(|time| time <= 500.0));
    }

    #[test]
    fn a_larger_window_does_not_begin_with_more_pixels() {
        let start = picture((1920, 1080), Quality::Auto, true).size;
        assert_eq!(picture((3840, 2160), Quality::Auto, true).size, start);
        // From a small window to the full screen and back.
        let mut director = Director::default();
        director.set((1280, 720), Quality::Auto, true);
        director.set((1920, 1080), Quality::Auto, true);
        assert_eq!(director.picture().size, (1280, 720));
        director.set((1024, 576), Quality::Auto, true);
        assert_eq!(director.picture().size, (1024, 576));
    }

    #[test]
    fn a_new_window_keeps_the_image_within_its_limits() {
        let mut director = Director::default();
        for window in [
            (3840, 2160),
            (800, 600),
            (0, 0),
            (5120, 1440),
            (1080, 1920),
            (1920, 1081),
        ] {
            director.set(window, Quality::Auto, true);
            let (width, height) = director.picture().size;
            assert!(
                width <= 2560 && height <= 1440 && width > 1 && height > 1,
                "{window:?}: {width} x {height}"
            );
        }
    }
}
