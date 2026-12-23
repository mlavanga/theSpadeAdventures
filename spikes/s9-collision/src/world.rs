//! The static solids of one 64 m tile: a heightfield and capsules for trunks, branches and roots, found through a BVH.

use glam::{Vec3, vec3};
use parry3d::bounding_volume::Aabb;
use parry3d::partitioning::{Bvh, BvhBuildStrategy};
use parry3d::query::details::closest_points_segment_segment_with_locations_nD;
use parry3d::shape::{Capsule, HeightField};
use parry3d::utils::Array2;

use crate::rng::Rng;
use crate::sweep::{Face, Nearby, swept};

/// Side of a tile in metres (one chunk of plan section 5.9).
pub const TILE: f32 = 64.0;
/// Height samples per side: one every 50 cm.
pub const SAMPLES: usize = 129;

const TRUNKS: usize = 70;
const BRANCHES: usize = 260;
const ROOTS: usize = 170;

pub struct World {
    /// Middle of the tile on the map. The terrain is stored relative to it, everything else in the coordinates of the map.
    pub origin: Vec3,
    pub terrain: HeightField,
    pub capsules: Vec<Capsule>,
    pub bvh: Bvh,
}

impl World {
    /// A tile around the origin. `height` gives the terrain over x and z.
    pub fn new(height: impl Fn(f32, f32) -> f32, capsules: Vec<Capsule>) -> Self {
        let place = |index: usize| (index as f32 / (SAMPLES - 1) as f32 - 0.5) * TILE;
        // Rows run along z and columns along x.
        let heights = Array2::from_fn(SAMPLES, SAMPLES, |row, column| height(place(column), place(row)));
        let bvh = build_bvh(&capsules);
        Self {
            origin: Vec3::ZERO,
            terrain: HeightField::new(heights, vec3(TILE, 1.0, TILE)),
            capsules,
            bvh,
        }
    }

    /// Forest floor with 500 capsules. Capsule 0 is a giant trunk in the middle and capsule 1 its long, free branch.
    pub fn generate(seed: u64) -> Self {
        let height = |x: f32, z: f32| terrain_height(seed, x, z);
        Self::new(height, forest(&mut Rng::new(seed), &height))
    }

    /// The same tile somewhere else on the map.
    pub fn moved(mut self, by: Vec3) -> Self {
        self.origin += by;
        for Capsule { segment, .. } in &mut self.capsules {
            segment.a += by;
            segment.b += by;
        }
        self.bvh = build_bvh(&self.capsules);
        self
    }

    /// Copies everything solid that touches `bounds`.
    pub fn gather(&self, bounds: Aabb, nearby: &mut Nearby) {
        nearby.bounds = bounds;
        nearby.capsules.clear();
        nearby.faces.clear();
        let found = self.bvh.intersect_aabb(&bounds);
        nearby.capsules.extend(found.map(|id| (id, self.capsules[id as usize])));
        self.terrain
            .map_elements_in_local_aabb(&bounds.translated(-self.origin), &mut |_, triangle| {
                let corners = [triangle.a, triangle.b, triangle.c].map(|corner| corner + self.origin);
                nearby.faces.push(Face::new(corners.into()));
            });
    }

    /// How far a ball can move along `path`, in metres. This is the camera's question.
    pub fn probe(&self, nearby: &mut Nearby, from: Vec3, path: Vec3, radius: f32) -> f32 {
        self.gather(swept([from, from], radius, path), nearby);
        let free = nearby.sweep([from, from], radius, path).map_or(1.0, |hit| hit.time);
        path.length() * free
    }

    /// Height of the terrain near a place.
    pub fn ground(&self, place: Vec3) -> f32 {
        self.terrain.heights()[self.terrain.closest_cell_at_point(place - self.origin)]
    }

    /// A place slightly above the forest floor, clear of every capsule and of the border.
    pub fn free_place(&self, rng: &mut Rng) -> Vec3 {
        loop {
            let (x, z) = (rng.range(-28.0, 28.0), rng.range(-28.0, 28.0));
            let above = self.origin + vec3(x, self.terrain.root_aabb().maxs.y + 1.0, z);
            let column = Aabb::from_half_extents(above, vec3(1.0, 100.0, 1.0));
            if self.bvh.intersect_aabb(&column).next().is_none() {
                let mut nearby = Nearby::default();
                let drop = self.probe(&mut nearby, above, Vec3::NEG_Y * 100.0, 0.01);
                return above - Vec3::Y * (drop - 0.5);
            }
        }
    }
}

pub fn build_bvh(capsules: &[Capsule]) -> Bvh {
    let boxes: Vec<Aabb> = capsules.iter().map(Capsule::local_aabb).collect();
    Bvh::from_leaves(BvhBuildStrategy::Binned, &boxes)
}

/// Hills of three sizes, and an embankment across the tile that is steeper than the hero can climb.
fn terrain_height(seed: u64, x: f32, z: f32) -> f32 {
    let hills = 6.0 * noise(seed, x / 26.0, z / 26.0)
        + 1.6 * noise(seed + 1, x / 9.0, z / 9.0)
        + 0.25 * noise(seed + 2, x / 2.5, z / 2.5);
    let edge = 14.0 + 8.0 * noise(seed + 3, 0.0, z / 20.0);
    hills + 5.0 * smooth((x - edge) / 3.5)
}

/// Random values on a unit grid, blended smoothly. From 0 to 1.
fn noise(seed: u64, x: f32, z: f32) -> f32 {
    let (left, back) = (x.floor(), z.floor());
    let corner = |dx: f32, dz: f32| {
        let (x, z) = ((left + dx) as i64 as u64, (back + dz) as i64 as u64);
        Rng::new(seed ^ x.wrapping_mul(0xA24B_AED4_963E_E407) ^ z.wrapping_mul(0x9FB2_1C65_1E98_DF25)).unit()
    };
    let (across, along) = (smooth(x - left), smooth(z - back));
    let blend = |from: f32, to: f32, share: f32| from + (to - from) * share;
    blend(
        blend(corner(0.0, 0.0), corner(1.0, 0.0), across),
        blend(corner(0.0, 1.0), corner(1.0, 1.0), across),
        along,
    )
}

fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

fn forest(rng: &mut Rng, height: &impl Fn(f32, f32) -> f32) -> Vec<Capsule> {
    let ground = |place: Vec3| vec3(place.x, height(place.x, place.z), place.z);
    let giant = Capsule::new(ground(Vec3::ZERO) - Vec3::Y * 1.6, vec3(0.0, 34.0, 0.0), 1.6);
    let start = vec3(0.0, 15.0, 0.0);
    let runway = Capsule::new(start, start + vec3(-13.5, 1.2, 5.0), 0.7);
    // Room for a hero on top of the runway.
    let lift = Vec3::Y * 2.0;
    let corridor = Capsule::new(runway.segment.a + lift, runway.segment.b + lift, 1.6);
    let mut capsules = vec![giant, runway];

    while capsules.len() < 2 + TRUNKS - 1 {
        // Many slender trees and few giants, from 0.3 to 3 m.
        let slender = rng.unit();
        let radius = 0.3 + 2.7 * slender * slender * slender;
        let foot = ground(vec3(rng.range(-31.0, 31.0), 0.0, rng.range(-31.0, 31.0)));
        let lean = rng.heading() * rng.range(0.0, 0.08);
        let top = foot + (Vec3::Y + lean) * (12.0 + 9.0 * radius);
        let trunk = Capsule::new(foot - Vec3::Y * radius, top, radius);
        // The hero fits between any two trunks.
        let spaced = |other: &Capsule| {
            let apart = vec3(other.segment.a.x - foot.x, 0.0, other.segment.a.z - foot.z).length();
            apart > radius + other.radius + 1.2
        };
        if capsules[2..].iter().chain([&giant]).all(spaced) && !overlap(&trunk, &corridor) {
            capsules.push(trunk);
        }
    }
    let trunks = capsules[2..].iter().chain([&giant]);
    let sturdy: Vec<Capsule> = trunks.filter(|trunk| trunk.radius > 0.5).copied().collect();

    while capsules.len() < 2 + TRUNKS - 1 + BRANCHES - 1 {
        let Capsule { segment, radius } = sturdy[rng.below(sturdy.len())];
        let start = segment.a.lerp(segment.b, rng.range(0.2, 0.95));
        let direction = (rng.heading() + Vec3::Y * rng.range(-0.1, 0.4)).normalize();
        let end = start + direction * (radius + rng.range(3.0, 12.0));
        // Half of them are wide enough to run on.
        let branch = Capsule::new(start, end, rng.range(0.25, 1.0).min(0.8 * radius));
        let above_ground = |point: Vec3| point.y > height(point.x, point.z) + 2.5;
        if above_ground(start) && above_ground(end) && !overlap(&branch, &corridor) {
            capsules.push(branch);
        }
    }
    while capsules.len() < TRUNKS + BRANCHES + ROOTS {
        let trunk = sturdy[rng.below(sturdy.len())];
        let radius = rng.range(0.12, 0.4);
        let foot = trunk.segment.a + Vec3::Y * trunk.radius;
        let tip = ground(foot + rng.heading() * (trunk.radius + rng.range(1.0, 4.0)));
        capsules.push(Capsule::new(
            foot,
            tip - Vec3::Y * (radius * rng.range(0.0, 1.0)),
            radius,
        ));
    }
    capsules
}

fn overlap(one: &Capsule, other: &Capsule) -> bool {
    let (a, b) = (&one.segment, &other.segment);
    let (on_a, on_b) = closest_points_segment_segment_with_locations_nD((&a.a, &a.b), (&b.a, &b.b));
    a.point_at(&on_a).distance(b.point_at(&on_b)) < one.radius + other.radius
}

#[cfg(test)]
mod tests {
    use parry3d::bounding_volume::BoundingVolume;

    use super::*;

    #[test]
    fn a_tile_has_the_content_of_the_brief() {
        for seed in 0..8 {
            let world = World::generate(seed);
            assert_eq!(world.capsules.len(), 500);
            let radii = world.capsules.iter().map(|capsule| capsule.radius);
            assert!(radii.clone().all(|radius| (0.1..=3.0).contains(&radius)));
            assert!(radii.fold(0.0, f32::max) > 2.0, "seed {seed} has no giant");
            // Gentle and steep ground: 45 degrees or more on some of it, and less than 20 degrees on most of it.
            let slopes: Vec<f32> = world
                .terrain
                .triangles()
                .filter_map(|t| t.normal())
                .map(|n| n.y.abs())
                .collect();
            let share = |found: usize| found as f32 / slopes.len() as f32;
            assert!(
                share(slopes.iter().filter(|up| **up < 0.7).count()) > 0.01,
                "seed {seed} is flat"
            );
            assert!(
                share(slopes.iter().filter(|up| **up > 0.94).count()) > 0.5,
                "seed {seed} is all steep"
            );
        }
    }

    #[test]
    fn gathering_finds_what_a_full_search_finds() {
        let world = World::generate(3);
        let mut nearby = Nearby::default();
        let mut rng = Rng::new(3);
        let mut found = 0;
        for _ in 0..500 {
            let center = vec3(rng.range(-31.0, 31.0), rng.range(-2.0, 20.0), rng.range(-31.0, 31.0));
            let bounds = Aabb::from_half_extents(center, Vec3::splat(rng.range(0.1, 2.0)));
            world.gather(bounds, &mut nearby);
            let mut ids: Vec<u32> = nearby.capsules.iter().map(|(id, _)| *id).collect();
            ids.sort_unstable();
            let expected = (0..500).filter(|id| world.capsules[*id as usize].local_aabb().intersects(&bounds));
            assert_eq!(ids, expected.collect::<Vec<u32>>());
            for triangle in world
                .terrain
                .triangles()
                .filter(|triangle| triangle.local_aabb().intersects(&bounds))
            {
                assert!(
                    nearby.faces.iter().any(|face| face.triangle == triangle),
                    "{triangle:?} is missing"
                );
                found += 1;
            }
        }
        assert!(found > 500, "only {found} triangles were near");
    }
}
