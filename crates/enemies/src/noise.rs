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

/// The same for a texture: places run from 0 to 1 and the pattern repeats without a seam. A picture asks for it at every texel, so
/// the random numbers are ready.
pub struct Tile(Vec<Bumps>);

impl Tile {
    /// With `cells` bumps at first.
    pub fn new(cells: i32, count: i32, seed: i32) -> Self {
        let layer = |layer: i32| {
            let cells = cells << layer;
            Bumps::new(cells, (seed * 31 + layer * 7).rem_euclid(cells))
        };
        Self((0..count).map(layer).collect())
    }

    pub fn at(&self, at: Vec2) -> f32 {
        let layers = self.0.iter().zip([0.5, 0.25, 0.125, 0.0625, 0.03125]);
        layers.map(|(bumps, size)| size * bumps.at(at)).sum()
    }
}

/// Smooth noise in a plane from −1 to 1.
struct Bumps {
    cells: i32,
    heights: Vec<f32>,
}

impl Bumps {
    fn new(cells: i32, seed: i32) -> Self {
        let heights = (0..cells * cells).map(|i| hash(i % cells, i / cells, seed));
        Self {
            cells,
            heights: heights.collect(),
        }
    }

    fn at(&self, at: Vec2) -> f32 {
        let at = at * self.cells as f32;
        let cell = at.floor();
        let share = fade((at - cell).extend(0.0));
        let (x, y) = (cell.x as i32, cell.y as i32);
        let (left, right) = (wrap(x, self.cells), wrap(x + 1, self.cells));
        let row = |y: i32| {
            let row = &self.heights[(wrap(y, self.cells) * self.cells) as usize..];
            row[left as usize].lerp(row[right as usize], share.x)
        };
        2.0 * row(y).lerp(row(y + 1), share.y) - 1.0
    }
}

/// Distances to the nearest and second nearest of random points, one per cell, for cracks, scales and plates. Repeats.
pub struct Cells {
    count: i32,
    /// Where in its cell each point lies
    points: Vec<Vec2>,
}

impl Cells {
    pub fn new(count: i32, seed: i32) -> Self {
        let point = |i: i32| {
            let (x, y) = (i % count, i / count);
            vec2(hash(x, y, seed), hash(x, y, seed + 57))
        };
        Self {
            count,
            points: (0..count * count).map(point).collect(),
        }
    }

    pub fn at(&self, at: Vec2) -> (f32, f32) {
        let at = at * self.count as f32;
        let cell = at.floor();
        let mut near = (f32::MAX, f32::MAX);
        for y in [cell.y - 1.0, cell.y, cell.y + 1.0] {
            let row = &self.points[(wrap(y as i32, self.count) * self.count) as usize..];
            for x in [cell.x - 1.0, cell.x, cell.x + 1.0] {
                let point = vec2(x, y) + row[wrap(x as i32, self.count) as usize];
                let distance = point.distance_squared(at);
                if distance < near.0 {
                    near = (distance, near.0);
                } else if distance < near.1 {
                    near.1 = distance;
                }
            }
        }
        (near.0.sqrt(), near.1.sqrt())
    }
}

/// A division takes long, and nearly every place lies inside.
fn wrap(i: i32, count: i32) -> i32 {
    if (0..count).contains(&i) {
        i
    } else {
        i.rem_euclid(count)
    }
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
        for seed in 0..3 {
            let (tile, cells) = (Tile::new(5, 4, seed), Cells::new(7, seed));
            for i in 0..50 {
                let along = i as f32 / 50.0;
                let (left, right) = (tile.at(vec2(0.0, along)), tile.at(vec2(1.0, along)));
                assert!((left - right).abs() < 1e-3, "{left} {right}");
                let (left, right) = (cells.at(vec2(along, 0.0)).0, cells.at(vec2(along, 1.0)).0);
                assert!((left - right).abs() < 1e-3, "{left} {right}");
                // Places outside repeat what is inside.
                let (inside, outside) = (tile.at(vec2(along, 0.25)), tile.at(vec2(along + 2.0, -0.75)));
                assert!((inside - outside).abs() < 1e-3, "{inside} {outside}");
            }
        }
    }
}
