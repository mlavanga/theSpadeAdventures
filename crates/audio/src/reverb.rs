//! The echo of the forest: soft and dense, without walls. Eight delays that feed each other, dull like leaves.

/// Lengths of the delays in seconds. They have no common beat.
const LINES: [f32; 8] = [0.0283, 0.0343, 0.0405, 0.0466, 0.0544, 0.0622, 0.0701, 0.0792];
/// Short delays that turn one click into a cloud before it goes round.
const CLOUDS: [f32; 3] = [0.0032, 0.0074, 0.0119];
const AHEAD: f32 = 0.012;

struct Ring {
    samples: Vec<f32>,
    at: usize,
}

impl Ring {
    fn new(seconds: f32, rate: f32) -> Self {
        Self {
            samples: vec![0.0; ((seconds * rate) as usize).max(1)],
            at: 0,
        }
    }

    /// The oldest value, whose place [`Self::put`] takes.
    #[inline]
    fn oldest(&self) -> f32 {
        self.samples[self.at]
    }

    #[inline]
    fn put(&mut self, value: f32) {
        self.samples[self.at] = value;
        self.at += 1;
        if self.at == self.samples.len() {
            self.at = 0;
        }
    }
}

pub struct Reverb {
    ahead: Ring,
    clouds: [Ring; 3],
    lines: [Ring; 8],
    keep: [f32; 8],
    dull: [f32; 8],
    softness: f32,
}

impl Reverb {
    /// `seconds` until a sound has faded to a thousandth. High tones fade sooner.
    pub fn new(seconds: f32, rate: f32) -> Self {
        Self {
            ahead: Ring::new(AHEAD, rate),
            clouds: CLOUDS.map(|line| Ring::new(line, rate)),
            lines: LINES.map(|line| Ring::new(line, rate)),
            keep: LINES.map(|line| libm::powf(0.001, line / seconds)),
            dull: [0.0; 8],
            softness: libm::expf(-2.0 * std::f32::consts::PI * 5200.0 / rate),
        }
    }

    /// Left and right for one sample.
    #[inline]
    pub fn run(&mut self, input: f32) -> [f32; 2] {
        let mut x = self.ahead.oldest();
        self.ahead.put(input);
        for cloud in &mut self.clouds {
            let old = cloud.oldest();
            let new = x - 0.6 * old;
            cloud.put(new);
            x = old + 0.6 * new;
        }
        let mut heard = [0.0; 8];
        for (index, line) in self.lines.iter().enumerate() {
            self.dull[index] += (1.0 - self.softness) * (line.oldest() - self.dull[index]);
            heard[index] = self.dull[index] * self.keep[index];
        }
        // Every delay feeds all the others, and nothing is won or lost.
        let shared = 0.25 * heard.iter().sum::<f32>();
        for (index, line) in self.lines.iter_mut().enumerate() {
            let sign = if index & 2 == 0 { 1.0 } else { -1.0 };
            line.put(sign * x + heard[index] - shared);
        }
        let [a, b, c, d, e, f, g, h] = heard;
        [0.5 * (a - c + e - g), 0.5 * (b - d + f - h)]
    }

    /// What a single click leaves behind, for whoever can repeat it from a recording. As long as it is heard: what comes after three
    /// quarters of the time is 45 decibels softer than the beginning.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "the browser has its own machinery for echoes")
    )]
    pub fn recording(seconds: f32, rate: f32) -> [Vec<f32>; 2] {
        let mut reverb = Self::new(seconds, rate);
        let count = (0.75 * seconds * rate) as usize;
        let mut sides = [Vec::with_capacity(count), Vec::with_capacity(count)];
        for index in 0..count {
            let sound = reverb.run(if index == 0 { 1.0 } else { 0.0 });
            sides[0].push(sound[0]);
            sides[1].push(sound[1]);
        }
        sides
    }
}
