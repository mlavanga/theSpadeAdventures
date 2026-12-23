//! The same sweep through parry3d's ready-made `cast_shapes`, as a first draft of the game would write it. It is here only
//! for comparison: `tests/library.rs` shows what it gets wrong and the benchmark what it costs.

use glam::{Quat, Vec3, vec3};
use parry3d::math::Pose;
use parry3d::query::{ShapeCastOptions, cast_shapes, contact};
use parry3d::shape::{Capsule, Compound, Cuboid, Shape, SharedShape};

use crate::rng::Rng;
use crate::scene::fold;
use crate::world::World;

pub struct Library {
    solids: Compound,
}

impl Library {
    pub fn new(world: &World) -> Self {
        let parts = world
            .capsules
            .iter()
            .map(|capsule| (Pose::IDENTITY, SharedShape::new(*capsule)));
        Self {
            solids: Compound::new(parts.collect()),
        }
    }

    /// Share of the path that is free according to the library.
    pub fn sweep(&self, world: &World, core: [Vec3; 2], reach: f32, delta: Vec3) -> f32 {
        let body = Capsule::new(Vec3::ZERO, core[1] - core[0], reach);
        let start = Pose::from_translation(core[0]);
        let free = |solid: &dyn Shape| {
            let options = ShapeCastOptions::with_max_time_of_impact(1.0);
            let hit = cast_shapes(&start, delta, &body, &Pose::IDENTITY, Vec3::ZERO, solid, options);
            hit.ok().flatten().map_or(1.0, |hit| hit.time_of_impact)
        };
        free(&world.terrain).min(free(&self.solids))
    }
}

/// Hash of casts and contacts between turned shapes. The controller never turns a shape, but hits and hurt volumes will, and
/// quaternions go through different vector instructions on each target.
pub fn hash_of_turned_shapes(seed: u64, queries: u32) -> u64 {
    let mut rng = Rng::new(seed);
    let mut within = |size: f32| vec3(rng.range(-size, size), rng.range(-size, size), rng.range(-size, size));
    let capsule = Capsule::new(Vec3::NEG_Y, Vec3::Y, 0.4);
    let cuboid = Cuboid::new(vec3(0.3, 0.6, 1.2));
    let mut hash = 0;
    for _ in 0..queries {
        let mut pose = |size| {
            let turn = within(1.0);
            Pose::from_parts(within(size), Quat::from_xyzw(turn.x, turn.y, turn.z, 0.5).normalize())
        };
        let (one, other) = (pose(2.0), pose(2.0));
        let path = -4.0 * one.translation;
        let options = ShapeCastOptions::with_max_time_of_impact(1.0);
        let hit = cast_shapes(&one, path, &capsule, &other, Vec3::ZERO, &cuboid, options);
        let hit = hit.ok().flatten();
        hash = fold(
            hash,
            hit.map_or([2.0; 4], |hit| hit.normal1.extend(hit.time_of_impact).to_array()),
        );
        let touch = contact(&one, &capsule, &other, &cuboid, 0.5).ok().flatten();
        hash = fold(
            hash,
            touch.map_or([2.0; 4], |touch| touch.point1.extend(touch.dist).to_array()),
        );
    }
    hash
}
