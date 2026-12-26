//! Which vine a hero gets when it presses Enter.

use glam::Vec3;
use ts_collision::STEP_SECONDS;

use crate::flat;
use crate::flight::{Flight, leap, place_after};
use crate::rope::Rope;
use crate::tuning::Tuning;

/// Between the hands and the part of a vine that can be caught: its lower end and `grip` metres above it.
pub fn distance_to_grip(rope: &Rope, hands: Vec3, grip: f32) -> f32 {
    let up = -rope.down();
    let along = (hands - rope.tip).dot(up).clamp(0.0, grip.min(rope.length));
    hands.distance(rope.tip + up * along)
}

/// On foot: the vine that is as near and as straight ahead as possible, and the leap that leads there. `ahead` is horizontal and
/// 1 long.
pub fn from_the_ground<'a>(
    ropes: impl IntoIterator<Item = (usize, &'a Rope)>,
    hands: Vec3,
    ahead: Vec3,
    tuning: &Tuning,
) -> Option<(usize, Flight)> {
    let offers = ropes.into_iter().filter_map(|(index, rope)| {
        let way = flat(rope.tip - hands);
        // Nearly all of them are far away.
        if way.length_squared() > tuning.leap.farthest().powi(2) {
            return None;
        }
        let facing = way.normalize_or(ahead).dot(ahead);
        let flight = (facing >= tuning.leap.ahead).then(|| leap(hands, rope, tuning))??;
        Some((way.length() * (2.0 - facing), index, flight))
    });
    let best = offers.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((best.1, best.2))
}

/// In the air: the vine that comes within `radius` of the hands now or in the next moments. Of several the one ahead.
pub fn from_the_air<'a>(
    ropes: impl IntoIterator<Item = (usize, &'a Rope)>,
    hands: Vec3,
    velocity: Vec3,
    radius: f32,
    tuning: &Tuning,
) -> Option<usize> {
    /// Steps between two looks ahead. A hero covers less than a metre meanwhile.
    const LOOK: usize = 4;
    let early = (tuning.catch.early / STEP_SECONDS) as u32;
    let farthest =
        radius + tuning.catch.grip + (velocity.length() + tuning.gravity * tuning.catch.early) * tuning.catch.early;
    let ahead = flat(velocity).normalize_or_zero();
    let offers = ropes.into_iter().filter_map(|(index, rope)| {
        if hands.distance_squared(rope.tip) > farthest * farthest {
            return None;
        }
        let looks = (0..=early).step_by(LOOK).map(|steps| {
            let hands = place_after(hands, velocity, tuning.gravity, steps);
            distance_to_grip(rope, hands, tuning.catch.grip)
        });
        let nearest = looks.fold(f32::MAX, f32::min);
        let facing = flat(rope.tip - hands).normalize_or(ahead).dot(ahead);
        (nearest <= radius).then_some((nearest - radius * facing, index))
    });
    offers.min_by(|a, b| a.0.total_cmp(&b.0)).map(|best| best.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning;
    use glam::vec3;

    fn vine(tip: Vec3) -> Rope {
        Rope::at_rest(tip + Vec3::Y * 12.0, 12.0)
    }

    #[test]
    fn on_foot_the_vine_ahead_is_offered_and_none_behind_the_back() {
        let ropes = [
            vine(vec3(0.0, 2.0, 3.0)),
            vine(vec3(1.0, 2.0, -5.0)),
            vine(vec3(-5.0, 2.0, -3.0)),
        ];
        let offer =
            |ahead| from_the_ground(ropes.iter().enumerate(), Vec3::Y * 2.0, ahead, tuning()).map(|offer| offer.0);
        assert_eq!(offer(Vec3::NEG_Z), Some(1));
        assert_eq!(offer(Vec3::Z), Some(0));
        assert_eq!(offer(Vec3::X), None);
    }

    #[test]
    fn catching_picks_the_vine_ahead() {
        // The one behind is nearer.
        let ropes = [vine(vec3(0.5, 10.0, 0.0)), vine(vec3(-1.6, 10.0, 0.3))];
        let velocity = vec3(-6.0, 0.0, 0.0);
        let caught = |radius| from_the_air(ropes.iter().enumerate(), Vec3::Y * 10.0, velocity, radius, tuning());
        assert_eq!(caught(2.0), Some(1));
        assert_eq!(caught(1.0), Some(1), "it comes closer in the next moments");
    }

    #[test]
    fn a_vine_that_the_flight_passes_too_far_away_cannot_be_caught() {
        let ropes = [vine(vec3(-3.0, 10.0, 2.5))];
        let caught = |radius| {
            from_the_air(
                ropes.iter().enumerate(),
                Vec3::Y * 10.0,
                Vec3::NEG_X * 6.0,
                radius,
                tuning(),
            )
        };
        assert_eq!((caught(2.0), caught(1.0)), (None, None));
        // It hangs higher: the hands meet it above its end.
        let above = [vine(vec3(-1.0, 9.0, 0.0))];
        assert_eq!(
            from_the_air(
                above.iter().enumerate(),
                Vec3::Y * 10.0,
                Vec3::NEG_X * 6.0,
                1.0,
                tuning()
            ),
            Some(0)
        );
    }
}
