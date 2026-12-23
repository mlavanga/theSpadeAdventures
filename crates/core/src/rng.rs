//! Seeded random numbers: the same on every machine, natively and in the browser.

use glam::{Vec3, vec3};

/// SplitMix64. Every system draws from its own stream, so that one more draw here never changes what happens there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    /// `stream` names the user, for example `"encounters"`.
    pub fn new(seed: u64, stream: &str) -> Self {
        let name = stream.bytes().fold(0xCBF2_9CE4_8422_2325, |hash: u64, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
        });
        let mut rng = Self(seed ^ name);
        rng.bits();
        rng
    }

    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Evenly spread over 0..1.
    pub fn unit(&mut self) -> f32 {
        (self.bits() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// One of `count` numbers, from 0. The remainder is taken from all 64 bits, because `usize` is shorter in the browser.
    pub fn below(&mut self, count: usize) -> usize {
        (self.bits() % count.max(1) as u64) as usize
    }

    pub fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }

    /// A horizontal direction, drawn without trigonometry.
    pub fn heading(&mut self) -> Vec3 {
        loop {
            let direction = vec3(self.range(-1.0, 1.0), 0.0, self.range(-1.0, 1.0));
            let length = direction.length();
            if length > 0.1 && length <= 1.0 {
                return direction / length;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_repeat_and_differ() {
        let draw = |seed, stream| {
            let mut rng = Rng::new(seed, stream);
            [rng.bits(), rng.bits()]
        };
        assert_eq!(draw(7, "encounters"), draw(7, "encounters"));
        assert_ne!(draw(7, "encounters"), draw(7, "trees"));
        assert_ne!(draw(7, "encounters"), draw(8, "encounters"));
    }

    #[test]
    fn numbers_stay_in_range_and_fill_it() {
        let mut rng = Rng::new(1, "test");
        let draws: Vec<f32> = (0..4000).map(|_| rng.range(2.0, 6.0)).collect();
        assert!(draws.iter().all(|x| (2.0..6.0).contains(x)));
        assert!((draws.iter().sum::<f32>() / 4000.0 - 4.0).abs() < 0.1);
        let mut seen = [false; 5];
        (0..200).for_each(|_| seen[rng.below(5)] = true);
        assert_eq!(seen, [true; 5]);
    }
}
