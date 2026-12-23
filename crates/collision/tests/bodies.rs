//! What the game relies on: nobody ends up inside anything, falls through the ground, climbs a wall or hangs in the air.
//! Penetration is measured by the brute force of `support::reference`, not by the queries that move the bodies.

mod support;

use glam::{Vec3, vec3};
use support::reference;
use support::tile::{free_place, noise, shaped, tile};
use ts_collision::{Capsule, Floor, Mover, Nearby, STEP_SECONDS, Shape, Solids, TOUCH, graze, swept};
use ts_core::Rng;

/// Reach of the body in the tests of the sweep alone.
const REACH: f32 = 0.36;

/// The criterion: at most one centimetre inside anything.
const ALLOWED: f64 = 0.01;
/// Slope limit of the hero in degrees.
const LIMIT: f32 = 50.0;

fn flat(capsules: Vec<Capsule>) -> Solids {
    shaped(|_, _| 0.0, capsules)
}

/// Returns the free space around the body in metres.
fn assert_free(solids: &Solids, mover: &Mover, context: &str) -> f64 {
    let clearance = reference::clearance(solids, mover.core(), Shape::HERO.radius);
    assert!(
        clearance >= -ALLOWED,
        "{context}: {:.1} mm inside, {mover:?}",
        -clearance * 1000.0
    );
    let height = reference::height_above_terrain(solids, mover.feet);
    assert!(
        height >= -ALLOWED,
        "{context}: {:.1} mm below the terrain, {mover:?}",
        -height * 1000.0
    );
    clearance
}

/// Drops the hero at a place and waits until it has stood for ten steps. The first touch does not count: a hero that comes
/// down on the edge of a steep face slides on.
fn standing(solids: &Solids, nearby: &mut Nearby, place: Vec3) -> Mover {
    let mut mover = Mover::at(Shape::HERO, place);
    let mut stood = 0;
    for _ in 0..600 {
        mover.walk(solids, nearby, Vec3::ZERO);
        stood = if mover.ground.is_some() { stood + 1 } else { 0 };
        if stood == 10 {
            return mover;
        }
    }
    panic!("nothing to stand on below {place}");
}

#[test]
fn at_25_metres_per_second_the_capsule_never_passes_through_a_trunk_of_30_centimetres() {
    let solids = flat(vec![Capsule::new(vec3(0.0, -1.0, 0.0), vec3(0.0, 20.0, 0.0), 0.3)]);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(25, "test");
    let (mut deflected, mut around) = (0, 0);
    for shot in 0..2000 {
        let heading = rng.heading();
        let side = vec3(-heading.z, 0.0, heading.x);
        let offset = rng.range(-0.7, 0.7);
        let start = side * offset - heading * rng.range(2.0, 3.0) + Vec3::Y * rng.range(0.5, 8.0);
        let mut mover = Mover::at(Shape::HERO, start);
        for _ in 0..30 {
            let before = mover.feet;
            mover.fly(&solids, &mut nearby, heading * 25.0);
            assert_free(&solids, &mover, &format!("shot {shot}"));
            // Where the path crosses the plane through the trunk, it has to be beside the trunk.
            let (from, to) = (before.dot(heading), mover.feet.dot(heading));
            if from < 0.0 && to >= 0.0 {
                let crossing = before.lerp(mover.feet, -from / (to - from)).dot(side).abs();
                assert!(
                    f64::from(crossing) >= f64::from(Shape::HERO.radius) + 0.3 - ALLOWED,
                    "shot {shot} went through the trunk, {crossing} m from its axis"
                );
                around += 1;
            }
        }
        if offset.abs() < 0.6 {
            deflected += 1;
        }
    }
    assert!(deflected > 1000, "only {deflected} shots were aimed at the trunk");
    assert!(around > 1900, "only {around} of 2000 shots got past the trunk");
}

/// Runs in random directions, sometimes thrown by a vine or a blow, and checks every step. Returns the smallest free space
/// around the capsule in millimetres.
fn random_steps(seed: u64, steps: u32) -> f64 {
    let solids = tile(seed);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(1000 + seed, "test");
    let mut mover = standing(&solids, &mut nearby, free_place(&solids, &mut rng));
    let (mut wish, mut wished, mut travelled, mut airborne) = (Vec3::ZERO, 0.0, 0.0, 0);
    let (mut closest, mut hanging) = (f64::INFINITY, 0);
    for step in 0..steps {
        if rng.chance(0.03) {
            wish = rng.heading() * rng.range(0.0, 6.0);
        }
        if rng.chance(0.004) {
            let speed = rng.range(5.0, 25.0);
            mover.launch((rng.heading() + Vec3::Y * rng.range(-0.2, 1.5)).normalize() * speed);
        }
        keep_inside(&mut mover, &mut wish);
        let before = mover.feet;
        mover.walk(&solids, &mut nearby, wish);
        closest = closest.min(assert_free(&solids, &mover, &format!("solids {seed}, step {step}")));
        let covered = mover.feet.distance(before);
        wished += f64::from(wish.length() * STEP_SECONDS);
        travelled += f64::from(covered);
        airborne += u32::from(mover.ground.is_none());
        hanging = if mover.ground.is_none() && covered < 1e-3 {
            hanging + 1
        } else {
            0
        };
        assert!(
            hanging < 30,
            "solids {seed}, step {step}: neither falls nor stands, {mover:?}"
        );
    }
    // A hero that never moves would pass the checks above.
    assert!(travelled > 0.8 * wished, "travelled {travelled:.0} m of {wished:.0} m");
    assert!(
        (steps / 20..steps * 6 / 10).contains(&airborne),
        "{airborne} of {steps} steps in the air"
    );
    closest * 1000.0
}

#[test]
fn ten_thousand_random_steps_never_penetrate_and_never_sink() {
    for seed in [1, 2, 3] {
        random_steps(seed, 10_000);
    }
}

#[test]
#[ignore = "1.6 million steps; takes a minute with --release"]
fn a_long_run_in_many_worlds_never_penetrates() {
    // Two threads stay free for the others on this machine.
    let count = std::thread::available_parallelism().map_or(1, |threads| threads.get().saturating_sub(2).max(1));
    let workers: Vec<_> = (0..count)
        .map(|worker| {
            std::thread::spawn(move || {
                (100 + worker as u64..180)
                    .step_by(count)
                    .map(|seed| random_steps(seed, 20_000))
                    .fold(f64::MAX, f64::min)
            })
        })
        .collect();
    let closest = workers
        .into_iter()
        .map(|worker| worker.join().expect("no step failed"))
        .fold(f64::MAX, f64::min);
    println!(
        "the capsule always kept {closest:.2} mm of its skin of {:.0} mm",
        Shape::HERO.skin * 1000.0
    );
}

/// The tile has no neighbours, so the hero turns back at its border.
fn keep_inside(mover: &mut Mover, wish: &mut Vec3) {
    for axis in [0, 2] {
        if mover.feet[axis].abs() > 29.0 && mover.feet[axis] * mover.velocity[axis] > 0.0 {
            mover.velocity[axis] = -mover.velocity[axis];
        }
        if mover.feet[axis].abs() > 29.0 && mover.feet[axis] * wish[axis] > 0.0 {
            wish[axis] = -wish[axis];
        }
    }
}

#[test]
fn the_hero_stays_on_a_branch_and_drops_off_its_end() {
    let mut rng = Rng::new(7, "test");
    let mut nearby = Nearby::default();
    for run in 0..60 {
        let (radius, rise) = (rng.range(0.5, 1.0), rng.range(-0.3, 0.3));
        let along = (rng.heading() + Vec3::Y * rise).normalize();
        let root = Vec3::Y * 8.0;
        let solids = flat(vec![Capsule::new(root, root + along * 14.0, radius)]);
        let heading = vec3(along.x, 0.0, along.z).normalize();
        let side = vec3(-heading.z, 0.0, heading.x);
        // Up to 25 cm beside the ridge, as a player steers.
        let place = root + along * 2.0 + side * rng.range(-0.25, 0.25) + Vec3::Y * (radius + 0.3);
        let mut mover = standing(&solids, &mut nearby, place);
        let mut steps = 0;
        while (mover.feet - root).dot(heading) < 13.0 * heading.dot(along) {
            mover.walk(&solids, &mut nearby, heading * 6.0);
            let ground = mover.ground.expect("the branch carries the hero");
            assert_eq!(ground.capsule, Some(0), "run {run}, step {steps}");
            assert_free(&solids, &mover, &format!("run {run}, step {steps}"));
            steps += 1;
        }
        let expected = 11.0 / (6.0 * STEP_SECONDS);
        assert!(
            (steps as f32) < expected * 1.1,
            "run {run}: {steps} steps instead of {expected}"
        );
        let drop = mover.feet.y;
        for _ in 0..180 {
            mover.walk(&solids, &mut nearby, heading * 6.0);
            assert_free(&solids, &mover, &format!("run {run}, drop"));
        }
        let ground = mover.ground.expect("the hero has landed");
        assert_eq!(ground.capsule, None, "run {run}: on the terrain");
        assert!(drop - mover.feet.y > 3.0, "run {run}: fell {} m", drop - mover.feet.y);
    }
}

/// A slope along `uphill` that starts at the origin.
fn slope(degrees: f32, uphill: Vec3) -> Solids {
    let gradient = degrees.to_radians().tan();
    shaped(
        |x, z| (vec3(x, 0.0, z).dot(uphill) * gradient).clamp(0.0, 40.0),
        Vec::new(),
    )
}

#[test]
fn slopes_below_the_limit_are_climbed_at_full_speed() {
    let mut nearby = Nearby::default();
    for degrees in [5.0, 20.0, 35.0, LIMIT - 2.0] {
        for uphill in [Vec3::X, vec3(0.6, 0.0, 0.8)] {
            let solids = slope(degrees, uphill);
            let mut mover = standing(&solids, &mut nearby, Vec3::Y);
            for _ in 0..120 {
                mover.walk(&solids, &mut nearby, uphill * 4.0);
                assert!(mover.ground.is_some(), "{degrees} degrees: lost the ground");
                assert_free(&solids, &mover, &format!("{degrees} degrees"));
            }
            let expected = 8.0 * degrees.to_radians().sin();
            assert!(
                mover.feet.y > 0.95 * expected,
                "{degrees} degrees: climbed {} m instead of {expected} m",
                mover.feet.y
            );
        }
    }
}

#[test]
fn slopes_above_the_limit_are_not_climbed() {
    let mut nearby = Nearby::default();
    for (degrees, uphill) in [LIMIT + 2.0, 60.0, 75.0]
        .map(|it| [(it, Vec3::X), (it, vec3(0.8, 0.0, 0.6))])
        .concat()
    {
        let across = vec3(-uphill.z, 0.0, uphill.x);
        let solids = slope(degrees, uphill);
        // A cell that the foot of the slope cuts through is less steep than the slope. Its top is as high as the hero may stand.
        let gentle = |up: Vec3| up.y.abs() >= LIMIT.to_radians().cos();
        let foot = solids
            .terrain()
            .triangles()
            .filter(|triangle| triangle.normal().is_some_and(gentle));
        let foot = foot
            .flat_map(|triangle| [triangle.a.y, triangle.b.y, triangle.c.y])
            .filter(|y| *y < 5.0);
        let foot = foot.fold(0.0, f32::max);
        let assert_low = |mover: &Mover| {
            if let Some(ground) = mover.ground {
                let sole = mover.core()[0] - ground.normal * (Shape::HERO.radius + Shape::HERO.skin);
                assert!(
                    sole.y <= foot + 0.001,
                    "{degrees} degrees: stands at {} m, foot at {foot} m",
                    sole.y
                );
            }
            assert_free(&solids, mover, &format!("{degrees} degrees"));
        };
        for heading in [
            uphill,
            (uphill + across).normalize(),
            (uphill * 0.3 + across).normalize(),
        ] {
            let mut mover = standing(&solids, &mut nearby, uphill * -2.0 - across * 8.0 + Vec3::Y);
            for _ in 0..180 {
                mover.walk(&solids, &mut nearby, heading * 6.0);
                assert_low(&mover);
            }
            assert!(mover.ground.is_some(), "{degrees} degrees: lost the ground");
            // It is not stuck either: it runs along the foot. One that follows the grid is straight and costs no speed. Any
            // other foot zigzags from cell to cell, and sliding along each of its faces takes longer.
            let sideways = (mover.feet + across * 8.0).dot(across);
            let wished = heading.dot(across) * 18.0;
            let least = if uphill == Vec3::X { 0.99 } else { 0.75 };
            assert!(
                (least * wished - 0.5..wished + 0.5).contains(&sideways),
                "{degrees} degrees: {sideways} m of {wished} m sideways"
            );
        }
        // Dropped on the slope, the hero slides down to its foot even while running uphill.
        let mut mover = Mover::at(
            Shape::HERO,
            uphill * 4.0 + Vec3::Y * (4.0 * degrees.to_radians().tan() + 1.0),
        );
        for _ in 0..240 {
            mover.walk(&solids, &mut nearby, uphill * 6.0);
            assert_low(&mover);
        }
        assert!(
            mover.ground.is_some(),
            "{degrees} degrees: still sliding at {} m",
            mover.feet.y
        );
    }
}

/// Up to eight triangles of the terrain meet in a point, and a hero can touch all of them at once.
#[test]
fn nothing_stops_a_hero_on_gentle_hills() {
    let mut nearby = Nearby::default();
    let mut stopped = Vec::new();
    for seed in 0..16 {
        let solids = shaped(|x, z| 3.0 * noise(seed, x / 16.0, z / 16.0), Vec::new());
        let mut rng = Rng::new(seed, "test");
        for run in 0..100 {
            let heading = rng.heading();
            let side = vec3(-heading.z, 0.0, heading.x);
            let start = side * rng.range(-15.0, 15.0) - heading * 20.0;
            let mut mover = standing(&solids, &mut nearby, start + Vec3::Y * 3.1);
            for step in 0..400 {
                let before = mover.feet;
                mover.walk(&solids, &mut nearby, heading * 6.0);
                if mover.feet.distance(before) < 0.9 * 6.0 * STEP_SECONDS {
                    stopped.push((seed, run, step));
                    break;
                }
            }
        }
    }
    assert!(
        stopped.is_empty(),
        "{} of 1600 runs stopped or stumbled: {stopped:?}",
        stopped.len()
    );
}

/// Falling between two steep faces must not end in a fall that never stops: nobody could jump or walk out of it.
#[test]
fn a_fork_and_a_ravine_carry_the_hero() {
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(8, "test");
    for _ in 0..100 {
        // Two trunks that lean apart, both steeper than the limit.
        let fork = Vec3::Y * 3.0;
        let (side, tilt) = (rng.heading(), rng.range(1.4, 3.0));
        let arms =
            [side, -side].map(|out| Capsule::new(fork, fork + (out + Vec3::Y * tilt) * 4.0, rng.range(0.3, 0.8)));
        let solids = flat(arms.to_vec());
        let above = fork + Vec3::Y * 6.0 + side * rng.range(-0.3, 0.3);
        let mover = standing(&solids, &mut nearby, above);
        assert!(mover.feet.y > 3.0, "slipped through the fork: {mover:?}");
        let mut later = mover.clone();
        for _ in 0..60 {
            later.walk(&solids, &mut nearby, Vec3::ZERO);
            assert_free(&solids, &later, "in the fork");
        }
        assert!(later.ground.is_some());
        assert_eq!(later.feet, mover.feet, "drifts in the fork");
    }
    // A ravine with walls of 60 degrees whose bottom rises by 15 degrees.
    let solids = shaped(
        |x, z| x.abs() * 60.0_f32.to_radians().tan() + z * 15.0_f32.to_radians().tan(),
        Vec::new(),
    );
    for heading in [Vec3::Z, Vec3::NEG_Z, vec3(0.6, 0.0, 0.8)] {
        let mut mover = standing(&solids, &mut nearby, vec3(0.1, 3.0, 0.0));
        let start = mover.feet;
        for _ in 0..120 {
            mover.walk(&solids, &mut nearby, heading * 6.0);
            assert!(mover.ground.is_some(), "lost the ground in the ravine");
            assert_free(&solids, &mover, "in the ravine");
        }
        let (covered, expected) = (mover.feet.distance(start), 12.0 * heading.z.abs());
        assert!(
            covered > 0.9 * expected,
            "{covered} m of {expected} m towards {heading}"
        );
    }
}

#[test]
fn low_roots_are_stepped_over_and_logs_block() {
    let mut nearby = Nearby::default();
    for (radius, height, passes) in [
        (0.12, 0.1, true),
        (0.2, 0.2, true),
        (0.3, 0.3, true),
        (0.5, 0.8, false),
        (1.0, 1.0, false),
    ] {
        // Lying across the way, its top `height` above the ground.
        let y = height - radius;
        let log = Capsule::new(vec3(4.0, y, -6.0), vec3(4.0, y, 6.0), radius);
        for heading in [Vec3::X, vec3(0.8, 0.0, 0.6)] {
            for speed in [1.5, 6.0] {
                let solids = flat(vec![log]);
                let mut mover = standing(&solids, &mut nearby, vec3(1.5, 0.1, -3.0));
                for _ in 0..(6.0 / speed / STEP_SECONDS) as usize {
                    mover.walk(&solids, &mut nearby, heading * speed);
                    assert_free(&solids, &mover, &format!("log of {height} m"));
                }
                let passed = mover.feet.x > 4.5 && mover.ground.is_some_and(|ground| ground.capsule.is_none());
                assert_eq!(
                    passed, passes,
                    "log of {height} m at {speed} m/s towards {heading}: {mover:?}"
                );
            }
        }
    }
}

#[test]
fn a_hero_that_stands_still_does_not_drift() {
    let solids = tile(4);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(4, "test");
    for _ in 0..40 {
        let mut mover = standing(&solids, &mut nearby, free_place(&solids, &mut rng));
        let place = mover.feet;
        for _ in 0..600 {
            mover.walk(&solids, &mut nearby, Vec3::ZERO);
        }
        assert!(mover.ground.is_some());
        assert_eq!(mover.feet, place, "drifted");
    }
}

/// Share of the path `delta` that is free before `gap` closes. `gap` is the free space after a displacement. A step as long
/// as the free space cannot pass a contact, so the search needs nothing but distances.
fn first_contact(delta: Vec3, gap: impl Fn(Vec3) -> f64) -> Option<f64> {
    let length = f64::from(delta.length());
    let mut travelled = 0.0;
    while travelled < length {
        let free = gap(delta * (travelled / length) as f32);
        if free < 1e-5 {
            return Some(travelled / length);
        }
        travelled += free;
    }
    None
}

#[test]
fn the_camera_stops_in_front_of_the_first_obstacle() {
    let solids = tile(5);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(5, "test");
    let (mut stopped, mut free) = (0, 0);
    for probe in 0..400 {
        let mover = standing(&solids, &mut nearby, free_place(&solids, &mut rng));
        let head = mover.head();
        let reach = (rng.heading() + Vec3::Y * rng.range(-0.3, 1.0)).normalize() * 6.0;
        let distance = solids.probe(&mut nearby, head, reach, 0.25);
        let expected = first_contact(reach, |offset| {
            reference::clearance(&solids, [head + offset, head + offset], 0.25)
        });
        let expected = expected.map_or(6.0, |share| share * 6.0);
        assert!(
            (f64::from(distance) - expected).abs() < 0.005,
            "probe {probe}: {distance} m instead of {expected} m"
        );
        stopped += usize::from(expected < 6.0);
        free += usize::from(expected == 6.0);
    }
    assert!(stopped > 50 && free > 50, "{stopped} probes stopped, {free} were free");
}

fn own_sweep(solids: &Solids, nearby: &mut Nearby, core: [Vec3; 2], delta: Vec3) -> f32 {
    solids.gather(swept(core, REACH, delta), nearby);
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
fn questions(solids: &Solids, rng: &mut Rng, count: usize, length: f32) -> Vec<([Vec3; 2], Vec3)> {
    let mut found = Vec::new();
    while found.len() < count {
        let feet = if rng.chance(0.5) {
            free_place(solids, rng) - Vec3::Y * rng.range(0.2, 0.48)
        } else {
            let Capsule { segment, radius } = solids.capsules()[rng.below(solids.capsules().len())];
            segment.a.lerp(segment.b, rng.unit()) + rng.heading() * (radius + REACH + rng.range(0.0, 0.3))
        };
        let inside = feet.x.abs() < 25.0 && feet.z.abs() < 25.0;
        if inside
            && reference::height_above_terrain(solids, feet) > 0.0
            && reference::clearance(solids, core(feet), REACH) > 0.001
        {
            let direction = rng.heading() + Vec3::Y * rng.range(-1.0, 1.0);
            found.push((core(feet), direction.normalize() * length));
        }
    }
    found
}

#[test]
fn the_sweep_agrees_with_brute_force() {
    let solids = tile(5);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(5, "test");
    for (length, count) in [(0.1, 2000), (0.42, 1000), (6.0, 200)] {
        let mut stopped = 0;
        for (core, delta) in questions(&solids, &mut rng, count, length) {
            let free = own_sweep(&solids, &mut nearby, core, delta);
            // The closest points of almost parallel axes are off by up to 0.8 mm, see REPORT.md.
            let clearance = |share: f32| reference::clearance(&solids, moved(core, delta * share), REACH);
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

/// The solids is about one kilometre wide, and single precision gets coarser with the distance from its origin.
#[test]
fn a_kilometre_from_the_origin_the_sweep_is_still_exact() {
    let place = vec3(1000.0, 0.0, -1000.0);
    let trunk = Capsule::new(place - Vec3::Y, place + Vec3::Y * 20.0, 0.3);
    let solids = shaped(|_, _| -50.0, vec![trunk]);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(9, "test");
    let mut stopped = 0;
    for _ in 0..2000 {
        let out = rng.heading();
        let body = core(place + out * rng.range(0.7, 1.0) + Vec3::Y * rng.range(0.5, 8.0));
        let path = (rng.heading() - out) * 0.42;
        let free = own_sweep(&solids, &mut nearby, body, path);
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

#[test]
fn equal_steps_give_equal_states() {
    let solids = tile(11);
    let run = |seed| {
        let (mut nearby, mut rng) = (Nearby::default(), Rng::new(seed, "test"));
        let mut mover = Mover::at(Shape::HERO, free_place(&solids, &mut rng));
        for _ in 0..1500 {
            let mut wish = rng.heading() * 6.0;
            keep_inside(&mut mover, &mut wish);
            mover.walk(&solids, &mut nearby, wish);
        }
        mover
    };
    assert_eq!(run(1), run(1));
    assert_ne!(run(1), run(2));
}

#[test]
fn a_long_look_finds_what_a_full_search_finds() {
    let solids = tile(6);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(6, "test");
    let mut stopped = 0;
    for _ in 0..200 {
        let from = free_place(&solids, &mut rng) + Vec3::Y;
        let target = vec3(rng.range(-28.0, 28.0), rng.range(-5.0, 15.0), rng.range(-28.0, 28.0));
        let path = target - from;
        let free = solids.probe(&mut nearby, from, path, 0.05) / path.length();
        let expected = first_contact(path, |offset| reference::clearance(&solids, [from + offset; 2], 0.05));
        let apart = (f64::from(free) - expected.unwrap_or(1.0)).abs() * f64::from(path.length());
        assert!(apart < 0.01, "from {from} to {target}: {free} instead of {expected:?}");
        stopped += usize::from(expected.is_some());
    }
    assert!((50..200).contains(&stopped), "{stopped} of 200 looks met something");
}

#[test]
fn the_height_of_the_ground_lies_on_its_triangles() {
    let solids = tile(7);
    let mut rng = Rng::new(7, "test");
    for _ in 0..2000 {
        let (x, z) = (rng.range(-31.9, 31.9), rng.range(-31.9, 31.9));
        let above = reference::height_above_terrain(&solids, vec3(x, solids.ground(x, z), z));
        assert!(above.abs() < 1e-4, "{above} m off at {x}, {z}");
    }
    assert_eq!(solids.ground(500.0, 0.0), solids.ground(32.0, 0.0), "beyond the border");
}

/// A platform of 2 m around a trunk, 6 m above level ground.
fn platform() -> Solids {
    let trunk = Capsule::new(Vec3::NEG_Y, Vec3::Y * 20.0, 0.8);
    Solids::new(
        40.0,
        41,
        |_, _| 0.0,
        vec![trunk],
        vec![Floor {
            center: Vec3::Y * 6.0,
            radius: 3.0,
        }],
    )
}

#[test]
fn a_floor_carries_the_hero_up_to_its_rim() {
    let solids = platform();
    let mut nearby = Nearby::default();
    let mut mover = standing(&solids, &mut nearby, vec3(-2.0, 6.5, 1.5));
    assert!((mover.feet.y - 6.0).abs() < 0.02, "stands at {}", mover.feet.y);
    let place = mover.feet;
    for _ in 0..300 {
        mover.walk(&solids, &mut nearby, Vec3::ZERO);
    }
    assert_eq!(mover.feet, place, "drifted");
    let mut steps = 0;
    while mover.ground.is_some() {
        mover.walk(&solids, &mut nearby, Vec3::X * 6.0);
        assert_free(&solids, &mover, "on the floor");
        steps += 1;
        assert!(steps < 100, "never reaches the rim: {mover:?}");
    }
    let rim = vec3(mover.feet.x, 0.0, mover.feet.z).length();
    assert!((3.0..3.2).contains(&rim), "falls at {rim} m");
    let landed = standing(&solids, &mut nearby, mover.feet);
    assert!(landed.feet.y < 0.05, "caught at {}", landed.feet.y);
}

#[test]
fn a_floor_lets_the_hero_up_from_below_and_then_carries() {
    let solids = platform();
    let mut nearby = Nearby::default();
    let mut mover = standing(&solids, &mut nearby, vec3(2.0, 0.5, 0.0));
    mover.launch(Vec3::Y * 12.0);
    let mut highest = 0.0_f32;
    for _ in 0..240 {
        mover.walk(&solids, &mut nearby, Vec3::ZERO);
        highest = highest.max(mover.feet.y);
    }
    assert!(highest > 7.0, "rose to {highest} m only");
    assert!(
        mover.ground.is_some() && (mover.feet.y - 6.0).abs() < 0.02,
        "came down to {}",
        mover.feet.y
    );
}

#[test]
fn an_arrow_grazes_whom_it_passes_closely() {
    let core = [vec3(5.0, 0.4, 0.0), vec3(5.0, 1.4, 0.0)];
    let shot = |height, aside, length| graze(core, 0.5, vec3(0.0, height, aside), Vec3::X * length);
    assert!(
        shot(1.0, 0.0, 10.0).is_some_and(|share| (share - 0.5).abs() < 1e-5),
        "through the middle"
    );
    assert!(
        shot(1.8, 0.0, 10.0).is_some() && shot(1.0, -0.45, 10.0).is_some(),
        "close by"
    );
    assert!(
        shot(2.0, 0.0, 10.0).is_none() && shot(1.0, 0.6, 10.0).is_none(),
        "too high, too far aside"
    );
    assert!(
        shot(1.0, 0.0, 4.0).is_none() && shot(1.0, 0.0, 4.6).is_some(),
        "too short, just long enough"
    );
}
