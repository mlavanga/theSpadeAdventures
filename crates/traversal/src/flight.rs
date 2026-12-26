//! Flights without wings. They are counted exactly like `ts_collision::Mover` counts them, step by step, so a flight that was
//! planned ends where it was planned.

use std::ops::RangeInclusive;

use glam::Vec3;
use ts_collision::{Nearby, STEP_SECONDS, Solids};

use crate::rope::Rope;
use crate::{flat, tuning::Tuning};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// With which it begins.
    pub velocity: Vec3,
    pub steps: u32,
}

/// Where somebody is after some steps in the air.
pub fn place_after(from: Vec3, velocity: Vec3, gravity: f32, steps: u32) -> Vec3 {
    let steps = steps as f32;
    let fall = 0.5 * gravity * STEP_SECONDS * STEP_SECONDS * steps * (steps + 1.0);
    from + velocity * (steps * STEP_SECONDS) - Vec3::Y * fall
}

/// The velocity that leads from one place to another in exactly this many steps.
pub fn velocity_to(from: Vec3, to: Vec3, gravity: f32, steps: u32) -> Vec3 {
    let seconds = steps as f32 * STEP_SECONDS;
    (to - from) / seconds + Vec3::Y * (0.5 * gravity * (seconds + STEP_SECONDS))
}

/// The flight to `goal` that changes a velocity least, and by how much. The goal may move: it is asked for every step in turn.
pub fn bend(
    from: Vec3,
    velocity: Vec3,
    gravity: f32,
    steps: RangeInclusive<u32>,
    mut goal: impl FnMut(u32) -> Vec3,
) -> Option<(Flight, f32)> {
    let flights = steps.map(|steps| {
        let bent = velocity_to(from, goal(steps), gravity, steps);
        (Flight { velocity: bent, steps }, bent.distance(velocity))
    });
    flights.min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The leap that brings the hands to the lower end of a vine, which may sway. Nothing if the vine is out of reach.
pub fn leap(hands: Vec3, rope: &Rope, tuning: &Tuning) -> Option<Flight> {
    /// Every leap begins upwards, or the rim of the platform would be in the way of one that leads down.
    const HOP: f32 = 1.5;
    /// For rounding. Counted in steps, a leap gets a little less high than by the formula, and never higher.
    const EXACT: f32 = 0.05;
    let limits = &tuning.leap;
    // Nowhere on its way does the vine come lower than where it hangs still.
    let least = rope.anchor.y - rope.length - hands.y;
    let is_too_high = least > limits.rise * limits.rise / (2.0 * tuning.gravity) + EXACT;
    if is_too_high || flat(rope.tip - hands).length() > limits.farthest() {
        return None;
    }
    let mut rope = *rope;
    let shortest = (limits.shortest / STEP_SECONDS) as u32;
    let longest = ((limits.reach / limits.speed + 1.0) / STEP_SECONDS) as u32;
    (1..=longest).find_map(|steps| {
        rope.sway(tuning.gravity, &tuning.swing);
        let way = flat(rope.tip - hands).length();
        let is_in_time = steps >= shortest && way <= limits.speed * STEP_SECONDS * steps as f32;
        let velocity = velocity_to(hands, rope.tip, tuning.gravity, steps);
        let is_good = is_in_time && way <= limits.reach && (HOP..=limits.rise).contains(&velocity.y);
        is_good.then_some(Flight { velocity, steps })
    })
}

/// Whether nothing solid is in the way of a body whose soles begin at `soles`.
pub fn is_free(solids: &Solids, nearby: &mut Nearby, soles: Vec3, flight: Flight, gravity: f32) -> bool {
    /// Middle of the body above its soles, and its half width. High enough above the soles to land on a platform.
    const MIDDLE: f32 = 1.0;
    const WIDTH: f32 = 0.45;
    const PIECE: u32 = 8;
    let place = |steps| place_after(soles, flight.velocity, gravity, steps) + Vec3::Y * MIDDLE;
    let mut from = place(0);
    (1..=flight.steps.div_ceil(PIECE)).all(|piece| {
        let to = place((piece * PIECE).min(flight.steps));
        let is_free = solids.cast(nearby, from, to - from, WIDTH).is_none();
        from = to;
        is_free
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning;
    use glam::vec3;
    use ts_collision::{Capsule, Mover, Shape};

    /// What is ruled out at once would not have been found by looking at every single step either.
    #[test]
    fn a_vine_that_is_too_high_or_too_far_is_left_out_at_once_and_no_other_one() {
        let tuning = tuning();
        let look_at_all = |hands: Vec3, rope: &Rope| {
            let (limits, mut rope) = (&tuning.leap, *rope);
            (1..=200).find(|steps| {
                rope.sway(tuning.gravity, &tuning.swing);
                let (way, seconds) = (flat(rope.tip - hands).length(), *steps as f32 * STEP_SECONDS);
                let velocity = velocity_to(hands, rope.tip, tuning.gravity, *steps);
                let is_in_time = seconds > limits.shortest - 0.01 && way <= limits.speed * seconds;
                is_in_time && way <= limits.reach && (1.5..=limits.rise).contains(&velocity.y)
            })
        };
        let (mut found, mut count) = (0, 0);
        for height in -24..32 {
            for metres in 0..26 {
                for swing in [Vec3::ZERO, vec3(5.0, 0.0, 0.0), vec3(-3.0, 0.0, 4.0)] {
                    let mut rope = Rope::at_rest(vec3(0.5 * metres as f32, 0.25 * height as f32 + 12.0, 0.0), 12.0);
                    rope.velocity = swing;
                    let (quick, slow) = (leap(Vec3::ZERO, &rope, tuning), look_at_all(Vec3::ZERO, &rope));
                    // Those that come here from far away in the course of three seconds are not worth waiting for.
                    let is_same = quick.map(|flight| flight.steps) == slow.filter(|steps| *steps <= 116);
                    assert!(is_same, "{height} {metres} {swing}: {quick:?}, but {slow:?}");
                    count += 1;
                    found += u32::from(quick.is_some());
                }
            }
        }
        assert!(found > count / 10 && found < count, "{found} of {count}");
    }

    fn air() -> Solids {
        Solids::new(100.0, 11, |_, _| -50.0, vec![], vec![])
    }

    /// Flies with the real controller.
    fn fly(solids: &Solids, from: Vec3, flight: Flight, gravity: f32) -> Mover {
        let mut mover = Mover::at(Shape { gravity, ..Shape::HERO }, from);
        mover.launch(flight.velocity);
        for _ in 0..flight.steps {
            mover.walk(solids, &mut Nearby::default(), Vec3::ZERO);
        }
        mover
    }

    #[test]
    fn a_leap_reaches_the_vine_within_ten_centimetres_even_while_it_sways() {
        let (solids, tuning) = (air(), tuning());
        let hands = Vec3::Y * tuning.swing.hands;
        for (x, y, z) in [(5.8, -1.0, 0.0), (2.0, 1.5, -3.0), (0.4, 0.0, 0.0), (-4.0, -5.0, 4.0)] {
            for speed in [Vec3::ZERO, vec3(1.5, 0.0, 1.0)] {
                let mut rope = Rope::at_rest(vec3(x, y + 12.0, z) + hands, 12.0);
                rope.take_hold(speed);
                let flight = leap(hands, &rope, tuning).expect("the vine is in reach");
                let mover = fly(&solids, Vec3::ZERO, flight, tuning.gravity);
                (0..flight.steps).for_each(|_| rope.sway(tuning.gravity, &tuning.swing));
                let miss = (mover.feet + hands).distance(rope.tip);
                assert!(miss < 0.1, "misses the vine at {x}, {y}, {z} by {miss} m");
            }
        }
    }

    #[test]
    fn a_vine_too_far_away_or_too_high_is_out_of_reach() {
        let tuning = tuning();
        let vine = |x: f32, y: f32| Rope::at_rest(vec3(x, y + 12.0, 0.0), 12.0);
        assert!(leap(Vec3::ZERO, &vine(6.9, 0.0), tuning).is_some());
        assert!(leap(Vec3::ZERO, &vine(7.2, 0.0), tuning).is_none());
        assert!(leap(Vec3::ZERO, &vine(3.0, 4.0), tuning).is_none());
    }

    #[test]
    fn a_bent_flight_ends_at_its_goal_and_changes_as_little_as_possible() {
        let (solids, from, velocity) = (air(), vec3(1.0, 3.0, 2.0), vec3(5.0, 2.0, -1.0));
        // A goal that the flight reaches by itself needs no help.
        let own = place_after(from, velocity, 14.0, 40);
        let (flight, change) = bend(from, velocity, 14.0, 10..=120, |_| own).unwrap();
        assert!(change < 1e-3 && flight.steps == 40, "{flight:?} {change}");
        let goal = own + vec3(1.0, 0.5, 0.0);
        let (flight, change) = bend(from, velocity, 14.0, 10..=120, |_| goal).unwrap();
        assert!((0.1..2.0).contains(&change), "{change}");
        assert!(fly(&solids, from, flight, 14.0).feet.distance(goal) < 0.01);
    }

    #[test]
    fn a_trunk_in_the_way_is_seen() {
        let trunk = Capsule::new(vec3(4.0, -20.0, 0.0), vec3(4.0, 20.0, 0.0), 0.5);
        let solids = Solids::new(100.0, 11, |_, _| -50.0, vec![trunk], vec![]);
        let flight = |to| {
            let velocity = velocity_to(Vec3::ZERO, to, 14.0, 50);
            Flight { velocity, steps: 50 }
        };
        let mut nearby = Nearby::default();
        assert!(!is_free(
            &solids,
            &mut nearby,
            Vec3::ZERO,
            flight(vec3(8.0, 0.0, 0.0)),
            14.0
        ));
        assert!(is_free(
            &solids,
            &mut nearby,
            Vec3::ZERO,
            flight(vec3(8.0, 0.0, 4.0)),
            14.0
        ));
    }
}
