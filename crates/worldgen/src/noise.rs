//! Seeded randomness of the land. Scalar arithmetic only, so every machine gets the same bits.

use glam::IVec2;
use ts_core::Rng;

/// A number from 0 to 1 for a point of the integer grid.
fn corner(seed: u64, x: i32, y: i32) -> f32 {
    let mut z = seed
        ^ (x as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Smooth value noise from -1 to 1 with features of size 1.
pub fn noise(seed: u64, x: f32, y: f32) -> f32 {
    let (column, row) = (libm::floorf(x), libm::floorf(y));
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - column), ease(y - row));
    let at = |dx: i32, dy: i32| corner(seed, column as i32 + dx, row as i32 + dy);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    2.0 * (top + (bottom - top) * ty) - 1.0
}

/// Rises smoothly from 0 at `low` to 1 at `high`, or falls when `high` is the smaller one.
pub fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// An independent stream for one named part of one cell.
pub fn cell_rng(seed: u64, part: &str, cell: IVec2) -> Rng {
    let place = (u64::from(cell.x as u32) << 32) | u64::from(cell.y as u32);
    Rng::new(seed ^ place.wrapping_mul(0x9E37_79B9_7F4A_7C15), part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_smooth_and_fills_its_range() {
        let values: Vec<f32> = (0..4000).map(|i| noise(3, i as f32 * 0.01, 7.3)).collect();
        assert!(values.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.05));
        let (low, high) = values
            .iter()
            .fold((1.0f32, -1.0f32), |(low, high), v| (low.min(*v), high.max(*v)));
        assert!(
            low < -0.6 && high > 0.6 && low >= -1.0 && high <= 1.0,
            "{low} to {high}"
        );
        assert_ne!(noise(3, 0.4, 0.4), noise(4, 0.4, 0.4));
    }

    #[test]
    fn cells_have_streams_of_their_own() {
        let first = |part, x, y| cell_rng(9, part, IVec2::new(x, y)).bits();
        assert_eq!(first("trees", 1, 2), first("trees", 1, 2));
        assert_ne!(first("trees", 1, 2), first("trees", 2, 1));
        assert_ne!(first("trees", 1, 2), first("plants", 1, 2));
        assert_ne!(first("trees", -1, 0), first("trees", 0, -1));
    }
}
