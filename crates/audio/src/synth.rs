//! Building blocks of every sound: noise, sine, filter and envelope. Plain arithmetic, quick enough to make everything while loading.

use std::f32::consts::PI;

use serde::Deserialize;
use ts_core::Rng;

/// So many samples share one value of everything that changes slowly.
pub const BLOCK: usize = 32;

/// Place within a wave. It begins again by itself, because the number runs over after a full turn.
#[derive(Clone, Copy, Default)]
pub struct Phase(u32);

const TURN: f32 = 4_294_967_296.0;

impl Phase {
    pub fn at(turns: f32) -> Self {
        Self((turns.fract() * TURN) as i64 as u32)
    }

    /// Goes on by a share of a turn, up to half of one.
    #[inline]
    pub fn go(&mut self, turns: f32) {
        self.0 = self.0.wrapping_add((turns * TURN) as i32 as u32);
    }

    /// True to a thousandth and many times faster than the library.
    #[inline]
    pub fn sine(self) -> f32 {
        let x = self.0 as i32 as f32 * (1.0 / TURN);
        let arch = x * (8.0 - 16.0 * x.abs());
        arch * (0.775 + 0.225 * arch.abs())
    }

    /// Adds a whole block of the wave. Several samples are calculated at the same time.
    #[inline]
    pub fn add(&mut self, turns: f32, gain: f32, out: &mut [f32; BLOCK]) {
        let step = (turns * TURN) as i32 as u32;
        let mut phases = [0u32; BLOCK];
        for phase in &mut phases {
            self.0 = self.0.wrapping_add(step);
            *phase = self.0;
        }
        for (value, phase) in out.iter_mut().zip(phases) {
            *value += gain * Self(phase).sine();
        }
    }
}

/// One turn of a wave with all its overtones, calculated once and then read at any speed.
pub struct Turn(Vec<f32>);

impl Turn {
    const BITS: u32 = 11;

    /// Loudness of the note itself and of its overtones, and where in its own wave each of them begins, as a share of a turn.
    pub fn new(overtones: impl Iterator<Item = (f32, f32)>) -> Self {
        let mut samples = vec![0.0; (1 << Self::BITS) + 1];
        for (index, (gain, begin)) in overtones.enumerate() {
            let mut phase = Phase::at(begin);
            for value in &mut samples {
                *value += gain * phase.sine();
                phase.go((index + 1) as f32 / (1 << Self::BITS) as f32);
            }
        }
        Self(samples)
    }

    #[inline]
    pub fn read(&self, phase: Phase) -> f32 {
        let index = (phase.0 >> (32 - Self::BITS)) as usize;
        let share = (phase.0 << Self::BITS) as f32 * (1.0 / TURN);
        self.0[index] + share * (self.0[index + 1] - self.0[index])
    }
}

pub fn decibel(value: f32) -> f32 {
    libm::powf(10.0, value / 20.0)
}

/// White noise from −1 to 1.
#[derive(Clone)]
pub struct Noise(u32);

impl Noise {
    pub fn new(rng: &mut Rng) -> Self {
        Self(rng.bits() as u32 | 1)
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32 as f32 * (1.0 / 2_147_483_648.0)
    }
}

/// Takes the edge off white noise: three decibels less per octave, like wind, water and leaves.
#[derive(Clone, Default)]
pub struct Pink([f32; 3]);

impl Pink {
    #[inline]
    pub fn run(&mut self, white: f32) -> f32 {
        let [a, b, c] = &mut self.0;
        *a = 0.997_65 * *a + white * 0.099_046;
        *b = 0.963 * *b + white * 0.296_516_4;
        *c = 0.57 * *c + white * 1.052_691_3;
        0.4 * (*a + *b + *c + white * 0.1848)
    }
}

/// Curve of slow and smooth chance, from 0 to 1: gusts, flutter, a hand that never strikes twice in the same way.
pub struct Drift {
    noise: Noise,
    from: f32,
    to: f32,
    share: f32,
}

impl Drift {
    pub fn new(rng: &mut Rng) -> Self {
        let mut noise = Noise::new(rng);
        let [from, to] = [noise.next(), noise.next()].map(|x| 0.5 + 0.5 * x);
        Self {
            noise,
            from,
            to,
            share: rng.unit(),
        }
    }

    /// `step` is the share of the way to the next value.
    pub fn next(&mut self, step: f32) -> f32 {
        self.share += step;
        if self.share >= 1.0 {
            self.share = self.share.fract();
            self.from = self.to;
            self.to = 0.5 + 0.5 * self.noise.next();
        }
        self.from + (self.to - self.from) * smooth(self.share)
    }
}

/// Presses loud parts together like a voice or a drum that is driven too hard. Never leaves −1 to 1.
#[inline]
pub fn press(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Value of a way through some points, evenly spread in time. Pitches move by their ratio, as they are heard.
pub fn along(points: &[f32], share: f32) -> f32 {
    match points {
        [] => 0.0,
        [only] => *only,
        _ => {
            let place = share.clamp(0.0, 1.0) * (points.len() - 1) as f32;
            let index = (place as usize).min(points.len() - 2);
            let (from, to) = (points[index], points[index + 1]);
            from * libm::powf(to / from, place - index as f32)
        }
    }
}

/// Loudness over time in seconds: rises, stays, and fades to a thousandth.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Shape(pub f32, pub f32, pub f32);

impl Shape {
    pub fn seconds(&self) -> f32 {
        self.0 + self.1 + self.2
    }

    pub fn level(&self, seconds: f32) -> f32 {
        let Self(rise, stay, fade) = *self;
        if seconds < rise {
            smooth(seconds / rise)
        } else if seconds < rise + stay {
            1.0
        } else {
            libm::expf(-6.9 * (seconds - rise - stay) / fade.max(1e-4))
        }
    }
}

/// Splits a signal at one frequency. Stays calm while the frequency moves (trapezoidal state variable filter).
#[derive(Clone, Default)]
pub struct Filter {
    tuned: (f32, f32),
    a: [f32; 3],
    k: f32,
    one: f32,
    two: f32,
}

pub struct Split {
    pub low: f32,
    /// As loud as the input at the frequency itself.
    pub band: f32,
    pub high: f32,
}

impl Filter {
    /// `q` is the frequency divided by the width of the band.
    pub fn tune(&mut self, hz: f32, q: f32, rate: f32) {
        if self.tuned == (hz, q) {
            return;
        }
        self.tuned = (hz, q);
        let g = libm::tanf(PI * (hz / rate).clamp(1e-4, 0.45));
        let k = 1.0 / q.max(0.1);
        let a = 1.0 / (1.0 + g * (g + k));
        self.a = [a, g * a, g * g * a];
        self.k = k;
    }

    #[inline]
    pub fn run(&mut self, x: f32) -> Split {
        let [a, b, c] = self.a;
        let rest = x - self.two;
        let band = a * self.one + b * rest;
        let low = self.two + b * self.one + c * rest;
        self.one = 2.0 * band - self.one;
        self.two = 2.0 * low - self.two;
        Split {
            low,
            band: self.k * band,
            high: x - self.k * band - low,
        }
    }
}

/// Loudness that moves in a straight line from block to block, so that no step can be heard.
#[derive(Clone, Copy, Default)]
pub struct Ramp {
    now: f32,
    step: f32,
}

impl Ramp {
    /// Reaches this level at the end of the block that begins now.
    #[inline]
    pub fn aim(&mut self, level: f32) {
        self.step = (level - self.now) / BLOCK as f32;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        self.now += self.step;
        self.now
    }
}
