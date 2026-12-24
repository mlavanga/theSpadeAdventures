//! What is out of place and glides back: the hands that slide along a vine, the soles that are shown after a step up.

use glam::Vec3;
use ts_collision::STEP_SECONDS;

use crate::tuning::Glide;

/// How far something is away from where it belongs, and how fast that changes. A push changes only the speed and a step only the
/// place, so nothing that is shown with it ever jerks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Settling {
    pub off: Vec3,
    pub speed: Vec3,
}

impl Settling {
    /// One step back, without swinging beyond. Most of the way takes twice `seconds`.
    pub fn step(&mut self, seconds: f32) {
        let rate = 1.0 / seconds.max(1e-3);
        let kept = libm::expf(-rate * STEP_SECONDS);
        let pull = self.speed + self.off * rate;
        self.off = (self.off + pull * STEP_SECONDS) * kept;
        self.speed = (self.speed - pull * (rate * STEP_SECONDS)) * kept;
    }
}

/// The soles that are shown. The body of the rules gets onto a root or down from a stone within one step. Whoever looks at it sees it
/// rise and sink as somebody does who runs over them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Soles {
    /// Only its height counts.
    lag: Settling,
    /// Speed up or down with which the shown soles follow the ground.
    pace: f32,
}

impl Soles {
    /// How much higher than the body it has to be shown.
    pub fn above(&self) -> f32 {
        self.lag.off.y
    }

    /// One step in which the body went up by `rose` metres. The ground under it leads up with `slope` metres per second, right ahead
    /// the body is about to get `soon` metres higher than that, and what is solid below its middle ends `room` metres under its
    /// soles: the shown ones never get deeper than that.
    pub fn step(&mut self, rose: f32, slope: f32, soon: f32, room: f32, tuning: &Glide) {
        let (sink, land) = tuning.bend;
        self.pace += (slope - self.pace).clamp(-sink * STEP_SECONDS, land * STEP_SECONDS);
        self.lag.off.y -= rose - self.pace * STEP_SECONDS + soon;
        self.lag.step(tuning.settle);
        self.lag.off.y += soon;
        let deepest = -room.max(0.0);
        if self.lag.off.y < deepest {
            self.lag.off.y = deepest;
            self.lag.speed.y = self.lag.speed.y.max(0.0);
            self.pace = slope;
        }
    }

    /// One step in the air or on a vine, where nothing jumps.
    pub fn fly(&mut self, tuning: &Glide) {
        self.pace = 0.0;
        self.lag.step(tuning.settle);
        if self.lag.off.y.abs() < 1e-4 {
            *self = Self::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning;

    #[test]
    fn a_catch_begins_with_the_speed_of_the_fall_and_ends_at_the_grip() {
        let mut hands = Settling {
            off: Vec3::new(0.8, 0.0, 0.0),
            speed: Vec3::NEG_Y * 6.0,
        };
        let (mut before, mut deepest) = (hands, 0.0_f32);
        for step in 0..90 {
            hands.step(tuning().swing.settle);
            let change = (hands.speed - before.speed).length();
            assert!(change < 6.0 * 0.35, "the speed jumps by {change} m/s in step {step}");
            deepest = deepest.min(hands.off.y);
            before = hands;
        }
        assert!((-0.35..-0.12).contains(&deepest), "the vine gives way by {deepest} m");
        assert!(hands.off.length() < 0.01, "{:?} after 1.5 s", hands.off);
    }

    /// Heights of the shown soles for a body that runs with these heights, on free ground below the middle.
    fn shown(heights: impl IntoIterator<Item = (f32, f32)>) -> Vec<f32> {
        let (mut soles, mut before) = (Soles::default(), None);
        let heights = heights.into_iter().map(|(height, slope)| {
            soles.step(height - before.unwrap_or(height), slope, 0.0, 9.0, &tuning().run.glide);
            before = Some(height);
            height + soles.above()
        });
        heights.collect()
    }

    /// Largest change of the speed from one step to the next, in m/s.
    fn roughest(heights: &[f32]) -> f32 {
        let speeds = heights.windows(2).map(|pair| (pair[1] - pair[0]) / STEP_SECONDS);
        let speeds: Vec<f32> = speeds.collect();
        speeds
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_step_up_is_shown_as_a_glide() {
        let shown = shown((0..60).map(|step| (if step < 10 { 0.0 } else { 0.35 }, 0.0)));
        let largest = shown.windows(2).map(|pair| pair[1] - pair[0]).fold(0.0, f32::max);
        assert!(largest < 0.08, "{largest} m in one step");
        assert!(shown.is_sorted(), "never down again");
        assert!((shown[59] - 0.35).abs() < 0.005 && shown[30] > 0.33, "{shown:?}");
    }

    #[test]
    fn running_down_from_a_round_stone_is_shown_without_a_bump() {
        // The body follows the round surface ever faster and then lies on the ground at once.
        let round = |step: u32| 0.4 - 0.4 * (1.0 - libm::cosf(0.17 * step as f32));
        let height = |step: u32| if step < 9 { round(step) } else { 0.0 };
        let slope = |step: u32| {
            if step < 9 {
                (round(step + 1) - round(step)) / STEP_SECONDS
            } else {
                0.0
            }
        };
        let body: Vec<(f32, f32)> = (0..50).map(|step| (height(step), slope(step))).collect();
        let shown = shown(body.iter().copied());
        let body: Vec<f32> = body.into_iter().map(|(height, _)| height).collect();
        assert!(
            roughest(&body) > 4.0 && roughest(&shown) < 2.0,
            "{} and {}",
            roughest(&body),
            roughest(&shown)
        );
        assert!(
            shown.iter().zip(&body).all(|(shown, body)| *shown > body - 0.03),
            "hardly ever below it"
        );
        assert!(shown[49].abs() < 0.01, "{}", shown[49]);
    }

    #[test]
    fn a_long_slope_is_shown_as_it_is() {
        let shown = shown((0..90).map(|step| (3.0 * step as f32 * STEP_SECONDS, 3.0)));
        assert!((shown[89] - 3.0 * 89.0 * STEP_SECONDS).abs() < 0.005, "{}", shown[89]);
    }

    /// A runner lifts his feet in time.
    #[test]
    fn a_root_that_he_sees_coming_is_shown_without_a_jerk_and_without_sinking_into_it() {
        const ROOT: f32 = 0.27;
        let mut soles = Soles::default();
        let shown = (0..60).map(|step| {
            // The body gets onto it in step 10, and in step 14 its middle is above it.
            let rose = if step == 10 { ROOT } else { 0.0 };
            let soon = if (5..10).contains(&step) { ROOT } else { 0.0 };
            soles.step(rose, 0.0, soon, if step < 14 { 9.0 } else { 0.0 }, &tuning().run.glide);
            soles.above() + if step < 10 { 0.0 } else { ROOT }
        });
        let shown: Vec<f32> = shown.collect();
        assert!(roughest(&shown) < 1.7, "{} m/s in {shown:?}", roughest(&shown));
        assert!(shown[13] > ROOT - 0.03, "hardly ever inside of it: {shown:?}");
        assert!(
            shown.iter().all(|height| (0.0..ROOT + 0.01).contains(height)),
            "{shown:?}"
        );
    }

    #[test]
    fn the_shown_soles_never_get_into_what_is_solid() {
        let glide = &tuning().run.glide;
        let mut soles = Soles::default();
        soles.step(0.3, 0.0, 0.0, 0.12, glide);
        assert!((soles.above() + 0.12).abs() < 1e-6, "{}", soles.above());
        soles.step(0.0, 0.0, 0.0, 0.0, glide);
        assert_eq!(soles.above(), 0.0, "the ground came up below the middle of the body");
        // Down from a stone nothing is in the way.
        soles.step(-0.3, 0.0, 0.0, 0.0, glide);
        assert!((0.2..0.3).contains(&soles.above()), "{}", soles.above());
        (0..60).for_each(|_| soles.fly(glide));
        assert_eq!(soles, Soles::default());
    }
}
