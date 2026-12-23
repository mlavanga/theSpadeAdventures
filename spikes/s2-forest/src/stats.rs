//! Frame-time statistics with the same definitions as `e2e/tools/run-page.mjs` and `web/recorder.js`.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    pub count: usize,
    pub avg: f32,
    pub p50: f32,
    pub p95: f32,
    pub p99: f32,
    pub max: f32,
}

/// Samples of one recording. The memory is reserved up front, so recording never allocates.
#[derive(Clone, Debug, Default)]
pub struct Samples(Vec<f32>);

impl Samples {
    pub fn with_capacity(capacity: usize) -> Self {
        Self(Vec::with_capacity(capacity))
    }

    /// Adds a sample; once the reserved memory is full further samples are dropped and the count shows it.
    pub fn push(&mut self, value: f32) {
        if self.0.len() < self.0.capacity() {
            self.0.push(value);
        }
    }

    pub fn summary(&self) -> Summary {
        if self.0.is_empty() {
            return Summary::default();
        }
        let mut sorted = self.0.clone();
        sorted.sort_by(f32::total_cmp);
        let at = |share: f64| sorted[((sorted.len() as f64 * share) as usize).min(sorted.len() - 1)];
        let sum: f64 = sorted.iter().map(|&value| f64::from(value)).sum();
        Summary {
            count: sorted.len(),
            avg: (sum / sorted.len() as f64) as f32,
            p50: at(0.5),
            p95: at(0.95),
            p99: at(0.99),
            max: at(1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_of_a_known_series() {
        let mut samples = Samples::with_capacity(100);
        for value in (1..=100).rev() {
            samples.push(value as f32);
        }
        let summary = samples.summary();
        assert_eq!(
            summary,
            Summary {
                count: 100,
                avg: 50.5,
                p50: 51.0,
                p95: 96.0,
                p99: 100.0,
                max: 100.0
            }
        );
    }

    #[test]
    fn one_slow_frame_shows_in_the_maximum_only() {
        let mut samples = Samples::with_capacity(1000);
        (0..999).for_each(|_| samples.push(16.0));
        samples.push(120.0);
        let summary = samples.summary();
        assert_eq!((summary.p99, summary.max), (16.0, 120.0));
    }

    #[test]
    fn recording_never_grows_the_memory() {
        let mut samples = Samples::with_capacity(4);
        let capacity = samples.0.capacity();
        (0..100).for_each(|value| samples.push(value as f32));
        assert_eq!((samples.summary().count, samples.0.capacity()), (capacity, capacity));
        assert_eq!(Samples::default().summary(), Summary::default());
    }
}
