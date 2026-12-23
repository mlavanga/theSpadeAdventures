//! A seeded tile of forest to test in: hills, an embankment too steep to climb, 70 trunks, 260 branches and 170 roots.

use glam::{Vec3, vec3};
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::query::details::closest_points_segment_segment_with_locations_nD;
use ts_collision::{Capsule, Nearby, Solids};
use ts_core::Rng;

const TILE: f32 = 64.0;
/// One height every 50 cm.
const SAMPLES: usize = 129;
const TRUNKS: usize = 70;
const BRANCHES: usize = 260;
const ROOTS: usize = 170;

/// Where random numbers come from: a seed and the name of a stream.
type Source = fn(u64, &str) -> Rng;

/// Capsule 0 is a giant trunk in the middle and capsule 1 its long, free branch.
pub fn tile(seed: u64) -> Solids {
    let (height, capsules) = content(Rng::new, seed);
    shaped(height, capsules)
}

/// The numbers of the experiment that this crate comes from. It had no named streams, and its tests know places in the worlds
/// that it made.
pub fn plain(seed: u64) -> Rng {
    // Undoes what `Rng::new` does with the seed and an empty name.
    Rng::new(seed.wrapping_sub(0x9E37_79B9_7F4A_7C15) ^ 0xCBF2_9CE4_8422_2325, "")
}

/// A tile of the experiment, with its middle at `place`.
pub fn known_tile(seed: u64, place: Vec3) -> Solids {
    let (height, capsules) = content(|seed, _| plain(seed), seed);
    shaped_at(place, height, capsules)
}

/// Surface and capsules of a tile.
fn content(source: Source, seed: u64) -> (impl Fn(f32, f32) -> f32, Vec<Capsule>) {
    let height = move |x: f32, z: f32| terrain_height(source, seed, x, z);
    let capsules = forest(&mut source(seed, "tile"), &height);
    (height, capsules)
}

/// A tile with a given surface.
pub fn shaped(height: impl Fn(f32, f32) -> f32, capsules: Vec<Capsule>) -> Solids {
    Solids::new(TILE, SAMPLES, height, capsules, Vec::new())
}

/// The same tile somewhere else on a map that is large enough for it. Around it the ground is deep down.
pub fn shaped_at(place: Vec3, height: impl Fn(f32, f32) -> f32, mut capsules: Vec<Capsule>) -> Solids {
    if place == Vec3::ZERO {
        return shaped(height, capsules);
    }
    for Capsule { segment, .. } in &mut capsules {
        segment.a += place;
        segment.b += place;
    }
    let half = 0.5 * TILE;
    let cells = 4 * (place.x.abs().max(place.z.abs()) + half).ceil() as usize;
    let height = |x: f32, z: f32| {
        let (x, z) = (x - place.x, z - place.z);
        let inside = x.abs() <= half && z.abs() <= half;
        place.y + if inside { height(x, z) } else { -50.0 }
    };
    Solids::new(0.5 * cells as f32, cells + 1, height, capsules, Vec::new())
}

/// A place slightly above the forest floor, clear of every capsule and of the border.
pub fn free_place(solids: &Solids, rng: &mut Rng) -> Vec3 {
    free_place_at(Vec3::ZERO, solids, rng)
}

/// The same in a tile with its middle at `place`.
pub fn free_place_at(place: Vec3, solids: &Solids, rng: &mut Rng) -> Vec3 {
    loop {
        let (x, z) = (rng.range(-28.0, 28.0), rng.range(-28.0, 28.0));
        let above = vec3(place.x + x, solids.terrain().root_aabb().maxs.y + 1.0, place.z + z);
        let column = Aabb::from_half_extents(above, vec3(1.0, 100.0, 1.0));
        if solids
            .capsules()
            .iter()
            .all(|capsule| !capsule.local_aabb().intersects(&column))
        {
            let mut nearby = Nearby::default();
            let drop = solids.probe(&mut nearby, above, Vec3::NEG_Y * 100.0, 0.01);
            return above - Vec3::Y * (drop - 0.5);
        }
    }
}

/// Hills of three sizes, and an embankment across the tile that is steeper than the hero can climb.
fn terrain_height(source: Source, seed: u64, x: f32, z: f32) -> f32 {
    let noise = |seed: u64, x: f32, z: f32| noise_from(source, seed, x, z);
    let hills = 6.0 * noise(seed, x / 26.0, z / 26.0)
        + 1.6 * noise(seed + 1, x / 9.0, z / 9.0)
        + 0.25 * noise(seed + 2, x / 2.5, z / 2.5);
    let edge = 14.0 + 8.0 * noise(seed + 3, 0.0, z / 20.0);
    hills + 5.0 * smooth((x - edge) / 3.5)
}

/// Random values on a unit grid, blended smoothly. From 0 to 1.
pub fn noise(seed: u64, x: f32, z: f32) -> f32 {
    noise_from(Rng::new, seed, x, z)
}

fn noise_from(source: Source, seed: u64, x: f32, z: f32) -> f32 {
    let (left, back) = (x.floor(), z.floor());
    let corner = |dx: f32, dz: f32| {
        let (x, z) = ((left + dx) as i64 as u64, (back + dz) as i64 as u64);
        source(
            seed ^ x.wrapping_mul(0xA24B_AED4_963E_E407) ^ z.wrapping_mul(0x9FB2_1C65_1E98_DF25),
            "noise",
        )
        .unit()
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
