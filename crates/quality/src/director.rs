//! Turns the options of the player, the size of the window and the measured frames into what is drawn.

use ts_core::Quality;

use crate::{Dial, Frame, Governor, Graphics, Level, Range, Step, graphics};

/// What is drawn in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    /// Width and height of the 3D image in pixels.
    pub size: (u32, u32),
    pub step: Step,
}

#[derive(Debug)]
pub struct Director {
    window: (u32, u32),
    quality: Quality,
    is_smooth: bool,
    governor: Governor,
}

impl Default for Director {
    fn default() -> Self {
        let graphics = graphics();
        let window = (1920, 1080);
        let range = Range::of(window, graphics);
        let start = dial_of(graphics, graphics.start, window, range);
        Self {
            window,
            quality: Quality::Auto,
            is_smooth: true,
            governor: Governor::new(graphics, range, graphics.smooth, start),
        }
    }
}

impl Director {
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
        let graphics = graphics();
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
        }
    }

    /// Milliseconds that a frame should take.
    pub fn goal(&self) -> f32 {
        if self.is_smooth {
            graphics().smooth
        } else {
            graphics().sharp
        }
    }

    pub fn frame(&mut self, frame: Frame) {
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
        Picture {
            size,
            step: graphics().steps[step],
        }
    }

    fn dial(&self) -> Dial {
        let graphics = graphics();
        let level = match self.quality {
            Quality::Auto => return self.governor.dial(),
            Quality::Basso => graphics.basso,
            Quality::Medio => graphics.medio,
            Quality::Alto => graphics.alto,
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
            director.frame(Frame {
                interval: 50.0,
                busy: 40.0,
            });
        }
        assert_eq!(director.picture(), before);
        // Back to automatic it begins from there and does something about it.
        director.set((1920, 1080), Quality::Auto, true);
        assert_eq!(director.picture().size, before.size);
        for _ in 0..40 {
            director.frame(Frame {
                interval: 50.0,
                busy: 8.0,
            });
        }
        assert!(director.picture().size.0 < 1700, "{:?}", director.picture());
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
