//! Where shafts of light meet the ground, and at which height a trunk stands in their way: a small map of the world for `air.wesl`.
//! A shaft that ran into a trunk would end there in a hard edge, so it fades before.

use bevy::math::{FloatExt, Vec2, Vec3, Vec3Swizzles, vec2};
use bevy::prelude::Image;
use bevy::render::render_resource::{ShaderType, TextureFormat};
use ts_contracts::Realm;
use ts_quality::graphics;

use super::pictures::image;

/// Texels per side: a trunk of the large world is two of them wide.
const SIDE: usize = 512;
/// Points per side at which the height of the ground is looked up, because that takes the most time. A shaft fades over metres, so between them
/// the ground may be even.
const POINTS: usize = 256;
/// Thinner things only shade a part of a shaft.
const TRUNK: f32 = 0.4;
/// Half of the width of a shaft, on average.
const SHAFT: f32 = 0.7;

/// See `air.wesl`.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Beams {
    /// Metres per side of the world, the lowest height, and how many metres there are above it. 0: there is no map.
    size: f32,
    lowest: f32,
    heights: f32,
    strength: f32,
    /// Heights above the ground between which a shaft fades: at its lower end and at its upper one.
    low: Vec2,
    high: Vec2,
}

impl Beams {
    pub fn new() -> Self {
        let shafts = graphics().light.shafts;
        Self {
            strength: shafts.strength,
            low: shafts.low.into(),
            high: shafts.high.into(),
            ..Self::default()
        }
    }

    /// Puts the trunks and hills of the world on the map.
    pub fn chart(&mut self, realm: &Realm) -> Image {
        self.size = realm.solids.terrain().scale().x;
        let trunks = realm.solids.capsules().iter().filter(|trunk| trunk.radius >= TRUNK);
        let trunks = trunks.map(|trunk| (trunk.segment.a, trunk.segment.b, trunk.radius));
        let texels = self.survey(|x, z| realm.solids.ground(x, z), trunks);
        image(SIDE, 1, TextureFormat::Rgba8Unorm, texels, 1)
    }

    /// Every texel stands for the shaft whose axis passes height 0 there: r the height of the ground that it meets, g how far above that
    /// the first trunk is in its way.
    fn survey(&mut self, ground: impl Fn(f32, f32) -> f32, trunks: impl Iterator<Item = (Vec3, Vec3, f32)>) -> Vec<u8> {
        let size = self.size;
        let light = &graphics().light;
        let to_sun = Vec3::from(light.to_sun);
        let axis = to_sun.xz() / to_sun.y;
        let step = size / SIDE as f32;
        let place = |index: usize| (index as f32 + 0.5) * step - 0.5 * size;
        let apart = size / (POINTS - 1) as f32;
        let point = |index: usize| index as f32 * apart - 0.5 * size;
        let points: Vec<f32> = (0..POINTS * POINTS)
            .map(|index| ground(point(index % POINTS), point(index / POINTS)))
            .collect();
        let ground = |at: Vec2| {
            let at = ((at + 0.5 * size) / apart).clamp(Vec2::ZERO, Vec2::splat(POINTS as f32 - 1.001));
            let (corner, share) = (at.floor(), at.fract());
            let first = corner.y as usize * POINTS + corner.x as usize;
            let row = |first: usize| points[first].lerp(points[first + 1], share.x);
            row(first).lerp(row(first + POINTS), share.y)
        };
        let mut heights = vec![(0.0, f32::MAX); SIDE * SIDE];
        for (index, (height, _)) in heights.iter_mut().enumerate() {
            let at = vec2(place(index % SIDE), place(index / SIDE));
            // Where the shaft meets the ground depends on how high the ground is there. Every time it is asked again it gets closer.
            *height = (0..3).fold(0.0, |height, _| ground(at + axis * height));
        }
        for (foot, top, radius) in trunks {
            let [from, to] = [foot, top].map(|point| point.xz() - axis * point.y);
            let (way, apart) = (to - from, radius + SHAFT + light.shafts.apart);
            let texel = |at: f32| ((at + 0.5 * size) / step).clamp(0.0, SIDE as f32) as usize;
            let (low, high) = (from.min(to) - apart, from.max(to) + apart);
            for row in texel(low.y)..texel(high.y) {
                for column in texel(low.x)..texel(high.x) {
                    let at = vec2(place(column), place(row));
                    let share = ((at - from).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    if (from + way * share).distance(at) < apart {
                        let (height, free) = &mut heights[row * SIDE + column];
                        *free = free.min((foot.y + (top.y - foot.y) * share - *height).max(0.0));
                    }
                }
            }
        }
        // A byte holds every height of the ground, and every height at which a trunk can cut a shaft off.
        let grounds = || heights.iter().map(|(height, _)| *height);
        self.lowest = grounds().fold(f32::MAX, f32::min);
        self.heights = (grounds().fold(f32::MIN, f32::max) - self.lowest).max(light.shafts.high.1 + 2.0);
        let byte = |share: f32| (share.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let texels = heights.into_iter();
        texels
            .flat_map(|(height, free)| {
                [
                    byte((height - self.lowest) / self.heights),
                    byte(free / self.heights),
                    0,
                    255,
                ]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::vec3;

    use super::*;

    /// Ground and free height of the shaft that passes height 0 at a place.
    fn at(beams: &Beams, texels: &[u8], at: Vec2) -> (f32, f32) {
        let [column, row] = [at.x, at.y].map(|part| ((part / beams.size + 0.5) * SIDE as f32) as usize);
        let texel = &texels[4 * (row * SIDE + column)..];
        let [ground, free] = [texel[0], texel[1]].map(|byte| beams.heights * f32::from(byte) / 255.0);
        (beams.lowest + ground, free)
    }

    #[test]
    fn a_shaft_knows_its_ground_and_the_first_trunk_in_its_way() {
        let to_sun = Vec3::from(graphics().light.to_sun);
        let axis = to_sun.xz() / to_sun.y;
        // A world in the valley and one on a mountain. The ground is level, and one trunk stands on it.
        for level in [2.0, 40.0] {
            let mut beams = Beams {
                size: 128.0,
                ..Beams::new()
            };
            let foot = vec3(10.0, level, 5.0);
            let trunk = (foot, foot.with_y(level + 40.0), 1.2);
            let texels = beams.survey(|_, _| level, [trunk].into_iter());
            // The shaft through the trunk 10 m above the ground.
            let meets = foot.xz() - axis * (level + 10.0);
            let (ground, free) = at(&beams, &texels, meets);
            assert!((ground - level).abs() < 0.2, "{ground}");
            assert!((free - 10.0).abs() < 1.0, "{free}");
            // Beside it nothing is in the way, and behind it the light has already passed.
            let beside = meets + axis.perp().normalize() * 4.0;
            let behind = foot.xz() - axis * (level - 6.0);
            for free in [beside, behind].map(|place| at(&beams, &texels, place).1) {
                assert!(free > graphics().light.shafts.high.1, "{free}");
            }
        }
    }

    /// The ground is measured at fewer points than the map has texels, and still a shaft ends on it, up to the edge of the world.
    #[test]
    fn a_shaft_ends_on_the_ground_of_a_hill() {
        let to_sun = Vec3::from(graphics().light.to_sun);
        let axis = to_sun.xz() / to_sun.y;
        let hill = |x: f32, z: f32| 12.0 + 5.0 * (x * 0.05).sin() + 4.0 * (z * 0.04).cos();
        let mut beams = Beams {
            size: 728.0,
            ..Beams::new()
        };
        let texels = beams.survey(hill, std::iter::empty());
        for step in 0..500 {
            let at_ground = vec2(step as f32 * 1.37 - 340.0, 330.0 - step as f32 * 1.29);
            let height = hill(at_ground.x, at_ground.y);
            let (found, _) = at(&beams, &texels, at_ground - axis * height);
            assert!(
                (found - height).abs() < 0.8,
                "{found} instead of {height} at {at_ground}"
            );
        }
    }
}
