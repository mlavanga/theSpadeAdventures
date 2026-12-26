//! `ts_quality` (pure): how much is drawn on weak and strong machines, and the light of the forest. All numbers are in
//! `assets/data/graphics.ron`.
//!
//! A new thing that costs time gets a column in `steps` of that file and a field in [`Step`]; a stronger machine gets a new
//! row. A level for WebGPU is one more entry beside `alto`, with its effects as further columns.

mod director;
mod governor;
mod rhythm;

use std::sync::LazyLock;

use serde::Deserialize;

pub use director::{Director, Picture};
pub use governor::{Dial, Frame, Governor, Range};
pub use rhythm::Rhythm;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graphics {
    /// Width and height of the 3D image in pixels.
    pub smallest: (u32, u32),
    pub largest: (u32, u32),
    pub handheld: Handheld,
    /// Milliseconds per frame.
    pub smooth: f32,
    pub sharp: f32,
    pub change: Change,
    pub steps: Vec<Step>,
    /// Metres from the camera at which the next ring begins. Rings are drawn one after the other, the nearest one first.
    pub rings: Vec<f32>,
    pub basso: Level,
    pub medio: Level,
    pub alto: Level,
    pub start: Level,
    pub sharpness: Sharpness,
    pub grade: Grade,
    pub glow: Glow,
    pub in_the_air: InTheAir,
    pub light: Light,
}

/// Where the app on a phone or a tablet stops.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handheld {
    pub largest: (u32, u32),
    pub reach: f32,
}

/// How the automatic level changes the view, and what it does not judge.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub nearer: f32,
    pub farther: f32,
    pub excused: f32,
    pub jump: f32,
    pub built: f32,
    pub hurry: f32,
}

/// What is drawn besides pixels.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub reach: f32,
    pub shadow_size: u32,
    pub shadow_reach: f32,
    pub air: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub lines: u32,
    pub reach: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sharpness {
    pub full: f32,
    pub stretched: f32,
}

/// Contrast and colour of the finished 3D image.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grade {
    /// How much steeper everything gets around the middle, and flatter towards black and white: 1 leaves it as it is, 2 is the most.
    pub contrast: f32,
    /// A dark picture and a bright one. Between them the contrast changes little by little, beyond them it stays.
    pub dark: Scene,
    pub bright: Scene,
    /// Seconds in which it follows the picture.
    pub change: f32,
    /// By what the colours of the dark and of the bright parts are multiplied.
    pub shade: [f32; 3],
    pub sunny: [f32; 3],
    /// How colourful it is: 0 is grey, 1 leaves it as it is.
    pub color: f32,
}

/// What the contrast leaves as it is in a picture. Below that things get darker, above it brighter. All brightness is that for the eye.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// How bright the whole picture is on average.
    pub mean: f32,
    pub middle: f32,
}

/// The light that bright things spread over their surroundings.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glow {
    /// How bright something has to be for the eye before it glows.
    pub from: f32,
    /// 0 switches it off.
    pub strength: f32,
    /// How far it spreads, as a share of the height of the image.
    pub wide: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InTheAir {
    pub shafts: usize,
    pub pollen: usize,
    pub leaves: usize,
}

/// The light of the forest. The materials and the engine's own lights are made from the same numbers.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    /// Towards the sun, of length 1 once it is loaded.
    pub to_sun: [f32; 3],
    pub sun: [f32; 3],
    pub sky: [f32; 3],
    pub bounce: [f32; 3],
    pub side: f32,
    pub haze: [f32; 3],
    pub cool: [f32; 3],
    pub closed: f32,
    pub glare: [f32; 3],
    pub glare_focus: f32,
    pub clear: f32,
    pub mist: f32,
    pub mist_from: f32,
    pub mist_height: f32,
    pub zenith: [f32; 3],
    pub shafts: Shafts,
    pub heroes: Heroes,
    pub contact: Contact,
}

/// How dark the ground is under somebody.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub strength: f32,
    pub wide: f32,
    pub high: f32,
}

/// How a shaft of light fades. Heights are metres above the ground on which it falls.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shafts {
    pub strength: f32,
    /// Where it begins to fade downwards, and how far above the ground nothing of it is left.
    pub low: (f32, f32),
    pub high: (f32, f32),
    /// Metres that it keeps from trunks.
    pub apart: f32,
}

/// The light on heroes and enemies.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heroes {
    /// Share of the sun where the roof of leaves is closed, and where it is open.
    pub sun: (f32, f32),
    pub around: f32,
    pub edge: [f32; 3],
    pub change: f32,
}

impl Grade {
    /// Whether the contrast depends on how bright the picture is, so that this has to be measured.
    pub fn follows(&self) -> bool {
        self.contrast != 1.0 && self.dark.middle != self.bright.middle
    }

    /// How much of the way to the contrast for a new picture it goes in a frame of so many seconds.
    pub fn step(&self, seconds: f32) -> f32 {
        1.0 - (-seconds / self.change).exp()
    }

    /// How bright this light is for the eye after grading, from 0 to 1, in a picture with this mean brightness. As in `finish.wesl` of
    /// `ts_render`.
    pub fn seen(&self, light: f32, mean: f32) -> f32 {
        let (dark, bright) = (self.dark, self.bright);
        let share = ((mean - dark.mean) / (bright.mean - dark.mean)).clamp(0.0, 1.0);
        let middle = dark.middle + (bright.middle - dark.middle) * share;
        let steeper = |share: f32| share * ((2.0 - self.contrast) + (self.contrast - 1.0) * share);
        let seen = light.clamp(0.0, 1.0).sqrt();
        if seen < middle {
            middle * steeper(seen / middle)
        } else {
            1.0 - (1.0 - middle) * steeper((1.0 - seen) / (1.0 - middle))
        }
    }
}

/// The numbers of `glade` in `light.wesl` of `ts_materials`, in their order there.
pub const GLADE: [f32; 9] = [0.083, 1.7, 0.047, 0.071, 1.3, 0.059, 2.1, -0.95, 0.75];

impl Light {
    /// How open the roof of leaves is above a point, from 0 to 1: the large sunny and shady parts of the forest, as the shaders see them.
    pub fn open_above(&self, [x, y, z]: [f32; 3]) -> f32 {
        let ([to_x, to_y, to_z], [a, b, c, d, e, f, g, closed, open]) = (self.to_sun, GLADE);
        let (x, z) = (x - to_x * y / to_y, z - to_z * y / to_y);
        let waves = (x * a + b * (z * c).sin()).sin() + (z * d + e * (x * f).sin() + g).sin();
        let share = ((waves - closed) / (open - closed)).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    }

    /// Metres after which the haze hides 70 % of a thing. It has to close where the forest ends.
    pub fn clear_at(&self, reach: f32) -> f32 {
        self.clear * reach
    }
}

impl Graphics {
    /// The same for a phone or a tablet: nothing is drawn larger or farther than [`Handheld`] says.
    fn in_the_hand(mut self) -> Self {
        let Handheld { largest, reach } = self.handheld;
        let last = self.step_of(reach);
        self.steps.truncate(last + 1);
        self.largest = largest;
        self
    }

    /// The row of the table with this reach, or the nearest one.
    pub fn step_of(&self, reach: f32) -> usize {
        let distance = |step: &Step| (step.reach - reach).abs();
        let nearest = self
            .steps
            .iter()
            .enumerate()
            .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)));
        nearest.map_or(0, |(index, _)| index)
    }

    /// What is drawn at any reach, also between two rows. Shadows change with the row, because their edges would swim if their picture
    /// changed its size in every frame.
    pub fn at(&self, reach: f32) -> Step {
        let above = self.steps.partition_point(|step| step.reach < reach);
        let last = self.steps.len() - 1;
        let (below, above) = (self.steps[above.saturating_sub(1)], self.steps[above.min(last)]);
        let share = ((reach - below.reach) / (above.reach - below.reach).max(f32::EPSILON)).clamp(0.0, 1.0);
        Step {
            reach: reach.clamp(self.steps[0].reach, self.steps[last].reach),
            air: below.air * (1.0 - share) + above.air * share,
            ..self.steps[self.step_of(reach)]
        }
    }
}

/// Everything in `assets/data/graphics.ron` that this device may use.
pub fn graphics() -> &'static Graphics {
    static GRAPHICS: LazyLock<Graphics> = LazyLock::new(|| {
        let text = include_str!("../../../assets/data/graphics.ron");
        let mut graphics: Graphics =
            ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/graphics.ron: {error}"));
        let sun = &mut graphics.light.to_sun;
        let length = sun.iter().map(|part| part * part).sum::<f32>().sqrt();
        sun.iter_mut().for_each(|part| *part /= length);
        if cfg!(target_os = "android") {
            graphics.in_the_hand()
        } else {
            graphics
        }
    });
    &GRAPHICS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_goes_from_weak_to_strong_in_small_steps() {
        let steps = &graphics().steps;
        for pair in steps.windows(2) {
            let growth = pair[1].reach / pair[0].reach;
            assert!(
                (1.05..1.2).contains(&growth),
                "from {} to {}",
                pair[0].reach,
                pair[1].reach
            );
            assert!(pair[1].shadow_size >= pair[0].shadow_size && pair[1].shadow_reach > pair[0].shadow_reach);
            assert!(pair[1].air >= pair[0].air);
        }
        assert_eq!(
            (steps[0].reach, steps[steps.len() - 1].reach),
            (0.5, 3.0),
            "limits of ts_contracts::Detail"
        );
        assert!(steps.iter().all(|step| step.shadow_size.is_power_of_two()));
    }

    #[test]
    fn between_two_rows_everything_that_is_seen_changes_little_by_little() {
        let graphics = graphics();
        for step in &graphics.steps {
            assert_eq!(graphics.at(step.reach), *step, "a row is drawn as it is written");
        }
        assert_eq!(graphics.at(0.1), graphics.steps[0]);
        assert_eq!(graphics.at(9.0), graphics.steps[graphics.steps.len() - 1]);
        let mut last = graphics.at(0.5);
        for i in 0..=2500 {
            let now = graphics.at(0.5 + i as f32 / 1000.0);
            assert!((now.air - last.air).abs() < 0.003, "{last:?} -> {now:?}");
            assert!(now.shadow_reach >= last.shadow_reach && now.shadow_size >= last.shadow_size);
            last = now;
        }
    }

    #[test]
    fn a_phone_draws_no_more_than_alto() {
        let whole = || ron::from_str::<Graphics>(include_str!("../../../assets/data/graphics.ron")).unwrap();
        let phone = whole().in_the_hand();
        let last = phone.steps[phone.steps.len() - 1];
        assert_eq!(phone.steps, whole().steps[..phone.steps.len()]);
        assert_eq!((last.reach, last.shadow_size), (whole().alto.reach, 2048));
        assert_eq!(phone.at(9.0), last, "nothing leads beyond it");
        for (window, size) in [
            ((2340, 1080), (2340.0, 1080.0)),
            ((3120, 1440), (2340.0, 1080.0)),
            ((3200, 2136), (1618.0, 1080.0)),
        ] {
            let most = Range::of(window, &phone).most;
            let drawn = (window.0 as f32 * most, window.1 as f32 * most);
            assert!(
                (drawn.0 - size.0).abs() < 1.0 && (drawn.1 - size.1).abs() < 1.0,
                "{window:?}: {drawn:?}"
            );
        }
    }

    #[test]
    fn every_ring_begins_farther_away_than_the_one_before() {
        let rings = &graphics().rings;
        assert!(rings[0] > 0.0 && rings.is_sorted_by(|a, b| a < b), "{rings:?}");
    }

    #[test]
    fn every_level_is_a_row_of_the_table_and_draws_more_than_the_one_before() {
        let Graphics {
            basso,
            medio,
            alto,
            start,
            ..
        } = graphics();
        for level in [basso, medio, alto, start] {
            assert_eq!(graphics().steps[graphics().step_of(level.reach)].reach, level.reach);
            assert!((graphics().smallest.1..=graphics().largest.1).contains(&level.lines));
        }
        assert!(basso.lines < medio.lines && medio.lines < alto.lines);
        assert!(basso.reach < medio.reach && medio.reach < alto.reach);
    }

    /// How bright a colour is for the eye.
    fn bright([red, green, blue]: [f32; 3]) -> f32 {
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    #[test]
    fn the_shade_shows_its_things_and_the_sun_does_not_glare() {
        let light = &graphics().light;
        // Level ground below an open sky
        let shade = bright(light.sky);
        let sunny = shade + bright(light.sun) * light.to_sun[1];
        assert!((2.4..3.8).contains(&(sunny / shade)), "{}", sunny / shade);
        assert!(bright(light.bounce) < 0.6 * shade, "the light comes from above");
    }

    /// The mean brightness of the start, and of the darkest place, the Tana dei Ragni, before grading.
    const MEANS: [f32; 2] = [0.33, 0.16];

    #[test]
    fn grading_makes_the_dark_real_and_loses_nothing() {
        let grade = graphics().grade;
        for mean in MEANS {
            assert_eq!((grade.seen(0.0, mean), grade.seen(1.0, mean)), (0.0, 1.0));
            // Two neighbouring values of the image stay apart, so that nothing drowns in black or white, but not so far that a soft change
            // of colour becomes stripes.
            let light = |value: u8| (f32::from(value) / 255.0).powf(2.2);
            for value in 0..255 {
                let (here, next) = (grade.seen(light(value), mean), grade.seen(light(value + 1), mean));
                assert!(
                    (0.1..2.1).contains(&((next - here) * 255.0)),
                    "{value}: {here} -> {next}"
                );
            }
        }
        // The shade below a trunk, and a gap between the leaves
        let [usual, _] = MEANS;
        assert!(grade.seen(0.012, usual) < 0.05, "{}", grade.seen(0.012, usual));
        assert!(grade.seen(0.70, usual) > 0.88, "{}", grade.seen(0.70, usual));
        // Tints change the colour, not the brightness.
        for tint in [grade.shade, grade.sunny] {
            assert!((0.95..1.05).contains(&bright(tint)), "{tint:?}");
        }
        let warmth = |[red, _, blue]: [f32; 3]| red / blue;
        assert!(warmth(grade.sunny) > 1.05 && warmth(grade.shade) < 1.0);
    }

    /// As an eye gets used to the dark, and as a photographer sets his camera: otherwise a place that is dark on purpose would be black.
    #[test]
    fn a_dark_place_stays_visible() {
        let (grade, [usual, tana]) = (graphics().grade, MEANS);
        // The ground of the Tana dei Ragni
        let (there, elsewhere) = (grade.seen(0.014, tana), grade.seen(0.014, usual));
        assert!(
            there > 1.7 * elsewhere && there > 0.08,
            "{there}, elsewhere {elsewhere}"
        );
        // The more light there is in the picture, the darker is its shade.
        let shade: Vec<f32> = (0..=10).map(|tenth| grade.seen(0.014, tenth as f32 / 10.0)).collect();
        assert!(shade.is_sorted_by(|before, after| before >= after), "{shade:?}");
    }

    #[test]
    fn the_contrast_follows_the_picture_as_fast_on_every_machine() {
        let grade = graphics().grade;
        let left = |frames: i32| (1.0 - grade.step(0.5 / frames as f32)).powi(frames);
        assert!((left(15) - left(60)).abs() < 1.0e-4, "{} and {}", left(15), left(60));
        // Nothing flickers when a trunk passes the camera, and after a turn nobody waits for it.
        assert!(grade.step(0.05) < 0.2 && grade.step(1.0) > 0.85, "{grade:?}");
    }

    #[test]
    fn a_grade_that_does_nothing_changes_nothing() {
        let grade = Grade {
            contrast: 1.0,
            ..graphics().grade
        };
        assert!(!grade.follows());
        for light in [0.0, 0.01, 0.2, 0.5, 0.9, 1.0_f32] {
            assert!((grade.seen(light, 0.3) - light.sqrt()).abs() < 1.0e-6, "{light}");
        }
    }

    #[test]
    fn only_what_is_bright_glows() {
        let glow = graphics().glow;
        assert!(
            glow.from > graphics().grade.bright.middle && glow.from < 1.0,
            "{glow:?}"
        );
        assert!((0.0..=0.5).contains(&glow.strength), "{glow:?}");
        assert!((0.01..=0.1).contains(&glow.wide), "{glow:?}");
    }

    #[test]
    fn heroes_and_enemies_get_more_light_in_the_shade_than_the_ground() {
        let light = &graphics().light;
        assert!(light.heroes.around > 1.2, "{}", light.heroes.around);
        assert!(bright(light.heroes.edge) > 0.4 * bright(light.sky));
        let (closed, open) = light.heroes.sun;
        assert!(0.0 < closed && closed < open && open <= 1.0);
    }

    #[test]
    fn the_forest_has_open_and_closed_parts() {
        let light = &graphics().light;
        let open: Vec<f32> = (0..4000)
            .map(|i| light.open_above([(i % 63) as f32 * 3.1 - 97.0, 1.0, (i / 63) as f32 * 3.1 - 97.0]))
            .collect();
        let share = |is_so: fn(&&f32) -> bool| open.iter().filter(is_so).count() as f32 / open.len() as f32;
        assert!(share(|open| **open < 0.2) > 0.15 && share(|open| **open > 0.8) > 0.25);
        // Higher up the same light is found where the sun comes from.
        let up = light.to_sun.map(|part| part * 20.0);
        assert!((light.open_above(up) - light.open_above([0.0; 3])).abs() < 1e-3);
    }

    #[test]
    fn the_haze_is_warm_towards_the_sun_and_cool_on_the_other_side() {
        let light = &graphics().light;
        let warmth = |[red, _, blue]: [f32; 3]| red / blue;
        assert!(warmth(light.glare) > 2.0 * warmth(light.haze));
        assert!(warmth(light.haze) > 1.2 * warmth(light.cool));
        assert!(light.closed < 0.9, "haze under a closed roof of leaves is darker");
    }

    /// Otherwise trunks in the distance are grey on every side, and nothing is dark.
    #[test]
    fn the_haze_is_bright_only_towards_the_sun() {
        let light = &graphics().light;
        // As `air_light` in `light.wesl` has it for somebody who looks along the ground
        let level = (1.0 - light.to_sun[1] * light.to_sun[1]).sqrt();
        let toward = (level * 0.5 + 0.5).powf(light.glare_focus);
        let sunny = bright(light.haze) + bright(light.glare) * toward;
        let away = bright(light.cool);
        assert!(sunny > 4.0 * away, "{sunny} towards the sun, {away} on the other side");
        // What is far away gets its colour, so it has to be darker than the shade before it.
        assert!(away < 0.14 * bright(light.sky), "{away}");
    }

    #[test]
    fn shafts_of_light_fade_at_both_ends() {
        let shafts = graphics().light.shafts;
        assert!(shafts.low.1 > 0.0 && shafts.low.1 < shafts.low.0, "{shafts:?}");
        assert!(
            shafts.low.0 < shafts.high.0 && shafts.high.0 < shafts.high.1,
            "{shafts:?}"
        );
    }

    #[test]
    fn the_sun_stands_above_the_forest() {
        let [x, y, z] = graphics().light.to_sun;
        assert!((x * x + y * y + z * z - 1.0).abs() < 1e-5);
        assert!((0.5..0.95).contains(&y), "{y}");
    }
}
