//! Leaves out refreshes of the screen, so that every picture stays equally long.
//!
//! A screen changes its picture only at its own moments. A clock that runs beside it lets one picture stay for one refresh and the next
//! one for two, and that is seen as judder even when the mean is right. So the refreshes are counted, by the moment that each one has:
//! a refresh that the browser had to skip, because the last picture took long, counts as well.

/// So many times between two refreshes are looked at to find out how long one lasts.
const MANY: usize = 32;
/// Nobody watches while there is no refresh for so many milliseconds.
const PAUSE: f32 = 250.0;

/// For how many refreshes a picture stays, if it should stay for `goal` and a refresh lasts `refresh` milliseconds. Of two numbers that are
/// equally near, the smaller one, so a screen of 75 Hz shows 37 pictures a second and not 25. A `refresh` of 0 is not known.
pub fn count(goal: f32, refresh: f32) -> u32 {
    if refresh > 0.0 {
        ((goal / refresh + 0.45) as u32).max(1)
    } else {
        1
    }
}

/// How long pictures stay on this screen, as near to `goal` as whole refreshes allow. A `refresh` of 0 is not known.
pub fn stay(goal: f32, refresh: f32) -> f32 {
    if refresh > 0.0 {
        count(goal, refresh) as f32 * refresh
    } else {
        goal
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rhythm {
    goal: f32,
    /// Times between the last refreshes, and how many there have been.
    gaps: [f32; MANY],
    seen: usize,
    refresh: f32,
    /// Moments of the last refresh and of the last picture.
    last: f64,
    drawn: f64,
}

impl Rhythm {
    pub fn new(goal: f32) -> Self {
        Self {
            goal,
            gaps: [0.0; MANY],
            seen: 0,
            refresh: 0.0,
            last: f64::NEG_INFINITY,
            drawn: f64::NEG_INFINITY,
        }
    }

    /// Milliseconds from one refresh to the next, or 0 as long as nobody knows.
    pub fn refresh(&self) -> f32 {
        self.refresh
    }

    /// The screen is about to refresh, at this moment in milliseconds. Is it time for a new picture?
    pub fn is_due(&mut self, now: f64) -> bool {
        let gap = (now - self.last) as f32;
        self.last = now;
        if gap > 1.0 && gap < PAUSE {
            self.gaps[self.seen % MANY] = gap;
            self.seen += 1;
            self.refresh = self.measure();
        }
        // While every picture takes longer than a refresh, the shortest gap is two of them. The first shorter one tells the truth.
        let refresh = if gap > 1.0 { self.refresh.min(gap) } else { self.refresh };
        let waited = (now - self.drawn) as f32 / refresh;
        if waited.round() < count(self.goal, refresh) as f32 {
            return false;
        }
        self.drawn = now;
        true
    }

    /// The mean of the short gaps. The long ones are several refreshes, because a browser skips some while it is busy.
    fn measure(&self) -> f32 {
        let mut gaps = self.gaps;
        let gaps = &mut gaps[..self.seen.min(MANY)];
        gaps.sort_unstable_by(f32::total_cmp);
        let short = gaps[gaps.len() / 4];
        let (mut sum, mut number) = (0.0, 0.0);
        for gap in gaps.iter().filter(|gap| (0.8..1.25).contains(&(**gap / short))) {
            sum += gap;
            number += 1.0;
        }
        sum / number
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHARP: f32 = 33.333;

    /// A screen, the browser before it, and a game that works for so many milliseconds on every picture. Returns for how many refreshes
    /// each picture stayed.
    fn play(rhythm: &mut Rhythm, hertz: f64, refreshes: std::ops::Range<u32>, work: impl Fn(u32) -> f64) -> Vec<u32> {
        let length = 1000.0 / hertz;
        let (mut free, mut shown) = (0.0, vec![]);
        for refresh in refreshes {
            let now = f64::from(refresh) * length;
            // A browser skips the refreshes during which the game still works.
            if now + 1e-6 < free {
                continue;
            }
            if rhythm.is_due(now) {
                shown.push(refresh);
                free = now + work(shown.len() as u32);
            }
        }
        shown.windows(2).map(|pair| pair[1] - pair[0]).collect()
    }

    #[test]
    fn every_picture_stays_for_the_same_number_of_refreshes() {
        for (hertz, stays) in [
            (60.0, 2),
            (59.94, 2),
            (120.0, 4),
            (144.0, 5),
            (75.0, 2),
            (90.0, 3),
            (100.0, 3),
            (165.0, 5),
            (240.0, 8),
            (50.0, 2),
            (30.0, 1),
        ] {
            let mut rhythm = Rhythm::new(SHARP);
            // Skips the first picture: nobody knows yet how long a refresh lasts.
            let shown = play(&mut rhythm, hertz, 0..2000, |_| 5.0);
            assert!(
                shown[1..].iter().all(|refreshes| *refreshes == stays),
                "{hertz} Hz: {shown:?}"
            );
            let length = stay(SHARP, rhythm.refresh());
            assert!(
                (length - stays as f32 * 1000.0 / hertz as f32).abs() < 0.05,
                "{hertz} Hz: {length} ms"
            );
        }
    }

    /// Safari and Firefox tell the moment in whole milliseconds.
    #[test]
    fn a_rough_clock_makes_no_difference() {
        let mut rhythm = Rhythm::new(SHARP);
        let due: Vec<u32> = (0..2000)
            .filter(|refresh| rhythm.is_due((f64::from(*refresh) * 1000.0 / 60.0).floor()))
            .collect();
        assert!(due.windows(2).skip(1).all(|pair| pair[1] - pair[0] == 2), "{due:?}");
        assert!((rhythm.refresh() - 16.667).abs() < 0.1, "{}", rhythm.refresh());
    }

    /// Between one and two refreshes for each picture: this is what the option is for.
    #[test]
    fn a_refresh_that_the_browser_had_to_skip_counts() {
        let mut rhythm = Rhythm::new(SHARP);
        let shown = play(&mut rhythm, 60.0, 0..600, |_| 26.0);
        assert!(shown[1..].iter().all(|refreshes| *refreshes == 2), "{shown:?}");
        // Now quick and slow pictures take turns, a few at a time.
        let shown = play(&mut rhythm, 60.0, 600..1800, |picture| {
            if picture / 7 % 2 == 0 { 26.0 } else { 6.0 }
        });
        assert!(shown.iter().all(|refreshes| *refreshes == 2), "{shown:?}");
    }

    #[test]
    fn a_picture_that_comes_late_does_not_delay_the_next_one() {
        let mut rhythm = Rhythm::new(SHARP);
        let shown = play(
            &mut rhythm,
            60.0,
            0..600,
            |picture| if picture == 100 { 40.0 } else { 8.0 },
        );
        let odd: Vec<_> = shown.iter().skip(1).filter(|refreshes| **refreshes != 2).collect();
        assert_eq!(odd, [&3], "{shown:?}");
    }

    #[test]
    fn a_pause_and_another_screen_are_no_trouble() {
        let mut rhythm = Rhythm::new(SHARP);
        play(&mut rhythm, 60.0, 0..600, |_| 8.0);
        // The page was hidden for a minute.
        let shown = play(&mut rhythm, 60.0, 4200..4800, |_| 8.0);
        assert!(shown.iter().all(|refreshes| *refreshes == 2), "{shown:?}");
        // The window moves to a screen of 144 Hz and back.
        let shown = play(&mut rhythm, 144.0, 12_000..13_000, |_| 5.0);
        assert!(shown[4..].iter().all(|refreshes| *refreshes == 5), "{shown:?}");
        let shown = play(&mut rhythm, 60.0, 6000..6600, |_| 8.0);
        assert!(shown[4..].iter().all(|refreshes| *refreshes == 2), "{shown:?}");
    }

    /// Times between the refreshes that Chrome reported while the graphics card needed about 30 ms for a picture.
    #[test]
    fn a_chip_at_its_limit_still_gets_an_even_rhythm() {
        let gaps = [
            1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 2, 1, 1, 1, 2, 1, 1, 1, 2, 1, 2, 1, 1, 1, 2, 1, 1, 1, 2, 1, 2,
            1, 1, 1, 2, 1, 1, 1, 2, 1, 2, 1, 1, 1, 2, 1,
        ];
        let (mut rhythm, mut refresh, mut shown) = (Rhythm::new(SHARP), 0, vec![]);
        for gap in gaps {
            refresh += gap;
            if rhythm.is_due(f64::from(refresh) * 16.667) {
                shown.push(refresh);
            }
        }
        // A picture stays for three only where the browser gave no chance on the second refresh.
        let stays: Vec<_> = shown.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(
            stays[1..].iter().all(|refreshes| (2..=3).contains(refreshes)),
            "{stays:?}"
        );
        assert!((rhythm.refresh() - 16.667).abs() < 0.01);
    }
}
