//! Timing. The clock is an argument, because the browser has its own.
//!
//! That one is too coarse for a single step of one hero, so steps are timed in blocks. The mean per step of a block is one
//! sample; the percentiles are taken over the samples by nearest rank. The heavy load case has blocks of one step, so its
//! percentiles belong to single steps.

use std::collections::BTreeMap;
use std::hint::black_box;

use glam::{Vec3, vec3};
use parry3d::shape::{Capsule, HeightField};
use serde::Serialize;

use crate::library::{self, Library};
use crate::mover::Mover;
use crate::rng::Rng;
use crate::scene::{Case, Scene, fold};
use crate::sweep::{Nearby, swept};
use crate::world::{SAMPLES, World, build_bvh};

const SEED: u64 = 1;
/// Every pass repeats the same work, so the spread of the passes shows how much the machine was disturbed.
const PASSES: u32 = 3;
/// Behind each state hash: one minute in each of these tiles.
const HASHED_STEPS: u32 = 3600;
const HASHED_SEEDS: [u64; 4] = [1, 2, 3, 4];

/// Something that can be timed.
#[derive(Clone, Copy, Debug)]
pub enum Job {
    /// The first second of the heavy load case, while nothing is compiled or cached yet.
    ColdStart,
    Scene(Case),
    /// One sweep of 10 cm with its own search for nearby solids.
    Sweep,
    /// The same with twenty branches around the body.
    CrowdedSweep,
    /// The same sweeps through parry3d's `cast_shapes`.
    LibrarySweep,
    BuildBvh,
    BuildHeightfield,
}

#[derive(Serialize)]
pub struct Run {
    pub name: &'static str,
    pub config: Config,
    pub steps: u32,
    pub avg_us: f64,
    pub p50_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    /// The longest block if every block counts with its fastest pass. All passes do the same work, so whatever `max_us` has
    /// beyond this came from the rest of the machine.
    pub max_repeated_us: f64,
    /// Averages of the passes.
    pub passes_us: Vec<f64>,
}

#[derive(Serialize)]
pub struct Config {
    pub what: &'static str,
    pub movers: usize,
    pub camera_probes: u32,
    pub capsules: usize,
    pub height_samples: usize,
    pub seed: u64,
    pub block_steps: u32,
    pub passes: u32,
}

/// Memory of one tile in bytes.
#[derive(Serialize)]
pub struct Memory {
    pub bvh: usize,
    pub capsules: usize,
    pub heightfield: usize,
}

/// Everything, in the order in which it has to run.
pub fn jobs() -> impl Iterator<Item = Job> {
    let queries = [
        Job::Sweep,
        Job::CrowdedSweep,
        Job::LibrarySweep,
        Job::BuildBvh,
        Job::BuildHeightfield,
    ];
    [Job::ColdStart]
        .into_iter()
        .chain(Case::ALL.map(Job::Scene))
        .chain(queries)
}

impl Job {
    pub fn run(self, clock: &dyn Fn() -> f64) -> Run {
        let world = World::generate(SEED);
        let mut config = Config {
            what: "one 60 Hz step",
            movers: 0,
            camera_probes: 0,
            capsules: world.capsules.len(),
            height_samples: SAMPLES * SAMPLES,
            seed: SEED,
            block_steps: 1,
            passes: PASSES,
        };
        let (name, passes) = match self {
            Self::ColdStart => {
                config = Config {
                    what: "one 60 Hz step of the first second after the start",
                    movers: 11,
                    camera_probes: 1,
                    passes: 1,
                    ..config
                };
                let mut scene = Scene::new(Case::Crowd, SEED);
                (
                    "cold_start_hero_10_enemies_camera",
                    vec![time(clock, 60, 1, || scene.step())],
                )
            }
            Self::Scene(case) => {
                let blocks = if case == Case::Crowd { 6000 } else { 600 };
                config.block_steps = if case == Case::Crowd { 1 } else { 60 };
                config.movers = Scene::new(case, SEED).movers().count();
                config.camera_probes = u32::from(matches!(case, Case::Camera | Case::Crowd));
                let passes = timed_passes(clock, blocks, config.block_steps, || {
                    let mut scene = Scene::new(case, SEED);
                    move || scene.step()
                });
                (case.name(), passes)
            }
            Self::Sweep => {
                config.what = "search for solids and one sweep";
                config.block_steps = 50;
                ("sweep_10_cm_own", timed_sweeps(clock, &world, &places()))
            }
            Self::CrowdedSweep => {
                let (thicket, paths) = thicket();
                config.what = "search for solids and one sweep past all of them";
                config.block_steps = 50;
                config.capsules = thicket.capsules.len();
                (
                    "sweep_10_cm_own_among_20_branches",
                    timed_sweeps(clock, &thicket, &paths),
                )
            }
            Self::LibrarySweep => {
                let library = Library::new(&world);
                let paths = places();
                config.what = "parry3d cast_shapes against the heightfield and a compound of the capsules";
                config.block_steps = 10;
                let passes = timed_passes(clock, 200, config.block_steps, || {
                    let mut next = paths.iter().cycle();
                    let (world, library) = (&world, &library);
                    move || {
                        if let Some((core, delta)) = next.next() {
                            black_box(library.sweep(world, *core, REACH, *delta));
                        }
                    }
                });
                ("sweep_10_cm_library", passes)
            }
            Self::BuildBvh => {
                config.what = "BVH over the capsules of a tile";
                config.block_steps = 10;
                let build = || {
                    black_box(build_bvh(&world.capsules));
                };
                ("build_bvh", timed_passes(clock, 100, config.block_steps, || build))
            }
            Self::BuildHeightfield => {
                config.what = "heightfield of a tile from its heights";
                config.block_steps = 10;
                let build = || {
                    black_box(HeightField::new(world.terrain.heights().clone(), world.terrain.scale()));
                };
                (
                    "build_heightfield",
                    timed_passes(clock, 100, config.block_steps, || build),
                )
            }
        };
        Run::new(name, config, passes)
    }
}

/// Distance that the bodies of the sweeps keep, as the hero does.
const REACH: f32 = 0.36;

/// A core and where it wants to go.
type Path = ([Vec3; 2], Vec3);

/// Places of a running hero, each with a path of 10 cm in some direction.
fn places() -> Vec<Path> {
    let mut rng = Rng::new(SEED);
    let mut scene = Scene::new(Case::Run, SEED);
    let mut found = Vec::new();
    for _ in 0..2000 {
        scene.step();
        found.extend(scene.movers().map(|hero| (hero.core(), rng.heading() * 0.1)));
    }
    found
}

/// Twenty branches that pass a body at a distance of 1 to 2 m from its axis, and paths of 10 cm that reach none of them.
fn thicket() -> (World, Vec<Path>) {
    let mut rng = Rng::new(SEED);
    let branches = (0..20).map(|_| {
        let out = rng.heading();
        let along = vec3(-out.z, rng.range(-0.5, 0.5), out.x) * 2.0;
        let middle = Vec3::Y * rng.range(0.4, 1.4) + out * rng.range(1.0, 2.0);
        Capsule::new(middle - along, middle + along, 0.25)
    });
    let world = World::new(|_, _| 0.0, branches.collect());
    let core = Mover::at(Vec3::Y * 0.02).core();
    (world, (0..200).map(|_| (core, rng.heading() * 0.1)).collect())
}

fn timed_sweeps(clock: &dyn Fn() -> f64, world: &World, paths: &[Path]) -> Vec<Vec<f64>> {
    timed_passes(clock, 200, 50, || {
        let mut nearby = Nearby::default();
        let mut next = paths.iter().cycle();
        move || {
            if let Some((core, delta)) = next.next() {
                world.gather(swept(*core, REACH, *delta), &mut nearby);
                black_box(nearby.sweep(*core, REACH, *delta));
            }
        }
    })
}

/// Times `PASSES` equal passes after a shorter one that warms up caches and compilers.
fn timed_passes<S: FnMut()>(
    clock: &dyn Fn() -> f64,
    blocks: u32,
    block_steps: u32,
    fresh: impl Fn() -> S,
) -> Vec<Vec<f64>> {
    time(clock, blocks / 3, block_steps, fresh());
    (0..PASSES).map(|_| time(clock, blocks, block_steps, fresh())).collect()
}

/// Microseconds per step of each block. One reading of the clock ends a block and begins the next, so its rounding cancels
/// out in the average.
fn time(clock: &dyn Fn() -> f64, blocks: u32, block_steps: u32, mut step: impl FnMut()) -> Vec<f64> {
    let mut samples = Vec::with_capacity(blocks as usize);
    let mut begin = clock();
    for _ in 0..blocks {
        for _ in 0..block_steps {
            step();
        }
        let end = clock();
        samples.push((end - begin) / f64::from(block_steps));
        begin = end;
    }
    samples
}

impl Run {
    fn new(name: &'static str, config: Config, passes: Vec<Vec<f64>>) -> Self {
        let mean = |samples: &[f64]| samples.iter().sum::<f64>() / samples.len() as f64;
        let passes_us: Vec<f64> = passes.iter().map(|pass| mean(pass)).collect();
        let fastest = |block: usize| passes.iter().map(|pass| pass[block]).fold(f64::INFINITY, f64::min);
        let max_repeated_us = (0..passes[0].len()).map(fastest).fold(0.0, f64::max);
        let mut samples = passes.concat();
        samples.sort_by(f64::total_cmp);
        let rank = |share: f64| samples[((samples.len() as f64 * share).ceil() as usize).clamp(1, samples.len()) - 1];
        Self {
            name,
            steps: samples.len() as u32 * config.block_steps,
            config,
            avg_us: mean(&samples),
            p50_us: rank(0.5),
            p99_us: rank(0.99),
            max_us: rank(1.0),
            max_repeated_us,
            passes_us,
        }
    }
}

pub fn memory() -> Memory {
    let world = World::generate(SEED);
    let (heights, cells) = (world.terrain.heights(), world.terrain.cells_statuses());
    Memory {
        bvh: world.bvh.total_memory_size(),
        capsules: size_of_val(world.capsules.as_slice()),
        heightfield: size_of_val(heights.data()) + size_of_val(cells.data()),
    }
}

/// Hashes of the states of every case. Two builds behave the same if these are equal.
pub fn hashes() -> BTreeMap<&'static str, String> {
    let of_case = |case| HASHED_SEEDS.map(|seed| state_hash(case, seed, HASHED_STEPS));
    let turned = HASHED_SEEDS.map(|seed| library::hash_of_turned_shapes(seed, 10_000));
    let all = Case::ALL.map(|case| (case.name(), of_case(case)));
    let all = all.into_iter().chain([
        ("slow_walks_1_km_from_the_origin", HASHED_SEEDS.map(hash_of_slow_walks)),
        ("library_queries_on_turned_shapes", turned),
    ]);
    all.map(|(name, hashes)| (name, hashes.map(|hash| format!("{hash:016x}")).join(" ")))
        .collect()
}

/// Thirty heroes who hardly touch the stick. Rounding takes them into the ground there, so every few steps have to restore the
/// gap, which hardly ever happens in the scenes.
fn hash_of_slow_walks(seed: u64) -> u64 {
    let world = World::generate(seed).moved(vec3(999.7, 0.0, -999.7));
    let (mut nearby, mut rng, mut hash) = (Nearby::default(), Rng::new(seed), 0);
    for _ in 0..30 {
        let mut mover = Mover::at(world.free_place(&mut rng));
        let wish = rng.heading() * rng.range(0.01, 0.1);
        for _ in 0..1200 {
            mover.walk(&world, &mut nearby, wish);
            hash = fold(hash, mover.feet.to_array());
        }
    }
    hash
}

/// Hash over all states of the first `steps` steps of a scene.
pub fn state_hash(case: Case, seed: u64, steps: u32) -> u64 {
    let mut scene = Scene::new(case, seed);
    for _ in 0..steps {
        scene.step();
    }
    scene.hash()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_describes_its_blocks() {
        // A clock that moves on by one more microsecond with every reading, so the blocks take 1, 2, ... 200.
        let (now, stride) = (std::cell::Cell::new(0.0), std::cell::Cell::new(0.0));
        let clock = || {
            now.set(now.get() + stride.get());
            stride.set(stride.get() + 1.0);
            now.get()
        };
        let mut steps = 0;
        let samples = time(&clock, 200, 10, || steps += 1);
        assert_eq!(steps, 2000);
        let config = Config {
            what: "",
            movers: 0,
            camera_probes: 0,
            capsules: 0,
            height_samples: 0,
            seed: 0,
            block_steps: 10,
            passes: 1,
        };
        let run = Run::new("", config, vec![samples]);
        assert_eq!(run.steps, 2000);
        let found = [run.avg_us, run.p50_us, run.p99_us, run.max_us].map(|value| (value * 10.0).round() / 10.0);
        assert_eq!(found, [10.1, 10.0, 19.8, 20.0]);
    }

    #[test]
    fn every_job_delivers_numbers() {
        // Runs in the build of the tests, so only the form matters. The scenes are covered by the acceptance tests.
        let begin = std::time::Instant::now();
        for job in [Job::ColdStart, Job::CrowdedSweep, Job::BuildHeightfield] {
            let run = job.run(&|| begin.elapsed().as_secs_f64() * 1e6);
            assert!(
                run.p50_us > 0.0 && run.p50_us <= run.p99_us && run.p99_us <= run.max_us,
                "{job:?}"
            );
        }
    }
}
