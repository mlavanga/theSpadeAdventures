//! What `assets/data/audio.ron` contains, and how a wave is made from it.

use std::collections::BTreeMap;

use serde::Deserialize;
use ts_core::Rng;

use crate::forest::Forest;
use crate::layers::Layer;
use crate::music::Score;
use crate::synth::{press, smooth};
use crate::voices::Mix;

const DATA: &str = include_str!("../../../assets/data/audio.ron");

/// Highest point of every wave. How loud it is played is another matter.
pub const PEAK: f32 = 0.9;
/// Seconds in which the end of a loop turns into its beginning.
const SEAM: f32 = 1.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub seed: u64,
    pub mix: Mix,
    pub fight: Fight,
    pub forest: Forest,
    pub music: BTreeMap<String, Score>,
    pub sounds: BTreeMap<String, Recipe>,
}

impl Library {
    pub fn read() -> Result<Self, ron::error::SpannedError> {
        ron::from_str(DATA)
    }
}

/// When the music of a fight begins and ends: metres from the hero to the nearest enemy, and seconds without one.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fight {
    pub begins: f32,
    pub ends: f32,
    pub lingers: f32,
}

/// One entry of the data.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recipe {
    /// Different waves of the same sound. One of them is played by chance, never the same one twice in a row.
    pub takes: u32,
    /// How much they differ in pitch, length and loudness, as a share.
    pub loose: f32,
    /// How much the pitch still differs each time it is played.
    pub pitch: f32,
    /// Loudness in decibels, beside the others.
    pub gain: f32,
    /// Metres at which nothing is left of it.
    pub reach: f32,
    /// Share that the forest throws back.
    pub echo: f32,
    /// Above 0 it is driven into its limits: thicker and rougher.
    pub drive: f32,
    /// Samples a second. Dark sounds need no more than half of the usual number.
    pub rate: u32,
    /// Seconds after which it begins again without a seam. 0 for sounds that end.
    pub repeats: f32,
    /// For instruments: the note that the wave sounds, as a MIDI number.
    pub note: f32,
    pub layers: Vec<Layer>,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            takes: 1,
            loose: 0.0,
            pitch: 0.0,
            gain: -12.0,
            reach: 60.0,
            echo: 0.15,
            drive: 0.0,
            rate: 44_100,
            repeats: 0.0,
            note: 60.0,
            layers: Vec::new(),
        }
    }
}

/// A finished sound with one channel. Where it is heard from is decided when it is played.
#[derive(Clone, Debug, Default)]
pub struct Wave {
    pub samples: Vec<f32>,
    pub rate: u32,
}

impl Wave {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate as f32
    }
}

impl Recipe {
    /// The same seed always makes the same wave.
    pub fn make(&self, name: &str, take: u32, seed: u64) -> Wave {
        let mut rng = Rng::new(seed.wrapping_add(u64::from(take) << 32), name);
        let rate = self.rate as f32;
        let longest = self.layers.iter().map(Layer::end).fold(0.0, f32::max);
        let is_loop = self.repeats > 0.0;
        let seconds = if is_loop {
            self.repeats + SEAM
        } else {
            longest * libm::exp2f(1.5 * self.loose) + 0.01
        };
        let mut samples = vec![0.0; (seconds * rate) as usize];
        for layer in &self.layers {
            layer.play(&mut samples, rate, self.loose, &mut rng);
        }
        if self.drive > 0.0 {
            let peak = peak(&samples).max(1e-6);
            for value in &mut samples {
                *value = press(*value / peak * (1.0 + self.drive));
            }
        }
        take_out_the_drift(&mut samples, rate);
        if is_loop {
            join_the_ends(&mut samples, (SEAM * rate) as usize);
        } else {
            tidy_the_ends(&mut samples, rate);
        }
        let scale = PEAK / peak(&samples).max(1e-6);
        samples.iter_mut().for_each(|value| *value *= scale);
        samples.shrink_to_fit();
        Wave {
            samples,
            rate: self.rate,
        }
    }
}

pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, value| peak.max(value.abs()))
}

/// Removes everything below 20 Hz, which nobody hears and which only takes away room.
fn take_out_the_drift(samples: &mut [f32], rate: f32) {
    let keep = 1.0 - 2.0 * std::f32::consts::PI * 20.0 / rate;
    let (mut before, mut now) = (0.0, 0.0);
    for value in samples {
        now = keep * (now + *value - before);
        before = *value;
        *value = now;
    }
}

/// Cuts off the silence at the end and brings both ends to rest, so that nothing clicks.
fn tidy_the_ends(samples: &mut Vec<f32>, rate: f32) {
    let quiet = 0.001 * peak(samples);
    let last = samples.iter().rposition(|value| value.abs() > quiet).unwrap_or(0);
    samples.truncate(last + 1);
    let count = samples.len();
    let (rise, fall) = ((0.0007 * rate) as usize, ((0.012 * rate) as usize).min(count / 3));
    for (index, value) in samples.iter_mut().take(rise).enumerate() {
        *value *= smooth(index as f32 / rise as f32);
    }
    for (index, value) in samples.iter_mut().rev().take(fall).enumerate() {
        *value *= smooth(index as f32 / fall as f32);
    }
}

/// Lets the part behind the end fade out over the beginning.
fn join_the_ends(samples: &mut Vec<f32>, seam: usize) {
    let end = samples.len().saturating_sub(seam);
    let seam = seam.min(end);
    for index in 0..seam {
        let share = (index as f32 + 0.5) / seam as f32;
        // The two parts have nothing to do with each other, so their powers add up.
        samples[index] = samples[index] * share.sqrt() + samples[end + index] * (1.0 - share).sqrt();
    }
    samples.truncate(end);
}
