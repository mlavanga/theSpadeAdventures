//! Smooth random patterns for shapes, colours and textures. The same on every machine.

use bevy::prelude::*;

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ z.wrapping_mul(1_274_126_177)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn fade(share: Vec3) -> Vec3 {
    share * share * (Vec3::splat(3.0) - 2.0 * share)
}

/// Smooth noise from −1 to 1 with one bump per unit.
pub fn noise(at: Vec3) -> f32 {
    let cell = at.floor();
    let share = fade(at - cell);
    let (x, y, z) = (cell.x as i32, cell.y as i32, cell.z as i32);
    let row = |dy: i32, dz: i32| hash(x, y + dy, z + dz).lerp(hash(x + 1, y + dy, z + dz), share.x);
    let slice = |dz: i32| row(0, dz).lerp(row(1, dz), share.y);
    2.0 * slice(0).lerp(slice(1), share.z) - 1.0
}

/// The same in a plane. It repeats after `period` units.
fn bumps(at: Vec2, period: i32, seed: i32) -> f32 {
    let cell = at.floor();
    let share = fade((at - cell).extend(0.0));
    let wrap = |i: f32| (i as i32).rem_euclid(period);
    let (left, right) = (wrap(cell.x), wrap(cell.x + 1.0));
    let row = |y: i32| hash(left, y, seed).lerp(hash(right, y, seed), share.x);
    2.0 * row(wrap(cell.y)).lerp(row(wrap(cell.y + 1.0)), share.y) - 1.0
}

/// Several sizes of bumps on top of each other, from about −1 to 1.
pub fn layers(at: Vec3, count: u32) -> f32 {
    let mut sum = 0.0;
    let mut size = 0.5;
    let mut at = at;
    for _ in 0..count {
        sum += size * noise(at);
        size *= 0.5;
        at = at * 2.03 + Vec3::splat(17.3);
    }
    sum
}

/// The same for a texture: `at` runs from 0 to 1 and the pattern repeats without a seam. `cells` bumps at first.
pub fn tile(at: Vec2, cells: i32, count: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut size = 0.5;
    let mut cells = cells;
    for layer in 0..count as i32 {
        sum += size * bumps(at * cells as f32, cells, (seed * 31 + layer * 7).rem_euclid(cells));
        size *= 0.5;
        cells *= 2;
    }
    sum
}

/// Distances to the nearest and second nearest of random points, one per cell, for cracks, scales and plates. Repeats.
pub fn cells(at: Vec2, count: i32, seed: i32) -> (f32, f32) {
    let at = at * count as f32;
    let cell = at.floor();
    let mut near = (9.0_f32, 9.0_f32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (x, y) = (cell.x as i32 + dx, cell.y as i32 + dy);
            let (wx, wy) = (x.rem_euclid(count), y.rem_euclid(count));
            let point = vec2(x as f32 + hash(wx, wy, seed), y as f32 + hash(wx, wy, seed + 57));
            let distance = point.distance(at);
            if distance < near.0 {
                near = (distance, near.0);
            } else if distance < near.1 {
                near.1 = distance;
            }
        }
    }
    near
}

/// 0 below `low`, 1 above `high`, smooth in between.
pub fn step(low: f32, high: f32, at: f32) -> f32 {
    let share = ((at - low) / (high - low)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_repeat_without_a_seam() {
        for i in 0..50 {
            let along = i as f32 / 50.0;
            for seed in 0..3 {
                let (left, right) = (tile(vec2(0.0, along), 5, 4, seed), tile(vec2(1.0, along), 5, 4, seed));
                assert!((left - right).abs() < 1e-3, "{left} {right}");
                let (left, right) = (cells(vec2(along, 0.0), 7, seed).0, cells(vec2(along, 1.0), 7, seed).0);
                assert!((left - right).abs() < 1e-3, "{left} {right}");
            }
        }
    }
}
