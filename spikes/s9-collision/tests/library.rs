//! The own sweep against brute force, and what parry3d's ready-made casts do with the same questions. The second part
//! describes the pinned version: when an update turns one of those tests red, the library has improved and ADR-005 may be
//! looked at again.

mod reference;

use glam::{Vec3, vec3};
use parry3d::shape::Capsule;
use spike_s9_collision::library::Library;
use spike_s9_collision::rng::Rng;
use spike_s9_collision::sweep::{Nearby, TOUCH, swept};
use spike_s9_collision::world::World;

const REACH: f32 = 0.36;

fn own_sweep(world: &World, nearby: &mut Nearby, core: [Vec3; 2], delta: Vec3) -> f32 {
    world.gather(swept(core, REACH, delta), nearby);
    nearby.sweep(core, REACH, delta).map_or(1.0, |hit| hit.time)
}

/// The core of a body whose lowest point is at `feet`.
fn core(feet: Vec3) -> [Vec3; 2] {
    [feet + Vec3::Y * REACH, feet + Vec3::Y * (REACH + 1.1)]
}

fn moved(core: [Vec3; 2], by: Vec3) -> [Vec3; 2] {
    core.map(|end| end + by)
}

/// Bodies in free places next to a trunk, branch or root, or just above the ground, with somewhere to go.
fn questions(world: &World, rng: &mut Rng, count: usize, length: f32) -> Vec<([Vec3; 2], Vec3)> {
    let mut found = Vec::new();
    while found.len() < count {
        let feet = if rng.chance(0.5) {
            world.free_place(rng) - Vec3::Y * rng.range(0.2, 0.48)
        } else {
            let Capsule { segment, radius } = world.capsules[rng.below(world.capsules.len())];
            segment.a.lerp(segment.b, rng.unit()) + rng.heading() * (radius + REACH + rng.range(0.0, 0.3))
        };
        let inside = feet.x.abs() < 25.0 && feet.z.abs() < 25.0;
        if inside
            && reference::height_above_terrain(world, feet) > 0.0
            && reference::clearance(world, core(feet), REACH) > 0.001
        {
            let direction = rng.heading() + Vec3::Y * rng.range(-1.0, 1.0);
            found.push((core(feet), direction.normalize() * length));
        }
    }
    found
}

#[test]
fn the_sweep_agrees_with_brute_force() {
    let world = World::generate(5);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(5);
    for (length, count) in [(0.1, 2000), (0.42, 1000), (6.0, 200)] {
        let mut stopped = 0;
        for (core, delta) in questions(&world, &mut rng, count, length) {
            let free = own_sweep(&world, &mut nearby, core, delta);
            // The closest points of almost parallel axes are off by up to 0.8 mm, see REPORT.md.
            let clearance = |share: f32| reference::clearance(&world, moved(core, delta * share), REACH);
            for sample in 0..=10 {
                let share = free * sample as f32 / 10.0;
                assert!(
                    clearance(share) > -0.001,
                    "{core:?} by {delta}: inside at {share} of {free}"
                );
            }
            if free < 1.0 {
                assert!(
                    clearance(free) < 0.001 + f64::from(TOUCH),
                    "{core:?} by {delta}: stops early at {free}"
                );
                stopped += 1;
            }
        }
        assert!(
            stopped > count / 40,
            "only {stopped} of {count} paths of {length} m met something"
        );
    }
}

/// The world is about one kilometre wide, and single precision gets coarser with the distance from its origin.
#[test]
fn a_kilometre_from_the_origin_the_sweep_is_still_exact() {
    let place = vec3(1000.0, 0.0, -1000.0);
    let trunk = Capsule::new(place - Vec3::Y, place + Vec3::Y * 20.0, 0.3);
    let world = World::new(|_, _| -50.0, vec![trunk]);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(9);
    let mut stopped = 0;
    for _ in 0..2000 {
        let out = rng.heading();
        let body = core(place + out * rng.range(0.7, 1.0) + Vec3::Y * rng.range(0.5, 8.0));
        let path = (rng.heading() - out) * 0.42;
        let free = own_sweep(&world, &mut nearby, body, path);
        let axes = [moved(body, path * free), [trunk.segment.a, trunk.segment.b]];
        let [body, trunk] = axes.map(|axis| axis.map(|end| end.as_dvec3()));
        let clearance = reference::segment_segment(body, trunk) - f64::from(0.3 + REACH);
        assert!(clearance > -0.001, "{:.2} mm inside the trunk", -clearance * 1000.0);
        if free < 1.0 {
            assert!(clearance < 0.001, "stops {:.2} mm early", clearance * 1000.0);
            stopped += 1;
        }
    }
    assert!(stopped > 500, "only {stopped} of 2000 paths met the trunk");
}

/// A plain with one ridge across the way of a body that runs along x.
fn ridge(at: f32) -> World {
    let elsewhere = Capsule::new(Vec3::Y * 50.0, Vec3::Y * 51.0, 0.1);
    World::new(|x, _| if (x - at).abs() < 0.1 { 1.0 } else { 0.0 }, vec![elsewhere])
}

#[test]
fn an_exactly_horizontal_cast_of_the_library_does_not_see_beyond_the_first_cells() {
    let mut nearby = Nearby::default();
    let body = core(vec3(0.0, 0.2, 0.2));
    let world = ridge(4.0);
    let library = Library::new(&world);
    // Leaning by a hair, the same path is judged correctly.
    let (level, leaning) = (Vec3::X * 6.0, vec3(6.0, 1e-3, 0.0));
    assert!((0.5..0.7).contains(&library.sweep(&world, body, REACH, leaning)));
    assert_eq!(
        library.sweep(&world, body, REACH, level),
        1.0,
        "the library sees the ridge now"
    );
    assert!((0.5..0.7).contains(&own_sweep(&world, &mut nearby, body, level)));
}

#[test]
fn casts_of_the_library_skip_one_row_of_cells() {
    let mut nearby = Nearby::default();
    let mut late = [0, 0];
    for step in 2..12 {
        for (side, sign) in [1.0, -1.0].into_iter().enumerate() {
            let world = ridge(sign * 0.5 * step as f32);
            let library = Library::new(&world);
            let body = core(vec3(0.0, 0.2, 0.2));
            let path = vec3(sign * 6.0, 1e-3, 0.0);
            let own = own_sweep(&world, &mut nearby, body, path);
            let depth = |share: f32| -reference::clearance(&world, moved(body, path * share), REACH);
            assert!(
                depth(own) < 0.001,
                "the own sweep stops {} m inside the ridge",
                depth(own)
            );
            late[side] += usize::from(depth(library.sweep(&world, body, REACH, path)) > 0.01);
        }
    }
    assert_eq!(late[1], 0, "towards smaller coordinates every ridge is found");
    assert!(late[0] > 0, "the library finds every ridge now");
}

/// The table of REPORT.md: how often the ready-made casts miss a contact, and how deep a body is inside where they stop it.
#[test]
#[ignore = "prints a table; run with --release and -- --ignored --nocapture"]
fn how_far_off_the_casts_of_the_library_are() {
    let world = World::generate(5);
    let library = Library::new(&world);
    let mut nearby = Nearby::default();
    for length in [0.1, 0.42, 2.0, 6.0] {
        for level in [false, true] {
            let (mut contacts, mut missed, mut depths) = (0, 0, Vec::new());
            for (body, mut path) in questions(&world, &mut Rng::new(5), 3000, length) {
                if level {
                    path = vec3(path.x, 0.0, path.z).normalize() * length;
                }
                let own = own_sweep(&world, &mut nearby, body, path);
                if own == 1.0 {
                    continue;
                }
                contacts += 1;
                let free = library.sweep(&world, body, REACH, path);
                if free == 1.0 && own < 0.95 {
                    missed += 1;
                } else {
                    depths.push(-1000.0 * reference::clearance(&world, moved(body, path * free), REACH));
                }
            }
            depths.sort_by(f64::total_cmp);
            println!(
                "{length} m, {}: {missed} of {contacts} contacts missed, else p99 {:.1} mm and at most {:.1} mm inside",
                if level { "level" } else { "any slope" },
                depths[depths.len() * 99 / 100],
                depths[depths.len() - 1],
            );
        }
    }
}
