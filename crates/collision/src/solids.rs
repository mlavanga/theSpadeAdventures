//! Everything solid that stands still: a heightfield, capsules for trunks, branches and roots, and floors in the trees.

use glam::{Vec3, vec3};
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::partitioning::{Bvh, BvhBuildStrategy};
use parry3d::shape::{Capsule, HeightField, Triangle};
use parry3d::utils::Array2;

use crate::sweep::{Face, Hit, Nearby, swept};

/// Longest piece of a line that is searched at once, in metres. A long slanted line has a huge bounding box.
const PIECE: f32 = 8.0;

/// A level, round floor, such as a platform around a trunk. It carries whoever comes from above and lets everybody through
/// from below, so a swing never ends against its underside.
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
    bvh: Bvh,
    floors: Vec<Floor>,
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
        let boxes: Vec<Aabb> = capsules.iter().map(Capsule::local_aabb).collect();
        Self {
            terrain: HeightField::new(heights, vec3(size, 1.0, size)),
            capsules,
            bvh: Bvh::from_leaves(BvhBuildStrategy::Binned, &boxes),
            floors,
        }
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

    /// Copies everything solid that touches `bounds`.
    pub fn gather(&self, bounds: Aabb, nearby: &mut Nearby) {
        nearby.bounds = bounds;
        nearby.capsules.clear();
        nearby.faces.clear();
        nearby.floors.clear();
        nearby
            .floors
            .extend(self.floors.iter().filter(|floor| floor.bounds().intersects(&bounds)));
        let found = self.bvh.intersect_aabb(&bounds);
        nearby.capsules.extend(found.map(|id| (id, self.capsules[id as usize])));
        self.terrain
            .map_elements_in_local_aabb(&bounds, &mut |_, triangle| nearby.faces.push(Face::new(*triangle)));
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
