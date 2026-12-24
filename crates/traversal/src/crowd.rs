//! Others who stand in the way. Nobody runs through an enemy: he slides along it, and he makes room for one that comes at him.

use glam::Vec3;
use ts_collision::{Mover, STEP_SECONDS};

use crate::flat;

/// What is left of the velocity `wish` over the ground, so that `body` does not get into one of the others. Out of somebody in whom it
/// stands already it goes at most with the speed `most`.
pub fn around<'a>(body: &Mover, others: impl IntoIterator<Item = &'a Mover>, wish: Vec3, most: f32) -> Vec3 {
    let top = |mover: &Mover| mover.feet.y + mover.shape.height;
    let beside = |other: &&Mover| body.feet.y < top(other) && other.feet.y < top(body);
    others.into_iter().filter(beside).fold(wish, |wish, other| {
        let way = flat(body.feet - other.feet);
        let (away, apart) = (way.try_normalize().unwrap_or(Vec3::X), way.length());
        let least = (body.shape.radius + other.shape.radius - apart) / STEP_SECONDS;
        wish + away * (least.min(most) - wish.dot(away)).max(0.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_collision::Shape;

    /// Runs on for a second and returns how close he came and where he ended.
    fn run(from: Vec3, wish: Vec3, other: Vec3, steps: Vec3) -> (f32, Vec3) {
        let mut body = Mover::at(Shape::HERO, from);
        let mut other = Mover::at(Shape::HERO, other);
        let mut closest = f32::MAX;
        for _ in 0..60 {
            other.feet += steps * STEP_SECONDS;
            body.feet += around(&body, [&other], wish, 6.0) * STEP_SECONDS;
            closest = closest.min(flat(body.feet - other.feet).length());
        }
        (closest, body.feet)
    }

    #[test]
    fn he_slides_along_whoever_stands_there() {
        let room = 2.0 * Shape::HERO.radius;
        let (closest, end) = run(Vec3::Z * 3.0, Vec3::Z * -6.0, Vec3::X * 0.2, Vec3::ZERO);
        assert!(closest > room - 0.001, "{closest} m apart");
        assert!(end.z < -1.0 && end.x < 0.0, "past it, on the side where he was: {end}");
        let (closest, end) = run(Vec3::Z * 3.0, Vec3::Z * -6.0, Vec3::ZERO, Vec3::ZERO);
        assert!(closest > room - 0.001 && end.z > 0.0, "straight at it he stops: {end}");
        let (_, end) = run(Vec3::Z * 3.0, Vec3::Z * -6.0, Vec3::Y * 2.5, Vec3::ZERO);
        assert!((end.z + 3.0).abs() < 0.01, "below it nothing changes: {end}");
    }

    #[test]
    fn he_makes_room_for_whoever_comes() {
        let room = 2.0 * Shape::HERO.radius;
        let (closest, end) = run(Vec3::Z * 2.0, Vec3::ZERO, Vec3::ZERO, Vec3::Z * 5.0);
        assert!(closest > room - 0.1, "{closest} m apart");
        assert!(end.z > 5.0, "pushed on: {end}");
        // Somebody appears in the same place.
        let (_, end) = run(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        assert!((flat(end).length() - room).abs() < 0.01, "outside: {end}");
    }
}
