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
    /// Milliseconds per frame.
    pub smooth: f32,
    pub sharp: f32,
    pub change: Change,
    pub steps: Vec<Step>,
    pub basso: Level,
    pub medio: Level,
    pub alto: Level,
    pub start: Level,
    pub sharpness: Sharpness,
    pub in_the_air: InTheAir,
    pub light: Light,
    pub coats: Coats,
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
    pub haze: [f32; 3],
    pub glare: [f32; 3],
    pub glare_focus: f32,
    pub clear: f32,
    pub mist: f32,
    pub mist_height: f32,
    pub zenith: [f32; 3],
    pub under_leaves: f32,
    pub around: f32,
}

/// How the surfaces of the forest behave in the light.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coats {
    pub ground: Coat,
    pub bark: Coat,
    pub leaves: Coat,
    pub grab_vine: Coat,
    pub planks: Coat,
    pub stone: Coat,
    pub mud: Coat,
    pub metal: Coat,
}

/// The fields are explained in `graphics.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Coat {
    pub repeat: f32,
    pub moss: f32,
    pub gloss: f32,
    pub relief: f32,
    pub sway: f32,
    pub again: f32,
    pub variety: f32,
    pub glow: [f32; 3],
}

impl Default for Coat {
    fn default() -> Self {
        Self {
            repeat: 1.0,
            moss: 0.0,
            gloss: 0.0,
            relief: 0.0,
            sway: 0.0,
            again: 0.0,
            variety: 0.0,
            glow: [0.0; 3],
        }
    }
}

impl Light {
    /// Metres after which the haze hides 70 % of a thing. It has to close where the forest ends.
    pub fn clear_at(&self, reach: f32) -> f32 {
        self.clear * reach
    }
}

impl Graphics {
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

/// Everything in `assets/data/graphics.ron`.
pub fn graphics() -> &'static Graphics {
    static GRAPHICS: LazyLock<Graphics> = LazyLock::new(|| {
        let text = include_str!("../../../assets/data/graphics.ron");
        let mut graphics: Graphics =
            ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/graphics.ron: {error}"));
        let sun = &mut graphics.light.to_sun;
        let length = sun.iter().map(|part| part * part).sum::<f32>().sqrt();
        sun.iter_mut().for_each(|part| *part /= length);
        graphics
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

    #[test]
    fn the_sun_stands_above_the_forest() {
        let [x, y, z] = graphics().light.to_sun;
        assert!((x * x + y * y + z * z - 1.0).abs() < 1e-5);
        assert!((0.5..0.95).contains(&y), "{y}");
    }
}
