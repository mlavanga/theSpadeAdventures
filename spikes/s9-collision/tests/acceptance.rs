//! The acceptance criteria of the spike. Penetration is measured by the brute force of `reference`, not by the queries that
//! move the hero.

mod reference;

use glam::{Vec3, vec3};
use parry3d::shape::Capsule;
use spike_s9_collision::mover::{BODY, Mover, STEP_SECONDS};
use spike_s9_collision::rng::Rng;
use spike_s9_collision::scene::{Case, Scene};
use spike_s9_collision::sweep::Nearby;
use spike_s9_collision::world::World;

/// The criterion: at most one centimetre inside anything.
const ALLOWED: f64 = 0.01;
/// What a long, steady input has to leave of the skin of 10 mm. Whatever adds up from step to step shows here long before the
/// hero touches anything.
const KEPT: f64 = 0.009;
/// Where the tests put their tiles: at the origin, and as far out as anything lies on a map of one kilometre, wherever its
/// origin is. Positions are rounded to 0.06 mm there. The corners of the terrain are too, because this is no round number.
const PLACES: [Vec3; 2] = [Vec3::ZERO, vec3(999.7, 0.0, -999.7)];
/// Slope limit of the hero in degrees.
const LIMIT: f32 = 50.0;

fn flat(capsules: Vec<Capsule>) -> World {
    World::new(|_, _| 0.0, capsules)
}

fn assert_free(world: &World, mover: &Mover, context: &str) {
    let clearance = reference::clearance(world, mover.core(), BODY.radius);
    assert!(
        clearance >= -ALLOWED,
        "{context}: {:.1} mm inside, {mover:?}",
        -clearance * 1000.0
    );
    let height = reference::height_above_terrain(world, mover.feet);
    assert!(
        height >= -ALLOWED,
        "{context}: {:.1} mm below the terrain, {mover:?}",
        -height * 1000.0
    );
}

/// Drops the hero at a place and waits until it has stood for ten steps. The first touch does not count: a hero that comes
/// down on the edge of a steep face slides on.
fn standing(world: &World, nearby: &mut Nearby, place: Vec3) -> Mover {
    let mut mover = Mover::at(place);
    let mut stood = 0;
    for _ in 0..600 {
        mover.walk(world, nearby, Vec3::ZERO);
        stood = if mover.ground.is_some() { stood + 1 } else { 0 };
        if stood == 10 {
            return mover;
        }
    }
    panic!("nothing to stand on below {place}");
}

#[test]
fn at_25_metres_per_second_the_capsule_never_passes_through_a_trunk_of_30_centimetres() {
    let world = flat(vec![Capsule::new(vec3(0.0, -1.0, 0.0), vec3(0.0, 20.0, 0.0), 0.3)]);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(25);
    let (mut deflected, mut around) = (0, 0);
    for shot in 0..2000 {
        let heading = rng.heading();
        let side = vec3(-heading.z, 0.0, heading.x);
        let offset = rng.range(-0.7, 0.7);
        let start = side * offset - heading * rng.range(2.0, 3.0) + Vec3::Y * rng.range(0.5, 8.0);
        let mut mover = Mover::at(start);
        for _ in 0..30 {
            let before = mover.feet;
            mover.fly(&world, &mut nearby, heading * 25.0);
            assert_free(&world, &mover, &format!("shot {shot}"));
            // Where the path crosses the plane through the trunk, it has to be beside the trunk.
            let (from, to) = (before.dot(heading), mover.feet.dot(heading));
            if from < 0.0 && to >= 0.0 {
                let crossing = before.lerp(mover.feet, -from / (to - from)).dot(side).abs();
                assert!(
                    f64::from(crossing) >= f64::from(BODY.radius) + 0.3 - ALLOWED,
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
fn random_steps(seed: u64, place: Vec3, steps: u32) -> f64 {
    let world = World::generate(seed).moved(place);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(1000 + seed);
    let mut mover = standing(&world, &mut nearby, world.free_place(&mut rng));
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
        keep_inside(&world, &mut mover, &mut wish);
        let before = mover.feet;
        mover.walk(&world, &mut nearby, wish);
        assert_free(&world, &mover, &format!("world {seed}, step {step}"));
        closest = closest.min(reference::clearance(&world, mover.core(), BODY.radius));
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
            "world {seed}, step {step}: neither falls nor stands, {mover:?}"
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
    for place in PLACES {
        for seed in [1, 2, 3] {
            random_steps(seed, place, 10_000);
        }
    }
}

#[test]
#[ignore = "2.4 million steps; takes a minute with --release"]
fn a_long_run_in_many_worlds_never_penetrates() {
    let workers = [0, 1, 2, 3].map(|worker| {
        std::thread::spawn(move || {
            // Every third tile lies far out.
            (100 + worker..220)
                .step_by(4)
                .map(|seed| random_steps(seed, PLACES[usize::from(seed >= 180)], 20_000))
                .fold(f64::MAX, f64::min)
        })
    });
    let closest = workers
        .map(|worker| worker.join().expect("no step failed"))
        .into_iter()
        .fold(f64::MAX, f64::min);
    println!(
        "the capsule always kept {closest:.2} mm of its skin of {:.0} mm",
        BODY.skin * 1000.0
    );
}

/// The tile has no neighbours, so the hero turns back at its border.
fn keep_inside(world: &World, mover: &mut Mover, wish: &mut Vec3) {
    let out = mover.feet - world.origin;
    for axis in [0, 2] {
        if out[axis].abs() > 29.0 && out[axis] * mover.velocity[axis] > 0.0 {
            mover.velocity[axis] = -mover.velocity[axis];
        }
        if out[axis].abs() > 29.0 && out[axis] * wish[axis] > 0.0 {
            wish[axis] = -wish[axis];
        }
    }
}

#[test]
fn the_hero_stays_on_a_branch_and_drops_off_its_end() {
    let mut rng = Rng::new(7);
    let mut nearby = Nearby::default();
    for run in 0..60 {
        let (radius, rise) = (rng.range(0.5, 1.0), rng.range(-0.3, 0.3));
        let along = (rng.heading() + Vec3::Y * rise).normalize();
        let root = Vec3::Y * 8.0;
        let world = flat(vec![Capsule::new(root, root + along * 14.0, radius)]);
        let heading = vec3(along.x, 0.0, along.z).normalize();
        let side = vec3(-heading.z, 0.0, heading.x);
        // Up to 25 cm beside the ridge, as a player steers.
        let place = root + along * 2.0 + side * rng.range(-0.25, 0.25) + Vec3::Y * (radius + 0.3);
        let mut mover = standing(&world, &mut nearby, place);
        let mut steps = 0;
        while (mover.feet - root).dot(heading) < 13.0 * heading.dot(along) {
            mover.walk(&world, &mut nearby, heading * 6.0);
            let ground = mover.ground.expect("the branch carries the hero");
            assert_eq!(ground.capsule, Some(0), "run {run}, step {steps}");
            assert_free(&world, &mover, &format!("run {run}, step {steps}"));
            steps += 1;
        }
        let expected = 11.0 / (6.0 * STEP_SECONDS);
        assert!(
            (steps as f32) < expected * 1.1,
            "run {run}: {steps} steps instead of {expected}"
        );
        let drop = mover.feet.y;
        for _ in 0..180 {
            mover.walk(&world, &mut nearby, heading * 6.0);
            assert_free(&world, &mover, &format!("run {run}, drop"));
        }
        let ground = mover.ground.expect("the hero has landed");
        assert_eq!(ground.capsule, None, "run {run}: on the terrain");
        assert!(drop - mover.feet.y > 3.0, "run {run}: fell {} m", drop - mover.feet.y);
    }
}

/// A slope along `uphill` that starts at the origin.
fn slope(degrees: f32, uphill: Vec3) -> World {
    let gradient = degrees.to_radians().tan();
    World::new(
        |x, z| (vec3(x, 0.0, z).dot(uphill) * gradient).clamp(0.0, 40.0),
        Vec::new(),
    )
}

#[test]
fn slopes_below_the_limit_are_climbed_at_full_speed() {
    let mut nearby = Nearby::default();
    for degrees in [5.0, 20.0, 35.0, LIMIT - 2.0] {
        for uphill in [Vec3::X, vec3(0.6, 0.0, 0.8)] {
            let world = slope(degrees, uphill);
            let mut mover = standing(&world, &mut nearby, Vec3::Y);
            for _ in 0..120 {
                mover.walk(&world, &mut nearby, uphill * 4.0);
                assert!(mover.ground.is_some(), "{degrees} degrees: lost the ground");
                assert_free(&world, &mover, &format!("{degrees} degrees"));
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
        let world = slope(degrees, uphill);
        // A cell that the foot of the slope cuts through is less steep than the slope. Its top is as high as the hero may stand.
        let gentle = |up: Vec3| up.y.abs() >= LIMIT.to_radians().cos();
        let foot = world
            .terrain
            .triangles()
            .filter(|triangle| triangle.normal().is_some_and(gentle));
        let foot = foot
            .flat_map(|triangle| [triangle.a.y, triangle.b.y, triangle.c.y])
            .filter(|y| *y < 5.0);
        let foot = foot.fold(0.0, f32::max);
        let assert_low = |mover: &Mover| {
            if let Some(ground) = mover.ground {
                let sole = mover.core()[0] - ground.normal * (BODY.radius + BODY.skin);
                assert!(
                    sole.y <= foot + 0.001,
                    "{degrees} degrees: stands at {} m, foot at {foot} m",
                    sole.y
                );
            }
            assert_free(&world, mover, &format!("{degrees} degrees"));
        };
        for heading in [
            uphill,
            (uphill + across).normalize(),
            (uphill * 0.3 + across).normalize(),
        ] {
            let mut mover = standing(&world, &mut nearby, uphill * -2.0 - across * 8.0 + Vec3::Y);
            for _ in 0..180 {
                mover.walk(&world, &mut nearby, heading * 6.0);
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
        let mut mover = Mover::at(uphill * 4.0 + Vec3::Y * (4.0 * degrees.to_radians().tan() + 1.0));
        for _ in 0..240 {
            mover.walk(&world, &mut nearby, uphill * 6.0);
            assert_low(&mover);
        }
        assert!(
            mover.ground.is_some(),
            "{degrees} degrees: still sliding at {} m",
            mover.feet.y
        );
    }
}

/// Falling between two steep faces must not end in a fall that never stops: nobody could jump or walk out of it.
#[test]
fn a_fork_and_a_ravine_carry_the_hero() {
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(8);
    for _ in 0..100 {
        // Two trunks that lean apart, both steeper than the limit.
        let fork = Vec3::Y * 3.0;
        let (side, tilt) = (rng.heading(), rng.range(1.4, 3.0));
        let arms =
            [side, -side].map(|out| Capsule::new(fork, fork + (out + Vec3::Y * tilt) * 4.0, rng.range(0.3, 0.8)));
        let world = flat(arms.to_vec());
        let above = fork + Vec3::Y * 6.0 + side * rng.range(-0.3, 0.3);
        let mover = standing(&world, &mut nearby, above);
        assert!(mover.feet.y > 3.0, "slipped through the fork: {mover:?}");
        let mut later = mover.clone();
        for _ in 0..60 {
            later.walk(&world, &mut nearby, Vec3::ZERO);
            assert_free(&world, &later, "in the fork");
        }
        assert!(later.ground.is_some());
        assert_eq!(later.feet, mover.feet, "drifts in the fork");
        // On foot he gets out of it to the front and to the back.
        let front = vec3(-side.z, 0.0, side.x);
        for heading in [front, -front] {
            let mut leaving = mover.clone();
            for _ in 0..30 {
                leaving.walk(&world, &mut nearby, heading * 6.0);
                assert_free(&world, &leaving, "on the way out of the fork");
            }
            let covered = (leaving.feet - mover.feet).dot(heading);
            assert!(covered > 1.0, "{covered:.2} m out of the fork towards {heading}");
        }
    }
    // A ravine with walls of 60 degrees whose bottom rises by 15 degrees.
    let world = World::new(
        |x, z| x.abs() * 60.0_f32.to_radians().tan() + z * 15.0_f32.to_radians().tan(),
        Vec::new(),
    );
    for heading in [Vec3::Z, Vec3::NEG_Z, vec3(0.6, 0.0, 0.8)] {
        let mut mover = standing(&world, &mut nearby, vec3(0.1, 3.0, 0.0));
        let start = mover.feet;
        for _ in 0..120 {
            mover.walk(&world, &mut nearby, heading * 6.0);
            assert!(mover.ground.is_some(), "lost the ground in the ravine");
            assert_free(&world, &mover, "in the ravine");
        }
        let (covered, expected) = (mover.feet.distance(start), 12.0 * heading.z.abs());
        assert!(
            covered > 0.9 * expected,
            "{covered} m of {expected} m towards {heading}"
        );
    }
}

/// A hero who jumps touches the ground for one more moment. The wall that he meets in this moment must not land him again.
#[test]
fn a_wall_does_not_end_a_jump() {
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(9);
    for run in 0..200 {
        let (out, radius, lean) = (rng.heading(), rng.range(0.3, 2.0), rng.range(-0.1, 0.2));
        let trunk = [-3.0, 12.0].map(|up| (Vec3::Y - out * lean) * up - out * radius);
        let slope = rng.heading() * rng.range(0.0, 1.0);
        let world = World::new(
            |x, z| vec3(x, 0.0, z).dot(slope),
            vec![Capsule::new(trunk[0], trunk[1], radius)],
        );
        let mut mover = standing(&world, &mut nearby, out * 1.5 + Vec3::Y * 3.0);
        for _ in 0..60 {
            mover.walk(&world, &mut nearby, out * -3.0);
        }
        let start = mover.feet.y;
        mover.launch(Vec3::Y * 5.0 - out * rng.range(0.0, 3.0));
        let mut top = start;
        for _ in 0..30 {
            mover.walk(&world, &mut nearby, Vec3::ZERO);
            assert_free(&world, &mover, &format!("jump {run}"));
            top = mover.feet.y.max(top);
        }
        // 1.23 m without the wall, which takes a little of it where it leans over him.
        assert!(top - start > 1.0, "jump {run}: {:.2} m high", top - start);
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
                let world = flat(vec![log]);
                let mut mover = standing(&world, &mut nearby, vec3(1.5, 0.1, -3.0));
                for _ in 0..(6.0 / speed / STEP_SECONDS) as usize {
                    mover.walk(&world, &mut nearby, heading * speed);
                    assert_free(&world, &mover, &format!("log of {height} m"));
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
    let mut nearby = Nearby::default();
    for tile in PLACES {
        let world = World::generate(4).moved(tile);
        let mut rng = Rng::new(4);
        for _ in 0..40 {
            let mut mover = standing(&world, &mut nearby, world.free_place(&mut rng));
            let place = mover.feet;
            for _ in 0..600 {
                mover.walk(&world, &mut nearby, Vec3::ZERO);
            }
            assert!(mover.ground.is_some());
            assert_eq!(mover.feet, place, "drifted");
        }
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
    let world = World::generate(5);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(5);
    let (mut stopped, mut free) = (0, 0);
    for probe in 0..400 {
        let mover = standing(&world, &mut nearby, world.free_place(&mut rng));
        let head = mover.head();
        let reach = (rng.heading() + Vec3::Y * rng.range(-0.3, 1.0)).normalize() * 6.0;
        let distance = world.probe(&mut nearby, head, reach, 0.25);
        let expected = first_contact(reach, |offset| {
            reference::clearance(&world, [head + offset, head + offset], 0.25)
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

#[test]
fn equal_seeds_and_input_give_equal_states() {
    for case in Case::ALL {
        let hash = |seed| {
            let mut scene = Scene::new(case, seed);
            for _ in 0..1500 {
                scene.step();
            }
            scene.hash()
        };
        assert_eq!(hash(11), hash(11), "{case:?} is not repeatable");
        assert_ne!(hash(11), hash(12), "{case:?} does not depend on its seed");
    }
}

#[test]
fn no_actor_of_any_scene_penetrates() {
    for (place, case) in PLACES.iter().flat_map(|place| Case::ALL.map(|case| (*place, case))) {
        let mut scene = Scene::at(place, case, 21);
        for step in 0..3000 {
            scene.step();
            for mover in scene.movers() {
                assert_free(&scene.world, mover, &format!("{case:?} at {place}, step {step}"));
            }
        }
    }
}

/// The map is about one kilometre wide, so 500 m from the origin is an everyday place. The position is rounded to 0.03 mm
/// there, and a steady walk rounds it the same way in every step. That must not add up.
///
/// Written in the second review. The controller of that day sank up to 21 mm into the branch, in 12 of the 24 directions.
#[test]
fn a_slow_walk_far_from_the_origin_does_not_sink_into_a_branch() {
    let middle = vec3(500.0, 10.0, -500.0);
    let mut nearby = Nearby::default();
    let mut sunk = Vec::new();
    for turn in 0..24 {
        let angle = (6.0 + 15.0 * turn as f32).to_radians();
        let along = vec3(angle.cos(), 0.3, angle.sin()).normalize();
        let branch = Capsule::new(middle - along * 25.0, middle + along * 25.0, 1.0);
        let world = World::new(|_, _| -50.0, vec![branch]);
        let mut mover = standing(&world, &mut nearby, middle - along * 10.0 + Vec3::Y * 1.3);
        let heading = along.with_y(0.0).normalize();
        let mut least = f64::INFINITY;
        for _ in 0..180 {
            for _ in 0..60 {
                mover.walk(&world, &mut nearby, heading * 0.1);
            }
            least = least.min(reference::clearance(&world, mover.core(), BODY.radius));
        }
        assert!(mover.ground.is_some(), "the branch carries the hero");
        if least < -ALLOWED {
            sunk.push(format!("towards {heading}: {:.1} mm inside", -least * 1000.0));
        }
    }
    assert!(
        sunk.is_empty(),
        "three minutes at 0.1 m/s along a branch 500 m from the origin:\n{}",
        sunk.join("\n")
    );
}

/// The same at any speed and anywhere on the map, on branches and on slopes. The slower the walk, the more of it is rounding.
#[test]
fn a_steady_walk_keeps_the_gap_anywhere_on_the_map() {
    let mut lost = Vec::new();
    for far in [0.0, 130.3, 499.7, 999.7] {
        for speed in [0.01, 0.03, 0.1] {
            for turn in 0..12 {
                let place = vec3(far, 10.0, -far);
                let angle = (21.0 + 30.0 * turn as f32).to_radians();
                let heading = vec3(angle.cos(), 0.0, angle.sin());
                let along = (heading + Vec3::Y * 0.3).normalize() * 25.0;
                let branch = World::new(|_, _| -50.0, vec![Capsule::new(place - along, place + along, 1.0)]);
                let slope = World::new(|x, z| 0.5 * x + 0.2 * z, Vec::new()).moved(place);
                for (name, world) in [("branch", branch), ("slope", slope)] {
                    let left = steady_walk(&world, place + Vec3::Y * 1.3, heading * speed);
                    if left < KEPT {
                        let left = left * 1000.0;
                        lost.push(format!(
                            "{name}, {far} m out, {speed} m/s towards {heading}: {left:.1} mm"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        lost.is_empty(),
        "left of the 10 mm after three minutes:\n{}",
        lost.join("\n")
    );
}

/// Walks for three minutes with the same input. Returns the least free space around the hero in metres.
fn steady_walk(world: &World, start: Vec3, wish: Vec3) -> f64 {
    let mut nearby = Nearby::default();
    let mut mover = standing(world, &mut nearby, start);
    let mut least = f64::INFINITY;
    for step in 0..180 * 60 {
        mover.walk(world, &mut nearby, wish);
        if step % 60 == 0 {
            least = least.min(reference::clearance(world, mover.core(), BODY.radius));
        }
    }
    assert!(mover.ground.is_some(), "something carries the hero all the way");
    least
}

/// Sixty heroes who hold one direction for so long, each his own. Most of them end in a corner. Returns how many are still on
/// the tile, and the least free space around them in metres.
fn hold_a_direction(seed: u64, place: Vec3, seconds: u32) -> (u32, f64) {
    let world = World::generate(seed).moved(place);
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(seed);
    let (mut held, mut least) = (0, f64::INFINITY);
    for _ in 0..60 {
        let mut mover = standing(&world, &mut nearby, world.free_place(&mut rng));
        let wish = rng.heading() * rng.range(0.5, 6.0);
        let mut on_the_tile = true;
        for _ in 0..seconds {
            for _ in 0..60 {
                mover.walk(&world, &mut nearby, wish);
            }
            on_the_tile = (mover.feet - place).with_y(0.0).abs().max_element() < 30.0;
            if !on_the_tile {
                break;
            }
            least = least.min(reference::clearance(&world, mover.core(), BODY.radius));
        }
        held += u32::from(on_the_tile);
    }
    (held, least)
}

/// In these tiles heroes sank into the corner that they pressed into, by up to 282 mm in three minutes, before every step
/// restored the gap.
fn hold_a_direction_in_corners(seconds: u32) {
    std::thread::scope(|scope| {
        for seed in [9016, 9083, 9093, 9107] {
            for far in [0.0, 499.7, 999.7] {
                scope.spawn(move || {
                    let (held, least) = hold_a_direction(seed, vec3(far, 0.0, -far), seconds);
                    assert!(held > 10, "only {held} heroes stayed on tile {seed}");
                    let left = least * 1000.0;
                    assert!(least > KEPT, "tile {seed}, {far} m out: {left:.1} of 10 mm left");
                });
            }
        }
    });
}

/// A key that is held down, or a stick that never quite returns to its middle.
#[test]
fn pressing_into_a_corner_for_minutes_does_not_sink() {
    hold_a_direction_in_corners(180);
}

#[test]
#[ignore = "an hour for each of 720 heroes; takes a minute with --release"]
fn pressing_into_a_corner_for_an_hour_does_not_sink() {
    hold_a_direction_in_corners(3600);
}

/// Rounding takes him a little into all surfaces of a corner at once, and the way out of one of them leads into the others.
/// He may come too close to one more surface on his way. The next step knows that too.
#[test]
fn a_hero_who_is_too_close_to_a_corner_gets_out_of_it_in_two_steps() {
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(9);
    for (run, place) in (0..300).flat_map(|run| PLACES.map(|place| (run, place))) {
        // On a slope, between two trunks that let nobody through.
        let heading = rng.heading();
        let side = vec3(-heading.z, 0.0, heading.x);
        let trunks = [side, -side].map(|out| {
            let radius = rng.range(0.3, 2.0);
            let foot = out * (radius + rng.range(0.0, 0.3));
            let axis = Vec3::Y + heading * rng.range(-0.3, 0.3);
            Capsule::new(foot - axis * 3.0, foot + axis * 10.0, radius)
        });
        let slope = rng.range(-0.7, 0.7);
        let world = World::new(|x, z| slope * vec3(x, 0.0, z).dot(heading), trunks.to_vec()).moved(place);
        let mut mover = standing(&world, &mut nearby, place - heading * 3.0 + Vec3::Y * 5.0);
        for _ in 0..180 {
            mover.walk(&world, &mut nearby, heading * 3.0);
        }
        let push = heading * rng.unit() + side * rng.range(-0.5, 0.5) - Vec3::Y * rng.unit();
        mover.feet += push * 0.005;
        for _ in 0..2 {
            mover.walk(&world, &mut nearby, Vec3::ZERO);
        }
        let left = reference::clearance(&world, mover.core(), BODY.radius);
        assert!(left > KEPT, "run {run} at {place}: {:.2} of 10 mm left", left * 1000.0);
    }
}
