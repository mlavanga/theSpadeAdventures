//! Platforms carry whoever stands on them, wherever he comes from.

mod support;

use glam::{Vec3, vec3};
use support::reference;
use ts_collision::{Capsule, Floor, Mover, Nearby, Shape, Solids};
use ts_core::Rng;

const HERO: Shape = Shape::HERO;

fn floor(center: Vec3, radius: f32) -> Floor {
    Floor { center, radius }
}

/// A plain of 60 m with something on it.
fn plain_with(capsules: Vec<Capsule>, floors: Vec<Floor>) -> Solids {
    Solids::new(60.0, 61, |_, _| 0.0, capsules, floors)
}

/// Falls and comes to rest.
fn dropped(solids: &Solids, nearby: &mut Nearby, shape: Shape, place: Vec3) -> Mover {
    let mut mover = Mover::at(shape, place);
    for _ in 0..120 {
        mover.walk(solids, nearby, Vec3::ZERO);
    }
    assert!(mover.ground.is_some(), "nothing carries {mover:?}");
    mover
}

/// A walkway that hangs through reaches a platform from below. Whoever comes along it has to end up on the platform and stay
/// there, and must not walk on inside it and fall through later.
#[test]
fn a_walkway_leads_onto_a_platform() {
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(1, "test");
    for run in 0..200 {
        let along = rng.heading();
        let side = vec3(-along.z, 0.0, along.x);
        let (level, radius, sag) = (8.0, rng.range(0.3, 0.6), rng.range(0.0, 1.5));
        // Its upper side ends in the middle of the platform, a little below the level of it.
        let end = Vec3::Y * (level - radius - rng.range(0.0, 0.05));
        let walkway = Capsule::new(end - along * 9.0 - Vec3::Y * sag, end, radius);
        let solids = plain_with(vec![walkway], vec![floor(Vec3::Y * level, 3.0)]);
        let start = walkway.segment.a + along + Vec3::Y * (radius + 0.4);
        let mut mover = dropped(&solids, &mut nearby, HERO, start);
        for _ in 0..100 {
            mover.walk(&solids, &mut nearby, along * 5.0);
        }
        for _ in 0..20 {
            mover.walk(&solids, &mut nearby, side * 5.0);
        }
        let height = mover.feet.y - level;
        assert!(
            mover.ground.is_some() && (0.0..0.02).contains(&height),
            "run {run}: {height:.3} m above the platform, {mover:?}"
        );
    }
}

/// A platform at most a step above the ground is climbed like a root, a higher one is passed underneath.
#[test]
fn whoever_walks_steps_up_onto_a_low_platform() {
    let mut nearby = Nearby::default();
    for (level, climbs) in [(0.05, true), (0.2, true), (0.33, true), (0.4, false), (2.5, false)] {
        for heading in [Vec3::X, vec3(0.8, 0.0, -0.6)] {
            for speed in [0.5, 6.0, 20.0] {
                let solids = plain_with(Vec::new(), vec![floor(Vec3::Y * level, 3.0)]);
                let mut mover = dropped(&solids, &mut nearby, HERO, heading * -5.0 + Vec3::Y * 0.1);
                for _ in 0..(5.0 * 60.0 / speed) as u32 {
                    mover.walk(&solids, &mut nearby, heading * speed);
                }
                let expected = if climbs { level } else { 0.0 };
                let height = mover.feet.y - expected;
                assert!(
                    mover.ground.is_some() && (0.0..0.02).contains(&height),
                    "a platform of {level} m at {speed} m/s: stands {height:.3} m above {expected} m"
                );
            }
        }
    }
}

/// A flight of stairs made of floors, up and down again.
#[test]
fn floors_make_stairs() {
    let mut nearby = Nearby::default();
    let steps = (1..=12).map(|n| floor(vec3(0.6 * n as f32, 0.25 * n as f32, 0.0), 1.0));
    let solids = plain_with(Vec::new(), steps.collect());
    let mut mover = dropped(&solids, &mut nearby, HERO, vec3(-2.0, 0.1, 0.0));
    for _ in 0..140 {
        mover.walk(&solids, &mut nearby, Vec3::X * 4.0);
    }
    assert!((mover.feet.y - 3.01).abs() < 0.02, "climbs to {mover:?}");
    for _ in 0..180 {
        mover.walk(&solids, &mut nearby, Vec3::X * -4.0);
        assert!(mover.ground.is_some(), "falls on the way down: {mover:?}");
    }
    assert!(mover.feet.y < 0.02, "ends at {mover:?}");
}

/// Under a ceiling that leaves no room above the platform he stays below it.
#[test]
fn nobody_is_squeezed_onto_a_platform() {
    let mut nearby = Nearby::default();
    let ceiling = Capsule::new(vec3(-5.0, 2.4, -5.0), vec3(5.0, 2.4, 5.0), 0.5);
    let solids = plain_with(vec![ceiling], vec![floor(Vec3::Y * 0.3, 3.0)]);
    let mut mover = dropped(&solids, &mut nearby, HERO, vec3(-5.0, 0.1, -5.0));
    for _ in 0..240 {
        mover.walk(&solids, &mut nearby, vec3(1.0, 0.0, 1.0));
        let free = reference::clearance(&solids, mover.core(), HERO.radius);
        assert!(free > 0.009, "{:.1} mm left at {mover:?}", free * 1000.0);
    }
    assert!(mover.ground.is_some() && mover.feet.y < 0.02, "{mover:?}");
}

/// Whoever reads the velocity, for a jump or for the camera, must not take a step for a leap.
#[test]
fn steps_are_no_speed() {
    let mut nearby = Nearby::default();
    let root = Capsule::new(vec3(-2.0, 0.0, -9.0), vec3(-2.0, 0.0, 9.0), 0.3);
    let solids = plain_with(vec![root], vec![floor(vec3(5.0, 0.3, 0.0), 3.0)]);
    let mut mover = dropped(&solids, &mut nearby, HERO, vec3(-5.0, 0.1, 0.0));
    let mut highest = 0.0_f32;
    for _ in 0..240 {
        mover.walk(&solids, &mut nearby, Vec3::X * 5.0);
        highest = highest.max(mover.feet.y);
        let speed = mover.velocity;
        let on_foot = mover.ground.is_none() || speed.length() < 5.01;
        assert!(on_foot && speed.y < 4.0, "{speed} at {}", mover.feet);
    }
    assert!(mover.feet.x > 9.0 && highest > 0.3, "did not get over both: {mover:?}");
}
