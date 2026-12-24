//! Help for whoever lets go of a vine: the game looks where the flight could lead and bends it a little.

use glam::Vec3;
use ts_collision::{Floor, STEP_SECONDS};

use crate::flat;
use crate::flight::{Flight, bend, velocity_to};
use crate::rope::Rope;
use crate::tuning::Tuning;

/// What a flight leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The platform with this index.
    Floor(usize),
    /// The vine with this index. The hands reach its lower end.
    Vine(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Release {
    pub flight: Flight,
    pub mark: Mark,
    /// How much the velocity changes.
    pub change: f32,
}

/// Longest flight that is planned: 2.2 seconds.
const LONGEST: u32 = 132;
/// Distance to the rim of a platform where a planned flight ends.
const RIM: f32 = 0.7;
/// Cosine of the widest angle between the way of the hero and a goal.
const TOWARDS: f32 = 0.5;

/// Where a hero who lets go now can get with a change of its velocity by at most `most`. `towards` is the horizontal way it wants
/// to go. The least change wins, provided that `is_free` finds nothing solid in the way.
pub fn release<'a>(
    soles: Vec3,
    velocity: Vec3,
    towards: Vec3,
    most: f32,
    floors: &[Floor],
    ropes: impl IntoIterator<Item = (usize, &'a Rope)>,
    tuning: &Tuning,
    mut is_free: impl FnMut(Flight) -> bool,
) -> Option<Release> {
    let ahead = towards.normalize_or(flat(velocity).normalize_or_zero());
    let is_ahead = |goal: Vec3| flat(goal - soles).normalize_or_zero().dot(ahead) >= TOWARDS;
    let mut best = Best::default();
    for (index, floor) in floors.iter().enumerate() {
        // Nobody flies farther in that time.
        if flat(floor.center - soles).length() > floor.radius + 25.0 || !is_ahead(floor.center) {
            continue;
        }
        for place in landings(floor, soles, velocity, tuning.gravity) {
            best.keep(
                to_place(soles, velocity, place, tuning.gravity),
                Mark::Floor(index),
                most,
            );
        }
    }
    let hands = soles + Vec3::Y * tuning.swing.hands;
    for (index, rope) in ropes {
        if is_ahead(rope.tip) && rope.tip.distance(hands) < 25.0 {
            best.keep(to_vine(hands, velocity, rope, tuning), Mark::Vine(index), most);
        }
    }
    best.0.into_iter().flatten().find(|release| is_free(release.flight))
}

/// The flight that comes down on a place, with the least change of the velocity.
pub(crate) fn to_place(soles: Vec3, velocity: Vec3, place: Vec3, gravity: f32) -> Option<(Flight, f32)> {
    let shortest = steps_to_land(place.y - soles.y, gravity);
    bend(soles, velocity, gravity, shortest..=LONGEST.max(shortest), |_| place)
}

/// The flight that brings the hands to the lower end of a vine, which may sway, with the least change of the velocity.
pub(crate) fn to_vine(hands: Vec3, velocity: Vec3, rope: &Rope, tuning: &Tuning) -> Option<(Flight, f32)> {
    let mut rope = *rope;
    let mut passed = 0;
    bend(hands, velocity, tuning.gravity, 15..=LONGEST, |steps| {
        while passed < steps {
            rope.sway(tuning.gravity, &tuning.swing);
            passed += 1;
        }
        rope.tip
    })
}

/// Shortest flight that comes from above at its end, for a goal that lies `up` metres higher.
fn steps_to_land(up: f32, gravity: f32) -> u32 {
    let seconds = 1.15 * (2.0 * up.max(0.0) / gravity).sqrt() + 0.1;
    (seconds / STEP_SECONDS).ceil() as u32
}

/// Places on a platform to come down on: where the flight ends by itself, or as near to that as possible, and the near side. Neither
/// at the rim nor in the middle, where the trunk stands.
fn landings(floor: &Floor, soles: Vec3, velocity: Vec3, gravity: f32) -> [Vec3; 2] {
    let near = flat(soles - floor.center);
    let reached = velocity.y * velocity.y + 2.0 * gravity * (soles.y - floor.center.y);
    let seconds = if reached > 0.0 {
        ((velocity.y + reached.sqrt()) / gravity).max(0.0)
    } else {
        0.0
    };
    let own = near + flat(velocity) * seconds;
    let widest = (floor.radius - RIM).max(0.5 * floor.radius);
    [own, near].map(|place| {
        floor.center
            + place.normalize_or(Vec3::X)
                * place
                    .length()
                    .clamp(0.55 * floor.radius, widest.max(0.55 * floor.radius))
    })
}

/// The few best releases, least change first.
#[derive(Default)]
struct Best([Option<Release>; 4]);

impl Best {
    fn keep(&mut self, found: Option<(Flight, f32)>, mark: Mark, most: f32) {
        let Some((flight, change)) = found.filter(|(_, change)| *change <= most) else {
            return;
        };
        let mut next = Some(Release { flight, mark, change });
        for place in &mut self.0 {
            if place.is_none_or(|kept| next.is_some_and(|next| next.change < kept.change)) {
                std::mem::swap(place, &mut next);
            }
        }
    }
}

/// Who comes a little short of a platform pulls itself up. Returns the hop that ends on it. `towards` is the horizontal way the hero
/// moves or wants to go.
pub fn ledge(
    soles: Vec3,
    velocity: Vec3,
    towards: Vec3,
    floors: &[Floor],
    highest: f32,
    gravity: f32,
) -> Option<Flight> {
    /// How far beside the rim the hands still reach it.
    const BESIDE: f32 = 0.6;
    // As long as the hero rises it may get there by itself.
    if velocity.y > 0.5 {
        return None;
    }
    floors.iter().find_map(|floor| {
        let up = floor.center.y - soles.y;
        let way = flat(floor.center - soles);
        let is_in_reach = up > 0.02 && up <= highest && way.length() <= floor.radius + BESIDE;
        if !is_in_reach || (towards.dot(way) <= 0.0 && way.length() > floor.radius) {
            return None;
        }
        let aside = way.length().min((floor.radius - RIM).max(0.5 * floor.radius));
        let place = floor.center - way.normalize_or_zero() * aside;
        let steps = steps_to_land(up, gravity);
        Some(Flight {
            velocity: velocity_to(soles, place, gravity, steps),
            steps,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::place_after;
    use crate::{push_off, tuning};
    use glam::vec3;
    use ts_core::Difficulty;

    /// As in the forest: a platform 5.8 m beyond a vine that hangs 1 m above its level.
    const PLATFORM: Floor = Floor {
        center: Vec3::new(9.0, 10.0, 0.0),
        radius: 3.2,
    };

    fn swinging(speed: f32) -> Rope {
        let mut rope = Rope::at_rest(vec3(0.0, 23.0, 0.0), 12.0);
        rope.take_hold(Vec3::X * speed);
        rope
    }

    fn let_go(rope: &Rope, most: f32) -> Option<Release> {
        let soles = rope.tip - Vec3::Y * tuning().swing.hands;
        release(
            soles,
            push_off(rope.velocity, &tuning().swing),
            Vec3::ZERO,
            most,
            &[PLATFORM],
            [],
            tuning(),
            |_| true,
        )
    }

    #[test]
    fn on_facile_every_release_on_the_way_ahead_ends_on_the_platform() {
        let tuning = tuning();
        let most = tuning.help(Difficulty::Facile).bend;
        let mut rope = swinging(7.0);
        let mut releases = 0;
        while rope.velocity.x > 1.0 {
            let release = let_go(&rope, most).unwrap_or_else(|| panic!("falls down from {}", rope.tip));
            assert_eq!(release.mark, Mark::Floor(0));
            let soles = rope.tip - Vec3::Y * tuning.swing.hands;
            let end = place_after(soles, release.flight.velocity, tuning.gravity, release.flight.steps);
            let aside = flat(end - PLATFORM.center).length();
            assert!(
                (end.y - 10.0).abs() < 0.01 && (1.5..2.6).contains(&aside),
                "ends at {end}"
            );
            rope.step(tuning.gravity, Vec3::ZERO);
            releases += 1;
        }
        assert!(releases > 60, "{releases}");
    }

    #[test]
    fn on_difficile_the_moment_counts() {
        let tuning = tuning();
        let most = tuning.help(Difficulty::Difficile).bend;
        let mut rope = swinging(8.5);
        let mut good = 0;
        assert!(let_go(&rope, most).is_none(), "too early");
        let mut angles = Vec::new();
        while rope.velocity.x > 0.5 {
            let is_good = let_go(&rope, most).is_some();
            good += u32::from(is_good);
            if is_good {
                angles.push(
                    (rope.tip.x - rope.anchor.x)
                        .atan2(rope.anchor.y - rope.tip.y)
                        .to_degrees(),
                );
            }
            rope.step(tuning.gravity, Vec3::ZERO);
        }
        println!("good at {angles:.0?} degrees");
        assert!((10..60).contains(&good), "{good} steps lead to the platform");
    }

    #[test]
    fn a_release_to_the_other_side_gets_no_help() {
        let mut rope = swinging(7.0);
        rope.take_hold(Vec3::NEG_X * 7.0);
        assert_eq!(let_go(&rope, 20.0), None);
    }

    #[test]
    fn a_release_towards_a_swaying_vine_reaches_it() {
        let tuning = tuning();
        let mut goal = Rope::at_rest(vec3(9.0, 22.0, 1.0), 12.0);
        goal.take_hold(vec3(1.0, 0.0, 2.0));
        let mut rope = swinging(8.0);
        (0..50).for_each(|_| rope.step(tuning.gravity, Vec3::ZERO));
        let soles = rope.tip - Vec3::Y * tuning.swing.hands;
        let release = release(soles, rope.velocity, Vec3::ZERO, 8.0, &[], [(7, &goal)], tuning, |_| {
            true
        })
        .unwrap();
        assert_eq!(release.mark, Mark::Vine(7));
        let end = place_after(rope.tip, release.flight.velocity, tuning.gravity, release.flight.steps);
        (0..release.flight.steps).for_each(|_| goal.sway(tuning.gravity, &tuning.swing));
        assert!(end.distance(goal.tip) < 0.1, "{end} instead of {}", goal.tip);
    }

    #[test]
    fn what_is_solid_in_the_way_leads_to_the_next_best_goal() {
        let floors = [
            PLATFORM,
            Floor {
                center: vec3(9.0, 9.0, 5.0),
                radius: 3.0,
            },
        ];
        let mut rope = swinging(8.0);
        (0..40).for_each(|_| rope.step(14.0, Vec3::ZERO));
        let soles = rope.tip - Vec3::Y * 2.0;
        let go = |is_free: fn(Flight) -> bool| {
            release(soles, rope.velocity, Vec3::ZERO, 9.0, &floors, [], tuning(), is_free).map(|release| release.mark)
        };
        assert_eq!(go(|_| true), Some(Mark::Floor(0)));
        assert_eq!(go(|flight| flight.velocity.z > 1.0), Some(Mark::Floor(1)));
        assert_eq!(go(|_| false), None);
    }

    #[test]
    fn a_hero_who_comes_short_pulls_itself_up() {
        let soles = vec3(5.5, 9.0, 0.3);
        let hop = |velocity, highest| ledge(soles, velocity, flat(velocity), &[PLATFORM], highest, 14.0);
        let flight = hop(vec3(4.0, -3.0, 0.0), 1.1).expect("the rim is in reach");
        let end = place_after(soles, flight.velocity, 14.0, flight.steps);
        assert!(
            (end.y - 10.0).abs() < 0.01 && flat(end - PLATFORM.center).length() < 2.6,
            "{end}"
        );
        assert!(
            flight.velocity.y < 14.0 * STEP_SECONDS * flight.steps as f32,
            "comes from above"
        );
        assert_eq!(hop(vec3(4.0, -3.0, 0.0), 0.7), None, "too high for this difficulty");
        assert_eq!(hop(vec3(4.0, 3.0, 0.0), 1.1), None, "still rises");
        assert_eq!(hop(vec3(-4.0, -3.0, 0.0), 1.1), None, "goes away from it");
    }
}
