//! A small seeded generator. Integers and square roots only, so that every target draws the same numbers.

use glam::{Vec3, vec3};

/// SplitMix64.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        bits ^ (bits >> 31)
    }

    /// Evenly spread over 0..1.
    pub fn unit(&mut self) -> f32 {
        (self.bits() >> 40) as f32 / (1_u32 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// One of `count` numbers. The remainder is taken from all 64 bits, because `usize` is shorter in the browser.
    pub fn below(&mut self, count: usize) -> usize {
        (self.bits() % count as u64) as usize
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
