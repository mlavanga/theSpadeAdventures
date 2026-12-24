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
    pub blows: Blows,
    pub water: Water,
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

/// How the strength of a blow is heard. One with the usual damage sounds as its entry says, a stronger one louder and deeper.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blows {
    /// Damage as `ts_contracts::Strike` tells it: before level, difficulty and luck.
    pub usual: f32,
    /// Decibels and octaves for twice as much.
    pub louder: f32,
    pub deeper: f32,
    /// The softest and the loudest, in decibels, and what a critical one gets on top.
    pub range: (f32, f32),
    pub critical: f32,
}

/// How something is played, beside what its entry says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Decibels.
    pub gain: f32,
    /// Speed of the wave: 2 is an octave higher.
    pub speed: f32,
}

impl Touch {
    pub const PLAIN: Self = Self { gain: 0.0, speed: 1.0 };
}

impl Blows {
    pub fn touch(&self, damage: f32, is_critical: bool) -> Touch {
        let doubled = libm::log2f(damage.max(0.1) / self.usual);
        let gain = (self.louder * doubled).clamp(self.range.0, self.range.1);
        Touch {
            gain: gain + if is_critical { self.critical } else { 0.0 },
            speed: libm::exp2f((-self.deeper * doubled).clamp(-0.25, 0.25)),
        }
    }
}

/// How water and mud sound under the feet of the hero. Metres of depth.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    /// From here on a step splashes, and from there on the legs push their way through.
    pub splashes: f32,
    pub wades: f32,
    /// Here it is loudest.
    pub full: f32,
    /// Decibels and octaves between the shallowest and the deepest.
    pub louder: f32,
    pub deeper: f32,
    /// Places where it is mud.
    pub mud: Vec<String>,
}

impl Water {
    pub fn touch(&self, depth: f32) -> Touch {
        let share = ((depth - self.splashes) / (self.full - self.splashes)).clamp(0.0, 1.0);
        Touch {
            gain: self.louder * (share - 1.0),
            speed: libm::exp2f(-self.deeper * share),
        }
    }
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
    /// Metres at which nothing is left of it, and up to which it keeps its full loudness if that is farther than usual.
    pub reach: f32,
    pub near: f32,
    /// Somebody says something with it, for example that he is about to strike: the music steps back.
    pub speaks: bool,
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
    /// The title does not wait for it: it is made behind the title, a little in every frame. Something else is heard until then.
    pub late: bool,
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
            near: 0.0,
            speaks: false,
            echo: 0.15,
            drive: 0.0,
            rate: 44_100,
            repeats: 0.0,
            note: 60.0,
            late: false,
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

/// A wave of which some layers are still missing, so that nobody has to wait for all of them at once.
pub struct Making {
    samples: Vec<f32>,
    rng: Rng,
    /// The layer that comes next.
    layer: usize,
}

impl Recipe {
    /// A whole wave at once. The game makes them in pieces.
    #[cfg(test)]
    pub fn make(&self, name: &str, take: u32, seed: u64) -> Wave {
        let mut making = self.begin(name, take, seed);
        loop {
            if let Some(wave) = self.go_on(&mut making) {
                return wave;
            }
        }
    }

    /// The same seed always makes the same wave.
    pub fn begin(&self, name: &str, take: u32, seed: u64) -> Making {
        let longest = self.layers.iter().map(Layer::end).fold(0.0, f32::max);
        let seconds = if self.is_loop() {
            self.repeats + SEAM
        } else {
            longest * libm::exp2f(1.5 * self.loose) + 0.01
        };
        Making {
            samples: vec![0.0; (seconds * self.rate as f32) as usize],
            rng: Rng::new(seed.wrapping_add(u64::from(take) << 32), name),
            layer: 0,
        }
    }

    /// Adds the next layer. After the last one the wave is finished.
    pub fn go_on(&self, making: &mut Making) -> Option<Wave> {
        let rate = self.rate as f32;
        let Making { samples, rng, layer } = making;
        if let Some(next) = self.layers.get(*layer) {
            next.play(samples, rate, self.loose, rng);
            *layer += 1;
            return None;
        }
        let mut samples = std::mem::take(samples);
        if self.drive > 0.0 {
            let peak = peak(&samples).max(1e-6);
            for value in &mut samples {
                *value = press(*value / peak * (1.0 + self.drive));
            }
        }
        take_out_the_drift(&mut samples, rate);
        if self.is_loop() {
            join_the_ends(&mut samples, (SEAM * rate) as usize);
        } else {
            tidy_the_ends(&mut samples, rate);
        }
        let scale = PEAK / peak(&samples).max(1e-6);
        samples.iter_mut().for_each(|value| *value *= scale);
        samples.shrink_to_fit();
        Some(Wave {
            samples,
            rate: self.rate,
        })
    }

    fn is_loop(&self) -> bool {
        self.repeats > 0.0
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
