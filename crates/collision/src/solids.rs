//! Everything solid that stands still: a heightfield, capsules for trunks, branches and roots, and floors in the trees. And the water, which
//! stops nobody.

use glam::{Vec3, vec3};
use parry3d::bounding_volume::Aabb;
use parry3d::partitioning::{Bvh, BvhBuildStrategy, BvhNode};
use parry3d::shape::{Capsule, HeightField, Triangle};
use parry3d::utils::Array2;

use crate::sweep::{Face, Hit, Nearby, swept};

/// Longest piece of a line that is searched at once, in metres. A long slanted line has a huge bounding box.
const PIECE: f32 = 8.0;

/// A level, round floor, such as a platform around a trunk. It carries whoever comes from above and lets everybody through
/// from below, so a swing never ends against its underside. Whoever walks there steps up onto it if it is at most a step higher
/// than his feet: a walkway may reach it a little too low, and several floors make stairs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    /// Middle of its upper side.
    pub center: Vec3,
    pub radius: f32,
}

impl Floor {
    fn bounds(&self) -> Aabb {
        Aabb::from_half_extents(self.center, vec3(self.radius, 0.0, self.radius))
    }
}

pub struct Solids {
    terrain: HeightField,
    capsules: Vec<Capsule>,
    floors: Vec<Floor>,
    /// Finds the capsules by their index, and the floors by theirs behind the last capsule.
    bvh: Bvh,
    /// Level of the water, one value per metre in rows along x. What is not a number is dry. Empty without any water.
    water: Vec<f32>,
}

impl Solids {
    /// A square of `size` metres around the origin with `samples` heights per side. `height` gives the terrain over x and z.
    pub fn new(
        size: f32,
        samples: usize,
        height: impl Fn(f32, f32) -> f32,
        capsules: Vec<Capsule>,
        floors: Vec<Floor>,
    ) -> Self {
        let place = |index: usize| (index as f32 / (samples - 1) as f32 - 0.5) * size;
        // Rows run along z and columns along x.
        let heights = Array2::from_fn(samples, samples, |row, column| height(place(column), place(row)));
        let boxes = capsules.iter().map(Capsule::local_aabb);
        let boxes: Vec<Aabb> = boxes.chain(floors.iter().map(Floor::bounds)).collect();
        Self {
            terrain: HeightField::new(heights, vec3(size, 1.0, size)),
            capsules,
            floors,
            bvh: Bvh::from_leaves(BvhBuildStrategy::Binned, &boxes),
            water: Vec::new(),
        }
    }

    /// Adds the level of the water over x and z.
    pub fn with_water(self, level: impl Fn(f32, f32) -> Option<f32>) -> Self {
        let (side, half) = (self.water_side(), 0.5 * self.terrain.scale());
        let place = |index: usize| index as f32;
        let values = (0..side * side).map(|index| {
            let (x, z) = (place(index % side) - half.x, place(index / side) - half.z);
            level(x, z).unwrap_or(f32::NAN)
        });
        let water: Vec<f32> = values.collect();
        let is_wet = water.iter().any(|level| !level.is_nan());
        Self {
            water: if is_wet { water } else { Vec::new() },
            ..self
        }
    }

    /// Points of the water per side.
    fn water_side(&self) -> usize {
        self.terrain.scale().x as usize + 1
    }

    /// Level of the water at a place, or `None` where there is none. Near a shore the ground can be higher than that: then the place is dry.
    pub fn water(&self, x: f32, z: f32) -> Option<f32> {
        if self.water.is_empty() {
            return None;
        }
        let (side, half) = (self.water_side(), 0.5 * self.terrain.scale());
        let (column, row) = ((x + half.x).round(), (z + half.z).round());
        let is_inside = |index: f32| (0.0..side as f32).contains(&index);
        let level = (is_inside(column) && is_inside(row)).then(|| self.water[row as usize * side + column as usize]);
        level.filter(|level| !level.is_nan())
    }

    pub fn terrain(&self) -> &HeightField {
        &self.terrain
    }

    pub fn capsules(&self) -> &[Capsule] {
        &self.capsules
    }

    pub fn floors(&self) -> &[Floor] {
        &self.floors
    }

    /// The capsules whose boxes touch the one between two corners, in no particular order. It takes the same time in a forest of any size.
    pub fn capsules_in(&self, low: Vec3, high: Vec3) -> impl Iterator<Item = &Capsule> {
        let around = BvhNode::leaf(Aabb::new(low, high), 0);
        let found = self.bvh.leaves(move |node: &BvhNode| node.intersects(&around));
        found.filter_map(|id| self.capsules.get(id as usize))
    }

    /// Copies everything solid that touches `bounds`.
    pub fn gather(&self, bounds: Aabb, nearby: &mut Nearby) {
        nearby.bounds = bounds;
        nearby.capsules.clear();
        nearby.faces.clear();
        nearby.floors.clear();
        for id in self.bvh.intersect_aabb(&bounds) {
            let index = id as usize;
            match self.capsules.get(index) {
                Some(capsule) => nearby.capsules.push((id, *capsule)),
                None => nearby.floors.push(self.floors[index - self.capsules.len()]),
            }
        }
        // The triangles under the middle come first: they are the most likely ones to stop a body, and whatever stops it early
        // spares the search among the others.
        let (middle, mut first) = (bounds.center(), 0);
        self.terrain.map_elements_in_local_aabb(&bounds, &mut |_, triangle| {
            let face = Face::new(*triangle);
            nearby.faces.push(face);
            if face.is_around(middle) {
                let last = nearby.faces.len() - 1;
                nearby.faces.swap(first, last);
                first += 1;
            }
        });
    }

    /// The first solid that a ball meets on a straight way of any length: what the pointer shows, what the camera runs into,
    /// whether an enemy sees the hero.
    pub fn cast(&self, nearby: &mut Nearby, from: Vec3, path: Vec3, radius: f32) -> Option<Hit> {
        let pieces = (path.length() / PIECE).ceil().max(1.0);
        let delta = path / pieces;
        (0..pieces as u32).find_map(|piece| {
            let start = from + delta * piece as f32;
            self.gather(swept([start, start], radius, delta), nearby);
            let hit = nearby.sweep([start, start], radius, delta)?;
            Some(Hit {
                time: (piece as f32 + hit.time) / pieces,
                ..hit
            })
        })
    }

    /// How far a ball gets on a straight way, in metres.
    pub fn probe(&self, nearby: &mut Nearby, from: Vec3, path: Vec3, radius: f32) -> f32 {
        path.length() * self.cast(nearby, from, path, radius).map_or(1.0, |hit| hit.time)
    }

    /// Height of the terrain. Beyond its border this is the height at the nearest point inside.
    pub fn ground(&self, x: f32, z: f32) -> f32 {
        let half = 0.5 * self.terrain.scale();
        let place = vec3(x.clamp(-half.x, half.x), 0.0, z.clamp(-half.z, half.z));
        let (row, column) = self.terrain.closest_cell_at_point(place);
        let (one, other) = self.terrain.triangles_at(row, column);
        // Of the two triangles of the cell, the one that covers the place, or on their border the one that nearly does.
        let best = [one, other]
            .into_iter()
            .flatten()
            .max_by(|a, b| cover(a, place).total_cmp(&cover(b, place)));
        best.map_or(0.0, |triangle| {
            let normal = triangle.scaled_normal();
            triangle.a.y - (normal.x * (place.x - triangle.a.x) + normal.z * (place.z - triangle.a.z)) / normal.y
        })
    }
}

/// Smallest barycentric coordinate of a place seen from above: negative outside the triangle.
fn cover(triangle: &Triangle, place: Vec3) -> f32 {
    let area = |a: Vec3, b: Vec3, c: Vec3| (b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x);
    let Triangle { a, b, c } = *triangle;
    let whole = area(a, b, c);
    [area(a, b, place), area(b, c, place), area(c, a, place)]
        .into_iter()
        .map(|part| part / whole)
        .fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use parry3d::bounding_volume::BoundingVolume;
    use ts_core::Rng;

    use super::*;

    #[test]
    fn gathering_finds_what_a_full_search_finds() {
        let mut rng = Rng::new(1, "test");
        let mut place =
            |low: f32, high: f32| vec3(rng.range(-30.0, 30.0), rng.range(low, high), rng.range(-30.0, 30.0));
        let mut capsules = Vec::new();
        for n in 0..300 {
            let foot = place(0.0, 15.0);
            capsules.push(Capsule::new(foot, foot + place(-9.0, 9.0) * 0.3, 0.1 + 0.01 * n as f32));
        }
        let mut floors = Vec::new();
        for n in 0..60 {
            floors.push(Floor {
                center: place(0.0, 15.0),
                radius: 1.0 + 0.1 * n as f32,
            });
        }
        let height = |x: f32, z: f32| (x * 0.7 - z * 0.3).rem_euclid(5.0);
        let solids = Solids::new(64.0, 65, height, capsules.clone(), floors.clone());
        let mut nearby = Nearby::default();
        let mut found = [0; 3];
        for _ in 0..500 {
            let bounds = Aabb::from_half_extents(place(0.0, 12.0), Vec3::splat(1.2));
            solids.gather(bounds, &mut nearby);
            let mut ids: Vec<u32> = nearby.capsules.iter().map(|(id, _)| *id).collect();
            ids.sort_unstable();
            let expected = (0..300).filter(|id| capsules[*id as usize].local_aabb().intersects(&bounds));
            assert_eq!(ids, expected.collect::<Vec<u32>>());
            let mut found_in: Vec<f32> = solids
                .capsules_in(bounds.mins, bounds.maxs)
                .map(|capsule| capsule.radius)
                .collect();
            found_in.sort_unstable_by(f32::total_cmp);
            let radii = ids.iter().map(|id| capsules[*id as usize].radius);
            assert_eq!(
                found_in,
                radii.collect::<Vec<f32>>(),
                "they were made in the order of their radius"
            );
            let expected: Vec<&Floor> = floors.iter().filter(|it| it.bounds().intersects(&bounds)).collect();
            assert_eq!(nearby.floors.len(), expected.len());
            assert!(expected.iter().all(|floor| nearby.floors.contains(floor)));
            let near = |triangle: &Triangle| triangle.local_aabb().intersects(&bounds);
            for triangle in solids.terrain().triangles().filter(near) {
                assert!(nearby.faces.contains(&Face::new(triangle)), "{triangle:?} is missing");
                found[2] += 1;
            }
            found[0] += ids.len();
            found[1] += expected.len();
        }
        assert!(found.iter().all(|count| *count > 100), "found only {found:?}");
    }

    #[test]
    fn water_has_the_level_that_was_put_in() {
        let dry = || Solids::new(64.0, 65, |_, _| 0.0, Vec::new(), Vec::new());
        assert_eq!(dry().water(0.0, 0.0), None);
        assert_eq!(dry().with_water(|_, _| None).water, [], "no memory for nothing");
        let pond = dry().with_water(|x, z| (x > 10.0).then_some(0.25 * z));
        assert_eq!(pond.water(20.0, -8.0), Some(-2.0));
        assert_eq!(pond.water(20.3, -8.4), Some(-2.0), "the nearest point");
        assert_eq!(pond.water(32.0, 32.0), Some(8.0), "up to the last corner");
        assert_eq!(
            (pond.water(9.0, 0.0), pond.water(33.0, 0.0), pond.water(20.0, 1e9)),
            (None, None, None)
        );
        assert_eq!(pond.water(f32::NAN, 0.0), None);
    }
}
