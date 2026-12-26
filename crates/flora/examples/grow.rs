//! How long the forest takes and how much memory it needs, on the map of the game or on a small one:
//! `cargo run -p ts_flora --example grow [small]`. Whatever else runs at the same time counts as well, so this is only indicative.

use std::time::Instant;

use glam::Vec3;
use ts_flora::{Forest, Parts, STEPS};
use ts_routes::Routes;
use ts_worldgen::{Land, WorldData};

/// Of several tries the shortest one says the most.
const TRIES: usize = 5;

/// Megabytes of this process in memory, as far as the system tells.
fn memory() -> f32 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    let kilobytes = line.and_then(|line| line.split_whitespace().next()?.parse::<f32>().ok());
    kilobytes.unwrap_or(f32::NAN) / 1024.0
}

/// The shortest time of all tries in milliseconds, and what came out last.
fn time<T>(mut work: impl FnMut() -> T) -> (f32, T) {
    let mut run = || {
        let began = Instant::now();
        let made = work();
        (began.elapsed().as_secs_f32() * 1000.0, made)
    };
    let mut best = run();
    for _ in 1..TRIES {
        let (took, made) = run();
        best = (best.0.min(took), made);
    }
    best
}

fn measure(data: &WorldData) {
    let before = memory();
    let forest = Forest::grow(data.clone());
    let forest_memory = memory() - before;
    (0..forest.cells.len()).for_each(|cell| forest.leaf_out(cell));
    let green_memory = memory() - before;
    let solids = forest.solids();
    let solid_memory = memory() - before - green_memory;
    let capsules = solids.capsules().len();
    drop((forest, solids));

    let (land_time, land) = time(|| Land::new(data.clone()));
    let (routes_time, routes) = time(|| Routes::plan(&land));
    let (stops, places) = (routes.stops.len(), data.places.len());
    drop((land, routes));
    let (grow_time, forest) = time(|| Forest::grow(data.clone()));
    let (solids_time, _) = time(|| forest.solids());

    // Leaves come out only once, so this is measured as it happens.
    let mut slowest = 0.0f32;
    let began = Instant::now();
    for block in 0..forest.land.grid.block_count() {
        let began = Instant::now();
        forest.land.grid.cells_of(block).for_each(|cell| forest.leaf_out(cell));
        slowest = slowest.max(began.elapsed().as_secs_f32() * 1000.0);
    }
    let leaves_time = began.elapsed().as_secs_f32() * 1000.0;
    let trees = || forest.cells.iter().flat_map(|cell| &cell.trees);
    let branches: usize = trees().map(|tree| tree.branches.len()).sum();
    let twigs: usize = trees().map(|tree| tree.twigs.len()).sum();
    let things: usize = forest.cells.iter().map(|cell| cell.things.len()).sum();

    println!("{} m, {places} places, {stops} platforms (indicative)", data.side);
    println!(
        "  grow {grow_time:.0} ms: ground {land_time:.0}, ways {routes_time:.0}, planting {:.0}",
        grow_time - land_time - routes_time
    );
    println!("  {forest_memory:.0} MB, {green_memory:.0} MB once all leaves are out");
    println!("  the solid world: {solids_time:.0} ms, {solid_memory:.0} MB");
    println!(
        "  leaves, when somebody comes near: {leaves_time:.0} ms for all, {:.2} ms per block, {slowest:.2} ms at most",
        leaves_time / forest.land.grid.block_count() as f32
    );
    println!(
        "  {} trees, {branches} branches, {twigs} shoots, {things} things, {capsules} capsules",
        trees().count()
    );

    let mut parts = Parts::default();
    for (level, name) in ["near", "middle", "far"].into_iter().enumerate() {
        let (mut sum, mut most) = (0, 0);
        for cell in 0..forest.cells.len() {
            parts.clear(Vec3::ZERO);
            (0..STEPS).for_each(|step| forest.draw(cell, step, level, &mut parts));
            (sum, most) = (sum + parts.triangles(), most.max(parts.triangles()));
        }
        println!(
            "  {name}: {} triangles per cell, {most} at most",
            sum / forest.cells.len()
        );
    }
}

fn main() {
    // One map per run, `small` or the one of the game: what a map gives back stays with the process, and the next one would seem to need nothing.
    match std::env::args().nth(1).as_deref() {
        Some("small") => measure(&WorldData::small()),
        _ => measure(&WorldData::of_the_game()),
    }
}
