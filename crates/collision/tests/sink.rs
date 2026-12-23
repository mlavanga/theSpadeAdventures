//! Rounding must not add up. Every step rounds the position, and a key that stays pressed rounds it the same way every time. So
//! nobody may sink into what he touches, however long he pushes and wherever on the map he is.

mod support;

use glam::{Vec3, vec3};
use support::reference;
use support::tile::{free_place_at, known_tile, plain, shaped_at};
use ts_collision::{Capsule, Floor, Mover, Nearby, Shape, Solids};
use ts_core::Rng;

const HERO: Shape = Shape::HERO;
/// What has to stay of the skin of 10 mm. Whatever adds up shows here long before the hero touches anything.
const KEPT: f64 = 0.009;
/// The middle of the map, the border of the first area, and the border of a map of one kilometre. Positions are rounded to
/// 0.015 mm and 0.03 mm out there. These are no round numbers, so that the corners of the terrain are rounded too.
const PLACES: [Vec3; 3] = [Vec3::ZERO, vec3(139.7, 0.0, -139.7), vec3(499.7, 0.0, -499.7)];

/// Drops somebody at a place and waits until he has stood for ten steps.
fn standing(solids: &Solids, nearby: &mut Nearby, shape: Shape, place: Vec3) -> Mover {
    let mut mover = Mover::at(shape, place);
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

fn free_space(solids: &Solids, mover: &Mover) -> f64 {
    reference::clearance(solids, mover.core(), mover.shape.radius)
}

/// Walks for three minutes with the same input. Returns the least free space around the hero in metres.
fn steady_walk(solids: &Solids, start: Vec3, wish: Vec3) -> f64 {
    let mut nearby = Nearby::default();
    let mut mover = standing(solids, &mut nearby, HERO, start);
    let mut least = f64::INFINITY;
    for step in 0..180 * 60 {
        mover.walk(solids, &mut nearby, wish);
        if step % 60 == 0 {
            least = least.min(free_space(solids, &mover));
        }
    }
    assert!(mover.ground.is_some(), "something carries the hero all the way");
    least
}

/// At any speed and anywhere on the map, on branches and on slopes. The slower the walk, the more of it is rounding.
#[test]
fn a_steady_walk_keeps_the_gap_anywhere_on_the_map() {
    let mut lost = Vec::new();
    for place in PLACES {
        let place = place + Vec3::Y * 10.0;
        for turn in 0..12 {
            let angle = (21.0 + 30.0 * turn as f32).to_radians();
            let heading = vec3(angle.cos(), 0.0, angle.sin());
            let along = (heading + Vec3::Y * 0.3).normalize() * 25.0;
            let branch = shaped_at(place, |_, _| -60.0, vec![Capsule::new(-along, along, 1.0)]);
            let slope = shaped_at(place, |x, z| 0.5 * x + 0.2 * z, Vec::new());
            for (name, solids) in [("branch", branch), ("slope", slope)] {
                for speed in [0.01, 0.03, 0.1] {
                    let left = steady_walk(&solids, place + Vec3::Y * 1.3, heading * speed);
                    if left < KEPT {
                        lost.push(format!(
                            "{name} at {place}, {speed} m/s towards {heading}: {:.1} mm",
                            left * 1000.0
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

/// Sixty heroes who hold one direction for so long, each his own. Most of them end in a corner. Returns how many are still on
/// the tile, and the least free space around them in metres.
fn hold_a_direction(seed: u64, place: Vec3, seconds: u32) -> (u32, f64) {
    let solids = known_tile(seed, place);
    let mut nearby = Nearby::default();
    let mut rng = plain(seed);
    let (mut held, mut least) = (0, f64::INFINITY);
    for _ in 0..60 {
        let mut mover = standing(&solids, &mut nearby, HERO, free_place_at(place, &solids, &mut rng));
        let wish = rng.heading() * rng.range(0.5, 6.0);
        let mut on_the_tile = true;
        for _ in 0..seconds {
            for _ in 0..60 {
                mover.walk(&solids, &mut nearby, wish);
            }
            on_the_tile = (mover.feet - place).with_y(0.0).abs().max_element() < 30.0;
            if !on_the_tile {
                break;
            }
            least = least.min(free_space(&solids, &mover));
        }
        held += u32::from(on_the_tile);
    }
    (held, least)
}

/// In these tiles heroes sank into the corner that they pressed into, by centimetres in three minutes, before every step
/// restored the gap.
fn hold_a_direction_in_corners(seconds: u32) {
    std::thread::scope(|scope| {
        for seed in [9016, 9083, 9093, 9107] {
            scope.spawn(move || {
                for place in PLACES {
                    let (held, least) = hold_a_direction(seed, place, seconds);
                    assert!(held > 10, "only {held} heroes stayed on tile {seed}");
                    let left = least * 1000.0;
                    assert!(least > KEPT, "tile {seed} at {place}: {left:.1} of 10 mm left");
                }
            });
        }
    });
}

/// A key that is held down.
#[test]
fn pressing_into_a_corner_for_minutes_does_not_sink() {
    hold_a_direction_in_corners(180);
}

#[test]
#[ignore = "an hour for each of 720 heroes; takes about five minutes with --release"]
fn pressing_into_a_corner_for_an_hour_does_not_sink() {
    hold_a_direction_in_corners(3600);
}

/// Rounding takes him a little into all surfaces of a corner at once, and the way out of one of them leads into the others.
/// He may come too close to one more surface on his way. The next step knows that too.
#[test]
fn a_hero_who_is_too_close_to_a_corner_gets_out_of_it_in_two_steps() {
    let mut nearby = Nearby::default();
    let mut rng = plain(9);
    for (run, place) in (0..300).flat_map(|run| PLACES[..2].iter().map(move |place| (run, *place))) {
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
        let solids = shaped_at(place, |x, z| slope * vec3(x, 0.0, z).dot(heading), trunks.to_vec());
        let mut mover = standing(&solids, &mut nearby, HERO, place - heading * 3.0 + Vec3::Y * 5.0);
        for _ in 0..180 {
            mover.walk(&solids, &mut nearby, heading * 3.0);
        }
        let push = heading * rng.unit() + side * rng.range(-0.5, 0.5) - Vec3::Y * rng.unit();
        mover.feet += push * 0.005;
        for _ in 0..2 {
            mover.walk(&solids, &mut nearby, Vec3::ZERO);
        }
        let left = free_space(&solids, &mover);
        assert!(left > KEPT, "run {run} at {place}: {:.2} of 10 mm left", left * 1000.0);
    }
}

/// Whoever presses against the trunk of a platform touches both of them.
#[test]
fn a_platform_and_its_trunk_hold_whoever_presses_into_their_corner() {
    let mut nearby = Nearby::default();
    let shapes = [(0.35, 1.8), (0.6, 1.3), (0.9, 3.0)].map(|(radius, height)| Shape { radius, height, ..HERO });
    for place in PLACES {
        for run in 0..4 {
            let mut rng = Rng::new(run, "platform");
            let axis = Vec3::Y + rng.heading() * rng.range(0.0, 0.12);
            let middle = place + axis * 6.0;
            let size = 2.0 * (place.x.abs() + 20.0);
            let trunk = Capsule::new(place - axis, place + axis * 20.0, 1.1);
            let floor = Floor {
                center: middle,
                radius: 3.2,
            };
            let solids = Solids::new(size, size as usize + 1, |_, _| 0.0, vec![trunk], vec![floor]);
            for shape in shapes {
                let start = middle + rng.heading() * 2.4 + Vec3::Y * 0.5;
                let mut mover = standing(&solids, &mut nearby, shape, start);
                let speed = rng.range(0.1, 6.0);
                for _ in 0..180 * 60 {
                    let wish = (middle - mover.feet).with_y(0.0).normalize() * speed;
                    mover.walk(&solids, &mut nearby, wish);
                }
                let left = free_space(&solids, &mover);
                let above = mover.feet.y - middle.y;
                assert!(
                    left > KEPT && mover.ground.is_some() && (0.009..0.011).contains(&above),
                    "run {run} at {place}: {:.1} of 10 mm left, {above} m above the platform, {mover:?}",
                    left * 1000.0
                );
            }
        }
    }
}

#[test]
fn a_hero_who_stands_still_does_not_drift_anywhere_on_the_map() {
    let mut nearby = Nearby::default();
    for place in PLACES {
        let solids = known_tile(4, place);
        let mut rng = plain(4);
        for _ in 0..40 {
            let start = free_place_at(place, &solids, &mut rng);
            let mut mover = standing(&solids, &mut nearby, HERO, start);
            let stood = mover.feet;
            for _ in 0..600 {
                mover.walk(&solids, &mut nearby, Vec3::ZERO);
            }
            assert!(mover.ground.is_some());
            assert_eq!(mover.feet, stood, "drifted");
        }
    }
}
