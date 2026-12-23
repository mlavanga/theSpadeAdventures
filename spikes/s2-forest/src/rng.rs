//! Seeded random numbers that are identical on every target (SplitMix64).

pub struct Rng(u64);

impl Rng {
    /// An independent stream for one named part of the scene: `(seed, what, cell x, cell z)`.
    pub fn stream(seed: u64, part: &str, x: i32, z: i32) -> Self {
        let mut hash = seed ^ 0xcbf2_9ce4_8422_2325;
        for byte in part.bytes().chain(x.to_le_bytes()).chain(z.to_le_bytes()) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Self(hash)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0 up to but not including 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    pub fn chance(&mut self, probability: f32) -> bool {
        self.unit() < probability
    }

    /// Fisher-Yates.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, (self.next() % (last as u64 + 1)) as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_repeat_and_differ_by_part_cell_and_seed() {
        let first = |seed, part, x, z| Rng::stream(seed, part, x, z).next();
        assert_eq!(first(1, "wood", 2, 3), first(1, "wood", 2, 3));
        let all = [
            first(1, "wood", 2, 3),
            first(2, "wood", 2, 3),
            first(1, "vine", 2, 3),
            first(1, "wood", 3, 2),
        ];
        assert!((1..all.len()).all(|i| !all[..i].contains(&all[i])));
    }

    #[test]
    fn numbers_stay_in_range_and_fill_it() {
        let mut rng = Rng::stream(5, "range", 0, 0);
        let values: Vec<f32> = (0..10_000).map(|_| rng.range(-2.0, 6.0)).collect();
        assert!(values.iter().all(|value| (-2.0..6.0).contains(value)));
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        assert!((mean - 2.0).abs() < 0.1, "mean {mean}");
    }

    #[test]
    fn shuffling_keeps_every_item() {
        let mut items: Vec<u32> = (0..50).collect();
        Rng::stream(9, "order", 0, 0).shuffle(&mut items);
        assert_ne!(items, (0..50).collect::<Vec<_>>());
        items.sort_unstable();
        assert_eq!(items, (0..50).collect::<Vec<_>>());
    }
}
